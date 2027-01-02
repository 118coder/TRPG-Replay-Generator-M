//! 设置 → 「语音接口」独立页（1:1 对照 Web `frontend/js/preferences.js` 的 `voicePaneHTML` / `mountVoicePane`）：
//! - 顶部云端连接横幅：未配齐=红底白字红框「本次尚未连接云端语音服务，请注意」；已填待测=黄底提示；测试成功=绿底「云端语音服务已连接（阿里云）」。
//! - 阿里云 3 项 Key（AppKey / AccessKey ID / AccessKey Secret）：大白话说明 + 失焦自动保存到本机配置（natvie-ui 配置目录，绝不写工程/日志）。
//! - Secret 眼睛显隐；试听音色下拉（8 个阿里云音色）；「测试连接并试听」调用服务端 `/api/voice/aliyun-preview`；「清除密钥」。
//! - 「其他云配音 Key（微软 Azure / 腾讯云 · 选填，仅用于离线配音任务）」折叠区，只保存不提供假试听。

use crate::widgets::{self, BtnStyle};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const ALI_VOICES: [(&str, &str); 8] = [
    ("xiaoyun", "小云 · 标准女声"),
    ("ruoxi", "若兮 · 温柔女声"),
    ("sijia", "思佳 · 标准女声"),
    ("siqi", "思琪 · 温柔女声"),
    ("xiaomei", "小美 · 甜美女声"),
    ("xiaogang", "小刚 · 标准男声"),
    ("sicheng", "思诚 · 标准男声"),
    ("ailun", "艾伦 · 悬疑解说"),
];
const CLOUD_WARN: &str = "本次尚未连接云端语音服务，请注意";
const DEFAULT_STATUS: &str = "填齐 3 项后点「测试连接并试听」，听到声音且提示「连接正常」就说明云端能用了。";
const DEFAULT_INTRO: &str = "填下面 3 个 Key 即可用云端音色（只存本机、不写进工程），填完自动保存，再点「测试连接并试听」确认。";
const HELP_APPKEY: &str = "在阿里云「智能语音交互」控制台 →「项目」里新建一个语音项目后获得，是一串约 16 位的字母数字（注意：不是 AccessKey ID）。";
const HELP_AKID: &str = "在阿里云右上角头像 →「AccessKey 管理」中获取或创建，是一串以 LTAI 开头的乱码（约 24 位）。";
const HELP_AKSECRET: &str = "跟上面的 AccessKey ID 同一页生成的那串密钥（约 30 位乱码）。注意：AppKey 和这对 AccessKey 要用同一个阿里云账号下的。";
const PRIVACY_NOTE: &str = "填好以后怎么用：到角色的「选择音源」里选「阿里云」音色即可。云端合成按字符计费；未填 Key 时角色仍可使用电脑自带的本机系统语音。";
const MORE_TITLE: &str = "其他云配音 Key（微软 Azure / 腾讯云 · 选填，仅用于离线配音任务）";
const MORE_HELP: &str = "说明：首页云端状态检测和上面的「测试连接并试听」针对阿里云。下面两家的密钥供配音/离线生成音频时读取；只填它们不会改变首页的云端连接提示。腾讯云新版接口只需 SecretId 和 SecretKey（回声工坊旧版的 AppId 这里不需要）。";
const AZURE_KEY_HELP: &str = "在 Azure 门户「语音服务」→「密钥和终结点」中获取，是一串 32 位乱码。";
const AZURE_REGION_HELP: &str = "开通语音服务时选的服务区域（例如 eastasia、eastus；不填默认 eastasia）。";
const TENCENT_ID_HELP: &str = "在腾讯云控制台「访问管理 → API 密钥管理」获取，是一串约 36 位乱码。";
const TENCENT_KEY_HELP: &str = "与 SecretId 同页生成的那串密钥，约 32 位乱码。";
const TENCENT_REGION_HELP: &str = "例如 ap-guangzhou、ap-shanghai（不填默认 ap-guangzhou）。";

// ============================ 本机密钥存储（不写工程/日志）============================

#[derive(Clone, Default, Debug)]
pub struct VoiceKeys {
    pub appkey: String,
    pub akid: String,
    pub aksecret: String,
    pub azure_key: String,
    pub azure_region: String,
    pub tencent_id: String,
    pub tencent_key: String,
    pub tencent_region: String,
}

impl VoiceKeys {
    pub fn aliyun_ready(&self) -> bool {
        !self.appkey.trim().is_empty() && !self.akid.trim().is_empty() && !self.aksecret.trim().is_empty()
    }
}

fn config_dir() -> PathBuf {
    let p = mw_ui_core::config::default_config_path();
    p.parent().map(|x| x.to_path_buf()).unwrap_or_else(|| PathBuf::from(".moworkshop-native"))
}

/// 本机语音密钥文件：与 `native-ui.json` 同目录的 sidecar `native-ui.voice.json`
/// （不改 `mw-ui-core/config.rs`，也不写工程文件 / 文档 / 日志；程序退出重开仍保留）。
pub fn keys_path() -> PathBuf {
    config_dir().join("native-ui.voice.json")
}

fn keys_cache() -> &'static Mutex<Option<VoiceKeys>> {
    static C: OnceLock<Mutex<Option<VoiceKeys>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
}

fn read_from_disk() -> VoiceKeys {
    let mut k = VoiceKeys::default();
    let Ok(text) = std::fs::read_to_string(keys_path()) else { return k };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return k };
    let s = |p: &serde_json::Value, a: &str, b: &str| p.get(a).and_then(|x| x.get(b)).and_then(|x| x.as_str()).unwrap_or("").to_string();
    k.appkey = s(&v, "aliyun", "appkey");
    k.akid = s(&v, "aliyun", "akid");
    k.aksecret = s(&v, "aliyun", "aksecret");
    k.azure_key = s(&v, "azure", "key");
    k.azure_region = s(&v, "azure", "region");
    k.tencent_id = s(&v, "tencent", "secretId");
    k.tencent_key = s(&v, "tencent", "secretKey");
    k.tencent_region = s(&v, "tencent", "region");
    k
}

pub fn load_keys() -> VoiceKeys {
    if let Ok(g) = keys_cache().lock() {
        if let Some(k) = g.as_ref() {
            return k.clone();
        }
    }
    let k = read_from_disk();
    if let Ok(mut g) = keys_cache().lock() {
        *g = Some(k.clone());
    }
    k
}

pub fn save_keys(k: &VoiceKeys) -> Result<(), String> {
    // 与 Web `saveTtsKeys` 一致：阿里云只保存填齐的 3 项；其他云任一项非空则保存该组。
    let mut root = serde_json::Map::new();
    if k.aliyun_ready() {
        root.insert("aliyun".into(), json!({
            "appkey": k.appkey.trim(),
            "akid": k.akid.trim(),
            "aksecret": k.aksecret.trim(),
        }));
    }
    if !k.azure_key.trim().is_empty() || !k.azure_region.trim().is_empty() {
        root.insert("azure".into(), json!({ "key": k.azure_key.trim(), "region": k.azure_region.trim() }));
    }
    if !k.tencent_id.trim().is_empty() || !k.tencent_key.trim().is_empty() || !k.tencent_region.trim().is_empty() {
        root.insert("tencent".into(), json!({
            "secretId": k.tencent_id.trim(),
            "secretKey": k.tencent_key.trim(),
            "region": k.tencent_region.trim(),
        }));
    }
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(root)).map_err(|e| e.to_string())?;
    let path = keys_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建配置目录失败：{e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text.as_bytes()).map_err(|e| format!("写入本机配置失败：{e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("保存本机配置失败：{e}"))?;
    if let Ok(mut g) = keys_cache().lock() {
        *g = Some(k.clone());
    }
    Ok(())
}

/// 首页右下角语音状态角标依据：阿里云 3 项 Key 是否已配齐（与 Web `ttsKeys().aliyun` 判定一致）。
pub fn aliyun_ready() -> bool {
    load_keys().aliyun_ready()
}

pub fn any_keys_saved() -> bool {
    let k = load_keys();
    k.aliyun_ready()
        || !k.azure_key.trim().is_empty()
        || !k.tencent_id.trim().is_empty()
        || !k.tencent_key.trim().is_empty()
}

// ============================ 试听播放（WAV → 系统播放器，不引入新 crate）============================

fn preview_child() -> &'static Mutex<Option<std::process::Child>> {
    static C: OnceLock<Mutex<Option<std::process::Child>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
}

fn stop_preview() {
    if let Ok(mut g) = preview_child().lock() {
        if let Some(mut ch) = g.take() {
            let _ = ch.kill();
            let _ = ch.wait();
        }
    }
}

fn preview_tmp_path() -> PathBuf {
    std::env::temp_dir().join("moworkshop-native-voice-preview.wav")
}

fn play_wav(bytes: &[u8]) -> bool {
    stop_preview();
    let path = preview_tmp_path();
    if std::fs::write(&path, bytes).is_err() {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        let ps = format!(
            "$p = New-Object Media.SoundPlayer '{}'; $p.PlaySync()",
            path.to_string_lossy().replace('\'', "''")
        );
        let child = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        if let Ok(ch) = child {
            if let Ok(mut g) = preview_child().lock() {
                *g = Some(ch);
            }
            return true;
        }
        false
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

fn decode_base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits = 0u32;
    for b in s.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return None,
        } as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

fn voice_short(id: &str) -> &str {
    ALI_VOICES
        .iter()
        .find(|(v, _)| *v == id)
        .map(|(_, l)| l.split(" · ").next().unwrap_or(l))
        .unwrap_or(id)
}

fn voice_label(id: &str) -> String {
    ALI_VOICES
        .iter()
        .find(|(v, _)| *v == id)
        .map(|(_, l)| l.to_string())
        .unwrap_or_else(|| id.to_string())
}

// ============================ 页内状态 ============================

#[derive(Clone)]
struct VoiceUi {
    loaded: bool,
    appkey: String,
    akid: String,
    aksecret: String,
    show_secret: bool,
    voice_idx: usize,
    voice_list_open: bool,
    status: String,
    banner: String, // offline | pending | online
    sub: String,
    tested_ok: bool,
    show_other: bool,
    azure_key: String,
    azure_region: String,
    show_azure: bool,
    tencent_id: String,
    tencent_key: String,
    tencent_region: String,
    show_tencent: bool,
}

impl Default for VoiceUi {
    fn default() -> Self {
        Self {
            loaded: false,
            appkey: String::new(),
            akid: String::new(),
            aksecret: String::new(),
            show_secret: false,
            voice_idx: 0,
            voice_list_open: false,
            status: DEFAULT_STATUS.to_string(),
            banner: "offline".to_string(),
            sub: "未连接云端语音服务".to_string(),
            tested_ok: false,
            show_other: false,
            azure_key: String::new(),
            azure_region: String::new(),
            show_azure: false,
            tencent_id: String::new(),
            tencent_key: String::new(),
            tencent_region: String::new(),
            show_tencent: false,
        }
    }
}

impl VoiceUi {
    fn fill_from(&mut self, k: &VoiceKeys) {
        self.appkey = k.appkey.clone();
        self.akid = k.akid.clone();
        self.aksecret = k.aksecret.clone();
        self.azure_key = k.azure_key.clone();
        self.azure_region = k.azure_region.clone();
        self.tencent_id = k.tencent_id.clone();
        self.tencent_key = k.tencent_key.clone();
        self.tencent_region = k.tencent_region.clone();
        self.loaded = true;
        let ready = k.aliyun_ready();
        self.tested_ok = false;
        if ready {
            self.banner = "pending".into();
            self.sub = "已配置 Key · 待测试确认".into();
        } else {
            self.banner = "offline".into();
            self.sub = "未连接云端语音服务".into();
        }
    }

    fn keys_draft(&self) -> VoiceKeys {
        VoiceKeys {
            appkey: self.appkey.trim().to_string(),
            akid: self.akid.trim().to_string(),
            aksecret: self.aksecret.trim().to_string(),
            azure_key: self.azure_key.trim().to_string(),
            azure_region: self.azure_region.trim().to_string(),
            tencent_id: self.tencent_id.trim().to_string(),
            tencent_key: self.tencent_key.trim().to_string(),
            tencent_region: self.tencent_region.trim().to_string(),
        }
    }
}

fn ui_id() -> egui::Id {
    egui::Id::new("mw-settings-voice-ui")
}

fn save_and_sync(u: &mut VoiceUi) {
    let keys = u.keys_draft();
    if let Err(e) = save_keys(&keys) {
        u.status = format!("保存本机配置失败：{e}");
        return;
    }
    let ready = keys.aliyun_ready();
    if ready {
        u.banner = "pending".into();
        u.sub = "已配置 Key · 待测试确认".into();
        u.status = "已自动保存到本机。点「测试连接并试听」确认连接。".into();
        u.tested_ok = false;
    } else if u.appkey.trim().is_empty() && u.akid.trim().is_empty() && u.aksecret.trim().is_empty() {
        u.banner = "offline".into();
        u.sub = "未连接云端语音服务".into();
        u.status = "密钥已清空，当前使用本机系统语音。".into();
        u.tested_ok = false;
    } else {
        u.banner = "offline".into();
        u.sub = "未连接云端语音服务".into();
        u.status = "还差一项或两项没填完整：三项都填齐后才会启用云端密钥。".into();
        u.tested_ok = false;
    }
}

/// 保存其他云分组（azure / tencent），不影响阿里云横幅/首页状态。
fn save_other_group(u: &mut VoiceUi, group: &str) {
    let mut keys = load_keys();
    if group == "azure" {
        if u.azure_key.trim().is_empty() && u.azure_region.trim().is_empty() {
            keys.azure_key.clear();
            keys.azure_region.clear();
        } else {
            keys.azure_key = u.azure_key.trim().to_string();
            keys.azure_region = u.azure_region.trim().to_string();
        }
    } else {
        if u.tencent_id.trim().is_empty() && u.tencent_key.trim().is_empty() && u.tencent_region.trim().is_empty() {
            keys.tencent_id.clear();
            keys.tencent_key.clear();
            keys.tencent_region.clear();
        } else {
            keys.tencent_id = u.tencent_id.trim().to_string();
            keys.tencent_key = u.tencent_key.trim().to_string();
            keys.tencent_region = u.tencent_region.trim().to_string();
        }
    }
    if let Err(e) = save_keys(&keys) {
        u.status = format!("保存本机配置失败：{e}");
    }
}

// ============================ 自绘控件 ============================

fn wrap_h(ui: &Ui, text: &str, size: f32, max_w: f32) -> f32 {
    let fid = widgets::font(size);
    let mut total = 0.0;
    for para in text.split('\n') {
        let g = ui.painter().layout(para.to_owned(), fid.clone(), Color32::WHITE, max_w.max(24.0));
        total += g.size().y.max(size * 1.55);
    }
    total
}

fn draw_wrapped_clip(ui: &Ui, clip: Rect, x: f32, y: f32, w: f32, text: &str, size: f32, color: Color32) -> f32 {
    widgets::draw_wrapped(ui, clip, Pos2::new(x, y), w, text, size, color, size * 1.55)
}

/// v3 输入框（mac 白底细边 / studio 暗内凹 / echo 白底），支持 password 与右侧眼睛。
fn v3_input(
    ui: &mut Ui,
    t: &Tokens,
    clip: Rect,
    rect: Rect,
    id: impl std::hash::Hash,
    value: &mut String,
    hint: &str,
    password: bool,
    eye: Option<(bool, &'static str)>,
) -> (egui::Response, bool) {
    let eye_w = if eye.is_some() { 30.0 } else { 0.0 };
    let p = ui.painter().with_clip_rect(clip);
    let rad = t.r(1);
    p.rect_filled(rect, rad, t.field_bg);
    p.rect_stroke(rect.shrink(0.5), rad, Stroke::new(1.0, t.field_border));
    let inner = Rect::from_min_max(Pos2::new(rect.left() + 8.0, rect.top() + 3.0), Pos2::new(rect.right() - 4.0 - eye_w, rect.bottom() - 3.0));
    let mut te = egui::TextEdit::singleline(value)
        .id(egui::Id::new(("mw-v3-input", &id)))
        .frame(false)
        .font(widgets::font(t.f(2)))
        .text_color(t.fg1)
        .hint_text(egui::RichText::new(hint).color(t.fg3).size(t.f(2)))
        .margin(egui::Margin::symmetric(0.0, 1.0))
        .desired_width(inner.width());
    if password {
        te = te.password(true);
    }
    let resp = widgets::hosted(ui, inner, |ui| ui.add(te));
    if resp.has_focus() {
        ui.painter().with_clip_rect(clip).rect_stroke(rect.shrink(0.5), rad, Stroke::new(1.0, t.accent));
        if t.skin.is_macos() {
            ui.painter().with_clip_rect(clip).rect_stroke(rect.expand(2.0), rad + 2.0, Stroke::new(1.5, t.focus));
        }
    }
    let mut eye_clicked = false;
    if let Some((show, label)) = eye {
        let er = Rect::from_min_size(Pos2::new(rect.right() - 28.0, rect.center().y - 13.0), Vec2::splat(26.0));
        let eresp = ui.interact(er, ui.id().with(("v3-eye", &id)), Sense::click());
        let ep = ui.painter().with_clip_rect(clip);
        if eresp.hovered() {
            ep.rect_filled(er, t.r(1), t.hover);
        }
        let icon = if show { "eye-off" } else { "eye" };
        let col = if eresp.hovered() { t.fg1 } else { t.fg3 };
        crate::svgicon::draw(&ep, Rect::from_center_size(er.center(), Vec2::splat(16.0)), icon, col, 1.7);
        let eresp = eresp.on_hover_text(label);
        if eresp.clicked() {
            eye_clicked = true;
        }
    }
    (resp, eye_clicked)
}

fn draw_field_label_help(ui: &Ui, clip: Rect, t: &Tokens, x: f32, y: f32, w: f32, label: &str, help: &str) -> f32 {
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 20.0)), label, t.f(3), t.fg1, Align2::LEFT_CENTER);
    let help_h = if help.is_empty() { 0.0 } else { draw_wrapped_clip(ui, clip, x, y + 20.0, w, help, t.f(1), t.fg3) };
    y + 20.0 + help_h + 3.0
}

fn vc_field_h(ui: &Ui, help: &str, w: f32) -> f32 {
    20.0 + if help.is_empty() { 0.0 } else { wrap_h(ui, help, 11.0, w) } + 3.0 + 32.0 + 12.0
}

// ============================ 页面绘制 ============================

/// 绘制「语音接口」页，返回内容总高度（供设置弹窗右栏滚动计算）。
pub fn draw_page(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect) -> f32 {
    let clip = ui.clip_rect();
    let eid = ui_id();
    let mut u: VoiceUi = ui.ctx().data(|d| d.get_temp::<VoiceUi>(eid)).unwrap_or_default();
    if !u.loaded {
        let keys = load_keys();
        u.fill_from(&keys);
        if keys.aliyun_ready() {
            u.status = "已在本机保存了阿里云 3 项 Key。点「测试连接并试听」确认连接。".into();
        }
    }

    let x0 = rect.left();
    let w = rect.width();
    let mut y = rect.top();

    // ---------- 顶部云端连接横幅 ----------
    let (b_bg, b_fg, b_line, b_txt): (Color32, Color32, Color32, &str) = match u.banner.as_str() {
        "online" => (t.ok_banner_bg, t.danger_banner_ink, t.ok_banner_line, "云端语音服务已连接（阿里云）"),
        "pending" => (t.warn_soft, t.fg1, t.line2, "已填好阿里云 3 项 Key，点下方「测试连接并试听」确认能否连上"),
        _ => (t.danger_banner_bg, t.danger_banner_ink, t.danger_banner_line, CLOUD_WARN),
    };
    let br = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 30.0));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(br, t.r(1), b_bg);
        p.rect_stroke(br.shrink(0.5), t.r(1), Stroke::new(1.5, b_line));
    }
    widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(br.left() + 12.0, br.top()), Pos2::new(br.right() - 12.0, br.bottom())), b_txt, t.f(2), b_fg, Align2::LEFT_CENTER);
    y += 30.0 + 9.0;

    // ---------- 阿里云供应商卡片 ----------
    let pad = 14.0;
    let cw = (w - pad * 2.0).max(120.0);
    let intro_h = wrap_h(ui, DEFAULT_INTRO, 12.0, cw);
    let help_appkey_h = wrap_h(ui, HELP_APPKEY, 11.0, cw);
    let help_akid_h = wrap_h(ui, HELP_AKID, 11.0, cw);
    let help_secret_h = wrap_h(ui, HELP_AKSECRET, 11.0, cw);
    let status_h = wrap_h(ui, &u.status, 11.0, cw);
    let privacy_h = wrap_h(ui, PRIVACY_NOTE, 11.0, cw);
    let field_block = |help_h: f32| 24.0 + help_h + 3.0 + 32.0 + 10.0;
    let card_h = pad + 40.0 + intro_h + 8.0
        + field_block(help_appkey_h)
        + field_block(help_akid_h)
        + field_block(help_secret_h)
        + 62.0 // 试听行：label 20 + select 32 + 10
        + status_h
        + 8.0
        + privacy_h
        + pad;
    let card = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, card_h));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(card, t.r(2), t.bg_surface);
        p.rect_stroke(card.shrink(0.5), t.r(2), Stroke::new(1.0, t.line1));
    }
    let mut cy = card.top() + pad;
    // 标题行：语音合成 - 阿里云 + 副状态 + 右侧标签
    {
        let tag_txt = "支持在线测试试听";
        let tag_w = widgets::text_width(ui, tag_txt, 11.0) + 18.0;
        let tag = Rect::from_min_size(Pos2::new(card.right() - pad - tag_w, cy + 2.0), Vec2::new(tag_w, 20.0));
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(tag, 10.0, t.accent_soft);
        widgets::draw_text(ui, clip, tag, tag_txt, 11.0, t.accent_ink, Align2::CENTER_CENTER);
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(card.left() + pad, cy), Vec2::new(cw - tag_w - 12.0, 21.0)), "语音合成 - 阿里云", t.f(4), t.fg1, Align2::LEFT_CENTER);
        widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(card.left() + pad, cy + 21.0), Vec2::new(cw - tag_w - 12.0, 17.0)), &u.sub, t.f(1), t.fg3, Align2::LEFT_CENTER);
    }
    cy += 40.0;
    cy += draw_wrapped_clip(ui, clip, card.left() + pad, cy, cw, DEFAULT_INTRO, 12.0, t.fg2) + 8.0;

    // 字段 1：AppKey
    let fx = card.left() + pad;
    let mut lost_focus_any = false;
    let mut clear_clicked = false;
    let mut test_clicked = false;
    {
        let ty = draw_field_label_help(ui, clip, t, fx, cy, cw, "阿里云 - AppKey", HELP_APPKEY);
        let r = Rect::from_min_size(Pos2::new(fx, ty), Vec2::new(cw, 32.0));
        let (resp, _) = v3_input(ui, t, clip, r, "vc-ali-appkey", &mut u.appkey, "例如一串 16 位左右的字母数字（粘贴你的 AppKey）", false, None);
        if resp.lost_focus() {
            lost_focus_any = true;
        }
        cy = ty + 32.0 + 10.0;
    }
    // 字段 2：AccessKey ID
    {
        let ty = draw_field_label_help(ui, clip, t, fx, cy, cw, "阿里云 - AccessKey ID", HELP_AKID);
        let r = Rect::from_min_size(Pos2::new(fx, ty), Vec2::new(cw, 32.0));
        let (resp, _) = v3_input(ui, t, clip, r, "vc-ali-akid", &mut u.akid, "LTAI 开头的一串字符", false, None);
        if resp.lost_focus() {
            lost_focus_any = true;
        }
        cy = ty + 32.0 + 10.0;
    }
    // 字段 3：AccessKey Secret（眼睛显隐）
    {
        let ty = draw_field_label_help(ui, clip, t, fx, cy, cw, "阿里云 - AccessKey Secret", HELP_AKSECRET);
        let r = Rect::from_min_size(Pos2::new(fx, ty), Vec2::new(cw, 32.0));
        let (resp, eye_click) = v3_input(
            ui, t, clip, r, "vc-ali-aksecret", &mut u.aksecret,
            "粘贴 AccessKey Secret（默认隐藏显示）", !u.show_secret,
            Some((u.show_secret, if u.show_secret { "隐藏 AccessKey Secret" } else { "显示 AccessKey Secret" })),
        );
        if eye_click {
            u.show_secret = !u.show_secret;
        }
        if resp.lost_focus() {
            lost_focus_any = true;
        }
        cy = ty + 32.0 + 10.0;
    }

    // 试听音色下拉 + 两个按钮
    {
        let voice_w = 300.0_f32.min(cw * 0.52).max(160.0);
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(fx, cy), Vec2::new(voice_w, 20.0)), "试听音色", t.f(2), t.fg3, Align2::LEFT_CENTER);
        let sel_r = Rect::from_min_size(Pos2::new(fx, cy + 20.0), Vec2::new(voice_w, 32.0));
        let (vid, _vlabel) = ALI_VOICES[u.voice_idx.min(ALI_VOICES.len() - 1)];
        let sel_resp = ui.interact(sel_r, ui.id().with("vc-voice-select"), Sense::click());
        {
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(sel_r, t.r(1), t.field_bg);
            p.rect_stroke(sel_r.shrink(0.5), t.r(1), Stroke::new(1.0, if sel_resp.hovered() { t.field_hover } else { t.field_border }));
            widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(sel_r.left() + 9.0, sel_r.top()), Pos2::new(sel_r.right() - 26.0, sel_r.bottom())), &voice_label(vid), t.f(2), t.fg1, Align2::LEFT_CENTER);
            crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(sel_r.right() - 15.0, sel_r.center().y), Vec2::splat(13.0)), "chevron-down", t.fg3, 1.8);
        }
        if sel_resp.clicked() {
            u.voice_list_open = !u.voice_list_open;
        }
        // 下拉浮层（Foreground Area）
        if u.voice_list_open {
            let item_h = 28.0;
            let list_w = voice_w.max(220.0);
            let list_h = item_h * ALI_VOICES.len() as f32 + 8.0;
            let screen = ui.ctx().screen_rect();
            let mut py = sel_r.bottom() + 2.0;
            if py + list_h > screen.bottom() - 4.0 {
                py = (sel_r.top() - list_h - 2.0).max(screen.top() + 4.0);
            }
            let px = sel_r.left().min(screen.right() - list_w - 4.0).max(screen.left() + 4.0);
            let mut picked: Option<usize> = None;
            let mut close_list = false;
            egui::Area::new(egui::Id::new("mw-vc-voice-popup"))
                .order(egui::Order::Foreground)
                .fixed_pos(Pos2::new(px, py))
                .show(ui.ctx(), |aui| {
                    let o = aui.max_rect().min;
                    let box_r = Rect::from_min_size(o, Vec2::new(list_w, list_h));
                    aui.allocate_rect(box_r, Sense::hover());
                    let p = aui.painter();
                    p.rect_filled(box_r, t.r(2), t.bg_raised);
                    p.rect_stroke(box_r.shrink(0.5), t.r(2), Stroke::new(1.0, t.line2));
                    for (i, (id, label)) in ALI_VOICES.iter().enumerate() {
                        let ir = Rect::from_min_size(Pos2::new(o.x + 4.0, o.y + 4.0 + i as f32 * item_h), Vec2::new(list_w - 8.0, item_h - 2.0));
                        let resp = aui.interact(ir, egui::Id::new(("vc-voice-item", i)), Sense::click());
                        let on = i == u.voice_idx;
                        if on {
                            p.rect_filled(ir, t.r(1), t.accent_soft);
                        } else if resp.hovered() {
                            p.rect_filled(ir, t.r(1), t.hover);
                        }
                        let fg = if on { t.accent_ink } else { t.fg1 };
                        widgets::draw_text_fit(aui, box_r, Rect::from_min_max(Pos2::new(ir.left() + 8.0, ir.top()), Pos2::new(ir.right() - 8.0, ir.bottom())), label, 12.0, fg, Align2::LEFT_CENTER);
                        if *id == vid {
                            widgets::draw_icon(&p, Rect::from_center_size(Pos2::new(ir.right() - 12.0, ir.center().y), Vec2::splat(12.0)), widgets::Icon::Check, t.accent_ink);
                        }
                        if resp.clicked() {
                            picked = Some(i);
                        }
                    }
                });
            if let Some(i) = picked {
                u.voice_idx = i;
                u.voice_list_open = false;
            } else {
                // 点击浮层外侧关闭
                let clicked = ui.input(|i| i.pointer.any_click());
                if clicked {
                    if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                        let pop = Rect::from_min_size(Pos2::new(px, py), Vec2::new(list_w, list_h));
                        if !pop.contains(pos) && !sel_r.contains(pos) {
                            close_list = true;
                        }
                    }
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close_list = true;
                }
            }
            if close_list {
                u.voice_list_open = false;
            }
        }
        // 右侧按钮：测试连接并试听 / 清除密钥
        let test_w = 132.0;
        let clear_w = 86.0;
        let actions_right = fx + cw;
        let clear_r = Rect::from_min_size(Pos2::new(actions_right - clear_w, cy + 20.0 + 2.0), Vec2::new(clear_w, 28.0));
        let test_r = Rect::from_min_size(Pos2::new(clear_r.left() - 8.0 - test_w, cy + 20.0 + 2.0), Vec2::new(test_w, 28.0));
        if widgets::button_ex(ui, "vc-ali-test", test_r, "测试连接并试听", BtnStyle::Primary, t, true, Some(t.f(2))).clicked() {
            test_clicked = true;
        }
        if widgets::button_ex(ui, "vc-ali-clear", clear_r, "清除密钥", BtnStyle::Ghost, t, true, Some(t.f(2))).clicked() {
            clear_clicked = true;
        }
        cy += 62.0;
    }

    // 状态文本
    cy += draw_wrapped_clip(ui, clip, fx, cy, cw, &u.status, 11.0, t.fg2) + 8.0;
    // 隐私/用法说明
    cy += draw_wrapped_clip(ui, clip, fx, cy, cw, PRIVACY_NOTE, 11.0, t.fg3);
    y = card.bottom() + 9.0;

    // ---------- 其他云配音 Key 折叠区 ----------
    let more_head_h = 40.0;
    let more_inner_w = (w - 28.0).max(120.0);
    let more_help_h = wrap_h(ui, MORE_HELP, 11.0, more_inner_w);
    let az_h = 24.0 + vc_field_h(ui, AZURE_KEY_HELP, more_inner_w) + vc_field_h(ui, AZURE_REGION_HELP, more_inner_w);
    let tx_h = 24.0 + vc_field_h(ui, TENCENT_ID_HELP, more_inner_w) + vc_field_h(ui, TENCENT_KEY_HELP, more_inner_w) + vc_field_h(ui, TENCENT_REGION_HELP, more_inner_w);
    let more_body_h = if u.show_other { 10.0 + more_help_h + 12.0 + az_h + 16.0 + tx_h + 14.0 } else { 0.0 };
    let more_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, more_head_h + more_body_h));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(more_rect, t.r(2), t.bg_surface);
        p.rect_stroke(more_rect.shrink(0.5), t.r(2), Stroke::new(1.0, t.line1));
    }
    let head_r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, more_head_h));
    let head_resp = ui.interact(head_r, ui.id().with("vc-more-toggle"), Sense::click());
    if head_resp.hovered() {
        ui.painter().with_clip_rect(clip).rect_filled(head_r.shrink(1.0), t.r(2), t.hover);
    }
    widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(x0 + 14.0, y), Pos2::new(x0 + w - 38.0, y + more_head_h)), MORE_TITLE, 12.0, t.fg2, Align2::LEFT_CENTER);
    {
        let p = ui.painter().with_clip_rect(clip);
        crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(x0 + w - 22.0, y + more_head_h * 0.5), Vec2::splat(14.0)), if u.show_other { "chevron-down" } else { "chevron-right" }, t.fg3, 1.8);
    }
    if head_resp.clicked() {
        u.show_other = !u.show_other;
    }
    y = more_rect.bottom();
    let mut mx = x0 + 14.0;
    let mut my = more_rect.top() + more_head_h + 10.0;
    if u.show_other {
        my += draw_wrapped_clip(ui, clip, mx, my, more_inner_w, MORE_HELP, 11.0, t.fg3) + 12.0;
        // --- 微软 Azure ---
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(mx, my), Vec2::new(more_inner_w, 24.0)), "微软 Azure", t.f(3), t.fg1, Align2::LEFT_CENTER);
        my += 24.0;
        {
            let ty = draw_field_label_help(ui, clip, t, mx, my, more_inner_w, "微软Azure - 密钥", AZURE_KEY_HELP);
            let r = Rect::from_min_size(Pos2::new(mx, ty), Vec2::new(more_inner_w, 32.0));
            let (resp, eye_click) = v3_input(
                ui, t, clip, r, "vc-azure-key", &mut u.azure_key, "32 位密钥", !u.show_azure,
                Some((u.show_azure, if u.show_azure { "隐藏微软Azure密钥" } else { "显示微软Azure密钥" })),
            );
            if eye_click {
                u.show_azure = !u.show_azure;
            }
            if resp.lost_focus() {
                save_other_group(&mut u, "azure");
            }
            my = ty + 32.0 + 12.0;
        }
        {
            let ty = draw_field_label_help(ui, clip, t, mx, my, more_inner_w, "微软Azure - 位置/区域", AZURE_REGION_HELP);
            let r = Rect::from_min_size(Pos2::new(mx, ty), Vec2::new(more_inner_w, 32.0));
            let (resp, _) = v3_input(ui, t, clip, r, "vc-azure-region", &mut u.azure_region, "eastasia", false, None);
            if resp.lost_focus() {
                save_other_group(&mut u, "azure");
            }
            my = ty + 32.0 + 12.0;
        }
        // 分隔线
        widgets::hline(ui, clip, my + 2.0, mx, mx + more_inner_w, t.line1);
        my += 16.0;
        // --- 腾讯云 ---
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(mx, my), Vec2::new(more_inner_w, 24.0)), "腾讯云", t.f(3), t.fg1, Align2::LEFT_CENTER);
        my += 24.0;
        {
            let ty = draw_field_label_help(ui, clip, t, mx, my, more_inner_w, "腾讯云 - SecretId", TENCENT_ID_HELP);
            let r = Rect::from_min_size(Pos2::new(mx, ty), Vec2::new(more_inner_w, 32.0));
            let (resp, _) = v3_input(ui, t, clip, r, "vc-tencent-id", &mut u.tencent_id, "SecretId（默认隐藏显示）", true, None);
            if resp.lost_focus() {
                save_other_group(&mut u, "tencent");
            }
            my = ty + 32.0 + 12.0;
        }
        {
            let ty = draw_field_label_help(ui, clip, t, mx, my, more_inner_w, "腾讯云 - SecretKey", TENCENT_KEY_HELP);
            let r = Rect::from_min_size(Pos2::new(mx, ty), Vec2::new(more_inner_w, 32.0));
            let (resp, eye_click) = v3_input(
                ui, t, clip, r, "vc-tencent-key", &mut u.tencent_key, "SecretKey（默认隐藏显示）", !u.show_tencent,
                Some((u.show_tencent, if u.show_tencent { "隐藏腾讯云SecretKey" } else { "显示腾讯云SecretKey" })),
            );
            if eye_click {
                u.show_tencent = !u.show_tencent;
            }
            if resp.lost_focus() {
                save_other_group(&mut u, "tencent");
            }
            my = ty + 32.0 + 12.0;
        }
        {
            let ty = draw_field_label_help(ui, clip, t, mx, my, more_inner_w, "腾讯云 - 地域", TENCENT_REGION_HELP);
            let r = Rect::from_min_size(Pos2::new(mx, ty), Vec2::new(more_inner_w, 32.0));
            let (resp, _) = v3_input(ui, t, clip, r, "vc-tencent-region", &mut u.tencent_region, "ap-guangzhou", false, None);
            if resp.lost_focus() {
                save_other_group(&mut u, "tencent");
            }
            my = ty + 32.0 + 12.0;
        }
        let _ = my;
    }

    // ---------- 动作：失焦保存 / 清除 / 测试 ----------
    if lost_focus_any {
        save_and_sync(&mut u);
    }
    if clear_clicked {
        u.appkey.clear();
        u.akid.clear();
        u.aksecret.clear();
        stop_preview();
        let mut keys = load_keys();
        keys.appkey.clear();
        keys.akid.clear();
        keys.aksecret.clear();
        if let Err(e) = save_keys(&keys) {
            u.status = format!("清除密钥失败：{e}");
        } else {
            u.banner = "offline".into();
            u.sub = "未连接云端语音服务".into();
            u.tested_ok = false;
            u.status = "已清除本机保存的阿里云密钥，回到本机系统语音。".into();
        }
    }
    if test_clicked {
        let k = u.keys_draft();
        if !k.aliyun_ready() {
            u.banner = "offline".into();
            u.sub = "未连接云端语音服务".into();
            u.status = "请先填完整上面 3 个 Key（AppKey、AccessKey ID、AccessKey Secret）再测试。".into();
        } else {
            let _ = save_keys(&k);
            let (vid, _) = ALI_VOICES[u.voice_idx.min(ALI_VOICES.len() - 1)];
            u.status = "正在连接阿里云并合成试听（会播放声音）…".into();
            let payload = json!({
                "voice": vid,
                "text": "云端语音连接正常，欢迎使用回声工坊：M。",
                "ttsKeys": {
                    "aliyun": { "appkey": k.appkey.trim(), "akid": k.akid.trim(), "aksecret": k.aksecret.trim() }
                }
            });
            match st.backend.post_json_raw("/api/voice/aliyun-preview", &payload) {
                Ok(v) => {
                    let rv = v.get("voice").and_then(|x| x.as_str()).unwrap_or(vid).to_string();
                    let secs = v.get("seconds").and_then(|x| x.as_f64()).unwrap_or(0.0);
                    match v.get("audioBase64").and_then(|x| x.as_str()).and_then(decode_base64) {
                        Some(bytes) if !bytes.is_empty() => {
                            let played = play_wav(&bytes);
                            u.status = if played {
                                format!("连接正常 · 音色 {}（{}） · 音频 {:.1} 秒，已播放试听。", voice_short(&rv), rv, secs)
                            } else {
                                format!("连接正常 · 音色 {}（{}） · 音频 {:.1} 秒，已生成试听音频（本机未能自动播放，请检查系统音频设备）。", voice_short(&rv), rv, secs)
                            };
                            u.banner = "online".into();
                            u.sub = "已连接 · 云端合成可用".into();
                            u.tested_ok = true;
                            st.toast(ToastLevel::Success, "阿里云语音连接正常，已播放试听");
                        }
                        _ => {
                            u.status = "连接或合成失败：服务端未返回试听音频（请核对 3 项 Key 是否填对、AppKey 是否与 AccessKey 同属一个已开通智能语音交互的账号）".into();
                            u.banner = "offline".into();
                            u.sub = "连接失败 · 请检查密钥".into();
                        }
                    }
                }
                Err(e) => {
                    u.status = format!("连接或合成失败：{}（请核对 3 项 Key 是否填对、AppKey 是否与 AccessKey 同属一个已开通智能语音交互的账号）", e.message());
                    u.banner = "offline".into();
                    u.sub = "连接失败 · 请检查密钥".into();
                    u.tested_ok = false;
                }
            }
        }
    }

    ui.ctx().data_mut(|d| d.insert_temp(eid, u));
    (y - rect.top()).max(1.0) + 16.0
}
