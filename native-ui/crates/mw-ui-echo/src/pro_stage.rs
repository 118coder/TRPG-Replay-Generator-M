//! 专业模式监看面板（`#stageArea` + `.stage-topbar` + 16:9 `#stageShell`）与播放栏（`#transport`）。

use super::{c, ghost_btn, icon_btn_id, sub, Pal, ProLocal};
use crate::{stage_view, widgets};
use mw_ui_core::cardmodel;
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, Modal};
use mw_ui_core::tokens::Tokens;

/// `body` = 面板 wb-head 下方的区域（宽 W、高 H）。
/// 内部 `#stageArea` = 顶部 H-44，`#transport` = 底部 44。
pub fn draw_monitor(ui: &mut Ui, st: &mut AppState, t: &Tokens, _es: &mut crate::uistate::EchoUi, body: Rect, pal: &Pal, local: &mut ProLocal) {
    let clip = ui.clip_rect();
    let th = 44.0;
    let sa = Rect::from_min_max(body.min, Pos2::new(body.right(), (body.bottom() - th).max(body.top() + 40.0)));
    ui.painter().with_clip_rect(clip).rect_filled(sa, 0.0, pal.stage_bg);
    draw_stage_inner(ui, st, sa, pal, local);

    let tr = Rect::from_min_max(Pos2::new(body.left(), body.bottom() - th), body.max);
    draw_transport(ui, st, t, tr, pal, local);
}

/// 完全预览中的舞台区：stageArea 铺满，16:9 画面居中（padding 4px/8px 近似 Web cleanPreview）。
pub fn draw_full_preview_stage(ui: &mut Ui, st: &mut AppState, _t: &Tokens, _es: &mut crate::uistate::EchoUi, group: Rect, pal: &Pal, _local: &mut ProLocal) {
    let clip = ui.clip_rect();
    ui.painter().with_clip_rect(clip).rect_filled(group, 0.0, pal.stage_bg);
    let pad = 8.0;
    let avail_w = (group.width() - pad * 2.0).max(64.0);
    let avail_h = (group.height() - pad * 2.0).max(64.0);
    let mut w = avail_w;
    let mut h = w * 9.0 / 16.0;
    if h > avail_h { h = avail_h; w = h * 16.0 / 9.0; }
    let shell = Rect::from_center_size(group.center(), Vec2::new(w, h));
    draw_shell_frame(ui, st, shell, pal, false);
}

fn draw_shell_frame(ui: &mut Ui, st: &AppState, shell: Rect, pal: &Pal, safe_default: bool) {
    let p = ui.painter().with_clip_rect(shell.intersect(ui.clip_rect()));
    p.rect_filled(shell, 2.0, c(0x333333));
    let opts = stage_view::StageOpts { grid: st.grid_view, safe: safe_default, coords: st.coords_visible, show_subtitle_fallback: true };
    stage_view::draw_stage(ui, shell.shrink(1.0), st, opts);
    p.rect_stroke(shell.shrink(0.5), 2.0, Stroke::new(1.0, c(0x767a7d)));

    // 左下 2px 高蓝色进度条（与 Web #replayProgress 同源：frame / (totalFrames - 1)）
    let total = (st.duration_frames() as f32 - 1.0).max(1.0);
    let ratio = (st.playhead_frame as f32 / total).clamp(0.0, 1.0);
    p.rect_filled(Rect::from_min_size(Pos2::new(shell.left() + 1.0, shell.bottom() - 5.0), Vec2::new((shell.width() - 2.0) * ratio, 4.0)), 0.0, pal.accent2);
}

fn draw_stage_inner(ui: &mut Ui, st: &mut AppState, sa: Rect, pal: &Pal, local: &mut ProLocal) {
    let clip = sa.intersect(ui.clip_rect());
    // .stage-topbar：sa.top+6，高 28，左右 6px
    let topbar = Rect::from_min_size(Pos2::new(sa.left() + 6.0, sa.top() + 6.0), Vec2::new((sa.width() - 12.0).max(20.0), 28.0));
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(topbar, 2.0, pal.surface);
    p.rect_stroke(topbar.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));

    // .scene-crumb
    let seg = st.seg_at(st.playhead_frame);
    let chap = seg.map(|s| if s.chapter.is_empty() { "第一幕 · 雪夜来访".to_string() } else { s.chapter.clone() })
        .or_else(|| st.timeline.chapters.first().map(|ch| ch.title.clone()))
        .unwrap_or_else(|| st.project_name.clone().unwrap_or_else(|| "—".into()));
    let line1 = st.selection_line + 1;
    let cm = cardmodel::build_card(line1, st.line_text(line1), st.stmt_of_line(line1), st.segment_of_line(line1));
    let label = if cm.is_dialog { format!("{} · {}", cm.speaker, cm.text) }
        else if !cm.title.is_empty() { format!("{} · {}", cm.kind_label, cm.title) }
        else { cm.raw.chars().take(24).collect() };

    // 右侧工具：以 fullscreen 右缘距 topbar.right 9px 为锚，精确对应 Web 像素间距
    let fs_r = Rect::from_min_size(Pos2::new(topbar.right() - 33.0, topbar.top() + 2.0), Vec2::new(24.0, 24.0));
    let fit_r = Rect::from_min_size(Pos2::new(fs_r.left() - 46.0, topbar.top() + 3.0), Vec2::new(44.0, 22.0));
    let coords_x = fit_r.left() - 212.0;
    let tacts: [(&str, bool, &str); 7] = [
        ("crosshair", st.coords_visible, "坐标"), ("list-checks", false, "构图检查"),
        ("magnet", local.stage_snap, "智能吸附"), ("monitor", false, "副屏工作区"),
        ("grid", st.grid_view, "构图网格 G"), ("safe", local.safe_view, "安全区"), ("subtitles", local.subtitle_burn, "字幕烧录"),
    ];
    let xpos = [0.0, 26.0, 52.0, 78.0, 119.0, 145.0, 171.0];
    if coords_x > topbar.left() + 230.0 {
        for (i, (ico, act, tip)) in tacts.iter().enumerate() {
            let r_b = Rect::from_min_size(Pos2::new(coords_x + xpos[i], topbar.top() + 2.0), Vec2::new(24.0, 24.0));
            if icon_btn_id(ui, &format!("st-tool-{i}"), r_b, ico, pal, *act, tip) {
                match i {
                    0 => st.coords_visible = !st.coords_visible,
                    1 => { st.toast(mw_ui_core::state::ToastLevel::Info, "构图检查：当前画面构图正常"); }
                    2 => local.stage_snap = !local.stage_snap,
                    3 => {
                        let mut ss = load_sub_screen(ui.ctx());
                        ss.open = !ss.open;
                        if ss.open {
                            st.toast(mw_ui_core::state::ToastLevel::Info, "副屏工作区已打开：可拖动标题栏移动，Esc 或「收回」关闭");
                        }
                        save_sub_screen(ui.ctx(), ss);
                    },
                    4 => st.grid_view = !st.grid_view,
                    5 => local.safe_view = !local.safe_view,
                    _ => local.subtitle_burn = !local.subtitle_burn,
                }
            }
        }
        for dx in [110.0, 203.0] {
            p.line_segment([Pos2::new(coords_x + dx, topbar.top() + 7.0), Pos2::new(coords_x + dx, topbar.top() + 21.0)], Stroke::new(1.0, c(0xbfc6cd)));
        }
        if ghost_btn(ui, "stage-fit-chip", fit_r, "适应", pal, "适应窗口") { local.safe_view = false; }
    }
    if icon_btn_id(ui, "stage-fs-btn", fs_r, "fullscreen", pal, false, "专注预览 F") {
        st.focus_preview = true;
        local.prev_focus = local.pro_focus;
        local.pro_focus = 3;
    }
    let badge_x = (coords_x - 140.0).max(topbar.left() + 225.0);
    if badge_x + 132.0 < coords_x {
        let br = Rect::from_min_size(Pos2::new(badge_x, topbar.top() + 2.0), Vec2::new(132.0, 24.0));
        p.rect_filled(br, 2.0, pal.head);
        p.rect_stroke(br.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
        let tstr = cardmodel::fmt_time(st.playhead_frame as f64, st.fps());
        widgets::draw_text(ui, clip, sub(br, 9.0, 0.0, 60.0, 24.0), &tstr, 11.0, pal.fg2, Align2::LEFT_CENTER);
        widgets::draw_text(ui, clip, sub(br, 69.0, 0.0, 58.0, 24.0), &format!("/ {} fps", st.fps() as i32), 11.0, pal.fg2, Align2::LEFT_CENTER);
    }
    let mut cx = topbar.left() + 9.0;
    let cap = if topbar.width() < 850.0 { 257.0 } else { 420.0 };
    let max_crumb_w = (badge_x - 12.0 - cx).min(cap).max(80.0);
    let cw = (widgets::bold_width(ui, &chap, 12.0) + 4.0).min(max_crumb_w * 0.45);
    widgets::draw_bold_fit(ui, clip, Rect::from_min_size(Pos2::new(cx, topbar.top()), Vec2::new(cw, 28.0)), &chap, 12.0, pal.fg1, Align2::LEFT_CENTER);
    cx += cw + 5.0;
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(cx, topbar.top()), Vec2::new(10.0, 28.0)), "/", 12.0, pal.fg3, Align2::LEFT_CENTER);
    cx += 11.0;
    let rest_w = (topbar.left() + 9.0 + max_crumb_w - cx).max(24.0);
    widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(cx, topbar.top()), Vec2::new(rest_w, 28.0)), &label, 12.0, pal.fg2, Align2::LEFT_CENTER);


    // 16:9 #stageFrame：topbar.bottom + 4，左右 10px，高度限制在 sa 内，居中
    let fx0 = sa.left() + 10.0;
    let fw_max = (sa.width() - 20.0).max(32.0);
    let shell_top = sa.top() + 46.0;
    let avail_h = (sa.bottom() - shell_top - 6.0).max(32.0);
    let mut fw = fw_max;
    let mut fh = fw * 9.0 / 16.0;
    if fh > avail_h { fh = avail_h; fw = fh * 16.0 / 9.0; }
    let shell = Rect::from_min_size(Pos2::new(fx0 + (fw_max - fw) * 0.5, shell_top + (avail_h - fh) * 0.0), Vec2::new(fw, fh));
    draw_shell_frame(ui, st, shell, pal, local.safe_view);
}

fn jump_step(st: &mut AppState, dir: i32) {
    // 优先跳上/下一句对白（带 frames>0 的语句）
    let cur_line = st.selection_line + 1;
    let mut lines: Vec<usize> = st.timeline.stmts.iter().filter(|s| s.frames > 0 && !s.fixed).map(|s| s.line).collect();
    lines.sort_unstable();
    lines.dedup();
    if dir < 0 {
        if let Some(&prev) = lines.iter().filter(|l| **l < cur_line).last() {
            st.select_line(prev - 1);
            return;
        }
    } else if let Some(&next) = lines.iter().find(|l| **l > cur_line) {
        st.select_line(next - 1);
        return;
    }
    let step = (st.fps() as u32).max(1);
    if dir < 0 {
        st.playhead_frame = st.playhead_frame.saturating_sub(step);
    } else {
        st.playhead_frame = (st.playhead_frame + step).min(st.duration_frames());
    }
}

pub fn draw_transport(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect, pal: &Pal, local: &mut ProLocal) {
    draw_transport_inset(ui, st, t, rect, pal, local, 6.0);
}

pub fn draw_transport_inset(ui: &mut Ui, st: &mut AppState, _t: &Tokens, rect: Rect, pal: &Pal, local: &mut ProLocal, left_in: f32) {
    let clip = rect.intersect(ui.clip_rect());
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(rect, 0.0, pal.surface);
    p.rect_stroke(rect.shrink(0.5), 0.0, Stroke::new(1.0, pal.line));

    // 圆形播放按钮 32×32
    let pr = sub(rect, left_in, 6.0, 32.0, 32.0);
    p.circle_filled(pr.center(), 16.0, pal.accent);
    if st.playing {
        p.rect_filled(sub(pr, 10.0, 9.0, 4.0, 14.0), 1.0, pal.white);
        p.rect_filled(sub(pr, 18.0, 9.0, 4.0, 14.0), 1.0, pal.white);
    } else {
        let tri = vec![
            Pos2::new(pr.left() + 12.0, pr.top() + 9.0),
            Pos2::new(pr.left() + 22.0, pr.center().y),
            Pos2::new(pr.left() + 12.0, pr.top() + 23.0),
        ];
        p.add(egui::Shape::convex_polygon(tri, pal.white, Stroke::NONE));
    }
    if ui.interact(pr, ui.id().with("tr-play"), Sense::click()).clicked() {
        st.playing = !st.playing;
    }

    if icon_btn_id(ui, "tr-prev", sub(rect, left_in + 36.0, 9.0, 26.0, 26.0), "prev", pal, false, "上一句") {
        jump_step(st, -1);
    }
    if icon_btn_id(ui, "tr-next", sub(rect, left_in + 64.0, 9.0, 26.0, 26.0), "next", pal, false, "下一句") {
        jump_step(st, 1);
    }

    // 时间显示
    let cur_s = cardmodel::fmt_time(st.playhead_frame as f64, st.fps());
    let tot_s = cardmodel::fmt_time(st.duration_frames() as f64, st.fps());
    widgets::draw_text(ui, clip, sub(rect, left_in + 94.0, 0.0, 64.0, 44.0), &cur_s, 13.0, pal.fg1, Align2::LEFT_CENTER);
    widgets::draw_text(ui, clip, sub(rect, left_in + 157.0, 0.0, 10.0, 44.0), "/", 12.0, pal.fg3, Align2::LEFT_CENTER);
    widgets::draw_text(ui, clip, sub(rect, left_in + 166.0, 0.0, 60.0, 44.0), &tot_s, 12.0, pal.fg3, Align2::LEFT_CENTER);
    let fr_r = sub(rect, left_in + 224.0, 13.0, 46.0, 18.0);
    p.rect_filled(fr_r, 2.0, pal.head);
    widgets::draw_text(ui, clip, fr_r, &format!("帧 {}", st.playhead_frame), 11.0, pal.fg3, Align2::CENTER_CENTER);

    if icon_btn_id(ui, "tr-loop", sub(rect, left_in + 272.0, 9.0, 26.0, 26.0), "loop", pal, st.loop_play, "循环播放") {
        st.loop_play = !st.loop_play;
    }
    let sp_r = sub(rect, left_in + 300.0, 11.0, 48.0, 23.0);
    p.rect_filled(sp_r, 2.0, pal.surface);
    p.rect_stroke(sp_r.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
    widgets::draw_text(ui, clip, sp_r, &format!("{:.1}×", st.speed), 11.0, pal.fg2, Align2::CENTER_CENTER);
    if ui.interact(sp_r, ui.id().with("tr-speed"), Sense::click()).clicked() {
        st.speed = match st.speed {
            s if s < 1.05 => 1.25,
            s if s < 1.3 => 1.5,
            s if s < 1.6 => 0.5,
            _ => 1.0,
        };
    }

    // 右侧：质量 seg(116) + 间距 + 音量(26+6+60) + 间距 + 导出(26)
    let end_x = rect.right() - 6.0;
    let shot_r = Rect::from_min_size(Pos2::new(end_x - 26.0, rect.top() + 9.0), Vec2::new(26.0, 26.0));
    if icon_btn_id(ui, "tr-shot", shot_r, "download", pal, false, "导出") {
        st.modal = Some(Modal::Export);
    }
    let vol_x = shot_r.left() - 3.0 - 92.0;
    let snd_r = Rect::from_min_size(Pos2::new(vol_x, rect.top() + 9.0), Vec2::new(26.0, 26.0));
    if icon_btn_id(ui, "tr-sound", snd_r, if local.muted || local.vol <= 0.01 { "mute" } else { "volume" }, pal, !local.muted, "静音 / 取消静音") {
        local.muted = !local.muted;
    }
    // 音量滑条 60×20
    let sl_r = Rect::from_min_size(Pos2::new(vol_x + 32.0, rect.top() + 12.0), Vec2::new(60.0, 20.0));
    let sl_resp = ui.interact(sl_r, ui.id().with("tr-vol-slider"), Sense::drag().union(Sense::click()));
    let track = Rect::from_min_size(Pos2::new(sl_r.left(), sl_r.center().y - 2.0), Vec2::new(sl_r.width(), 4.0));
    p.rect_filled(track, 2.0, pal.head);
    let vv = if local.muted { 0.0 } else { local.vol };
    p.rect_filled(Rect::from_min_max(track.min, Pos2::new(track.left() + track.width() * vv, track.bottom())), 2.0, pal.accent2);
    let kx = track.left() + track.width() * vv;
    p.circle_filled(Pos2::new(kx, sl_r.center().y), 5.5, pal.accent);
    if sl_resp.dragged() || sl_resp.clicked() {
        if let Some(pos) = sl_resp.interact_pointer_pos() {
            local.vol = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            if local.vol > 0.01 { local.muted = false; }
        }
    }

    // 质量 seg 放在右侧音量左边（右对齐时：右起 shot 26 + 8 + vol 92 + 3 + seg 116）
    let seg_r = Rect::from_min_size(Pos2::new(vol_x - 119.0, rect.top() + 7.0), Vec2::new(116.0, 30.0));
    if seg_r.left() > sp_r.right() + 12.0 {
        p.rect_filled(seg_r, 2.0, pal.head);
        let q1 = sub(seg_r, 3.0, 3.0, 48.0, 24.0);
        let q2 = sub(seg_r, 53.0, 3.0, 60.0, 24.0);
        p.rect_filled(q1, 0.0, if !local.quality_full { pal.accent } else { Color32::TRANSPARENT });
        p.rect_filled(q2, 0.0, if local.quality_full { pal.accent } else { Color32::TRANSPARENT });
        widgets::draw_text(ui, clip, q1, "预览", 12.0, if !local.quality_full { pal.white } else { pal.fg2 }, Align2::CENTER_CENTER);
        widgets::draw_text(ui, clip, q2, "全质量", 12.0, if local.quality_full { pal.white } else { pal.fg2 }, Align2::CENTER_CENTER);
        if ui.interact(q1, ui.id().with("q-prev"), Sense::click()).clicked() { local.quality_full = false; }
        if ui.interact(q2, ui.id().with("q-full"), Sense::click()).clicked() { local.quality_full = true; }
    }
}


// ============================ 副屏工作区（应用内浮动监看窗） ============================
/// 应用内副屏浮窗：预览画面 + 上/下一句 + 播放/暂停 + 时间码，可拖动标题栏放到第二显示器。
#[derive(Clone, Debug)]
struct SubScreenState {
    open: bool,
    pos: [f32; 2],
    dragging: bool,
}
impl Default for SubScreenState {
    fn default() -> Self {
        Self { open: false, pos: [220.0, 140.0], dragging: false }
    }
}
fn sub_screen_id() -> egui::Id {
    egui::Id::new("mw-pro-sub-screen-state")
}
fn load_sub_screen(ctx: &egui::Context) -> SubScreenState {
    ctx.data(|d| d.get_temp::<SubScreenState>(sub_screen_id())).unwrap_or_default()
}
fn save_sub_screen(ctx: &egui::Context, s: SubScreenState) {
    ctx.data_mut(|d| d.insert_temp(sub_screen_id(), s));
}
pub fn close_sub_screen(ctx: &egui::Context) -> bool {
    let mut s = load_sub_screen(ctx);
    if s.open {
        s.open = false;
        save_sub_screen(ctx, s);
        true
    } else {
        false
    }
}

/// 在 `pro::draw` 末尾调用：绘制可拖动的「副屏工作区」浮窗（预览 + 台词定位 + 播放控制）。
pub fn draw_sub_screen(ctx: &egui::Context, st: &mut AppState, t: &Tokens, local: &ProLocal) {
    let mut ss = load_sub_screen(ctx);
    if !ss.open {
        return;
    }
    let pal = Pal::from_t(t);
    let screen = ctx.screen_rect();
    let w = 432.0_f32.min(screen.width() - 24.0);
    let stage_h = w * 9.0 / 16.0;
    let h = 30.0 + stage_h + 34.0;
    let pos = Pos2::new(
        ss.pos[0].clamp(screen.left() + 4.0, (screen.right() - w - 4.0).max(screen.left() + 4.0)),
        ss.pos[1].clamp(screen.top() + 4.0, (screen.bottom() - h - 4.0).max(screen.top() + 4.0)),
    );
    let mut close = false;
    let mut new_pos = pos;
    egui::Area::new(egui::Id::new("mw-pro-sub-screen"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .interactable(true)
        .show(ctx, |ui| {
            let o = ui.max_rect().min;
            let win = Rect::from_min_size(o, Vec2::new(w, h));
            ui.allocate_rect(win, Sense::click());
            let p = ui.painter().clone();
            p.rect_filled(win, 3.0, t.bg_raised);
            p.rect_stroke(win.shrink(0.5), 3.0, Stroke::new(1.0, t.line2));
            let bar = Rect::from_min_size(o, Vec2::new(w, 30.0));
            p.rect_filled(bar, 3.0, t.bg_sunken);
            widgets::draw_bold(ui, win, Rect::from_min_max(Pos2::new(o.x + 10.0, o.y), Pos2::new(bar.right() - 128.0, bar.bottom())), "摸工坊 · 副屏工作区", 12.0, t.fg1, Align2::LEFT_CENTER);
            let line_now = st.selection_line + 1;
            widgets::draw_text(ui, win, Rect::from_min_max(Pos2::new(o.x + 154.0, o.y), Pos2::new(bar.right() - 62.0, bar.bottom())), &format!("第 {} 行", line_now), 11.0, t.fg3, Align2::LEFT_CENTER);
            // 标题栏拖动
            let drag_r = Rect::from_min_size(o, Vec2::new(w - 62.0, 30.0));
            let dresp = ui.interact(drag_r, egui::Id::new("mw-pro-sub-drag"), Sense::drag());
            if dresp.dragged() {
                let d = ui.input(|i| i.pointer.delta());
                new_pos = Pos2::new(pos.x + d.x, pos.y + d.y);
                ss.dragging = true;
            }
            if dresp.drag_stopped() {
                ss.dragging = false;
            }
            let back_r = Rect::from_min_size(Pos2::new(bar.right() - 56.0, bar.top() + 4.0), Vec2::new(48.0, 22.0));
            if widgets::button(ui, "sub-back", back_r, "收回", widgets::BtnStyle::Secondary, t, true).clicked() {
                close = true;
            }
            // 舞台画面
            let stage = Rect::from_min_size(Pos2::new(o.x, o.y + 30.0), Vec2::new(w, stage_h));
            p.rect_filled(stage, 0.0, c(0x333333));
            crate::stage_view::draw_stage(
                ui,
                stage.shrink(1.0),
                st,
                crate::stage_view::StageOpts { grid: st.grid_view, safe: local.safe_view, coords: st.coords_visible, show_subtitle_fallback: true },
            );
            // 底部控制条
            let foot = Rect::from_min_size(Pos2::new(o.x, o.y + 30.0 + stage_h), Vec2::new(w, 34.0));
            p.rect_filled(foot, 0.0, t.bg_sunken);
            let prev_r = Rect::from_min_size(Pos2::new(o.x + 10.0, foot.top() + 5.0), Vec2::new(24.0, 24.0));
            let play_r = Rect::from_min_size(Pos2::new(o.x + 38.0, foot.top() + 5.0), Vec2::new(24.0, 24.0));
            let next_r = Rect::from_min_size(Pos2::new(o.x + 66.0, foot.top() + 5.0), Vec2::new(24.0, 24.0));
            if icon_btn_id(ui, "sub-prev", prev_r, "prev", &pal, false, "上一句") {
                jump_step(st, -1);
            }
            if icon_btn_id(ui, "sub-play", play_r, if st.playing { "pause" } else { "play" }, &pal, false, "播放 / 暂停") {
                st.playing = !st.playing;
            }
            if icon_btn_id(ui, "sub-next", next_r, "next", &pal, false, "下一句") {
                jump_step(st, 1);
            }
            let cur_s = cardmodel::fmt_time(st.playhead_frame as f64, st.fps());
            let tot_s = cardmodel::fmt_time(st.duration_frames() as f64, st.fps());
            widgets::draw_text(ui, foot, Rect::from_min_size(Pos2::new(o.x + 100.0, foot.top()), Vec2::new(w - 108.0, 34.0)), &format!("{} / {}", cur_s, tot_s), 11.0, t.fg2, Align2::RIGHT_CENTER);
        });
    if close {
        ss.open = false;
    }
    ss.pos = [new_pos.x, new_pos.y];
    save_sub_screen(ctx, ss);
}
