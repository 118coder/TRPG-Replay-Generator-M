//! 专业模式时间轴（`#timelineWrap`）：editSourceBar + tl-head + tl-map + 工具轨/轨道头/标尺/片段/播放头。

#[path = "pro_tl_extra.rs"]
pub mod pro_tl_extra;

use super::{c, ghost_btn, icon_btn_id, sub, Pal, ProLocal};
use crate::{svgicon, widgets};
use mw_ui_core::cardmodel;
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::cardmodel::CardKind;
use mw_ui_core::state::{AppState, TlTool, ToastLevel};
use mw_ui_core::tokens::Tokens;


#[derive(Clone, Debug)]
enum TlDragKind { Move, TrimL, TrimR, Seek, LaneSeek }

#[derive(Clone, Debug)]
struct TlDragState {
    kind: TlDragKind,
    line: usize,
    track: i32,
    start_mouse_x: f32,
    start_mouse_y: f32,
    orig_start: u32,
    orig_frames: u32,
    moved: bool,
    free_mode: bool,
    session_rows: Vec<(usize, u32, u32, i32, bool, bool)>, // (line, start, frames, track, advances, is_main_adv)
}

fn get_tl_drag(ctx: &egui::Context) -> Option<TlDragState> {
    ctx.data(|d| d.get_temp(egui::Id::new("mw-pro-tl-drag")))
}
fn set_tl_drag(ctx: &egui::Context, v: Option<TlDragState>) {
    if let Some(v) = v { ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-pro-tl-drag"), v)); }
    else { ctx.data_mut(|d| d.remove::<TlDragState>(egui::Id::new("mw-pro-tl-drag"))); }
}
fn get_tl_track_vscroll(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp(egui::Id::new("mw-pro-tl-vscroll"))).unwrap_or(0.0)
}
fn set_tl_track_vscroll(ctx: &egui::Context, v: f32) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-pro-tl-vscroll"), v));
}

/// 计算片段当前放置轨道（lane oy / lh 相对 lanes 顶部的偏移）：主轨 line 片段统一放在主轨 row0，
/// 并行轨按 st.track 放在 track1/track2，非推进的演出特效放在下面演出轨，逻辑清晰不再把 bgm/音效混到主轨。
fn clip_row_for(st: &AppState, line: usize, kind: CardKind, track: i32) -> (f32, f32) {
    if track <= 0 {
        // 主轨：对白/旁白/背景放在主轨；持续型演出（如下雪等 persist）不抢主轨，放到轨道 1
        if matches!(kind, CardKind::Perf | CardKind::Extend) {
            let raw = st.line_text(line);
            if raw.starts_with("<fx:") && !raw.contains("time=") {
                return (72.0, 25.0);
            }
        }
        (36.0, 31.0)
    } else if track == 1 {
        (72.0, 25.0)
    } else if track == 2 {
        (102.0, 25.0)
    } else if track == 3 {
        (132.0, 25.0)
    } else {
        (162.0, 25.0)
    }
}

/// 轨道行纵坐标 oy → 轨道头 tid（与 lane_rows 的 i+1 对齐；主轨为 0）。
fn lane_id_for_oy(oy: f32) -> i32 {
    if oy < 68.0 { 0 } else if oy < 100.0 { 1 } else if oy < 130.0 { 2 } else if oy < 160.0 { 3 } else { 4 }
}

pub fn draw_timeline(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, rect: Rect, pal: &Pal, local: &mut ProLocal) {
    let _ = t;
    let clip = rect.intersect(ui.clip_rect());
    let w = rect.width();
    widgets::panel(ui, rect, pal.surface, 2.0, Some(pal.line));

    // 1) #editSourceBar 34px
    let esb = sub(rect, 0.0, 0.0, w, 34.0);
    let sw = sub(esb, 8.0, 3.0, 116.0, 29.0);
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(sw, 8.0, pal.head);
    p.rect_stroke(sw.shrink(0.5), 8.0, Stroke::new(1.0, pal.line));
    for (i, lbl) in ["剧本", "自由编排"].iter().enumerate() {
        let br = if i == 0 { sub(sw, 3.0, 2.0, 42.0, 23.0) } else { sub(sw, 47.0, 2.0, 66.0, 23.0) };
        let act = local.edit_source == i as u8;
        p.rect_filled(br, 5.0, if act { pal.accent2 } else { Color32::TRANSPARENT });
        widgets::draw_text(ui, clip, br, lbl, 12.0, if act { pal.white } else { pal.fg2 }, Align2::CENTER_CENTER);
        if ui.interact(br, ui.id().with(("edit-src", i)), Sense::click()).clicked() {
            local.edit_source = i as u8;
            if i == 1 {
                st.toast(ToastLevel::Info, "自由编排已开启：上下拖动片段可换轨（写入 <at>:track=N，Ctrl+Z 可撤销）");
            }
        }
    }
    widgets::draw_text(ui, clip, sub(esb, 130.0, 0.0, w - 290.0, 34.0), "建立自由编排后，剧本与时间轴可分别修改", 11.0, pal.fg3, Align2::LEFT_CENTER);
    let mt_r = sub(esb, w - 70.0, 6.0, 62.0, 23.0);
    let tpl_r = sub(mt_r, -68.0, 0.0, 62.0, 23.0);
    if ghost_btn(ui, "tl-tpl", tpl_r, "演出模板", pal, "演出模板库") {
        pro_tl_extra::open_template_panel(ui);
    }
    if ghost_btn(ui, "tl-multi", mt_r, "多人互动", pal, "多人互动时间轴") {
        pro_tl_extra::open_multi_panel(ui);
    }

    // Alt+G：定位轨道（对应 Web quick-jump 快捷键）
    if !ui.ctx().wants_keyboard_input() && ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::G)) {
        pro_tl_extra::open_qj_panel(ui);
    }
    // 时间轴聚焦态快捷键（输入框未聚焦时）
    if !ui.ctx().wants_keyboard_input() && local.sel_clip_line > 0 {
        if ui.input(|i| i.key_pressed(egui::Key::Delete)) {
            let ln = local.sel_clip_line;
            st.patch_overrides_and_recompile("还原片段位置与时长", |ov| {
                if let Some(m) = ov.get_mut("lines").and_then(|l| l.as_object_mut()) {
                    if let Some(e) = m.get_mut(&ln.to_string()).and_then(|v| v.as_object_mut()) {
                        e.remove("editStart");
                        e.remove("duration");
                    }
                }
            });
            st.toast(ToastLevel::Info, &format!("已还原第 {} 句在时间轴上的位置与时长", ln));
        }
    }

    draw_tl_head(ui, st, t, sub(rect, 0.0, 34.0, w, 30.0), pal, local);
    draw_tl_map(ui, st, es, sub(rect, 0.0, 65.0, w, 26.0), pal, local);
    draw_tl_body(ui, st, sub(rect, 0.0, 91.0, w, (rect.height() - 91.0).max(20.0)), pal, es, local);
    pro_tl_extra::draw_panels(ui, st, t, es, pal, local);
}

fn select_box(ui: &mut Ui, rect: Rect, label: &str, pal: &Pal, filled: bool) -> bool {
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    p.rect_filled(rect, 2.0, if filled { pal.head } else { pal.white });
    p.rect_stroke(rect.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
    widgets::draw_text_fit(ui, rect, sub(rect, 6.0, 0.0, rect.width() - 22.0, rect.height()), label, 11.0, pal.fg2, Align2::LEFT_CENTER);
    svgicon::draw(&p, sub(rect, rect.width() - 16.0, (rect.height() - 11.0) * 0.5, 11.0, 11.0), "chevron-down", pal.fg2, 1.85);
    let r = ui.interact(rect, ui.id().with(("selbox", rect.left() as i32, rect.top() as i32)), Sense::click());
    r.clicked()
}

fn draw_tl_head(ui: &mut Ui, st: &mut AppState, t: &Tokens, hd: Rect, pal: &Pal, local: &mut ProLocal) {
    let clip = hd.intersect(ui.clip_rect());
    let p = ui.painter().with_clip_rect(clip);
    let ty = hd.top() + 2.0; // 23px 按钮的 y 起点（679+2=681，tl-head 高 30）
    svgicon::draw(&p, sub(hd, 8.0, 8.0, 14.0, 14.0), "film", pal.fg1, 1.85);
    widgets::draw_bold(ui, clip, sub(hd, 26.0, 0.0, 38.0, 30.0), "时间轴", 12.0, pal.fg1, Align2::LEFT_CENTER);

    // 普通 / 全轨道 seg 108×26 at x=68
    let seg = sub(hd, 68.0, 1.0, 108.0, 26.0);
    p.rect_filled(seg, 2.0, pal.head);
    let b1 = sub(seg, 3.0, 3.0, 44.0, 20.0);
    let b2 = sub(seg, 49.0, 3.0, 56.0, 20.0);
    p.rect_filled(b1, 0.0, if !local.tl_mode_all { pal.accent } else { Color32::TRANSPARENT });
    p.rect_filled(b2, 0.0, if local.tl_mode_all { pal.accent } else { Color32::TRANSPARENT });
    widgets::draw_text(ui, clip, b1, "普通", 12.0, if !local.tl_mode_all { pal.white } else { pal.fg2 }, Align2::CENTER_CENTER);
    widgets::draw_text(ui, clip, b2, "全轨道", 12.0, if local.tl_mode_all { pal.white } else { pal.fg2 }, Align2::CENTER_CENTER);
    if ui.interact(b1, ui.id().with("tlm-0"), Sense::click()).clicked() { local.tl_mode_all = false; }
    if ui.interact(b2, ui.id().with("tlm-1"), Sense::click()).clicked() { local.tl_mode_all = true; }

    if ghost_btn(ui, "tl-seq", sub(hd, 180.0, ty - hd.top(), 62.0, 23.0), "总剪辑台", pal, "总剪辑台：编辑序列头与作品轨道") {
        pro_tl_extra::open_sequence_panel(ui);
    }
    let filters = ["全部轨道", "台词轨道", "演出轨道", "场景轨道"];
    if select_box(ui, sub(hd, 246.0, ty - hd.top(), 93.0, 23.0), filters[local.tl_filter_idx % 4], pal, true) {
        local.tl_filter_idx = (local.tl_filter_idx + 1) % 4;
    }
    let layers = ["全部图层", "背景图层", "立绘图层", "特效图层"];
    if select_box(ui, sub(hd, 343.0, ty - hd.top(), 93.0, 23.0), layers[local.tl_layer_idx % 4], pal, true) {
        local.tl_layer_idx = (local.tl_layer_idx + 1) % 4;
    }
    if ghost_btn(ui, "tl-mark", sub(hd, 440.0, ty - hd.top(), 40.0, 23.0), "打标", pal, "在播放头打标记 (M)") {
        if !local.marks.contains(&st.playhead_frame) { local.marks.push(st.playhead_frame); local.marks.sort(); }
        st.toast(ToastLevel::Success, &format!("已打标：第 {} 帧", st.playhead_frame));
    }

    // 右侧固定组（从右往左对齐，与 Web 逐像素一致）
    let rx = hd.width(); // 右边界
    let fit_r = sub(hd, rx - 48.0, ty - hd.top(), 40.0, 23.0);
    let zin_r = sub(fit_r, -28.0, -1.0, 26.0, 26.0);
    let zout_r = sub(fit_r, -172.0, -1.0, 26.0, 26.0);
    let zsl_r = sub(zout_r, 32.0, 3.0, 72.0, 20.0);
    let zval_x = zsl_r.right() + 2.0;

    let focus_r = sub(hd, rx - 363.0, ty - hd.top(), 40.0, 23.0);
    let inp_x = hd.left() + 484.0;
    let inp_w = (focus_r.left() - 4.0 - (hd.left() + 484.0)).max(60.0);
    let inp_r = Rect::from_min_size(Pos2::new(inp_x, hd.top() + 2.0), Vec2::new(inp_w, 25.0));
    let resp_inp = widgets::text_input(ui, t, inp_r, "tl-jump-input", &mut local.tl_jump, "时间 / 行 / 标记 / 搜索");
    if resp_inp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        let q = local.tl_jump.trim().to_string();
        if let Ok(n) = q.parse::<usize>() {
            if n >= 1 && n <= st.line_count() { st.select_line(n - 1); } else { st.playhead_frame = (n as f32 * st.fps() as f32) as u32; }
        } else if let Some(m) = q.strip_prefix('#').and_then(|s| s.parse::<usize>().ok()).and_then(|idx| local.marks.get(idx.saturating_sub(1)).copied()) {
            st.playhead_frame = m;
        } else if let Some(sec) = q.strip_suffix('s').and_then(|s| s.parse::<f32>().ok()) {
            st.playhead_frame = (sec * st.fps() as f32) as u32;
        }
        local.tl_jump.clear();
    }
    if ghost_btn(ui, "tl-focus", focus_r, "选段", pal, "选段播放") {
        local.section_pick = !local.section_pick;
        st.toast(ToastLevel::Info, if local.section_pick { "选段：点击片段加入播放选段" } else { "已退出选段" });
    }

    if icon_btn_id(ui, "tl-snap-pin", sub(hd, rx - 319.0, 1.0, 26.0, 26.0), "pin", pal, st.snap, "吸附开关 (S)") {
        st.snap = !st.snap;
    }
    if icon_btn_id(ui, "tl-voice", sub(hd, rx - 291.0, 1.0, 26.0, 26.0), "audio-lines", pal, false, "语音工作室") {
        pro_tl_extra::open_voice_panel(ui);
    }
    if icon_btn_id(ui, "tl-ripple", sub(hd, rx - 263.0, 1.0, 26.0, 26.0), "arrow-down", pal, st.ripple, "涟漪编辑") {
        st.ripple = !st.ripple;
    }
    p.line_segment([Pos2::new(hd.left() + rx - 229.0, hd.top() + 6.0), Pos2::new(hd.left() + rx - 229.0, hd.top() + 24.0)], Stroke::new(1.0, c(0xbfc6cd)));
    if icon_btn_id(ui, "tl-zout", zout_r, "zoom-out", pal, false, "缩小时间轴") {
        st.zoom_px_per_sec = (st.zoom_px_per_sec / 1.25).clamp(8.0, 220.0);
    }
    if icon_btn_id(ui, "tl-zin", zin_r, "zoom-in", pal, false, "放大时间轴") {
        st.zoom_px_per_sec = (st.zoom_px_per_sec * 1.25).clamp(8.0, 220.0);
    }
    // 缩放滑条
    let track = Rect::from_min_size(Pos2::new(zsl_r.left(), zsl_r.center().y - 2.0), Vec2::new(zsl_r.width(), 4.0));
    let zf = ((st.zoom_px_per_sec - 8.0) / (220.0 - 8.0)).clamp(0.0, 1.0);
    p.rect_filled(track, 2.0, pal.head);
    p.rect_filled(Rect::from_min_max(track.min, Pos2::new(track.left() + track.width() * zf, track.bottom())), 2.0, pal.accent2);
    p.circle_filled(Pos2::new(track.left() + track.width() * zf, zsl_r.center().y), 5.0, pal.accent);
    let zresp = ui.interact(zsl_r, ui.id().with("tl-zoom-slider"), Sense::drag().union(Sense::click()));
    if zresp.dragged() || zresp.clicked() {
        if let Some(pt) = zresp.interact_pointer_pos() {
            st.zoom_px_per_sec = (8.0 + ((pt.x - track.left()) / track.width()).clamp(0.0, 1.0) * 212.0).round();
        }
    }
    widgets::draw_text(ui, clip, sub(hd, zval_x - hd.left(), 8.0, 34.0, 16.0), &format!("{}", st.zoom_px_per_sec.round() as i32), 11.0, pal.fg3, Align2::LEFT_CENTER);
    if ghost_btn(ui, "tl-fit", fit_r, "适应", pal, "适应全片") {
        st.zoom_px_per_sec = rect_h_for_fit(st).clamp(8.0, 220.0);
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mw-tl-fit-scroll"), true));
        local.es_tl_reset = true;
    }
}

fn rect_h_for_fit(st: &AppState) -> f32 {
    let fps = st.fps().max(1.0) as f32;
    (1050.0 * fps / st.duration_frames().max(1) as f32).clamp(8.0, 220.0)
}

fn draw_tl_map(ui: &mut Ui, st: &mut AppState, es: &mut crate::uistate::EchoUi, mp: Rect, pal: &Pal, local: &mut ProLocal) {
    let clip = mp.intersect(ui.clip_rect());
    let w = mp.width();
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(mp, 0.0, pal.head);
    widgets::hline(ui, clip, mp.bottom() - 0.5, mp.left(), mp.right(), pal.line);

    let ch_txt = st.timeline.chapters.get(0).map(|c| c.title.as_str()).unwrap_or("全片导航");
    if select_box(ui, sub(mp, 0.0, 2.0, 126.0, 22.0), &format!("全片导航 · {}", ch_txt.chars().take(5).collect::<String>()), pal, false) {
        if let Some(ch) = st.timeline.chapters.first() {
            st.playhead_frame = ch.start;
        }
    }
    let mk_txt = if local.marks.is_empty() { "标记跳转".to_string() } else { format!("标记跳转 ({})", local.marks.len()) };
    if select_box(ui, sub(mp, 134.0, 2.0, 126.0, 22.0), &mk_txt, pal, false) && !local.marks.is_empty() {
        let next = local.marks.iter().find(|m| **m > st.playhead_frame).copied().unwrap_or(local.marks[0]);
        st.playhead_frame = next;
    }
    // 定位轨道按钮：隐藏轨道数提示（默认 ↓5）
    let hidden_n = (7usize.saturating_sub(st.timeline.max_track.min(7))).max(5);
    let qj_r = sub(mp, 268.0, 2.0, 98.0, 22.0);
    p.rect_filled(qj_r, 2.0, pal.accent_soft);
    p.rect_stroke(qj_r.shrink(0.5), 2.0, Stroke::new(1.0, pal.accent2));
    widgets::draw_text(ui, clip, qj_r, &format!("定位轨道 · ↓{}", hidden_n), 11.0, pal.accent_ink, Align2::CENTER_CENTER);
    if ui.interact(qj_r, ui.id().with("tl-qj"), Sense::click()).clicked() {
        pro_tl_extra::open_qj_panel(ui);
    }

    // 右侧三个按钮：返回视野(56)、点选片段(62)、范围(40)
    let back_r = sub(mp, w - 56.0, 2.0, 56.0, 22.0);
    let sec_r = sub(mp, w - 122.0, 2.0, 62.0, 23.0);
    let rev_r = sub(mp, w - 166.0, 2.0, 40.0, 23.0);
    let ov_left = mp.left() + 371.0;
    let ov_right = rev_r.left() - 8.0;
    if ov_right > ov_left + 40.0 {
        // 总览缩略轨道：灰轨道 + 青色视口胶囊
        let ov_track = Rect::from_min_size(Pos2::new(ov_left, mp.top() + 9.0), Vec2::new(ov_right - ov_left, 8.0));
        p.rect_filled(Rect::from_min_max(Pos2::new(ov_left, ov_track.top() - 3.0), Pos2::new(ov_right, ov_track.bottom() + 3.0)), 2.0, c(0xe3e3e3));
        let total_s = (st.duration_frames() as f32 / st.fps() as f32).max(1.0);
        let vis_w = ((ov_right - ov_left) / (st.zoom_px_per_sec * 1.0)).min(1.0);
        let vis_frac = (mp.width() - 600.0).max(300.0) / (total_s * st.zoom_px_per_sec).max(1.0);
        let _ = vis_w;
        let vf = (vis_frac / (st.zoom_px_per_sec / 64.0)).clamp(0.05, 1.0);
        let vp_w = (ov_track.width() * vf).clamp(16.0, ov_track.width());
        let max_x = (ov_track.width() - vp_w).max(1.0);
        let sx_frac = (es.tl_scroll_s / total_s).clamp(0.0, 1.0);
        let vp_x = ov_track.left() + max_x * sx_frac;
        let vp = Rect::from_min_size(Pos2::new(vp_x, ov_track.top() - 1.0), Vec2::new(vp_w, 10.0));
        p.rect_filled(vp, 999.0, pal.accent2);
        // 播放头位置刻度
        let ph_x = ov_track.left() + ov_track.width() * (st.playhead_frame as f32 / (st.duration_frames() as f32).max(1.0));
        p.line_segment([Pos2::new(ph_x, mp.top() + 4.0), Pos2::new(ph_x, mp.bottom() - 4.0)], Stroke::new(1.5, c(0xff4136)));
        let ovr = ui.interact(Rect::from_min_size(Pos2::new(ov_left, mp.top() + 2.0), Vec2::new(ov_right - ov_left, 22.0)), ui.id().with("tl-overview-drag"), Sense::click().union(Sense::drag()));
        if ovr.dragged() || ovr.clicked() {
            if let Some(pt) = ovr.interact_pointer_pos() {
                let frac = ((pt.x - ov_track.left()) / ov_track.width() - vf * 0.5).clamp(0.0, (1.0 - vf).max(0.0));
                es.tl_scroll_s = frac * total_s;
            }
        }
    }

    if ghost_btn(ui, "tl-review", rev_r, "范围", pal, "显示范围") {
        local.range_only = !local.range_only;
    }
    let sec_fill = local.section_pick;
    if sec_fill {
        p.rect_filled(sec_r, 2.0, pal.accent_soft);
        p.rect_stroke(sec_r.shrink(0.5), 2.0, Stroke::new(1.0, pal.accent));
    }
    if ghost_btn(ui, "tl-section", sec_r, "点选片段", pal, "点选片段") {
        local.section_pick = !local.section_pick;
    }
    let br = ui.interact(back_r, ui.id().with("tl-back"), Sense::click());
    widgets::draw_text(ui, clip, back_r, "返回视野", 11.0, pal.fg3, Align2::CENTER_CENTER);
    if br.clicked() {
        es.tl_scroll_s = (st.playhead_frame as f32 / st.fps() as f32 - 4.0).max(0.0);
        st.zoom_px_per_sec = 64.0;
    }
}

fn draw_tl_body(ui: &mut Ui, st: &mut AppState, body: Rect, pal: &Pal, es: &mut crate::uistate::EchoUi, local: &mut ProLocal) {
    let clip = body.intersect(ui.clip_rect());
    let p = ui.painter().with_clip_rect(clip);
    if local.es_tl_reset {
        es.tl_scroll_s = 0.0;
        local.es_tl_reset = false;
    }
    let rail_w = 30.0;
    let gut_w = 134.0;
    p.rect_filled(sub(body, 0.0, 0.0, rail_w, body.height()), 0.0, pal.head);
    p.rect_filled(sub(body, rail_w, 0.0, gut_w, body.height()), 0.0, pal.surface);
    widgets::vline(ui, clip, body.left() + rail_w - 0.5, body.top(), body.bottom(), pal.line);

    // 工具轨按钮（22×22）
    let tools: [(&str, &str); 8] = [
        ("mouse-pointer", "选择工具 V"), ("scissors", "剃刀裁切工具 C"), ("cut-list", "在播放头裁切"),
        ("list-checks", "多轨全切"), ("magnet", "吸附开关 S"), ("pin", "打标记 M"),
        ("search", "定位轨道"), ("fullscreen", "适应全片"),
    ];
    for (i, (ico, tip)) in tools.iter().enumerate() {
        let r_b = sub(body, 4.0, 3.0 + i as f32 * 23.0, 22.0, 22.0);
        if r_b.top() > body.bottom() - 4.0 { break; }
        let active = match i {
            0 => st.tl_tool == TlTool::Select,
            1 => st.tl_tool == TlTool::Razor,
            4 => st.snap,
            _ => false,
        };
        if icon_btn_id(ui, &format!("tl-rail-{i}"), r_b, ico, pal, active, tip) {
            match i {
                0 => st.tl_tool = TlTool::Select,
                1 => st.tl_tool = TlTool::Razor,
                2 => {
                    if let Some(nl) = pro_tl_extra::split_at_playhead(st) {
                        local.sel_clip_line = nl;
                    }
                }
                3 => {
                    // 多轨全切：在播放头处切开当前片段（多句重叠时优先当前选中句）
                    if let Some(nl) = pro_tl_extra::split_at_playhead(st) {
                        local.sel_clip_line = nl;
                    }
                }
                4 => st.snap = !st.snap,
                5 => { if !local.marks.contains(&st.playhead_frame) { local.marks.push(st.playhead_frame); } },
                6 => { pro_tl_extra::open_qj_panel(ui); },
                _ => { st.zoom_px_per_sec = 64.0; es.tl_scroll_s = 0.0; },
            }
        }
    }

    // 左侧轨道头 gutter（134px）：34px spacer + 轨道标签行
    let gx = body.left() + rail_w;
    let gw = gut_w;
    p.rect_filled(sub(body, rail_w, 0.0, gw, 34.0), 0.0, pal.surface);
    let ch0 = st.timeline.chapters.first().map(|c| c.title.as_str()).unwrap_or("第一幕 · 雪夜来访");
    widgets::draw_text_fit(ui, clip, sub(body, rail_w + 12.0, 14.0, gw - 16.0, 18.0), ch0, 11.0, pal.fg2, Align2::LEFT_CENTER);
    // 轨道 0：剧本组（36px 高）
    let g0 = sub(body, rail_w, 34.0, gw, 36.0);
    p.rect_filled(g0, 0.0, c(0xe9e9e9));
    p.rect_filled(sub(g0, 0.0, 0.0, 3.0, body.height() - 34.0), 0.0, pal.accent2);
    svgicon::draw(&p, sub(g0, 8.0, 12.0, 11.0, 11.0), "chevron-down", pal.fg3, 1.85);
    widgets::draw_text_fit(ui, clip, sub(g0, 32.0, 0.0, gw - 56.0, 36.0), "剧本 · 雪夜旧宅-2", 11.0, pal.fg1, Align2::LEFT_CENTER);
    p.rect_filled(sub(g0, 0.0, 0.0, 3.0, 36.0), 0.0, pal.accent2);
    {
        let mut ex = pro_tl_extra::load_extra(ui);
        let m0 = ex.muted_tracks.contains(&0);
        if icon_btn_id(ui, "trk-mute-main", sub(g0, gw - 24.0, (g0.height() - 18.0) * 0.5, 18.0, 18.0), if m0 { "mute" } else { "volume" }, pal, m0, "静音/取消静音主轨音频") {
            if m0 { ex.muted_tracks.retain(|t| *t != 0); } else { ex.muted_tracks.push(0); }
            pro_tl_extra::save_extra(ui, ex);
        }
    }

    let lane_rows = [(70.0_f32, 30.0_f32, "轨道 1"), (100.0, 30.0, "轨道 2"), (130.0, 32.0, "检定与血量"), (162.0, 28.0, "特殊层")];
    for (i, (oy, lh, name)) in lane_rows.iter().enumerate() {
        let lr = sub(body, rail_w, *oy, gw, *lh);
        if lr.top() > body.bottom() { break; }
        p.rect_filled(lr, 0.0, if i % 2 == 0 { pal.surface } else { pal.surface });
        widgets::hline(ui, clip, lr.bottom() - 0.5, gx, gx + gw, pal.line);
        svgicon::draw(&p, sub(lr, 12.0, (lr.height() - 12.0) * 0.5, 12.0, 12.0), if i == 2 { "heart" } else { "layers" }, pal.fg3, 1.85);
        widgets::draw_text_fit(ui, clip, sub(lr, 32.0, 0.0, gw - 88.0, lr.height()), name, 11.0, pal.fg2, Align2::LEFT_CENTER);
        {
            let mut ex = pro_tl_extra::load_extra(ui);
            let tid = i as i32 + 1;
            let muted = ex.muted_tracks.contains(&tid);
            if icon_btn_id(ui, &format!("trk-mute-{i}"), sub(lr, gw - 67.0, (lr.height() - 18.0) * 0.5, 18.0, 18.0), if muted { "mute" } else { "volume" }, pal, muted, "静音/取消静音该轨音频") {
                if muted { ex.muted_tracks.retain(|x| *x != tid); } else { ex.muted_tracks.push(tid); }
                pro_tl_extra::save_extra(ui, ex);
            }
        }
        let eye_on = !local.hidden_tracks.contains(&(i as i32 + 1));
        if icon_btn_id(ui, &format!("trk-eye-{i}"), sub(lr, gw - 47.0, (lr.height() - 18.0) * 0.5, 18.0, 18.0), if eye_on { "eye" } else { "eye-off" }, pal, false, "显示/隐藏轨道") {
            let tid = i as i32 + 1;
            if eye_on { local.hidden_tracks.push(tid); } else { local.hidden_tracks.retain(|t| *t != tid); }
        }
        let locked = local.locked_tracks.contains(&(i as i32 + 1));
        if icon_btn_id(ui, &format!("trk-lock-{i}"), sub(lr, gw - 27.0, (lr.height() - 18.0) * 0.5, 18.0, 18.0), if locked { "lock" } else { "unlock" }, pal, false, "锁定轨道") {
            let tid = i as i32 + 1;
            if locked { local.locked_tracks.retain(|t| *t != tid); } else { local.locked_tracks.push(tid); }
        }
    }

    // 右侧滚动时间轴区域
    let lanes_x = body.left() + rail_w + gut_w;
    let lanes_rect = Rect::from_min_max(Pos2::new(lanes_x, body.top()), body.right_bottom());
    draw_lanes(ui, st, lanes_rect, clip, pal, es, local);
}

fn clip_label_for(st: &AppState, line: usize, raw: &str) -> String {
    let cm = cardmodel::build_card(line, raw, st.stmt_of_line(line), st.segment_of_line(line));
    let txt = if cm.is_dialog {
        cm.text.clone()
    } else {
        let s = mw_ui_core::showzh::show_line(raw.trim());
        s.split(',').next().unwrap_or(&s).to_string()
    };
    txt
}

fn draw_lanes(ui: &mut Ui, st: &mut AppState, lanes: Rect, clip: Rect, pal: &Pal, es: &mut crate::uistate::EchoUi, local: &mut ProLocal) {
    let p = ui.painter().with_clip_rect(clip);
    let ctx = ui.ctx().clone();
    let fps = st.fps().max(1.0) as f32;
    let mut zoom = st.zoom_px_per_sec.max(4.0);
    let mut pxpf = zoom / fps;
    let total_s = (st.duration_frames() as f32 / fps).max(1.0);
    let vis_s = (lanes.width() / zoom).max(1.0);
    let max_scroll = (total_s - vis_s).max(0.0);
    if ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-tl-fit-scroll")).unwrap_or(false)) {
        es.tl_scroll_s = 0.0;
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-tl-fit-scroll"), false));
    }
    es.tl_scroll_s = es.tl_scroll_s.clamp(0.0, max_scroll);

    let ruler_rect = sub(lanes, 0.0, 0.0, lanes.width(), 34.0);
    let cur_drag = get_tl_drag(&ctx);
    let mut new_drag = cur_drag.clone();

    // ---------- 滚轮：Ctrl 锚点缩放 / Shift 或普通滚轮横移 / Shift+垂直滚动轨道 ----------
    let area_resp = ui.interact(lanes, ui.id().with("tl-lanes-area"), Sense::click().union(Sense::drag()));
    if area_resp.hovered() {
        let scroll_vec = ui.input(|i| i.smooth_scroll_delta);
        let dy = scroll_vec.y;
        let dx = scroll_vec.x;
        let mods = ui.input(|i| i.modifiers);
        if dy.abs() > 0.01 || dx.abs() > 0.01 {
            if mods.ctrl && dy.abs() > 0.01 {
                let anchor_x = area_resp.hover_pos().map(|pt| pt.x - lanes.left()).unwrap_or(lanes.width() * 0.5);
                let anchor_sec = es.tl_scroll_s + anchor_x / zoom;
                let factor = if dy < 0.0 { 1.18 } else { 1.0 / 1.18 };
                zoom = (zoom * factor).clamp(8.0, 220.0);
                st.zoom_px_per_sec = zoom;
                pxpf = zoom / fps;
                es.tl_scroll_s = (anchor_sec - anchor_x / zoom).clamp(0.0, (total_s - lanes.width() / zoom).max(0.0));
            } else if !local.tl_mode_all && mods.shift && dy.abs() > 0.01 {
                // 顺顺延模式下 Shift+滚轮不横移加速 3 倍
                es.tl_scroll_s = (es.tl_scroll_s + dy * 3.0 / zoom).clamp(0.0, max_scroll);
            } else {
                // 普通滚轮：横向看时间（Shift 加速 3x）或横向 delta；内容超宽时用横向滚动
                let h = if dx.abs() > dy.abs() { dx } else { dy * if mods.shift { 3.0 } else { 1.0 } };
                es.tl_scroll_s = (es.tl_scroll_s + h / zoom).clamp(0.0, max_scroll);
            }
            ctx.request_repaint();
        }
    }

    // ---------- 标尺 / 轨道空白点击定位播放头（按下处开始拖动即持续 scrub，鼠标移出标尺也不中断）----------
    if new_drag.is_none() && ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
        if let Some(pt) = ui.input(|i| i.pointer.press_origin().or_else(|| i.pointer.interact_pos())) {
            if ruler_rect.contains(pt) {
                // 点到标记旗：跳到该标记，不启动播放头 scrub
                let hit_mark = local.marks.iter().copied().find(|m| {
                    let mx = lanes.left() + (*m as f32 - es.tl_scroll_s * fps) * pxpf;
                    (mx - pt.x).abs() <= 9.0
                });
                if let Some(mk) = hit_mark {
                    st.playhead_frame = mk.min(st.duration_frames());
                } else {
                    let sec = ((pt.x - lanes.left()) / zoom + es.tl_scroll_s).clamp(0.0, total_s);
                    st.playhead_frame = (sec * fps).round() as u32;
                    new_drag = Some(TlDragState { kind: TlDragKind::Seek, line: 0, track: 0, start_mouse_x: pt.x, start_mouse_y: pt.y, orig_start: st.playhead_frame, orig_frames: 0, moved: false, free_mode: false, session_rows: Vec::new() });
                }
            } else if pt.y > ruler_rect.bottom() && pt.x >= lanes.left() {
                // 点击轨道空白处：定位播放头（不吸动选中片段）；同时检查是否命中片段在下方片段循环里处理
            }
        }
    }

    // 继续处理 Seek 拖动
    if let Some(mut d) = new_drag.clone() {
        if matches!(d.kind, TlDragKind::Seek | TlDragKind::LaneSeek) {
            if ui.input(|i| i.pointer.button_down(egui::PointerButton::Primary)) {
                if let Some(pt) = ui.input(|i| i.pointer.interact_pos()) {
                    let sec = ((pt.x - lanes.left()) / zoom + es.tl_scroll_s).clamp(0.0, total_s);
                    st.playhead_frame = (sec * fps).round() as u32;
                    d.moved = true;
                    new_drag = Some(d);
                }
            } else {
                new_drag = None;
            }
        }
    }

    // ---------- 标尺背景与章节/刻度 ----------
    p.rect_filled(ruler_rect, 0.0, pal.surface);
    for ch in &st.timeline.chapters {
        let x0 = lanes.left() + (ch.start as f32 - es.tl_scroll_s * fps) * pxpf;
        let x1 = lanes.left() + (ch.end.max(ch.start + 1) as f32 - es.tl_scroll_s * fps) * pxpf;
        let xr = Rect::from_min_max(Pos2::new(x0, lanes.top() + 2.0), Pos2::new(x1.min(lanes.right()), lanes.top() + 18.0));
        if xr.right() < lanes.left() || xr.left() > lanes.right() { continue; }
        p.rect_filled(xr, 0.0, pal.head);
        p.rect_stroke(xr.shrink(0.5), 0.0, Stroke::new(1.0, pal.line));
        widgets::draw_text_fit(ui, ruler_rect, sub(xr, 6.0, 0.0, xr.width() - 10.0, 16.0), &ch.title, 11.0, pal.fg2, Align2::LEFT_CENTER);
    }
    // 自适应刻度步长（保证主刻度间距 >= 56px）
    let step_secs = [0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0].into_iter().find(|s| s * zoom >= 56.0).unwrap_or(600.0);
    let start_sec = (es.tl_scroll_s / step_secs).floor() * step_secs;
    let count = ((vis_s / step_secs).ceil() as i32) + 3;
    for k in 0..count {
        let sec = start_sec + k as f32 * step_secs;
        if sec < -0.001 { continue; }
        let x = lanes.left() + (sec - es.tl_scroll_s) * zoom;
        if x < lanes.left() || x > lanes.right() { continue; }
        p.line_segment([Pos2::new(x, lanes.top() + 18.0), Pos2::new(x, lanes.top() + 33.0)], Stroke::new(1.0, c(0xc8ced4)));
        widgets::draw_text(ui, ruler_rect, Rect::from_min_size(Pos2::new(x + 4.0, lanes.top() + 18.0), Vec2::new(48.0, 14.0)), &format!("{:.1}s", sec).replace(".0s", "s"), 11.0, pal.fg3, Align2::LEFT_CENTER);
    }
    p.rect_filled(sub(lanes, 0.0, 0.0, lanes.width(), 1.0), 0.0, pal.line);

    // ---------- 轨道行背景 ----------
    let tracks_spec = [(34.0_f32, 36.0_f32), (70.0, 30.0), (100.0, 30.0), (130.0, 32.0), (162.0, 28.0), (190.0, 28.0)];
    for (idx, (oy, lh)) in tracks_spec.iter().enumerate() {
        let tr = sub(lanes, 0.0, *oy, lanes.width(), *lh);
        if tr.top() > lanes.bottom() { continue; }
        let bg = if idx == 0 { c(0xebebeb) } else if idx % 2 == 1 { c(0xefefef) } else { pal.surface };
        p.rect_filled(tr, 0.0, bg);
        widgets::hline(ui, lanes, tr.bottom() - 0.5, lanes.left(), lanes.right(), c(0xe2e2e2));
    }

    // ---------- 计算片段绘制列表 ----------
    struct ClipItem { line: usize, start: u32, frames: u32, track: i32, lane_id: i32, raw: String, kind: CardKind, rect: Rect, trim_l: Rect, trim_r: Rect }
    let mut items: Vec<ClipItem> = Vec::new();
    let ex_loc = pro_tl_extra::load_extra(ui);
    if !st.timeline.stmts.is_empty() {
        for s in st.timeline.stmts.iter() {
            if s.frames == 0 && !s.fixed { continue; }
            let line = s.line;
            let raw = st.line_text(line).to_string();
            if local.tl_filter_idx == 1 && raw.starts_with('<') { continue; }
            if local.tl_filter_idx == 2 && !raw.starts_with("<fx:") { continue; }
            if local.tl_filter_idx == 3 && !raw.starts_with("<background") { continue; }
            let cm = cardmodel::build_card(line, &raw, Some(s), st.segment_of_line(line));
            let (oy, lh) = clip_row_for(st, line, cm.kind, s.track);
            let lane_id = lane_id_for_oy(oy);
            if local.hidden_tracks.contains(&lane_id) { continue; }
            let mut start_f = s.start;
            let mut dur_f = if s.frames > 0 { s.frames } else { 12 };
            let x0 = lanes.left() + (start_f as f32 - es.tl_scroll_s * fps) * pxpf;
            let cw = (dur_f as f32 * pxpf).max(10.0);
            let cr = Rect::from_min_size(Pos2::new(x0, lanes.top() + oy), Vec2::new(cw, lh));
            let trim_w = 9.0_f32.min(cw * 0.4);
            let tl_r = Rect::from_min_size(cr.left_top(), Vec2::new(trim_w, cr.height()));
            let tr_r = Rect::from_min_max(Pos2::new(cr.right() - trim_w, cr.top()), cr.right_bottom());
            items.push(ClipItem { line, start: start_f, frames: dur_f, track: s.track, lane_id, raw, kind: cm.kind, rect: cr, trim_l: tl_r, trim_r: tr_r });
        }
    }

    // 绘制片段并收集点击/拖拽
    let hover_pt = ui.input(|i| i.pointer.hover_pos());
    let mut pressed_clip: Option<(usize, TlDragKind)> = None;
    let mut clicked_blank_lane = false;
    for it in &items {
        let cr = it.rect;
        let vis = cr.intersect(clip).intersect(sub(lanes, 0.0, 34.0, lanes.width(), lanes.height() - 34.0));
        if vis.width() < 0.5 || vis.height() < 0.5 { continue; }
        let sel = local.sel_clip_line == it.line || (local.sel_clip_line == 0 && st.selection_line + 1 == it.line);
        let (cbg, cfg, cedge) = match it.kind {
            CardKind::Perf | CardKind::Extend => if it.line == 2 { (c(0xeeeedc), c(0x8a8a3c), c(0xd8d868)) } else { (c(0xd5e9ed), c(0x2d7c8f), c(0x8bcad4)) },
            CardKind::Scene => (c(0xf3d6e6), c(0xa3165b), c(0xe08cb8)),
            CardKind::Note => (c(0xe3e3e3), c(0x555555), c(0xb0b0b0)),
            _ => (c(0xdee4eb), c(0x3e5b7d), if sel { pal.accent2 } else { c(0x729acc) }),
        };
        let over = hover_pt.map(|pt| cr.contains(pt)).unwrap_or(false);
        p.rect_filled(vis, 1.5, cbg);
        if sel || over {
            let bcol = if sel { pal.accent2 } else { mw_ui_core::tokens::mix(cedge, pal.accent2, 45.0) };
            p.rect_stroke(vis.shrink(0.5), 1.5, Stroke::new(if sel { 1.5 } else { 1.0 }, bcol));
        } else {
            p.rect_stroke(vis.shrink(0.5), 1.5, Stroke::new(1.0, cedge));
        }
        if it.start as f32 > es.tl_scroll_s * fps && cr.left() >= clip.left() {
            p.rect_filled(Rect::from_min_size(Pos2::new(vis.left(), vis.top() + 1.0), Vec2::new(3.0, vis.height() - 2.0)), 0.0, cfg);
        }
        let is_muted_clip = ex_loc.muted_tracks.contains(&it.lane_id) || (it.track == 0 && ex_loc.muted_tracks.contains(&0));
        let lbl = if is_muted_clip { format!("[静音] {}", clip_label_for(st, it.line, &it.raw)) } else { clip_label_for(st, it.line, &it.raw) };
        widgets::draw_text_fit(ui, vis, sub(vis, 7.0, 0.0, (vis.width() - 12.0).max(4.0), vis.height()), &lbl, 12.0, cfg, Align2::LEFT_CENTER);
        if is_muted_clip && vis.width() > 22.0 {
            svgicon::draw(&p, sub(vis, vis.width() - 17.0, (vis.height() - 11.0) * 0.5, 11.0, 11.0), "mute", cfg, 1.85);
        }
        // 选中片段两端把手视觉强调
        if sel && st.tl_tool != TlTool::Razor {
            p.rect_filled(Rect::from_min_max(Pos2::new(vis.left(), vis.top()), Pos2::new((vis.left() + 4.0).min(vis.right()), vis.bottom())), 0.0, pal.accent2);
            p.rect_filled(Rect::from_min_max(Pos2::new((vis.right() - 4.0).max(vis.left()), vis.top()), Pos2::new(vis.right(), vis.bottom())), 0.0, pal.accent2);
        }

        if st.tl_tool == TlTool::Razor {
            // 剃刀工具：悬停画竖切线，点击在该位置切开 duration（对主线推进句写左右两段 duration？原生不拆行，直接改本句时长并提示）
            if over && ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
                let cut_f = (((pt_x(hover_pt).unwrap_or(cr.left()) - lanes.left()) / pxpf + es.tl_scroll_s * fps).round() as u32).saturating_sub(it.start).max(1);
                st.patch_overrides_and_recompile("剃刀裁切时长", |ov| {
                    ov["lines"][it.line.to_string()]["duration"] = serde_json::json!(cut_f);
                });
                st.toast(ToastLevel::Info, &format!("已将第 {} 句时长截为 {} 帧（Ctrl+Z 可撤销）", it.line, cut_f));
            }
        } else if new_drag.is_none() && hover_pt.map(|pt| cr.contains(pt) && pt.y > ruler_rect.bottom()).unwrap_or(false) {
            if ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
                let hit_r = hover_pt.map(|pt| it.trim_r.contains(pt)).unwrap_or(false);
                let hit_l = hover_pt.map(|pt| it.trim_l.contains(pt)).unwrap_or(false);
                let kind = if hit_r { TlDragKind::TrimR } else if hit_l { TlDragKind::TrimL } else { TlDragKind::Move };
                if !local.locked_tracks.contains(&it.lane_id) && !local.locked_tracks.contains(&it.track) {
                    local.sel_clip_line = it.line;
                    // 点选片段只选中、不把播放头拉回片段头（与 PR 一致，方便 Ctrl+K / 播放头参考）
                    st.selection_line = it.line - 1;
                    let (orig_start, orig_frames) = st.stmt_of_line(it.line).map(|s| (s.start, s.frames)).unwrap_or((it.start, it.frames));
                    let session_rows = st.timeline.stmts.iter().filter(|s| s.frames > 0 || s.fixed).map(|s| (s.line, s.start, s.frames, s.track, s.advances, s.advances && s.track == 0)).collect();
                    pressed_clip = Some((it.line, kind.clone()));
                    new_drag = Some(TlDragState {
                        kind, line: it.line, track: it.track, start_mouse_x: hover_pt.map(|p| p.x).unwrap_or(cr.left()),
                        start_mouse_y: hover_pt.map(|p| p.y).unwrap_or(cr.top()), orig_start, orig_frames, moved: false, free_mode: false, session_rows,
                    });
                } else {
                    st.toast(ToastLevel::Warn, &format!("轨道 {} 已锁定，先点轨道头的锁解开", it.lane_id));
                }
            }
        }
    }

    // 空白处左键按下：若没按中片段，在轨道区点击即定位播放头（支持拖动 scrub）
    if ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
        if let Some(pt) = hover_pt {
            if pt.y > ruler_rect.bottom() && lanes.contains(pt) && !items.iter().any(|it| it.rect.contains(pt)) {
                let f = (((pt.x - lanes.left()) / pxpf) + es.tl_scroll_s * fps).clamp(0.0, (st.duration_frames() - 1) as f32).round() as u32;
                st.playhead_frame = f;
                if st.seg_at(f).map(|sg| sg.line).unwrap_or(0) > 0 {
                    // 只同步当前上下文行，不强制改 playhead_frame
                    st.selection_line = st.seg_at(f).map(|sg| sg.line - 1).unwrap_or(st.selection_line);
                    st.playhead_frame = f;
                }
                new_drag = Some(TlDragState { kind: TlDragKind::LaneSeek, line: 0, track: 0, start_mouse_x: pt.x, start_mouse_y: pt.y, orig_start: f, orig_frames: 0, moved: false, free_mode: false, session_rows: Vec::new() });
            }
        }
    }

    // ---------- 处理片段拖拽过程（跟手预览 + 松手一次提交）----------
    if let Some(mut d) = new_drag.clone() {
        if matches!(d.kind, TlDragKind::Move | TlDragKind::TrimL | TlDragKind::TrimR) {
            let mods = ui.input(|i| i.modifiers);
            d.free_mode = mods.ctrl || mods.command;
            if ui.input(|i| i.pointer.button_down(egui::PointerButton::Primary)) {
                if let Some(pt) = ui.input(|i| i.pointer.interact_pos()) {
                    // 自动边缘卷屏
                    if pt.x > lanes.right() - 30.0 {
                        es.tl_scroll_s = (es.tl_scroll_s + 3.0 / zoom).clamp(0.0, (total_s - vis_s).max(0.0));
                    } else if pt.x < lanes.left() + 30.0 {
                        es.tl_scroll_s = (es.tl_scroll_s - 3.0 / zoom).max(0.0);
                    }
                    let dx_px = pt.x - d.start_mouse_x;
                    let dy_px = pt.y - d.start_mouse_y;
                    if dx_px.abs() > 2.5 || dy_px.abs() > 2.5 { d.moved = true; }
                    if d.moved {
                        let delta_f = (dx_px / pxpf).round() as i64;
                        // 幽灵预览：在原位置画一个半透明虚框，在原轨道位置画新位置预览框
                        let orig_x = lanes.left() + (d.orig_start as f32 - es.tl_scroll_s * fps) * pxpf;
                        let orig_r = Rect::from_min_size(Pos2::new(orig_x, lanes.top() + clip_row_for(st, d.line, CardKind::Dialog, d.track).0), Vec2::new((d.orig_frames.max(1) as f32 * pxpf).max(10.0), 28.0));
                        p.rect_stroke(orig_r, 2.0, Stroke::new(1.0, c(0x999999)));

                        let (new_start, new_frames, preview_lines): (u32, u32, Vec<(usize, u32)>) = match d.kind {
                            TlDragKind::Move => {
                                if local.edit_source == 1 {
                                    (d.orig_start, d.orig_frames, vec![(d.line, d.orig_start)])
                                } else if d.free_mode {
                                    let ns = (d.orig_start as i64 + delta_f).max(0) as u32;
                                    (ns, d.orig_frames, vec![(d.line, ns)])
                                } else {
                                    // 顺延模式：把后续主线推进句中与本句重叠的依次往后推
                                    let ns = (d.orig_start as i64 + delta_f).max(0) as u32;
                                    let mut cur_end = ns + d.orig_frames;
                                    let mut moved_list = vec![(d.line, ns)];
                                    for (ln, s0, f0, trk, adv, main_adv) in &d.session_rows {
                                        if *ln == d.line || !*main_adv || !*adv || *trk != 0 { continue; }
                                        if *s0 < cur_end {
                                            moved_list.push((*ln, cur_end));
                                            cur_end += *f0;
                                        } else {
                                            // 不再重叠：后续行也画回原位（清理预览即可）
                                        }
                                    }
                                    (ns, d.orig_frames, moved_list)
                                }
                            }
                            TlDragKind::TrimR => {
                                let nf = (d.orig_frames as i64 + delta_f).max(1) as u32;
                                (d.orig_start, nf, vec![(d.line, d.orig_start)])
                            }
                            TlDragKind::TrimL => {
                                let max_delta = d.orig_frames.saturating_sub(1) as i64;
                                let dt = delta_f.clamp(-(d.orig_start as i64), max_delta);
                                let ns = (d.orig_start as i64 + dt) as u32;
                                let nf = (d.orig_frames as i64 - dt).max(1) as u32;
                                (ns, nf, vec![(d.line, ns)])
                            }
                            _ => (d.orig_start, d.orig_frames, vec![(d.line, d.orig_start)]),
                        };
                        let (mut oy, mut lh) = clip_row_for(st, d.line, CardKind::Dialog, d.track);
                        let mut target_track_hint = d.track;
                        if local.edit_source == 1 && matches!(d.kind, TlDragKind::Move) {
                            let cur_oy = d.start_mouse_y - lanes.top();
                            let cand_oy = (cur_oy + dy_px).max(34.0);
                            let slots = [36.0_f32, 72.0, 102.0, 132.0, 162.0];
                            let best = slots.iter().cloned().min_by(|a, b| ((*a - cand_oy).abs()).partial_cmp(&((*b - cand_oy).abs())).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(36.0);
                            oy = best;
                            target_track_hint = lane_id_for_oy(best);
                            lh = 26.0;
                        }
                        let gx0 = lanes.left() + (new_start as f32 - es.tl_scroll_s * fps) * pxpf;
                        let gr = Rect::from_min_size(Pos2::new(gx0, lanes.top() + oy), Vec2::new((new_frames as f32 * pxpf).max(10.0), lh));
                        let tint = if d.free_mode { Color32::from_rgba_unmultiplied(21, 140, 186, 95) } else { Color32::from_rgba_unmultiplied(21, 140, 186, 70) };
                        p.rect_filled(gr, 2.0, tint);
                        p.rect_stroke(gr, 2.0, Stroke::new(2.0, pal.accent2));
                        // 其它被顺延片段画浅蓝幽灵框
                        for (ln, lstart) in preview_lines.iter().skip(1) {
                            if let Some(&(_, s0, f0, _, _, _)) = d.session_rows.iter().find(|r| r.0 == *ln) {
                                let lx = lanes.left() + (*lstart as f32 - es.tl_scroll_s * fps) * pxpf;
                                let lr = Rect::from_min_size(Pos2::new(lx, lanes.top() + oy), Vec2::new((f0.max(1) as f32 * pxpf).max(10.0), lh));
                                p.rect_stroke(lr, 2.0, Stroke::new(1.2, Color32::from_rgba_unmultiplied(21, 140, 186, 130)));
                            }
                        }
                        let mode_txt = match d.kind { TlDragKind::Move => if local.edit_source == 1 { "换轨 → 轨道" } else if d.free_mode { "只挪本句(Ctrl)" } else { "顺延·后句跟随" }, TlDragKind::TrimR => "右裁时长", TlDragKind::TrimL => "左裁起点", _ => "定位" };
                        st.playhead_frame = new_start;
                        let tip_txt = if local.edit_source == 1 && matches!(d.kind, TlDragKind::Move) {
                            format!("{} {} · 松手写 <at>:track={} · Esc 取消", mode_txt, target_track_hint, target_track_hint)
                        } else {
                            format!("{} · 起 {} 帧 · {} 帧 ({:.2}s) · Esc 取消", mode_txt, new_start, new_frames, new_frames as f32 / fps)
                        };
                        draw_floating_tip(&p, clip, pt, &tip_txt, pal);

                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            new_drag = None;
                            set_tl_drag(&ctx, None);
                            return;
                        }
                    }
                    new_drag = Some(d.clone());
                }
            } else {
                // 松手提交
                set_tl_drag(&ctx, None);
                new_drag = None;
                if d.moved {
                    let pt = ui.input(|i| i.pointer.interact_pos()).unwrap_or(Pos2::new(d.start_mouse_x, d.start_mouse_y));
                    let dx_px = pt.x - d.start_mouse_x;
                    let delta_f = (dx_px / pxpf).round() as i64;
                    match d.kind {
                        TlDragKind::Move => {
                            if local.edit_source == 1 {
                                let dy_px = pt.y - d.start_mouse_y;
                                let cur_oy = d.start_mouse_y - lanes.top();
                                let cand_oy = (cur_oy + dy_px).max(34.0);
                                let slots = [36.0_f32, 72.0, 102.0, 132.0, 162.0];
                                let best = slots.iter().cloned().min_by(|a, b| ((*a - cand_oy).abs()).partial_cmp(&((*b - cand_oy).abs())).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(36.0);
                                let new_trk = lane_id_for_oy(best);
                                let old_trk = lane_id_for_oy(clip_row_for(st, d.line, CardKind::Dialog, d.track).0);
                                if new_trk != old_trk {
                                    let new_ln = pro_tl_extra::commit_track_move(st, d.line, new_trk);
                                    local.sel_clip_line = new_ln;
                                    set_tl_drag(&ctx, None);
                                    return;
                                } else {
                                    st.toast(ToastLevel::Info, "片段仍在原轨道（上下拖动到其它轨道槽即可换轨）");
                                }
                            } else if d.free_mode {
                                let ns = (d.orig_start as i64 + delta_f).max(0) as u32;
                                st.patch_overrides_and_recompile("自由摆放片段", |ov| {
                                    ov["lines"][d.line.to_string()]["editStart"] = serde_json::json!(ns);
                                });
                                st.toast(ToastLevel::Success, &format!("片段移到第 {} 帧（只移动本句）", ns));
                            } else {
                                let ns = (d.orig_start as i64 + delta_f).max(0) as u32;
                                let mut cur_end = ns + d.orig_frames;
                                let mut targets: Vec<(usize, Option<u32>)> = Vec::new();
                                targets.push((d.line, Some(ns)));
                                for (ln, s0, f0, trk, adv, main_adv) in &d.session_rows {
                                    if *ln == d.line || !*main_adv || !*adv || *trk != 0 { continue; }
                                    if *s0 < cur_end { targets.push((*ln, Some(cur_end))); cur_end += *f0; }
                                    else { targets.push((*ln, None)); }
                                }
                                st.patch_overrides_and_recompile("顺延移动片段", |ov| {
                                    for (ln, val) in &targets {
                                        let key = ln.to_string();
                                        let entry = ov["lines"][&key].clone();
                                        if !entry.is_object() { ov["lines"][&key] = serde_json::json!({}); }
                                        match val {
                                            Some(v) => ov["lines"][&key]["editStart"] = serde_json::json!(v),
                                            None => { if let Some(obj) = ov["lines"][&key].as_object_mut() { obj.remove("editStart"); } }
                                        }
                                    }
                                });
                                st.toast(ToastLevel::Success, &format!("顺延移动 {} 帧（后句自动跟随，Ctrl+Z 可撤销）", delta_f));
                            }
                        }
                        TlDragKind::TrimR => {
                            let nf = (d.orig_frames as i64 + delta_f).max(1) as u32;
                            st.patch_overrides_and_recompile("修剪片段时长", |ov| {
                                ov["lines"][d.line.to_string()]["duration"] = serde_json::json!(nf);
                            });
                            st.toast(ToastLevel::Success, &format!("第 {} 句时长改为 {} 帧（RGL 未插行）", d.line, nf));
                        }
                        TlDragKind::TrimL => {
                            let max_delta = d.orig_frames.saturating_sub(1) as i64;
                            let dt = delta_f.clamp(-(d.orig_start as i64), max_delta);
                            let ns = (d.orig_start as i64 + dt) as u32;
                            let nf = (d.orig_frames as i64 - dt).max(1) as u32;
                            st.patch_overrides_and_recompile("左裁片段起点", |ov| {
                                ov["lines"][d.line.to_string()]["editStart"] = serde_json::json!(ns);
                                ov["lines"][d.line.to_string()]["duration"] = serde_json::json!(nf);
                            });
                            st.toast(ToastLevel::Success, &format!("左裁：起点 {} · 时长 {} 帧", ns, nf));
                        }
                        _ => {}
                    }
                }
            }
        }
        // 同步非移动类 Seek 状态
        if matches!(d.kind, TlDragKind::Seek | TlDragKind::LaneSeek) && ui.input(|i| i.pointer.button_down(egui::PointerButton::Primary)) {
            if let Some(pt) = ui.input(|i| i.pointer.interact_pos()) {
                let f = (((pt.x - lanes.left()) / pxpf) + es.tl_scroll_s * fps).clamp(0.0, (st.duration_frames() - 1) as f32).round() as u32;
                st.playhead_frame = f;
            }
            new_drag = Some(d);
        } else if matches!(d.kind, TlDragKind::Seek | TlDragKind::LaneSeek) {
            new_drag = None;
        }
    }
    set_tl_drag(&ctx, new_drag);

    // ---------- 标记旗与播放头 ----------
    // 标尺双击打标（Web：dblclick 空标尺 = 在指针位置添加标记）
    {
        let dbl = ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
        if dbl {
            if let Some(pt) = ui.input(|i| i.pointer.interact_pos()) {
                if ruler_rect.contains(pt) {
                    let on_mark = local.marks.iter().any(|m| {
                        let mx = lanes.left() + (*m as f32 - es.tl_scroll_s * fps) * pxpf;
                        (mx - pt.x).abs() <= 9.0
                    });
                    if !on_mark {
                        let fr = (((pt.x - lanes.left()) / pxpf) + es.tl_scroll_s * fps).round().max(0.0) as u32;
                        let fr = fr.min(st.duration_frames());
                        if !local.marks.contains(&fr) {
                            local.marks.push(fr);
                            local.marks.sort();
                        }
                        st.playhead_frame = fr;
                        st.toast(ToastLevel::Success, &format!("已打标：第 {} 帧（双击标尺或按 M）", fr));
                    }
                }
            }
        }
    }
    // 标尺标记右键菜单（跳到 / 删除）
    {
        let sec_clicked = ui.input(|i| i.pointer.button_clicked(egui::PointerButton::Secondary));
        if sec_clicked {
            if let Some(pt) = ui.input(|i| i.pointer.interact_pos()) {
                if pt.y <= ruler_rect.bottom() && pt.x >= lanes.left() {
                    let hit = local.marks.iter().copied().find(|m| {
                        let mx = lanes.left() + (*m as f32 - es.tl_scroll_s * fps) * pxpf;
                        (mx - pt.x).abs() <= 9.0
                    });
                    if let Some(mk) = hit {
                        crate::pro::pro_quick::open_tl_marker_menu(&ctx, mk, pt);
                    }
                }
            }
        }
    }
    // 片段双击（进检查器细调）与右键菜单（对应 Web openClipEditor / lanes contextmenu）
    {
        let dbl = ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
        let sec_clicked = ui.input(|i| i.pointer.button_clicked(egui::PointerButton::Secondary));
        if let Some(pt) = ui.input(|i| i.pointer.interact_pos()) {
            if (dbl || sec_clicked) && pt.y > ruler_rect.bottom() {
                if let Some(it) = items.iter().rev().find(|it| it.rect.contains(pt)) {
                    if dbl {
                        st.selection_line = it.line.saturating_sub(1);
                        local.sel_clip_line = it.line;
                        local.left_group_tab = 1;
                        es.inspector_open = true;
                        st.toast(ToastLevel::Info, &format!("已定位到检查器细调第 {} 行片段（可在属性页修改）", it.line));
                    } else {
                        st.selection_line = it.line.saturating_sub(1);
                        local.sel_clip_line = it.line;
                        crate::pro::pro_quick::open_tl_clip_menu(&ctx, it.line, it.track, it.start, it.frames, pt);
                    }
                }
            }
        }
    }
    for (mi, m) in local.marks.iter().enumerate() {
        let mx = lanes.left() + (*m as f32 - es.tl_scroll_s * fps) * pxpf;
        if mx >= lanes.left() - 8.0 && mx <= lanes.right() + 8.0 {
            p.line_segment([Pos2::new(mx, lanes.top()), Pos2::new(mx, lanes.bottom())], Stroke::new(1.0, c(0xeda63b)));
            // 标尺上的标记旗（与 Web markerFlagHTML 同风格：暖黄底 + 序号）
            let flag = Rect::from_min_size(Pos2::new(mx - 9.0, lanes.top() + 1.0), Vec2::new(20.0, 13.0));
            let hovered = hover_pt.map(|pt| (pt.x - mx).abs() <= 9.0 && pt.y <= ruler_rect.bottom()).unwrap_or(false);
            p.rect_filled(flag, 2.0, if hovered { c(0xffc95e) } else { c(0xeda63b) });
            p.rect_stroke(flag.shrink(0.5), 2.0, Stroke::new(1.0, c(0xb07a1c)));
            widgets::draw_text(ui, ruler_rect, flag, &format!("{}", mi + 1), 10.0, c(0x1b1712), Align2::CENTER_CENTER);
        }
    }
    let ph_x = lanes.left() + (st.playhead_frame as f32 - es.tl_scroll_s * fps) * pxpf;
    if ph_x >= lanes.left() - 2.0 && ph_x <= lanes.right() + 2.0 {
        p.line_segment([Pos2::new(ph_x, lanes.top()), Pos2::new(ph_x, lanes.bottom())], Stroke::new(2.0, c(0xff4136)));
        p.add(egui::Shape::convex_polygon(
            vec![Pos2::new(ph_x - 6.0, lanes.top()), Pos2::new(ph_x + 6.0, lanes.top()), Pos2::new(ph_x, lanes.top() + 9.0)],
            c(0xff4136), Stroke::NONE,
        ));
    }

    // 右下浮动胶囊
    let hint_txt = if local.edit_source == 1 {
        "自由编排：上下拖动片段换轨（<at>:track=N）· Ctrl+K 切开".to_string()
    } else {
        format!("↓ 下方还有 {} 条轨道 · 拖动可顺延/修剪 · Ctrl+K 切开", (6usize.saturating_sub(local.hidden_tracks.len())).max(1))
    };
    let hw = widgets::text_width(ui, &hint_txt, 11.0) + 22.0;
    let hr = Rect::from_min_size(Pos2::new((lanes.right() - hw - 12.0).max(lanes.left()), lanes.bottom() - 26.0), Vec2::new(hw, 20.0));
    p.rect_filled(hr, hr.height() * 0.5, pal.white);
    p.rect_stroke(hr.shrink(0.5), hr.height() * 0.5, Stroke::new(1.0, pal.accent));
    widgets::draw_text(ui, lanes, hr, &hint_txt, 11.0, pal.accent_ink, Align2::CENTER_CENTER);
    let _ = pressed_clip; let _ = clicked_blank_lane;
}

fn pt_x(pt: Option<Pos2>) -> Option<f32> { pt.map(|p| p.x) }

fn draw_floating_tip(p: &egui::Painter, clip: Rect, anchor: Pos2, text: &str, pal: &Pal) {
    let w = (text.chars().count() as f32 * 11.5 + 20.0).min(clip.width() - 16.0).max(180.0);
    let h = 26.0;
    let mut x = (anchor.x - w * 0.5).clamp(clip.left() + 6.0, (clip.right() - w - 6.0).max(clip.left() + 6.0));
    let mut y = anchor.y - h - 14.0;
    if y < clip.top() + 6.0 { y = anchor.y + 18.0; }
    let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
    p.rect_filled(r, 3.0, pal.fg1);
    let gal = p.layout_no_wrap(text.to_owned(), widgets::font(12.0), pal.white);
    p.galley(Pos2::new(r.left() + 10.0, r.top() + 5.0), gal, pal.white);
}
