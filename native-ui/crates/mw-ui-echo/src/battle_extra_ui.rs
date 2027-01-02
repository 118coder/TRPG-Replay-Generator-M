//! 战斗地图卡库、手操走位路线、分档运镜与技能特效叠加的 UI 挂载模块。
//! 挂载于 `battle.rs` 用 `#[path = "battle_extra_ui.rs"] pub mod battle_extra_ui;` 引入。

use crate::widgets::{self, BtnStyle};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::AppState;
use mw_ui_core::tokens::Tokens;

use super::{battle_extra as bx, battle_model::BtLocal, battle_model, battle_script, battle_sim};

#[derive(Clone, Debug, Default)]
pub struct ExtraBattleUiState {
    pub walk_mode: bool,
    pub walk_cast_id: i64,
    pub walk_path: Vec<(i32, i32)>,
    pub walk_shot: String,
    pub map_library_open: bool,
    pub status_hint: String,
}

fn state_id() -> egui::Id { egui::Id::new("mw-battle-extra-ui") }
pub fn load(ui: &Ui) -> ExtraBattleUiState {
    ui.ctx().data(|d| d.get_temp(state_id())).unwrap_or_else(|| {
        ExtraBattleUiState { walk_shot: "push".into(), ..Default::default() }
    })
}
pub fn save(ui: &Ui, s: ExtraBattleUiState) {
    ui.ctx().data_mut(|d| d.insert_temp(state_id(), s));
}

/// 棋盘几何（与 draw_board 共用同一计算，方便画路线与光效）
pub fn board_geometry(board_rect: Rect, cols: i32, rows: i32) -> (Pos2, f32) {
    let cols = cols.clamp(2, 20).max(1) as f32;
    let rows = rows.clamp(2, 20).max(1) as f32;
    let avail_w = board_rect.width() - 36.0;
    let avail_h = board_rect.height() - 36.0;
    let cell = (avail_w / cols).min(avail_h / rows).max(20.0);
    let bw = cell * cols;
    let bh = cell * rows;
    let origin = Pos2::new(board_rect.center().x - bw * 0.5, board_rect.center().y - bh * 0.5);
    (origin, cell)
}

pub fn cell_center(origin: Pos2, cell: f32, col: i32, row: i32) -> Pos2 {
    Pos2::new(origin.x + (col as f32 + 0.5) * cell, origin.y + (row as f32 + 0.5) * cell)
}

/// 处理手操模式下的棋盘点击（点击返回 Some(true) 表示已消费，调用方不要再执行布阵交换）。
pub fn handle_board_cell_click(st: &mut AppState, local: &mut BtLocal, st_ui: &mut ExtraBattleUiState, col: i32, row: i32) -> bool {
    if !st_ui.walk_mode { return false; }
    if local.drafts.is_empty() { return true; }
    let di = local.cur_draft.min(local.drafts.len() - 1);
    let draft = &local.drafts[di];
    let cols = draft.cols.clamp(2, 20);
    let rows = draft.rows_count.clamp(2, 20);
    let cid = if st_ui.walk_cast_id != 0 { st_ui.walk_cast_id } else { local.place_cast_id };
    st_ui.walk_cast_id = cid;
    let Some(&(_, sx, sz)) = draft.units.iter().find(|(id, _, _)| *id == cid) else {
        st_ui.status_hint = "该角色尚未在棋盘落位，请先点选已上场角色。".into();
        return true;
    };
    // 从手操路径起点作为规划起点（允许在原位置布阵基础上规划移动路径）
    let occupied: Vec<(i32, i32)> = draft.units.iter()
        .filter(|(id, _, _)| *id != cid)
        .map(|&(_, c, r)| (c, r))
        .collect();
    let start = st_ui.walk_path.first().copied().map(|_| (sx, sz)).unwrap_or((sx, sz));
    match bx::extend_walk_path(cols, rows, start, &occupied, (col, row), &st_ui.walk_path) {
        Ok(next_path) => {
            st_ui.status_hint = format!("已规划 {} 步路线 · 镜头「{}」（点「确认走位」写入动作行）", next_path.len(), bx::shot_label(&st_ui.walk_shot));
            st_ui.walk_path = next_path;
        }
        Err(e) => {
            st_ui.status_hint = format!("走位被拒绝：{e}");
        }
    }
    true
}

pub fn commit_walk_to_script(st: &mut AppState, local: &mut BtLocal, st_ui: &mut ExtraBattleUiState) {
    if local.drafts.is_empty() || st_ui.walk_path.is_empty() {
        st_ui.status_hint = "请先点棋盘规划移动路线再确认。".into();
        return;
    }
    let di = local.cur_draft.min(local.drafts.len() - 1);
    let cid = if st_ui.walk_cast_id != 0 { st_ui.walk_cast_id } else { local.place_cast_id };
    let Some(&(_, sx, sz)) = local.drafts[di].units.iter().find(|(id, _, _)| *id == cid) else {
        st_ui.status_hint = "角色未落位。".into();
        return;
    };
    let len = st_ui.walk_path.len();
    let ms = ((len as f32 * 420.0).clamp(600.0, 8000.0)).round() as i32;
    let next_round = local.drafts[di].rows.iter().map(|r| r.round).max().unwrap_or(0).max(1);
    let next_id = local.drafts[di].rows.iter().map(|r| r.id).max().unwrap_or(0) + 1;
    let row = battle_model::ActionRow {
        id: next_id, kind: "walk".into(), actor: cid, target: cid, skill_id: 0,
        text: String::new(), amount: 0, round: next_round,
        path: st_ui.walk_path.clone(), shot: st_ui.walk_shot.clone(), ms,
    };
    let _ = (sx, sz);
    local.drafts[di].rows.push(row);
    st_ui.walk_path.clear();
    battle_script::run_draft_sim(st, local, None);
    st_ui.status_hint = format!("已把 {} 格走位写入动作脚本并重新内核求值（镜头：{}，{}ms）", len, bx::shot_label(&st_ui.walk_shot), ms);
}

/// 顶部地图卡库 + 手操走位 + 分档运镜控制条（在棋盘上方 64px 区域绘制）。
pub fn draw_control_strip(ui: &mut Ui, st: &mut AppState, t: &Tokens, local: &mut BtLocal, rect: Rect) {
    let clip = ui.clip_rect().intersect(rect);
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(rect, 0.0, t.bg_sunken);
    widgets::hline(ui, clip, rect.bottom() - 0.5, rect.left(), rect.right(), t.line1);

    let mut su = load(ui);
    let row1_y = rect.top() + 5.0;
    let row2_y = rect.top() + 35.0;

    // ---- 第一行：地图卡库按钮 ----
    if widgets::button(ui, "bt-map-lib-toggle", Rect::from_min_size(Pos2::new(rect.left() + 10.0, row1_y), Vec2::new(88.0, 25.0)),
        if su.map_library_open { "收起地图卡" } else { "地图卡库" }, if su.map_library_open { BtnStyle::Tab(true) } else { BtnStyle::Secondary }, t, true).clicked() {
        su.map_library_open = !su.map_library_open;
    }
    // 直接放 4 个地图卡胶囊按钮
    for (i, m) in bx::MAP_PRESETS.iter().enumerate() {
        let mx = rect.left() + 104.0 + i as f32 * 104.0;
        if mx + 100.0 > rect.right() - 240.0 { break; }
        let cur = local.drafts.get(local.cur_draft).map(|d| d.scenery.as_str()).unwrap_or("");
        let on = cur == m.id;
        let r = Rect::from_min_size(Pos2::new(mx, row1_y), Vec2::new(100.0, 25.0));
        if widgets::button(ui, ("bt-map-card", i), r, &format!("{} {}×{}", m.name, m.cols, m.rows), if on { BtnStyle::Tab(true) } else { BtnStyle::Chip }, t, true)
            .on_hover_text(format!("地图卡「{}」 · 背景主题 {} · 尺寸 {}×{}", m.name, m.id, m.cols, m.rows)).clicked() {
            if local.drafts.is_empty() { continue; }
            let di = local.cur_draft.min(local.drafts.len() - 1);
            if let Some(d) = local.drafts.get_mut(di) {
                d.scenery = m.id.to_string();
                d.cols = m.cols;
                d.rows_count = m.rows;
                // 越界角色收拢到地图内
                for u in d.units.iter_mut() {
                    u.1 = u.1.min(m.cols - 1);
                    u.2 = u.2.min(m.rows - 1);
                }
                battle_script::run_draft_sim(st, local, None);
                su.status_hint = format!("已套用地图卡「{}」（{}×{} · 主题 {}）并重新内核求值", m.name, m.cols, m.rows, m.id);
            }
        }
    }

    // 手操走位开关（右上）
    let wm_r = Rect::from_min_size(Pos2::new(rect.right() - 228.0, row1_y), Vec2::new(100.0, 25.0));
    if widgets::button(ui, "bt-walk-mode-toggle", wm_r, if su.walk_mode { "手操走位:开" } else { "手操走位:关" }, if su.walk_mode { BtnStyle::Tab(true) } else { BtnStyle::Secondary }, t, true).clicked() {
        su.walk_mode = !su.walk_mode;
        su.walk_path.clear();
    }
    // 退一格 / 重画
    if widgets::button(ui, "bt-walk-back", Rect::from_min_size(Pos2::new(rect.right() - 120.0, row1_y), Vec2::new(52.0, 25.0)), "退一格", BtnStyle::Chip, t, !su.walk_path.is_empty()).clicked() {
        su.walk_path.pop();
    }
    if widgets::button(ui, "bt-walk-clear", Rect::from_min_size(Pos2::new(rect.right() - 64.0, row1_y), Vec2::new(54.0, 25.0)), "重画", BtnStyle::Chip, t, !su.walk_path.is_empty()).clicked() {
        su.walk_path.clear();
    }

    // ---- 第二行：分档运镜 6 镜头 + 确认走位 + 提示 ----
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(rect.left() + 10.0, row2_y), Vec2::new(76.0, 24.0)), "分档镜头：", 11.0, t.fg2, Align2::LEFT_CENTER);
    for (i, (key, label)) in bx::SHOTS.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(rect.left() + 88.0 + i as f32 * 90.0, row2_y), Vec2::new(86.0, 24.0));
        if widgets::button(ui, ("bt-shot-tier", i), r, *label, if su.walk_shot == *key { BtnStyle::Tab(true) } else { BtnStyle::Chip }, t, true)
            .on_hover_text(format!("走位镜头写回 shot={}（{}）", key, label)).clicked() {
            su.walk_shot = key.to_string();
            // 如果当前剧本已有选中的走位/移动行，同时把镜头应用到该行并重新求值
            if !local.drafts.is_empty() {
            let di = local.cur_draft.min(local.drafts.len() - 1);
            if let Some(d) = local.drafts.get_mut(di) {
                let mut changed = false;
                for row in d.rows.iter_mut().rev() {
                    if row.kind == "walk" || row.kind == "move" {
                        row.shot = key.to_string();
                        changed = true;
                        break;
                    }
                }
                if changed { battle_script::run_draft_sim(st, local, None); }
            }
            }
        }
    }
    let confirm_x = rect.left() + 88.0 + 6.0 * 90.0 + 4.0;
    if confirm_x + 96.0 < rect.right() - 260.0 {
        if widgets::button(ui, "bt-walk-commit", Rect::from_min_size(Pos2::new(confirm_x, row2_y), Vec2::new(92.0, 24.0)), "确认走位", BtnStyle::Primary, t, su.walk_mode && !su.walk_path.is_empty()).clicked() {
            commit_walk_to_script(st, local, &mut su);
        }
    }
    let hint_r = Rect::from_min_max(Pos2::new((confirm_x + 100.0).max(rect.left() + 650.0), row2_y), Pos2::new(rect.right() - 10.0, row2_y + 24.0));
    if hint_r.width() > 80.0 {
        let hint_txt = if su.status_hint.is_empty() { format!("已规划 {} 步 · 开启手操后点相邻格画路线", su.walk_path.len()) } else { su.status_hint.clone() };
        widgets::draw_text_fit(ui, clip, hint_r, &hint_txt, 10.5, t.fg3, Align2::LEFT_CENTER);
    }

    save(ui, su);
}

/// 在棋盘格上叠加手操路线连线和当前帧的技能特效光圈（Rust 绘制，随推演命中帧变化）。
pub fn draw_board_overlays(ui: &Ui, t: &Tokens, local: &BtLocal, board_rect: Rect, origin: Pos2, cell: f32) {
    let su = load(ui);
    let clip = ui.clip_rect().intersect(board_rect);
    let p = ui.painter().with_clip_rect(clip);

    // 1) 手操路线：画青色连线与步序点
    if !su.walk_path.is_empty() {
        let cid = if su.walk_cast_id != 0 { su.walk_cast_id } else { local.place_cast_id };
        let start = local.drafts.get(local.cur_draft).and_then(|d| d.units.iter().find(|(id, _, _)| *id == cid))
            .map(|&(_, c, r)| (c, r)).unwrap_or(su.walk_path[0]);
        let mut prev = cell_center(origin, cell, start.0, start.1);
        for (i, &(c, r)) in su.walk_path.iter().enumerate() {
            let pt = cell_center(origin, cell, c, r);
            p.line_segment([prev, pt], Stroke::new(2.5, Color32::from_rgb(0x4d, 0xd8, 0xd8)));
            p.circle_filled(pt, 5.0, Color32::from_rgb(0x4d, 0xd8, 0xd8));
            widgets::draw_text(ui, clip, Rect::from_center_size(pt + Vec2::new(0.0, -9.0), Vec2::new(18.0, 12.0)), &(i + 1).to_string(), 8.5, Color32::WHITE, Align2::CENTER_CENTER);
            prev = pt;
        }
    }

    // 2) 技能特效实时渲染：根据推演计划当前帧区间内攻击项的 preset 画阶段光圈
    if let Some(plan) = &local.sim.plan {
        let f = local.sim.frame;
        let cols = local.drafts.get(local.cur_draft).map(|d| d.cols).unwrap_or(8);
        let _ = cols;
        // 从 cast 单位 ID 到棋盘位置映射
        for item in plan.items.iter() {
            if f < item.start || f > item.end { continue; }
            if item.kind != "attack" && item.kind != "cast" { continue; }
            let total = (item.end - item.start).max(1) as f64;
            let prog = ((f - item.start) as f64 / total).clamp(0.0, 1.0);
            let (stage, local_p) = bx::effect_stage_phase(&item.kind, true, prog, 6, 8);
            let skill_idx = item.skill.unwrap_or(0);
            // 根据 item.skill / amount 选取预设视觉色调
            let preset_id = plan.skills.get(skill_idx).and_then(|sk| sk.preset.as_deref()).unwrap_or("");
            let meta = bx::fx_preset(preset_id).unwrap_or(&bx::FX_PRESETS[0]);
            // 目标格（按 tiles 最后一个位置或 draft units 中 target 单位位置）
            let (tx, tz) = item.tiles.last().copied().unwrap_or((0, 0));
            // tiles 是内核逻辑 tile 坐标（-3.. 起），转换到棋盘格索引：
            // 内核 x∈-3..cols-3 → 棋盘列 col = tx + 3；z∈-2..rows-2 → row = tz + 2
            let col = tx + 3;
            let row = tz + 2;
            if col < 0 || row < 0 { continue; }
            let center = cell_center(origin, cell, col, row);
            let (col_rgb, glow_a) = if meta.style == "heal" {
                ((Color32::from_rgb(0x5a, 0xf0, 0x96)), 90.0)
            } else if preset_id == "aegis" {
                ((Color32::from_rgb(0x6a, 0xc8, 0xff)), 80.0)
            } else {
                ((Color32::from_rgb(0xff, 0x8a, 0x42)), 110.0)
            };
            let r_mult = match stage {
                "cast" => 0.25 + 0.25 * local_p as f32,
                "flight" => 0.45 + 0.15 * local_p as f32,
                _ => 0.35 + 0.55 * (1.0 - local_p as f32),
            };
            let radius = cell * r_mult.clamp(0.2, 1.2);
            let alpha = ((glow_a) * (1.0 - (local_p * 0.6) as f32)).clamp(30.0, 220.0) as u8;
            let fill_c = Color32::from_rgba_unmultiplied(col_rgb.r(), col_rgb.g(), col_rgb.b(), alpha);
            p.circle_filled(center, radius, fill_c);
            p.circle_stroke(center, radius, Stroke::new(2.0, col_rgb));
            if stage == "hit" {
                // 刀光/星芒十字射线
                let len = cell * 0.55 * (1.0 - local_p as f32);
                p.line_segment([center - Vec2::new(len, 0.0), center + Vec2::new(len, 0.0)], Stroke::new(3.0, col_rgb));
                p.line_segment([center - Vec2::new(0.0, len), center + Vec2::new(0.0, len)], Stroke::new(3.0, col_rgb));
            }
            let _ = t;
        }
    }
}
