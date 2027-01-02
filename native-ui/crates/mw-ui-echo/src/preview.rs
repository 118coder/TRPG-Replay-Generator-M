//! 舞台预览（原生简化合成器）：按当前选中句绘制 16:9 画面、角色站位示意、气泡文字与字幕。
//! 仅消费编译结果里的既有字段（不另算时间/槽位）；复杂特效按能力矩阵诚实标注。

use crate::widgets::{self, Icon};
use egui::{Align2, Pos2, Rect, Stroke, Ui, Vec2};
use mw_ui_core::backend::SegmentSummary;
use mw_ui_core::state::AppState;
use mw_ui_core::tokens::{luminance, Tokens};
use egui::Color32;

/// 语义标签色：返回 (bg, fg)（fg 按对比度选黑/白，对齐 echo 亮色标签规则）。
pub fn kind_style(t: &Tokens, kind: usize) -> (Color32, Color32) {
    let idx = kind.min(11);
    let bg = t.kind[idx];
    let fg = if luminance(bg) > 0.42 {
        Color32::from_rgb(0x16, 0x16, 0x16)
    } else {
        Color32::from_rgb(0xff, 0xff, 0xff)
    };
    (bg, fg)
}

/// 把一行剧本归类到 12 类之一（0 对白 1 旁白 2 场景 3 演出 4 逻辑 5 音乐 6 音效 7 背景 8 特效 9 标题 10 骰子 11 注释）。
pub fn classify_line(line: &str) -> (&'static str, usize) {
    let s = line.trim();
    if s.is_empty() {
        return ("空行", 11);
    }
    if s.starts_with('#') {
        return ("注释", 11);
    }
    if let Some(rest) = s.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let name = rest[..end].trim();
            let label = match name {
                "旁白" | "独白" => "旁白",
                "场景" => "场景",
                "标题" => "标题",
                "音乐" | "BGM" => "音乐",
                "音效" | "SE" => "音效",
                "特效" => "特效",
                "骰子" => "骰子",
                _ if name.is_empty() => "演出",
                _ => "对白",
            };
            let idx = match label {
                "对白" => 0,
                "旁白" => 1,
                "场景" => 2,
                "音乐" => 5,
                "音效" => 6,
                "特效" => 8,
                "标题" => 9,
                "骰子" => 10,
                _ => 3,
            };
            return (label, idx);
        }
    }
    if s.starts_with('<') {
        return ("指令", 4);
    }
    if s.starts_with("背景") || s.contains("背景=") {
        return ("背景", 7);
    }
    ("演出", 3)
}

/// 提取说话人（`[名字]`）与正文。
pub fn split_line(line: &str) -> (String, String) {
    let s = line.trim();
    if let Some(rest) = s.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let name = rest[..end].trim().to_string();
            let body = rest[end + 1..].trim().to_string();
            return (name, body);
        }
    }
    (String::new(), s.to_string())
}

/// 在 `rect` 内画 16:9 舞台（自动 letterbox）。
pub fn draw_stage(ui: &Ui, st: &AppState, t: &Tokens, rect: Rect, show_grid: bool, show_safe: bool, mirror: bool) {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip.intersect(rect));
    p.rect_filled(rect, 0.0, t.bg_inverse);

    // 16:9 letterbox
    let (sw, sh) = {
        let avail_w = rect.width();
        let avail_h = rect.height();
        if avail_w / avail_h > 16.0 / 9.0 {
            (avail_h * 16.0 / 9.0, avail_h)
        } else {
            (avail_w, avail_w * 9.0 / 16.0)
        }
    };
    let stage = Rect::from_center_size(rect.center(), Vec2::new(sw, sh));
    // 用逻辑 1920×1080 坐标系映射
    let sx = sw / 1920.0;
    let sy = sh / 1080.0;

    // 背景：按当前句序号选一个稳定的深色调，叠加渐变感条纹
    let seg = st.current_segment().cloned().unwrap_or_default();
    let line_text = st.rgl.lines().nth(st.selection_line).unwrap_or("");
    let (speaker, body) = split_line(line_text);
    let (kind_label, kind_idx) = classify_line(line_text);
    let hue_pick = [
        Color32::from_rgb(0x1c, 0x27, 0x3a),
        Color32::from_rgb(0x2a, 0x21, 0x33),
        Color32::from_rgb(0x1e, 0x30, 0x2c),
        Color32::from_rgb(0x33, 0x26, 0x20),
        Color32::from_rgb(0x22, 0x22, 0x2c),
    ];
    let bg = hue_pick[(st.selection_line + kind_idx) % hue_pick.len()];
    p.rect_filled(stage, 0.0, bg);
    // 简单“墙面/地面”分层
    let horizon = stage.top() + sh * 0.62;
    p.rect_filled(Rect::from_min_max(Pos2::new(stage.left(), horizon), stage.max), 0.0, Color32::from_rgb(0x14, 0x14, 0x18));
    p.line_segment([Pos2::new(stage.left(), horizon), Pos2::new(stage.right(), horizon)], Stroke::new(1.0, Color32::from_white_alpha(28)));

    // 角色立绘占位：对白句画说话人（中/右），旁白句画两名在场角色剪影
    let draw_actor = |cx_ratio: f32, color: Color32, label: &str, dim: bool| {
        let cx = stage.left() + sw * cx_ratio;
        let base_y = stage.bottom() - sh * 0.12;
        let h = sh * 0.52;
        let w = h * 0.42;
        let head_r = w * 0.26;
        let a = if dim { 120 } else { 230 };
        let c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a);
        // 身体（圆角梯形近似）
        let body = Rect::from_min_max(Pos2::new(cx - w * 0.42, base_y - h + head_r * 2.2), Pos2::new(cx + w * 0.42, base_y));
        p.rect_filled(body, w * 0.3, c);
        p.circle_filled(Pos2::new(cx, base_y - h + head_r * 1.04), head_r, c);
        if !label.is_empty() {
            let nr = Rect::from_center_size(Pos2::new(cx, base_y + 14.0), Vec2::new(widgets::text_width(ui, label, 12.0) + 16.0, 20.0));
            p.rect_filled(nr, 2.0, Color32::from_black_alpha(140));
            widgets::draw_text(ui, clip, nr, label, 12.0, Color32::from_rgb(0xf0, 0xf0, 0xf0), Align2::CENTER_CENTER);
        }
    };
    let name_a = if speaker.is_empty() { "角色 A".to_string() } else { speaker.clone() };
    let is_dialog = kind_idx == 0;
    if is_dialog {
        draw_actor(0.30, Color32::from_rgb(0x5c, 0x6b, 0x8a), "角色 A", true);
        draw_actor(0.66, t.accent, &name_a, false);
    } else {
        draw_actor(0.32, Color32::from_rgb(0x5c, 0x6b, 0x8a), "角色 A", false);
        draw_actor(0.68, Color32::from_rgb(0x8a, 0x6a, 0x9c), "角色 B", false);
    }

    // 气泡：对白显示在说话人上方；旁白显示为底部字幕
    if !body.is_empty() {
        let fs = (sh * 0.038).clamp(11.0, 18.0);
        if is_dialog {
            let bw = sw * 0.34;
            let bh = sh * 0.16;
            let center = Pos2::new(stage.left() + sw * 0.66, stage.top() + sh * 0.30);
            let bubble = Rect::from_center_size(center, Vec2::new(bw, bh));
            p.rect_filled(bubble, t.r(4) + 4.0, Color32::from_rgb(0xff, 0xff, 0xff));
            p.rect_stroke(bubble, egui::Rounding::same(t.r(4) + 4.0), Stroke::new(1.0, t.line2));
            let inner = bubble.shrink2(Vec2::new(10.0, 7.0));
            let text_color = Color32::from_rgb(0x22, 0x22, 0x22);
            // 简单折行：按字符宽度近似
            let max_chars = ((inner.width() / fs) as usize).max(6);
            let chars: Vec<char> = body.chars().collect();
            let mut ty = inner.top();
            for chunk in chars.chunks(max_chars).take(3) {
                let s: String = chunk.iter().collect();
                widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(inner.left(), ty), Pos2::new(inner.right(), ty + fs * 1.5)), &s, fs, text_color, Align2::LEFT_CENTER);
                ty += fs * 1.45;
                if ty > inner.bottom() {
                    break;
                }
            }
        } else {
            let sub = Rect::from_min_size(Pos2::new(stage.left() + sw * 0.08, stage.bottom() - sh * 0.15), Vec2::new(sw * 0.84, sh * 0.10));
            widgets::draw_text_fit(ui, clip, sub, &body, fs, Color32::from_rgb(0xf5, 0xf5, 0xf5), Align2::CENTER_CENTER);
        }
    }

    // 构图网格 / 安全区
    if show_grid {
        let gc = Color32::from_white_alpha(46);
        for i in 1..3 {
            let x = stage.left() + sw * i as f32 / 3.0;
            p.line_segment([Pos2::new(x, stage.top()), Pos2::new(x, stage.bottom())], Stroke::new(1.0, gc));
            let y = stage.top() + sh * i as f32 / 3.0;
            p.line_segment([Pos2::new(stage.left(), y), Pos2::new(stage.right(), y)], Stroke::new(1.0, gc));
        }
    }
    if show_safe {
        let safe = stage.shrink2(Vec2::new(sw * 0.05, sh * 0.05));
        p.rect_stroke(safe, 0.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 90)));
    }

    // 镜像画布（AVG 简化为左右对称标记）
    if mirror {
        let c = Color32::from_rgba_unmultiplied(255, 255, 255, 70);
        p.line_segment([Pos2::new(stage.center().x, stage.top()), Pos2::new(stage.center().x, stage.bottom())], Stroke::new(1.0, c));
    }

    // 顶部左：时间徽标；顶部右：能力标注
    let badge = Rect::from_min_size(Pos2::new(stage.left() + 6.0, stage.top() + 6.0), Vec2::new(126.0, 20.0));
    p.rect_filled(badge, 2.0, Color32::from_black_alpha(150));
    let secs = st.playhead_frame as f32 / 30.0;
    let time_txt = format!("{:02}:{:05.2}", (secs / 60.0) as u32, secs % 60.0);
    widgets::draw_text(ui, clip, badge, &format!("{time_txt}  ·  30 fps"), 11.0, Color32::from_rgb(0xee, 0xee, 0xee), Align2::CENTER_CENTER);
    let tag = "原生简化舞台预览";
    let tw = widgets::text_width(ui, tag, 11.0) + 12.0;
    let tag_r = Rect::from_min_size(Pos2::new(stage.right() - tw - 6.0, stage.top() + 6.0), Vec2::new(tw, 20.0));
    p.rect_filled(tag_r, 2.0, Color32::from_black_alpha(130));
    widgets::draw_text(ui, clip, tag_r, tag, 11.0, Color32::from_rgb(0xdd, 0xdd, 0xdd), Align2::CENTER_CENTER);

    // 底部：当前句标签 + 文本
    if st.has_project() {
        let info = if seg.label.is_empty() {
            format!("第 {} 句 · {}", st.selection_line + 1, kind_label)
        } else {
            format!("第 {} 句 · {} · {}", st.selection_line + 1, kind_label, seg.label)
        };
        let ir = Rect::from_min_size(Pos2::new(stage.left() + 6.0, stage.bottom() - 26.0), Vec2::new((widgets::text_width(ui, &info, 11.0) + 14.0).min(sw - 12.0), 20.0));
        p.rect_filled(ir, 2.0, Color32::from_black_alpha(150));
        widgets::draw_text_fit(ui, clip, ir.shrink2(Vec2::new(6.0, 0.0)), &info, 11.0, Color32::from_rgb(0xee, 0xee, 0xee), Align2::LEFT_CENTER);
    } else {
        let r = Rect::from_center_size(stage.center(), Vec2::new(320.0, 28.0));
        widgets::draw_text(ui, clip, r, "尚未打开工程 · 请从首页打开或新建", 13.0, Color32::from_rgb(0xcc, 0xcc, 0xcc), Align2::CENTER_CENTER);
    }
}

/// 播放控制条（预览下方，32px）。
pub fn draw_transport(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect) {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(rect, 0.0, t.bg_surface);
    p.line_segment([Pos2::new(rect.left(), rect.top() + 0.5), Pos2::new(rect.right(), rect.top() + 0.5)], Stroke::new(1.0, t.line1));
    let cy = rect.center().y;
    let h = 24.0;
    let mut x = rect.left() + 6.0;

    // 上一句
    let r = Rect::from_min_size(Pos2::new(x, cy - h / 2.0), Vec2::new(26.0, h));
    if widgets::button(ui, "tr-prev", r, "", widgets::BtnStyle::Icon, t, true).on_hover_text("上一句（↑）").clicked() {
        if st.selection_line > 0 {
            st.select_line(st.selection_line - 1);
        }
    }
    { let p = ui.painter().with_clip_rect(clip); widgets::draw_icon(&p, Rect::from_center_size(r.center(), Vec2::splat(15.0)), Icon::Prev, t.fg2); }
    x += 28.0;

    // 播放 / 暂停（主色圆形）
    let pr = Rect::from_center_size(Pos2::new(x + 14.0, cy), Vec2::splat(26.0));
    let resp = ui.interact(pr, ui.id().with("tr-play"), egui::Sense::click());
    {
        let p = ui.painter().with_clip_rect(clip);
        let bg = if resp.is_pointer_button_down_on() { t.solid_press } else if resp.hovered() { t.solid_hover } else { t.solid };
        p.circle_filled(pr.center(), 13.0, bg);
        widgets::draw_icon(&p, Rect::from_center_size(pr.center(), Vec2::splat(14.0)), if st.playing { Icon::Pause } else { Icon::Play }, t.fg_on_accent);
    }
    if resp.on_hover_text("播放 / 暂停 Space").clicked() {
        if st.has_project() {
            st.playing = !st.playing;
        }
    }
    x += 34.0;

    // 下一句
    let r = Rect::from_min_size(Pos2::new(x, cy - h / 2.0), Vec2::new(26.0, h));
    if widgets::button(ui, "tr-next", r, "", widgets::BtnStyle::Icon, t, true).on_hover_text("下一句（↓）").clicked() {
        if st.selection_line + 1 < st.line_count() {
            st.select_line(st.selection_line + 1);
        }
    }
    { let p = ui.painter().with_clip_rect(clip); widgets::draw_icon(&p, Rect::from_center_size(r.center(), Vec2::splat(15.0)), Icon::Next, t.fg2); }
    x += 30.0;

    // 循环
    let r = Rect::from_min_size(Pos2::new(x, cy - h / 2.0), Vec2::new(26.0, h));
    let resp = widgets::button(ui, "tr-loop", r, "", widgets::BtnStyle::Icon, t, true).on_hover_text("循环播放");
    {
        let p = ui.painter().with_clip_rect(clip);
        widgets::draw_icon(&p, Rect::from_center_size(r.center(), Vec2::splat(15.0)), Icon::Loop, if st.loop_play { t.accent_ink } else { t.fg2 });
    }
    if resp.clicked() {
        st.loop_play = !st.loop_play;
    }
    x += 30.0;

    // 倍速
    let r = Rect::from_min_size(Pos2::new(x, cy - h / 2.0), Vec2::new(42.0, h));
    if widgets::button_ex(ui, "tr-speed", r, &format!("{:.1}×", st.speed), widgets::BtnStyle::Chip, t, true, Some(t.f(1))).clicked() {
        st.speed = match st.speed {
            x if x < 0.75 => 1.0,
            x if x < 1.25 => 1.5,
            x if x < 1.75 => 2.0,
            _ => 0.5,
        };
    }
    x += 46.0;

    // 画面质量三档（装饰 segmented）
    let seg_r = Rect::from_min_size(Pos2::new(x, cy - 11.0), Vec2::new(126.0, 22.0));
    if let Some(i) = widgets::segmented(ui, t, seg_r, "tr-quality", &[("30fps", true), ("高清", false), ("原始", false)], t.f(1)) {
        st.toast(mw_ui_core::ToastLevel::Info, &format!("预览画质档位 {}：原生舞台为简化预览，导出画质以服务端为准", i + 1));
    }
    x = seg_r.right() + 6.0;

    // 右侧：声音 + 导出当前帧 + 退出预览
    let mut rx = rect.right() - 6.0;
    let r = Rect::from_min_size(Pos2::new(rx - 26.0, cy - h / 2.0), Vec2::new(26.0, h));
    rx = r.left() - 2.0;
    if widgets::button(ui, "tr-shot", r, "", widgets::BtnStyle::Icon, t, true).on_hover_text("导出当前帧 PNG").clicked() {
        st.toast(mw_ui_core::ToastLevel::Info, "导出当前帧 PNG 由完整版/服务端完成");
    }
    { let p = ui.painter().with_clip_rect(clip); widgets::draw_icon(&p, Rect::from_center_size(r.center(), Vec2::splat(15.0)), Icon::Download, t.fg2); }
    let r = Rect::from_min_size(Pos2::new(rx - 26.0, cy - h / 2.0), Vec2::new(26.0, h));
    rx = r.left() - 2.0;
    if widgets::button(ui, "tr-sound", r, "", widgets::BtnStyle::Icon, t, true).on_hover_text("声音开关（原生端静音，完整版可播）").clicked() {
        st.toast(mw_ui_core::ToastLevel::Info, "原生端暂不播放音频；完整版可听");
    }
    {
        let p = ui.painter().with_clip_rect(clip);
        widgets::draw_icon(&p, Rect::from_center_size(r.center(), Vec2::splat(15.0)), Icon::Music, t.fg2);
        // 静音斜线
        p.line_segment([Pos2::new(r.center().x - 6.0, r.center().y - 6.0), Pos2::new(r.center().x + 6.0, r.center().y + 6.0)], Stroke::new(1.4, t.danger));
    }
    let _ = rx;
}

/// 当前句对应的诊断。
pub fn diagnostics_for_line<'a>(st: &'a AppState, line_1based: usize) -> Vec<&'a mw_ui_core::backend::Diagnostic> {
    st.diagnostics.iter().filter(|d| d.line == line_1based).collect()
}

pub fn segment_of(st: &AppState, line_idx: usize) -> Option<&SegmentSummary> {
    st.segments.get(line_idx)
}
