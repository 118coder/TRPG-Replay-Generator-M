//! 摸工坊原生 UI 核心层（与渲染前端解耦）。
//!
//! 分层约定：
//! - `tokens` / `echo_tokens` / `theme` / `layer` / `motion` / `shortcut`：设计系统与基线常量
//! - `backend`：只依赖 moworkshop-server 的 HTTP JSON 契约（可替换离线演示实现）
//! - `state`：唯一状态源（会话/历史/Toast/弹窗/偏好）
//! - `frontend`：前端 trait；`degrade`：自动降级状态机；`config`：native-ui.json 持久化
//!
//! 依赖方向：`mw-native-app` → { `mw-ui-echo`, `mw-ui-egui` } → `mw-ui-core` → egui（仅类型）。
//! 核心层不依赖任何具体前端，也不依赖内核 crate / Tauri。

pub mod backend;
pub mod cardmodel;
pub mod showzh;
pub mod config;
pub mod degrade;
pub mod echo_tokens;
#[path = "gen_assets/mod.rs"]
pub mod gen_assets;
pub mod frontend;
pub mod layer;
pub mod motion;
pub mod sample;
pub mod shortcut;
pub mod stage_bridge;
pub mod state;
#[path = "sync_bridge.rs"]
pub mod sync_bridge;
pub mod theme;
pub mod tokens;

pub use frontend::{Frontend, FrontendError, FrontendErrorKind, FrontendId, FrontendProbe, UiEnv};
pub use state::{AppState, AppCommand, Mode, Modal, SettingsPage, ToastLevel, View};
pub use theme::Theme;
pub use tokens::{Scheme, SchemePref, Skin};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 原生端支持的能力矩阵（诚实收口：界面据此标注「完整版可用」）。
#[derive(Clone, Copy, Debug)]
pub struct Capability {
    pub id: &'static str,
    pub native_supported: bool,
    pub note: &'static str,
}

pub const CAPABILITIES: &[Capability] = &[
    Capability { id: "home", native_supported: true, note: "首页 2×2 四入口 + 最近项目 + 更新条" },
    Capability { id: "shell", native_supported: true, note: "顶栏 40 / 左图标栏 50 / 状态栏 24（按皮肤令牌）" },
    Capability { id: "normal", native_supported: true, note: "左栏三段 + 剧本编辑器 + 舞台预览 + 属性面板" },
    Capability { id: "pro", native_supported: true, note: "素材库 + 舞台 + 剧本坞 + 时间轴 + 检查器" },
    Capability { id: "avg", native_supported: true, note: "卡片区 + 分段列表 + 舞台（镜像画布为简化版）" },
    Capability { id: "composer", native_supported: true, note: "Hub + 4 页签 + 左右栏（AE 12 特效为降级占位）" },
    Capability { id: "battle", native_supported: true, note: "编辑器表格 + 布阵 + 模拟（只读/基础编辑）" },
    Capability { id: "guide", native_supported: true, note: "整窗引导 + 两栏目录（内置离线精选 5 条，完整 81 篇在完整版）" },
    Capability { id: "settings", native_supported: true, note: "七分页 + 皮肤/亮暗/前端方案" },
    Capability { id: "export", native_supported: true, note: "5 格式卡 + 3 预设（出片走 /api/movie）" },
    Capability { id: "toast", native_supported: true, note: "右下角 5.2/3.8/2.6s，去重，最多 5，悬停暂停" },
    Capability { id: "ctx_menu", native_supported: true, note: "右键菜单 + 边缘翻转 + Esc 关闭" },
    Capability { id: "cmdk", native_supported: true, note: "Ctrl+Shift+P 命令面板" },
    Capability { id: "canvas_fx", native_supported: false, note: "Canvas 富文本精细排版、117 项演出效果、WebGL/粒子、Live2D 实时渲染：完整版可用" },
    Capability { id: "movie_render", native_supported: false, note: "整集出片像素渲染由服务端 /api/movie + 内置 FFmpeg 完成；原生端只发起与显示进度" },
    Capability { id: "skin_layout", native_supported: false, note: "studio 布局覆盖、macos 毛玻璃：原生端仅还原配色/圆角/外壳尺寸" },
];

#[cfg(test)]
mod integration_tests {
    use super::*;
    use crate::config::NativeConfig;
    use crate::degrade::DegradeController;

    #[test]
    fn capability_matrix_states_gaps_honestly() {
        assert!(CAPABILITIES.iter().any(|c| c.id == "home" && c.native_supported));
        assert!(CAPABILITIES.iter().any(|c| c.id == "canvas_fx" && !c.native_supported));
        for c in CAPABILITIES.iter().filter(|c| !c.native_supported) {
            assert!(!c.note.is_empty(), "未支持能力 {} 必须写明降级说明", c.id);
        }
    }

    #[test]
    fn default_flow_echo_theme_then_degrade_then_manual_back() {
        let cfg = NativeConfig::default();
        assert_eq!(cfg.frontend_enum(), FrontendId::Echo);
        let mut ctl = DegradeController::with_defaults(cfg.frontend_enum());
        // echo 正常
        ctl.on_frame_ok();
        assert_eq!(ctl.active(), FrontendId::Echo);
        // echo 连续渲染失败 3 次 → 自动 egui
        let e = FrontendError::render("frame paint error");
        assert!(!ctl.on_error(&e, 0.0));
        assert!(!ctl.on_error(&e, 0.1));
        assert!(ctl.on_error(&e, 0.2));
        assert_eq!(ctl.active(), FrontendId::Egui);
        // 用户手动切回 echo
        assert!(ctl.retry_echo(1.0));
        assert_eq!(ctl.active(), FrontendId::Echo);
        assert_eq!(ctl.preferred(), FrontendId::Echo);
    }
}
