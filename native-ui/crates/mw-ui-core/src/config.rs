//! 原生 UI 自有配置 `native-ui.json`：主题/皮肤/前端方案/服务地址等「界面状态」，
//! 与工程文件严格分离（工程内容只存在 `.emprojects` / `.rgpj`）。

use crate::frontend::FrontendId;
use crate::tokens::{SchemePref, Skin};
use std::path::{Path, PathBuf};

pub const CONFIG_VERSION: u32 = 1;
pub const DEFAULT_SERVER: &str = "http://127.0.0.1:8787";

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct NativeConfig {
    pub version: u32,
    /// echo（默认）/ macos / studio
    pub skin: String,
    /// light / dark / auto
    pub scheme: String,
    /// 主题设置里手动选择的前端方案：echo（默认）/ egui（保底）
    pub frontend: String,
    /// 手动选择 egui 后，不再自动切回 echo（由用户手动切回）
    pub egui_manual: bool,
    pub server_url: String,
    pub autosave: bool,
    pub language: String,
    pub reduce_motion: bool,
    pub guide_left_open: bool,
    pub guide_right_open: bool,
    /// 上次窗口逻辑尺寸（仅记忆，不改工程）
    pub window: [f32; 2],
    /// 是否自绘顶栏（无系统边框）；false 时使用系统标题栏
    pub frameless: bool,
}

impl Default for NativeConfig {
    fn default() -> Self {
        NativeConfig {
            version: CONFIG_VERSION,
            skin: "echo".to_string(),
            scheme: "auto".to_string(),
            frontend: "echo".to_string(),
            egui_manual: false,
            server_url: DEFAULT_SERVER.to_string(),
            autosave: true,
            language: "zh-CN".to_string(),
            reduce_motion: false,
            guide_left_open: true,
            guide_right_open: true,
            window: [1480.0, 880.0],
            frameless: false,
        }
    }
}

impl NativeConfig {
    pub fn skin_enum(&self) -> Skin {
        Skin::parse(&self.skin).unwrap_or(Skin::Echo)
    }
    pub fn scheme_pref(&self) -> SchemePref {
        SchemePref::parse(&self.scheme).unwrap_or(SchemePref::Auto)
    }
    pub fn frontend_enum(&self) -> FrontendId {
        FrontendId::parse(&self.frontend).unwrap_or(FrontendId::Echo)
    }
    pub fn set_skin(&mut self, skin: Skin) {
        self.skin = skin.id().to_string();
    }
    pub fn set_scheme(&mut self, pref: SchemePref) {
        self.scheme = pref.id().to_string();
    }
    pub fn set_frontend(&mut self, id: FrontendId) {
        self.frontend = id.id().to_string();
        self.egui_manual = id == FrontendId::Egui;
    }

    /// 容错加载：文件不存在/损坏/字段缺失均回退默认值（默认 echo + auto + echo 前端）。
    pub fn load(path: &Path) -> NativeConfig {
        match std::fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<NativeConfig>(&text) {
                Ok(mut c) => {
                    if Skin::parse(&c.skin).is_none() {
                        c.skin = "echo".into();
                    }
                    if SchemePref::parse(&c.scheme).is_none() {
                        c.scheme = "auto".into();
                    }
                    if FrontendId::parse(&c.frontend).is_none() {
                        c.frontend = "echo".into();
                        c.egui_manual = false;
                    }
                    if c.server_url.trim().is_empty() {
                        c.server_url = DEFAULT_SERVER.into();
                    }
                    c.version = CONFIG_VERSION;
                    c
                }
                Err(_) => NativeConfig::default(),
            },
            Err(_) => NativeConfig::default(),
        }
    }

    /// 原子写：先写同目录临时文件再改名，失败直接返回错误（调用方决定是否提示，不静默吞掉）。
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("创建配置目录失败 {dir:?}: {e}"))?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text.as_bytes()).map_err(|e| format!("写临时配置失败 {tmp:?}: {e}"))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("替换配置失败 {path:?}: {e}"))
    }
}

/// 默认配置路径：`%APPDATA%\moworkshop-native\native-ui.json`（可用 `MW_NATIVE_HOME` 覆盖，测试/便携用）。
pub fn default_config_path() -> PathBuf {
    if let Ok(home) = std::env::var("MW_NATIVE_HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join("native-ui.json");
        }
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata).join("moworkshop-native").join("native-ui.json");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("moworkshop-native").join("native-ui.json");
        }
    }
    PathBuf::from(".moworkshop-native").join("native-ui.json")
}

/// 命令行覆盖（优先级：命令行/URL 参数 > 上次选择 > 默认 echo/auto）。
#[derive(Clone, Debug, Default)]
pub struct CliOverrides {
    pub skin: Option<Skin>,
    pub scheme: Option<SchemePref>,
    pub frontend: Option<FrontendId>,
    pub server: Option<String>,
    pub home: Option<String>,
    pub offline: bool,
    pub help: bool,
    pub version: bool,
}

/// 解析 `--skin=echo --theme=dark --frontend=egui --server=http://127.0.0.1:8787 --offline`
/// 以及 `mw://?skin=..&theme=..` 形式。
pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> CliOverrides {
    let mut o = CliOverrides::default();
    for raw in args {
        let a = raw.trim();
        if a == "--offline" {
            o.offline = true;
            continue;
        }
        if a == "--help" || a == "-h" {
            o.help = true;
            continue;
        }
        if a == "--version" || a == "-V" {
            o.version = true;
            continue;
        }
        // 支持 mw://?skin=echo&theme=dark 或直接 ?skin=..&theme=..
        let query = if let Some(pos) = a.find('?') { &a[pos + 1..] } else { a };
        for pair in query.split(['&', ';', ',']) {
            let (k, v) = match pair.split_once('=') {
                Some(kv) => kv,
                None => continue,
            };
            let k = k.trim_start_matches("--").trim().to_ascii_lowercase();
            let v = v.trim();
            match k.as_str() {
                "skin" => {
                    if let Some(s) = Skin::parse(v) {
                        o.skin = Some(s);
                    }
                }
                "theme" | "scheme" => {
                    if let Some(s) = SchemePref::parse(v) {
                        o.scheme = Some(s);
                    }
                }
                "frontend" => {
                    if let Some(f) = FrontendId::parse(v) {
                        o.frontend = Some(f);
                    }
                }
                "server" => {
                    if !v.is_empty() {
                        o.server = Some(v.trim_end_matches('/').to_string());
                    }
                }
                "home" => {
                    if !v.is_empty() {
                        o.home = Some(v.to_string());
                    }
                }
                _ => {}
            }
        }
    }
    o
}

impl NativeConfig {
    /// CLI/URL 参数覆盖落到配置上，并返回是否改动了前端手动选择状态。
    pub fn apply_overrides(&mut self, o: &CliOverrides) {
        if let Some(s) = o.skin {
            self.set_skin(s);
        }
        if let Some(s) = o.scheme {
            self.set_scheme(s);
        }
        if let Some(f) = o.frontend {
            self.set_frontend(f);
        }
        if let Some(server) = &o.server {
            self.server_url = server.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mw-native-cfg-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("native-ui.json")
    }

    #[test]
    fn default_is_echo_auto_echo_frontend() {
        let c = NativeConfig::default();
        assert_eq!(c.skin, "echo");
        assert_eq!(c.scheme, "auto");
        assert_eq!(c.frontend, "echo");
        assert!(!c.egui_manual);
        assert_eq!(c.window, [1480.0, 880.0]);
    }

    #[test]
    fn roundtrip_and_atomic_save() {
        let p = tmp_path("roundtrip");
        let mut c = NativeConfig::default();
        c.set_skin(Skin::Studio);
        c.set_scheme(SchemePref::Dark);
        c.set_frontend(FrontendId::Egui);
        c.save(&p).unwrap();
        let loaded = NativeConfig::load(&p);
        assert_eq!(loaded.skin_enum(), Skin::Studio);
        assert_eq!(loaded.scheme_pref(), SchemePref::Dark);
        assert_eq!(loaded.frontend_enum(), FrontendId::Egui);
        assert!(loaded.egui_manual);
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }

    #[test]
    fn corrupt_or_unknown_values_fall_back_defaults() {
        let p = tmp_path("corrupt");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "{ not json").unwrap();
        let c = NativeConfig::load(&p);
        assert_eq!(c.skin, "echo");
        assert_eq!(c.frontend, "echo");

        std::fs::write(&p, r#"{"skin":"nope","scheme":"weird","frontend":"x","server_url":""}"#).unwrap();
        let c = NativeConfig::load(&p);
        assert_eq!(c.skin, "echo");
        assert_eq!(c.scheme, "auto");
        assert_eq!(c.frontend, "echo");
        assert_eq!(c.server_url, DEFAULT_SERVER);
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }

    #[test]
    fn cli_args_override_persisted_preference() {
        let o = parse_args([
            "moworkshop-native".to_string(),
            "--skin=studio".to_string(),
            "--theme=dark".to_string(),
            "--frontend=egui".to_string(),
            "--server=http://127.0.0.1:9999/".to_string(),
        ]);
        assert_eq!(o.skin, Some(Skin::Studio));
        assert_eq!(o.scheme, Some(SchemePref::Dark));
        assert_eq!(o.frontend, Some(FrontendId::Egui));
        assert_eq!(o.server.as_deref(), Some("http://127.0.0.1:9999"));

        let mut c = NativeConfig::default();
        c.apply_overrides(&o);
        assert_eq!(c.skin_enum(), Skin::Studio);
        assert_eq!(c.scheme_pref(), SchemePref::Dark);
        assert_eq!(c.frontend_enum(), FrontendId::Egui);
        assert!(c.egui_manual);
        assert_eq!(c.server_url, "http://127.0.0.1:9999");

        let q = parse_args(["mw://app?skin=macos&theme=light".to_string()]);
        assert_eq!(q.skin, Some(Skin::Macos));
        assert_eq!(q.scheme, Some(SchemePref::Light));
        assert_eq!(q.frontend, None);
    }
}
