use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use mw_ui_core::config::NativeConfig;
use mw_ui_core::frontend::{Frontend, UiEnv};
use mw_ui_core::state::{AppState, Modal, Mode};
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
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0))),
        time: Some(t),
        events,
        focused: true,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        let mut env = UiEnv::new(ctx, st, theme);
        fe.update(&mut env).expect("echo update");
    });
}

fn click_at(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme, p: Pos2, t: &mut f64) {
    *t += 0.05;
    frame(ctx, fe, st, theme, vec![Event::PointerMoved(p)], *t);
    *t += 0.05;
    frame(ctx, fe, st, theme, vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }], *t);
    *t += 0.05;
    frame(ctx, fe, st, theme, vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }], *t);
    *t += 0.05;
    frame(ctx, fe, st, theme, vec![], *t);
}

fn press_key(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme, key: Key, mods: Modifiers, t: &mut f64) {
    *t += 0.05;
    frame(ctx, fe, st, theme, vec![Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: mods }], *t);
    *t += 0.05;
    frame(ctx, fe, st, theme, vec![Event::Key { key, physical_key: Some(key), pressed: false, repeat: false, modifiers: mods }], *t);
}

#[test]
fn topbar_and_timeline_buttons_open_modals_and_escape_closes() {
    let ctx = Context::default();
    init_fonts(&ctx);
    let cfg = NativeConfig::default();
    let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
    let mut st = AppState::bootstrap(&cfg, true);
    st.open_project("示例·雪夜旧宅");
    st.switch_mode(Mode::Pro);
    st.select_line(5);
    let mut fe = EchoFrontend::new();
    let mut t = 1.0;
    for _ in 0..5 { t += 0.1; frame(&ctx, &mut fe, &mut st, &theme, vec![], t); }

    // 顶栏 AI 按钮
    click_at(&ctx, &mut fe, &mut st, &theme, Pos2::new(1305.0, 21.0), &mut t);
    assert_eq!(st.modal, Some(Modal::AiAssistant), "点击顶栏 AI 按钮应打开 AI 弹窗");

    // 顶栏导出按钮（AI 弹窗打开时点顶栏也应能切换）
    st.modal = None;
    for _ in 0..3 { t += 0.1; frame(&ctx, &mut fe, &mut st, &theme, vec![], t); }
    click_at(&ctx, &mut fe, &mut st, &theme, Pos2::new(1435.0, 21.0), &mut t);
    assert_eq!(st.modal, Some(Modal::Export), "点击顶栏导出按钮应打开导出弹窗");

    // Esc 关闭导出弹窗
    press_key(&ctx, &mut fe, &mut st, &theme, Key::Escape, Modifiers::NONE, &mut t);
    assert_eq!(st.modal, None, "Esc 应关闭导出弹窗");

    // 时间轴右上「演出模板」按钮（约逻辑 1382, 662）
    click_at(&ctx, &mut fe, &mut st, &theme, Pos2::new(1382.0, 662.0), &mut t);
    let tpl_open = ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-tl-tpl-open"))).unwrap_or(false);
    assert!(tpl_open, "点击演出模板按钮应打开模板库浮层");

    // Esc 必须能关掉演出模板浮层
    press_key(&ctx, &mut fe, &mut st, &theme, Key::Escape, Modifiers::NONE, &mut t);
    let tpl_still = ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-tl-tpl-open"))).unwrap_or(false);
    assert!(!tpl_still, "Esc 后演出模板浮层必须关闭");
}

#[test]
fn extras_panels_render_and_coach_flow_works() {
    let ctx = Context::default();
    init_fonts(&ctx);
    let cfg = NativeConfig::default();
    let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
    let mut st = AppState::bootstrap(&cfg, true);
    st.open_project("示例·雪夜旧宅");
    st.switch_mode(Mode::Pro);
    let mut fe = EchoFrontend::new();
    let mut t = 1.0;
    for m in [Modal::Backups, Modal::AiAssistant, Modal::Workshop] {
        st.modal = Some(m);
        for _ in 0..3 { t += 0.1; frame(&ctx, &mut fe, &mut st, &theme, vec![], t); }
        press_key(&ctx, &mut fe, &mut st, &theme, Key::Escape, Modifiers::NONE, &mut t);
        assert_eq!(st.modal, None);
    }
    // 教练层
    let (title, steps) = mw_ui_echo::extras::extract_lesson_steps("lesson:move");
    assert!(!steps.is_empty(), "第 1 课应提取出步骤，got {title}");
    mw_ui_echo::extras::start_coach(&mut st, &title, steps);
    st.coach_active = true;
    for _ in 0..3 { t += 0.1; frame(&ctx, &mut fe, &mut st, &theme, vec![], t); }
    press_key(&ctx, &mut fe, &mut st, &theme, Key::Escape, Modifiers::NONE, &mut t);
    assert!(!st.coach_active, "Esc 应退出教练层");
}

#[test]
fn multi_insert_and_ctrl_k_split_write_back_cleanly() {
    let ctx = Context::default();
    init_fonts(&ctx);
    let cfg = NativeConfig::default();
    let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
    let mut st = AppState::bootstrap(&cfg, true);
    st.open_project("示例·雪夜旧宅");
    st.switch_mode(Mode::Pro);
    st.select_line(5); // 第 6 行对白
    let mut fe = EchoFrontend::new();
    let mut t = 1.0;
    for _ in 0..5 { t += 0.1; frame(&ctx, &mut fe, &mut st, &theme, vec![], t); }

    // Ctrl+K 切开：播放头放到第 6 句中间
    let s6 = st.stmt_of_line(6).unwrap().start;
    let f6 = st.stmt_of_line(6).unwrap().frames;
    assert!(f6 > 4, "第 6 句应有足够时长供切开, frames={f6}");
    let raw_before = st.line_text(6).to_string();
    st.playhead_frame = (s6 + f6 / 2) as u32;
    for _ in 0..3 { t += 0.1; frame(&ctx, &mut fe, &mut st, &theme, vec![], t); }
    let n_before = st.rgl.lines().count();
    let ov_before = st.doc_raw.as_ref().and_then(|d| d.get("overrides").cloned());
    press_key(&ctx, &mut fe, &mut st, &theme, Key::K, Modifiers::COMMAND, &mut t);
    for _ in 0..3 { t += 0.1; frame(&ctx, &mut fe, &mut st, &theme, vec![], t); }
    let n_after = st.rgl.lines().count();
    assert_eq!(n_after, n_before + 1, "Ctrl+K 应在句中插入切开后半句: before={n_before}, after={n_after}");
    let l6_new = st.line_text(6).to_string();
    let l7_new = st.line_text(7).to_string();
    assert!(l6_new.starts_with("[") && l7_new.starts_with("["), "切开后两句都应保留说话人前缀: {l6_new} | {l7_new}");
    assert_ne!(l6_new, l7_new, "切开后两句文本应不同");
    // 撤销
    st.undo();
    for _ in 0..3 { t += 0.1; frame(&ctx, &mut fe, &mut st, &theme, vec![], t); }
    assert_eq!(st.rgl.lines().count(), n_before, "撤销后行数应恢复");
    assert_eq!(st.line_text(6), raw_before, "撤销后第 6 行原文应完全恢复");
    assert_eq!(st.doc_raw.as_ref().and_then(|d| d.get("overrides").cloned()), ov_before, "撤销后 overrides.duration 覆盖也必须完全恢复");

    // 多人互动纯函数写回编译（离线样例快照可运行 set_script）
    let inter = mw_ui_echo::pro::pro_timeline::pro_tl_extra::build_interactive_lines(0, true, 0, "小白", &["小白".to_string(), "小黑".to_string()], true);
    assert!(inter.first().map(|s| s.as_str()) == Some("<interactive:settings>:double"));
    assert!(inter.last().map(|s| s.as_str()) == Some("<interactive:turn>:off"));
}
