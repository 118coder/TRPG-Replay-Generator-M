//! AVG 中栏卡片列表与源码视图（数据与 Web `blocksHTML` / `buildModel` 同源）。
use super::avg_insert;
use super::avg_panels::{bold, pill, rgb};
use super::avg_state::{self, AvgLocal};
use crate::rgldoc::{RglBlock, RglDoc};
use crate::svgicon;
use crate::uistate::EchoUi;
use crate::widgets;
use egui::{Align2, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::cardmodel::{self, CardKind, CardModel};
use mw_ui_core::showzh;
use mw_ui_core::state::AppState;
use mw_ui_core::tokens::Tokens;

pub fn card_of(st: &AppState, b: &RglBlock) -> CardModel {
    cardmodel::build_card(b.line, &b.raw, st.stmt_of_line(b.line), st.segment_of_line(b.line))
}

pub fn duration_text(cm: &CardModel, fps: f64) -> String {
    if cm.kind == CardKind::Perf && cm.frames <= 1 {
        "即时".to_string()
    } else {
        let v = (cm.frames as f64 / fps.max(1.0) * 100.0).round() / 100.0;
        format!("{}s", v)
    }
}

pub fn card_height(cm: &CardModel, is_dlg: bool) -> f32 {
    let base = if cm.frames > 0 { 61.0 } else { 59.0 };
    if is_dlg {
        let lines = ((cm.text.chars().count() as f32 * 12.0) / 560.0).ceil().max(1.0);
        return base + (lines - 1.0) * 19.0;
    }
    base
}

fn icon_for(cm: &CardModel) -> &'static str {
    match cm.icon.as_str() {
        "note" => "note", "music" => "music", "image" => "image", "user" => "user",
        "bubble" => "bubble", "film" => "film", "text" => "text", "clock" => "clock",
        "dice" => "dice", "heart" => "heart", "eraser" => "eraser", "arrow-up" => "arrow-up", "camera" => "camera",
        _ => match cm.kind {
            CardKind::Note => "note", CardKind::Scene => "image", CardKind::Logic => "settings",
            CardKind::Dialog | CardKind::Narration => "user", _ => "wand",
        },
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_card_list(
    ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut AvgLocal,
    list: Rect, doc: &RglDoc, blocks: &[RglBlock], blk_idx: usize,
) {
    let clip = ui.clip_rect();
    ui.painter().with_clip_rect(clip).rect_filled(list, 0.0, t.bg_app);
    let clip_list = clip.intersect(list);
    let card_x = list.left() + 12.0;
    let card_w = (list.width() - 24.0).min(724.0);
    let fps = st.fps();
    if es.avg_viewseg == 1 {
        draw_source_list(ui, st, t, es, local, list, clip_list, blocks, blk_idx);
        return;
    }
    let cms: Vec<CardModel> = blocks.iter().map(|b| card_of(st, b)).collect();
    let mut heights: Vec<f32> = cms.iter().map(|cm| card_height(cm, matches!(cm.kind, CardKind::Dialog | CardKind::Narration))).collect();
    for (bi, cm) in cms.iter().enumerate() {
        if crate::pro::pro_quick::inline_editing_for(ui.ctx(), crate::pro::pro_quick::MODE_AVG, cm.line) {
            heights[bi] = heights[bi].max(94.0);
        }
    }
    let total_h: f32 = heights.iter().sum::<f32>() + 19.0 * blocks.len().saturating_sub(1) as f32 + 24.0;
    let max_scroll = (total_h - list.height()).max(0.0);
    if ui.rect_contains_pointer(list) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy != 0.0 {
            es.avg_scroll = (es.avg_scroll - dy).clamp(0.0, max_scroll);
        }
    }
    es.avg_scroll = es.avg_scroll.clamp(0.0, max_scroll);
    let play_line = if st.playing { st.segments.iter().filter(|s| s.start_frame <= st.playhead_frame).map(|s| s.line).last().unwrap_or(0) } else { 0 };
    let block_lines: Vec<usize> = blocks.iter().map(|b| b.line).collect();
    // 定位/插入/移动后的滚动到目标行（保持滚动位置不被重置）
    if let Some(target) = ui.ctx().data_mut(|d| d.remove_temp::<usize>(egui::Id::new("mw-avg-reveal-line"))) {
        let mut off = 0.0f32;
        for (bi, cm) in cms.iter().enumerate() {
            if cm.line == target {
                es.avg_scroll = (off + 12.0 - list.height() * 0.35).clamp(0.0, max_scroll);
                break;
            }
            off += heights[bi] + 19.0;
        }
    }
    let mut y = list.top() + 12.0 - es.avg_scroll;
    let mut card_rects: Vec<Rect> = Vec::with_capacity(blocks.len());
    let mut line_rects: Vec<(usize, Rect)> = Vec::with_capacity(blocks.len());
    let mut vis_cards: Vec<(usize, Rect)> = Vec::with_capacity(blocks.len());
    for (bi, cm) in cms.iter().enumerate() {
        let cr = Rect::from_min_size(Pos2::new(card_x, y), Vec2::new(card_w, heights[bi]));
        vis_cards.push((cm.line, cr));
        line_rects.push((cm.line, cr));
        y += heights[bi] + 19.0;
    }
    crate::avg_station_drag::update_drag_and_indicator(ui, clip_list, &vis_cards, st, es);
    for (bi, cm) in cms.iter().enumerate() {
        let (ln, r) = vis_cards[bi];
        card_rects.push(r);
        if r.bottom() < list.top() - 4.0 || r.top() > list.bottom() + 4.0 {
            continue;
        }
        draw_one_card(ui, clip_list, t, st, r, cm, bi == blk_idx, play_line, st.playhead_frame, fps, es, local, bi, &block_lines);
        let _ = ln;
    }
    if blocks.is_empty() {
        widgets::draw_text(ui, clip_list, Rect::from_min_size(Pos2::new(card_x + 12.0, list.top() + 24.0), Vec2::new(500.0, 24.0)), "本片段暂无卡片：双击左侧片段或点「新建片段」。", 12.0, t.fg3, Align2::LEFT_CENTER);
    }
    // Tab 快捷菜单：选中卡片按 Tab 后在本帧按真实卡片矩形弹出（与专业模式共用）
    if let Some(tab_line) = ui.ctx().data_mut(|d| d.remove_temp::<usize>(egui::Id::new("mw-avg-tab-open"))) {
        if let Some((ln, cr)) = line_rects.iter().find(|(l, _)| *l == tab_line).copied() {
            let ax = (cr.left() + 40.0).max(cr.right() - 190.0);
            crate::pro::pro_quick::open_quick_menu(ui.ctx(), crate::pro::pro_quick::MODE_AVG, ln, cr, Pos2::new(ax, cr.bottom() - 4.0));
        }
    }
    // 卡片间距右键：与 Web gapContextInfo / openGapMenu 一致（在两张卡片之间右键直接插入台词/背景/指令）
    {
        let sec = ui.input(|i| i.pointer.button_clicked(egui::PointerButton::Secondary));
        if sec {
            if let Some(pt) = ui.input(|i| i.pointer.interact_pos()) {
                if list.contains(pt) && pt.x >= card_x - 4.0 && pt.x <= card_x + card_w + 4.0 && !line_rects.iter().any(|(_, r)| r.contains(pt)) {
                    let after = gap_after_line(&vis_cards, pt, st.line_count());
                    crate::pro::pro_quick::open_gap_menu(ui.ctx(), after, pt);
                }
            }
        }
    }
    let _ = doc;
}

/// 对应 Web `gapContextInfo`：按指针纵坐标找最近的两张卡之间的间隔（返回 1-based 行号，0 表示插到最前）。
fn gap_after_line(cards: &[(usize, Rect)], pt: Pos2, last_line: usize) -> usize {
    if cards.is_empty() {
        return last_line;
    }
    let mut before: Option<usize> = None;
    let mut after: Option<usize> = None;
    for (line, r) in cards {
        if pt.y < r.top() {
            before = Some(*line);
            break;
        }
        if pt.y <= r.bottom() {
            if pt.y < r.top() + r.height() * 0.5 {
                before = Some(*line);
            } else {
                after = Some(*line);
            }
            break;
        }
        after = Some(*line);
    }
    match (before, after) {
        (Some(b), _) => b.saturating_sub(1),
        (None, Some(a)) => a,
        _ => cards.last().map(|(l, _)| *l).unwrap_or(last_line),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_one_card(
    ui: &mut Ui, clip: Rect, t: &Tokens, st: &mut AppState, r: Rect, cm: &CardModel,
    selected: bool, play_line: usize, playhead: u32, fps: f64,
    es: &mut EchoUi, local: &mut AvgLocal, bi: usize, block_lines: &[usize],
) {
    let editing_this = crate::pro::pro_quick::inline_editing_for(ui.ctx(), crate::pro::pro_quick::MODE_AVG, cm.line);
    let body_resp = ui.interact(r, ui.id().with(("avg-blk", cm.line)), Sense::click());
    let handle_r = Rect::from_min_size(Pos2::new(r.left() + 11.0, r.top() + 9.0), Vec2::new(34.0, 34.0));
    let drag_sense = ui.interact(handle_r, ui.id().with(("avg-card-drag-handle", cm.line)), Sense::drag());
    if drag_sense.drag_started() {
        crate::avg_station_drag::save_drag(ui.ctx(), crate::avg_station_drag::CardDragState {
            from_line: cm.line, active: true, insert_idx: cm.line - 1, start_pos: drag_sense.interact_pointer_pos().unwrap_or(r.center()),
        });
    }
    let dragging_this = {
        let ds = crate::avg_station_drag::load_drag(ui.ctx());
        ds.active && ds.from_line == cm.line
    };
    let show_actions = selected || body_resp.hovered() || local.card_menu == Some(bi);
    let _ = editing_this;
    let (kbg, kfg) = cm.kind.colors();
    let rail = rgb(kbg);
    let is_dlg = cm.kind == CardKind::Dialog || cm.kind == CardKind::Narration;
    let has_lead = !is_dlg;
    let p = ui.painter().with_clip_rect(clip);
    let bg = if selected { rgb(0xe7f1f5) } else if body_resp.hovered() { rgb(0xf5f5f5) } else { t.bg_app };
    let edge = if dragging_this { t.accent } else if selected { t.accent } else if body_resp.hovered() { t.line2 } else { t.line1 };
    p.rect_filled(r, 2.0, bg);
    p.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, edge));
    p.rect_filled(Rect::from_min_size(Pos2::new(r.left(), r.top() + 1.0), Vec2::new(3.0, r.height() - 2.0)), 0.0, rail);
    if play_line == cm.line && cm.frames > 0 && st.playhead_frame < cm.start.unwrap_or(0) + cm.frames {
        p.rect_filled(Rect::from_min_max(Pos2::new(r.left() + 2.0, r.bottom() - 2.5), Pos2::new(r.right() - 2.0, r.bottom() - 0.5)), 0.0, t.accent);
    }
    let content_x = if has_lead { r.left() + 48.0 } else { r.left() + 13.0 };
    if has_lead {
        let icon_r = Rect::from_min_size(Pos2::new(r.left() + 15.0, r.top() + 11.0), Vec2::splat(28.0));
        p.rect_filled(icon_r, 2.0, t.bg_sunken);
        p.rect_stroke(icon_r.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
        svgicon::draw(&p, Rect::from_center_size(icon_r.center(), Vec2::splat(14.0)), icon_for(cm), t.fg2, 1.65);
    }
    let head_y = r.top() + 10.0;
    let lbl = cm.kind_label;
    let lw = widgets::bold_width(ui, lbl, 11.0);
    let badge = Rect::from_min_size(Pos2::new(content_x, head_y), Vec2::new(lw + 12.0, 18.0));
    p.rect_filled(badge, 0.0, rail);
    bold(ui, clip, badge, lbl, 11.0, rgb(kfg), Align2::CENTER_CENTER);
    let ar = Rect::from_min_size(Pos2::new(r.right() - 79.0, r.top() + 6.0), Vec2::new(72.0, 26.0));
    let meta_right = if show_actions { ar.left() - 6.0 } else { r.right() - 12.0 };
    let time_txt = cardmodel::fmt_time(cm.start.unwrap_or(0) as f64, fps);
    let line_txt = format!("#{}", cm.line);
    let lw2 = widgets::text_width(ui, &line_txt, 11.0);
    let tw2 = widgets::text_width(ui, &time_txt, 11.0);
    let line_r = Rect::from_min_size(Pos2::new(meta_right - lw2, head_y + 1.0), Vec2::new(lw2, 16.0));
    widgets::draw_text(ui, clip, line_r, &line_txt, 11.0, t.fg3, Align2::LEFT_CENTER);
    let time_r = Rect::from_min_size(Pos2::new(line_r.left() - 6.0 - tw2, head_y + 1.0), Vec2::new(tw2, 16.0));
    widgets::draw_text(ui, clip, time_r, &time_txt, 11.0, t.fg3, Align2::LEFT_CENTER);

    let tx = badge.right() + 7.0;
    let meta_left = time_r.left() - 8.0;
    let title_w = (widgets::bold_width(ui, &cm.title, 13.0) + 4.0).min((meta_left - tx).max(20.0));
    widgets::draw_bold_fit(ui, clip, Rect::from_min_max(Pos2::new(tx, head_y - 1.0), Pos2::new(tx + title_w, head_y + 19.0)), &cm.title, 13.0, t.fg1, Align2::LEFT_CENTER);
    let mut sx = tx + title_w + 4.0;
    let sub = cardmodel::display_sub(cm);
    if !sub.is_empty() && sx + 30.0 < meta_left {
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(sx, head_y), Pos2::new(meta_left, head_y + 18.0)), sub, 11.0, t.fg3, Align2::LEFT_CENTER);
        sx += widgets::text_width(ui, sub, 11.0) + 6.0;
    }
    if !cm.tags.is_empty() && sx + 30.0 < meta_left {
        let tag_s = cm.tags.join(" · ");
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(sx, head_y), Pos2::new(meta_left, head_y + 18.0)), &tag_s, 11.0, t.accent_ink, Align2::LEFT_CENTER);
    }

    let body_txt = if is_dlg { cardmodel::plain_text(&cm.text) } else if cm.raw.trim().is_empty() { "空白旁白".into() } else { showzh::show_line(&cm.raw) };
    let show_ft = cm.frames > 0;
    let at_playhead = cm.start == Some(playhead);
    let mut right_limit = r.right() - 12.0;
    let body_y = r.top() + 34.0;
    if show_ft {
        let dur = duration_text(cm, fps);
        let pw2 = widgets::text_width(ui, "播放头", 11.0) + 12.0;
        let pw1 = widgets::text_width(ui, &dur, 11.0) + 12.0;
        let b2w = if at_playhead { pw2 + 4.0 } else { 0.0 };
        let b1 = Rect::from_min_size(Pos2::new(r.right() - 12.0 - b2w - pw1, body_y - 1.0), Vec2::new(pw1, 18.0));
        pill(ui, clip, t.bg_sunken, b1, &dur, 11.0, t.fg2, false);
        if at_playhead {
            let b2 = Rect::from_min_size(Pos2::new(b1.right() + 4.0, b1.top()), Vec2::new(pw2, 18.0));
            pill(ui, clip, t.bg_sunken, b2, "播放头", 11.0, t.fg2, false);
        }
        right_limit = b1.left() - 8.0;
    }
    let body_col = if is_dlg { t.fg1 } else { t.fg2 };
    let body_size = if is_dlg { 12.0 } else { 11.0 };
    let body_edit_r = Rect::from_min_max(Pos2::new(content_x, body_y - 2.0), Pos2::new(r.right() - 10.0, r.bottom() - 3.0));
    let editing_now = if is_dlg {
        crate::pro::pro_quick::draw_inline_editor(ui, t, st, body_edit_r, clip, crate::pro::pro_quick::MODE_AVG, cm.line)
    } else {
        false
    };
    if !editing_now {
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(content_x, body_y), Pos2::new(right_limit, body_y + 18.0)), &body_txt, body_size, body_col, Align2::LEFT_CENTER);
    }

    if show_actions {
        let p2 = ui.painter().with_clip_rect(clip);
        p2.rect_filled(ar, 2.0, t.bg_app);
        p2.rect_stroke(ar.shrink(0.5), 2.0, Stroke::new(1.0, t.line2));
        for i in 0..3 {
            let br = Rect::from_min_size(Pos2::new(ar.left() + 2.0 + i as f32 * 23.0, ar.top() + 2.0), Vec2::splat(22.0));
            let bresp = ui.interact(br, ui.id().with(("avg-blk-act", cm.line, i)), Sense::click());
            let p3 = ui.painter().with_clip_rect(clip);
            if bresp.hovered() {
                p3.rect_filled(br, 2.0, t.accent_soft);
            }
            let icon = match i { 0 => "arrow-up", 1 => "arrow-down", _ => "more" };
            svgicon::draw(&p3, Rect::from_center_size(br.center(), Vec2::splat(12.0)), icon, if bresp.hovered() { t.accent_ink } else { t.fg2 }, 1.85);
            if bresp.clicked() {
                match i {
                    0 => {
                        if bi > 0 && avg_insert::move_block_lines(st, cm.line, block_lines[bi - 1]).is_some() {
                            super::avg_panels::sync_blk_to_line(es, &RglDoc::parse(&st.rgl), block_lines[bi - 1]);
                            es.avg_blk = Some(bi - 1);
                        }
                    }
                    1 => {
                        if bi + 1 < block_lines.len() && avg_insert::move_block_lines(st, cm.line, block_lines[bi + 1]).is_some() {
                            super::avg_panels::sync_blk_to_line(es, &RglDoc::parse(&st.rgl), block_lines[bi + 1]);
                            es.avg_blk = Some(bi + 1);
                        }
                    }
                    _ => {
                        es.avg_blk = Some(bi);
                        st.selection_line = cm.line.saturating_sub(1);
                        crate::pro::pro_quick::open_context_menu(ui.ctx(), crate::pro::pro_quick::MODE_AVG, cm.line, r, Pos2::new(ar.left(), ar.bottom() + 2.0));
                    }
                }
            }
        }
    }
    if !editing_this && !editing_now {
        if body_resp.clicked() {
            es.avg_blk = Some(bi);
            st.select_line(cm.line.saturating_sub(1));
        }
        if body_resp.secondary_clicked() {
            es.avg_blk = Some(bi);
            st.selection_line = cm.line.saturating_sub(1);
            let pp = body_resp.interact_pointer_pos().unwrap_or_else(|| r.center());
            crate::pro::pro_quick::open_context_menu(ui.ctx(), crate::pro::pro_quick::MODE_AVG, cm.line, r, pp);
        }
        if body_resp.double_clicked() && !crate::pro::pro_quick::is_open(ui.ctx()) {
            // 对应 Web avg-bind dblclick：双击对白/旁白正文进入内联改台词；演出卡进入全屏试播/演出台
            let pt = body_resp.interact_pointer_pos().unwrap_or_else(|| r.center());
            let in_body = is_dlg && pt.x >= content_x - 6.0 && pt.y >= body_y - 4.0;
            es.avg_blk = Some(bi);
            st.selection_line = cm.line.saturating_sub(1);
            if in_body {
                crate::pro::pro_quick::start_inline_edit(ui.ctx(), st, crate::pro::pro_quick::MODE_AVG, cm.line);
            } else if cm.raw.trim_start().starts_with("<compose>") {
                st.switch_mode(mw_ui_core::state::Mode::Composer);
                es.composer_tab = 3;
                st.selection_line = cm.line.saturating_sub(1);
            } else if cm.kind == CardKind::Perf {
                st.focus_preview = true;
            }
        }
    }
}

/// 源码视图（与 Web `.avg-blk-text` 同构）：行号 + 类型徽标 + `showzh::show_line` 输入框，失焦/回车写回。
#[allow(clippy::too_many_arguments)]
pub fn draw_source_list(
    ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut AvgLocal,
    list: Rect, clip_list: Rect, blocks: &[RglBlock], blk_idx: usize,
) {
    let row_step = 36.0;
    let content_h = blocks.len() as f32 * row_step + 24.0;
    let max_scroll = (content_h - list.height()).max(0.0);
    if ui.rect_contains_pointer(list) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy != 0.0 {
            es.avg_scroll = (es.avg_scroll - dy).clamp(0.0, max_scroll);
        }
    }
    if let Some(target) = ui.ctx().data_mut(|d| d.remove_temp::<usize>(egui::Id::new("mw-avg-reveal-line"))) {
        if let Some(bi) = blocks.iter().position(|b| b.line == target) {
            es.avg_scroll = (bi as f32 * row_step + 12.0 - list.height() * 0.35).clamp(0.0, max_scroll);
        }
    }
    es.avg_scroll = es.avg_scroll.clamp(0.0, max_scroll);
    let rev = st.text_revision;
    let mut y = list.top() + 12.0 - es.avg_scroll;
    let mut commit_line: Option<usize> = None;
    let mut clicked_line: Option<usize> = None;
    for (bi, b) in blocks.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(list.left() + 12.0, y), Vec2::new((list.width() - 24.0).min(724.0), 32.0));
        y += row_step;
        if r.bottom() < list.top() || r.top() > list.bottom() {
            continue;
        }

        let row_click = ui.interact(r, ui.id().with(("avg-src-row", b.line)), Sense::click());
        if row_click.clicked() {
            clicked_line = Some(b.line);
        }
        if row_click.double_clicked() {
            if let Some(s) = st.stmt_of_line(b.line) {
                st.playhead_frame = s.start;
            }
        }
        let selected = bi == blk_idx;
        let located = local.locate_line == b.line;
        let p = ui.painter().with_clip_rect(clip_list);
        let bg = if selected { t.accent_soft } else { t.bg_app };
        p.rect_filled(r, 3.0, if located && !selected { t.accent_soft } else { bg });
        p.rect_stroke(r.shrink(0.5), 3.0, Stroke::new(if located { 1.5 } else { 1.0 }, if selected || located { t.accent } else { t.line1 }));
        if selected {
            p.rect_filled(Rect::from_min_size(r.min, Vec2::new(2.5, r.height())), 0.0, t.accent);
        }
        if located && !selected {
            p.rect_filled(Rect::from_min_size(r.min, Vec2::new(2.5, r.height())), 0.0, t.accent);
        }
        // 行号
        let ln_r = Rect::from_min_size(Pos2::new(r.left() + 6.0, r.top() + 5.0), Vec2::new(34.0, 22.0));
        let ln_resp = ui.interact(ln_r, ui.id().with(("avg-ln", b.line)), Sense::click());
        widgets::draw_text(ui, clip_list, ln_r, &b.line.to_string(), 11.0, if selected { t.accent_ink } else { t.fg3 }, Align2::RIGHT_CENTER);
        if ln_resp.clicked() {
            clicked_line = Some(b.line);
        }
        // 类型徽标
        let cm = card_of(st, b);
        let lbl = cm.kind_label;
        let kw = widgets::bold_width(ui, lbl, 11.0) + 10.0;
        let kr = Rect::from_min_size(Pos2::new(r.left() + 48.0, r.top() + 7.0), Vec2::new(kw, 18.0));
        pill(ui, clip_list, t.accent_soft, kr, lbl, 11.0, t.accent_ink, true);
        // 输入框（显示中文指令 showzh::show_line(raw)，失焦/回车写回）
        let input_r = Rect::from_min_size(Pos2::new(kr.right() + 8.0, r.top() + 2.0), Vec2::new(r.right() - kr.right() - 12.0, 28.0));
        let raw_now = st.line_text(b.line).to_string();
        let buf = avg_state::src_buf(local, b.line, &raw_now, rev);
        let hint = raw_now.clone();
        let resp = widgets::text_input(ui, t, input_r, ("avg-src-input", b.line), buf, &hint);
        if resp.changed() {
            if let Some(e) = local.src_edits.iter_mut().find(|e| e.line == b.line) {
                e.dirty = true;
            }
        }
        let entered = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if (resp.lost_focus() && !entered) || entered || (resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Tab))) {
            commit_line = Some(b.line);
        }

    }
    if let Some(line) = clicked_line {
        es.avg_blk = blocks.iter().position(|b| b.line == line).or(Some(blk_idx));
        st.selection_line = line - 1;
    }
    if let Some(line) = commit_line {
        avg_state::commit_source_line(local, st, line);
    }
    if blocks.is_empty() {
        widgets::draw_text(ui, clip_list, Rect::from_min_size(Pos2::new(list.left() + 20.0, list.top() + 20.0), Vec2::new(400.0, 24.0)), "当前片段没有源码行。", 12.0, t.fg3, Align2::LEFT_CENTER);
    }
}
