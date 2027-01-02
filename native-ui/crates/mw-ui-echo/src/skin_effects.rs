//! 皮肤质感（macOS 毛玻璃 / Studio 覆盖）与窄屏响应式纯函数。
//! 参数出处：frontend/skins/macos/{tokens,components}.css、frontend/skins/studio/components.css、
//! frontend/css/core/layout/{shell,budget}.css。

use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::tokens::Scheme;
use mw_ui_core::tokens::{Skin, Tokens};
use std::sync::{Mutex, OnceLock};

pub const BP_LIBRARY_DRAWER: f32 = 1120.0;
pub const BP_COMPACT_TOPBAR: f32 = 1100.0;
pub const BP_HIDE_SECONDARY: f32 = 1000.0;
pub const BP_SINGLE_COLUMN: f32 = 900.0;
pub const BP_NARROW: f32 = 760.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspacePane {
    Library = 0,
    Stage = 1,
    Inspector = 2,
}

impl WorkspacePane {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Library,
            2 => Self::Inspector,
            _ => Self::Stage,
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Library => Self::Stage,
            Self::Stage => Self::Inspector,
            Self::Inspector => Self::Library,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Library => "素材",
            Self::Stage => "舞台",
            Self::Inspector => "属性",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResponsiveLayout {
    pub window_w: f32,
    pub compact_topbar: bool,
    pub hide_topbar_secondary: bool,
    pub show_project_name: bool,
    pub topbar_padding: f32,
    pub topbar_gap: f32,
    pub rail_w: f32,
    pub touch_mode: bool,
    pub min_touch_target: f32,
    pub library_drawer: bool,
    pub library_drawer_w: f32,
    pub single_column: bool,
    pub active_pane: WorkspacePane,
    pub lib_w: f32,
    pub insp_w: f32,
    pub column_ratios: [f32; 3],
    pub status_compact: bool,
    pub show_kernel_status: bool,
}

pub fn responsive_layout(window_w: f32) -> ResponsiveLayout {
    let w = if window_w.is_finite() { window_w.max(0.0) } else { 1280.0 };
    let narrow_1100 = w <= BP_COMPACT_TOPBAR;
    let compact_1000 = w <= BP_HIDE_SECONDARY;
    let narrow_760 = w <= BP_NARROW;
    let touch_mode = narrow_1100;
    let single_column = w <= BP_SINGLE_COLUMN;
    let lib_w = if w > 1500.0 { 280.0 } else if w > 1280.0 { 252.0 } else if w > BP_LIBRARY_DRAWER { 224.0 } else { 0.0 };
    let insp_w = if w > 1500.0 { 344.0 } else if w > 1280.0 { 300.0 } else { 288.0 };
    let rail_w = if narrow_760 { 44.0 } else if narrow_1100 { 48.0 } else { 50.0 };
    let eff_insp = if single_column || w <= BP_LIBRARY_DRAWER { 0.0 } else { insp_w };
    let avail = (w - rail_w).max(1.0);
    let ratios = if single_column || lib_w + eff_insp <= 0.0 {
        [0.0, 1.0, 0.0]
    } else {
        [lib_w / avail, ((avail - lib_w - eff_insp) / avail).max(0.0), eff_insp / avail]
    };
    ResponsiveLayout {
        window_w: w,
        compact_topbar: narrow_1100,
        hide_topbar_secondary: compact_1000,
        show_project_name: w > 640.0,
        topbar_padding: if compact_1000 { 6.0 } else if w <= 1180.0 { 8.0 } else { 12.0 },
        topbar_gap: if compact_1000 { 4.0 } else { 6.0 },
        rail_w,
        touch_mode,
        min_touch_target: if touch_mode { 40.0 } else { 30.0 },
        library_drawer: w <= BP_LIBRARY_DRAWER,
        library_drawer_w: 248.0_f32.min((w * 0.72).max(140.0)),
        single_column,
        active_pane: WorkspacePane::Stage,
        lib_w,
        insp_w: eff_insp,
        column_ratios: ratios,
        status_compact: w <= 1280.0,
        show_kernel_status: w > 1040.0,
    }
}

impl ResponsiveLayout {
    pub fn with_active_pane(mut self, pane: WorkspacePane) -> Self {
        self.active_pane = pane;
        self
    }
    pub fn drawer_edge_rect(self, full: Rect) -> Rect {
        let h = full.height();
        Rect::from_min_size(Pos2::new(full.left() + self.rail_w, full.top()), Vec2::new(26.0, (h * 0.32).clamp(96.0, 180.0)))
    }
}

/// macOS 毛玻璃参数（对齐 CSS `backdrop-filter` 与 `--mac-chrome` / `--mac-popover`）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassStyle {
    pub blur_px: f32,
    pub saturate: f32,
    pub tint: Color32,
    pub highlight: Color32,
    pub border: Color32,
    pub radius: f32,
    pub shadow: bool,
}

impl GlassStyle {
    fn chrome_tint(dark: bool) -> Color32 {
        if dark { Color32::from_rgba_unmultiplied(0x24, 0x24, 0x29, 209) } else { Color32::from_rgba_unmultiplied(0xf8, 0xf8, 0xfb, 214) }
    }
    fn highlight(dark: bool) -> Color32 {
        if dark { Color32::from_rgba_unmultiplied(255, 255, 255, 31) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 166) }
    }
    pub fn chrome(scheme: Scheme, line: Color32) -> Self {
        let dark = scheme == Scheme::Dark;
        Self { blur_px: 20.0, saturate: 1.60, tint: Self::chrome_tint(dark), highlight: Self::highlight(dark), border: line, radius: 0.0, shadow: false }
    }
    pub fn statusbar(scheme: Scheme, line: Color32) -> Self {
        Self { blur_px: 16.0, ..Self::chrome(scheme, line) }
    }
    pub fn modal(scheme: Scheme, line2: Color32) -> Self {
        let dark = scheme == Scheme::Dark;
        let tint = if dark { Color32::from_rgba_unmultiplied(0x2b, 0x2b, 0x30, 224) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 224) };
        Self { blur_px: 26.0, saturate: 1.80, tint, highlight: Self::highlight(dark), border: line2, radius: 18.0, shadow: true }
    }
}

/// 饱和度调整（CSS saturate 使用 Rec.601 luma = 0.299R + 0.587G + 0.114B）。
pub fn saturate_channel(r: u8, g: u8, b: u8, factor: f32) -> [u8; 3] {
    let f = if factor.is_finite() { factor.max(0.0) } else { 1.0 };
    let luma = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
    let adj = |c: f32| (luma + (c - luma) * f).round().clamp(0.0, 255.0) as u8;
    [adj(r as f32), adj(g as f32), adj(b as f32)]
}

/// 多遍滑动窗口盒式模糊（RGBA8）。w/h 为 0、数据长度不足或 radius<=0 时原样返回合法副本。
pub fn box_blur_rgba(src: &[u8], w: usize, h: usize, radius: i32, passes: usize) -> Vec<u8> {
    if w == 0 || h == 0 || src.len() < w.saturating_mul(h).saturating_mul(4) {
        return Vec::new();
    }
    let mut cur: Vec<u8> = src[..w * h * 4].to_vec();
    if radius <= 0 || passes == 0 {
        return cur;
    }
    let r = (radius as usize).min(w.max(h).saturating_sub(1).max(1));
    let mut tmp = vec![0u8; w * h * 4];
    let box_1d = |inp: &[u8], out: &mut [u8], len: usize| {
        let mut pref = vec![0u32; (len + 1) * 4];
        for i in 0..len {
            for c in 0..4 {
                pref[(i + 1) * 4 + c] = pref[i * 4 + c] + inp[i * 4 + c] as u32;
            }
        }
        for i in 0..len {
            let lo = i.saturating_sub(r);
            let hi = (i + r + 1).min(len);
            let div = (hi - lo) as u32;
            for c in 0..4 {
                out[i * 4 + c] = ((pref[hi * 4 + c] - pref[lo * 4 + c]) / div) as u8;
            }
        }
    };
    for _ in 0..passes.min(8) {
        for y in 0..h {
            let off = y * w * 4;
            box_1d(&cur[off..off + w * 4], &mut tmp[off..off + w * 4], w);
        }
        for x in 0..w {
            let col_in: Vec<u8> = (0..h).flat_map(|y| tmp[(y * w + x) * 4..(y * w + x) * 4 + 4].iter().copied()).collect();
            let mut col_out = vec![0u8; h * 4];
            box_1d(&col_in, &mut col_out, h);
            for y in 0..h {
                cur[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&col_out[y * 4..y * 4 + 4]);
            }
        }
    }
    cur
}

pub fn wallpaper_rgba(w: usize, h: usize, dark: bool) -> Vec<u8> {
    let mut out = vec![0u8; w.saturating_mul(h).saturating_mul(4)];
    let blobs: [(f32, f32, f32, [u8; 3]); 6] = [
        (0.14, 0.22, 0.32, [0x6f, 0xb7, 0xff]),
        (0.84, 0.18, 0.30, [0x8c, 0x7b, 0xf2]),
        (0.72, 0.80, 0.34, [0xff, 0xa7, 0x6b]),
        (0.22, 0.84, 0.28, [0x5e, 0xd9, 0xb8]),
        (0.50, 0.46, 0.36, [0xf3, 0x9c, 0xd3]),
        (0.94, 0.52, 0.22, [0x4d, 0xa3, 0xff]),
    ];
    for y in 0..h {
        let v = y as f32 / h.max(1) as f32;
        for x in 0..w {
            let u = x as f32 / w.max(1) as f32;
            let (mut r, mut g, mut b) = if dark {
                (0x14 as f32 + 18.0 * v, 0x15 as f32 + 20.0 * u, 0x22 as f32 + 30.0 * v)
            } else {
                (0xf2 as f32 - 8.0 * v, 0xf3 as f32 - 10.0 * u, 0xfa as f32)
            };
            for (bx, by, rad, col) in blobs {
                let dx = u - bx;
                let dy = v - by;
                let fall = (-(dx * dx + dy * dy) / (rad * rad)).exp() * 0.62;
                r = r * (1.0 - fall) + col[0] as f32 * fall;
                g = g * (1.0 - fall) + col[1] as f32 * fall;
                b = b * (1.0 - fall) + col[2] as f32 * fall;
            }
            let i = (y * w + x) * 4;
            out[i] = r.round().clamp(0.0, 255.0) as u8;
            out[i + 1] = g.round().clamp(0.0, 255.0) as u8;
            out[i + 2] = b.round().clamp(0.0, 255.0) as u8;
            out[i + 3] = 255;
        }
    }
    out
}

/// 生成给定 CSS blur 半径与饱和度下的磨砂背景像素（桌面底图 → 多遍盒式模糊 → saturate）。
pub fn blurred_backdrop_rgba(w: usize, h: usize, dark: bool, blur_px: f32, saturate: f32) -> Vec<u8> {
    let raw = wallpaper_rgba(w, h, dark);
    let scale = (w.min(h) as f32 / 640.0).clamp(0.125, 1.0);
    let radius = ((blur_px * scale) * 0.55).round().clamp(1.0, 64.0) as i32;
    let mut px = box_blur_rgba(&raw, w, h, radius, 3);
    if (saturate - 1.0).abs() > 0.001 {
        for chunk in px.chunks_exact_mut(4) {
            let c = saturate_channel(chunk[0], chunk[1], chunk[2], saturate);
            chunk[0] = c[0];
            chunk[1] = c[1];
            chunk[2] = c[2];
            chunk[3] = 255;
        }
    }
    px
}

/// 在给定矩形上绘制 macOS 毛玻璃面板：模糊采样底纹（按目标尺寸局部取样）+ 半透明色罩 + 顶部高光 + 发丝边框。
/// 供顶栏/左栏/状态栏及弹窗（`dialogs.rs` 等）直接调用。
pub fn draw_vibrancy_panel(ui: &Ui, rect: Rect, style: GlassStyle, scheme: Scheme) {
    let dark = scheme == Scheme::Dark;
    let key = (((dark as u64) << 32) | ((style.blur_px.round() as u64) << 16) | (style.saturate * 100.0) as u64) as u64;
    type Cache = std::collections::HashMap<u64, egui::TextureHandle>;
    static CACHE2: OnceLock<Mutex<Cache>> = OnceLock::new();
    let cache = CACHE2.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    let cached = cache.lock().ok().and_then(|m| m.get(&key).cloned());
    let tex = match cached {
        Some(t) => t,
        None => {
            let (w, h) = (192usize, 128usize);
            let raw = blurred_backdrop_rgba(w, h, dark, style.blur_px, style.saturate);
            let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &raw);
            let t = ui.ctx().load_texture(format!("mw-vibrancy-{key}"), img, egui::TextureOptions::LINEAR);
            if let Ok(mut m) = cache.lock() { m.insert(key, t.clone()); }
            t
        }
    };
    let p = ui.painter().with_clip_rect(ui.clip_rect());
    let r = style.radius;
    // 纹理整体映射到全窗口坐标后裁到面板范围：相邻面板拼起来仍是连续模糊桌面，不重复平铺出接缝。
    let full = ui.ctx().screen_rect();
    let uv_min = ((rect.min.x - full.min.x) / full.width().max(1.0)).clamp(0.0, 1.0);
    let uv_max = ((rect.max.x - full.min.x) / full.width().max(1.0)).clamp(0.0, 1.0);
    let vv_min = ((rect.min.y - full.min.y) / full.height().max(1.0)).clamp(0.0, 1.0);
    let vv_max = ((rect.max.y - full.min.y) / full.height().max(1.0)).clamp(0.0, 1.0);
    let uv = egui::Rect::from_min_max(egui::pos2(uv_min, vv_min), egui::pos2(uv_max.max(uv_min + 0.01), vv_max.max(vv_min + 0.01)));
    p.image(tex.id(), rect, uv, Color32::WHITE);
    p.rect_filled(rect, r, style.tint);
    p.rect_filled(Rect::from_min_max(rect.left_top(), Pos2::new(rect.right(), (rect.top() + 1.0).min(rect.bottom()))), r.min(1.0), style.highlight);
    if style.shadow {
        let sh = Rect::from_min_size(rect.left_bottom() - Vec2::new(0.0, 1.0), Vec2::new(rect.width(), 8.0));
        p.rect_filled(sh, r, Color32::from_rgba_unmultiplied(0, 0, 0, if dark { 60 } else { 20 }));
    }
    if style.border.a() > 0 {
        p.rect_stroke(rect.shrink(0.5), r, Stroke::new(1.0, style.border));
    }
}

pub fn is_macos(st: &mw_ui_core::state::AppState, t: &Tokens) -> bool {
    st.prefs.skin == Skin::Macos || t.r(2) >= 8.5 && t.r(4) >= 17.0 && t.top_h < 44.0
}

pub fn is_studio(st: &mw_ui_core::state::AppState, t: &Tokens) -> bool {
    st.prefs.skin == Skin::Studio || (t.top_h >= 47.0 && t.r(4) <= 4.5 && t.r(1) <= 2.0)
}

/// macOS 外壳局部 Tokens 覆盖：rail 按钮圆角 r-3(9)、激活项 accent-soft + fg-rail-active（不是白字蓝底）。
pub fn macos_tokens(t: &Tokens) -> Tokens {
    let mut m = t.clone();
    let dark = m.fg1.r() > 200;
    m.rail_active_bg = if dark { Color32::from_rgba_unmultiplied(0x0a, 0x84, 0xff, 41) } else { Color32::from_rgba_unmultiplied(0x00, 0x7a, 0xff, 31) };
    m.fg_rail_active = if dark { Color32::from_rgb(0x64, 0xb5, 0xff) } else { Color32::from_rgb(0x00, 0x50, 0xad) };
    m.fg_rail = if dark { Color32::from_rgb(0xd1, 0xd1, 0xd6) } else { Color32::from_rgb(0x46, 0x47, 0x4d) };
    m
}

/// Studio 外壳局部 Tokens（对齐 studio/components.css 最后的 @layer skin PR/AE 覆盖）。
pub fn studio_tokens(t: &Tokens) -> Tokens {
    let mut s = t.clone();
    let dark = s.fg1.r() > 180;
    s.bg_raised = if dark { Color32::from_rgb(0x1f, 0x1f, 0x1f) } else { Color32::from_rgb(0xdc, 0xdc, 0xdc) };
    s.bg_rail = if dark { Color32::from_rgb(0x1b, 0x1b, 0x1b) } else { Color32::from_rgb(0xd8, 0xd8, 0xd8) };
    s.line1 = if dark { Color32::from_rgb(0x0c, 0x0c, 0x0c) } else { Color32::from_rgb(0xd4, 0xd4, 0xd4) };
    s.line2 = if dark { Color32::from_rgb(0x4a, 0x4a, 0x4a) } else { Color32::from_rgb(0xa6, 0xa6, 0xa6) };
    s.bg_surface = if dark { Color32::from_rgb(0x23, 0x23, 0x23) } else { Color32::from_rgb(0xe9, 0xe9, 0xe9) };
    s.rail_hover = if dark { Color32::from_rgb(0x2c, 0x2c, 0x2c) } else { Color32::from_rgb(0xc8, 0xc8, 0xc8) };
    s.rail_active_bg = s.rail_hover;
    s.fg_rail_active = if dark { Color32::from_rgb(0xff, 0xff, 0xff) } else { Color32::from_rgb(0x11, 0x11, 0x11) };
    s
}

/// 窄屏外壳抽屉：提供单栏面板切换（素材/舞台/属性），结果写入 ctx temp `mw-responsive-pane`（u8）。
pub fn draw_drawer_switcher(ui: &mut Ui, rect: Rect, active: WorkspacePane, min_touch: f32) -> WorkspacePane {
    let mut current = active;
    let labels = [WorkspacePane::Library, WorkspacePane::Stage, WorkspacePane::Inspector];
    let bw = rect.width() / 3.0;
    for (i, pane) in labels.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(rect.left() + i as f32 * bw, rect.top()), Vec2::new(bw, rect.height().min(min_touch.max(28.0))));
        let resp = ui.interact(r, ui.id().with(("mw-drawer-pane", i)), Sense::click());
        let on = *pane == current;
        let p = ui.painter();
        if on || resp.hovered() {
            p.rect_filled(r, 4.0, if on { Color32::from_rgba_unmultiplied(0x00, 0x64, 0xd2, 38) } else { Color32::from_rgba_unmultiplied(128, 128, 128, 24) });
        }
        p.text(r.center(), egui::Align2::CENTER_CENTER, pane.label(), egui::FontId::proportional(11.0), if on { Color32::from_rgb(0x00, 0x58, 0xc6) } else { Color32::from_rgb(0x55, 0x55, 0x5a) });
        if resp.clicked() { current = *pane; }
    }
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mw-responsive-pane"), current as u8));
    current
}

pub fn active_responsive(ctx: &egui::Context) -> ResponsiveLayout {
    ctx.data(|d| d.get_temp::<ResponsiveLayout>(egui::Id::new("mw-responsive-layout"))).unwrap_or_else(|| responsive_layout(ctx.screen_rect().width()))
}

pub fn active_drawer_pane(ctx: &egui::Context) -> WorkspacePane {
    ctx.data(|d| d.get_temp::<u8>(egui::Id::new("mw-responsive-pane"))).map(WorkspacePane::from_u8).unwrap_or(WorkspacePane::Stage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skin_responsive_wide_defaults_keep_three_columns() {
        let r = responsive_layout(1600.0);
        assert!(!r.compact_topbar && !r.single_column && !r.library_drawer);
        assert_eq!((r.lib_w, r.insp_w), (280.0, 344.0));
        assert_eq!(r.rail_w, 50.0);
        assert!(r.column_ratios[0] > 0.0 && r.column_ratios[2] > 0.0);
        let sum: f32 = r.column_ratios.iter().sum();
        assert!((sum - 1.0).abs() < 1e-4);
    }

    #[test]
    fn skin_responsive_breakpoints_match_web_media_queries() {
        assert!(responsive_layout(1181.0).topbar_padding >= 12.0);
        assert_eq!(responsive_layout(1180.0).topbar_padding, 8.0);
        assert_eq!(responsive_layout(1280.0).lib_w, 224.0);
        let drawer = responsive_layout(1120.0);
        assert!(drawer.library_drawer && drawer.lib_w == 0.0);
        let compact = responsive_layout(1100.0);
        assert!(compact.compact_topbar && compact.touch_mode && compact.min_touch_target >= 40.0);
        let narrow = responsive_layout(1000.0);
        assert!(narrow.hide_topbar_secondary);
        assert!(responsive_layout(901.0).single_column == false);
        let single = responsive_layout(900.0);
        assert!(single.single_column && single.column_ratios[1] == 1.0);
        let phone = responsive_layout(760.0);
        assert_eq!(phone.rail_w, 44.0);
        assert_eq!(responsive_layout(f32::NAN).window_w, 1280.0);
        assert_eq!(responsive_layout(-50.0).window_w, 0.0);
    }

    #[test]
    fn skin_responsive_active_pane_and_next_cycle() {
        let r = responsive_layout(800.0).with_active_pane(WorkspacePane::Inspector);
        assert_eq!(r.active_pane, WorkspacePane::Inspector);
        assert_eq!(WorkspacePane::Stage.next().next(), WorkspacePane::Library);
        assert_eq!(WorkspacePane::from_u8(99), WorkspacePane::Stage);
        let edge = r.drawer_edge_rect(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)));
        assert!(edge.left() >= r.rail_w - 0.01 && edge.width() == 26.0);
    }

    #[test]
    fn skin_blur_edges_and_safety() {
        assert!(box_blur_rgba(&[0; 10], 0, 4, 3, 3).is_empty());
        assert!(box_blur_rgba(&[0; 15], 4, 4, 3, 3).is_empty());
        let src = [10, 20, 30, 255];
        assert_eq!(box_blur_rgba(&src, 1, 1, 0, 0), src);
        assert_eq!(box_blur_rgba(&src, 1, 1, 5, 2), src);
        // 2x1 棋盘色块在半径 5 下应当平均，边缘仍保持 alpha=255 且不越界
        let mut pair = vec![255, 0, 0, 255, 0, 0, 255, 255];
        let out = box_blur_rgba(&pair, 2, 1, 5, 3);
        assert_eq!(out.len(), pair.len());
        assert_eq!(out[3], 255);
        pair.fill(0);
        let uniform = wallpaper_rgba(64, 48, false);
        assert_eq!(uniform.len(), 64 * 48 * 4);
        assert!(uniform.chunks_exact(4).all(|c| c[3] == 255));
    }

    #[test]
    fn skin_blur_smoothes_sharp_boundary_and_saturates() {
        let mut src = vec![0u8; 32 * 16 * 4];
        for y in 0..16 {
            for x in 0..32 {
                let v = if x < 16 { 0 } else { 200 };
                let i = (y * 32 + x) * 4;
                src[i] = v;
                src[i + 1] = v;
                src[i + 2] = v;
                src[i + 3] = 255;
            }
        }
        let out = box_blur_rgba(&src, 32, 16, 4, 3);
        // 模糊后边界两侧出现中间灰，且边界不再是非黑即白
        let at = |x: usize| out[(8 * 32 + x) * 4];
        assert!(at(15) > 0 && at(16) < 200, "edge must soften: {} {}", at(15), at(16));
        assert!(((at(15) as i32 + at(16) as i32) - 200).abs() <= 3, "15 and 16 sum to 200: {} {}", at(15), at(16));
        assert_eq!(saturate_channel(100, 150, 200, 1.0), [100, 150, 200]);
        assert_eq!(saturate_channel(255, 255, 255, 2.0), [255, 255, 255]);
        let sat = saturate_channel(200, 100, 50, 1.8);
        assert!(sat[0] >= 200 && sat[2] <= 50);
        assert_eq!(saturate_channel(10, 20, 30, f32::NAN), [10, 20, 30]);
    }

    #[test]
    fn skin_blurred_backdrop_and_glass_styles() {
        for (dark, scheme) in [(false, Scheme::Light), (true, Scheme::Dark)] {
            let px = blurred_backdrop_rgba(96, 64, dark, 20.0, 1.6);
            assert_eq!(px.len(), 96 * 64 * 4);
            assert!(px.chunks_exact(4).all(|c| c[3] == 255));
            let st = GlassStyle::chrome(scheme, Color32::from_rgb(1, 2, 3));
            assert_eq!(st.blur_px, 20.0);
            assert!((st.saturate - 1.6).abs() < 1e-6);
            assert!(st.tint.a() > 180 && st.tint.a() < 255);
            let m = GlassStyle::modal(scheme, st.border);
            assert_eq!(m.blur_px, 26.0);
            assert_eq!(m.radius, 18.0);
            assert!(m.shadow);
        }
        assert_eq!(GlassStyle::statusbar(Scheme::Light, Color32::WHITE).blur_px, 16.0);
        let wm = wallpaper_rgba(48, 32, false);
        let wd = wallpaper_rgba(48, 32, true);
        assert_ne!(wm[0], wd[0], "深浅壁纸底色应不同");
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VibrancyKind {
    Chrome,
    Sidebar,
    Statusbar,
    Modal,
    Popover,
}

/// 便捷入口：弹窗/右键菜单后续只需 `skin_effects::draw_vibrancy(ui, rect, VibrancyKind::Modal, t, st.prefs.skin == Skin::Macos)`。
pub fn draw_vibrancy(ui: &Ui, rect: Rect, kind: VibrancyKind, t: &Tokens, enabled: bool) {
    if !enabled {
        ui.painter().rect_filled(rect, t.r(3), t.bg_raised);
        return;
    }
    let scheme = if t.fg1.r() > 150 { Scheme::Dark } else { Scheme::Light };
    let style = match kind {
        VibrancyKind::Chrome => GlassStyle::chrome(scheme, t.line1),
        VibrancyKind::Sidebar => {
            let mut s = GlassStyle::chrome(scheme, t.line1);
            s.tint = Color32::from_rgba_unmultiplied(t.bg_rail.r(), t.bg_rail.g(), t.bg_rail.b(), 196);
            s
        }
        VibrancyKind::Statusbar => GlassStyle::statusbar(scheme, t.line1),
        VibrancyKind::Modal => GlassStyle::modal(scheme, t.line2),
        VibrancyKind::Popover => {
            let mut s = GlassStyle::modal(scheme, t.line2);
            s.blur_px = 22.0;
            s.saturate = 1.70;
            s.radius = 13.0;
            s
        }
    };
    draw_vibrancy_panel(ui, rect, style, scheme);
}
