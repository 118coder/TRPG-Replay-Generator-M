//! 唯一的桌面宿主。服务与原生 WebView 在同一进程，关闭窗口即停止服务。
#![windows_subsystem = "windows"]

use std::{net::TcpListener, path::PathBuf};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

mod updater;
#[cfg(feature = "embedded-frontend")]
mod embedded;

use tauri_plugin_dialog::DialogExt;

/// 把原生筛选器字符串（`名称 (*.png;*.jpg)|*.png;*.jpg|所有文件 (*.*)|*.*`）解析成 rfd 所需的扩展名列表。
fn filter_groups(raw: &str) -> Vec<(String, Vec<String>)> {
    let parts: Vec<&str> = raw.split('|').collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < parts.len() {
        let name = parts[i].trim();
        let mut exts: Vec<String> = Vec::new();
        for pat in parts[i + 1].split(';') {
            let p = pat.trim();
            if p == "*.*" || p == "*" {
                exts.clear();
                exts.push("*".to_string());
                break;
            }
            if let Some(ext) = p.strip_prefix("*.") {
                let ext = ext.trim_start_matches('.');
                if !ext.is_empty() {
                    exts.push(ext.to_string());
                }
            }
        }
        if !name.is_empty() && !exts.is_empty() {
            out.push((name.to_string(), exts));
        }
        i += 2;
    }
    out
}

/// 弹出系统原生文件选择框（资源管理器），返回选中的绝对路径。
/// 运行在 Tauri 宿主进程内（rfd/IFileOpenDialog），毫秒级打开，不再每次启动 PowerShell。
/// `kind`: image | audio | font | any；`multiple`: 是否多选。
#[tauri::command]
async fn pick_files(
    app: tauri::AppHandle,
    kind: String,
    multiple: bool,
    title: Option<String>,
    filter: Option<String>,
    initial_dir: Option<String>,
    default_name: Option<String>,
) -> Vec<String> {
    // app.dialog().file() 本身就是 FileDialogBuilder，无需 begin()。
    // 官方推荐：在 #[tauri::command] async fn 里用 blocking_* 版本（运行于阻塞线程池）。
    let mut b = app.dialog().file();
    let fallback_title = match kind.as_str() {
        "image" => "选择图片",
        "audio" => "选择音频",
        "font" => "选择字体",
        _ => "选择文件",
    };
    b = b.set_title(
        title
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| fallback_title.to_string()),
    );
    let groups = filter
        .as_deref()
        .map(filter_groups)
        .unwrap_or_default();
    if !groups.is_empty() {
        for (name, exts) in &groups {
            let refs: Vec<&str> = exts.iter().map(String::as_str).collect();
            b = b.add_filter(name.clone(), &refs);
        }
    } else {
        b = match kind.as_str() {
            "image" => b.add_filter("图片", &["png", "jpg", "jpeg", "webp", "gif", "bmp"]),
            "audio" => b.add_filter(
                "音频",
                &[
                    "mp3", "wav", "flac", "ogg", "m4a", "m4b", "aac", "opus", "wma", "aiff", "aif",
                ],
            ),
            "font" => b.add_filter("字体", &["ttf", "otf", "ttc"]),
            _ => b,
        };
    }
    if let Some(raw) = initial_dir.filter(|s| !s.trim().is_empty()) {
        let cleaned = raw.trim().trim_matches('"');
        let p = PathBuf::from(cleaned);
        let target = if p.is_dir() {
            Some(p)
        } else if p.is_file() {
            p.parent().map(|pp| pp.to_path_buf())
        } else {
            p.parent().filter(|pp| pp.is_dir()).map(|pp| pp.to_path_buf())
        };
        if let Some(dir) = target {
            b = b.set_directory(dir);
        }
    }
    if let Some(name) = default_name.filter(|s| !s.trim().is_empty()) {
        b = b.set_file_name(name.trim());
    }
    let paths: Vec<PathBuf> = if kind == "dir" {
        b.blocking_pick_folder()
            .and_then(|p| p.into_path().ok()).into_iter().collect()
    } else if multiple {
        b.blocking_pick_files().unwrap_or_default()
            .into_iter().filter_map(|p| p.into_path().ok()).collect()
    } else {
        b.blocking_pick_file()
            .and_then(|p| p.into_path().ok()).into_iter().collect()
    };
    paths.into_iter().map(|p| p.to_string_lossy().into_owned()).collect()
}

/// 弹出系统原生「另存为」对话框，返回用户选中的绝对路径；取消返回 None。
#[tauri::command]
async fn pick_save_file(
    app: tauri::AppHandle,
    title: Option<String>,
    filter: Option<String>,
    initial_dir: Option<String>,
    default_name: Option<String>,
) -> Option<String> {
    let mut b = app.dialog().file();
    b = b.set_title(
        title
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "保存文件".to_string()),
    );
    let groups = filter
        .as_deref()
        .map(filter_groups)
        .unwrap_or_default();
    if !groups.is_empty() {
        for (name, exts) in &groups {
            let refs: Vec<&str> = exts.iter().map(String::as_str).collect();
            b = b.add_filter(name.clone(), &refs);
        }
    }
    if let Some(raw) = initial_dir.filter(|s| !s.trim().is_empty()) {
        let cleaned = raw.trim().trim_matches('"');
        let p = PathBuf::from(cleaned);
        let target = if p.is_dir() {
            Some(p)
        } else if p.is_file() {
            p.parent().map(|pp| pp.to_path_buf())
        } else {
            p.parent().filter(|pp| pp.is_dir()).map(|pp| pp.to_path_buf())
        };
        if let Some(dir) = target {
            b = b.set_directory(dir);
        }
    }
    if let Some(name) = default_name.filter(|s| !s.trim().is_empty()) {
        b = b.set_file_name(name.trim());
    }
    b.blocking_save_file()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}

/// 检查是否有新版本（只读，不下载，放到阻塞线程池避免卡住桌面界面）。
#[tauri::command]
async fn update_check() -> updater::UpdateInfo {
    match tauri::async_runtime::spawn_blocking(updater::check).await {
        Ok(info) => info,
        Err(e) => updater::failure(format!("检查更新任务异常 {e}")),
    }
}

/// 仅准备更新。前端确认工作区仍已保存后才允许退出。
#[tauri::command]
async fn update_install(ticket: String) -> Result<String, String> {
    #[cfg(windows)]
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join(".webview-slots"))) {
        // 当前窗口本身持有一个槽。先提示用户，避免下载后才因其他窗口占用而退出。
        let active = (1..=64).map(|n| dir.join(format!("slot-{n}.lock")))
            .filter(|p| p.is_file() && try_lock_exclusive(p).is_none())
            .take(2).count();
        if active > 1 {
            return Err("请先保存并关闭其他回声工坊：M 窗口，再点更新。".into());
        }
    }
    tauri::async_runtime::spawn_blocking(move || updater::install(ticket))
        .await
        .map_err(|e| format!("更新任务异常 {e}"))?
}

#[tauri::command]
fn update_quit(app: tauri::AppHandle, cancel: bool) -> Result<(), String> {
    updater::finish(cancel)?;
    if !cancel {
        app.exit(0);
    }
    Ok(())
}

/// 当前产品版本 / 运行形态。
#[tauri::command]
fn update_state() -> serde_json::Value {
    serde_json::json!({
        "version": updater::current_version(),
        "installKind": updater::detect_install_kind(),
    })
}

struct RuntimeGuard { _handle: Option<std::fs::File> }

struct InstanceSlot {
    index: usize,
    _lock: Option<std::fs::File>,
}

/* ---------------- 工程保存位置 ----------------
 * 默认放在程序同目录的 projects/（单文件版和便携版一样，跟着程序走，不占 C 盘）；
 * 玩家在「设置 → 通用 → 工程保存位置」改了目录后，记录在配置基目录的 settings.json（projectsDir 字段），
 * 下次启动（改完立即重启）优先用它。配置基目录：单文件版在本机应用数据目录（exe 可能在只读目录），便携版在程序目录。
 * 若自定义目录或程序目录都不可写，再回退到本机应用数据目录的 projects/。 */

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn read_projects_dir_config(base: &std::path::Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(base.join("settings.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let raw = v
        .get("projectsDir")
        .and_then(|x| x.as_str())?
        .trim()
        .trim_matches('"')
        .to_string();
    (!raw.is_empty()).then(|| PathBuf::from(raw))
}

fn resolve_projects_dir(
    custom: Option<PathBuf>,
    near: &std::path::Path,
    fallback: Option<&std::path::Path>,
) -> PathBuf {
    if let Some(c) = custom {
        if std::fs::create_dir_all(&c).is_ok() {
            return c;
        }
    }
    if std::fs::create_dir_all(near).is_ok() {
        return near.to_path_buf();
    }
    if let Some(fb) = fallback {
        let p = fb.join("projects");
        if std::fs::create_dir_all(&p).is_ok() {
            return p;
        }
    }
    near.to_path_buf()
}

/// 当前工程保存位置；`custom` 为自定义目录（没有设置时为 null），`defaultDir` 是程序同目录默认值。
#[tauri::command]
fn projects_location(app: tauri::AppHandle) -> serde_json::Value {
    let exe = exe_dir();
    let near = exe.join("projects");
    let app_data = app.path().app_local_data_dir().ok();
    let base = {
        #[cfg(feature = "embedded-frontend")]
        {
            app_data.clone().unwrap_or_else(|| exe.clone())
        }
        #[cfg(not(feature = "embedded-frontend"))]
        {
            exe.clone()
        }
    };
    let custom = read_projects_dir_config(&base);
    let dir = resolve_projects_dir(custom.clone(), &near, app_data.as_deref());
    serde_json::json!({
        "dir": dir.to_string_lossy(),
        "defaultDir": near.to_string_lossy(),
        "custom": custom.map(|c| c.to_string_lossy().to_string()),
        "configPath": base.join("settings.json").to_string_lossy(),
    })
}

/// 写入自定义工程目录；传空字符串表示恢复默认（删掉 projectsDir）。写入后由前端调用 restart_app 重启生效。
#[tauri::command]
fn set_projects_dir(app: tauri::AppHandle, dir: String) -> Result<serde_json::Value, String> {
    let exe = exe_dir();
    let near = exe.join("projects");
    let app_data = app.path().app_local_data_dir().ok();
    let base = {
        #[cfg(feature = "embedded-frontend")]
        {
            app_data.clone().unwrap_or_else(|| exe.clone())
        }
        #[cfg(not(feature = "embedded-frontend"))]
        {
            exe.clone()
        }
    };
    let cfg = base.join("settings.json");
    let trimmed = dir.trim().trim_matches('"').trim().to_string();
    let mut v: serde_json::Value = std::fs::read_to_string(&cfg)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .filter(|x: &serde_json::Value| x.is_object())
        .unwrap_or_else(|| serde_json::json!({}));
    if trimmed.is_empty() {
        if let Some(o) = v.as_object_mut() {
            o.remove("projectsDir");
        }
    } else {
        let p = PathBuf::from(&trimmed);
        if !p.is_absolute() {
            return Err("请选择完整路径的文件夹".into());
        }
        std::fs::create_dir_all(&p).map_err(|e| format!("无法创建目录：{e}"))?;
        v["projectsDir"] = serde_json::json!(trimmed);
    }
    if let Some(parent) = cfg.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(
        &cfg,
        serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("写入设置失败：{e}"))?;
    let out = resolve_projects_dir(read_projects_dir_config(&base), &near, app_data.as_deref());
    Ok(serde_json::json!({ "ok": true, "dir": out.to_string_lossy() }))
}

/// 在系统文件管理器里打开目录（工程保存位置用）。
#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    let p = PathBuf::from(path.trim());
    if !p.is_dir() {
        return Err("目录不存在".into());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&p)
            .spawn()
            .map_err(|e| format!("无法打开文件夹：{e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&p)
            .spawn()
            .map_err(|e| format!("无法打开文件夹：{e}"))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&p)
            .spawn()
            .map_err(|e| format!("无法打开文件夹：{e}"))?;
    }
    Ok(())
}

/// 改完工程目录后重启程序（系统新进程重新读取 settings.json）。
#[tauri::command]
fn restart_app(app: tauri::AppHandle) -> serde_json::Value {
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        handle.restart();
    });
    serde_json::json!({ "ok": true })
}

#[cfg(windows)]
fn try_lock_exclusive(path: &std::path::Path) -> Option<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(path)
        .ok()
}

#[cfg(not(windows))]
fn try_lock_exclusive(path: &std::path::Path) -> Option<std::fs::File> {
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(path)
        .ok()
}

/// 为每个并发桌面实例分配独立锁与 WebView2 数据目录（允许真正多开，互不抢锁）。
/// 首个实例复用 `.webview` 以保留既有设置/缓存；第 2+ 实例使用 `.webview-slots/instance-N`。
fn acquire_instance_slot(data: &std::path::Path, smoke: bool) -> (InstanceSlot, PathBuf) {
    if smoke {
        let slots = data.join(".webview-selfcheck");
        let _ = std::fs::create_dir_all(&slots);
        let dir = slots.join(format!("pid-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        for n in 1..=32 {
            let lock_path = slots.join(format!("slot-{n}.lock"));
            if let Some(f) = try_lock_exclusive(&lock_path) {
                return (
                    InstanceSlot { index: n, _lock: Some(f) },
                    dir,
                );
            }
        }
        return (InstanceSlot { index: 1, _lock: None }, dir);
    }
    let slots = data.join(".webview-slots");
    let _ = std::fs::create_dir_all(&slots);
    for n in 1..=64 {
        let lock_path = slots.join(format!("slot-{n}.lock"));
        if let Some(f) = try_lock_exclusive(&lock_path) {
            let dir = if n == 1 {
                data.join(".webview")
            } else {
                slots.join(format!("instance-{n}"))
            };
            let _ = std::fs::create_dir_all(&dir);
            return (InstanceSlot { index: n, _lock: Some(f) }, dir);
        }
    }
    let fallback = slots.join(format!("pid-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&fallback);
    (InstanceSlot { index: 1, _lock: None }, fallback)
}

fn main() {
    let smoke = std::env::args().any(|a| a == "--self-check");
    let smoke_out = std::env::args_os()
        .skip_while(|a| a != "--self-check-out")
        .nth(1)
        .map(PathBuf::from);
    // 已移除单实例插件限制，支持程序多开；tauri-plugin-single-instance 暂留 Cargo.toml 以保持 --locked 锁文件兼容。
    let result = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![update_check, update_install, update_quit, update_state, pick_files, pick_save_file, projects_location, set_projects_dir, open_path, restart_app])
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let exe = std::env::current_exe()?;
            let dir = exe.parent().ok_or("无法定位程序目录")?;
            let runtime_guard = updater::runtime_guard(dir)?;
            app.manage(RuntimeGuard { _handle: runtime_guard });
            let resource = app.path().resource_dir()?;
            // 单文件版把工程与内嵌前端缓存都放在本机应用数据目录，exe 旁边不产生任何附属文件夹。
            let mut data = {
                #[cfg(feature = "embedded-frontend")]
                { app.path().app_local_data_dir()? }
                #[cfg(not(feature = "embedded-frontend"))]
                { dir.to_owned() }
            };
            #[cfg(feature = "embedded-frontend")]
            let cache = data.join("cache");
            #[cfg(feature = "embedded-frontend")]
            let frontend = {
                // 演示阶段热更新：单文件版优先用外挂前端目录（环境变量 MW_FRONTEND_DIR 或 exe 同级 frontend/），
                // 这样只改前端时替换目录重启即可，无需重编 131MB 的 EXE；都没有时才解压内嵌前端。
                let external = std::env::var_os("MW_FRONTEND_DIR")
                    .map(PathBuf::from)
                    .filter(|p| p.join("index.html").is_file())
                    .or_else(|| {
                        let p = dir.join("frontend");
                        p.join("index.html").is_file().then_some(p)
                    });
                match external {
                    Some(p) => p,
                    None => embedded::ensure_frontend(&cache)?,
                }
            };
            // 单文件版自带 ffmpeg/ffprobe：首次启动解压到缓存，无需玩家安装或配置 PATH。
            #[cfg(feature = "embedded-frontend")]
            let tools = embedded::ensure_tools(&cache)?;
            #[cfg(not(feature = "embedded-frontend"))]
            let frontend = [dir.join("frontend"), resource.join("frontend"), resource.join("_up_/frontend"),
                dir.join("../frontend"), PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend")]
                .into_iter().find(|p| p.join("index.html").is_file()).ok_or("找不到 frontend/index.html")?;
            // 随包内置的 FFmpeg：单文件版在缓存目录，便携版在 exe 同级，安装包在 Tauri resources。
            // 在启动服务线程前写入环境变量，服务端与内核的所有 ffmpeg/ffprobe 调用都会优先用它。
            let tool_dirs = [
                #[cfg(feature = "embedded-frontend")]
                tools,
                dir.to_path_buf(),
                dir.join("resources"),
                resource.clone(),
                resource.join("resources"),
                resource.join("_up_/resources"),
                resource.join("_up_"),
            ];
            for (env_name, file_name) in [("MW_FFMPEG", "ffmpeg.exe"), ("MW_FFPROBE", "ffprobe.exe")] {
                if std::env::var_os(env_name).is_none() {
                    if let Some(p) = tool_dirs.iter().map(|d| d.join(file_name)).find(|p| p.is_file()) {
                        std::env::set_var(env_name, p);
                    }
                }
            }
            if std::fs::create_dir_all(data.join(".webview")).is_err() {
                data = app.path().app_local_data_dir()?;
            }
            // 工程目录：自定义目录（settings.json 的 projectsDir）> 程序同目录 projects > 本机应用数据目录 projects。
            // 单文件版与便携版默认都把工程放在 exe 同目录的 projects/ 下面。
            let app_data = app.path().app_local_data_dir().ok();
            let config_base = data.clone();
            let projects = resolve_projects_dir(
                read_projects_dir_config(&config_base),
                &dir.join("projects"),
                app_data.as_deref(),
            );
            let (slot, webview_dir) = acquire_instance_slot(&data, smoke);
            let slot_index = slot.index;
            // 仅首个运行中的实例清理旧更新临时目录，避免多开时误删另一实例正在下载的更新包。
            if slot_index == 1 && !smoke {
                updater::cleanup();
            }
            app.manage(std::sync::Mutex::new(slot));
            std::fs::create_dir_all(&projects)?;
            let open = std::env::args_os().skip_while(|a| a != "--open").nth(1).map(PathBuf::from);
            // 首个实例优先绑定固定端口 18786（保留同源 localStorage）；后续多开实例自动分配独立空闲端口。
            let listener = TcpListener::bind(("127.0.0.1", 18786))
                .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))?;
            let port = listener.local_addr()?.port();
            std::thread::spawn(move || moworkshop_server::run_on(listener, frontend, projects, open));
            let url = tauri::Url::parse(&format!("http://127.0.0.1:{port}/?desktop=1&tauri=1"))?;
            let title = if slot_index == 1 {
                "回声工坊：M".to_string()
            } else {
                format!("回声工坊：M · 实例 {slot_index}")
            };
            let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title(title).inner_size(1480.0, 880.0).min_inner_size(900.0, 560.0)
                .decorations(false).shadow(true).resizable(true).center().visible(!smoke).focused(!smoke)
                .data_directory(webview_dir)
                .disable_drag_drop_handler() // 使用网页的拖入预告与 HTML5 文件队列
                .on_navigation(move |url| url.scheme() == "http" && url.host_str() == Some("127.0.0.1") && url.port() == Some(port))
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny);
            if smoke {
                // 只在专用自检进程执行，不显示窗口、不编辑或保存项目。
                let path = smoke_out.clone().unwrap_or_else(|| data.join("window-check.txt"));
                builder = builder.on_document_title_changed(|window, value| { if value == "MW_UI_READY" { let _=window.set_title(&value); } }).on_page_load(move |w, event| {
                    if event.event() == tauri::webview::PageLoadEvent::Finished {
                        let w = w.clone(); let path = path.clone();
                        std::thread::spawn(move || {
                            let _ = w.eval("{const check=setInterval(()=>{if(window.MW && MW.Rules?.ready && (MW.S?.tl || MW.Home?.active) && MW.Composer && MW.Atelier && document.querySelector('canvas')){clearInterval(check);document.title='MW_UI_READY'}},100)}");
                            for _ in 0..200 {
                                std::thread::sleep(std::time::Duration::from_millis(150));
                                if w.title().unwrap_or_default() == "MW_UI_READY" { break; }
                            }
                            let ffmpeg = std::env::var("MW_FFMPEG").unwrap_or_default();
                            let ffprobe = std::env::var("MW_FFPROBE").unwrap_or_default();
                            let _ = std::fs::write(path, format!(
                                "{} | windows={} | port={port} | ffmpeg={ffmpeg} | ffprobe={ffprobe}",
                                w.title().unwrap_or_default(),
                                w.app_handle().webview_windows().len()
                            ));
                            w.app_handle().exit(0);
                        });
                    }
                });
            }
            let window = builder.build()?;
            if !smoke {
                if let Some(monitor) = window.current_monitor()? {
                    let s = monitor.size().to_logical::<f64>(monitor.scale_factor());
                    if s.width < 1500.0 || s.height < 960.0 { let _ = window.maximize(); }
                }
            }
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = result {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::fs::write(
                exe.with_file_name("启动异常.txt"),
                format!("回声工坊：M 无法启动：{e}"),
            );
        }
    }
}

