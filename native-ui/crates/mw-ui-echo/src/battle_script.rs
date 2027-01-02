//! 战斗剧本草稿编辑视图（新建战斗剧本后进入）：8×6 棋盘布阵 + 上场单位列表 + 行动脚本行编辑。
//! 顶部提供「返回工程数据库」回到卡片库；支持切换多个「战斗剧本 N」草稿、点击格子布阵落位、插入指令与删除行。

use super::battle_library::{self, ICO_ALLY, ICO_CARDS, ICO_ENEMY, ICO_SKILL};
use super::battle_model::{self, BtLocal, LibData};
use super::battle_sim;
use crate::svgicon;
use crate::widgets::{self, BtnStyle};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;

pub fn draw_script_editor(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, local: &mut BtLocal, area: Rect) {
    let clip = ui.clip_rect();
    if local.drafts.is_empty() {
        let lib = battle_model::lib_from_doc(st);
        local.drafts.push(battle_model::create_draft(&lib, 1));
        local.cur_draft = 0;
        local.in_script = true;
    }
    local.cur_draft = local.cur_draft.min(local.drafts.len() - 1);

    // 顶部工具条 47px
    let tb = Rect::from_min_size(area.min, Vec2::new(area.width(), 47.0));
    ui.painter().with_clip_rect(clip).rect_filled(tb, 0.0, t.bg_app);
    widgets::hline(ui, clip, tb.bottom() - 0.5, tb.left(), tb.right(), t.line1);
    let cy = tb.center().y;
    let p = ui.painter().with_clip_rect(clip);
    battle_library::draw_bt_icon(&p, Rect::from_min_size(Pos2::new(tb.left() + 16.0, cy - 8.0), Vec2::splat(16.0)), ICO_CARDS, t.accent_ink);
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(tb.left() + 38.0, cy - 10.0), Vec2::new(110.0, 20.0)), "战斗剧本", 14.0, t.fg1, Align2::LEFT_CENTER);
    if widgets::button(ui, "bt-back-db", Rect::from_min_size(Pos2::new(tb.left() + 148.0, cy - 14.0), Vec2::new(118.0, 28.0)), "返回工程数据库", BtnStyle::Secondary, t, true).clicked() {
        local.in_script = false;
        return;
    }

    // 草稿页签列表（战斗剧本 1 / 战斗剧本 2 …）
    let mut tx = tb.left() + 282.0;
    for i in 0..local.drafts.len().min(6) {
        let nm = local.drafts[i].name.clone();
        let r = Rect::from_min_size(Pos2::new(tx, cy - 13.0), Vec2::new(104.0, 26.0));
        tx += 110.0;
        if widgets::button(ui, ("bt-draft-tab", i), r, &nm, BtnStyle::Tab(local.cur_draft == i), t, true).clicked() {
            local.cur_draft = i;
        }
    }
    // 右上：新建草稿
    let cr = Rect::from_min_size(Pos2::new(tb.right() - 156.0, cy - 15.0), Vec2::new(140.0, 30.0));
    if widgets::button(ui, "bt-new-draft2", cr, "+ 新建战斗剧本", BtnStyle::Primary, t, true).clicked() {
        create_new_draft(st, local);
    }

    let body = Rect::from_min_max(Pos2::new(area.left(), tb.bottom()), area.max);
    ui.painter().with_clip_rect(clip).rect_filled(body, 0.0, t.bg_sunken);

    // 左栏：草稿信息与上场单位（宽 286px）
    let left_w = 286.0f32.min(body.width() * 0.3);
    let left = Rect::from_min_max(body.min, Pos2::new(body.left() + left_w, body.bottom()));
    ui.painter().with_clip_rect(clip).rect_filled(left, 0.0, t.bg_app);
    widgets::vline(ui, clip, left.right(), left.top(), left.bottom(), t.line1);
    let lib = battle_model::lib_from_doc(st);
    draw_left_roster(ui, t, &lib, local, left);

    // 右栏：行动脚本行编辑（宽 430px 或 32%）
    let right_w = 430.0f32.min(body.width() * 0.34);
    let right = Rect::from_min_max(Pos2::new(body.right() - right_w, body.top()), body.max);
    ui.painter().with_clip_rect(clip).rect_filled(right, 0.0, t.bg_app);
    widgets::vline(ui, clip, right.left(), right.top(), right.bottom(), t.line1);
    draw_action_script(ui, t, &lib, local, right);

    // 中间：上方地图卡/手操走位/分档运镜控制条 + 棋盘布阵 + 下方真实战斗推演面板
    let full_mid_raw = Rect::from_min_max(Pos2::new(left.right(), body.top()), Pos2::new(right.left(), body.bottom()));
    super::battle_extra_ui::draw_control_strip(ui, st, t, local, Rect::from_min_size(full_mid_raw.min, Vec2::new(full_mid_raw.width(), 66.0)));
    let full_mid = Rect::from_min_max(Pos2::new(full_mid_raw.left(), full_mid_raw.top() + 66.0), full_mid_raw.right_bottom());
    let sim_h = if local.sim_open { 262.0f32.min(full_mid.height() * 0.46) } else { 0.0 };
    let mid = Rect::from_min_max(full_mid.min, Pos2::new(full_mid.right(), full_mid.bottom() - sim_h));
    draw_board(ui, t, es, &lib, local, mid, st);
    if local.sim_open {
        let sim_rect = Rect::from_min_max(Pos2::new(full_mid.left(), mid.bottom()), full_mid.max);
        draw_sim_panel(ui, st, t, &lib, local, sim_rect);
    } else if widgets::button(ui, "bt-open-sim", Rect::from_min_size(Pos2::new(full_mid.right() - 126.0, full_mid.bottom() - 38.0), Vec2::new(114.0, 28.0)), "展开战斗推演", BtnStyle::Secondary, t, true).clicked() {
        local.sim_open = true;
    }
    // 播放推进（按真实 fps 驱动命中帧）
    if local.sim.playing {
        let now_ms = (ui.input(|i| i.time) * 1000.0) as u64;
        let delta = if local.sim.last_tick_ms == 0 { 33 } else { now_ms.saturating_sub(local.sim.last_tick_ms).clamp(1, 500) as u32 };
        local.sim.last_tick_ms = now_ms;
        local.sim.advance_ms(delta);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
}

pub fn create_new_draft(st: &mut AppState, local: &mut BtLocal) {
    let lib = battle_model::lib_from_doc(st);
    let idx = local.drafts.len() + 1;
    let d = battle_model::create_draft(&lib, idx);
    local.drafts.push(d);
    local.cur_draft = local.drafts.len() - 1;
    local.in_script = true;
    st.toast(ToastLevel::Success, &format!("已新建「战斗剧本 {}」，点击进入格子布阵与编排行动", idx));
}

fn draw_left_roster(ui: &mut Ui, t: &Tokens, lib: &LibData, local: &mut BtLocal, r: Rect) {
    let clip = ui.clip_rect();
    let x = r.left() + 14.0;
    let w = r.width() - 28.0;
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x, r.top() + 14.0), Vec2::new(w - 60.0, 22.0)), "排演信息", 14.0, t.fg1, Align2::LEFT_CENTER);
    let mut y = r.top() + 42.0;
    let info_lines = [
        format!("当前剧本：{}", local.drafts[local.cur_draft].name),
        format!("地图网格：8 × 6（顶视）"),
        format!("行动指令：{} 条", local.drafts[local.cur_draft].rows.len()),
        format!("上场单位：{} 人", local.drafts[local.cur_draft].units.len()),
        format!("回合规划：{} 回合", local.drafts[local.cur_draft].rounds),
    ];
    for s in info_lines {
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 20.0)), &s, 12.0, t.fg2, Align2::LEFT_CENTER);
        y += 23.0;
    }
    // 回合数加减
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, y + 4.0), Vec2::new(80.0, 26.0)), "回合数", 12.0, t.fg1, Align2::LEFT_CENTER);
    if widgets::button(ui, "bt-rnd-dec", Rect::from_min_size(Pos2::new(x + 80.0, y + 4.0), Vec2::new(30.0, 26.0)), "-", BtnStyle::Chip, t, true).clicked() {
        local.drafts[local.cur_draft].rounds = (local.drafts[local.cur_draft].rounds - 1).max(1);
    }
    if widgets::button(ui, "bt-rnd-inc", Rect::from_min_size(Pos2::new(x + 116.0, y + 4.0), Vec2::new(30.0, 26.0)), "+", BtnStyle::Chip, t, true).clicked() {
        local.drafts[local.cur_draft].rounds = (local.drafts[local.cur_draft].rounds + 1).min(99);
    }
    y += 44.0;
    widgets::hline(ui, clip, y, x, x + w, t.line1);
    y += 10.0;
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 22.0)), "点选角色后点棋盘落位", 13.0, t.accent_ink, Align2::LEFT_CENTER);
    y += 28.0;
    // 可分配角色列表（点击设为当前落子角色）
    let draft = &local.drafts[local.cur_draft];
    for (ci, c) in lib.cast.iter().enumerate().take(10) {
        if y + 50.0 > r.bottom() - 14.0 {
            break;
        }
        let card_r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 46.0));
        let on = local.place_cast_id == c.id;
        let resp = ui.interact(card_r, ui.id().with(("bt-place-cast", c.id)), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(card_r, 2.0, if on { t.accent_soft } else { t.bg_raised });
        p.rect_stroke(card_r.shrink(0.5), 2.0, Stroke::new(1.0, if on { t.accent } else { t.line1 }));
        // 立绘小缩略占位色块 + 名称/HP/所在格
        let placed = draft.units.iter().find(|&&(id, _, _)| id == c.id);
        let pos_str = placed.map(|&(_, col, row)| battle_model::cell_label(col, row)).unwrap_or_else(|| "待放置".into());
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(card_r.left() + 10.0, card_r.top() + 4.0), Vec2::new(w - 70.0, 18.0)), &format!("{}  ·  {}", c.name, if c.is_ally() { "我方" } else { "敌方" }), 12.0, if c.is_ally() { t.accent_ink } else { t.warn_ink }, Align2::LEFT_CENTER);
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(card_r.left() + 10.0, card_r.top() + 23.0), Vec2::new(w - 20.0, 18.0)), &format!("HP {}  ·  {}  ·  {} 技能", c.hp, pos_str, c.skill_ids.len()), 11.0, t.fg2, Align2::LEFT_CENTER);
        let _ = ci;
        if resp.clicked() {
            local.place_cast_id = c.id;
        }
        y += 52.0;
    }
}

fn draw_board(ui: &mut Ui, t: &Tokens, es: &mut crate::uistate::EchoUi, lib: &LibData, local: &mut BtLocal, mid: Rect, st: &mut AppState) {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    let (bcols, brows) = local.drafts.get(local.cur_draft).map(|d| (d.cols.clamp(2, 20), d.rows_count.clamp(2, 20))).unwrap_or((8, 6));
    let su_mode = super::battle_extra_ui::load(ui).walk_mode;
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(mid.left() + 16.0, mid.top() + 12.0), Vec2::new(mid.width() - 32.0, 22.0)),
        &if su_mode { format!("顶视棋盘（{bcols} × {brows}） · 手操走位模式：点相邻格规划路线") } else { format!("顶视棋盘（{bcols} × {brows}） · 点击格子布阵落位 / 交换位置") }, 13.0, t.fg1, Align2::LEFT_CENTER);
    let avail_w = mid.width() - 44.0;
    let avail_h = mid.height() - 96.0;
    let cell = (avail_w / bcols as f32).min(avail_h / brows as f32).max(18.0);
    let bw = cell * bcols as f32;
    let bh = cell * brows as f32;
    let origin = Pos2::new(mid.center().x - bw * 0.5, mid.top() + 38.0 + (avail_h - bh) * 0.5);

    // 背景板（雪夜深蓝）
    p.rect_filled(Rect::from_min_max(origin - Vec2::splat(8.0), origin + Vec2::new(bw + 8.0, bh + 8.0)), 4.0, Color32::from_rgb(0x12, 0x22, 0x34));

    for row in 0..brows {
        for col in 0..bcols {
            let r = Rect::from_min_size(Pos2::new(origin.x + col as f32 * cell, origin.y + row as f32 * cell), Vec2::splat(cell));
            let cr = r.shrink(1.5);
            let cell_resp = ui.interact(r, ui.id().with(("bt-cell", col, row)), Sense::click());
            let occ = local.drafts[local.cur_draft].units.iter().position(|&(_, c, rr)| c == col as i32 && rr == row as i32);
            let bg = match occ {
                Some(_) => {
                    let uid = local.drafts[local.cur_draft].units[occ.unwrap()].0;
                    if lib.cast.iter().find(|c| c.id == uid).map(|c| c.is_ally()).unwrap_or(true) {
                        Color32::from_rgb(0x1c, 0x45, 0x5a)
                    } else {
                        Color32::from_rgb(0x53, 0x33, 0x1c)
                    }
                }
                None => {
                    if cell_resp.hovered() { Color32::from_rgb(0x2d, 0x52, 0x68) } else { Color32::from_rgb(0x1e, 0x37, 0x4b) }
                }
            };
            p.rect_filled(cr, 2.0, bg);
            let is_place_target = draft_units_pos(&local.drafts[local.cur_draft], local.place_cast_id) == Some((col as i32, row as i32));
            let stroke_c = if is_place_target { t.accent } else { Color32::from_rgb(0x3b, 0x64, 0x7c) };
            p.rect_stroke(cr, 2.0, Stroke::new(1.0, stroke_c));
            if let Some(ui_idx) = occ {
                let uid = local.drafts[local.cur_draft].units[ui_idx].0;
                if let Some(c) = lib.cast.iter().find(|c| c.id == uid) {
                    let sim_hp = sim_hp_for(&local.sim, uid);
                    if let Some(tex) = es.assets.portrait(ui.ctx(), &c.src) {
                        let dst = Rect::from_center_size(Pos2::new(cr.center().x, cr.center().y - 4.0), Vec2::splat(cell * 0.72));
                        let tint = if sim_hp.map(|h| h <= 0).unwrap_or(false) { Color32::from_rgba_unmultiplied(255, 255, 255, 90) } else { Color32::WHITE };
                        ui.painter().with_clip_rect(clip.intersect(cr)).image(tex.id(), dst, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), tint);
                    }
                    if let Some(hp_now) = sim_hp {
                        let max_hp = c.hp.max(1) as f32;
                        let bw = cr.width() - 8.0;
                        let bar_r = Rect::from_min_size(Pos2::new(cr.left() + 4.0, cr.top() + 3.0), Vec2::new(bw, 4.0));
                        p.rect_filled(bar_r, 1.0, Color32::from_rgb(0x30, 0x1a, 0x1a));
                        let frac = (hp_now as f32 / max_hp).clamp(0.0, 1.0);
                        let fg = if frac > 0.5 { Color32::from_rgb(0x4e, 0xe0, 0x9a) } else { Color32::from_rgb(0xff, 0x7a, 0x59) };
                        p.rect_filled(Rect::from_min_size(bar_r.min, Vec2::new(bw * frac, 4.0)), 1.0, fg);
                        widgets::draw_text(ui, clip.intersect(cr), Rect::from_min_max(Pos2::new(cr.left(), cr.top() + 7.0), Pos2::new(cr.right(), cr.top() + 20.0)), &format!("{}", hp_now), 10.0, fg, Align2::CENTER_CENTER);
                    }
                    widgets::draw_text(ui, clip.intersect(cr), Rect::from_min_max(Pos2::new(cr.left(), cr.bottom() - 16.0), Pos2::new(cr.right(), cr.bottom() - 1.0)), &c.name, 10.0, Color32::WHITE, Align2::CENTER_CENTER);
                }
            } else {
                widgets::draw_text(ui, clip.intersect(cr), cr, &battle_model::cell_label(col as i32, row as i32), 10.0, Color32::from_rgb(0x7a, 0xa0, 0xb8), Align2::CENTER_CENTER);
            }
            if cell_resp.clicked() {
                let mut su = super::battle_extra_ui::load(ui);
                let consumed = super::battle_extra_ui::handle_board_cell_click(st, local, &mut su, col as i32, row as i32);
                super::battle_extra_ui::save(ui, su);
                if !consumed {
                    let cid = local.place_cast_id;
                    battle_model::place_on_cell(&mut local.drafts[local.cur_draft], cid, col as i32, row as i32);
                }
            }
        }
    }
    // 图例
    let ly = origin.y + bh + 18.0;
    let p = ui.painter().with_clip_rect(clip);
    p.circle_filled(Pos2::new(mid.center().x - 110.0, ly + 8.0), 5.0, Color32::from_rgb(0x2a, 0x72, 0x96));
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(mid.center().x - 98.0, ly), Vec2::new(60.0, 16.0)), "我方单位", 11.0, t.fg2, Align2::LEFT_CENTER);
    p.circle_filled(Pos2::new(mid.center().x - 20.0, ly + 8.0), 5.0, Color32::from_rgb(0xa8, 0x62, 0x24));
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(mid.center().x - 8.0, ly), Vec2::new(60.0, 16.0)), "敌方单位", 11.0, t.fg2, Align2::LEFT_CENTER);
    let _ = (ICO_ALLY, ICO_ENEMY, ICO_SKILL);
    super::battle_extra_ui::draw_board_overlays(ui, t, local, mid, origin, cell);
}

fn draw_action_script(ui: &mut Ui, t: &Tokens, lib: &LibData, local: &mut BtLocal, r: Rect) {
    let clip = ui.clip_rect();
    let x = r.left() + 14.0;
    let w = r.width() - 28.0;
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x, r.top() + 14.0), Vec2::new(w, 22.0)), "动作脚本行（按顺序执行）", 13.0, t.fg1, Align2::LEFT_CENTER);

    // 插入指令按钮行：move / say / attack / actor
    let kinds = [("move", "移动"), ("say", "对白"), ("attack", "攻击"), ("actor", "上场")];
    for (i, (k, lbl)) in kinds.iter().enumerate() {
        let bw = (w - 18.0) / 4.0;
        let br = Rect::from_min_size(Pos2::new(x + i as f32 * (bw + 6.0), r.top() + 44.0), Vec2::new(bw, 28.0));
        if widgets::button(ui, ("bt-ins-act", i), br, &format!("+ {lbl}"), if local.edit_kind == *k { BtnStyle::Tab(true) } else { BtnStyle::Chip }, t, true).clicked() {
            local.edit_kind = k.to_string();
        }
    }
    // 台词文本输入 + 插入按钮
    let ir = Rect::from_min_size(Pos2::new(x, r.top() + 80.0), Vec2::new(w - 92.0, 28.0));
    widgets::text_input(ui, t, ir, "bt-act-text", &mut local.edit_text, "输入台词 / 备注（say 指令使用）");
    if widgets::button(ui, "bt-ins-go", Rect::from_min_size(Pos2::new(ir.right() + 6.0, ir.top()), Vec2::new(86.0, 28.0)), "插入行", BtnStyle::Primary, t, true).clicked() {
        let kind = local.edit_kind.clone();
        let txt = local.edit_text.clone();
        battle_model::add_action_row(&mut local.drafts[local.cur_draft], &kind, &txt);
    }

    // 指令行列表（支持删除单行）
    let mut y = r.top() + 120.0;
    let mut del_idx: Option<usize> = None;
    for (ri, row) in local.drafts[local.cur_draft].rows.iter().enumerate() {
        if y + 44.0 > r.bottom() - 40.0 {
            break;
        }
        let rr = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 40.0));
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(rr, 2.0, t.bg_sunken);
        p.rect_stroke(rr.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
        let kind_tag = match row.kind.as_str() {
            "move" => ("移动", "arrow-right", Color32::from_rgb(0x2a, 0x72, 0x96)),
            "say" => ("对白", "bubble", Color32::from_rgb(0x2e, 0x7d, 0x4f)),
            "attack" => ("攻击", "wand", Color32::from_rgb(0xa8, 0x48, 0x18)),
            _ => ("上场", "user", Color32::from_rgb(0x55, 0x5a, 0x80)),
        };
        svgicon::draw(&p, Rect::from_min_size(Pos2::new(rr.left() + 8.0, rr.center().y - 8.0), Vec2::splat(16.0)), kind_tag.1, kind_tag.2, 1.6);
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(rr.left() + 30.0, rr.top() + 3.0), Vec2::new(100.0, 16.0)), &format!("#{} 第 {} 回合 · {}", ri + 1, row.round, kind_tag.0), 10.0, t.fg3, Align2::LEFT_CENTER);
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(rr.left() + 30.0, rr.top() + 18.0), Pos2::new(rr.right() - 44.0, rr.bottom() - 2.0)), &row.summary(lib), 11.0, t.fg1, Align2::LEFT_CENTER);
        if widgets::button(ui, ("bt-del-row", row.id), Rect::from_min_max(Pos2::new(rr.right() - 38.0, rr.top() + 7.0), Pos2::new(rr.right() - 6.0, rr.bottom() - 7.0)), "删", BtnStyle::Ghost, t, true).clicked() {
            del_idx = Some(ri);
        }
        y += 46.0;
    }
    if let Some(di) = del_idx {
        local.drafts[local.cur_draft].rows.remove(di);
    }
    // 底部提示
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, r.bottom() - 30.0), Vec2::new(w, 20.0)), "排演编辑为会话草稿；角色卡修改已实时随工程保存。", 11.0, t.fg3, Align2::LEFT_CENTER);
}

fn draft_units_pos(d: &battle_model::BattleDraft, cid: i64) -> Option<(i32, i32)> {
    d.units.iter().find(|&&(id, _, _)| id == cid).map(|&(_, c, r)| (c, r))
}

fn sim_hp_for(sim: &battle_sim::SimSession, cast_id: i64) -> Option<i64> {
    let p = sim.plan.as_ref()?;
    let idx = p.units.iter().position(|u| u.id == cast_id)?;
    sim.current_hp().get(idx).copied()
}

fn to_sim_orders(rows: &[battle_model::ActionRow]) -> Vec<battle_sim::SimOrder> {
    rows.iter().map(|r| battle_sim::SimOrder {
        id: r.id, kind: r.kind.clone(), actor: r.actor, target: r.target,
        skill_id: r.skill_id, text: r.text.clone(), amount: r.amount, round: r.round,
    }).collect()
}

pub fn run_draft_sim(st: &mut AppState, local: &mut BtLocal, extra_rows: Option<Vec<battle_sim::SimOrder>>) {
    let lib = battle_model::lib_from_doc(st);
    let Some(draft) = local.drafts.get(local.cur_draft) else {
        local.sim.last_error = Some("请先创建战斗剧本草稿".into());
        return;
    };
    let mut orders = to_sim_orders(&draft.rows);
    if let Some(mut extra) = extra_rows {
        let base_round = orders.iter().map(|o| o.round).max().unwrap_or(0).max(1);
        let base_id = orders.iter().map(|o| o.id).max().unwrap_or(0) + 1;
        for (i, o) in extra.iter_mut().enumerate() {
            o.round = base_round + i as i32 / 8 + 1;
            o.id = base_id + i as i64;
            orders.push(o.clone());
        }
    }
    let cast_meta: Vec<_> = lib.cast.iter().map(|c| (c.id, c.name.clone(), c.src.clone(), c.hp, c.skill_ids.clone())).collect();
    let skills_meta: Vec<_> = lib.skills.iter().map(|s| (s.id, s.name.clone(), s.style.clone(), s.amount as i32)).collect();
    // 组装地图/镜头/手操走位路线与技能预设参数（真实传给内核 battle.plan）
    let mut cfg = battle_sim::LogBuildCfg {
        cols: draft.cols.clamp(2, 20), rows: draft.rows_count.clamp(2, 20),
        rotation: draft.rotation.clamp(-360, 360), lines: draft.lines.clamp(0, 100),
        scenery: draft.scenery.clone(), atmosphere: draft.atmosphere.clone(),
        atmosphere_power: draft.atmosphere_power, skill_fx: Vec::new(), path_overrides: Vec::new(),
    };
    for sk in &lib.skills {
        if sk.preset.is_some() || sk.fx_x != 0 || sk.fx_y != 0 || sk.fx_scale != 100 {
            cfg.skill_fx.push((sk.id, sk.preset.clone(), sk.fx_x, sk.fx_y, sk.fx_scale));
        }
    }
    for r in &draft.rows {
        if (r.kind == "walk" || r.kind == "move") && !r.path.is_empty() {
            let ms = if r.ms > 0 { r.ms } else { ((r.path.len() as f32 * 420.0).clamp(600.0, 8000.0)).round() as i32 };
            cfg.path_overrides.push((r.id, r.path.clone(), if r.shot.is_empty() { "push".into() } else { r.shot.clone() }, ms));
        }
    }
    let log = battle_sim::build_battle_log_cfg(&draft.units, &orders, &cast_meta, &skills_meta, &cfg);
    match log {
        Ok(log) => {
            let fps = 30.0;
            let is_http = st.backend.kind() == "http";
            let (res, note) = battle_sim::resolve_plan_with(&log, fps, |req| {
                if is_http {
                    st.backend.post_json_raw(battle_sim::RULES_ENDPOINT, req).map_err(|e| format!("{:?}", e))
                } else {
                    Err("离线演示模式".into())
                }
            });
            local.sim.set_plan(res, note);
        }
        Err(e) => local.sim.set_plan(Err(e), None),
    }
}

/// 数据库顶栏「战斗推演」：确保有一份草稿，并立即执行真实求值进入剧本推演视图。
pub fn open_quick_sim(st: &mut AppState, local: &mut BtLocal) {
    let lib = battle_model::lib_from_doc(st);
    if local.drafts.is_empty() {
        local.drafts.push(battle_model::create_draft(&lib, 1));
    }
    local.cur_draft = local.cur_draft.min(local.drafts.len() - 1);
    local.in_script = true;
    local.sim_open = true;
    run_draft_sim(st, local, None);
}

fn draw_sim_panel(ui: &mut Ui, st: &mut AppState, t: &Tokens, lib: &LibData, local: &mut BtLocal, r: Rect) {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(r, 0.0, t.bg_app);
    widgets::hline(ui, clip, r.top(), r.left(), r.right(), t.line1);
    let x = r.left() + 14.0;
    let w = r.width() - 28.0;
    // 标题 + 折叠按钮
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x, r.top() + 6.0), Vec2::new(180.0, 22.0)), "真实战斗推演", 13.0, t.fg1, Align2::LEFT_CENTER);
    if widgets::button(ui, "bt-sim-fold", Rect::from_min_size(Pos2::new(r.right() - 68.0, r.top() + 6.0), Vec2::new(56.0, 22.0)), "收起", BtnStyle::Ghost, t, true).clicked() {
        local.sim.playing = false;
        local.sim_open = false;
    }
    // 控制按钮行：求值 | 播放 | 单步 | 上一步 | 回合推演 | 重置 | 自动回合(seed)
    let by = r.top() + 32.0;
    let labels = [("bt-sim-eval", "内核求值"), ("bt-sim-play", if local.sim.playing { "暂停" } else { "播放" }), ("bt-sim-step", "单步"), ("bt-sim-prev", "上一步"), ("bt-sim-round", "回合推演"), ("bt-sim-reset", "重置"), ("bt-sim-auto", "自动回合(seed)")];
    let widths = [76.0, 58.0, 52.0, 64.0, 76.0, 52.0, 112.0];
    let mut bx = x;
    let mut clicked = None;
    for (i, (id, lbl)) in labels.iter().enumerate() {
        let br = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(widths[i], 26.0));
        let stl = if *id == "bt-sim-eval" { BtnStyle::Primary } else { BtnStyle::Secondary };
        if widgets::button(ui, *id, br, lbl, stl, t, true).clicked() {
            clicked = Some(*id);
        }
        bx += widths[i] + 6.0;
    }
    match clicked {
        Some("bt-sim-eval") => run_draft_sim(st, local, None),
        Some("bt-sim-play") => {
            if local.sim.plan.is_none() { run_draft_sim(st, local, None); }
            if let Some(p) = &local.sim.plan {
                if local.sim.frame >= p.total.saturating_sub(1) {
                    local.sim.reset();
                }
            }
            local.sim.last_tick_ms = (ui.input(|i| i.time) * 1000.0) as u64;
            local.sim.playing = !local.sim.playing;
        }
        Some("bt-sim-step") => {
            local.sim.playing = false;
            if local.sim.plan.is_none() { run_draft_sim(st, local, None); }
            local.sim.step_next();
        }
        Some("bt-sim-prev") => {
            local.sim.playing = false;
            local.sim.step_prev();
        }
        Some("bt-sim-round") => {
            local.sim.playing = false;
            if local.sim.plan.is_none() { run_draft_sim(st, local, None); }
            local.sim.step_round();
        }
        Some("bt-sim-reset") => local.sim.reset(),
        Some("bt-sim-auto") => {
            // 用 seed 生成一回合双方自动攻防指令，追加到草稿脚本后重新走内核求值
            let draft = &local.drafts[local.cur_draft];
            let alive: Vec<(i64, i64)> = draft.units.iter().filter_map(|(id, _, _)| {
                let hp = sim_hp_for(&local.sim, *id).unwrap_or_else(|| lib.cast.iter().find(|c| c.id == *id).map(|c| c.hp).unwrap_or(100));
                (hp > 0).then_some((*id, hp))
            }).collect();
            let owner_sk: Vec<_> = draft.units.iter().map(|(id, _, _)| (*id, lib.cast.iter().find(|c| c.id == *id).map(|c| c.skill_ids.clone()).unwrap_or_default())).collect();
            let sm: Vec<_> = lib.skills.iter().map(|s| (s.id, s.name.clone(), s.style.clone(), s.amount as i32)).collect();
            let seed = local.sim.seed.wrapping_add(local.drafts[local.cur_draft].rounds as u64);
            let extra = battle_sim::generate_round_orders(draft.rounds.max(1), &alive, &|cid| lib.cast.iter().find(|c| c.id == cid).map(|c| c.is_ally()).unwrap_or(true), &owner_sk, &sm, seed, 900_000);
            local.sim.seed = seed.wrapping_add(1);
            run_draft_sim(st, local, Some(extra));
        }
        _ => {}
    }
    // HP 条与进度信息行
    let hy = by + 32.0;
    let total = local.sim.plan.as_ref().map(|p| p.total).unwrap_or(0);
    let cur_idx = local.sim.plan.as_ref().and_then(|p| p.active_index(local.sim.frame)).map(|i| i + 1).unwrap_or(0);
    let step_cnt = local.sim.plan.as_ref().map(|p| p.items.len()).unwrap_or(0);
    let info = format!("帧 {} / {}  ·  步骤 {}/{}  ·  {}", local.sim.frame, total, local.sim.step, step_cnt, local.sim.source_label);
    widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(x, hy), Vec2::new(w, 18.0)), &info, 11.0, t.fg2, Align2::LEFT_CENTER);
    if let Some(note) = &local.sim.note {
        widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(x + w * 0.45, hy), Vec2::new(w * 0.55, 18.0)), note, 11.0, t.warn_ink, Align2::RIGHT_CENTER);
    }
    if let Some(err) = &local.sim.last_error {
        widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(x, hy + 20.0), Vec2::new(w, 20.0)), &format!("推演未通过：{}", err), 11.0, Color32::from_rgb(0xe0, 0x6c, 0x60), Align2::LEFT_CENTER);
    } else {
        // 各单位 HP 胶囊条
        let hp_now = local.sim.current_hp();
        let mut hx = x;
        if let Some(plan_ref) = &local.sim.plan {
            for (i, u) in plan_ref.units.iter().enumerate() {
                if hx + 118.0 > x + w { break; }
                let hp = hp_now.get(i).copied().unwrap_or(u.hp);
                let pct = (hp as f32 / u.hp.max(1) as f32).clamp(0.0, 1.0);
                let rr = Rect::from_min_size(Pos2::new(hx, hy + 21.0), Vec2::new(112.0, 22.0));
                p.rect_filled(rr, 2.0, t.bg_sunken);
                let fg = if pct > 0.5 { Color32::from_rgb(0x35, 0x8f, 0x65) } else if hp > 0 { Color32::from_rgb(0xb5, 0x6b, 0x2a) } else { Color32::from_rgb(0x9c, 0x3b, 0x32) };
                p.rect_filled(Rect::from_min_size(rr.min, Vec2::new(rr.width() * pct, rr.height())), 2.0, fg.gamma_multiply(0.32));
                p.rect_stroke(rr.shrink(0.5), 2.0, Stroke::new(1.0, fg.gamma_multiply(0.7)));
                widgets::draw_text_fit(ui, clip.intersect(rr), rr.shrink2(Vec2::new(4.0, 0.0)), &format!("{} {}/{}", u.name, hp, u.hp), 10.0, t.fg1, Align2::LEFT_CENTER);
                hx += 118.0;
            }
        }
        // 日志滚动区（显示最新 5 条）
        let ly = hy + 48.0;
        widgets::hline(ui, clip, ly, x, x + w, t.line1);
        if local.sim.log_lines.is_empty() {
            widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, ly + 6.0), Vec2::new(w, 20.0)), &format!("当前行动 {}，点击「内核求值」「单步」或「回合推演」查看真实伤害/治疗结算", cur_idx), 11.0, t.fg3, Align2::LEFT_CENTER);
        } else {
            let lines = &local.sim.log_lines;
            let start = lines.len().saturating_sub(5);
            for (row_i, line) in lines[start..].iter().enumerate() {
                let color = if line.contains("伤害") { Color32::from_rgb(0xf0, 0xb4, 0x6e) } else if line.contains("治疗") { Color32::from_rgb(0x6f, 0xe0, 0xa4) } else { t.fg2 };
                widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(x, ly + 3.0 + row_i as f32 * 21.0), Vec2::new(w, 20.0)), line, 11.0, color, Align2::LEFT_CENTER);
            }
        }
    }
    let _ = lib;
}
