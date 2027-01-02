//! egui 保底前端的无头冒烟测试。

use egui::{Context, Pos2, RawInput, Rect, Vec2};
use mw_ui_core::config::NativeConfig;
use mw_ui_core::frontend::{Frontend, FrontendId, UiEnv};
use mw_ui_core::state::{AppState, Modal, ToastLevel};
use mw_ui_core::theme::Theme;
use mw_ui_core::tokens::{Scheme, Skin};
use mw_ui_egui::EguiFrontend;

fn frame(ctx: &Context, fe: &mut EguiFrontend, st: &mut AppState, theme: &Theme, t: f64) -> Result<(), mw_ui_core::FrontendError> {
    let mut out: Result<(), mw_ui_core::FrontendError> = Ok(());
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 760.0))),
        time: Some(t),
        focused: true,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        let mut env = UiEnv::new(ctx, st, theme);
        out = fe.update(&mut env);
    });
    out
}

#[test]
fn egui_fallback_renders_with_and_without_project() {
    let ctx = Context::default();
    let cfg = NativeConfig::default();
    let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
    let mut fe = EguiFrontend::new();
    let mut st = AppState::bootstrap(&cfg, true);
    assert_eq!(fe.id(), FrontendId::Egui);
    // 未打开工程
    assert!(frame(&ctx, &mut fe, &mut st, &theme, 1.0).is_ok());
    // 打开工程
    st.open_project("示例·雪夜旧宅");
    st.switch_mode(mw_ui_core::state::Mode::Pro);
    assert!(frame(&ctx, &mut fe, &mut st, &theme, 1.1).is_ok());
    // 自动降级横幅 + 手动 egui 横幅
    st.auto_degraded = true;
    st.active_frontend = FrontendId::Egui;
    st.degrade_reason = Some("界面线程异常：测试".into());
    st.degrade_cooldown = 25.0;
    st.degrade_count = 1;
    st.toast(ToastLevel::Warn, "已自动切换到 egui 保底界面");
    assert!(frame(&ctx, &mut fe, &mut st, &theme, 1.2).is_ok());
    st.auto_degraded = false;
    assert!(frame(&ctx, &mut fe, &mut st, &theme, 1.3).is_ok());
    // 各皮肤/亮暗
    for skin in Skin::ALL {
        for scheme in [Scheme::Light, Scheme::Dark] {
            let th = Theme::from_scheme(skin, scheme);
            assert!(frame(&ctx, &mut fe, &mut st, &th, 1.4).is_ok(), "{skin:?}/{scheme:?} 失败");
        }
    }
    // 投影前 state 有 modal 时 egui 保底不依赖它
    st.modal = Some(Modal::Export);
    assert!(frame(&ctx, &mut fe, &mut st, &theme, 1.5).is_ok());
}

#[test]
fn egui_fallback_shortcuts_and_palette_work() {
    let ctx = Context::default();
    let cfg = NativeConfig::default();
    let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
    let mut fe = EguiFrontend::new();
    let mut st = AppState::bootstrap(&cfg, true);
    st.open_project("示例·雪夜旧宅");
    st.switch_mode(mw_ui_core::state::Mode::Normal);

    // 注入 1..5 快捷键切换模式（非输入态）
    let input = |events: Vec<egui::Event>, t: f64| RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 760.0))),
        time: Some(t),
        events,
        focused: true,
        ..Default::default()
    };
    let _ = ctx.run(input(vec![egui::Event::Key {
        key: egui::Key::Num5, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE,
    }], 2.0), |ctx| {
        let mut env = UiEnv::new(ctx, &mut st, &theme);
        let _ = fe.update(&mut env);
    });
    assert_eq!(st.mode, mw_ui_core::state::Mode::Battle, "非输入态按 5 应切到战斗模式");

    // Ctrl+Shift+P 打开保底命令面板并渲染
    let _ = ctx.run(input(vec![egui::Event::Key {
        key: egui::Key::P, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
    }], 2.2), |ctx| {
        let mut env = UiEnv::new(ctx, &mut st, &theme);
        assert!(fe.update(&mut env).is_ok());
    });
    assert!(frame(&ctx, &mut fe, &mut st, &theme, 2.4).is_ok());
    let _ = ctx.run(input(vec![egui::Event::Key {
        key: egui::Key::P, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
    }], 2.6), |ctx| {
        let mut env = UiEnv::new(ctx, &mut st, &theme);
        let _ = fe.update(&mut env);
    });
}
