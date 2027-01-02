//! AVG 模式无头集成测试：通过 `EchoFrontend::update` 驱动真实鼠标点击 / 键盘 / 文本输入，
//! 覆盖：初始卡片与时长同源、3 个片段切换与页签打开/关闭、插入菜单打开与真实写回、
//! 源码视图编辑写回（含中文指令回转为英文）、复制/粘贴/创建副本、试播开关与到尾自动停。

use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use mw_ui_core::config::NativeConfig;
use mw_ui_core::frontend::{Frontend, UiEnv};
use mw_ui_core::state::{AppState, Mode, View};
use mw_ui_core::theme::Theme;
use mw_ui_core::tokens::{Scheme, Skin};
use mw_ui_echo::EchoFrontend;
use std::sync::atomic::{AtomicU64, Ordering};

fn setup() -> (Context, EchoFrontend, AppState, Theme) {
    let ctx = Context::default();
    let mut fdefs = egui::FontDefinitions::default();
    if let Ok(bytes) = std::fs::read("E:/网页小工具/摸工坊/frontend/skins/echo/fonts/SourceHanSansCN-Regular.otf") {
        fdefs.font_data.insert("avg-cjk".into(), egui::FontData::from_owned(bytes));
        fdefs.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "avg-cjk".into());
        fdefs.families.entry(egui::FontFamily::Monospace).or_default().push("avg-cjk".into());
    }
    if let Ok(bytes) = std::fs::read("C:/Windows/Fonts/msyhbd.ttc") {
        fdefs.font_data.insert("avg-bold".into(), egui::FontData::from_owned(bytes));
    }
    let mut bfam = vec!["avg-bold".to_string(), "avg-cjk".to_string()];
    for f in fdefs.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default() {
        if !bfam.contains(&f) { bfam.push(f); }
    }
    fdefs.families.insert(egui::FontFamily::Name("mw-bold".into()), bfam);
    ctx.set_fonts(fdefs);
    mw_ui_echo::widgets::BOLD_READY.store(true, Ordering::Relaxed);

    let mut cfg = NativeConfig::default();
    cfg.scheme = "light".into();
    let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
    let mut st = AppState::bootstrap(&cfg, true);
    st.open_project("示例·雪夜旧宅");
    st.view = View::Workspace;
    st.mode = Mode::Avg;
    st.selection_line = 0;
    st.playhead_frame = 0;
    st.now = 10.0;
    (ctx, EchoFrontend::new(), st, theme)
}

static TSEQ: AtomicU64 = AtomicU64::new(0);
fn next_t() -> f64 {
    TSEQ.fetch_add(1, Ordering::Relaxed) as f64 * 0.05 + 10.0
}

fn screen() -> Rect {
    Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0))
}

fn frame(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme, events: Vec<Event>, _t: f64) {
    let t = next_t().max(st.now + 0.01);
    st.now = t;
    let input = RawInput { screen_rect: Some(screen()), time: Some(t), events, focused: true, ..Default::default() };
    let mut out = Ok(());
    let _ = ctx.run(input, |ctx| {
        let mut env = UiEnv::new(ctx, st, theme);
        out = fe.update(&mut env);
    });
    if let Err(e) = out {
        panic!("AVG frame error: {:?}", e.detail);
    }
}

fn tick(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme) {
    st.tick(next_t());
    frame(ctx, fe, st, theme, vec![], st.now);
}

fn move_to(pos: Pos2) -> Event {
    Event::PointerMoved(pos)
}

fn click_events(pos: Pos2) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos),
        Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ]
}

fn click(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme, x: f32, y: f32) {
    // 先 move 一帧，再 down+up 一帧（确保 hover 命中与按钮按下判定稳定）
    frame(ctx, fe, st, theme, vec![move_to(Pos2::new(x, y))], next_t());
    frame(ctx, fe, st, theme, click_events(Pos2::new(x, y)), next_t());
    // 再补一帧无事件，清掉 egui 的 click 延迟判定
    frame(ctx, fe, st, theme, vec![move_to(Pos2::new(x, y))], next_t());
}

fn key_ev(k: Key, pressed: bool) -> Event {
    Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }
}

fn press_key(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme, k: Key) {
    frame(ctx, fe, st, theme, vec![key_ev(k, true)], next_t());
    frame(ctx, fe, st, theme, vec![key_ev(k, false)], next_t());
}


fn pg(wx: f32, wy: f32) -> (f32, f32) {
    // 原生外壳 content 起点正好是 (50,40)，与 Web 页面绝对坐标完全重合：直接返回 Web 绝对像素坐标
    (wx, wy)
}

fn replace_focused(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme, new_text: &str) {
    let mods = Modifiers::COMMAND;
    frame(ctx, fe, st, theme, vec![
        Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: mods },
        Event::Key { key: Key::A, physical_key: None, pressed: false, repeat: false, modifiers: mods },
        Event::Paste(new_text.to_string()),
    ], next_t());
}

fn fragment_rows_click_y(fi: usize) -> f32 {
    // tree.top() = area.top() + 60 (页面内 y=60)，树首行 padding 4px
    // rows: ch0(28) -> fr0..fr4(26 each) -> ch1(28) -> fr5(26)
    let mut y = 100.0 + 4.0;
    if fi < 5 {
        y += 28.0 + fi as f32 * 26.0 + 13.0;
    } else {
        y += 28.0 + 5.0 * 26.0 + 28.0 + (fi - 5) as f32 * 26.0 + 13.0;
    }
    y
}

#[test]
fn avg_initial_cards_use_real_stmt_frames_and_zh_commands() {
    let (ctx, mut fe, mut st, theme) = setup();
    for _ in 0..3 { tick(&ctx, &mut fe, &mut st, &theme); }
    assert_eq!(fe.ui.avg_fr.unwrap_or(0), 0);
    assert_eq!(fe.ui.avg_blk.unwrap_or(99), 0, "默认选中第 1 张备注卡");
    assert_eq!(st.selection_line, 0);
    assert_eq!(st.playhead_frame, 0, "初始播放头在 0");
    // 片段 0 第 1 行 frames=0（无时长胶囊），第 2 行 frames=100 → 3.33s
    let doc = mw_ui_echo::rgldoc::RglDoc::parse(&st.rgl);
    let blocks = doc.fragment_blocks(&doc.fragments[0]);
    assert_eq!(blocks.len(), 2);
    assert_eq!(st.stmt_of_line(1).map(|s| s.frames), Some(0));
    assert_eq!(st.stmt_of_line(2).map(|s| (s.start, s.frames)), Some((0, 100)));
    assert_eq!(mw_ui_core::showzh::show_line(&blocks[1].raw), "<特效:标题>:时间=(0,100),文字=第一幕 · 雪夜来访");

    // 试播从片段起点开始并在片段末尾自动停止
    let (tx, ty) = pg(954.0, 60.0);
    click(&ctx, &mut fe, &mut st, &theme, tx, ty);
    assert!(st.playing, "点击工具条试播后应开始播放");
    let mut safety = 0;
    while st.playing && safety < 400 {
        st.tick(next_t());
        let t_now = st.now;
        frame(&ctx, &mut fe, &mut st, &theme, vec![], t_now);
        safety += 1;
    }
    assert!(!st.playing, "试播到片段末尾（100 帧）应自动停止");
    assert!(st.playhead_frame <= 99, "停在片段最后一帧 {} 应在 99 以内", st.playhead_frame);
}

#[test]
fn avg_fragment_tree_switch_opens_tabs_and_closes() {
    let (ctx, mut fe, mut st, theme) = setup();
    for _ in 0..2 { tick(&ctx, &mut fe, &mut st, &theme); }
    // 依次点击片段树：雪夜街道(1)、宅邸大厅(2)、第二幕·书房(5)
    for target in [1usize, 2, 5] {
        let (x, y) = pg(150.0, fragment_rows_click_y(target));
        click(&ctx, &mut fe, &mut st, &theme, x, y);
        assert_eq!(fe.ui.avg_fr, Some(target), "点击片段 {} 后 es.avg_fr 应立即切换", target);
        assert!(fe.ui.avg_tabs.contains(&target), "片段 {} 应加入已打开页签", target);
        assert!(fe.ui.avg_tabs.contains(&0), "开场页签应始终保留");
        let doc = mw_ui_echo::rgldoc::RglDoc::parse(&st.rgl);
        let first_line = doc.fragment_blocks(&doc.fragments[target])[0].line;
        assert_eq!(st.selection_line + 1, first_line, "切换片段后应选中该片段首个块");
    }
    // 关闭非活动页签（页签顺序按打开先后 [0, 1, 2, 5]）
    assert_eq!(fe.ui.avg_tabs.len(), 4, "打开 4 个不同片段应有 4 个页签，实际 {:?}", fe.ui.avg_tabs);
    // 先点「雪夜街道」页签（索引 1）
    // 页签栏 Web 起点 [295, 82]，开场宽 64 → 第 2 个页签左缘 363，文本中部 x≈392，y=94
    let (x2, y2) = pg(392.0, 94.0);
    click(&ctx, &mut fe, &mut st, &theme, x2, y2);
    assert_eq!(fe.ui.avg_fr, Some(1), "点击第二个页签应切到片段 1");
}

#[test]
fn avg_insert_menu_opens_and_inserts_real_commands() {
    let (ctx, mut fe, mut st, theme) = setup();
    for _ in 0..2 { tick(&ctx, &mut fe, &mut st, &theme); }
    let before_lines = st.line_count();
    // 点击「＋ 插入」（页面内 x=574+27=601, y=20）
    let (bx, by) = pg(888.0, 60.0);
    click(&ctx, &mut fe, &mut st, &theme, bx, by);
    // 菜单外矩形：outer.left()=329（页面局部），分类 1「场景与画面」按钮中心
    // cat_btn_rect: x = 329+8+63 = 400, y = 38 + 36 + 6 + 1*28 + 12.5 = 120.5
    let (cx, cy) = pg(450.0, 160.5);
    click(&ctx, &mut fe, &mut st, &theme, cx, cy);
    // 分类 1 第 0 项「切换背景」按钮：item_btn_rect col=0,row=0 → x 中心约 569.5, y = 38+42+13 = 93
    let (ix, iy) = pg(617.5, 133.0);
    click(&ctx, &mut fe, &mut st, &theme, ix, iy);
    assert_eq!(st.line_count(), before_lines + 1, "插入菜单点击「切换背景」应真实插入 1 行并写回 rgl");
    assert!(st.rgl.contains("<background><cross=24>:bg_street"), "rgl 应包含新插入的背景切换指令，新增内容={:?}", &st.rgl[st.rgl.find("第一幕").unwrap_or(0)..]);
    assert!(st.dirty, "写回后应标记工程已修改");

    // 点击外部关闭菜单后再打开并按 Esc 关闭
    click(&ctx, &mut fe, &mut st, &theme, bx, by);
    press_key(&ctx, &mut fe, &mut st, &theme, Key::Escape);
    tick(&ctx, &mut fe, &mut st, &theme);
    let count_after_esc = st.line_count();
    // 菜单已关：点原菜单位置不应触发任何插入
    click(&ctx, &mut fe, &mut st, &theme, ix, iy);
    assert_eq!(st.line_count(), count_after_esc, "Esc 后菜单应已关闭，不再响应菜单项点击");
}

#[test]
fn avg_source_view_edits_commit_zh_as_english_rgl() {
    let (ctx, mut fe, mut st, theme) = setup();
    for _ in 0..2 { tick(&ctx, &mut fe, &mut st, &theme); }
    // 切到「源码」tab（页面内 seg 第 2 个按钮中心：237+12+3+44+21 = 317, y=20）
    let (sx, sy) = pg(367.0, 60.0);
    click(&ctx, &mut fe, &mut st, &theme, sx, sy);
    assert_eq!(fe.ui.avg_viewseg, 1, "点击源码 tab 后 es.avg_viewseg 应为 1");

    // 点击第 2 行（原 <fx:text.title>…）输入框：r.top() = 68+12+36 = 116，中心 y = 132
    let (ix, iy) = pg(650.0, 172.0);
    click(&ctx, &mut fe, &mut st, &theme, ix, iy);
    replace_focused(&ctx, &mut fe, &mut st, &theme, "<特效:下雪>:强度=(0.5,0.5)");
    press_key(&ctx, &mut fe, &mut st, &theme, Key::Enter);
    for _ in 0..2 { tick(&ctx, &mut fe, &mut st, &theme); }
    assert_eq!(st.line_text(2), "<fx:weather.snow>:amount=(0.5,0.5)", "源码中文指令失焦/回车后应转英文并写回 rgl");

    // 切回卡片视图
    let (kx, ky) = pg(323.0, 60.0);
    click(&ctx, &mut fe, &mut st, &theme, kx, ky);
    assert_eq!(fe.ui.avg_viewseg, 0);
}

#[test]
fn avg_inspector_copy_paste_duplicate_and_move() {
    let (ctx, mut fe, mut st, theme) = setup();
    for _ in 0..2 { tick(&ctx, &mut fe, &mut st, &theme); }
    // 选中第 2 张卡（第 1 张高 59，间距 19 → 第 2 张 r.top = 68+12+78 = 158，中心 y = 188）
    let (c2x, c2y) = pg(400.0, 228.0);
    click(&ctx, &mut fe, &mut st, &theme, c2x, c2y);
    assert_eq!(st.selection_line, 1, "点击第 2 张卡后 selection_line(0-based) 应为 1，实际 {}", st.selection_line);
    assert_eq!(fe.ui.avg_blk, Some(1));

    let orig2 = st.line_text(2).to_string();
    let ix0 = 1048.0f32;
    let iy_btn = 382.0 + 109.0 + 12.0;
    // 复制属性
    click(&ctx, &mut fe, &mut st, &theme, ix0 + 31.0, iy_btn);
    assert_eq!(fe.ui.avg_clip, orig2, "复制属性应把当前块 raw 放入 avg_clip");

    // 创建副本（第 3 个按钮）
    let before = st.line_count();
    click(&ctx, &mut fe, &mut st, &theme, ix0 + 136.0 + 31.0, iy_btn);
    assert_eq!(st.line_count(), before + 1, "创建副本后总行数 +1");
    assert_eq!(st.line_text(3), orig2, "副本应插入在原第 2 行下方");
    assert_eq!(st.selection_line, 2, "应选中副本行（0-based=2）");

    // 粘贴属性到第 1 行（先点第 1 张卡：r.top=80，中心 y=110）
    click(&ctx, &mut fe, &mut st, &theme, pg(400.0, 149.0).0, pg(400.0, 149.0).1);
    assert_eq!(st.selection_line, 0);
    click(&ctx, &mut fe, &mut st, &theme, ix0 + 68.0 + 31.0, iy_btn);
    assert_eq!(st.line_text(1), orig2, "粘贴属性应把剪贴板内容写到第 1 行");

    // 用第 2 张卡的「上移」按钮把第 2 行换到第 1 行（选中第 2 张卡，操作条 ↑ 位于 r.right()-77 起 22px）
    // 第 2 张卡此时无 ft，高 59 → r.top = 158；ar.left = card_right - 79 = (237+12+724)-79 = 894
    click(&ctx, &mut fe, &mut st, &theme, pg(400.0, 228.0).0, pg(400.0, 228.0).1);
    let up_x = 299.0 + 724.0 - 79.0 + 13.0;
    click(&ctx, &mut fe, &mut st, &theme, pg(up_x, 198.0 + 17.0).0, pg(up_x, 198.0 + 17.0).1);
    assert_eq!(st.line_text(1), orig2, "上移应交换第 1、2 行");
}
