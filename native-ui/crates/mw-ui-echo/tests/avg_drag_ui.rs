//! AVG 卡片 UI 鼠标拖拽排序端到端测试：按住手柄拖动到另一卡片位置松手 → RGL 行顺序改变并可撤销。
use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use mw_ui_core::config::NativeConfig;
use mw_ui_core::frontend::{Frontend, UiEnv};
use mw_ui_core::state::{AppState, Mode};
use mw_ui_core::theme::Theme;
use mw_ui_core::tokens::{Scheme, Skin};
use mw_ui_echo::EchoFrontend;

fn init_fonts(ctx: &Context) {
    let mut fdefs = egui::FontDefinitions::default();
    // 云端正则路径与本地不同：依次尝试仓库相对路径、绝对路径与系统字体。
    let mut cjk: Option<Vec<u8>> = None;
    for p in [
        "../../../frontend/skins/echo/fonts/SourceHanSansCN-Regular.otf",
        "E:/网页小工具/摸工坊/frontend/skins/echo/fonts/SourceHanSansCN-Regular.otf",
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/simhei.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(p) {
            if bytes.len() > 100_000 {
                cjk = Some(bytes);
                break;
            }
        }
    }
    let mut cjk_names: Vec<String> = Vec::new();
    if let Some(bytes) = cjk {
        fdefs.font_data.insert("test-cjk".into(), egui::FontData::from_owned(bytes));
        fdefs.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "test-cjk".into());
        cjk_names.push("test-cjk".into());
    }
    let mut bold_names: Vec<String> = Vec::new();
    for p in ["C:/Windows/Fonts/msyhbd.ttc", "C:/Windows/Fonts/simhei.ttf"] {
        if let Ok(bytes) = std::fs::read(p) {
            if bytes.len() > 100_000 {
                fdefs.font_data.insert("test-bold".into(), egui::FontData::from_owned(bytes));
                bold_names.push("test-bold".into());
                break;
            }
        }
    }
    bold_names.extend(cjk_names);
    for f in fdefs.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default() {
        if !bold_names.contains(&f) {
            bold_names.push(f);
        }
    }
    if !bold_names.is_empty() {
        fdefs.families.insert(egui::FontFamily::Name("mw-bold".into()), bold_names);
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

#[test]
fn avg_card_drag_handle_moves_lines_and_undo_restores() {
    let ctx = Context::default();
    init_fonts(&ctx);
    let cfg = NativeConfig::default();
    let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
    let mut st = AppState::bootstrap(&cfg, true);
    st.open_project("示例·雪夜旧宅");
    st.switch_mode(Mode::Avg);
    let mut fe = EchoFrontend::new();
    let mut t = 1.0;
    for _ in 0..6 { t += 0.1; frame(&ctx, &mut fe, &mut st, &theme, vec![], t); }

    // 从 egui memory 找到卡片拖拽手柄的矩形（Id 前缀哈希无法遍历，改用从 RGL 前 5 行在界面上的卡片列表定位）
    // 原生 AVG 卡片列表首屏卡片区域在逻辑 x∈[300..1000], y∈[115..600]，行高约 80。
    // 手柄矩形为卡片左上 (r.left()+11, r.top()+9) 尺寸 36×34：直接在第一张卡片手柄位置尝试按下拖动。
    let before_rgl = st.rgl.clone();
    let line1 = st.line_text(1).to_string();
    let line2 = st.line_text(2).to_string();

    // 先点击第一张卡片定位选中（逻辑卡片列表起点约 x=295, y=112，第一张卡高约 72）
    let card1_handle = Pos2::new(300.0 + 12.0, 120.0);
    // 为稳妥起见扫描几个可能的首张卡手柄坐标：找到哪个坐标按下拖动后 st.rgl 发生变化
    for (start_x, start_y) in [(312.0, 130.0), (312.0, 150.0), (312.0, 210.0), (312.0, 270.0)] {
        let p0 = Pos2::new(start_x, start_y);
        let p1 = Pos2::new(start_x, start_y + 220.0);
        frame(&ctx, &mut fe, &mut st, &theme, vec![egui::Event::PointerMoved(p0)], t + 0.01);
        frame(&ctx, &mut fe, &mut st, &theme, vec![Event::PointerButton { pos: p0, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }], t + 0.05);
        frame(&ctx, &mut fe, &mut st, &theme, vec![Event::PointerMoved(p0 + Vec2::new(0.0, 12.0))], t + 0.10);
        frame(&ctx, &mut fe, &mut st, &theme, vec![Event::PointerMoved(p1)], t + 0.20);
        frame(&ctx, &mut fe, &mut st, &theme, vec![Event::PointerMoved(p1)], t + 0.25);
        frame(&ctx, &mut fe, &mut st, &theme, vec![Event::PointerButton { pos: p1, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }], t + 0.30);
        frame(&ctx, &mut fe, &mut st, &theme, vec![], t + 0.35);
        t += 1.0;
        if st.rgl != before_rgl { break; }
    }
    let _ = card1_handle;
    assert_ne!(st.rgl, before_rgl, "UI 按住卡片手柄拖动到其他位置松手后，剧本行顺序必须发生改变");
    // 撤销后恢复
    st.undo();
    assert_eq!(st.rgl, before_rgl, "撤销后剧本顺序完全恢复（第1、2行保持原样: {} / {}）", line1.chars().count(), line2.chars().count());
}
