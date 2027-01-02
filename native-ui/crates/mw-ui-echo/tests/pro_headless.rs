//! 专业模式（Pro）无头渲染与交互测试（独立文件，不改动 `headless.rs`）。

use egui::{Context, Event, Key, Modifiers, Pos2, RawInput, Rect, Vec2};
use mw_ui_core::config::NativeConfig;
use mw_ui_core::frontend::{Frontend, UiEnv};
use mw_ui_core::state::{AppState, Modal, Mode, View};
use mw_ui_core::theme::Theme;
use mw_ui_core::tokens::{Scheme, Skin};
use mw_ui_echo::EchoFrontend;

fn setup() -> (Context, EchoFrontend, AppState, Theme) {
    let ctx = Context::default();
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
    let mut cfg = NativeConfig::default();
    cfg.scheme = "light".into();
    let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
    let mut st = AppState::bootstrap(&cfg, true);
    st.open_project("示例·雪夜旧宅");
    st.view = View::Workspace;
    st.mode = Mode::Pro;
    st.now = 10.0;
    st.select_line(5); // 第 6 行，与 Web 默认一致
    (ctx, EchoFrontend::new(), st, theme)
}

fn screen() -> Rect {
    Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0))
}

fn run_frame(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme, events: Vec<Event>, t: f64) -> Result<(), mw_ui_core::FrontendError> {
    let mut out = Ok(());
    let input = RawInput { screen_rect: Some(screen()), time: Some(t), events, focused: true, ..Default::default() };
    let _ = ctx.run(input, |ctx| {
        let mut env = UiEnv::new(ctx, st, theme);
        out = fe.update(&mut env);
    });
    out
}

fn do_click(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme, x: f32, y: f32, t: f64) {
    let p = Pos2::new(x, y);
    // egui 0.29 的 click 在 pass 开头根据输入事件结算：hover 一帧，press+release 同帧，再一帧稳定
    let _ = run_frame(ctx, fe, st, theme, vec![Event::PointerMoved(p)], t);
    let _ = run_frame(ctx, fe, st, theme, vec![
        Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ], t + 0.02);
    let _ = run_frame(ctx, fe, st, theme, vec![], t + 0.04);
}

fn preset(ctx: &Context, f: u8) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-pro-quick-preset"), f));
}

#[test]
fn pro_default_script_view_renders_without_panic() {
    let (ctx, mut fe, mut st, theme) = setup();
    for i in 0..3 {
        assert!(run_frame(&ctx, &mut fe, &mut st, &theme, vec![], 10.0 + i as f64 * 0.02).is_ok());
    }
    assert_eq!(st.selection_line, 5);
}

#[test]
fn pro_quickbar_timeline_and_full_preview_switch_and_esc() {
    let (ctx, mut fe, mut st, theme) = setup();
    assert!(run_frame(&ctx, &mut fe, &mut st, &theme, vec![], 10.0).is_ok());
    // 点击「时间轴模式」（Web 绝对 [720,44,91,28]）
    do_click(&ctx, &mut fe, &mut st, &theme, 765.0, 58.0, 10.1);
    assert!(!st.focus_preview);

    // 点击右侧组「剧本」tab（wb-head 在 [1136,82,338,30]，tab 顺序：属性 素材库 剧本）
    do_click(&ctx, &mut fe, &mut st, &theme, 1275.0, 96.0, 10.3);

    // 点击「完全预览」[817,44,78,28]
    do_click(&ctx, &mut fe, &mut st, &theme, 856.0, 58.0, 10.4);
    assert!(st.focus_preview, "完全预览应开启 st.focus_preview");

    // Esc 退出完全预览，回到剧本对照
    let esc = Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    assert!(run_frame(&ctx, &mut fe, &mut st, &theme, vec![esc], 10.6).is_ok());
    assert!(!st.focus_preview, "Esc 后应退出完全预览");
    assert!(run_frame(&ctx, &mut fe, &mut st, &theme, vec![], 10.7).is_ok());

    // preset 通道同步
    preset(&ctx, 2);
    assert!(run_frame(&ctx, &mut fe, &mut st, &theme, vec![], 10.8).is_ok());
    preset(&ctx, 3);
    assert!(run_frame(&ctx, &mut fe, &mut st, &theme, vec![], 10.9).is_ok());
    assert!(run_frame(&ctx, &mut fe, &mut st, &theme, vec![], 10.95).is_ok());
    assert!(st.focus_preview);
    preset(&ctx, 0);
    assert!(run_frame(&ctx, &mut fe, &mut st, &theme, vec![], 11.0).is_ok());
    assert!(!st.focus_preview);
}

#[test]
fn pro_card_click_selects_line_and_seeks_playhead() {
    let (ctx, mut fe, mut st, theme) = setup();
    preset(&ctx, 0);
    assert!(run_frame(&ctx, &mut fe, &mut st, &theme, vec![], 12.0).is_ok());
    // 第 2 行卡片（Web 绝对 [354,193,377,82]，完全可见，stmt.start=0）点击
    let before_frame = st.playhead_frame;
    assert!(before_frame != 0);
    do_click(&ctx, &mut fe, &mut st, &theme, 440.0, 232.0, 12.1);
    assert_eq!(st.selection_line, 1, "点击第 2 行卡片应选中 0-based 下标 1");
    assert_ne!(st.playhead_frame, before_frame, "点击卡片应 seek 到该行起始帧");
    let expected_start = st.stmt_of_line(2).map(|s| s.start).unwrap_or(0);
    if expected_start > 0 {
        assert_eq!(st.playhead_frame, expected_start);
    }
}

#[test]
fn pro_inspector_tab_and_add_line_write_back_rgl() {
    let (ctx, mut fe, mut st, theme) = setup();
    preset(&ctx, 0);
    assert!(run_frame(&ctx, &mut fe, &mut st, &theme, vec![], 13.0).is_ok());
    // 切左栏「属性」tab [135,85,42,23]
    do_click(&ctx, &mut fe, &mut st, &theme, 156.0, 96.0, 13.1);
    // 切回素材库 tab [78,85,54,23]
    do_click(&ctx, &mut fe, &mut st, &theme, 105.0, 96.0, 13.3);
    // 点击「加台词」按钮 [454,116,60,26]
    let before_len = st.rgl.split('\n').count();
    do_click(&ctx, &mut fe, &mut st, &theme, 484.0, 129.0, 13.5);
    let preview_txt: String = st.rgl.chars().take(60).collect();
    assert!(st.rgl.contains("[旁白]:新台词"), "加台词应写入 rgl，当前 rgl 片段：{}", preview_txt);
    assert_eq!(st.rgl.split('\n').count(), before_len + 1);

    // 源码模式切换 + 渲染检查
    fe.ui.code_mode = true;
    fe.ui.rgl_buf = st.rgl.clone();
    assert!(run_frame(&ctx, &mut fe, &mut st, &theme, vec![], 13.6).is_ok());
    fe.ui.code_mode = false;

    // 打开工程弹窗联动按钮（左下角「打开工程」[265,575,62,23]）
    do_click(&ctx, &mut fe, &mut st, &theme, 296.0, 586.0, 13.7);
    assert_eq!(st.modal, Some(Modal::OpenProject));
}

#[test]
fn pro_dark_theme_and_compact_sizes_do_not_panic() {
    let (ctx, mut fe, mut st, _theme) = setup();
    for scheme in [Scheme::Dark, Scheme::Light] {
        let theme = Theme::from_scheme(Skin::Echo, scheme);
        for f in [0u8, 2, 3, 0] {
            preset(&ctx, f);
            for (w, h) in [(900.0, 560.0), (1280.0, 720.0), (1480.0, 880.0), (1920.0, 1080.0)] {
                let mut out = Ok(());
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h))),
                    time: Some(20.0),
                    focused: true,
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    let mut env = UiEnv::new(ctx, &mut st, &theme);
                    out = fe.update(&mut env);
                });
                assert!(out.is_ok(), "scheme={:?} focus={} {w}x{h} 渲染失败", scheme, f);
            }
        }
    }
}
