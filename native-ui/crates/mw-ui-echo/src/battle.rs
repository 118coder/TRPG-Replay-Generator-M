//! 战斗剧本 · 工程数据库（复刻 Web `#btDatabase` / `js/features/composer/battle-database.js`）：
//! 顶栏 47px「工程数据库」+ 撤销/重做 + 新建战斗剧本；左库「角色卡 N / 技能卡 N」+ 搜索 + 卡片网格 + 新增卡；
//! 右侧抽屉真实编辑并写回 `st.doc_raw["battleLibrary"]`；「新建战斗剧本」进入棋盘布阵与动作脚本编辑页。

use crate::svgicon;
use crate::uistate::EchoUi;
use crate::widgets::{self, BtnStyle};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;

#[path = "battle_library.rs"]
pub mod battle_library;
#[path = "battle_model.rs"]
pub mod battle_model;
#[path = "battle_script.rs"]
pub mod battle_script;
#[path = "battle_sim.rs"]
pub mod battle_sim;
#[path = "battle_extra.rs"]
pub mod battle_extra;
#[path = "battle_extra_ui.rs"]
pub mod battle_extra_ui;

use battle_library::{
    draw_add_card, draw_bt_icon, draw_cast_card, draw_drawer, draw_skill_card, DrawerState, ICO_CARDS, ICO_NEW, ICO_SKILL,
};
use battle_model::{lib_from_doc, BtLocal, LibData};

const TOOLBAR_H: f32 = 47.0;

pub fn draw(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi) {
    let area = ui.max_rect();
    let clip = ui.clip_rect();
    ui.painter().with_clip_rect(clip).rect_filled(area, 0.0, t.bg_app);

    let mut local: BtLocal = widgets::load_state(ui, "battle_local", BtLocal::default);
    let mut ds: DrawerState = widgets::load_state(ui, "battle_drawer_state", DrawerState::default);
    // 同步 es.bt_drawer（外部或旧逻辑触发时保持一致）
    if es.bt_drawer && !ds.open && es.bt_sel.is_some() {
        let lib = lib_from_doc(st);
        let idx = es.bt_sel.unwrap_or(0);
        if es.bt_tab == 0 && idx < lib.cast.len() {
            ds = DrawerState::from_cast(idx, &lib.cast[idx], false);
            ds.open = true;
        } else if es.bt_tab == 1 && idx < lib.skills.len() {
            ds = DrawerState::from_skill(idx, &lib.skills[idx]);
            ds.open = true;
        }
    }

    if local.in_script {
        battle_script::draw_script_editor(ui, st, t, es, &mut local, area);
        widgets::save_state(ui, "battle_local", local.clone());
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mw-echo-battle-mirror"), (local, ds.clone(), 0usize)));
        return;
    }

    draw_toolbar(ui, st, t, &mut local, area);
    let lib = lib_from_doc(st);
    let ctx = ui.ctx().clone();
    draw_library_view(ui, st, t, es, &mut local, &mut ds, &lib, area);
    widgets::save_state(ui, "battle_local", local.clone());
    widgets::save_state(ui, "battle_drawer_state", ds.clone());
    let vis = count_visible(es, &lib);
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mw-echo-battle-mirror"), (local, ds, vis)));
}

fn draw_toolbar(ui: &mut Ui, st: &mut AppState, t: &Tokens, local: &mut BtLocal, area: Rect) {
    let clip = ui.clip_rect();
    let toolbar = Rect::from_min_size(area.min, Vec2::new(area.width(), TOOLBAR_H));
    ui.painter().with_clip_rect(clip).rect_filled(toolbar, 0.0, t.bg_app);
    widgets::hline(ui, clip, toolbar.bottom() - 0.5, toolbar.left(), toolbar.right(), t.line1);
    let cy = toolbar.center().y;
    // 标题：自定义 cards SVG 图标（Web 同源）+ 工程数据库 + 说明文字
    {
        let p = ui.painter().with_clip_rect(clip);
        draw_bt_icon(&p, Rect::from_min_size(Pos2::new(toolbar.left() + 16.0, cy - 8.0), Vec2::splat(16.0)), ICO_CARDS, t.fg1);
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(toolbar.left() + 39.0, cy - 10.0), Vec2::new(90.0, 20.0)), "工程数据库", 14.0, t.fg1, Align2::LEFT_CENTER);
        let tw = widgets::bold_width(ui, "工程数据库", 14.0);
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(toolbar.left() + 39.0 + tw + 18.0, cy - 9.0), Vec2::new(280.0, 18.0)), "卡片随工程保存，修改不影响已有战斗。", 12.0, t.fg2, Align2::LEFT_CENTER);
    }
    // 右侧：撤销 44×28 / 重做 44×28 / 战斗推演 96×30 / 新建战斗剧本 119×30
    let right = toolbar.right() - 16.0;
    let create_r = Rect::from_min_size(Pos2::new(right - 119.0, cy - 15.0), Vec2::new(119.0, 30.0));
    let sim_r = Rect::from_min_size(Pos2::new(create_r.left() - 8.0 - 96.0, cy - 15.0), Vec2::new(96.0, 30.0));
    let redo_r = Rect::from_min_size(Pos2::new(sim_r.left() - 8.0 - 44.0, cy - 14.0), Vec2::new(44.0, 28.0));
    let undo_r = Rect::from_min_size(Pos2::new(redo_r.left() - 8.0 - 44.0, cy - 14.0), Vec2::new(44.0, 28.0));
    let can_u = !local.hist_undo.is_empty();
    let can_r = !local.hist_redo.is_empty();
    let ru = widgets::button_ex(ui, "bt-undo", undo_r, "撤销", BtnStyle::Secondary, t, can_u, Some(12.0));
    if ru.clicked() {
        if !battle_model::undo_lib(st, local) {
            st.undo();
        }
    }
    let rr = widgets::button_ex(ui, "bt-redo", redo_r, "重做", BtnStyle::Secondary, t, can_r, Some(12.0));
    if rr.clicked() {
        if !battle_model::redo_lib(st, local) {
            st.redo();
        }
    }
    let rc = widgets::button(ui, "bt-create", create_r, "", BtnStyle::Primary, t, true);
    let p = ui.painter().with_clip_rect(clip);
    draw_bt_icon(&p, Rect::from_min_size(Pos2::new(create_r.left() + 11.0, cy - 8.0), Vec2::splat(16.0)), ICO_NEW, t.fg_on_accent);
    widgets::draw_bold(ui, clip, Rect::from_min_max(Pos2::new(create_r.left() + 31.0, create_r.top()), Pos2::new(create_r.right() - 4.0, create_r.bottom())), "新建战斗剧本", 12.0, t.fg_on_accent, Align2::CENTER_CENTER);
    if rc.clicked() {
        battle_script::create_new_draft(st, local);
    }
    if widgets::button(ui, "bt-quick-sim", sim_r, "战斗推演", BtnStyle::Secondary, t, true).clicked() {
        battle_script::open_quick_sim(st, local);
    }
}

fn draw_library_view(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut BtLocal, ds: &mut DrawerState, lib: &LibData, area: Rect) {
    let ctx = ui.ctx().clone();
    let clip = ui.clip_rect();
    let toolbar_h = TOOLBAR_H;
    // 抽屉打开时：左侧为卡片库，右侧为编辑抽屉（Web grid-template-columns: minmax(0,1fr) clamp(394px,35%,540px)）
    let drawer_w = if ds.open {
        (area.width() * 0.35).clamp(394.0, 540.0)
    } else {
        0.0
    };
    let lib_rect = Rect::from_min_max(Pos2::new(area.left(), toolbar_h + area.top()), Pos2::new(area.right() - drawer_w, area.bottom()));
    ui.painter().with_clip_rect(clip).rect_filled(lib_rect, 0.0, t.bg_sunken);

    let ox = lib_rect.left() + 14.0;
    let ow = lib_rect.width() - 28.0;
    let tab_top = lib_rect.top() + 10.0;
    let tabs_h = 39.0;
    widgets::hline(ui, clip, tab_top, ox, ox + ow, t.line1);
    let tabs = [
        ("角色卡", lib.cast.len().to_string(), ICO_CARDS),
        ("技能卡", lib.skills.len().to_string(), ICO_SKILL),
    ];
    let mut tx = ox;
    for (i, (label, count, ic_path)) in tabs.iter().enumerate() {
        let lw = widgets::text_width(ui, label, 14.0);
        let cw = widgets::text_width(ui, count, 12.0) + 10.0;
        let w = 10.0 + 16.0 + 6.0 + lw + 6.0 + cw + 10.0;
        let r = Rect::from_min_size(Pos2::new(tx, tab_top), Vec2::new(w, tabs_h));
        tx += w + 16.0;
        let resp = ui.interact(r, ui.id().with(("bt-tab", i)), Sense::click());
        let active = es.bt_tab == i;
        let p = ui.painter().with_clip_rect(clip);
        let fg = if active { t.accent_ink } else { t.fg2 };
        if active {
            p.rect_filled(Rect::from_min_size(Pos2::new(r.left(), r.bottom() - 2.0), Vec2::new(r.width(), 2.0)), 0.0, t.solid);
        }
        draw_bt_icon(&p, Rect::from_min_size(Pos2::new(r.left() + 10.0, r.center().y - 8.0), Vec2::splat(16.0)), ic_path, fg);
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(r.left() + 32.0, r.top()), Vec2::new(lw + 4.0, tabs_h - 2.0)), label, 14.0, fg, Align2::LEFT_CENTER);
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(r.left() + 38.0 + lw + 4.0, r.top()), Vec2::new(cw, tabs_h - 2.0)), count, 12.0, t.fg2, Align2::CENTER_CENTER);
        if resp.clicked() {
            es.bt_tab = i;
            es.bt_sel = None;
            es.bt_drawer = false;
            ds.open = false;
            ds.confirm_delete = false;
        }
    }
    // 搜索框（placeholder 随页签变化，实时过滤）
    {
        let sr = Rect::from_min_size(Pos2::new(lib_rect.right() - 254.0, tab_top), Vec2::new(240.0, 32.0));
        let hint = if es.bt_tab == 0 { "搜索角色名称" } else { "搜索技能名称" };
        widgets::text_input(ui, t, sr, "bt-find", &mut es.bt_find, hint);
    }

    let grid = Rect::from_min_max(Pos2::new(ox, tab_top + tabs_h + 10.0), Pos2::new(ox + ow, lib_rect.bottom() - 14.0));
    let head = grid.top() + 2.0;
    let term = es.bt_find.trim().to_lowercase();
    let cols = (((grid.width() - 6.0 + battle_library::CARD_GAP) / (battle_library::CARD_W + battle_library::CARD_GAP)).floor() as usize).max(1);
    let filtered: Vec<usize> = if es.bt_tab == 0 {
        lib.cast.iter().enumerate()
            .filter(|(_, c)| term.is_empty() || c.name.to_lowercase().contains(&term))
            .map(|(i, _)| i)
            .collect()
    } else {
        lib.skills.iter().enumerate()
            .filter(|(_, s)| term.is_empty() || s.name.to_lowercase().contains(&term))
            .map(|(i, _)| i)
            .collect()
    };
    // 卡库滚动：按页签各自保留 scroll 位置（v0.2.1 滚动修复；点选卡片不归零、不跳动）
    let rows = (filtered.len() + 1 + cols - 1) / cols;
    let content_h = rows as f32 * (battle_library::CARD_H + battle_library::CARD_GAP) + 4.0;
    let mut scroll = if es.bt_tab == 0 { local.lib_scroll_cast } else { local.lib_scroll_skill };
    if ui.rect_contains_pointer(grid) {
        scroll -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    scroll = scroll.clamp(0.0, (content_h - grid.height()).max(0.0));
    if es.bt_tab == 0 { local.lib_scroll_cast = scroll; } else { local.lib_scroll_skill = scroll; }
    let draw_head = head - scroll;
    let mut add_clicked = false;
    ui.allocate_ui_at_rect(grid, |sub_ui| {
        sub_ui.set_clip_rect(clip.intersect(grid));
        if es.bt_tab == 0 {
            for (vi, ci) in filtered.iter().copied().enumerate() {
                let r = battle_library::card_rect(grid, draw_head, vi);
                if r.bottom() < grid.top() { continue; }
                if r.top() > grid.bottom() { break; }
                let sel = ds.open && ds.tab == 0 && ds.idx == ci;
                if draw_cast_card(sub_ui, &ctx, t, es, r, &lib.cast[ci], sel, ci) {
                    es.bt_sel = Some(ci);
                    es.bt_drawer = true;
                    *ds = DrawerState::from_cast(ci, &lib.cast[ci], false);
                }
            }
            let add_r = battle_library::card_rect(grid, draw_head, filtered.len());
            if add_r.intersects(grid) && draw_add_card(sub_ui, t, add_r, "新增角色卡", "bt-add-cast") {
                add_clicked = true;
            }
        } else {
            for (vi, si) in filtered.iter().copied().enumerate() {
                let r = battle_library::card_rect(grid, draw_head, vi);
                if r.bottom() < grid.top() { continue; }
                if r.top() > grid.bottom() { break; }
                let sel = ds.open && ds.tab == 1 && ds.idx == si;
                if draw_skill_card(sub_ui, t, r, &lib.skills[si], sel, si) {
                    es.bt_sel = Some(si);
                    es.bt_drawer = true;
                    *ds = DrawerState::from_skill(si, &lib.skills[si]);
                }
            }
            let add_r = battle_library::card_rect(grid, draw_head, filtered.len());
            if add_r.intersects(grid) && draw_add_card(sub_ui, t, add_r, "新增技能卡", "bt-add-skill") {
                add_clicked = true;
            }
        }
    });
    if add_clicked {
        if es.bt_tab == 0 {
            // 真实向卡库添加一张新角色卡并立即打开编辑抽屉（默认名「新角色 N」、HP 100、3 技能、我方）
            let mut next = lib_from_doc(st);
            let ni = battle_model::add_cast_card(&mut next, "bai-normal");
            if battle_model::commit_lib(st, local, &next) {
                if let Some(c) = next.cast.get(ni).cloned() {
                    *ds = DrawerState::from_cast(ni, &c, true);
                    es.bt_sel = Some(ni);
                    es.bt_drawer = true;
                    st.toast(ToastLevel::Success, &format!("已新增角色卡「{}」（HP 100 · 3 个技能 · 我方），可在右侧编辑保存", c.name));
                }
            }
        } else {
            let mut next = lib_from_doc(st);
            let ni = battle_model::add_skill_card(&mut next, None);
            if battle_model::commit_lib(st, local, &next) {
                if let Some(s) = next.skills.get(ni).cloned() {
                    *ds = DrawerState::from_skill(ni, &s);
                    ds.is_new = true;
                    es.bt_sel = Some(ni);
                    es.bt_drawer = true;
                }
            }
        }
    }

    if ds.open {
        let dr = Rect::from_min_max(Pos2::new(lib_rect.right(), lib_rect.top()), area.max);
        draw_drawer(ui, &ctx, st, t, es, local, ds, dr);
    }

    // Ctrl+Z / Ctrl+Y 战斗库撤销重做（非输入态，读原始事件避免与全局撤销冲突）
    if !ui.ctx().wants_keyboard_input() {
        let evs = ui.ctx().input(|i| i.raw.events.clone());
        for ev in evs {
            if let egui::Event::Key { key, pressed: true, modifiers, .. } = ev {
                if modifiers.command && key == egui::Key::Z {
                    let _ = battle_model::undo_lib(st, local);
                } else if modifiers.command && key == egui::Key::Y {
                    let _ = battle_model::redo_lib(st, local);
                }
            }
        }
    }
}

fn count_visible(es: &EchoUi, lib: &LibData) -> usize {
    let term = es.bt_find.trim().to_lowercase();
    if es.bt_tab == 0 {
        lib.cast.iter().filter(|c| term.is_empty() || c.name.to_lowercase().contains(&term)).count()
    } else {
        lib.skills.iter().filter(|s| term.is_empty() || s.name.to_lowercase().contains(&term)).count()
    }
}
