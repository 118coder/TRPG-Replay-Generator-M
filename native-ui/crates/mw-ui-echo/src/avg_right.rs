//! AVG 右栏：预览（`#avgPreview`）与检查器（`#avgInspector`）。

#[path = "avg_ext.rs"]
pub(crate) mod avg_ext;

use super::avg_insert;
use super::avg_panels::{bold, pill, rgb, small_btn};
use super::avg_state::{self, AvgLocal};
use crate::stage_view::{self, StageOpts};
use crate::svgicon;
use crate::uistate::EchoUi;
use crate::widgets;
use egui::{Align2, Color32, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::cardmodel::{self, CardKind, CardModel};
use mw_ui_core::showzh;
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;

#[allow(clippy::too_many_arguments)]
pub fn draw_right(
    ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut AvgLocal,
    area: Rect, rx0: f32, rw: f32, sel_cm: Option<CardModel>, sel_lines: &[usize], range: Option<(u32, u32)>,
) {
    let ly = area.top();
    let clip = ui.clip_rect();
    ui.painter().with_clip_rect(clip).rect_filled(Rect::from_min_size(Pos2::new(rx0, ly), Vec2::new(rw, area.height())), 0.0, t.bg_app);
    widgets::vline(ui, clip, rx0 - 0.5, ly, ly + area.height(), t.line1);

    // ---------- 预览头（28px） ----------
    bold(ui, clip, Rect::from_min_size(Pos2::new(rx0 + 10.0, ly), Vec2::new(60.0, 28.0)), "预览", 12.0, t.fg1, Align2::LEFT_CENTER);
    let tr = Rect::from_min_size(Pos2::new((rx0 + rw - 236.0).max(rx0 + 40.0), ly + 2.0), Vec2::new(62.0, 24.0));
    let tr_resp = ui.interact(tr, ui.id().with("avg-trace"), Sense::click());
    ui.painter().rect_filled(tr, 2.0, t.accent_soft);
    ui.painter().rect_stroke(tr.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
    bold(ui, clip, tr, "画面反查", 11.0, t.accent_ink, Align2::CENTER_CENTER);
    if tr_resp.clicked() {
        if let Some((seg_line, seg_label)) = st.seg_at(st.playhead_frame).map(|s| (s.line, s.label.clone())) {
            st.toast(ToastLevel::Info, &format!("当前预览画面来自第 {} 行（{}）", seg_line, seg_label));
            if let Some(pos) = sel_lines.iter().position(|&l| l == seg_line) {
                es.avg_blk = Some(pos);
            }
        }
    }
    let mut ext: avg_ext::AvgExtLocal = widgets::load_state(ui, "avg_ext_local", avg_ext::AvgExtLocal::default);
    avg_ext::handle_input(ui, st, es, local, &mut ext, range);
    avg_ext::tick_loop_preview(st, local, &mut ext, range);
    // 预览头右侧：循环试播按钮 + 调试控制台按钮 + 状态
    let loop_r = Rect::from_min_size(Pos2::new(rx0 + rw - 162.0, ly + 2.0), Vec2::new(50.0, 24.0));
    if small_btn(ui, t, "avg-loop-btn", loop_r, if ext.loop_play { "循环:开" } else { "循环:关" }, 11.0, ext.loop_play).clicked() {
        avg_ext::toggle_loop_play(st, local, &mut ext, range);
    }
    let dbg_r = Rect::from_min_size(Pos2::new(rx0 + rw - 106.0, ly + 2.0), Vec2::new(50.0, 24.0));
    if small_btn(ui, t, "avg-dbg-btn", dbg_r, "调试台", 11.0, ext.debug_open).clicked() {
        ext.debug_open = !ext.debug_open;
    }
    let status = if ext.loop_play && st.playing { "循环试播中" } else if local.preview_playing && st.playing { "试播中" } else { "预览就绪" };
    widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(rx0 + rw - 56.0, ly), Pos2::new(rx0 + rw - 2.0, ly + 28.0)), status, 10.0, t.fg3, Align2::RIGHT_CENTER);

    // ---------- 预览舞台（424×236） ----------
    let stage = Rect::from_min_size(Pos2::new(rx0 + 10.0, ly + 34.0), Vec2::new(424.0, 236.0));
    ui.painter().with_clip_rect(clip).rect_filled(stage, 1.0, Color32::from_rgb(0x33, 0x33, 0x33));
    let inner = stage.shrink(1.0);
    ui.painter().with_clip_rect(clip).rect_filled(inner, 0.0, Color32::BLACK);
    // Web AVG 预览舞台常显当前播放头/试播画面（不再仅在试播时才绘制）
    let shown_frame = if local.preview_playing || local.preview_engaged { st.playhead_frame } else { st.playhead_frame };
    stage_view::draw_stage(ui, inner, st, StageOpts { grid: false, safe: false, coords: false, show_subtitle_fallback: local.preview_playing || local.preview_engaged });
    let _ = shown_frame;

    // ---------- 播放条（36px） ----------
    let play_c = Pos2::new(rx0 + 24.0, ly + 294.0);
    let pr = Rect::from_center_size(play_c, Vec2::splat(24.0));
    let presp = ui.interact(pr, ui.id().with("avg-prev-play"), Sense::click());
    {
        let p = ui.painter().with_clip_rect(clip);
        p.circle_filled(play_c, 11.5, if presp.hovered() { t.hover } else { t.bg_sunken });
        p.circle_stroke(play_c, 11.5, Stroke::new(1.0, t.line2));
        let icon = if local.preview_playing && st.playing { "pause" } else { "play" };
        svgicon::draw(&p, Rect::from_center_size(play_c + Vec2::new(0.8, 0.0), Vec2::splat(14.0)), icon, t.fg1, 1.85);
    }
    if presp.clicked() {
        avg_state::toggle_preview(local, st, range);
    }
    // 进度条与 seek
    let seek = Rect::from_min_size(Pos2::new(rx0 + 44.0, ly + 285.0), Vec2::new(258.0, 18.0));
    let (from_f, span) = match range {
        Some((f, t2)) if t2 > f => (f as f32, (t2 - f) as f32),
        _ => (0.0, 1.0),
    };
    let cur_f = if local.preview_engaged || st.playing {
        (st.playhead_frame as f32 - from_f).clamp(0.0, (span - 1.0).max(0.0))
    } else {
        0.0
    };
    let frac = (cur_f / (span - 1.0).max(1.0)).clamp(0.0, 1.0);
    let sresp = ui.interact(seek, ui.id().with("avg-prev-seek"), Sense::click_and_drag());
    if sresp.clicked() || sresp.dragged() {
        if let Some(pos) = sresp.interact_pointer_pos() {
            let f2 = ((pos.x - seek.left()) / seek.width()).clamp(0.0, 1.0);
            let target = from_f + (f2 * (span - 1.0).max(0.0)).round();
            st.playhead_frame = (target as u32).min(st.duration_frames().saturating_sub(1));
            local.preview_engaged = true;
        }
    }
    {
        let p = ui.painter().with_clip_rect(clip);
        let track = Rect::from_center_size(seek.center(), Vec2::new(seek.width(), 4.0));
        p.rect_filled(track, 2.0, rgb(0xbfc6cd));
        if frac > 0.0 {
            p.rect_filled(Rect::from_min_max(track.min, Pos2::new(track.left() + track.width() * frac, track.bottom())), 2.0, t.accent);
        }
        let thumb = Pos2::new(track.left() + track.width() * frac, seek.center().y);
        p.circle_filled(thumb, 6.0, if local.preview_playing && st.playing { t.accent_ink } else { t.accent });
        p.circle_filled(thumb, 3.0, Color32::WHITE);
    }
    let fps = st.fps();
    let shown_frame = if local.preview_engaged || st.playing { st.playhead_frame as f64 } else { 0.0 };
    let clock_txt = format!("{} / {}", cardmodel::fmt_time(shown_frame, fps), avg_state::preview_end_clock(st, range));
    widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(rx0 + 302.0, ly + 286.0), Pos2::new(rx0 + rw - 10.0, ly + 302.0)), &clock_txt, 11.0, t.fg2, Align2::RIGHT_CENTER);

    // ---------- 字幕行（29px） ----------
    let sub = Rect::from_min_size(Pos2::new(rx0, ly + 312.0), Vec2::new(rw, 29.0));
    widgets::hline(ui, clip, sub.bottom() - 0.5, sub.left(), sub.right(), t.line1);
    if let Some(cm) = &sel_cm {
        bold(ui, clip, Rect::from_min_size(Pos2::new(sub.left() + 10.0, sub.top()), Vec2::new(40.0, 22.0)), cm.kind_label, 13.0, t.fg1, Align2::LEFT_CENTER);
        // Web previewLineText：非对白且原始以 < 开头 → showzh::show_line；否则 b.text 或 b.raw
        let text = preview_line_text(cm);
        let sub_text = if cm.kind == CardKind::Note {
            // Web：b.text 是 `s 第一幕…`，但截图显示 `s 第一幕 · 雪夜来访`（去掉 # 后保留 raw 其余）
            let raw_t = cm.raw.trim();
            raw_t.strip_prefix('#').map(|s| s.trim_start()).unwrap_or(raw_t).to_string()
        } else {
            text
        };
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(sub.left() + 42.0, sub.top()), Pos2::new(rx0 + rw - 170.0, sub.top() + 22.0)), &sub_text, 12.0, t.fg3, Align2::LEFT_CENTER);
        let pill_s = cardmodel::fmt_time(st.playhead_frame as f64, fps);
        let pr = Rect::from_min_size(Pos2::new(rx0 + rw - 120.0, sub.top() + 3.0), Vec2::new(64.0, 18.0));
        pill(ui, clip, t.bg_sunken, pr, &pill_s, 11.0, t.fg2, false);
    }
    let fr = Rect::from_min_size(Pos2::new(rx0 + rw - 50.0, ly + 312.0), Vec2::new(40.0, 24.0));
    if small_btn(ui, t, "avg-fullscreen", fr, "全屏", 11.0, false).clicked() {
        st.focus_preview = !st.focus_preview;
    }
    draw_inspector(ui, st, t, es, local, rx0, ly, rw, sel_cm.as_ref(), sel_lines);
    if ext.view_idx == 2 {
        let list_r = avg_ext::center_list_rect(area, rx0);
        avg_ext::draw_json_view(ui, st, t, list_r, "", sel_lines);
    }
    if ext.debug_open {
        let dbg_r = Rect::from_min_size(Pos2::new(area.left() + 6.0, area.bottom() - 340.0), Vec2::new(224.0, 248.0));
        let ui_layer = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, ui.id().with("avg-dbg-layer")));
        let _ = ui_layer;
        let mut sub_ui = ui.child_ui(dbg_r, egui::Layout::default(), None);
        sub_ui.set_clip_rect(dbg_r);
        avg_ext::draw_debug_console(&mut sub_ui, st, t, dbg_r, &mut ext, "", sel_lines.len());
    }
    widgets::save_state(ui, "avg_ext_local", ext);
}

fn preview_line_text(cm: &CardModel) -> String {
    let raw_t = cm.raw.trim_start();
    if raw_t.starts_with('<') {
        showzh::show_line(&cm.raw)
    } else if !cm.text.is_empty() {
        cm.text.clone()
    } else {
        cm.raw.clone()
    }
}

fn draw_inspector(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut AvgLocal, rx0: f32, ly: f32, rw: f32, sel: Option<&CardModel>, sel_lines: &[usize]) {
    let outer_clip = ui.clip_rect();
    let iy = ly + 342.0;
    let ix = rx0 + 12.0;
    let iw = (rw - 24.0).max(80.0);
    bold(ui, outer_clip, Rect::from_min_size(Pos2::new(ix + 10.0, iy), Vec2::new(60.0, 28.0)), "检查器", 12.0, t.fg1, Align2::LEFT_CENTER);
    let badge = if sel.is_some() { "1 选中" } else { "未选中" };
    let bw = widgets::text_width(ui, badge, 11.0) + 12.0;
    pill(ui, outer_clip, t.bg_sunken, Rect::from_min_size(Pos2::new(ix + iw - 6.0 - bw, iy + 5.0), Vec2::new(bw, 18.0)), badge, 11.0, t.fg3, false);
    let Some(cm) = sel else {
        widgets::draw_text(ui, outer_clip, Rect::from_min_size(Pos2::new(ix + 10.0, iy + 56.0), Vec2::new(300.0, 22.0)), "未选择卡片 · 点击上方卡片查看和修改指令", 12.0, t.fg3, Align2::LEFT_CENTER);
        return;
    };
    // v0.2.1：检查器滚动位置跨重绘、切换检查对象与切模式都保持（不重置回顶部）
    let body_top = iy + 30.0;
    let body_bottom = (outer_clip.bottom() - 4.0).max(body_top + 24.0);
    let view = Rect::from_min_max(Pos2::new(rx0, body_top), Pos2::new(rx0 + rw, body_bottom));
    let content_h = 253.0_f32;
    let max_s = (content_h - view.height()).max(0.0);
    if ui.rect_contains_pointer(view) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.01 {
            local.insp_scroll = (local.insp_scroll - dy).clamp(0.0, max_s);
            ui.ctx().request_repaint();
        }
    }
    local.insp_scroll = local.insp_scroll.clamp(0.0, max_s);
    if max_s > 1.0 {
        let bh = (view.height() * view.height() / content_h).max(20.0);
        let by = view.top() + (view.height() - bh) * (local.insp_scroll / max_s);
        ui.painter().with_clip_rect(outer_clip).rect_filled(
            Rect::from_min_size(Pos2::new(view.right() - 4.0, by), Vec2::new(3.0, bh)), 2.0, t.line2);
    }
    let iy_eff = iy - local.insp_scroll;
    let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(view).layout(egui::Layout::top_down(egui::Align::Min)));
    body_ui.set_clip_rect(view);
    let ui = &mut body_ui;
    let clip = view;
    // 检查器「指令」行与 Web 完全一致（label「指令」+ textarea 348×66）
    let ta = Rect::from_min_size(Pos2::new(ix + 72.0, iy_eff + 34.0), Vec2::new((iw - 72.0).max(40.0), 66.0));
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(ix, iy_eff + 58.0), Vec2::new(70.0, 16.0)), "指令", 11.0, t.fg3, Align2::LEFT_CENTER);
    let raw_now = st.line_text(cm.line).to_string();
    // 若该行的外部 raw 变了（且当前没正在编辑），刷新缓冲为最新中文显示值
    if local.insp_buf_line != cm.line || (!local.insp_dirty && local.insp_line_snapshot != raw_now) {
        local.insp_buf_line = cm.line;
        local.insp_buf = showzh::show_line(&raw_now);
        local.insp_line_snapshot = raw_now.clone();
        local.insp_dirty = false;
        local.insp_buf_rev = st.text_revision;
    }
    ui.painter().with_clip_rect(clip).rect_filled(ta, 2.0, t.bg_app);
    ui.painter().with_clip_rect(clip).rect_stroke(ta.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
    let inner = ta.shrink2(Vec2::new(4.0, 2.0));
    let mut buf = local.insp_buf.clone();
    let resp = widgets::hosted(ui, inner, |ui2| {
        ui2.add(egui::TextEdit::singleline(&mut buf).id(egui::Id::new("avg-insp-edit")).frame(false).font(widgets::font(12.0)).text_color(t.fg1).desired_width(inner.width()))
    });
    local.insp_buf = buf;
    if resp.has_focus() {
        ui.painter().with_clip_rect(clip).rect_stroke(ta.shrink(0.5), 2.0, Stroke::new(1.0, t.accent));
    }
    if resp.changed() {
        local.insp_dirty = true;
    }
    if local.insp_dirty && resp.lost_focus() {
        avg_state::commit_insp(local, st, cm.line);
    }
    draw_insp_buttons(ui, st, t, es, local, ix, iy_eff + 109.0, cm.line, sel_lines);
    crate::avg_station_drag::draw_station_panel(ui, t, st, ix, iy_eff + 141.0, iw, cm.line);
}

fn draw_insp_buttons(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut AvgLocal, ix: f32, y: f32, line: usize, sel_lines: &[usize]) {
    let ops = ["复制属性", "粘贴属性", "创建副本"];
    for (i, label) in ops.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(ix + i as f32 * 68.0, y), Vec2::new(62.0, 24.0));
        if small_btn(ui, t, ("avg-op", i), r, label, 11.0, false).clicked() {
            match i {
                0 => { avg_state::copy_props(local, es, st, line); }
                1 => {
                    if avg_state::paste_props(es, st, line) {
                        local.insp_dirty = false;
                        local.insp_line_snapshot.clear();
                    }
                }
                _ => {
                    if avg_state::duplicate_line(es, st, line, sel_lines).is_some() {
                        local.insp_dirty = false;
                    }
                }
            }
        }
    }
}
