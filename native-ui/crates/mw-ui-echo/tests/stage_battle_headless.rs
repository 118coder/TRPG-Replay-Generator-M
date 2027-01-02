//! 演出台与战斗模式专项无头测试：
//! 覆盖 4 页签切换、编辑容器 / 模板总览 / 演出编辑渲染、工具切换、图层添加与选择、
//! 保存模板「我的 N 个」计数 +1、模板应用到剧本写回、Ctrl+K 合成设置；
//! 战斗角色/技能卡切换、搜索过滤、新增角色卡写回 doc_raw、编辑抽屉保存与撤销、进入战斗剧本布阵编辑。

use egui::{Context, Event, Key, Modifiers, Pos2, RawInput, Rect, Vec2};
use mw_ui_core::config::NativeConfig;
use mw_ui_core::frontend::{Frontend, UiEnv};
use mw_ui_core::state::{AppState, Mode};
use mw_ui_core::theme::Theme;
use mw_ui_core::tokens::{Scheme, Skin};
use mw_ui_echo::battle::battle_model as bm;
use mw_ui_echo::composer::composer_model as cm;
use mw_ui_echo::uistate::EchoUi;
use mw_ui_echo::{composer, EchoFrontend};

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
        if !bfam.contains(&f) {
            bfam.push(f);
        }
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

fn screen() -> Rect {
    Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0))
}

fn run_frame(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme, events: Vec<Event>, t: f64) {
    let last = ctx.data(|d| d.get_temp::<f64>(egui::Id::new("sb-test-last-time")).unwrap_or(0.0));
    let t = t.max(last + 0.01);
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("sb-test-last-time"), t));
    let input = RawInput { screen_rect: Some(screen()), time: Some(t), events, focused: true, ..Default::default() };
    let mut res = Ok(());
    let _ = ctx.run(input, |ctx| {
        let mut env = UiEnv::new(ctx, st, theme);
        res = fe.update(&mut env);
    });
    res.expect("frame render failed");
}

fn click(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme, p: Pos2, t: &mut f64) {
    *t += 0.05;
    run_frame(ctx, fe, st, theme, vec![Event::PointerMoved(p)], *t);
    *t += 0.05;
    run_frame(ctx, fe, st, theme, vec![Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }], *t);
    *t += 0.05;
    run_frame(ctx, fe, st, theme, vec![Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }], *t);
    *t += 0.05;
    run_frame(ctx, fe, st, theme, vec![], *t);
}

fn key_ev(key: Key, modifiers: Modifiers) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
}

fn comp_mirror(ctx: &Context) -> cm::CompLocal {
    ctx.data(|d| d.get_temp::<cm::CompLocal>(egui::Id::new("mw-echo-composer-mirror"))).expect("composer mirror present")
}

fn bt_mirror(ctx: &Context) -> (bm::BtLocal, mw_ui_echo::battle::battle_library::DrawerState, usize) {
    ctx.data(|d| d.get_temp::<(bm::BtLocal, mw_ui_echo::battle::battle_library::DrawerState, usize)>(egui::Id::new("mw-echo-battle-mirror"))).expect("battle mirror present")
}

#[test]
fn composer_four_tabs_render_and_switch() {
    let (ctx, mut fe, mut st, theme) = setup();
    st.switch_mode(Mode::Composer);
    let mut t = 10.0;
    run_frame(&ctx, &mut fe, &mut st, &theme, vec![], t);
    assert_eq!(fe.ui.composer_tab, 0);

    // 顶栏 4 页签依次点击：局部 x = 12.., 页宽 1052 居中在 area (x=50,w=1430) => head.left()=50
    // 页签0: 50+12..147，页签1: 149..221，页签2: 223..295，页签3: 297..369（局部 +50）
    click(&ctx, &mut fe, &mut st, &theme, Pos2::new(180.0, 62.0), &mut t);
    assert_eq!(fe.ui.composer_tab, 1, "点击「编辑容器」应切到 tab 1");
    assert!(fe.ui.composer_tab == 1);

    click(&ctx, &mut fe, &mut st, &theme, Pos2::new(255.0, 62.0), &mut t);
    assert_eq!(fe.ui.composer_tab, 2, "点击「模板总览」应切到 tab 2");

    click(&ctx, &mut fe, &mut st, &theme, Pos2::new(330.0, 62.0), &mut t);
    assert_eq!(fe.ui.composer_tab, 3, "点击「演出编辑」应切到 tab 3");

    // Hub 入口卡切 tab1 / tab2
    fe.ui.composer_tab = 0;
    run_frame(&ctx, &mut fe, &mut st, &theme, vec![], t + 1.0);
    // hub.left() = 239, ix = 259, cw = 328, 卡片 y = 86+44+65+72+18 = 285..458（按截图 86+18+... 计算实值：rack.top=84，y = 84+44+65+72+18 = 283）
    // 直接用准确公式：rack.top = area.top(40)+44 = 84；hub.top=84，y0=128，hero+65 => 193，resume 72+18 => y_card=283
    click(&ctx, &mut fe, &mut st, &theme, Pos2::new(601.0 + 164.0, 283.0 + 60.0), &mut t);
    assert_eq!(fe.ui.composer_tab, 1, "Hub「编辑容器」卡应切到 tab 1");
    fe.ui.composer_tab = 0;
    run_frame(&ctx, &mut fe, &mut st, &theme, vec![], t + 1.0);
    click(&ctx, &mut fe, &mut st, &theme, Pos2::new(943.0 + 164.0, 283.0 + 60.0), &mut t);
    assert_eq!(fe.ui.composer_tab, 2, "Hub「模板总览」卡应切到 tab 2");
}

#[test]
fn composer_tools_layers_save_template_and_apply() {
    let (ctx, mut fe, mut st, theme) = setup();
    st.switch_mode(Mode::Composer);
    fe.ui.composer_tab = 3;
    fe.ui.stage_title_buf = "测试演出".into();
    fe.ui.stage_duration_buf = "5.00".into();
    let mut t = 20.0;
    run_frame(&ctx, &mut fe, &mut st, &theme, vec![], t);

    // 键盘单键切换工具 V/H/Z/W/Y/G（非输入态）
    for (k, want) in [(Key::H, 1usize), (Key::Z, 2), (Key::W, 3), (Key::Y, 4), (Key::G, 5), (Key::V, 0)] {
        run_frame(&ctx, &mut fe, &mut st, &theme, vec![key_ev(k, Modifiers::NONE)], t);
        t += 0.1;
        run_frame(&ctx, &mut fe, &mut st, &theme, vec![], t);
        t += 0.1;
        assert_eq!(comp_mirror(&ctx).tool, want, "按 {:?} 应切到工具 {}", k, want);
    }

    // 直接纯函数测试：添加特效到图层、图层选择、变换参数
    let mut local = comp_mirror(&ctx);
    composer::composer_stage::add_layer_from_bin(&mut local, "角色", "bai-normal", "小白立绘", &mut st);
    assert_eq!(local.layers.len(), 2, "素材箱添加图层后应有 2 个图层");
    assert_eq!(local.sel_layer, 1, "添加后自动选中新图层");
    let groups = composer::composer_data::fx_groups();
    assert_eq!(groups.len(), 23, "右侧效果库应为 23 组手风琴");
    let (fx_name, payload, _, kind) = &groups[11].1[0]; // 画面滤镜 老电影
    composer::composer_stage::add_fx_to_current(&mut local, fx_name, payload, *kind, &mut st);
    assert_eq!(local.layers[1].effects.len(), 1, "添加效果后当前图层特效栈应有 1 项");
    local.layers[1].x = 240.0;
    local.layers[1].scale = 1.4;
    assert!((local.layers[1].x - 240.0).abs() < 0.01);

    // 渲染回舞台并验证保存模板让「我的」计数 +1
    let before_mine = local.mine.len();
    let n_after = composer::composer_tpls::save_current_template(&mut st, &mut local, &mut fe.ui);
    assert_eq!(n_after, before_mine + 1, "保存模板后我的模板数应 +1");

    // 应用到剧本：模板 RGL 指令真实插入并写回 st.rgl / st.set_script
    let before_rgl = st.rgl.clone();
    st.select_line(1);
    composer::apply_draft_to_script(&mut st, &mut local, &fe.ui);
    assert!(st.rgl.contains("<compose>:name="), "应用到剧本后 rgl 应包含 <compose> 指令");
    assert_ne!(st.rgl, before_rgl);
    assert!(st.dirty);

    // Ctrl+K 合成设置弹窗（通过 raw.events 测试）
    run_frame(&ctx, &mut fe, &mut st, &theme, vec![key_ev(Key::K, Modifiers::COMMAND)], t + 2.0);
    assert!(comp_mirror(&ctx).comp_settings_open, "Ctrl+K 应打开合成设置弹窗");
}

#[test]
fn templates_catalog_and_insert_into_script() {
    let (ctx, mut fe, mut st, theme) = setup();
    st.switch_mode(Mode::Composer);
    assert_eq!(composer::composer_data::BUILTIN_TEMPLATES.len(), 11);
    assert_eq!(composer::composer_data::SYS_TEMPLATES.len(), 49);
    // 模板库点击「应用到剧本」走 insert_rgl_lines
    st.select_line(2);
    let line = composer::composer_data::BUILTIN_TEMPLATES[0].line;
    let sel_ln = st.selection_line;
    assert!(cm::insert_rgl_lines(&mut st, line, sel_ln, "测试插入模板"));
    assert!(st.rgl.contains("角色聚光登场"));
    fe.ui.composer_tab = 2;
    run_frame(&ctx, &mut fe, &mut st, &theme, vec![], 30.0);
}

#[test]
fn battle_tabs_search_add_card_edit_and_undo() {
    let (ctx, mut fe, mut st, theme) = setup();
    st.switch_mode(Mode::Battle);
    let mut t = 40.0;
    run_frame(&ctx, &mut fe, &mut st, &theme, vec![], t);
    let (_, _, vis0) = bt_mirror(&ctx);
    assert_eq!(vis0, 2, "默认显示 2 张角色卡");

    // 顶栏页签坐标：area.left = 50, area.top = 40；tab_top = 40+47+10 = 97；角色卡 r=[64,97,~102,39]，技能卡 ~182
    click(&ctx, &mut fe, &mut st, &theme, Pos2::new(228.0, 112.0), &mut t);
    assert_eq!(fe.ui.bt_tab, 1, "点击「技能卡」页签应切到技能卡库");
    let (_, _, vis_skill) = bt_mirror(&ctx);
    assert_eq!(vis_skill, 3, "默认技能卡应为 3 张");

    // 搜索实时过滤（直接写入 es.bt_find 后渲染）
    fe.ui.bt_find = "星环".into();
    run_frame(&ctx, &mut fe, &mut st, &theme, vec![], t + 1.0);
    let (_, _, vis_filtered) = bt_mirror(&ctx);
    assert_eq!(vis_filtered, 1, "搜索「星环」应只显示 1 张技能卡");
    fe.ui.bt_find.clear();

    // 切回角色卡并点击「新增角色卡」虚线卡（第 3 张位置：x = 50+14+2+2*(193+8) = 468..661，y = 97+39+10+2 = 148..388）
    click(&ctx, &mut fe, &mut st, &theme, Pos2::new(100.0, 112.0), &mut t);
    assert_eq!(fe.ui.bt_tab, 0);
    click(&ctx, &mut fe, &mut st, &theme, Pos2::new(560.0, 260.0), &mut t);
    let (local_b, ds_b, vis_after_add) = bt_mirror(&ctx);
    assert_eq!(vis_after_add, 3, "新增角色卡后库内应有 3 张角色卡");
    assert!(ds_b.open, "新增后应自动打开右侧编辑抽屉");
    assert!(local_b.hist_undo.len() >= 1, "新增卡应记录撤销栈");

    // 验证写回 doc_raw["battleLibrary"]
    let doc_lib = st.doc_raw.as_ref().and_then(|d| d.get("battleLibrary")).expect("battleLibrary written to doc_raw");
    let cast_arr = doc_lib.get("cast").and_then(|v| v.as_array()).unwrap();
    assert_eq!(cast_arr.len(), 3);
    let new_c = cast_arr.last().unwrap();
    assert_eq!(new_c.get("hp").and_then(|v| v.as_i64()), Some(100));
    assert_eq!(new_c.get("skillIds").and_then(|v| v.as_array()).map(|a| a.len()), Some(3));

    // 编辑抽屉保存（纯函数 DrawerState::apply + commit_lib）
    let mut ds_edit = ds_b.clone();
    ds_edit.name = "改名的勇者".into();
    ds_edit.hp = "260".into();
    ds_edit.team_ally = false;
    let mut local_for_hist = local_b.clone();
    let mut lib_now = bm::lib_from_doc(&st);
    assert!(ds_edit.apply(&mut lib_now));
    assert!(bm::commit_lib(&mut st, &mut local_for_hist, &lib_now));
    let updated = bm::lib_from_doc(&st);
    let last = updated.cast.last().unwrap();
    assert_eq!(last.name, "改名的勇者");
    assert_eq!(last.hp, 260);
    assert!(!last.is_ally(), "切为敌方后 team 应为 enemy");

    // 撤销恢复上一状态
    assert!(bm::undo_lib(&mut st, &mut local_for_hist));
    assert_eq!(bm::lib_from_doc(&st).cast.len(), 3);
    assert_eq!(bm::lib_from_doc(&st).cast.last().unwrap().name, "新角色 3");

    // 点击已有卡片「小白」打开详情抽屉（r=[66,148,193,240]）
    fe.ui.bt_find.clear();
    click(&ctx, &mut fe, &mut st, &theme, Pos2::new(160.0, 260.0), &mut t);
    let (_, ds_sel, _) = bt_mirror(&ctx);
    assert!(ds_sel.open && ds_sel.name == "小白", "点击小白卡片应打开小白详情抽屉");

    // 点击顶栏「新建战斗剧本」进入布阵编辑视图（x = 50+1430-16-119.. = 1345..1464, y = 48..78）
    click(&ctx, &mut fe, &mut st, &theme, Pos2::new(1400.0, 62.0), &mut t);
    let (local_s, _, _) = bt_mirror(&ctx);
    assert!(local_s.in_script, "新建战斗剧本后应切到战斗剧本编辑视图");
    assert!(!local_s.drafts.is_empty());

    // 布阵函数：8x6 网格落位、交换、脚本指令增删
    let mut d = local_s.drafts[local_s.cur_draft].clone();
    let cid = d.units[0].0;
    bm::place_on_cell(&mut d, cid, 4, 2);
    assert!(d.units.contains(&(cid, 4, 2)), "点击格子后单位应落位到 (4,2)");
    let before_rows = d.rows.len();
    bm::add_action_row(&mut d, "say", "测试台词");
    assert_eq!(d.rows.len(), before_rows + 1);
    run_frame(&ctx, &mut fe, &mut st, &theme, vec![], t + 3.0);
}
