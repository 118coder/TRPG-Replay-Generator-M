//! 无头渲染冒烟测试：用 `egui::Context::run` 在无窗口环境逐帧驱动 echo 原生前端，
//! 覆盖首页 / 五模式 / 引导 / 全部弹窗 / 右键菜单 / Toast / 快捷键 / 错误路径。

use egui::{Context, Event, Key, Modifiers, Pos2, RawInput, Rect, Vec2};
use mw_ui_core::config::NativeConfig;
use mw_ui_core::frontend::{Frontend, FrontendErrorKind, FrontendId, UiEnv};
use mw_ui_core::state::{AppState, Modal, Mode, SettingsPage, View};
use mw_ui_core::theme::Theme;
use mw_ui_core::tokens::{Scheme, SchemePref, Skin};
use mw_ui_echo::EchoFrontend;

fn setup() -> (Context, EchoFrontend, AppState, Theme) {
    let ctx = Context::default();
    let mut fdefs = egui::FontDefinitions::default();
    if let Ok(bytes) = std::fs::read("E:/网页小工具/摸工坊/frontend/skins/echo/fonts/SourceHanSansCN-Regular.otf") {
        fdefs.font_data.insert("test-cjk".into(), egui::FontData::from_owned(bytes));
        fdefs.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "test-cjk".into());
        fdefs.families.entry(egui::FontFamily::Monospace).or_default().push("test-cjk".into());
    }
    if let Ok(bytes) = std::fs::read("C:/Windows/Fonts/msyhbd.ttc") {
        fdefs.font_data.insert("test-bold".into(), egui::FontData::from_owned(bytes));
    }
    let mut bfam = vec!["test-bold".to_string(), "test-cjk".to_string()];
    for f in fdefs.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default() {
        if !bfam.contains(&f) { bfam.push(f); }
    }
    fdefs.families.insert(egui::FontFamily::Name("mw-bold".into()), bfam);
    ctx.set_fonts(fdefs);
    mw_ui_echo::widgets::BOLD_READY.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut cfg = NativeConfig::default();
    cfg.scheme = "light".into();
    let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
    let mut st = AppState::bootstrap(&cfg, true);
    st.open_project("示例·雪夜旧宅");
    st.now = 10.0;
    (ctx, EchoFrontend::new(), st, theme)
}

fn frame(
    ctx: &Context,
    fe: &mut EchoFrontend,
    st: &mut AppState,
    theme: &Theme,
    screen: Rect,
    events: Vec<Event>,
    t: f64,
) -> Result<(), mw_ui_core::FrontendError> {
    let mut out: Result<(), mw_ui_core::FrontendError> = Ok(());
    let input = RawInput {
        screen_rect: Some(screen),
        time: Some(t),
        events,
        focused: true,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        let mut env = UiEnv::new(ctx, st, theme);
        out = fe.update(&mut env);
    });
    out
}

fn key(k: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

const SCREEN: Vec2 = Vec2::new(1480.0, 880.0);
fn screen() -> Rect {
    Rect::from_min_size(Pos2::ZERO, SCREEN)
}

#[test]
fn renders_home_five_modes_and_guide_without_error() {
    let (ctx, mut fe, mut st, theme) = setup();
    // 首页
    st.view = View::Home;
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![], 10.0).is_ok());
    // 五个主模式
    for m in Mode::ALL {
        st.switch_mode(m);
        let r = frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![], 10.1);
        assert!(r.is_ok(), "模式 {:?} 渲染失败: {:?}", m, r.err());
    }
    // 引导（整窗）
    st.open_guide();
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![], 10.2).is_ok());
    // 引导：选中条目 + 搜索无结果
    st.guide.selected = Some(0);
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![], 10.3).is_ok());
    st.guide.query = "不存在的关键词zzz".into();
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![], 10.4).is_ok());
    // 未打开工程时空状态
    let (ctx2, mut fe2, mut st2, theme2) = {
        let ctx = Context::default();
    let mut fdefs = egui::FontDefinitions::default();
    if let Ok(bytes) = std::fs::read("E:/网页小工具/摸工坊/frontend/skins/echo/fonts/SourceHanSansCN-Regular.otf") {
        fdefs.font_data.insert("test-cjk".into(), egui::FontData::from_owned(bytes));
        fdefs.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "test-cjk".into());
        fdefs.families.entry(egui::FontFamily::Monospace).or_default().push("test-cjk".into());
    }
    if let Ok(bytes) = std::fs::read("C:/Windows/Fonts/msyhbd.ttc") {
        fdefs.font_data.insert("test-bold".into(), egui::FontData::from_owned(bytes));
    }
    let mut bfam = vec!["test-bold".to_string(), "test-cjk".to_string()];
    for f in fdefs.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default() {
        if !bfam.contains(&f) { bfam.push(f); }
    }
    fdefs.families.insert(egui::FontFamily::Name("mw-bold".into()), bfam);
    ctx.set_fonts(fdefs);
    mw_ui_echo::widgets::BOLD_READY.store(true, std::sync::atomic::Ordering::Relaxed);
        let cfg = NativeConfig::default();
        let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
        let st = AppState::bootstrap(&cfg, true);
        (ctx, EchoFrontend::new(), st, theme)
    };
    assert!(frame(&ctx2, &mut fe2, &mut st2, &theme2, screen(), vec![], 1.0).is_ok());
    for m in Mode::ALL {
        st2.view = View::Workspace;
        st2.mode = m;
        assert!(frame(&ctx2, &mut fe2, &mut st2, &theme2, screen(), vec![], 1.1).is_ok(), "无工程时 {:?} 渲染失败", m);
    }
}

#[test]
fn renders_all_dialogs_and_settings_pages() {
    let (ctx, mut fe, mut st, theme) = setup();
    st.switch_mode(Mode::Normal);
    let modals = vec![
        Modal::Settings(SettingsPage::Theme),
        Modal::Settings(SettingsPage::Editor),
        Modal::Settings(SettingsPage::Playback),
        Modal::Settings(SettingsPage::Export),
        Modal::Settings(SettingsPage::Guide),
        Modal::Settings(SettingsPage::Shortcuts),
        Modal::Settings(SettingsPage::About),
        Modal::Export,
        Modal::Problems,
        Modal::History,
        Modal::Shortcuts,
        Modal::CommandPalette,
        Modal::OpenProject,
        Modal::Confirm(mw_ui_core::state::ConfirmKind::DeleteProject("示例·雪夜旧宅".into())),
        Modal::Confirm(mw_ui_core::state::ConfirmKind::DiscardChanges),
    ];
    for m in modals {
        st.modal = Some(m.clone());
        let r = frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![], 11.0);
        assert!(r.is_ok(), "弹窗 {:?} 渲染失败: {:?}", m, r.err());
    }
    // 自动降级状态下的主题页（横幅/状态框）
    st.modal = Some(Modal::Settings(SettingsPage::Theme));
    st.auto_degraded = true;
    st.degrade_reason = Some("渲染失败：测试".into());
    st.degrade_cooldown = 12.0;
    st.degrade_count = 1;
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![], 11.1).is_ok());
}

#[test]
fn renders_context_menu_toasts_and_all_skins() {
    let (ctx, mut fe, mut st, theme) = setup();
    st.switch_mode(Mode::Normal);
    mw_ui_echo::normal::open_line_menu(&mut st, &mut fe.ui, Pos2::new(500.0, 300.0), 0);
    st.toast(mw_ui_core::ToastLevel::Error, "错误示例：保存失败");
    st.toast(mw_ui_core::ToastLevel::Warn, "警告示例：离线演示数据");
    st.toast(mw_ui_core::ToastLevel::Success, "成功示例：已保存");
    assert!(st.ctx_menu.is_some());
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![], 12.0).is_ok());
    // Esc 关闭右键菜单
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![key(Key::Escape, Modifiers::NONE)], 12.1).is_ok());
    assert!(st.ctx_menu.is_none(), "Esc 应关闭右键菜单");

    // 三套皮肤 × 亮暗 × 首页/普通模式
    for skin in Skin::ALL {
        for scheme in [Scheme::Light, Scheme::Dark] {
            let th = Theme::from_scheme(skin, scheme);
            st.view = View::Home;
            assert!(frame(&ctx, &mut fe, &mut st, &th, screen(), vec![], 12.2).is_ok(), "{skin:?}/{scheme:?} 首页失败");
            st.view = View::Workspace;
            st.mode = Mode::Normal;
            assert!(frame(&ctx, &mut fe, &mut st, &th, screen(), vec![], 12.3).is_ok(), "{skin:?}/{scheme:?} 普通模式失败");
        }
    }
}

#[test]
fn global_shortcuts_follow_authoritative_table() {
    let (ctx, mut fe, mut st, theme) = setup();
    st.switch_mode(Mode::Normal);

    // Ctrl+Shift+P → 命令面板（唯一全局搜索入口）
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![key(Key::P, Modifiers::COMMAND | Modifiers::SHIFT)], 20.0).is_ok());
    assert_eq!(st.modal, Some(Modal::CommandPalette));
    // 再按一次关闭
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![key(Key::P, Modifiers::COMMAND | Modifiers::SHIFT)], 20.1).is_ok());
    assert_eq!(st.modal, None);

    // F1 → 快捷键总表（按一次打开）
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![key(Key::F1, Modifiers::NONE)], 20.2).is_ok());
    assert_eq!(st.modal, Some(Modal::Shortcuts));
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![key(Key::Escape, Modifiers::NONE)], 20.3).is_ok());
    assert_eq!(st.modal, None);

    // Ctrl+K 在普通模式不打开命令面板（非专业模式不再兼容 Ctrl+K 搜索）
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![key(Key::K, Modifiers::COMMAND)], 20.4).is_ok());
    assert_eq!(st.modal, None, "Ctrl+K 不应打开全局搜索/命令面板");

    // 1..5 切换五个模式
    let seq: [(Key, Mode); 5] = [(Key::Num1, Mode::Normal), (Key::Num2, Mode::Pro), (Key::Num3, Mode::Avg), (Key::Num4, Mode::Composer), (Key::Num5, Mode::Battle)];
    for (i, (k, m)) in seq.iter().enumerate() {
        assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![key(*k, Modifiers::NONE)], 20.5 + i as f64 * 0.01).is_ok());
        assert_eq!(st.mode, *m, "按键 {:?} 应切到 {:?}", k, m);
    }

    // Ctrl+E → 导出弹窗
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![key(Key::E, Modifiers::COMMAND)], 21.0).is_ok());
    assert_eq!(st.modal, Some(Modal::Export));
    st.modal = None;

    // 方向键：→ 1 帧；Shift+→ 5 帧；Alt+→ 5 秒（150 帧）
    st.playhead_frame = 100;
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![key(Key::ArrowRight, Modifiers::NONE)], 21.1).is_ok());
    assert_eq!(st.playhead_frame, 101);
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![key(Key::ArrowRight, Modifiers::SHIFT)], 21.2).is_ok());
    assert_eq!(st.playhead_frame, 106);
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![key(Key::ArrowRight, Modifiers::ALT)], 21.3).is_ok());
    assert_eq!(st.playhead_frame, 256);
    assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![key(Key::ArrowLeft, Modifiers::NONE)], 21.4).is_ok());
    assert_eq!(st.playhead_frame, 255);
}

#[test]
fn echo_returns_errors_that_trigger_auto_degrade() {
    let (ctx, mut fe, mut st, theme) = setup();
    // 1) 视口过小 → 兼容性问题（立即降级）
    let small = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0));
    let err = frame(&ctx, &mut fe, &mut st, &theme, small, vec![], 30.0).expect_err("小视口应返回错误");
    assert_eq!(err.kind, FrontendErrorKind::Compat);
    assert!(err.immediate(), "兼容性问题应立即触发降级");

    // 2) 主题 token 残缺 → 启动自检类错误（立即降级）
    let mut broken = theme.clone();
    broken.tokens.solid = egui::Color32::TRANSPARENT;
    let err = frame(&ctx, &mut fe, &mut st, &broken, screen(), vec![], 30.1).expect_err("残缺主题应返回错误");
    assert_eq!(err.kind, FrontendErrorKind::SelfCheck);
    assert!(err.immediate());

    // 3) 字体缺失 → self_check 报兼容性问题
    use mw_ui_core::frontend::FrontendProbe;
    let probe = FrontendProbe { cjk_font: false, pixels_per_point: 1.0, viewport: [1480.0, 880.0], renderer: "test".into() };
    let e = fe.self_check(&probe).expect_err("缺中文字体应自检失败");
    assert_eq!(e.kind, FrontendErrorKind::Compat);
    assert_eq!(fe.id(), FrontendId::Echo);

    // 4) 降级控制器接管：错误后自动切到 egui
    let mut ctl = mw_ui_core::degrade::DegradeController::with_defaults(FrontendId::Echo);
    assert!(ctl.on_error(&err, 30.1));
    assert_eq!(ctl.active(), FrontendId::Egui);
    assert!(ctl.auto_degraded());
}

#[test]
fn renders_narrow_and_compact_sizes() {
    let (ctx, mut fe, mut st, mut theme) = setup();
    for (w, h) in [(900.0, 560.0), (1000.0, 640.0), (1280.0, 720.0), (1920.0, 1080.0)] {
        let r = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
        for m in Mode::ALL {
            st.switch_mode(m);
            let res = frame(&ctx, &mut fe, &mut st, &theme, r, vec![], 40.0);
            assert!(res.is_ok(), "{w}x{h} {:?} 失败: {:?}", m, res.err());
        }
        st.open_guide();
        assert!(frame(&ctx, &mut fe, &mut st, &theme, r, vec![], 40.1).is_ok(), "{w}x{h} 引导失败");
        st.view = View::Workspace;
    }
    // 引导窄屏抽屉：≤850 / ≤1180 / ≤720
    st.open_guide();
    st.guide.selected = Some(1);
    for w in [1180.0, 1000.0, 850.0, 800.0] {
        let r = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 700.0));
        assert!(frame(&ctx, &mut fe, &mut st, &theme, r, vec![], 41.0).is_ok(), "引导窄屏 {w} 失败");
    }
    // studio 皮肤（外壳尺寸不同 48/48/25/28）与 macos 皮肤
    for skin in [Skin::Studio, Skin::Macos] {
        theme = Theme::from_scheme(skin, Scheme::Dark);
        st.view = View::Workspace;
        for m in Mode::ALL {
            st.mode = m;
            assert!(frame(&ctx, &mut fe, &mut st, &theme, screen(), vec![], 42.0).is_ok(), "{skin:?} {:?} 失败", m);
        }
    }
    // 主题派生视觉与首选项默认值
    let cfg = NativeConfig::default();
    assert_eq!(cfg.skin_enum().id(), "echo");
    assert_eq!(cfg.scheme_pref(), SchemePref::Auto);
    assert_eq!(cfg.frontend_enum(), FrontendId::Echo);
}
