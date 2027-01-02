//! WebView2 像素级原生舞台宿主：复用 Web `stage.js` 全套渲染器绘制舞台到原生窗口子控件。
//! 当不可用（未创建、页面未就绪、编译报错、窗口遮挡、离线模式）时返回 `shown=false`，
//! `mw-ui-echo` 的 `stage_view` 立即回退到原生 egui 合成器，保证永不留黑窗。

use mw_ui_core::stage_bridge::StageSlotState;
use raw_window_handle::{HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
use std::borrow::Cow;
use std::num::NonZeroIsize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const STAGE_HTML: &str = include_str!("stage_web/stage_host.html");
const STAGE_INIT_JS: &str = include_str!("stage_web/native-stage-init.js");

struct ParentHandle(isize);
impl HasWindowHandle for ParentHandle {
    fn window_handle(&self) -> Result<WindowHandle<'_>, raw_window_handle::HandleError> {
        let h = unsafe { Win32WindowHandle::new(NonZeroIsize::new_unchecked(self.0)) };
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(h)) })
    }
}

#[derive(Clone)]
struct SharedProxyCfg {
    server_url: Arc<Mutex<String>>,
}


extern "system" {
    fn EnumChildWindows(hwnd_parent: isize, callback: extern "system" fn(isize, isize) -> i32, lparam: isize) -> i32;
    fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
    fn SetForegroundWindow(hwnd: isize) -> i32;
}
const GWL_EXSTYLE: i32 = -20;
const WS_EX_NOACTIVATE: isize = 0x08000000;
extern "system" fn enum_cb(child: isize, _lp: isize) -> i32 {
    unsafe { SetWindowLongPtrW(child, GWL_EXSTYLE, SetWindowLongPtrW(child, GWL_EXSTYLE, 0) | WS_EX_NOACTIVATE); }
    1
}
fn disable_child_activate(parent: isize) {
    unsafe { EnumChildWindows(parent, enum_cb, 0); }
}

static KEY_QUEUE: std::sync::OnceLock<std::sync::Mutex<Vec<String>>> = std::sync::OnceLock::new();
fn key_queue() -> &'static std::sync::Mutex<Vec<String>> {
    KEY_QUEUE.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

pub fn drain_forwarded_keys() -> Vec<String> {
    key_queue().lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
}

pub struct PixelStageHost {
    webview: Option<wry::WebView>,
    hwnd: isize,
    ready: Arc<std::sync::atomic::AtomicBool>,
    failed: bool,
    last_bootstrap: String,
    last_rev: u64,
    last_frame: u32,
    last_send: Instant,
    pending_js: Option<String>,
    proxy: SharedProxyCfg,
    last_vis: bool,
    last_rect: [i32; 4],
}


fn log_line(msg: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(r"E:\mw-build\stage-host.log") {
        let _ = writeln!(f, "{msg}");
    }
}

fn content_type_for(path: &str) -> &'static str {
    let p = path.to_ascii_lowercase();
    if p.ends_with(".js") { "application/javascript; charset=utf-8" }
    else if p.ends_with(".css") { "text/css; charset=utf-8" }
    else if p.ends_with(".html") || p.ends_with(".htm") { "text/html; charset=utf-8" }
    else if p.ends_with(".json") { "application/json; charset=utf-8" }
    else if p.ends_with(".png") { "image/png" }
    else if p.ends_with(".jpg") || p.ends_with(".jpeg") { "image/jpeg" }
    else if p.ends_with(".webp") { "image/webp" }
    else if p.ends_with(".gif") { "image/gif" }
    else if p.ends_with(".svg") { "image/svg+xml" }
    else if p.ends_with(".otf") { "font/otf" }
    else if p.ends_with(".ttf") { "font/ttf" }
    else if p.ends_with(".woff2") { "font/woff2" }
    else if p.ends_with(".woff") { "font/woff" }
    else if p.ends_with(".wasm") { "application/wasm" }
    else if p.ends_with(".wav") { "audio/wav" }
    else if p.ends_with(".mp3") { "audio/mpeg" }
    else if p.ends_with(".ogg") { "audio/ogg" }
    else { "application/octet-stream" }
}

fn respond(status: u16, mime: &str, body: Vec<u8>) -> http::Response<Cow<'static, [u8]>> {
    http::Response::builder()
        .status(status)
        .header("Content-Type", mime)
        .header("Access-Control-Allow-Origin", "*")
        .header("Cache-Control", "no-store")
        .body(Cow::Owned(body))
        .unwrap()
}

fn forward_to_server(server_url: &str, req: http::Request<Vec<u8>>) -> http::Response<Cow<'static, [u8]>> {
    let path_q = req.uri().path_and_query().map(|pq| pq.as_str()).unwrap_or("/");
    // 本地内置页面与引导脚本不走服务端
    if path_q == "/" || path_q.starts_with("/__mw_stage") {
        return respond(200, "text/html; charset=utf-8", STAGE_HTML.as_bytes().to_vec());
    }
    if path_q == "/native-stage-init.js" {
        return respond(200, "application/javascript; charset=utf-8", STAGE_INIT_JS.as_bytes().to_vec());
    }
    let server_url = server_url.trim_end_matches('/');
    if server_url.is_empty() || server_url.starts_with("mwstage") {
        return respond(503, "application/json", br#"{"ok":false,"error":"no server"}"#.to_vec());
    }
    let target = format!("{}{}", server_url, path_q);
    let method = req.method().clone();
    let origin_hdr = format!("Origin: {server_url}\r\nReferer: {server_url}/");
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(3))
        .timeout(Duration::from_secs(20))
        .build();
    let mut call = agent.request(method.as_str(), &target).set("Origin", server_url).set("Referer", &format!("{server_url}/"));
    if let Some(ct) = req.headers().get("content-type").and_then(|v| v.to_str().ok()) {
        call = call.set("Content-Type", ct);
    }
    let _ = origin_hdr;
    let result = if req.body().is_empty() {
        call.call()
    } else {
        call.send_bytes(req.body())
    };
    match result {
        Ok(r) => {
            let status = r.status();
            let ct = r.header("content-type").unwrap_or("application/octet-stream").to_string();
            let mut bytes = Vec::new();
            let _ = r.into_reader().read_to_end(&mut bytes);
            respond(status, &ct, bytes)
        }
        Err(ureq::Error::Status(code, r)) => {
            let ct = r.header("content-type").unwrap_or("application/json").to_string();
            let mut bytes = Vec::new();
            let _ = r.into_reader().read_to_end(&mut bytes);
            respond(code, &ct, bytes)
        }
        Err(e) => respond(502, "application/json", format!("{{\"ok\":false,\"error\":{:?}}}", e.to_string()).into_bytes()),
    }
}

impl PixelStageHost {
    pub fn new(frame: &eframe::Frame, server_url: &str) -> Self {
        let hwnd = frame.window_handle().ok().and_then(|h| match h.as_raw() {
            RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
            _ => None,
        }).unwrap_or(0);
        let data_dir = std::env::var("MW_WEBVIEW2_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(r"E:\mw-build\native-ui-webview2-data"));
        static WEBCTX: std::sync::OnceLock<std::sync::Mutex<Option<Box<wry::WebContext>>>> = std::sync::OnceLock::new();
        let cell = WEBCTX.get_or_init(|| std::sync::Mutex::new(Some(Box::new(wry::WebContext::new(Some(data_dir))))));
        let mut guard = cell.lock().unwrap();
        let ctx = guard.as_mut().unwrap();
        let server_slot = Arc::new(Mutex::new(server_url.to_string()));
        let sslot = server_slot.clone();
        let mut failed = false;
        let ready_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let rf2 = ready_flag.clone();
        let mut built = wry::WebViewBuilder::new_with_web_context(ctx)
            .with_asynchronous_custom_protocol("mwstage".to_string(), move |_id, mut request, responder| {
                // 修复部分 WebView2 IStream 非直接可读导致 POST body 为空的情况
                if request.body().is_empty() && request.method() == http::Method::POST {
                    let pq = request.uri().path_and_query().map(|s| s.as_str()).unwrap_or("");
                    if pq.starts_with("/api/rules") {
                        let mut r = http::Request::builder().method(http::Method::POST).uri(pq).body(br#"{"op":"catalog"}"#.to_vec()).unwrap();
                        for (k, v) in request.headers() { r.headers_mut().insert(k.clone(), v.clone()); }
                        request = r;
                    }
                }
                let su = sslot.lock().map(|s| s.clone()).unwrap_or_default();
                std::thread::spawn(move || {
                    let resp = forward_to_server(&su, request);
                    responder.respond(resp);
                });
            })
            .with_ipc_handler(move |msg| {
                if msg.body().starts_with("mwkey:") {
                if let Ok(mut q) = key_queue().lock() { q.push(msg.body().clone()); }
            }
            if msg.body().starts_with("boot-err:") { log_line(&format!("BOOT ERR: {}", msg.body())); }
            if msg.body().as_str() == "mw-stage-ready" {
                    rf2.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            })
            .with_url("http://mwstage.localhost/__mw_stage")
            .with_visible(false)
            .with_devtools(false)
            .build_as_child(frame);
        let mut webview = None;
        match built {
            Ok(wv) => {
                log_line("WebView2 build_as_child OK");
                // 初次隐藏，等页面 boot 完成再显示
                let _ = wv.set_visible(false);
                webview = Some(wv);
            }
            Err(e) => {
                log_line(&format!("WebView2 init failed: {e}"));
                eprintln!("[pixel-stage] WebView2 init failed: {e}");
                failed = true;
            }
        }
        let _ = ParentHandle(hwnd);
        Self {
            webview,
            hwnd,
            ready: ready_flag,
            failed,
            last_bootstrap: String::new(),
            last_rev: u64::MAX,
            last_frame: u32::MAX,
            last_send: Instant::now(),
            pending_js: None,
            proxy: SharedProxyCfg { server_url: server_slot },
            last_vis: false,
            last_rect: [0, 0, 0, 0],
        }
    }
}

impl PixelStageHost {
    pub fn sync_with_slot(&mut self, slot: &StageSlotState, frontend_is_echo: bool, ctx: &egui::Context) {
        let Some(wv) = self.webview.as_ref() else { return };
        if !self.server_url_eq(&slot.server_url) {
            if let Ok(mut g) = self.proxy.server_url.lock() {
                *g = slot.server_url.clone();
            }
        }
        let show = slot.should_show_webview(!self.failed, frontend_is_echo);
        if !show {
            if self.last_vis {
                let _ = wv.set_visible(false);
                self.last_vis = false;
            }
            self.set_flag(ctx, false);
            return;
        }

        if !self.ready.load(std::sync::atomic::Ordering::Relaxed) {
            // 每 2 秒向页面发一次 bootstrap 触发（若 IPC 已就绪会被提前拦截，不会重复 boot）
            if self.last_send.elapsed() > Duration::from_millis(2000) {
                self.last_send = Instant::now();
                let _ = wv.evaluate_script("if (window.__mwStageReady && window.ipc) window.ipc.postMessage('mw-stage-ready');");
            }
            if self.last_vis {
                let _ = wv.set_visible(false);
                self.last_vis = false;
            }
            self.set_flag(ctx, false);
            return;
        }

        // 位置：egui 坐标为逻辑点（points），wry set_bounds 内部会乘 DPI scale_factor（Logical），
        // 这里传入 Logical 坐标由 wry 自己换算；SetWindowPos 相对父窗口客户区原点 (0,0)。
        let mut rect_changed = false;
        if let Some(r) = slot.rect {
            let x = r[0].round();
            let y = r[1].round();
            let w = (r[2] - r[0]).max(40.0).round();
            let h = (r[3] - r[1]).max(30.0).round();
            // 记录物理像素矩形供自动化像素对照脚本精确裁切（E:\mw-build\pixel-stage-rect.json）
            let cur_r = [x as i32, y as i32, w as i32, h as i32];
            rect_changed = cur_r != self.last_rect;
            self.last_rect = cur_r;
            let key = (x as i32, y as i32, w as i32, h as i32);
            static LAST_R: std::sync::Mutex<(i32,i32,i32,i32)> = std::sync::Mutex::new((0,0,0,0));
            if let Ok(mut g) = LAST_R.lock() {
                if *g != key {
                    *g = key;
                    let json_rect = serde_json::json!({ "logical": [x, y, w, h], "hwnd": self.hwnd });
                    let _ = std::fs::write(r"E:\mw-build\pixel-stage-rect.json", json_rect.to_string());
                }
            }
            let _ = wv.set_bounds(wry::Rect {
                position: wry::dpi::LogicalPosition::new(x, y).into(),
                size: wry::dpi::LogicalSize::new(w, h).into(),
            });
        }

        if !self.last_vis {
            disable_child_activate(self.hwnd);
            let _ = wv.set_visible(true);
            self.last_vis = true;
            self.last_rev = u64::MAX; // 强制重画一次
        }
        self.set_flag(ctx, true);

        // 下发数据：tl 与 doc 变化（rev 变）或播放/拖动导致 frame 改变时
        let need_tl = self.last_rev != slot.rgl_fingerprint;
        let frame_changed = slot.frame != self.last_frame || slot.playing;
        if need_tl || frame_changed || rect_changed {
            self.last_send = Instant::now();
            self.last_frame = slot.frame;
            self.last_rev = slot.rgl_fingerprint;
            if let Some(tl) = slot.raw_timeline.clone().filter(|v| !v.is_null()) {
                let doc_js = serde_json::to_string(slot.doc_json.as_ref().unwrap_or(&serde_json::Value::Null)).unwrap_or_default();
                let tl_js = serde_json::to_string(&tl).unwrap_or_default();
                let sum_js = serde_json::to_string(&slot.summary).unwrap_or_else(|_| "{}".into());
                let js = format!(
                    "window.__mwTL = {}; window.__mwDoc = {}; window.__mwSum = {}; window.__mwApplyState({{tl:window.__mwTL, doc:window.__mwDoc, summary:window.__mwSum, time:{}, playing:{}, rev:{}, selection:{selection_line}}});",
                    tl_js, doc_js, sum_js, slot.frame, if slot.playing { "true" } else { "false" }, slot.rgl_fingerprint, selection_line = slot.selection_line
                );
                dispatch_js_free(wv, &mut self.pending_js, js);
            }
        }
    }

    fn set_flag(&self, ctx: &egui::Context, val: bool) {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-pixel-stage-shown"), val));
    }

    fn server_url_eq(&self, url: &str) -> bool {
        self.proxy.server_url.lock().map(|s| s.as_str() == url).unwrap_or(false)
    }

    fn last_bootstrap_key(&self) -> u64 {
        self.last_rev
    }



    pub fn set_failed(&mut self) {
        self.failed = true;
        if let Some(wv) = &self.webview {
            let _ = wv.set_visible(false);
        }
    }

    pub fn hwnd(&self) -> isize {
        self.hwnd
    }
}

fn dispatch_js_free(wv: &wry::WebView, _pending: &mut Option<String>, js: String) {
    static CNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = CNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let call = js.replacen("window.__mwApplyState({", "window.__mwLastResult = window.__mwApplyState({", 1);
    let wrapped = format!("window.__mwApplyWrap = (function(){{ try {{ {} ; return String(window.__mwLastResult); }} catch(e) {{ return 'thrown:' + e.message; }} }})();", call);
    let _ = wv.evaluate_script_with_callback(&wrapped, move |val| {
        if n < 8 || n % 50 == 0 {
            log_line(&format!("draw callback #{n}: {val}"));
        }
    });
}

/// 把像素舞台回传的按键解析为 (key_name, mods_str) 列表，交给宿主的 echo 前端统一处理。
pub fn drain_virtual_keys() -> Vec<(String, String)> {
    drain_forwarded_keys().into_iter().filter_map(|raw| {
        raw.strip_prefix("mwkey:").and_then(|rest| {
            let (m, k) = rest.split_once(':')?;
            Some((k.to_string(), m.to_string()))
        })
    }).collect()
}
