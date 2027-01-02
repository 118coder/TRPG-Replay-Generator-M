//! AVG 插入卡片弹层（左侧 8 分类导航 + 右侧 2 列指令列表 + 顶部搜索 + 键盘导航）。
//! 宽度 544px、高度约 320px，完整浮在中栏卡片区上方，不遮挡左栏与右侧预览。

use super::avg_insert;
use super::avg_panels::{anchor_line, bold, run_insert_item};
use super::avg_state::AvgLocal;
use crate::uistate::EchoUi;
use crate::widgets;
use egui::{Align2, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::AppState;
use mw_ui_core::tokens::Tokens;

pub const MENU_W: f32 = 544.0;
pub const NAV_W: f32 = 126.0;
pub const SEARCH_H: f32 = 36.0;
pub const ROW_H: f32 = 28.0;

pub fn menu_rect(cx0: f32, ly: f32) -> Rect {
    // 中栏右上「＋插入」下方，不超出中栏右边与屏幕
    let mx = (cx0 + 636.0 - MENU_W).max(cx0 + 8.0);
    Rect::from_min_size(Pos2::new(mx, ly + 38.0), Vec2::new(MENU_W, 328.0))
}

/// 分类按钮矩形（页面局部坐标转绝对由调用方传入 outer）
pub fn cat_btn_rect(outer: Rect, ci: usize) -> Rect {
    let x = outer.left() + 8.0;
    let y = outer.top() + SEARCH_H + 6.0 + ci as f32 * ROW_H;
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(NAV_W, ROW_H - 3.0))
}

/// 第 `ci` 类第 `ii` 项按钮矩形（右侧 2 列网格）
pub fn item_btn_rect(outer: Rect, col: usize, row: usize) -> Rect {
    let gx = outer.left() + 8.0 + NAV_W + 10.0;
    let gy = outer.top() + SEARCH_H + 6.0;
    let cw = (outer.right() - 8.0 - gx - 6.0) / 2.0;
    let x = gx + col as f32 * (cw + 6.0);
    let y = gy + row as f32 * (ROW_H + 2.0);
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(cw, ROW_H - 2.0))
}

/// 计算某项在某分类网格里的 (col, row) 位置（网格按 2 列顺序铺）。
pub fn grid_pos(ii: usize) -> (usize, usize) {
    (ii % 2, ii / 2)
}

pub fn draw_insert_menu(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut AvgLocal, cx0: f32, ly: f32, blocks: &[crate::rgldoc::RglBlock], blk_idx: usize) {
    if !local.insert_open {
        return;
    }
    let ctx = ui.ctx().clone();
    let qid = egui::Id::new("avg-insert-q");
    let cid = egui::Id::new("avg-insert-cat");
    let mut q: String = ctx.data(|d| d.get_temp::<String>(qid)).unwrap_or_default();
    let mut cat_sel: usize = ctx.data(|d| d.get_temp::<usize>(cid)).unwrap_or(0).min(avg_insert::INSERT_CATS.len() - 1);
    let anchor = local.menu_anchor.unwrap_or_else(|| anchor_line(st, blocks, blk_idx));
    let outer = menu_rect(cx0, ly);
    {
        let p = ui.painter().with_clip_rect(outer.expand(4.0));
        p.rect_filled(outer, 3.0, t.bg_raised);
        p.rect_stroke(outer.shrink(0.5), 3.0, Stroke::new(1.0, t.line2));
    }
    let sr = Rect::from_min_size(Pos2::new(outer.left() + 8.0, outer.top() + 5.0), Vec2::new(outer.width() - 16.0, 26.0));
    let mut q_buf = q.clone();
    let _qresp = widgets::text_input(ui, t, sr, ("avg-insert-q",), &mut q_buf, "搜名称或说明（如：推镜、下雪、对白），Esc 关闭");
    let q_changed = q_buf != q;
    if q_changed {
        q = q_buf;
        ctx.data_mut(|d| d.insert_temp(qid, q.clone()));
    }
    let ql = q.trim().to_lowercase();

    // 左侧分类导航
    for (ci, cat) in avg_insert::INSERT_CATS.iter().enumerate() {
        let r = cat_btn_rect(outer, ci);
        let active = cat_sel == ci && ql.is_empty();
        let resp = ui.interact(r, ui.id().with(("avg-ins-cat", ci)), Sense::click());
        if active {
            ui.painter().rect_filled(r, 2.0, t.accent_soft);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 2.0, t.hover);
        }
        let label = format!("{} ({})", cat.name, cat.items.len());
        widgets::draw_text_fit(ui, r, r.shrink2(Vec2::new(8.0, 0.0)), &label, 11.5, if active { t.accent_ink } else { t.fg2 }, Align2::LEFT_CENTER);
        if resp.clicked() {
            cat_sel = ci;
            ctx.data_mut(|d| d.insert_temp(cid, ci));
        }
    }

    // 右侧指令列表：搜索态跨分类匹配；普通态显示当前分类全部项（2 列）
    let mut pending_pick: Option<(usize, usize)> = None;
    let mut shown = 0usize;
    for (ci, cat) in avg_insert::INSERT_CATS.iter().enumerate() {
        if ql.is_empty() && ci != cat_sel {
            continue;
        }
        for (ii, item) in cat.items.iter().enumerate() {
            if !ql.is_empty() && !item.name.to_lowercase().contains(&ql) && !item.hint.to_lowercase().contains(&ql) {
                continue;
            }
            let (col, row) = if ql.is_empty() { grid_pos(ii) } else { (shown % 2, shown / 2) };
            shown += 1;
            if row >= 6 {
                continue;
            }
            let r = item_btn_rect(outer, col, row);
            let resp = ui.interact(r, ui.id().with(("avg-ins-item", ci, ii)), Sense::click());
            let p = ui.painter();
            if resp.hovered() {
                p.rect_filled(r, 2.0, t.accent_soft);
            } else {
                p.rect_filled(r, 2.0, t.bg_sunken);
            }
            p.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
            if ql.is_empty() {
                widgets::draw_text_fit(ui, r, r.shrink2(Vec2::new(6.0, 0.0)), item.name, 11.5, if resp.hovered() { t.accent_ink } else { t.fg1 }, Align2::LEFT_CENTER);
            } else {
                let txt = format!("{} · {}", cat.name.chars().take(2).collect::<String>(), item.name);
                widgets::draw_text_fit(ui, r, r.shrink2(Vec2::new(6.0, 0.0)), &txt, 11.0, if resp.hovered() { t.accent_ink } else { t.fg1 }, Align2::LEFT_CENTER);
            }
            if resp.hovered() {
                resp.clone().on_hover_text(item.hint);
            }
            if resp.clicked() {
                pending_pick = Some((ci, ii));
            }
        }
    }

    // 底栏
    let hy = outer.bottom() - 24.0;
    ui.painter().line_segment([Pos2::new(outer.left() + 8.0, hy), Pos2::new(outer.right() - 8.0, hy)], Stroke::new(1.0, t.line1));
    let foot = format!("{} 类共 {} 项 · 插入到第 {} 行之后 · 点外部或 Esc 关闭", avg_insert::INSERT_CATS.len(), avg_insert::total_items(), anchor);
    widgets::draw_text(ui, outer, Rect::from_min_max(Pos2::new(outer.left() + 12.0, hy + 2.0), Pos2::new(outer.right() - 8.0, outer.bottom() - 2.0)), &foot, 10.5, t.fg3, Align2::LEFT_CENTER);

    // 键盘支持：←/→ 切换分类，数字键 1..9 快速选当前类前 9 项
    let raw_keys: Vec<Key> = {
        let downs = ui.input(|i| i.keys_down.clone());
        let prev_downs: Vec<Key> = ctx.data(|d| d.get_temp::<Vec<Key>>(egui::Id::new("avg-menu-prev-keys"))).unwrap_or_default();
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("avg-menu-prev-keys"), downs.iter().copied().collect::<Vec<Key>>()));
        downs.into_iter().filter(|k| matches!(k, Key::ArrowLeft | Key::ArrowRight) && !prev_downs.contains(k)).collect()
    };
    if !q_changed {
        for k in &raw_keys {
            match k {
                Key::ArrowRight if ql.is_empty() => {
                    cat_sel = (cat_sel + 1) % avg_insert::INSERT_CATS.len();
                    ctx.data_mut(|d| d.insert_temp(cid, cat_sel));
                }
                Key::ArrowLeft if ql.is_empty() => {
                    cat_sel = (cat_sel + avg_insert::INSERT_CATS.len() - 1) % avg_insert::INSERT_CATS.len();
                    ctx.data_mut(|d| d.insert_temp(cid, cat_sel));
                }
                _ => {}
            }
        }
    }

    if let Some((ci, ii)) = pending_pick {
        run_insert_item(ui, st, es, ci, ii, anchor);
        local.insert_open = false;
        ctx.data_mut(|d| d.insert_temp(qid, String::new()));
    }

    let pressed_pos = ui.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None });
    let outside_click = pressed_pos.map(|p| !outer.contains(p)).unwrap_or(false);
    let mut just_clicked_toggle = false;
    if let Some(p) = pressed_pos {
        // 点击「＋插入」按钮本身交给 toolbar 的 toggle 处理，不在这里二次关闭
        let ins_btn = Rect::from_min_size(Pos2::new(cx0 + 574.0, ly + 8.0), Vec2::new(55.0, 24.0));
        if ins_btn.contains(p) {
            just_clicked_toggle = true;
        }
    }
    let esc_now = ui.input(|i| i.keys_down.contains(&Key::Escape));
    let esc_prev: bool = ctx.data(|d| d.get_temp::<bool>(egui::Id::new("avg-menu-esc-prev"))).unwrap_or(false);
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("avg-menu-esc-prev"), esc_now));
    let esc_raw = esc_now && !esc_prev;
    if (outside_click && !just_clicked_toggle) || esc_raw {
        local.insert_open = false;
        if esc_raw {
            ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        }
    }
}
