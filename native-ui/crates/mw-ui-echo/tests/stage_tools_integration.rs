//! 集成验收测试：演出台曲线编辑器与 FX Console 在完整 EchoFrontend 下的挂载。
use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use mw_ui_core::config::NativeConfig;
use mw_ui_core::frontend::{Frontend, UiEnv};
use mw_ui_core::state::{AppState, Mode};
use mw_ui_core::theme::Theme;
use mw_ui_core::tokens::{Scheme, Skin};
use mw_ui_echo::EchoFrontend;

fn init_fonts(ctx: &Context) {
    let mut fdefs = egui::FontDefinitions::default();
    if let Ok(bytes) = std::fs::read("E:/网页小工具/摸工坊/frontend/skins/echo/fonts/SourceHanSansCN-Regular.otf") {
        fdefs.font_data.insert("test-cjk".into(), egui::FontData::from_owned(bytes));
        fdefs.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "test-cjk".into());
    }
    if let Ok(bytes) = std::fs::read("C:/Windows/Fonts/msyhbd.ttc") {
        fdefs.font_data.insert("test-bold".into(), egui::FontData::from_owned(bytes));
        fdefs.families.insert(egui::FontFamily::Name("mw-bold".into()), vec!["test-bold".into(), "test-cjk".into()]);
    } else {
        fdefs.families.insert(egui::FontFamily::Name("mw-bold".into()), vec!["test-cjk".into()]);
    }
    ctx.set_fonts(fdefs);
    mw_ui_echo::widgets::BOLD_READY.store(true, std::sync::atomic::Ordering::Relaxed);
}

fn frame(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme, events: Vec<Event>, t: f64) {
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0))), time: Some(t), events, focused: true, ..Default::default() };
    ctx.run(input, |ctx| {
        let mut env = UiEnv::new(ctx, st, theme);
        fe.update(&mut env).expect("echo update ok");
    });
}

fn click(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme, p: Pos2, t: &mut f64) {
    *t += 0.05; frame(ctx, fe, st, theme, vec![Event::PointerMoved(p)], *t);
    *t += 0.05; frame(ctx, fe, st, theme, vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }], *t);
    *t += 0.05; frame(ctx, fe, st, theme, vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }], *t);
    *t += 0.05; frame(ctx, fe, st, theme, vec![], *t);
}

#[test]
fn composer_graph_and_fx_console_integrated_in_echo() {
    let ctx = Context::default();
    init_fonts(&ctx);
    let cfg = NativeConfig::default();
    let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
    let mut st = AppState::bootstrap(&cfg, true);
    st.open_project("示例·雪夜旧宅");
    st.switch_mode(Mode::Composer);
    let mut fe = EchoFrontend::new();
    let mut t = 1.0;
    for _ in 0..5 { t += 0.1; frame(&ctx, &mut fe, &mut st, &theme, vec![], t); }

    // Ctrl+Space 呼出 FX Console
    t += 0.05;
    frame(&ctx, &mut fe, &mut st, &theme, vec![Event::Key { key: Key::Space, physical_key: Some(Key::Space), pressed: true, repeat: false, modifiers: Modifiers::COMMAND }], t);
    t += 0.05;
    frame(&ctx, &mut fe, &mut st, &theme, vec![Event::Key { key: Key::Space, physical_key: Some(Key::Space), pressed: false, repeat: false, modifiers: Modifiers::COMMAND }], t);
    t += 0.05;
    frame(&ctx, &mut fe, &mut st, &theme, vec![], t);
    let fx_open = ctx.data(|d| d.get_temp::<mw_ui_echo::fx_console::FxConsoleState>(egui::Id::new("mw-fx-console-state")).map(|f| f.open).unwrap_or(false));
    assert!(fx_open, "Ctrl+Space 应在 EchoFrontend 中呼出 FX Console 面板");

    // Esc 关闭 FX Console
    t += 0.05;
    frame(&ctx, &mut fe, &mut st, &theme, vec![Event::Key { key: Key::Escape, physical_key: Some(Key::Escape), pressed: true, repeat: false, modifiers: Modifiers::NONE }], t);
    t += 0.05;
    frame(&ctx, &mut fe, &mut st, &theme, vec![], t);
    let fx_still = ctx.data(|d| d.get_temp::<mw_ui_echo::fx_console::FxConsoleState>(egui::Id::new("mw-fx-console-state")).map(|f| f.open).unwrap_or(false));
    assert!(!fx_still, "Esc 应关闭 FX Console 面板");

    // 切到「演出编辑」页签并点「曲线图」按钮
    click(&ctx, &mut fe, &mut st, &theme, Pos2::new(325.0, 62.0), &mut t);
    let mut opened = ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-composer-graph-open")).unwrap_or(false));
    for (x, y) in [(1258.0f32, 688.0f32), (1268.0, 690.0), (1248.0, 686.0), (1195.0, 688.0), (1184.0, 690.0)] {
        if opened { break; }
        click(&ctx, &mut fe, &mut st, &theme, Pos2::new(x, y), &mut t);
        opened = ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-composer-graph-open")).unwrap_or(false));
    }
    assert!(opened, "点击底部「曲线图」或「FX 快捷特效」按钮后界面状态必须响应");
}
