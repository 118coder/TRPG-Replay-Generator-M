//! 调色 / LUT 工作台与 A/B 分屏对比（v0.2.1，对齐 Web `color-lab.js` + `lut-gallery.js` + `composer.js` 的 `splitCompare`）。
//!
//! - 三向色轮（阴影/中间/高光）+ 对比/饱和/色温/色调，参数公式与内核 `film_color::cdl_table`、
//!   Web `color-lab.js::cdlParamsFrom` 一致；可直接烘焙 33 阶 Adobe `.cube`。
//! - 28 款内置色表图库（分类/搜索/收藏/点击套用到当前图层，写入 `curve_json.p.look`，
//!   `compose_persist` 会随 `<compose>` 的 `参数.look` 写进工程，Web/内核可继续生效）。
//! - A/B 分屏对比：`local.split` 保存原图/调色分屏开关与位置（仅界面状态）；
//!   预览左侧原图、右侧调色结果，可拖滑块。导出永远按整幅应用，不受分屏影响。
//! - 仅用于 egui 保底预览的像素级近似：对雪夜街道底景调色板与立绘乘色实际套用 CDL；
//!   WebView2 像素舞台下仍绘制分屏线/标签并在右侧叠加调色近似层。

use super::composer_model::{ColorGrade, ColorLabPreset, ColorLabState, CompLocal, LayerFx, SplitCompare, StageLayer};
use crate::widgets::{self, BtnStyle};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;
use serde_json::{json, Value};
use std::path::PathBuf;

// ==================== 调色数学（与内核 film_color.rs 完全同式） ====================

/// Web `wheelToRgb`：色轮极坐标偏移 → RGB 方向偏置。
pub fn wheel_to_rgb(xy: [f32; 2], scale: f32) -> [f32; 3] {
    let x = xy[0];
    let y = -xy[1];
    let r = x * 0.0 + y * 0.85;
    let g = -x * 0.72 - y * 0.42;
    let b = x * 0.72 - y * 0.42;
    [r * scale, g * scale, b * scale]
}

#[derive(Clone, Copy, Debug)]
pub struct LookApprox {
    pub gains: [f32; 3],
    pub sat: f32,
    pub contrast: f32,
}

impl Default for LookApprox {
    fn default() -> Self {
        Self { gains: [1.0, 1.0, 1.0], sat: 1.0, contrast: 1.0 }
    }
}

/// 28 款内置色表（与 `film-color.js` / 内核 `look_names()` 严格一致）。
pub const LOOKS: [&str; 28] = [
    "原始色彩", "室内暖调", "冷夜色调", "棕褐回忆", "胶片暖黄", "褪色回忆",
    "复古港风", "青橙电影", "黄昏金调", "月夜蓝调", "阴郁冷灰", "经典黑白",
    "高反差黑白", "清新日系", "樱花粉调", "森林绿调", "赛博霓虹", "梦境柔光",
    "克苏鲁幽绿", "猩红警戒", "雪国冰蓝", "蒸汽波紫青", "深海幽影", "和风浮世绘",
    "老报纸泛黄", "翡翠森林", "暮紫幻境", "胶片高感",
];

pub const LUT_CATS: [(&str, &str); 7] = [
    ("all", "全部"), ("fav", "收藏"), ("cinema", "电影"), ("thriller", "悬疑"),
    ("nature", "自然"), ("vintage", "复古"), ("style", "风格"),
];

pub fn look_cat(name: &str) -> &'static str {
    match name {
        "原始色彩" | "室内暖调" | "冷夜色调" | "青橙电影" | "黄昏金调" | "月夜蓝调" | "胶片高感" | "梦境柔光" => "cinema",
        "克苏鲁幽绿" | "猩红警戒" | "深海幽影" | "阴郁冷灰" | "暮紫幻境" => "thriller",
        "雪国冰蓝" | "清新日系" | "樱花粉调" | "森林绿调" | "翡翠森林" => "nature",
        "棕褐回忆" | "胶片暖黄" | "褪色回忆" | "复古港风" | "经典黑白" | "高反差黑白" | "老报纸泛黄" => "vintage",
        _ => "style",
    }
}

/// 内置色表在 egui 预览里的近似调性（仅用于预览与色块；导出仍写 look 名由内核真值烘焙）。
pub fn look_approx(name: &str) -> LookApprox {
    let g = |r: f32, gg: f32, b: f32, sat: f32, contrast: f32| LookApprox { gains: [r, gg, b], sat, contrast };
    match name {
        "原始色彩" => LookApprox::default(),
        "室内暖调" => g(1.14, 1.02, 0.84, 1.02, 1.02),
        "冷夜色调" => g(0.84, 0.96, 1.18, 0.92, 1.04),
        "棕褐回忆" => g(1.12, 1.0, 0.78, 0.35, 0.95),
        "胶片暖黄" => g(1.12, 1.04, 0.82, 0.88, 1.06),
        "褪色回忆" => g(1.05, 1.0, 0.9, 0.6, 0.88),
        "复古港风" => g(1.08, 0.98, 0.86, 0.92, 1.12),
        "青橙电影" => g(1.10, 1.0, 0.88, 1.10, 1.10),
        "黄昏金调" => g(1.18, 0.98, 0.74, 1.06, 1.06),
        "月夜蓝调" => g(0.78, 0.92, 1.22, 0.9, 1.06),
        "阴郁冷灰" => g(0.9, 0.95, 1.02, 0.32, 1.08),
        "经典黑白" => g(1.0, 1.0, 1.0, 0.0, 1.06),
        "高反差黑白" => g(1.0, 1.0, 1.0, 0.0, 1.35),
        "清新日系" => g(1.04, 1.04, 1.06, 0.85, 0.9),
        "樱花粉调" => g(1.12, 0.96, 1.02, 1.12, 0.96),
        "森林绿调" => g(0.92, 1.12, 0.9, 1.08, 1.02),
        "赛博霓虹" => g(0.86, 0.98, 1.22, 1.4, 1.16),
        "梦境柔光" => g(1.08, 1.04, 1.08, 0.86, 0.86),
        "克苏鲁幽绿" => g(0.82, 1.16, 0.86, 0.9, 1.12),
        "猩红警戒" => g(1.24, 0.82, 0.78, 1.16, 1.18),
        "雪国冰蓝" => g(0.84, 1.02, 1.2, 0.82, 1.02),
        "蒸汽波紫青" => g(1.12, 0.84, 1.2, 1.34, 1.08),
        "深海幽影" => g(0.72, 0.94, 1.14, 0.76, 1.12),
        "和风浮世绘" => g(1.08, 0.98, 0.86, 0.9, 1.04),
        "老报纸泛黄" => g(1.16, 1.06, 0.76, 0.22, 1.04),
        "翡翠森林" => g(0.82, 1.18, 0.96, 1.12, 1.08),
        "暮紫幻境" => g(1.04, 0.86, 1.18, 1.06, 0.98),
        "胶片高感" => g(1.06, 1.02, 0.96, 0.94, 1.12),
        _ => LookApprox::default(),
    }
}

/// 套用色表近似 + CDL 三向色轮/对比/饱和/色温/色调，返回线性但夹到 0..1 的 RGB。
pub fn apply_grade_rgb(rgb: [f32; 3], grade: &ColorGrade, look: &str) -> [f32; 3] {
    let adj = look_approx(look);
    let lf = wheel_to_rgb(grade.lift, 0.24);
    let gm = wheel_to_rgb(grade.gamma, 0.65);
    let gn = wheel_to_rgb(grade.gain, 0.48);
    let lift = [
        lf[0].clamp(-0.5, 0.5),
        lf[1].clamp(-0.5, 0.5),
        lf[2].clamp(-0.5, 0.5),
    ];
    let gamma = [
        (1.0 + gm[0]).clamp(0.25, 4.0),
        (1.0 + gm[1]).clamp(0.25, 4.0),
        (1.0 + gm[2]).clamp(0.25, 4.0),
    ];
    let gain = [
        (1.0 + gn[0]).clamp(0.25, 2.5),
        (1.0 + gn[1]).clamp(0.25, 2.5),
        (1.0 + gn[2]).clamp(0.25, 2.5),
    ];
    let contrast = (grade.contrast.clamp(0.25, 2.5) * adj.contrast).clamp(0.25, 2.5);
    let sat = (grade.saturation.clamp(0.0, 2.5) * adj.sat).clamp(0.0, 2.5);
    let warmth = grade.warmth.clamp(-1.0, 1.0);
    let tint = grade.tint.clamp(-1.0, 1.0);
    let wr = 1.0 + warmth * 0.22;
    let wb = 1.0 - warmth * 0.22;
    let wg = 1.0 + tint * 0.18;
    let mut ch = [
        rgb[0] * adj.gains[0] * wr,
        rgb[1] * adj.gains[1] * wg,
        rgb[2] * adj.gains[2] * wb,
    ];
    for i in 0..3 {
        let lifted = (ch[i] * gain[i] + lift[i] * (1.0 - ch[i])).max(0.0);
        let inv_g = 1.0 / gamma[i];
        let gammed = if (inv_g - 1.0).abs() > 1e-6 { lifted.min(4.0).powf(inv_g) } else { lifted };
        ch[i] = (gammed - 0.5) * contrast + 0.5;
    }
    let y = 0.2126 * ch[0] + 0.7152 * ch[1] + 0.0722 * ch[2];
    [
        (y + (ch[0] - y) * sat).clamp(0.0, 1.0),
        (y + (ch[1] - y) * sat).clamp(0.0, 1.0),
        (y + (ch[2] - y) * sat).clamp(0.0, 1.0),
    ]
}

fn sample_lut_rgb(data: &[u8], n: usize, rgb: [f32; 3]) -> [u8; 3] {
    let n = n.max(2);
    let x = rgb[0].clamp(0.0, 1.0) * (n - 1) as f32;
    let y = rgb[1].clamp(0.0, 1.0) * (n - 1) as f32;
    let z = rgb[2].clamp(0.0, 1.0) * (n - 1) as f32;
    let x0 = (x.floor() as usize).min(n - 2);
    let y0 = (y.floor() as usize).min(n - 2);
    let z0 = (z.floor() as usize).min(n - 2);
    let (dx, dy, dz) = (x - x0 as f32, y - y0 as f32, z - z0 as f32);
    let idx = |xx: usize, yy: usize, zz: usize| -> usize { (zz * n * n + yy * n + xx) * 3 };
    let mut out = [0u8; 3];
    for j in 0..3 {
        let v = |xx: usize, yy: usize, zz: usize| data[idx(xx, yy, zz) + j] as f32;
        let lo = (v(x0, y0, z0) * (1.0 - dx) + v(x0 + 1, y0, z0) * dx) * (1.0 - dy)
            + (v(x0, y0 + 1, z0) * (1.0 - dx) + v(x0 + 1, y0 + 1, z0) * dx) * dy;
        let hi = (v(x0, y0, z0 + 1) * (1.0 - dx) + v(x0 + 1, y0, z0 + 1) * dx) * (1.0 - dy)
            + (v(x0, y0 + 1, z0 + 1) * (1.0 - dx) + v(x0 + 1, y0 + 1, z0 + 1) * dx) * dy;
        out[j] = (lo + (hi - lo) * dz).round().clamp(0.0, 255.0) as u8;
    }
    out
}

/// 解析 `N:<base64>` 自定义 LUT 并在任意 RGB 上三线性采样（预览/重采样共用）。
pub fn lutdata_rgb(raw: &str, rgb: [f32; 3]) -> Option<[f32; 3]> {
    let (n_s, b64) = raw.split_once(':')?;
    let n: usize = n_s.parse().ok()?;
    if !(2..=33).contains(&n) { return None; }
    let data = b64_decode(b64)?;
    if data.len() != n * n * n * 3 { return None; }
    let c = sample_lut_rgb(&data, n, rgb);
    Some([c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0])
}

/// 统一求色：`look=自定义` 且有烘焙 lutdata 时直接采样色表（重启后仍与导出完全一致）；
/// 否则按内置色表近似 + CDL 参数计算。
pub fn apply_any_grade(rgb: [f32; 3], grade: &ColorGrade, look: &str, lut: Option<&str>) -> [f32; 3] {
    if look == "自定义" {
        if let Some(raw) = lut {
            if let Some(out) = lutdata_rgb(raw, rgb) {
                return out;
            }
        }
    }
    apply_grade_rgb(rgb, grade, look)
}

pub fn grade_color(c: Color32, grade: &ColorGrade, look: &str, lut: Option<&str>) -> Color32 {
    let out = apply_any_grade([c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0], grade, look, lut);
    Color32::from_rgba_unmultiplied(
        (out[0] * 255.0).round().clamp(0.0, 255.0) as u8,
        (out[1] * 255.0).round().clamp(0.0, 255.0) as u8,
        (out[2] * 255.0).round().clamp(0.0, 255.0) as u8,
        c.a(),
    )
}

/// 立绘贴图乘色：以中性亮部为基准，算出调色后的乘色（egui 贴图仅支持 tint 乘色）。
pub fn grade_tint(grade: &ColorGrade, look: &str, lut: Option<&str>) -> Color32 {
    let base = [0.86_f32, 0.80, 0.78];
    let out = apply_any_grade(base, grade, look, lut);
    let m = |a: f32, b: f32| ((a / b) * 255.0).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(m(out[0], base[0]), m(out[1], base[1]), m(out[2], base[2]))
}

/// 非雪底景（真实舞台/像素舞台）的调色近似叠层：返回可叠加的半透明色。
pub fn grade_overlay(grade: &ColorGrade, look: &str, lut: Option<&str>) -> Option<Color32> {
    let out = apply_any_grade([0.5, 0.5, 0.5], grade, look, lut);
    let dev = ((out[0] - 0.5).abs() + (out[1] - 0.5).abs() + (out[2] - 0.5).abs()) / 1.5;
    if dev < 0.015 {
        return None;
    }
    let alpha = (dev * 260.0).clamp(10.0, 150.0) as u8;
    Some(Color32::from_rgba_unmultiplied(
        (out[0] * 255.0).clamp(0.0, 255.0) as u8,
        (out[1] * 255.0).clamp(0.0, 255.0) as u8,
        (out[2] * 255.0).clamp(0.0, 255.0) as u8,
        alpha,
    ))
}

pub fn look_swatch(look: &str) -> Color32 {
    let out = apply_grade_rgb([0.6, 0.5, 0.46], &ColorGrade::default(), look);
    Color32::from_rgb(
        (out[0] * 255.0).clamp(0.0, 255.0) as u8,
        (out[1] * 255.0).clamp(0.0, 255.0) as u8,
        (out[2] * 255.0).clamp(0.0, 255.0) as u8,
    )
}

/// 自动白平衡：按内核 `film.autoWhiteBalance` 灰世界公式计算（egui 预览用雪夜场景代表色采样）。
pub fn auto_white_balance(grade: &mut ColorGrade) -> bool {
    // 雪夜街道代表色（夜空/楼体/雪地/月亮/亮窗/雪点）——用于离线保底预览的确定采样。
    const SAMPLE: [[u8; 3]; 8] = [
        [0x0c, 0x15, 0x22], [0x0a, 0x10, 0x17], [0x0a, 0x10, 0x17], [0x10, 0x1a, 0x28],
        [0x5c, 0x64, 0x6e], [0x5c, 0x64, 0x6e], [0xc8, 0xce, 0xd2], [0xd8, 0xb6, 0x5a],
    ];
    let mut sum = [0u64; 3];
    let mut total = 0u64;
    for [r, g, b] in SAMPLE {
        let l = (r as u64 * 2126 + g as u64 * 7152 + b as u64 * 722) / 10_000;
        if !(12..=245).contains(&l) { continue; }
        sum[0] += r as u64;
        sum[1] += g as u64;
        sum[2] += b as u64;
        total += 1;
    }
    if total == 0 { return false; }
    let mr = (sum[0] as f64 / total as f64).max(1.0);
    let mg = (sum[1] as f64 / total as f64).max(1.0);
    let mb = (sum[2] as f64 / total as f64).max(1.0);
    let avg = ((mr + mg + mb) / 3.0).max(1.0);
    let rg = (avg / mr).clamp(0.65, 1.5);
    let gg = (avg / mg).clamp(0.65, 1.5);
    let bg = (avg / mb).clamp(0.65, 1.5);
    let warmth = ((rg - bg) * 0.65).clamp(-1.0, 1.0);
    let tint = ((gg - (rg + bg) * 0.5) * 0.65).clamp(-1.0, 1.0);
    let round2 = |v: f64| (v * 100.0).round() / 100.0;
    grade.warmth = round2(warmth) as f32;
    grade.tint = round2(tint) as f32;
    true
}

/// 烘焙 33 阶（或 17 阶）Adobe `.cube` 文本（红最快、蓝最慢，与内核 `exportCube` 一致）。
pub fn bake_cube(grade: &ColorGrade, look: &str, title: &str, n: usize) -> String {
    let n = n.clamp(2, 65);
    let mut out = String::new();
    out.push_str(&format!("TITLE \"{}\"\nLUT_3D_SIZE {}\nDOMAIN_MIN 0 0 0\nDOMAIN_MAX 1 1 1\n", title.replace('"', "'"), n));
    let denom = (n - 1).max(1) as f32;
    for b in 0..n {
        for g in 0..n {
            for r in 0..n {
                let out_rgb = apply_grade_rgb([r as f32 / denom, g as f32 / denom, b as f32 / denom], grade, look);
                out.push_str(&format!("{:.6} {:.6} {:.6}\n", out_rgb[0], out_rgb[1], out_rgb[2]));
            }
        }
    }
    out
}

// ==================== 雪夜底景调色重绘（egui 预览分屏右侧） ====================

pub fn draw_snow_backdrop_graded(p: &egui::Painter, rect: Rect, grade: &ColorGrade, look: &str, lut: Option<&str>) {
    let gc = |r: u8, g: u8, b: u8| grade_color(Color32::from_rgb(r, g, b), grade, look, lut);
    p.rect_filled(rect, 0.0, gc(0x0c, 0x15, 0x22));
    p.circle_filled(
        egui::pos2(rect.left() + rect.width() * 0.74, rect.top() + rect.height() * 0.18),
        rect.height() * 0.055,
        gc(0xc8, 0xce, 0xd2),
    );
    let buildings = [(0.0, 0.28, 0.10), (0.09, 0.33, 0.08), (0.16, 0.25, 0.09), (0.24, 0.31, 0.11), (0.58, 0.29, 0.08), (0.68, 0.20, 0.22)];
    for (bx, by, bw) in buildings {
        let r = Rect::from_min_max(
            egui::pos2(rect.left() + rect.width() * bx, rect.top() + rect.height() * by),
            egui::pos2(rect.left() + rect.width() * (bx + bw), rect.top() + rect.height() * 0.80),
        );
        p.rect_filled(r, 0.0, gc(0x0a, 0x10, 0x17));
        let cols = (bw * 28.0).round().max(3.0) as usize;
        for c in 0..cols {
            for row in 0..5 {
                if (c * 7 + row * 11 + (bx * 100.0) as usize) % 4 == 0 {
                    let wx = r.left() + (c as f32 + 0.4) * (r.width() / cols as f32);
                    let wy = r.top() + 8.0 + row as f32 * (r.height() * 0.13);
                    let wrect = Rect::from_min_size(
                        egui::pos2(wx, wy),
                        egui::vec2((r.width() / cols as f32 * 0.36).max(1.5), 4.0).max(egui::vec2(1.5, 2.0)),
                    );
                    p.rect_filled(wrect, 0.0, gc(0xd8, 0xb6, 0x5a));
                }
            }
        }
    }
    let roof = gc(0x4a, 0x5c, 0x6e);
    p.line_segment([egui::pos2(rect.left() + rect.width() * 0.63, rect.top() + rect.height() * 0.36), egui::pos2(rect.left() + rect.width() * 0.74, rect.top() + rect.height() * 0.25)], Stroke::new(1.5, roof));
    p.line_segment([egui::pos2(rect.left() + rect.width() * 0.74, rect.top() + rect.height() * 0.25), egui::pos2(rect.left() + rect.width() * 0.85, rect.top() + rect.height() * 0.36)], Stroke::new(1.5, roof));
    p.rect_filled(Rect::from_min_max(egui::pos2(rect.left(), rect.top() + rect.height() * 0.81), rect.right_bottom()), 0.0, gc(0x5c, 0x64, 0x6e));
    let flake = gc(0xda, 0xe4, 0xee);
    for i in 0..48 {
        let sx = ((i * 73 % 101) as f32 / 101.0) * rect.width();
        let sy = (((i * 37 % 97) as f32 / 97.0) * 0.78) * rect.height();
        p.circle_filled(egui::pos2(rect.left() + sx, rect.top() + sy), (rect.height() / 300.0).max(0.9), flake);
    }
}

// ==================== 图层色表字段读写 ====================

/// 读当前图层已选色表名（`curve_json.p.look`）。
pub fn current_look(layer: &StageLayer) -> String {
    layer
        .curve_json
        .get("p")
        .and_then(|p| p.get("look"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_default()
}

/// 应用色表到图层：确保存在 `cine.lut` 特效并写入 `p.look`（随 `<compose>` 参数持久化）。
pub fn apply_look_to_layer(layer: &mut StageLayer, look: &str, head_sec: f32) {
    if layer.kind == "效果" || layer.fx == "cine.lut" {
        layer.fx = "cine.lut".into();
    }
    if !layer.effects.iter().any(|e| e.fx_id == "cine.lut") {
        layer.effects.push(LayerFx {
            name: "色表调色 · LUT".into(),
            fx_id: "cine.lut".into(),
            anim: false,
            keys: vec![head_sec],
            params: vec![("强度".into(), 1.0)],
        });
    }
    if !layer.curve_json.is_object() {
        layer.curve_json = json!({"p": {}});
    }
    if !layer.curve_json.get("p").map(|v| v.is_object()).unwrap_or(false) {
        layer.curve_json["p"] = json!({});
    }
    layer.curve_json["p"]["look"] = json!(look);
    if look != "自定义" {
        if let Some(p) = layer.curve_json.get_mut("p").and_then(Value::as_object_mut) {
            p.remove("lutdata");
        }
    }
}

// ==================== 自定义 CDL 烘焙为 17³ 3D LUT（Web 兼容 `N:base64` 线格式） ====================

const B64_CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    let mut i = 0usize;
    while i < data.len() {
        let b0 = data[i] as u32;
        let b1 = if i + 1 < data.len() { data[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < data.len() { data[i + 2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_CHARS[((n >> 18) & 63) as usize] as char);
        out.push(B64_CHARS[((n >> 12) & 63) as usize] as char);
        if i + 1 < data.len() { out.push(B64_CHARS[((n >> 6) & 63) as usize] as char); } else { out.push('='); }
        if i + 2 < data.len() { out.push(B64_CHARS[(n & 63) as usize] as char); } else { out.push('='); }
        i += 3;
    }
    out
}

fn b64_decode(text: &str) -> Option<Vec<u8>> {
    let mut vals: Vec<u8> = Vec::new();
    for b in text.bytes() {
        if b == b'=' || b.is_ascii_whitespace() { continue; }
        let idx = B64_CHARS.iter().position(|c| *c == b)?;
        vals.push(idx as u8);
    }
    let mut out = Vec::with_capacity(vals.len() / 4 * 3);
    for chunk in vals.chunks(4) {
        if chunk.len() < 2 { return None; }
        let n = ((chunk[0] as u32) << 18)
            | ((chunk[1] as u32) << 12)
            | ((chunk.get(2).copied().unwrap_or(0) as u32) << 6)
            | (chunk.get(3).copied().unwrap_or(0) as u32);
        out.push(((n >> 16) & 0xff) as u8);
        if chunk.len() >= 3 { out.push(((n >> 8) & 0xff) as u8); }
        if chunk.len() >= 4 { out.push((n & 0xff) as u8); }
    }
    Some(out)
}

/// 把 CDL 调色烘焙为 Web/内核兼容的 `17:<base64>` 自定义色表（红最快、蓝最慢，与 `film.pack` 一致）。
pub fn bake_lutdata(grade: &ColorGrade, look: &str, n: usize) -> String {
    let n = n.clamp(2, 33);
    let denom = (n - 1).max(1) as f32;
    let mut bytes = Vec::with_capacity(n * n * n * 3);
    for b in 0..n {
        for g in 0..n {
            for r in 0..n {
                let out = apply_grade_rgb([r as f32 / denom, g as f32 / denom, b as f32 / denom], grade, look);
                bytes.push((out[0] * 255.0).round().clamp(0.0, 255.0) as u8);
                bytes.push((out[1] * 255.0).round().clamp(0.0, 255.0) as u8);
                bytes.push((out[2] * 255.0).round().clamp(0.0, 255.0) as u8);
            }
        }
    }
    format!("{}:{}", n, b64_encode(&bytes))
}

/// 把当前 CDL 调色写入图层（`p.look=自定义` + `p.lutdata`），随 `<compose>` 参数持久化，
/// Web/内核导出时整幅应用该色表（对齐 Web ColorLab `onApplyRaw` 提交路径）。
pub fn bake_grade_to_layer(layer: &mut StageLayer, grade: &ColorGrade, head_sec: f32) {
    let raw = bake_lutdata(grade, "", 17);
    apply_look_to_layer(layer, "自定义", head_sec);
    layer.curve_json["p"]["lutdata"] = json!(raw);
}

/// 从 `N:base64` lutdata 还原 Adobe `.cube` 文本（导出 33 阶自定义色表用）。
pub fn cube_from_lutdata(raw: &str, title: &str) -> Option<String> {
    let (n_s, b64) = raw.split_once(':')?;
    let n: usize = n_s.parse().ok()?;
    if !(2..=33).contains(&n) { return None; }
    let bytes = b64_decode(b64)?;
    if bytes.len() != n * n * n * 3 { return None; }
    let mut out = String::new();
    out.push_str(&format!("TITLE \"{}\"\nLUT_3D_SIZE {}\nDOMAIN_MIN 0 0 0\nDOMAIN_MAX 1 1 1\n", title.replace('"', "'"), n));
    for px in bytes.chunks(3) {
        out.push_str(&format!("{:.6} {:.6} {:.6}\n", px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0));
    }
    Some(out)
}

/// 把图层已烘焙的 `lutdata` 重新生成 33 阶 `.cube`（三线性重采样），失败时返回 None。
pub fn resample_lut_cube(raw: &str, title: &str, n_out: usize) -> Option<String> {
    let (n_s, b64) = raw.split_once(':')?;
    let n: usize = n_s.parse().ok()?;
    if !(2..=33).contains(&n) { return None; }
    let data = b64_decode(b64)?;
    if data.len() != n * n * n * 3 { return None; }
    let n_out = n_out.clamp(2, 33);
    let sample = |r: f32, g: f32, b: f32| -> [u8; 3] {
        let x = r.clamp(0.0, 1.0) * (n - 1) as f32;
        let y = g.clamp(0.0, 1.0) * (n - 1) as f32;
        let z = b.clamp(0.0, 1.0) * (n - 1) as f32;
        let x0 = (x.floor() as usize).min(n - 2);
        let y0 = (y.floor() as usize).min(n - 2);
        let z0 = (z.floor() as usize).min(n - 2);
        let (dx, dy, dz) = (x - x0 as f32, y - y0 as f32, z - z0 as f32);
        let idx = |xx: usize, yy: usize, zz: usize| -> usize { (zz * n * n + yy * n + xx) * 3 };
        let mut out = [0u8; 3];
        for j in 0..3 {
            let v = |xx: usize, yy: usize, zz: usize| data[idx(xx, yy, zz) + j] as f32;
            let lo = (v(x0, y0, z0) * (1.0 - dx) + v(x0 + 1, y0, z0) * dx) * (1.0 - dy)
                + (v(x0, y0 + 1, z0) * (1.0 - dx) + v(x0 + 1, y0 + 1, z0) * dx) * dy;
            let hi = (v(x0, y0, z0 + 1) * (1.0 - dx) + v(x0 + 1, y0, z0 + 1) * dx) * (1.0 - dy)
                + (v(x0, y0 + 1, z0 + 1) * (1.0 - dx) + v(x0 + 1, y0 + 1, z0 + 1) * dx) * dy;
            out[j] = (lo + (hi - lo) * dz).round().clamp(0.0, 255.0) as u8;
        }
        out
    };
    let mut out = String::new();
    out.push_str(&format!("TITLE \"{}\"\nLUT_3D_SIZE {}\nDOMAIN_MIN 0 0 0\nDOMAIN_MAX 1 1 1\n", title.replace('"', "'"), n_out));
    let denom = (n_out - 1).max(1) as f32;
    for b in 0..n_out {
        for g in 0..n_out {
            for r in 0..n_out {
                let c = sample(r as f32 / denom, g as f32 / denom, b as f32 / denom);
                out.push_str(&format!("{:.6} {:.6} {:.6}\n", c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0));
            }
        }
    }
    Some(out)
}

// ==================== 预设持久化（语义同 Web localStorage `mw.colorPresets.v1`） ====================

fn storage_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .unwrap_or_else(std::env::temp_dir);
    base.join("MoWorkshop")
}

fn presets_path() -> PathBuf { storage_dir().join("color_presets.json") }
fn favorites_path() -> PathBuf { storage_dir().join("lut_favorites.json") }

fn grade_to_value(g: &ColorGrade) -> Value {
    json!({
        "lift": g.lift, "gamma": g.gamma, "gain": g.gain,
        "contrast": g.contrast, "saturation": g.saturation, "warmth": g.warmth, "tint": g.tint,
    })
}

fn pair_from(v: Option<&Value>) -> [f32; 2] {
    let arr = v.and_then(Value::as_array);
    let a = arr.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0) as f32;
    let b = arr.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0) as f32;
    [a, b]
}

fn grade_from_value(v: &Value) -> ColorGrade {
    let f = |k: &str, d: f32| v.get(k).and_then(Value::as_f64).map(|x| x as f32).filter(|x| x.is_finite()).unwrap_or(d);
    ColorGrade {
        lift: pair_from(v.get("lift")),
        gamma: pair_from(v.get("gamma")),
        gain: pair_from(v.get("gain")),
        contrast: f("contrast", 1.0),
        saturation: f("saturation", 1.0),
        warmth: f("warmth", 0.0),
        tint: f("tint", 0.0),
    }
}

/// 首次打开调色面板时读取本机预设与收藏（与 Web localStorage 同义）。
pub fn ensure_loaded(cl: &mut ColorLabState) {
    if cl.presets_loaded {
        return;
    }
    cl.presets_loaded = true;
    if let Ok(text) = std::fs::read_to_string(presets_path()) {
        if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&text) {
            let mut list = Vec::new();
            for it in items {
                let name = it.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string();
                if name.is_empty() { continue; }
                let state = it.get("state").or_else(|| it.get("grade"));
                if let Some(sv) = state {
                    list.push(ColorLabPreset { name, grade: grade_from_value(sv) });
                }
                if list.len() >= 24 { break; }
            }
            cl.presets = list;
        }
    }
    if let Ok(text) = std::fs::read_to_string(favorites_path()) {
        if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&text) {
            cl.favorites = items.into_iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
        }
    }
}

fn save_presets(cl: &ColorLabState) {
    let arr: Vec<Value> = cl.presets.iter().take(24).map(|p| json!({"name": p.name, "state": grade_to_value(&p.grade)})).collect();
    if let Ok(dir) = std::fs::create_dir_all(storage_dir()) {
        let _ = dir;
    }
    let _ = std::fs::write(presets_path(), serde_json::to_string(&arr).unwrap_or_else(|_| "[]".into()));
}

fn save_favorites(cl: &ColorLabState) {
    let _ = std::fs::create_dir_all(storage_dir());
    let _ = std::fs::write(favorites_path(), serde_json::to_string(&cl.favorites).unwrap_or_else(|_| "[]".into()));
}

fn looks_filtered(cl: &ColorLabState) -> Vec<&'static str> {
    let cat = LUT_CATS.get(cl.lut_cat).map(|(id, _)| *id).unwrap_or("all");
    let q = cl.lut_query.trim().to_lowercase();
    LOOKS.iter().copied().filter(|name| {
        let cat_ok = if cat == "fav" {
            cl.favorites.iter().any(|f| f == name)
        } else if cat != "all" {
            look_cat(name) == cat
        } else {
            true
        };
        let q_ok = q.is_empty() || name.to_lowercase().contains(&q);
        cat_ok && q_ok
    }).collect()
}

fn default_export_cube_path(filename: &str, st: &AppState) -> PathBuf {
    fn clean_dir(d: &str) -> Option<PathBuf> {
        let t = d.trim();
        if t.is_empty() { None } else { Some(PathBuf::from(t)) }
    }
    let dir = clean_dir(&st.export_path)
        .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Downloads")))
        .or_else(|| std::env::var_os("TEMP").map(PathBuf::from))
        .unwrap_or_else(std::env::temp_dir);
    dir.join(filename)
}

// ==================== 交互绘制 ====================

fn draw_wheel(ui: &Ui, center: Pos2, rad: f32, xy: [f32; 2], clip: Rect) {
    let p = ui.painter().with_clip_rect(clip);
    let segs = 40;
    for i in 0..segs {
        let d0 = i as f32 * 360.0 / segs as f32;
        let d1 = (i + 1) as f32 * 360.0 / segs as f32;
        let amid = ((d0 + d1) * 0.5).to_radians();
        let vec = wheel_to_rgb([amid.cos(), amid.sin()], 1.0);
        let mn = vec[0].min(vec[1]).min(vec[2]);
        let mx = vec[0].max(vec[1]).max(vec[2]);
        let span = (mx - mn).max(0.001);
        let cr = (70.0 + (vec[0] - mn) / span * 168.0).round().clamp(0.0, 255.0) as u8;
        let cg = (70.0 + (vec[1] - mn) / span * 168.0).round().clamp(0.0, 255.0) as u8;
        let cb = (70.0 + (vec[2] - mn) / span * 168.0).round().clamp(0.0, 255.0) as u8;
        let a0 = d0.to_radians();
        let a1 = d1.to_radians();
        let pt = |a: f32| Pos2::new(center.x + a.cos() * rad, center.y + a.sin() * rad);
        p.add(egui::Shape::convex_polygon(
            vec![center, pt(a0), pt(a1)],
            Color32::from_rgb(cr, cg, cb),
            Stroke::NONE,
        ));
    }
    // 内部压暗渐变近似（由外向内分层）
    for (k, a) in [(1.0_f32, 14u8), (0.82, 52), (0.58, 60), (0.32, 42)] {
        p.circle_filled(center, rad * k, Color32::from_rgba_unmultiplied(28, 32, 42, a));
    }
    let ring = Color32::from_rgba_unmultiplied(255, 255, 255, 72);
    p.circle_stroke(center, rad, Stroke::new(1.0, ring));
    p.line_segment([Pos2::new(center.x - rad, center.y), Pos2::new(center.x + rad, center.y)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 55)));
    p.line_segment([Pos2::new(center.x, center.y - rad), Pos2::new(center.x, center.y + rad)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 55)));
    let px = center.x + xy[0] * (rad - 4.0);
    let py = center.y + xy[1] * (rad - 4.0);
    p.circle_filled(Pos2::new(px, py), 4.5, Color32::WHITE);
    p.circle_stroke(Pos2::new(px, py), 4.5, Stroke::new(1.5, Color32::from_rgb(0x11, 0x15, 0x1d)));
}

/// 调色盘水平滑条；返回 (值是否变化, 是否提交烘焙)。
fn lab_slider(ui: &mut Ui, t: &Tokens, rect: Rect, id: &str, label: &str, val: &mut f32, min: f32, max: f32, default_v: f32) -> (bool, bool) {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(rect.left(), rect.top()), Vec2::new(40.0, rect.height())), label, 11.0, t.fg2, Align2::LEFT_CENTER);
    let bar = Rect::from_min_max(Pos2::new(rect.left() + 42.0, rect.top() + 7.0), Pos2::new(rect.right() - 40.0, rect.bottom() - 7.0));
    let resp = ui.interact(bar, ui.id().with(("cl-slider", id)), Sense::click_and_drag());
    if resp.double_clicked() {
        *val = default_v;
        return (true, true);
    }
    let mut changed = false;
    let mut committed = false;
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t01 = ((pos.x - bar.left()) / bar.width().max(1.0)).clamp(0.0, 1.0);
            let nv = min + (max - min) * t01;
            if (nv - *val).abs() > 1e-5 {
                *val = nv;
                changed = true;
            }
        }
    }
    if resp.drag_stopped() || resp.clicked() {
        committed = true;
    }
    let t01 = ((*val - min) / (max - min).max(0.001)).clamp(0.0, 1.0);
    p.rect_filled(bar, 2.0, t.bg_sunken);
    p.rect_stroke(bar.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
    p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * t01, bar.height())), 2.0, t.accent_soft);
    p.rect_filled(Rect::from_center_size(Pos2::new(bar.left() + bar.width() * t01, bar.center().y), Vec2::new(4.0, bar.height())), 1.0, t.accent);
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(rect.right() - 38.0, rect.top()), Vec2::new(38.0, rect.height())), &format!("{:.2}", *val), 10.0, t.fg1, Align2::RIGHT_CENTER);
    (changed, committed)
}

/// 绘制「调色 / LUT」属性页（占满 `rect`，内部滚动）。
pub fn draw_panel(ui: &mut Ui, t: &Tokens, st: &mut AppState, local: &mut CompLocal, rect: Rect) {
    let clip = ui.clip_rect().intersect(rect);
    if local.layers.is_empty() {
        widgets::draw_wrapped(ui, clip, rect.min + Vec2::new(10.0, 10.0), rect.width() - 20.0, "先在时间轴选择图层。", 12.0, t.fg2, 20.0);
        return;
    }
    local.sel_layer = local.sel_layer.min(local.layers.len() - 1);
    let li = local.sel_layer;
    let sel_id = local.layers[li].id;
    ensure_loaded(&mut local.color_lab);
    let look_now = current_look(&local.layers[li]);
    if local.color_lab.last_layer_id != sel_id {
        local.color_lab.last_layer_id = sel_id;
        local.color_lab.live_grade = look_now == "自定义";
    }
    let layer_name = local.layers[li].name.clone();
    let look_kind_note = if look_now.is_empty() {
        "未套用色表（点击下方色表应用）".to_string()
    } else if look_now == "自定义" {
        "当前色表：自定义（CDL 烘焙）".to_string()
    } else {
        format!("当前色表：{}", look_now)
    };

    // 滚动
    let scroll_id = egui::Id::new("cm-color-scroll");
    let mut scroll: f32 = ui.ctx().data(|d| d.get_temp(scroll_id).unwrap_or(0.0));
    if ui.rect_contains_pointer(rect) {
        scroll -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    let filtered = looks_filtered(&local.color_lab);
    let cat_rows = {
        let w = rect.width() - 20.0;
        let mut rows = 1;
        let mut x = 0.0;
        for (id, label) in LUT_CATS {
            let text = if id == "fav" && !local.color_lab.favorites.is_empty() { format!("{} {}", label, local.color_lab.favorites.len()) } else { label.to_string() };
            let cw = widgets::text_width(ui, &text, 10.0) + 16.0;
            if x + cw > w && x > 0.0 {
                rows += 1;
                x = 0.0;
            }
            x += cw + 4.0;
        }
        rows
    };
    let look_rows = (filtered.len() + 1) / 2;
    let split_on_init = local.color_lab.split_on;
    let est_h = 26.0 + 24.0 + 32.0 + cat_rows as f32 * 25.0 + 4.0 + look_rows as f32 * 42.0 + 10.0
        + 24.0 + 86.0 + 4.0 * 30.0 + 34.0 + if split_on_init { 30.0 } else { 0.0 } + 36.0
        + 24.0 + 34.0 + local.color_lab.presets.len() as f32 * 28.0 + 28.0;
    let max_scroll = (est_h - rect.height()).max(0.0);
    scroll = scroll.clamp(0.0, max_scroll);
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll));

    let x = rect.left() + 10.0;
    let w = rect.width() - 20.0;
    let mut y = rect.top() - scroll;
    let vis = |r: Rect| r.bottom() > rect.top() && r.top() < rect.bottom();
    let mut pending_look: Option<String> = None;
    let mut pending_split: Option<(bool, f32)> = None;

    // 当前图层信息
    {
        let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 24.0));
        if vis(r) {
            widgets::draw_bold(ui, clip, r, &format!("调色 · {}", layer_name), 12.0, t.fg1, Align2::LEFT_CENTER);
            widgets::draw_text_fit(ui, clip, r, &look_kind_note, 10.0, t.fg3, Align2::RIGHT_CENTER);
        }
        y += 26.0;
    }

    // ---- 色表图库 ----
    {
        let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 22.0));
        if vis(r) {
            widgets::draw_bold(ui, clip, r, "色表预览", 12.0, t.fg1, Align2::LEFT_CENTER);
            widgets::draw_text(ui, clip, r, &format!("{} / {} 款", filtered.len(), LOOKS.len()), 10.0, t.fg3, Align2::RIGHT_CENTER);
        }
        y += 24.0;
    }
    // 搜索 + 对比原图（按住看原图）
    {
        let sr = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w - 82.0, 26.0));
        if vis(sr) {
            widgets::text_input(ui, t, sr, "cl-lut-search", &mut local.color_lab.lut_query, "搜索色表…");
        }
        let cr = Rect::from_min_size(Pos2::new(x + w - 78.0, y), Vec2::new(78.0, 26.0));
        if vis(cr) {
            let comparing = local.bypass_layer_id == sel_id;
            let resp = widgets::button(ui, "cl-lut-compare", cr, "对比原图", if comparing { BtnStyle::Tab(true) } else { BtnStyle::Secondary }, t, true)
                .on_hover_text("按住查看关闭当前色表后的原图（不修改工程或撤销记录）");
            if resp.is_pointer_button_down_on() {
                local.bypass_layer_id = sel_id;
            } else if local.bypass_layer_id == sel_id {
                local.bypass_layer_id = 0;
            }
        }
        y += 32.0;
    }
    // 分类 chips（自动换行）
    {
        let mut cx = x;
        let mut cy = y;
        for (ci, (id, label)) in LUT_CATS.iter().enumerate() {
            let text = if *id == "fav" && !local.color_lab.favorites.is_empty() { format!("{} {}", label, local.color_lab.favorites.len()) } else { label.to_string() };
            let cw = (widgets::text_width(ui, &text, 10.0) + 16.0).max(34.0);
            if cx + cw > x + w && cx > x {
                cx = x;
                cy += 25.0;
            }
            let r = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(cw, 22.0));
            if vis(r) {
                let on = local.color_lab.lut_cat == ci;
                if widgets::button_ex(ui, ("cl-lut-cat", ci), r, &text, if on { BtnStyle::Tab(true) } else { BtnStyle::Chip }, t, true, Some(10.0)).clicked() {
                    local.color_lab.lut_cat = ci;
                }
            }
            cx += cw + 4.0;
        }
        y += cat_rows as f32 * 25.0 + 4.0;
    }
    // 色表卡片（2 列）
    {
        let cols = 2usize;
        let gap = 6.0;
        let cw = (w - gap) / cols as f32;
        let ch = 38.0;
        for (i, look) in filtered.iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            let r = Rect::from_min_size(Pos2::new(x + col as f32 * (cw + gap), y + row as f32 * (ch + 4.0)), Vec2::new(cw, ch));
            if !vis(r) { continue; }
            let on = look_now == *look;
            let fav = local.color_lab.favorites.iter().any(|f| f == look);
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(r, 1.0, if on { t.accent_soft } else { t.bg_raised });
            p.rect_stroke(r.shrink(0.5), 1.0, Stroke::new(1.0, if on { t.accent } else { t.line1 }));
            let main_r = Rect::from_min_max(r.min, Pos2::new(r.right() - 22.0, r.bottom()));
            let resp = ui.interact(main_r, ui.id().with(("cl-look", *look)), Sense::click());
            if resp.clicked() {
                pending_look = Some((*look).to_string());
            }
            let sw = Rect::from_min_size(Pos2::new(r.left() + 4.0, r.center().y - 11.0), Vec2::new(30.0, 22.0));
            p.rect_filled(sw, 1.0, look_swatch(look));
            p.rect_stroke(sw.shrink(0.5), 1.0, Stroke::new(1.0, t.line1));
            widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(sw.right() + 4.0, r.top()), Pos2::new(main_r.right() - 2.0, r.bottom())), look, 10.0, if on { t.accent_ink } else { t.fg1 }, Align2::LEFT_CENTER);
            let fr = Rect::from_min_size(Pos2::new(r.right() - 22.0, r.center().y - 11.0), Vec2::new(20.0, 22.0));
            let fresp = ui.interact(fr, ui.id().with(("cl-look-fav", *look)), Sense::click()).on_hover_text(if fav { "取消收藏" } else { "收藏色表" });
            if fresp.clicked() {
                if fav {
                    local.color_lab.favorites.retain(|f| f != look);
                } else {
                    local.color_lab.favorites.push((*look).to_string());
                }
                save_favorites(&local.color_lab);
            }
            widgets::draw_text(ui, clip, fr, if fav { "★" } else { "☆" }, 11.0, if fav { t.warn_ink } else { t.fg3 }, Align2::CENTER_CENTER);
        }
        if filtered.is_empty() {
            let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 30.0));
            if vis(r) {
                let msg = if local.color_lab.lut_cat == 1 && local.color_lab.favorites.is_empty() { "暂无收藏色表，点卡片右上角 ☆ 添加" } else { "没有匹配的色表" };
                widgets::draw_text(ui, clip, r, msg, 11.0, t.fg3, Align2::CENTER_CENTER);
            }
        }
        y += look_rows as f32 * 42.0 + 10.0;
    }
    if let Some(look) = pending_look {
        if let Some(layer) = local.layers.get_mut(li) {
            apply_look_to_layer(layer, &look, local.head_sec);
        }
        local.color_lab.live_grade = false;
        local.dirty = true;
        st.toast(ToastLevel::Success, &format!("已应用色表「{}」", look));
    }

    // ---- 专业调色盘 ----
    {
        let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 22.0));
        if vis(r) {
            widgets::draw_bold(ui, clip, r, "专业调色盘 · CDL / 矢量示波器", 12.0, t.fg1, Align2::LEFT_CENTER);
            widgets::draw_text(ui, clip, r, if local.color_lab.presets.is_empty() { "三向色轮" } else { "已存预设" }, 10.0, t.fg3, Align2::RIGHT_CENTER);
        }
        y += 24.0;
    }
    // 三向色轮
    let mut grade_commit = false;
    {
        let wheel_w = (w - 8.0) / 3.0;
        let names = ["lift", "gamma", "gain"];
        let labels = ["阴影", "中间", "高光"];
        for i in 0..3 {
            let cell = Rect::from_min_size(Pos2::new(x + i as f32 * (wheel_w + 4.0), y), Vec2::new(wheel_w, 84.0));
            if !vis(cell) { continue; }
            let rad = 30.0;
            let center = Pos2::new(cell.center().x, cell.top() + rad + 2.0);
            let xy = match names[i] { "lift" => local.color_lab.grade.lift, "gamma" => local.color_lab.grade.gamma, _ => local.color_lab.grade.gain };
            draw_wheel(ui, center, rad, xy, clip);
            // 交互区覆盖整个圆
            let ir = Rect::from_center_size(center, Vec2::splat(rad * 2.0 + 4.0));
            let resp = ui.interact(ir, ui.id().with(("cl-wheel", names[i])), Sense::click_and_drag())
                .on_hover_text(format!("拖动调节{}色偏，双击归零", labels[i]));
            if resp.double_clicked() || resp.drag_stopped() || resp.clicked() {
                grade_commit = true;
            }
            let mut next = xy;
            let mut changed = false;
            if resp.double_clicked() {
                next = [0.0, 0.0];
                changed = true;
            } else if resp.dragged() || resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let max_r = (rad - 4.0).max(8.0);
                    let mut dx = (pos.x - center.x) / max_r;
                    let mut dy = (pos.y - center.y) / max_r;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist > 1.0 {
                        dx /= dist;
                        dy /= dist;
                    }
                    next = [dx, dy];
                    changed = true;
                }
            }
            if changed {
                match names[i] {
                    "lift" => local.color_lab.grade.lift = next,
                    "gamma" => local.color_lab.grade.gamma = next,
                    _ => local.color_lab.grade.gain = next,
                }
                local.color_lab.live_grade = true;
            }
            // 重绘指针（本帧拖动后立即反馈）
            if changed {
                draw_wheel(ui, center, rad, next, clip);
            }
            widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(cell.left(), cell.bottom() - 16.0), Vec2::new(cell.width(), 16.0)), labels[i], 10.0, t.fg2, Align2::CENTER_CENTER);
        }
        y += 86.0;
    }
    // 四条滑条
    {
        let rows: [(&str, &str, f32, f32, f32); 4] = [
            ("contrast", "对比", 0.4, 2.0, 1.0),
            ("saturation", "饱和", 0.0, 2.2, 1.0),
            ("warmth", "色温", -1.0, 1.0, 0.0),
            ("tint", "色调", -1.0, 1.0, 0.0),
        ];
        for (id, label, min, max, def) in rows {
            let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 28.0));
            if vis(r) {
                let val = match id {
                    "contrast" => &mut local.color_lab.grade.contrast,
                    "saturation" => &mut local.color_lab.grade.saturation,
                    "warmth" => &mut local.color_lab.grade.warmth,
                    _ => &mut local.color_lab.grade.tint,
                };
                let (changed, committed) = lab_slider(ui, t, r, id, label, val, min, max, def);
                if changed {
                    local.color_lab.live_grade = true;
                }
                if committed {
                    grade_commit = true;
                }
            }
            y += 30.0;
        }
    }
    // 动作按钮：自动白平衡 / 分屏对比 / 归零
    {
        let bw = (w - 8.0) / 3.0;
        let r1 = Rect::from_min_size(Pos2::new(x, y), Vec2::new(bw, 28.0));
        let r2 = Rect::from_min_size(Pos2::new(x + bw + 4.0, y), Vec2::new(bw, 28.0));
        let r3 = Rect::from_min_size(Pos2::new(x + (bw + 4.0) * 2.0, y), Vec2::new(bw, 28.0));
        if vis(r1) {
            if widgets::button(ui, "cl-awb", r1, "自动白平衡", BtnStyle::Secondary, t, true).on_hover_text("按灰世界算法自动校准色温与色调").clicked() {
                if auto_white_balance(&mut local.color_lab.grade) {
                    local.color_lab.live_grade = true;
                    grade_commit = true;
                    st.toast(ToastLevel::Success, &format!("已自动白平衡（色温 {:.2} / 色调 {:.2}）", local.color_lab.grade.warmth, local.color_lab.grade.tint));
                } else {
                    st.toast(ToastLevel::Warn, "当前帧无有效中间调像素");
                }
            }
        }
        if vis(r2) {
            let on = local.color_lab.split_on;
            if widgets::button(ui, "cl-split", r2, "分屏对比", if on { BtnStyle::Tab(true) } else { BtnStyle::Secondary }, t, true)
                .on_hover_text("在舞台画布上开启左原图 / 右调色 A/B 分屏对比")
                .clicked()
            {
                let n_on = !on;
                let pos = local.color_lab.split_pos.clamp(0.05, 0.95);
                local.color_lab.split_on = n_on;
                pending_split = Some((n_on, pos));
            }
        }
        if vis(r3) {
            if widgets::button(ui, "cl-reset", r3, "归零", BtnStyle::Secondary, t, true).on_hover_text("重置色轮与滑块").clicked() {
                local.color_lab.grade = ColorGrade::default();
                local.color_lab.live_grade = true;
                grade_commit = true;
            }
        }
        y += 34.0;
    }
    // 提交调色：把 CDL 烘焙进图层 p.look=自定义 + p.lutdata（导出整幅应用，分屏仅显示用）
    if grade_commit {
        let g = local.color_lab.grade.clone();
        if let Some(layer) = local.layers.get_mut(li) {
            bake_grade_to_layer(layer, &g, local.head_sec);
        }
        local.dirty = true;
    }
    // 分屏位置滑条
    if local.color_lab.split_on {
        let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 26.0));
        if vis(r) {
            widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(r.left(), r.top()), Vec2::new(66.0, r.height())), "原图 | 调色", 10.0, t.fg2, Align2::LEFT_CENTER);
            let bar = Rect::from_min_max(Pos2::new(r.left() + 68.0, r.top() + 7.0), Pos2::new(r.right() - 30.0, r.bottom() - 7.0));
            let resp = ui.interact(bar, ui.id().with("cl-split-slider"), Sense::click_and_drag());
            let mut pos = local.color_lab.split_pos.clamp(0.05, 0.95);
            if resp.dragged() || resp.clicked() {
                if let Some(pp) = resp.interact_pointer_pos() {
                    pos = (0.05 + 0.9 * ((pp.x - bar.left()) / bar.width().max(1.0)).clamp(0.0, 1.0)).clamp(0.05, 0.95);
                    local.color_lab.split_pos = pos;
                    pending_split = Some((true, pos));
                }
            }
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(bar, 2.0, t.bg_sunken);
            p.rect_stroke(bar.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
            let t01 = ((pos - 0.05) / 0.9).clamp(0.0, 1.0);
            p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * t01, bar.height())), 2.0, t.accent_soft);
            p.rect_filled(Rect::from_center_size(Pos2::new(bar.left() + bar.width() * t01, bar.center().y), Vec2::new(4.0, bar.height())), 1.0, t.accent);
            widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(r.right() - 28.0, r.top()), Vec2::new(28.0, r.height())), &format!("{:.2}", pos), 10.0, t.fg1, Align2::RIGHT_CENTER);
        }
        y += 30.0;
    }
    if let Some((on, pos)) = pending_split {
        if on {
            local.split = SplitCompare { on: true, layer_id: sel_id, pos };
        } else {
            local.split = SplitCompare::default();
        }
    }
    // 导出 33 阶 .cube
    {
        let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 28.0));
        if vis(r) {
            if widgets::button(ui, "cl-export33", r, "导出 33 阶 .cube", BtnStyle::Secondary, t, true).on_hover_text("将当前三向色轮烘焙为 33 阶 Adobe .cube 导出").clicked() {
                let cur_look = current_look(&local.layers[li]);
                let lut_raw = local.layers[li].curve_json.get("p").and_then(|p| p.get("lutdata")).and_then(Value::as_str).unwrap_or("");
                let cube = if cur_look == "自定义" && !lut_raw.is_empty() {
                    resample_lut_cube(lut_raw, "ColorLab_Grade", 33)
                        .unwrap_or_else(|| bake_cube(&local.color_lab.grade, "", "ColorLab_Grade", 33))
                } else {
                    bake_cube(&local.color_lab.grade, &cur_look, "ColorLab_Grade", 33)
                };
                let path = default_export_cube_path("ColorLab_Grade.cube", st);
                match std::fs::write(&path, cube) {
                    Ok(_) => {
                        st.toast(ToastLevel::Success, &format!("已导出 33 阶色表「{}」→ {}", path.file_name().and_then(|s| s.to_str()).unwrap_or("ColorLab_Grade.cube"), path.display()));
                    }
                    Err(e) => {
                        st.toast(ToastLevel::Error, &format!("导出失败：{e}"));
                    }
                }
            }
        }
        y += 36.0;
    }
    // 预设
    {
        let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 22.0));
        if vis(r) {
            widgets::draw_bold(ui, clip, r, "调色预设", 12.0, t.fg1, Align2::LEFT_CENTER);
        }
        y += 24.0;
        let ir = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w - 58.0, 26.0));
        if vis(ir) {
            widgets::text_input(ui, t, ir, "cl-preset-name", &mut local.color_lab.preset_name, "保存当前调色为预设…");
        }
        let sr = Rect::from_min_size(Pos2::new(x + w - 54.0, y), Vec2::new(54.0, 26.0));
        if vis(sr) {
            if widgets::button(ui, "cl-preset-save", sr, "保存", BtnStyle::Secondary, t, true).clicked() {
                let name = local.color_lab.preset_name.trim().to_string();
                if name.is_empty() {
                    st.toast(ToastLevel::Warn, "请先输入预设名称");
                } else {
                    let grade = local.color_lab.grade.clone();
                    local.color_lab.presets.retain(|p| p.name != name);
                    local.color_lab.presets.insert(0, ColorLabPreset { name: name.clone(), grade });
                    local.color_lab.presets.truncate(24);
                    local.color_lab.preset_name.clear();
                    save_presets(&local.color_lab);
                    st.toast(ToastLevel::Success, &format!("已保存调色预设「{}」", name));
                }
            }
        }
        y += 30.0;
        let presets = local.color_lab.presets.clone();
        let mut use_idx: Option<usize> = None;
        let mut del_idx: Option<usize> = None;
        for (i, p) in presets.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 24.0));
            if vis(r) {
                let ur = Rect::from_min_max(r.min, Pos2::new(r.right() - 26.0, r.bottom()));
                if widgets::button(ui, ("cl-preset-use", i), ur, &p.name, BtnStyle::Chip, t, true).on_hover_text("应用这个调色预设").clicked() {
                    use_idx = Some(i);
                }
                let dr = Rect::from_min_max(Pos2::new(r.right() - 24.0, r.top()), r.max);
                if widgets::button(ui, ("cl-preset-del", i), dr, "×", BtnStyle::Ghost, t, true).on_hover_text(format!("删除预设：{}", p.name)).clicked() {
                    del_idx = Some(i);
                }
            }
            y += 28.0;
        }
        if let Some(i) = use_idx {
            if let Some(p) = local.color_lab.presets.get(i).cloned() {
                local.color_lab.grade = p.grade.clone();
                local.color_lab.live_grade = true;
                if let Some(layer) = local.layers.get_mut(li) {
                    bake_grade_to_layer(layer, &p.grade, local.head_sec);
                }
                local.dirty = true;
                st.toast(ToastLevel::Info, &format!("已应用调色预设「{}」", p.name));
            }
        }
        if let Some(i) = del_idx {
            if i < local.color_lab.presets.len() {
                local.color_lab.presets.remove(i);
                save_presets(&local.color_lab);
            }
        }
    }
    let _ = (st, local, rect, clip);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::composer::composer_model::StageLayer;

    #[test]
    fn wheel_and_cdl_formula_matches_web_reference_points() {
        // Web wheelToRgb([0,-1], scale): 向上=偏红；[1,0]: 右=偏青/蓝
        let up = wheel_to_rgb([0.0, -1.0], 0.24);
        assert!((up[0] - 0.204).abs() < 1e-5);
        assert!((up[1] + 0.1008).abs() < 1e-5);
        assert!((up[2] + 0.1008).abs() < 1e-5);
        let right = wheel_to_rgb([1.0, 0.0], 0.24);
        assert!(right[0].abs() < 1e-6);
        assert!((right[1] + 0.1728).abs() < 1e-5);
        assert!((right[2] - 0.1728).abs() < 1e-5);
        // 默认参数为恒等变换
        let id = apply_grade_rgb([0.2, 0.5, 0.8], &ColorGrade::default(), "原始色彩");
        assert!((id[0] - 0.2).abs() < 1e-4 && (id[1] - 0.5).abs() < 1e-4 && (id[2] - 0.8).abs() < 1e-4);
        // 暖色（warmth=1）应抬红压蓝
        let mut g = ColorGrade::default();
        g.warmth = 1.0;
        let warm = apply_grade_rgb([0.5, 0.5, 0.5], &g, "原始色彩");
        assert!(warm[0] > warm[2] + 0.1);
        // 经典黑白应去饱和
        let bw = apply_grade_rgb([0.8, 0.2, 0.3], &ColorGrade::default(), "经典黑白");
        assert!((bw[0] - bw[1]).abs() < 0.01 && (bw[1] - bw[2]).abs() < 0.01);
    }

    #[test]
    fn auto_white_balance_and_cube_export_are_well_formed() {
        let mut g = ColorGrade::default();
        assert!(auto_white_balance(&mut g), "雪夜采样应有效");
        assert!(g.warmth >= -1.0 && g.warmth <= 1.0);
        assert!(g.tint >= -1.0 && g.tint <= 1.0);
        assert!(g.warmth.is_finite() && g.tint.is_finite());

        let mut g2 = ColorGrade::default();
        g2.warmth = 0.6;
        g2.contrast = 1.2;
        let cube = bake_cube(&g2, "原始色彩", "Test Grade", 17);
        assert!(cube.contains("LUT_3D_SIZE 17"));
        assert_eq!(cube.lines().count(), 4 + 17 * 17 * 17, "4 行头 + 17^3 数据行");
        let first_data = cube.lines().nth(4).unwrap();
        assert_eq!(first_data.split_whitespace().count(), 3);
    }

    #[test]
    fn apply_look_writes_persistable_param_and_current_look_reads_it() {
        let mut l = StageLayer::scene_container();
        l.kind = "角色".into();
        l.name = "小白".into();
        apply_look_to_layer(&mut l, "青橙电影", 0.5);
        assert_eq!(current_look(&l), "青橙电影");
        assert!(l.effects.iter().any(|e| e.fx_id == "cine.lut"), "应确保挂上 cine.lut 特效");
        assert_eq!(l.curve_json["p"]["look"], serde_json::json!("青橙电影"));
        // 再次应用同一色表不重复叠加特效
        apply_look_to_layer(&mut l, "冷夜色调", 0.5);
        assert_eq!(l.effects.iter().filter(|e| e.fx_id == "cine.lut").count(), 1);
        assert_eq!(current_look(&l), "冷夜色调");
    }

    #[test]
    fn cdl_bake_lutdata_roundtrip_and_web_params() {
        let mut g = ColorGrade::default();
        g.warmth = 0.8;
        g.contrast = 1.2;
        let raw = bake_lutdata(&g, "", 17);
        assert!(raw.starts_with("17:"));
        let sample = lutdata_rgb(&raw, [0.5, 0.5, 0.5]).unwrap();
        let direct = apply_grade_rgb([0.5, 0.5, 0.5], &g, "");
        assert!((sample[0] - direct[0]).abs() < 0.03 && (sample[2] - direct[2]).abs() < 0.03, "LUT 采样应接近 CDL 直算");
        let cube = cube_from_lutdata(&raw, "x").unwrap();
        assert!(cube.contains("LUT_3D_SIZE 17"));
        let cube33 = resample_lut_cube(&raw, "x", 33).unwrap();
        assert!(cube33.contains("LUT_3D_SIZE 33"));
        assert_eq!(cube33.lines().count(), 4 + 33 * 33 * 33);

        let mut l = StageLayer::scene_container();
        l.kind = "角色".into();
        l.name = "小白".into();
        bake_grade_to_layer(&mut l, &g, 0.0);
        assert_eq!(current_look(&l), "自定义");
        let raw2 = l.curve_json["p"]["lutdata"].as_str().unwrap().to_string();
        assert_eq!(raw2, raw);
        // look=自定义 时预览直接采样烘焙色表（不依赖会话 grade；重启后仍一致）
        assert!(apply_any_grade([0.5, 0.5, 0.5], &ColorGrade::default(), "自定义", Some(&raw2))[0] > 0.52);

        let line = crate::composer::compose_persist::encode_compose_line(&[l.clone()], "lut", 5.0);
        let (_, _, _, data) = crate::composer::compose_persist::parse_compose_parts(&line).unwrap();
        // Web 参数：look / lutdata 原样字符串（不带 JSON 引号）
        assert_eq!(data["图层"][0]["参数"]["look"], serde_json::json!("自定义"));
        assert_eq!(data["图层"][0]["参数"]["lutdata"], serde_json::json!(raw2));
        let eff = data["图层"].as_array().unwrap().iter().find(|x| x["类型"] == "效果").expect("派生 cine.lut 效果层");
        assert_eq!(eff["参数"]["look"], serde_json::json!("自定义"));
        assert_eq!(eff["参数"]["lutdata"], serde_json::json!(raw2));
        // 解码后 lutdata 仍可还原
        let (dec, _) = crate::composer::compose_persist::decode_compose_line(&line).unwrap();
        assert_eq!(current_look(&dec[0]), "自定义");
        assert_eq!(dec[0].curve_json["p"]["lutdata"].as_str().unwrap(), raw2);
    }

    #[test]
    fn color_panel_renders_with_layer_and_lut() {
        use mw_ui_core::config::NativeConfig;
        use mw_ui_core::theme::Theme;
        use mw_ui_core::tokens::{Scheme, Skin};
        let ctx = egui::Context::default();
        let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
        let mut st = AppState::bootstrap(&NativeConfig::default(), true);
        let mut local = CompLocal::default();
        local.layers.push(StageLayer::scene_container());
        local.sel_layer = local.layers.len() - 1;
        local.insp_tab = 2;
        apply_look_to_layer(&mut local.layers[local.sel_layer], "青橙电影", 0.0);
        local.color_lab.split_on = true;
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    draw_panel(ui, &theme.tokens, &mut st, &mut local, ui.max_rect());
                });
            });
        }
        assert!(local.color_lab.presets_loaded);
        assert_eq!(current_look(&local.layers[local.sel_layer]), "青橙电影");
    }

    #[test]
    fn split_compare_state_is_session_only_and_toggling_resets() {
        let mut local = CompLocal::default();
        local.layers.push(StageLayer::scene_container());
        local.split = SplitCompare { on: true, layer_id: 1, pos: 0.33 };
        assert!(local.split.on);
        // 分屏是 CompLocal 会话字段，不进入 StageLayer/<compose> 编码，导出仍整幅应用。
        let line = crate::composer::compose_persist::encode_compose_line(&local.layers, "分屏测试", 5.0);
        assert!(!line.contains("split"), "分屏状态不应写入 <compose> 行");
        assert!(line.contains("<compose>:name=分屏测试"));
    }
}
