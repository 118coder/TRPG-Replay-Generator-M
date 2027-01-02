//! echo 原生前端的基础控件：全部按 echo token 自绘（颜色/圆角/字号/高度不写死）。
//! 只使用 egui 的 Painter / interact / 文本测量，不依赖 egui 默认皮肤。

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Response, Rounding, Sense, Stroke, Ui, Vec2};
use mw_ui_core::tokens::Tokens;

pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

pub static BOLD_READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 粗体字体族（宿主加载 msyhbd / 思源黑体粗体；未就绪时回退常规字形，绝不触发缺字族 panic）。
pub fn bold_font(size: f32) -> FontId {
    if BOLD_READY.load(std::sync::atomic::Ordering::Relaxed) {
        FontId::new(size, egui::FontFamily::Name("mw-bold".into()))
    } else {
        FontId::proportional(size)
    }
}

pub fn draw_bold(ui: &Ui, clip: Rect, area: Rect, text: &str, size: f32, color: Color32, align: Align2) -> Rect {
    let g = ui.painter().layout_no_wrap(text.to_owned(), bold_font(size), color);
    let rect = align.align_size_within_rect(g.size(), area);
    ui.painter().with_clip_rect(clip).galley(rect.min, g, color);
    rect
}

pub fn draw_bold_fit(ui: &Ui, clip: Rect, area: Rect, text: &str, size: f32, color: Color32, align: Align2) -> Rect {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), bold_font(size), color, area.width().max(8.0));
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let g = ui.painter().layout_job(job);
    let rect = align.align_size_within_rect(g.size(), area);
    ui.painter().with_clip_rect(clip).galley(rect.min, g, color);
    rect
}

pub fn bold_width(ui: &Ui, text: &str, size: f32) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), bold_font(size), Color32::WHITE).size().x
}

pub fn galley(ui: &Ui, text: &str, size: f32, color: Color32, max_w: Option<f32>) -> std::sync::Arc<egui::Galley> {
    let fid = font(size);
    match max_w {
        None => ui.painter().layout_no_wrap(text.to_owned(), fid, color),
        Some(w) => {
            let mut job = egui::text::LayoutJob::simple(text.to_owned(), fid, color, w.max(8.0));
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('…');
            ui.painter().layout_job(job)
        }
    }
}

pub fn text_width(ui: &Ui, text: &str, size: f32) -> f32 {
    galley(ui, text, size, Color32::WHITE, None).size().x
}

/// 在 `area` 内按 `align` 对齐绘制单行/多行文本，裁剪到 `clip`。返回文本实际矩形。
pub fn draw_text(ui: &Ui, clip: Rect, area: Rect, text: &str, size: f32, color: Color32, align: Align2) -> Rect {
    let g = galley(ui, text, size, color, None);
    let sz = g.size();
    let rect = align.align_size_within_rect(sz, area);
    ui.painter().with_clip_rect(clip).galley(rect.min, g, color);
    rect
}

/// 单行省略绘制（超宽自动截断加 …）。
pub fn draw_text_fit(ui: &Ui, clip: Rect, area: Rect, text: &str, size: f32, color: Color32, align: Align2) -> Rect {
    let g = galley(ui, text, size, color, Some(area.width().max(8.0)));
    let sz = g.size();
    let rect = align.align_size_within_rect(sz, area);
    ui.painter().with_clip_rect(clip).galley(rect.min, g, color);
    rect
}

/// 多行自动换行文本（用于正文/说明），返回占用高度。
pub fn draw_wrapped(ui: &Ui, clip: Rect, top_left: Pos2, max_w: f32, text: &str, size: f32, color: Color32, row_h: f32) -> f32 {
    let fid = font(size);
    let mut y = top_left.y;
    for line in text.split('\n') {
        let g = ui.painter().layout(line.to_owned(), fid.clone(), color, max_w.max(16.0));
        let h = g.size().y.max(row_h);
        ui.painter().with_clip_rect(clip).galley(Pos2::new(top_left.x, y), g, color);
        y += h;
    }
    y - top_left.y
}

pub fn fill_rect(painter: &Painter, rect: Rect, radius: f32, color: Color32) {
    if color.a() > 0 {
        painter.rect_filled(rect, Rounding::same(radius), color);
    }
}

pub fn stroke_rect(painter: &Painter, rect: Rect, radius: f32, color: Color32, width: f32) {
    if color.a() > 0 {
        painter.rect_stroke(rect, Rounding::same(radius), Stroke::new(width, color));
    }
}

pub fn panel(ui: &Ui, rect: Rect, fill: Color32, radius: f32, stroke: Option<Color32>) {
    let p = ui.painter().with_clip_rect(rect);
    fill_rect(&p, rect, radius, fill);
    if let Some(c) = stroke {
        stroke_rect(&p, rect.shrink(0.5), radius, c, 1.0);
    }
}

pub fn hline(ui: &Ui, clip: Rect, y: f32, x0: f32, x1: f32, color: Color32) {
    ui.painter().with_clip_rect(clip).line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], Stroke::new(1.0, color));
}

pub fn vline(ui: &Ui, clip: Rect, x: f32, y0: f32, y1: f32, color: Color32) {
    ui.painter().with_clip_rect(clip).line_segment([Pos2::new(x, y0), Pos2::new(x, y1)], Stroke::new(1.0, color));
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BtnStyle {
    Primary,
    Secondary,
    Ghost,
    Danger,
    Icon,
    Chip,
    /// Tab(bool)：是否选中
    Tab(bool),
    /// 透明无边框文字按钮（只 hover 变底色）
    Link,
}

/// 自绘按钮（五态：常态 / 悬停 / 按下 / 焦点 / 禁用）。label 可为空（用于只画图标的调用方）。
pub fn button_ex(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    rect: Rect,
    label: &str,
    style: BtnStyle,
    t: &Tokens,
    enabled: bool,
    text_size: Option<f32>,
) -> Response {
    let clip = ui.clip_rect();
    let resp = ui.interact(rect, ui.id().with(id), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();

    let (mut bg, mut fg, mut edge): (Color32, Color32, Option<Color32>) = match style {
        BtnStyle::Primary => {
            let bg = if pressed { t.solid_press } else if hovered { t.solid_hover } else { t.solid };
            (bg, t.fg_on_accent, None)
        }
        BtnStyle::Secondary => {
            let bg = if pressed { t.btn_press } else if hovered { t.btn_hover } else { t.btn };
            let edge = if hovered || pressed { t.btn_edge_hover } else { t.btn_edge };
            (bg, t.btn_fg, Some(edge))
        }
        BtnStyle::Ghost => {
            let bg = if pressed { t.press } else if hovered { t.hover } else { Color32::TRANSPARENT };
            let edge = if hovered || pressed { t.fg2 } else { t.outline };
            (bg, t.fg1, Some(edge))
        }
        BtnStyle::Danger => {
            let bg = if pressed { t.danger_solid_press } else if hovered { t.danger_solid_hover } else { t.danger_solid };
            (bg, t.fg_on_accent, None)
        }
        BtnStyle::Icon => {
            let bg = if pressed { t.press } else if hovered { t.hover } else { Color32::TRANSPARENT };
            let fg = if hovered { t.fg1 } else { t.fg2 };
            (bg, fg, None)
        }
        BtnStyle::Chip => {
            let bg = if hovered { t.hover } else { t.bg_sunken };
            (bg, t.fg2, Some(t.line1))
        }
        BtnStyle::Tab(active) => {
            if active {
                let bg = if pressed { t.solid_press } else if hovered { t.solid_hover } else { t.solid };
                (bg, t.fg_on_accent, None)
            } else {
                let bg = if pressed { t.press } else if hovered { t.hover } else { Color32::TRANSPARENT };
                (bg, t.fg2, None)
            }
        }
        BtnStyle::Link => {
            let bg = if pressed { t.press } else if hovered { t.hover } else { Color32::TRANSPARENT };
            (bg, t.accent_ink, None)
        }
    };
    if !enabled && !matches!(style, BtnStyle::Icon) {
        bg = if matches!(style, BtnStyle::Primary | BtnStyle::Danger) { t.btn } else { Color32::TRANSPARENT };
        fg = t.fg_disabled;
        edge = None;
    }

    let radius = match style {
        BtnStyle::Tab(_) => t.r(0),
        BtnStyle::Link => t.r(1),
        _ => t.r(1),
    };
    {
        let p = ui.painter().with_clip_rect(clip);
        fill_rect(&p, rect, radius, bg);
        if let Some(c) = edge {
            stroke_rect(&p, rect.shrink(0.5), radius, c, 1.0);
        }
        if resp.has_focus() {
            stroke_rect(&p, rect.shrink(0.5), radius, t.focus, 1.5);
        }
    }

    if !label.is_empty() {
        let size = text_size.unwrap_or(t.f(2));
        draw_text(ui, clip, rect.shrink2(Vec2::new(6.0, 0.0)), label, size, fg, Align2::CENTER_CENTER);
    }
    resp
}

pub fn button(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    rect: Rect,
    label: &str,
    style: BtnStyle,
    t: &Tokens,
    enabled: bool,
) -> Response {
    button_ex(ui, id, rect, label, style, t, enabled, None)
}

/// 把 egui 标准输入控件放进指定矩形（用于真正可输入的文本框/多行编辑器）。
pub fn hosted<R>(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut out = None;
    ui.allocate_ui_at_rect(rect, |ui| {
        ui.set_min_size(rect.size());
        ui.set_max_size(rect.size());
        out = Some(add(ui));
    });
    out.expect("hosted closure must run")
}

/// 单行输入框（echo 样式：白底/暗底 + 1px 描边 + 聚焦 accent 环）。
pub fn text_input(ui: &mut Ui, t: &Tokens, rect: Rect, id: impl std::hash::Hash, value: &mut String, hint: &str) -> Response {
    let clip = ui.clip_rect();
    let focused_id = ui.memory(|m| m.focused());
    let _ = focused_id;
    let painter = ui.painter().with_clip_rect(clip);
    fill_rect(&painter, rect, t.r(1), t.bg_raised);
    stroke_rect(&painter, rect.shrink(0.5), t.r(1), t.line1, 1.0);
    let inner = rect.shrink2(Vec2::new(6.0, 2.0));
    let resp = hosted(ui, inner, |ui| {
        ui.add(
            egui::TextEdit::singleline(value)
                .id(egui::Id::new(("mw-input", &id)))
                .frame(false)
                .font(font(t.f(2)))
                .text_color(t.fg1)
                .hint_text(egui::RichText::new(hint).color(t.fg_disabled).size(t.f(2)))
                .margin(egui::Margin::symmetric(0.0, 1.0))
                .desired_width(inner.width()),
        )
    });
    if resp.has_focus() {
        ui.painter().with_clip_rect(clip).rect_stroke(
            rect.shrink(0.5),
            Rounding::same(t.r(1)),
            Stroke::new(1.0, t.accent),
        );
    }
    resp
}

/// 多行文本区域（剧本编辑器等），返回 Response。
pub fn text_area(ui: &mut Ui, t: &Tokens, rect: Rect, id: impl std::hash::Hash, value: &mut String, font_size: f32) -> Response {
    let inner = rect.shrink2(Vec2::new(0.0, 0.0));
    hosted(ui, inner, |ui| {
        ui.add(
            egui::TextEdit::multiline(value)
                .id(egui::Id::new(("mw-area", &id)))
                .frame(false)
                .font(font(font_size))
                .text_color(t.fg1)
                .desired_width(inner.width())
                .desired_rows(8)
                .margin(egui::Margin::symmetric(6.0, 4.0)),
        )
    })
}

// ============================ 矢量图标（24×24 视区，线性描边）============================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Logo,
    Folder,
    Sparkle,
    Play,
    Pause,
    Plus,
    Save,
    Clock,
    Undo,
    Redo,
    Ai,
    Layout,
    Export,
    Settings,
    Help,
    Search,
    Film,
    Layers,
    Image,
    Music,
    User,
    Close,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    Check,
    Warning,
    Grid,
    Crosshair,
    Keyframe,
    Book,
    Home,
    Sliders,
    More,
    Command,
    ZoomIn,
    ZoomOut,
    Loop,
    Next,
    Prev,
    Download,
    PlayCircle,
}

pub fn draw_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height()) / 24.0;
    let o = rect.center() - Vec2::splat(12.0 * s);
    let pt = |x: f32, y: f32| Pos2::new(o.x + x * s, o.y + y * s);
    let w = (1.8 * s).max(1.1);
    let st = Stroke::new(w, color);
    let line = |x1: f32, y1: f32, x2: f32, y2: f32| {
        painter.line_segment([pt(x1, y1), pt(x2, y2)], st);
    };
    let boxr = |x: f32, y: f32, wd: f32, ht: f32, r: f32| {
        painter.rect_stroke(
            Rect::from_min_max(pt(x, y), pt(x + wd, y + ht)),
            Rounding::same(r * s),
            st,
        );
    };
    let circle = |cx: f32, cy: f32, r: f32| {
        painter.circle_stroke(pt(cx, cy), r * s, st);
    };
    match icon {
        Icon::Logo => {
            boxr(4.0, 4.0, 16.0, 16.0, 2.6);
            line(6.2, 16.5, 6.2, 8.0);
            line(6.2, 8.0, 9.2, 8.0);
            line(9.2, 8.0, 12.0, 12.5);
            line(12.0, 12.5, 14.8, 8.0);
            line(14.8, 8.0, 17.8, 8.0);
            line(17.8, 8.0, 17.8, 16.5);
        }
        Icon::Folder => {
            line(3.0, 7.0, 3.0, 18.0);
            line(3.0, 18.0, 21.0, 18.0);
            line(21.0, 18.0, 21.0, 9.0);
            line(3.0, 7.0, 9.0, 7.0);
            line(9.0, 7.0, 11.0, 9.0);
            line(11.0, 9.0, 21.0, 9.0);
        }
        Icon::Sparkle => {
            line(12.0, 3.5, 13.8, 10.2);
            line(13.8, 10.2, 20.5, 12.0);
            line(20.5, 12.0, 13.8, 13.8);
            line(13.8, 13.8, 12.0, 20.5);
            line(12.0, 20.5, 10.2, 13.8);
            line(10.2, 13.8, 3.5, 12.0);
            line(3.5, 12.0, 10.2, 10.2);
            line(10.2, 10.2, 12.0, 3.5);
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![pt(7.5, 4.8), pt(19.0, 12.0), pt(7.5, 19.2)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            painter.rect_filled(Rect::from_min_max(pt(6.5, 5.0), pt(10.0, 19.0)), Rounding::same(1.0), color);
            painter.rect_filled(Rect::from_min_max(pt(14.0, 5.0), pt(17.5, 19.0)), Rounding::same(1.0), color);
        }
        Icon::Plus => {
            line(12.0, 4.5, 12.0, 19.5);
            line(4.5, 12.0, 19.5, 12.0);
        }
        Icon::Save => {
            boxr(4.0, 4.0, 16.0, 16.0, 1.5);
            boxr(8.0, 4.0, 8.0, 5.5, 0.5);
            boxr(7.0, 13.0, 10.0, 7.0, 0.5);
        }
        Icon::Clock => {
            circle(12.0, 12.0, 8.5);
            line(12.0, 7.0, 12.0, 12.0);
            line(12.0, 12.0, 15.5, 14.0);
        }
        Icon::Undo => {
            line(8.5, 7.0, 4.5, 11.0);
            line(4.5, 11.0, 8.5, 15.0);
            line(4.5, 11.0, 14.0, 11.0);
            painter.add(egui::Shape::line(
                (0..=12).map(|i| {
                    let a = std::f32::consts::PI * (i as f32 / 12.0) - std::f32::consts::FRAC_PI_2;
                    pt(14.0 + 5.0 * a.cos(), 15.5 + 4.5 * a.sin())
                }).collect::<Vec<_>>(),
                st,
            ));
        }
        Icon::Redo => {
            line(15.5, 7.0, 19.5, 11.0);
            line(19.5, 11.0, 15.5, 15.0);
            line(19.5, 11.0, 10.0, 11.0);
            painter.add(egui::Shape::line(
                (0..=12).map(|i| {
                    let a = std::f32::consts::PI * (i as f32 / 12.0) - std::f32::consts::FRAC_PI_2;
                    pt(10.0 - 5.0 * a.cos(), 15.5 + 4.5 * a.sin())
                }).collect::<Vec<_>>(),
                st,
            ));
        }
        Icon::Ai => {
            line(10.5, 3.5, 12.0, 8.5);
            line(12.0, 8.5, 17.0, 10.0);
            line(17.0, 10.0, 12.0, 11.5);
            line(12.0, 11.5, 10.5, 16.5);
            line(10.5, 16.5, 9.0, 11.5);
            line(9.0, 11.5, 4.0, 10.0);
            line(4.0, 10.0, 9.0, 8.5);
            line(9.0, 8.5, 10.5, 3.5);
            line(17.5, 14.5, 18.3, 17.0);
            line(18.3, 17.0, 20.8, 17.8);
            line(20.8, 17.8, 18.3, 18.6);
            line(18.3, 18.6, 17.5, 21.0);
        }
        Icon::Layout => {
            boxr(3.5, 4.5, 17.0, 15.0, 1.5);
            line(9.5, 4.5, 9.5, 19.5);
            line(9.5, 11.0, 20.5, 11.0);
        }
        Icon::Export => {
            line(12.0, 4.0, 12.0, 15.0);
            line(8.0, 8.0, 12.0, 4.0);
            line(12.0, 4.0, 16.0, 8.0);
            line(4.5, 15.5, 4.5, 20.0);
            line(4.5, 20.0, 19.5, 20.0);
            line(19.5, 20.0, 19.5, 15.5);
        }
        Icon::Settings => {
            circle(12.0, 12.0, 3.0);
            circle(12.0, 12.0, 7.8);
            line(12.0, 2.5, 12.0, 4.2);
            line(12.0, 19.8, 12.0, 21.5);
            line(2.5, 12.0, 4.2, 12.0);
            line(19.8, 12.0, 21.5, 12.0);
        }
        Icon::Help => {
            circle(12.0, 12.0, 8.5);
            line(9.5, 9.5, 12.0, 7.5);
            line(12.0, 7.5, 14.5, 9.5);
            line(14.5, 9.5, 12.0, 12.5);
            line(12.0, 12.5, 12.0, 14.5);
            line(12.0, 17.0, 12.0, 17.2);
        }
        Icon::Search => {
            circle(10.5, 10.5, 6.2);
            line(15.2, 15.2, 20.0, 20.0);
        }
        Icon::Film => {
            boxr(3.5, 4.5, 17.0, 15.0, 1.0);
            line(8.0, 4.5, 8.0, 19.5);
            line(16.0, 4.5, 16.0, 19.5);
        }
        Icon::Layers => {
            painter.add(egui::Shape::convex_polygon(vec![pt(12.0, 3.5), pt(21.0, 8.2), pt(12.0, 12.9), pt(3.0, 8.2)], Color32::TRANSPARENT, st));
            line(3.0, 12.5, 12.0, 17.2);
            line(12.0, 17.2, 21.0, 12.5);
            line(3.0, 16.5, 12.0, 21.2);
            line(12.0, 21.2, 21.0, 16.5);
        }
        Icon::Image => {
            boxr(3.5, 4.5, 17.0, 15.0, 1.0);
            circle(8.5, 9.5, 1.6);
            line(5.0, 17.0, 10.0, 12.5);
            line(10.0, 12.5, 14.0, 16.0);
        }
        Icon::Music => {
            line(9.0, 17.0, 9.0, 6.5);
            line(9.0, 6.5, 18.5, 4.5);
            line(18.5, 4.5, 18.5, 15.0);
            painter.circle_filled(pt(7.0, 17.0), 2.2 * s, color);
            painter.circle_filled(pt(16.5, 15.0), 2.2 * s, color);
        }
        Icon::User => {
            circle(12.0, 8.5, 3.8);
            painter.add(egui::Shape::line(
                (0..=14).map(|i| {
                    let a = std::f32::consts::PI * (i as f32 / 14.0);
                    pt(12.0 + 7.0 * a.cos(), 20.5 - 6.0 * a.sin())
                }).collect::<Vec<_>>(),
                st,
            ));
        }
        Icon::Close => {
            line(6.0, 6.0, 18.0, 18.0);
            line(18.0, 6.0, 6.0, 18.0);
        }
        Icon::ChevronLeft => {
            line(14.5, 6.0, 8.5, 12.0);
            line(8.5, 12.0, 14.5, 18.0);
        }
        Icon::ChevronRight => {
            line(9.5, 6.0, 15.5, 12.0);
            line(15.5, 12.0, 9.5, 18.0);
        }
        Icon::ChevronDown => {
            line(6.0, 9.5, 12.0, 15.5);
            line(12.0, 15.5, 18.0, 9.5);
        }
        Icon::Check => {
            line(5.0, 12.5, 10.0, 17.5);
            line(10.0, 17.5, 19.0, 7.0);
        }
        Icon::Warning => {
            line(12.0, 4.0, 21.0, 19.5);
            line(21.0, 19.5, 3.0, 19.5);
            line(3.0, 19.5, 12.0, 4.0);
            line(12.0, 9.5, 12.0, 14.5);
            line(12.0, 17.0, 12.0, 17.2);
        }
        Icon::Grid => {
            boxr(4.0, 4.0, 16.0, 16.0, 1.0);
            line(12.0, 4.0, 12.0, 20.0);
            line(4.0, 12.0, 20.0, 12.0);
        }
        Icon::Crosshair => {
            circle(12.0, 12.0, 6.5);
            line(12.0, 2.5, 12.0, 6.0);
            line(12.0, 18.0, 12.0, 21.5);
            line(2.5, 12.0, 6.0, 12.0);
            line(18.0, 12.0, 21.5, 12.0);
        }
        Icon::Keyframe => {
            painter.add(egui::Shape::convex_polygon(vec![pt(12.0, 3.5), pt(20.5, 12.0), pt(12.0, 20.5), pt(3.5, 12.0)], color, Stroke::NONE));
        }
        Icon::Book => {
            boxr(4.0, 4.5, 16.0, 15.0, 1.0);
            line(8.0, 4.5, 8.0, 19.5);
        }
        Icon::Home => {
            line(3.5, 11.5, 12.0, 4.0);
            line(12.0, 4.0, 20.5, 11.5);
            line(6.0, 10.0, 6.0, 20.0);
            line(6.0, 20.0, 18.0, 20.0);
            line(18.0, 20.0, 18.0, 10.0);
        }
        Icon::Sliders => {
            line(4.0, 7.0, 20.0, 7.0);
            line(4.0, 12.0, 20.0, 12.0);
            line(4.0, 17.0, 20.0, 17.0);
            painter.circle_filled(pt(9.0, 7.0), 2.0 * s, color);
            painter.circle_filled(pt(15.0, 12.0), 2.0 * s, color);
            painter.circle_filled(pt(10.5, 17.0), 2.0 * s, color);
        }
        Icon::More => {
            painter.circle_filled(pt(6.0, 12.0), 1.6 * s, color);
            painter.circle_filled(pt(12.0, 12.0), 1.6 * s, color);
            painter.circle_filled(pt(18.0, 12.0), 1.6 * s, color);
        }
        Icon::Command => {
            line(8.0, 8.0, 16.0, 16.0);
            line(16.0, 8.0, 8.0, 16.0);
            boxr(3.5, 3.5, 5.0, 5.0, 1.5);
            boxr(15.5, 3.5, 5.0, 5.0, 1.5);
            boxr(3.5, 15.5, 5.0, 5.0, 1.5);
            boxr(15.5, 15.5, 5.0, 5.0, 1.5);
        }
        Icon::ZoomIn => {
            circle(10.5, 10.5, 6.2);
            line(15.2, 15.2, 20.0, 20.0);
            line(7.8, 10.5, 13.2, 10.5);
            line(10.5, 7.8, 10.5, 13.2);
        }
        Icon::ZoomOut => {
            circle(10.5, 10.5, 6.2);
            line(15.2, 15.2, 20.0, 20.0);
            line(7.8, 10.5, 13.2, 10.5);
        }
        Icon::Loop => {
            line(5.0, 10.0, 5.0, 8.0);
            line(5.0, 8.0, 17.0, 8.0);
            line(17.0, 8.0, 19.5, 10.5);
            line(19.5, 10.5, 17.0, 13.0);
            line(19.5, 15.0, 19.5, 17.0);
            line(19.5, 17.0, 7.0, 17.0);
            line(7.0, 17.0, 4.5, 14.5);
            line(4.5, 14.5, 7.0, 12.0);
        }
        Icon::Next => {
            line(6.5, 6.0, 14.0, 12.0);
            line(14.0, 12.0, 6.5, 18.0);
            line(17.5, 6.0, 17.5, 18.0);
        }
        Icon::Prev => {
            line(17.5, 6.0, 10.0, 12.0);
            line(10.0, 12.0, 17.5, 18.0);
            line(6.5, 6.0, 6.5, 18.0);
        }
        Icon::Download => {
            line(12.0, 4.0, 12.0, 15.0);
            line(8.0, 11.0, 12.0, 15.0);
            line(12.0, 15.0, 16.0, 11.0);
            line(4.5, 19.5, 19.5, 19.5);
        }
        Icon::PlayCircle => {
            circle(12.0, 12.0, 8.5);
            painter.add(egui::Shape::convex_polygon(vec![pt(10.0, 8.0), pt(16.0, 12.0), pt(10.0, 16.0)], color, Stroke::NONE));
        }
    }
}

/// 彩色小标签（实心色块，echo 风格）。返回占用宽度。
pub fn chip_label(ui: &mut Ui, clip: Rect, pos: Pos2, text: &str, size: f32, bg: Color32, fg: Color32) -> f32 {
    let g = galley(ui, text, size, fg, None);
    let w = g.size().x + 10.0;
    let h = 18.0;
    let rect = Rect::from_min_size(Pos2::new(pos.x, pos.y - h * 0.5), Vec2::new(w, h));
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(rect, Rounding::same(1.0), bg);
    let text_pos = Align2::CENTER_CENTER.align_size_within_rect(g.size(), rect);
    p.galley(text_pos.min, g, fg);
    w
}

/// 复选框（自绘）：返回 (Response, 是否改变)。
pub fn checkbox(ui: &mut Ui, t: &Tokens, rect: Rect, id: impl std::hash::Hash, checked: bool, label: &str) -> Response {
    let clip = ui.clip_rect();
    let resp = ui.interact(rect, ui.id().with(id), Sense::click());
    let box_rect = Rect::from_min_size(Pos2::new(rect.left(), rect.center().y - 7.0), Vec2::splat(14.0));
    let p = ui.painter().with_clip_rect(clip);
    let bg = if checked { t.solid } else { t.bg_raised };
    p.rect_filled(box_rect, Rounding::same(t.r(1)), bg);
    p.rect_stroke(box_rect.shrink(0.5), Rounding::same(t.r(1)), Stroke::new(1.0, if resp.hovered() { t.btn_edge_hover } else { t.btn_edge }));
    if checked {
        let inner = Rect::from_center_size(box_rect.center(), Vec2::splat(11.0));
        draw_icon(&p, inner, Icon::Check, t.fg_on_accent);
    }
    if !label.is_empty() {
        draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(box_rect.right() + 6.0, rect.top()), rect.max), label, t.f(2), t.fg1, Align2::LEFT_CENTER);
    }
    resp
}

/// 分段控件（.seg）：options[(label, active)]，返回被点击的下标。
pub fn segmented(ui: &mut Ui, t: &Tokens, rect: Rect, id: &str, options: &[(&str, bool)], font_size: f32) -> Option<usize> {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    fill_rect(&p, rect, t.r(1), t.bg_sunken);
    stroke_rect(&p, rect.shrink(0.5), t.r(1), t.line1, 1.0);
    let n = options.len().max(1);
    let w = rect.width() / n as f32;
    let mut clicked = None;
    for (i, (label, active)) in options.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(rect.left() + i as f32 * w, rect.top() + 1.0), Vec2::new(w, rect.height() - 2.0));
        let resp = button_ex(ui, (id, i), r, label, BtnStyle::Tab(*active), t, true, Some(font_size));
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// 模块自治 UI 状态存取（各页面在自己的模块里定义 `#[derive(Clone)] struct XxxUi` 并实现 `Default`，
/// 用 `load_state(ui, "pro_ui", || XxxUi { ... })` 读取、用 `save_state(ui, "pro_ui", &state)` 写回，
/// 无需修改共享的 `uistate.rs`，方便多模块独立维护与并行开发）。
pub fn load_state<T: Clone + Send + Sync + 'static>(ui: &Ui, key: &'static str, init: impl FnOnce() -> T) -> T {
    let id = ui.id().with(("mw-local-ui-state", key));
    ui.ctx().data_mut(|d| d.get_temp::<T>(id).unwrap_or_else(init))
}

pub fn save_state<T: Clone + Send + Sync + 'static>(ui: &Ui, key: &'static str, value: T) {
    let id = ui.id().with(("mw-local-ui-state", key));
    ui.ctx().data_mut(|d| d.insert_temp(id, value));
}

/// 支持鼠标悬停与键盘 focus 双触发的工具提示（基线 SPEC 要求：不能只 hover）。
/// 用法：`let resp = ...; tip_for_response(ui, &resp, "提示文案");`
pub fn tip_for_response(ui: &Ui, resp: &Response, text: &str) {
    let focused = resp.has_focus();
    let hovered = resp.hovered();
    if !focused && !hovered {
        return;
    }
    // 键盘 focus 立即显示（60ms 内由帧节流控制），hover 交给默认延迟
    let now = ui.input(|i| i.time);
    let hover_since_id = resp.id.with("mw-tip-hover-since");
    let show = if focused {
        true
    } else if hovered {
        let since: f64 = ui.ctx().data_mut(|d| {
            let cur = *d.get_temp_mut_or_insert_with::<f64>(hover_since_id, || now);
            cur
        });
        now - since >= 0.45
    } else {
        ui.ctx().data_mut(|d| d.remove::<f64>(hover_since_id));
        false
    };
    if !show {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        return;
    }
    let screen = ui.ctx().screen_rect();
    let w = (text.chars().count() as f32 * 13.0 + 20.0).min(screen.width() * 0.7).max(120.0);
    let h = 30.0_f32;
    let mut x = resp.rect.left();
    let mut y = resp.rect.bottom() + 5.0;
    if y + h > screen.bottom() - 4.0 {
        y = resp.rect.top() - h - 5.0;
    }
    if x + w > screen.right() - 4.0 {
        x = (screen.right() - w - 4.0).max(screen.left() + 4.0);
    }
    let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, ui.id().with(("mw-focus-tip", text))));
    painter.rect_filled(r, 2.0, ui.ctx().style().visuals.widgets.noninteractive.bg_fill);
    painter.rect_stroke(r, 2.0, Stroke::new(1.0, Color32::from_gray(150)));
    painter.text(r.center(), Align2::CENTER_CENTER, text, font(12.0), Color32::from_gray(240));
}
