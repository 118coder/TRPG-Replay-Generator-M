//! Shared 3D LUT color grading engine (single truth for native server/CLI and browser WASM).
//!
//! Covers:
//! - 28 built-in cinematic/TRPG looks (indices 0..18 match legacy templates identically);
//! - Basic exposure/brightness/contrast/saturation/warmth/tone 3D LUT generation;
//! - Adobe `.cube` 3D LUT parsing, range clamping, trilinear resampling, and compact base64 packing.
//!
//! No DOM, filesystem, or extra crate dependencies.

use crate::rig_spine::{decode_base64, encode_base64};
use serde_json::{json, Value};

#[derive(Clone, Copy)]
struct LookRecipe {
    name: &'static str,
    sat: f64,
    contrast: f64,
    low: [f64; 3],
    high: [f64; 3],
    gamma: f64,
}

const LOOKS: &[LookRecipe] = &[
    // 0..18: legacy built-in looks (keep exact order and values for saved template parity)
    LookRecipe { name: "原始色彩", sat: 1.0, contrast: 1.0, low: [0.0, 0.0, 0.0], high: [1.0, 1.0, 1.0], gamma: 1.0 },
    LookRecipe { name: "室内暖调", sat: 1.05, contrast: 1.01, low: [0.05, 0.018, 0.0], high: [1.09, 1.01, 0.85], gamma: 1.0 },
    LookRecipe { name: "冷夜色调", sat: 0.79, contrast: 1.05, low: [0.005, 0.026, 0.08], high: [0.61, 0.79, 1.02], gamma: 1.0 },
    LookRecipe { name: "棕褐回忆", sat: 0.0, contrast: 0.94, low: [0.10, 0.05, 0.012], high: [1.12, 0.93, 0.65], gamma: 1.0 },
    LookRecipe { name: "胶片暖黄", sat: 0.88, contrast: 1.08, low: [0.055, 0.034, 0.014], high: [1.12, 1.05, 0.78], gamma: 1.0 },
    LookRecipe { name: "褪色回忆", sat: 0.56, contrast: 0.87, low: [0.11, 0.096, 0.095], high: [1.02, 0.967, 0.876], gamma: 1.0 },
    LookRecipe { name: "复古港风", sat: 1.24, contrast: 1.16, low: [0.015, 0.105, 0.094], high: [1.11, 0.93, 0.72], gamma: 1.0 },
    LookRecipe { name: "青橙电影", sat: 1.16, contrast: 1.12, low: [0.0, 0.092, 0.129], high: [1.18, 0.958, 0.79], gamma: 1.0 },
    LookRecipe { name: "黄昏金调", sat: 1.12, contrast: 1.02, low: [0.092, 0.032, 0.047], high: [1.18, 0.88, 0.55], gamma: 1.0 },
    LookRecipe { name: "月夜蓝调", sat: 0.67, contrast: 1.11, low: [0.014, 0.029, 0.082], high: [0.47, 0.672, 0.987], gamma: 1.0 },
    LookRecipe { name: "阴郁冷灰", sat: 0.38, contrast: 1.13, low: [0.04, 0.072, 0.095], high: [0.765, 0.81, 0.862], gamma: 1.0 },
    LookRecipe { name: "经典黑白", sat: 0.0, contrast: 1.0, low: [0.0, 0.0, 0.0], high: [1.0, 1.0, 1.0], gamma: 1.0 },
    LookRecipe { name: "高反差黑白", sat: 0.0, contrast: 1.58, low: [0.0, 0.0, 0.0], high: [1.0, 1.0, 1.0], gamma: 1.0 },
    LookRecipe { name: "清新日系", sat: 0.81, contrast: 0.92, low: [0.072, 0.112, 0.114], high: [1.04, 1.08, 1.04], gamma: 1.0 },
    LookRecipe { name: "樱花粉调", sat: 0.88, contrast: 0.96, low: [0.159, 0.068, 0.098], high: [1.12, 0.954, 1.015], gamma: 1.0 },
    LookRecipe { name: "森林绿调", sat: 1.08, contrast: 1.06, low: [0.012, 0.083, 0.048], high: [0.855, 1.076, 0.852], gamma: 1.0 },
    LookRecipe { name: "赛博霓虹", sat: 1.55, contrast: 1.26, low: [0.09, 0.016, 0.205], high: [1.13, 0.845, 1.16], gamma: 1.0 },
    LookRecipe { name: "梦境柔光", sat: 0.74, contrast: 0.82, low: [0.119, 0.088, 0.173], high: [1.15, 1.075, 1.14], gamma: 1.0 },
    // 18..28: new TRPG & cinematic looks
    LookRecipe { name: "克苏鲁幽绿", sat: 0.62, contrast: 1.24, low: [0.008, 0.068, 0.052], high: [0.76, 1.02, 0.82], gamma: 1.12 },
    LookRecipe { name: "猩红警戒", sat: 1.15, contrast: 1.28, low: [0.11, 0.008, 0.018], high: [1.22, 0.66, 0.60], gamma: 1.04 },
    LookRecipe { name: "雪国冰蓝", sat: 0.72, contrast: 1.06, low: [0.05, 0.095, 0.14], high: [0.96, 1.06, 1.18], gamma: 0.92 },
    LookRecipe { name: "蒸汽波紫青", sat: 1.42, contrast: 1.14, low: [0.11, 0.025, 0.19], high: [0.88, 1.08, 1.22], gamma: 0.98 },
    LookRecipe { name: "深海幽影", sat: 0.58, contrast: 1.20, low: [0.004, 0.024, 0.075], high: [0.54, 0.86, 0.98], gamma: 1.16 },
    LookRecipe { name: "和风浮世绘", sat: 0.86, contrast: 1.10, low: [0.085, 0.055, 0.045], high: [1.06, 0.98, 0.82], gamma: 0.96 },
    LookRecipe { name: "老报纸泛黄", sat: 0.18, contrast: 1.08, low: [0.095, 0.072, 0.042], high: [1.04, 0.96, 0.78], gamma: 1.05 },
    LookRecipe { name: "翡翠森林", sat: 1.12, contrast: 1.12, low: [0.01, 0.068, 0.05], high: [0.84, 1.12, 0.92], gamma: 1.02 },
    LookRecipe { name: "暮紫幻境", sat: 1.08, contrast: 1.04, low: [0.075, 0.028, 0.12], high: [1.14, 0.88, 1.08], gamma: 0.96 },
    LookRecipe { name: "胶片高感", sat: 0.92, contrast: 1.22, low: [0.032, 0.035, 0.042], high: [1.08, 1.04, 0.96], gamma: 1.08 },
];

#[inline]
fn clamp01(x: f64) -> f64 {
    if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 }
}

#[inline]
fn to_byte(x: f64) -> u8 {
    (clamp01(x) * 255.0).round() as u8
}

/// Returns all canonical built-in look names in stable order.
pub fn look_names() -> Vec<&'static str> {
    LOOKS.iter().map(|l| l.name).collect()
}

fn build_lut<F: Fn(f64, f64, f64) -> [f64; 3]>(n: usize, pixel: F) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(n * n * n * 3);
    let denom = (n.saturating_sub(1)).max(1) as f64;
    for b in 0..n {
        let fb = b as f64 / denom;
        for g in 0..n {
            let fg = g as f64 / denom;
            for r in 0..n {
                let fr = r as f64 / denom;
                let rgb = pixel(fr, fg, fb);
                bytes.push(to_byte(rgb[0]));
                bytes.push(to_byte(rgb[1]));
                bytes.push(to_byte(rgb[2]));
            }
        }
    }
    bytes
}

/// Generates a 17×17×17 RGB 3D LUT for a named built-in look (falls back to index 0).
pub fn look_table(name: &str) -> (usize, Vec<u8>) {
    let recipe = LOOKS.iter().find(|l| l.name == name).unwrap_or(&LOOKS[0]);
    let inv_gamma = recipe.gamma;
    let bytes = build_lut(17, |r, g, b| {
        let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let ch = |v: f64, j: usize| {
            let mut u = ((v - y) * recipe.sat + y - 0.5) * recipe.contrast + 0.5;
            if (inv_gamma - 1.0).abs() > 1e-6 {
                u = clamp01(u).powf(inv_gamma);
            }
            recipe.low[j] + u * (recipe.high[j] - recipe.low[j])
        };
        [ch(r, 0), ch(g, 1), ch(b, 2)]
    });
    (17, bytes)
}

/// Generates a 33×33×33 RGB 3D LUT for the basic grading effect (`cine.grade`).
pub fn basic_table(
    exposure: f64,
    brightness: f64,
    contrast: f64,
    saturation: f64,
    warmth: f64,
    tone: &str,
    mix: f64,
) -> (usize, Vec<u8>) {
    let exp = 2.0f64.powf(exposure.clamp(-4.0, 4.0));
    let gain = 1.0 + contrast;
    let white = warmth * 0.18;
    let mix = clamp01(mix);
    let bytes = build_lut(33, |r, g, b| {
        let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let rgb = [
            ((y + (r - y) * saturation) * exp - 0.5) * gain + 0.5 + brightness + white,
            ((y + (g - y) * saturation) * exp - 0.5) * gain + 0.5 + brightness,
            ((y + (b - y) * saturation) * exp - 0.5) * gain + 0.5 + brightness - white,
        ];
        if tone == "原色" || tone.is_empty() {
            return rgb;
        }
        let l = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
        let tint = if tone == "棕褐" { [1.17, 0.98, 0.74] } else { [1.0, 1.0, 1.0] };
        [
            rgb[0] + (l * tint[0] - rgb[0]) * mix,
            rgb[1] + (l * tint[1] - rgb[1]) * mix,
            rgb[2] + (l * tint[2] - rgb[2]) * mix,
        ]
    });
    (33, bytes)
}

fn sample_trilinear(data: &[f32], n: usize, r: f64, g: f64, b: f64) -> [f64; 3] {
    let max_i = (n - 1) as f64;
    let x = clamp01(r) * max_i;
    let y = clamp01(g) * max_i;
    let z = clamp01(b) * max_i;
    let x0 = (x.floor() as usize).min(n - 2);
    let y0 = (y.floor() as usize).min(n - 2);
    let z0 = (z.floor() as usize).min(n - 2);
    let (dx, dy, dz) = (x - x0 as f64, y - y0 as f64, z - z0 as f64);
    let row = n * 3;
    let slice = row * n;
    let base = z0 * slice + y0 * row + x0 * 3;
    let mut out = [0.0; 3];
    for (j, slot) in out.iter_mut().enumerate() {
        let m = base + j;
        let h = m + slice;
        let lo = (data[m] as f64 * (1.0 - dx) + data[m + 3] as f64 * dx) * (1.0 - dy)
            + (data[m + row] as f64 * (1.0 - dx) + data[m + row + 3] as f64 * dx) * dy;
        let hi = (data[h] as f64 * (1.0 - dx) + data[h + 3] as f64 * dx) * (1.0 - dy)
            + (data[h + row] as f64 * (1.0 - dx) + data[h + row + 3] as f64 * dx) * dy;
        *slot = lo + (hi - lo) * dz;
    }
    out
}

/// Resamples a floating-point RGB 3D LUT cube (`3 * n^3`) down to at most 33³ and packs as `"N:<base64>"`.
pub fn pack_lut(n: usize, data: &[f32], lo: [f64; 3], hi: [f64; 3]) -> Result<String, String> {
    if !(2..=65).contains(&n) || data.len() != 3 * n * n * n {
        return Err("色表的行数或输入范围不正确".into());
    }
    if (0..3).any(|i| !lo[i].is_finite() || !hi[i].is_finite() || lo[i] >= hi[i]) {
        return Err("色表的行数或输入范围不正确".into());
    }
    let size = n.min(33);
    let bytes = build_lut(size, |r, g, b| {
        sample_trilinear(
            data,
            n,
            (r - lo[0]) / (hi[0] - lo[0]),
            (g - lo[1]) / (hi[1] - lo[1]),
            (b - lo[2]) / (hi[2] - lo[2]),
        )
    });
    Ok(format!("{size}:{}", encode_base64(&bytes)))
}

/// Parses an Adobe `.cube` 3D LUT text file into compact `"N:<base64>"` wire format.
pub fn parse_cube(text: &str) -> Result<String, String> {
    let mut n: usize = 0;
    let mut lo = [0.0f64; 3];
    let mut hi = [1.0f64; 3];
    let mut values: Vec<f32> = Vec::new();
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let row = raw.split('#').next().unwrap_or("").trim();
        if row.is_empty() || row.len() >= 5 && row[..5].eq_ignore_ascii_case("TITLE") && row.as_bytes().get(5).is_none_or(|b| b.is_ascii_whitespace()) {
            continue;
        }
        let parts: Vec<&str> = row.split_whitespace().collect();
        let key = parts[0].to_ascii_uppercase();
        if key == "LUT_3D_SIZE" {
            if n != 0 || parts.len() != 2 {
                return Err("请使用 2 到 65 阶的三维 .cube 文件".into());
            }
            let parsed: usize = parts[1]
                .parse()
                .ok()
                .filter(|&v: &usize| (2..=65).contains(&v))
                .ok_or_else(|| "请使用 2 到 65 阶的三维 .cube 文件".to_string())?;
            n = parsed;
            values = Vec::with_capacity(3 * n * n * n);
            continue;
        }
        if key == "DOMAIN_MIN" || key == "DOMAIN_MAX" {
            if parts.len() != 4 {
                return Err("输入范围应有三个数".into());
            }
            let mut triple = [0.0f64; 3];
            for i in 0..3 {
                let v: f64 = parts[i + 1].parse().map_err(|_| "输入范围应有三个数".to_string())?;
                if !v.is_finite() {
                    return Err("输入范围应有三个数".into());
                }
                triple[i] = v;
            }
            if key == "DOMAIN_MIN" {
                lo = triple;
            } else {
                hi = triple;
            }
            continue;
        }
        if key == "LUT_3D_INPUT_RANGE" && parts.len() == 3 {
            if let (Ok(a), Ok(b)) = (parts[1].parse::<f64>(), parts[2].parse::<f64>()) {
                if a.is_finite() && b.is_finite() {
                    lo = [a, a, a];
                    hi = [b, b, b];
                    continue;
                }
            }
        }
        if n == 0 || parts.len() != 3 || values.len() + 3 > 3 * n * n * n {
            return Err("未识别的三维色表数据，请检查文件格式".into());
        }
        for p in parts {
            let v: f64 = p.parse().map_err(|_| "未识别的三维色表数据，请检查文件格式".to_string())?;
            if !v.is_finite() {
                return Err("未识别的三维色表数据，请检查文件格式".into());
            }
            values.push(v.clamp(-65504.0, 65504.0) as f32);
        }
    }
    if n == 0 || values.len() != 3 * n * n * n {
        return Err("色表数据不完整，请重新选择文件".into());
    }
    pack_lut(n, &values, lo, hi)
}

/// Validates and decodes `"N:<base64>"` into `(n, bytes)`.
pub fn unpack_lut(raw: &str) -> Option<(usize, Vec<u8>)> {
    if raw.len() > 144_000 {
        return None;
    }
    let (size_s, b64) = raw.split_once(':')?;
    let n: usize = size_s.parse().ok()?;
    if !(2..=33).contains(&n) {
        return None;
    }
    let bytes = decode_base64(b64).ok()?;
    if bytes.len() != 3 * n * n * n {
        return None;
    }
    Some((n, bytes))
}

fn num_arg(r: &Value, k: &str, d: f64) -> f64 {
    r.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}

fn triple_arg(r: &Value, k: &str, d: [f64; 3]) -> [f64; 3] {
    match r.get(k).and_then(Value::as_array) {
        Some(a) if a.len() == 3 => [
            a[0].as_f64().unwrap_or(d[0]),
            a[1].as_f64().unwrap_or(d[1]),
            a[2].as_f64().unwrap_or(d[2]),
        ],
        _ => d,
    }
}

/// Formats an RGB 3D LUT buffer (`3 * n^3` bytes, red-fastest) as an Adobe `.cube` file.
pub fn format_cube(title: &str, n: usize, bytes: &[u8]) -> Result<String, String> {
    if !(2..=65).contains(&n) || bytes.len() != 3 * n * n * n {
        return Err("色表数据无效，无法导出 .cube".into());
    }
    let clean_title: String = title
        .chars()
        .filter(|c| !matches!(c, '\r' | '\n' | '"'))
        .take(64)
        .collect();
    let label = if clean_title.trim().is_empty() { "MoWorkshop LUT" } else { clean_title.trim() };
    let mut out = String::with_capacity(128 + n * n * n * 29);
    out.push_str(&format!("TITLE \"{label}\"\nLUT_3D_SIZE {n}\nDOMAIN_MIN 0 0 0\nDOMAIN_MAX 1 1 1\n"));
    for rgb in bytes.as_chunks::<3>().0 {
        out.push_str(&format!(
            "{:.6} {:.6} {:.6}\n",
            rgb[0] as f64 / 255.0,
            rgb[1] as f64 / 255.0,
            rgb[2] as f64 / 255.0
        ));
    }
    Ok(out)
}

/// Computes a 64-bin RGB + luma histogram (normalized 0..=1000 per-mille) and
/// percentile-based auto-levels suggestion from packed RGBA8 pixels.
/// Uses integer outputs so native MSVC and browser WASM produce identical JSON.
pub fn histogram(rgba: &[u8]) -> Result<Value, String> {
    if rgba.is_empty() || !rgba.len().is_multiple_of(4) || rgba.len() > 4_194_304 {
        return Err("直方图像素数据无效".into());
    }
    let mut r_bins = [0u32; 64];
    let mut g_bins = [0u32; 64];
    let mut b_bins = [0u32; 64];
    let mut l_bins = [0u32; 64];
    let mut l_full = [0u32; 256];
    let mut total = 0u64;
    let mut sum_l = 0u64;
    let mut shadow_clip = 0u64;
    let mut highlight_clip = 0u64;

    for px in rgba.as_chunks::<4>().0 {
        if px[3] == 0 {
            continue;
        }
        let r = px[0] as usize;
        let g = px[1] as usize;
        let b = px[2] as usize;
        let l = ((r * 2126 + g * 7152 + b * 722) / 10_000).min(255);
        r_bins[r >> 2] += 1;
        g_bins[g >> 2] += 1;
        b_bins[b >> 2] += 1;
        l_bins[l >> 2] += 1;
        l_full[l] += 1;
        total += 1;
        sum_l += l as u64;
        if l <= 4 {
            shadow_clip += 1;
        }
        if l >= 251 {
            highlight_clip += 1;
        }
    }
    if total == 0 {
        return Ok(json!({
            "pixels": 0,
            "meanLuma": 0,
            "shadowClip": 0,
            "highlightClip": 0,
            "r": vec![0u32; 64],
            "g": vec![0u32; 64],
            "b": vec![0u32; 64],
            "luma": vec![0u32; 64],
            "autoBlack": 0.0,
            "autoWhite": 1.0,
            "autoGamma": 1.0,
        }));
    }
    let max_bin = r_bins
        .iter()
        .chain(g_bins.iter())
        .chain(b_bins.iter())
        .chain(l_bins.iter())
        .copied()
        .max()
        .unwrap_or(1)
        .max(1);
    let norm = |arr: [u32; 64]| -> Vec<u32> {
        arr.iter()
            .map(|&v| ((v as u64 * 1000) / max_bin as u64) as u32)
            .collect()
    };
    let percentile = |p_num: u64, p_den: u64| -> usize {
        let target = (total * p_num) / p_den;
        let mut acc = 0u64;
        for (idx, &cnt) in l_full.iter().enumerate() {
            acc += cnt as u64;
            if acc >= target {
                return idx;
            }
        }
        255
    };
    let lo = percentile(5, 1000);
    let hi = percentile(995, 1000).max(lo + 16).min(255);
    let auto_black = ((lo as f64 / 255.0) * 100.0).round() / 100.0;
    let auto_white = ((hi as f64 / 255.0) * 100.0).round() / 100.0;
    let mean = (sum_l / total) as u32;
    let stretch_mean = ((mean as f64 - lo as f64) / (hi as f64 - lo as f64)).clamp(0.05, 0.95);
    let raw_gamma = (stretch_mean.ln() / 0.48_f64.ln()).clamp(0.45, 2.2);
    let auto_gamma = (raw_gamma * 100.0).round() / 100.0;

    Ok(json!({
        "pixels": total,
        "meanLuma": mean,
        "shadowClip": ((shadow_clip * 1000) / total) as u32,
        "highlightClip": ((highlight_clip * 1000) / total) as u32,
        "r": norm(r_bins),
        "g": norm(g_bins),
        "b": norm(b_bins),
        "luma": norm(l_bins),
        "autoBlack": auto_black,
        "autoWhite": auto_white,
        "autoGamma": auto_gamma,
    }))
}

#[inline]
fn round2(x: f64) -> f64 {
    if x.is_finite() { (x * 100.0).round() / 100.0 } else { 0.0 }
}

/// Computes a Gray-World luminance-weighted white balance correction from RGBA8 pixels.
/// Excludes transparent, crushed shadow (`luma < 12`), and clipped highlight (`luma > 245`) pixels.
pub fn auto_white_balance(rgba: &[u8]) -> Result<Value, String> {
    if rgba.is_empty() || !rgba.len().is_multiple_of(4) || rgba.len() > 4_194_304 {
        return Err("白平衡像素数据无效".into());
    }
    let mut sum_r = 0u64;
    let mut sum_g = 0u64;
    let mut sum_b = 0u64;
    let mut total = 0u64;
    for px in rgba.as_chunks::<4>().0 {
        if px[3] == 0 {
            continue;
        }
        let r = px[0] as u64;
        let g = px[1] as u64;
        let b = px[2] as u64;
        let l = (r * 2126 + g * 7152 + b * 722) / 10_000;
        if !(12..=245).contains(&l) {
            continue;
        }
        sum_r += r;
        sum_g += g;
        sum_b += b;
        total += 1;
    }
    if total == 0 {
        return Ok(json!({
            "pixels": 0, "meanR": 0, "meanG": 0, "meanB": 0,
            "rGain": 1.0, "gGain": 1.0, "bGain": 1.0,
            "warmth": 0.0, "tint": 0.0
        }));
    }
    let mr = sum_r as f64 / total as f64;
    let mg = sum_g as f64 / total as f64;
    let mb = sum_b as f64 / total as f64;
    let avg = ((mr + mg + mb) / 3.0).max(1.0);
    let rg = (avg / mr.max(1.0)).clamp(0.65, 1.5);
    let gg = (avg / mg.max(1.0)).clamp(0.65, 1.5);
    let bg = (avg / mb.max(1.0)).clamp(0.65, 1.5);
    let warmth = ((rg - bg) * 0.65).clamp(-1.0, 1.0);
    let tint = ((gg - (rg + bg) * 0.5) * 0.65).clamp(-1.0, 1.0);
    Ok(json!({
        "pixels": total,
        "meanR": mr.round() as u32,
        "meanG": mg.round() as u32,
        "meanB": mb.round() as u32,
        "rGain": round2(rg),
        "gGain": round2(gg),
        "bGain": round2(bg),
        "warmth": round2(warmth),
        "tint": round2(tint),
    }))
}

/// Bakes a DaVinci-style 3-way Lift / Gamma / Gain + S-Contrast + Saturation + Temp/Tint grade
/// into a 3D RGB LUT (`17^3` by default for instant scrubbing, or `33^3` for `.cube` export).
pub fn cdl_table(r: &Value) -> (usize, Vec<u8>) {
    let n = match r.get("size").and_then(Value::as_u64) {
        Some(33) => 33,
        _ => 17,
    };
    let lift = [
        num_arg(r, "liftR", 0.0).clamp(-0.5, 0.5),
        num_arg(r, "liftG", 0.0).clamp(-0.5, 0.5),
        num_arg(r, "liftB", 0.0).clamp(-0.5, 0.5),
    ];
    let gamma = [
        num_arg(r, "gammaR", 1.0).clamp(0.25, 4.0),
        num_arg(r, "gammaG", 1.0).clamp(0.25, 4.0),
        num_arg(r, "gammaB", 1.0).clamp(0.25, 4.0),
    ];
    let gain = [
        num_arg(r, "gainR", 1.0).clamp(0.25, 2.5),
        num_arg(r, "gainG", 1.0).clamp(0.25, 2.5),
        num_arg(r, "gainB", 1.0).clamp(0.25, 2.5),
    ];
    let contrast = num_arg(r, "contrast", 1.0).clamp(0.25, 2.5);
    let pivot = num_arg(r, "pivot", 0.5).clamp(0.15, 0.85);
    let sat = num_arg(r, "saturation", 1.0).clamp(0.0, 2.5);
    let warmth = num_arg(r, "warmth", 0.0).clamp(-1.0, 1.0);
    let tint = num_arg(r, "tint", 0.0).clamp(-1.0, 1.0);
    let wr = 1.0 + warmth * 0.22;
    let wb = 1.0 - warmth * 0.22;
    let wg = 1.0 + tint * 0.18;

    let bytes = build_lut(n, |fr, fg, fb| {
        let mut ch = [fr * wr, fg * wg, fb * wb];
        for i in 0..3 {
            // Lift/Gamma/Gain formula matching standard DaVinci color wheel behavior
            let lifted = (ch[i] * gain[i] + lift[i] * (1.0 - ch[i])).max(0.0);
            let inv_g = 1.0 / gamma[i];
            let gammed = if (inv_g - 1.0).abs() > 1e-6 {
                lifted.min(4.0).powf(inv_g)
            } else {
                lifted
            };
            ch[i] = (gammed - pivot) * contrast + pivot;
        }
        let y = 0.2126 * ch[0] + 0.7152 * ch[1] + 0.0722 * ch[2];
        [
            clamp01(y + (ch[0] - y) * sat),
            clamp01(y + (ch[1] - y) * sat),
            clamp01(y + (ch[2] - y) * sat),
        ]
    });
    (n, bytes)
}

/// Computes a 32×32 Cb/Cr chrominance density Vectorscope (0..=1000 per-mille) plus
/// average saturation and skin-tone line hit ratio from packed RGBA8 pixels.
pub fn vectorscope(rgba: &[u8]) -> Result<Value, String> {
    if rgba.is_empty() || !rgba.len().is_multiple_of(4) || rgba.len() > 4_194_304 {
        return Err("矢量示波器像素数据无效".into());
    }
    let mut bins = [0u32; 32 * 32];
    let mut total = 0u64;
    let mut sat_sum = 0.0f64;
    let mut skin_hits = 0u64;
    for px in rgba.as_chunks::<4>().0 {
        if px[3] == 0 {
            continue;
        }
        let r = px[0] as f64 / 255.0;
        let g = px[1] as f64 / 255.0;
        let b = px[2] as f64 / 255.0;
        // BT.709 Cb/Cr in [-0.5, 0.5]
        let cb = (-0.114572 * r - 0.385428 * g + 0.5 * b).clamp(-0.5, 0.5);
        let cr = (0.5 * r - 0.454153 * g - 0.045847 * b).clamp(-0.5, 0.5);
        let x = (((cb + 0.5) * 31.999) as usize).min(31);
        let y = (((0.5 - cr) * 31.999) as usize).min(31);
        bins[y * 32 + x] += 1;
        let sat = (cb * cb + cr * cr).sqrt() * 2.0;
        sat_sum += sat;
        // Skin-tone axis sits near angle atan2(cr, cb) ≈ 123° (2.147 rad) when sat > 0.08
        if sat > 0.08 {
            let ang = cr.atan2(cb);
            if (ang - 2.147).abs() < 0.28 {
                skin_hits += 1;
            }
        }
        total += 1;
    }
    if total == 0 {
        return Ok(json!({
            "size": 32, "pixels": 0, "avgSat": 0, "skinRatio": 0, "grid": vec![0u32; 1024]
        }));
    }
    let max_bin = bins.iter().copied().max().unwrap_or(1).max(1);
    let grid: Vec<u32> = bins
        .iter()
        .map(|&v| {
            if v == 0 {
                0
            } else {
                // Soft log boost so subtle chrominance clusters stay visible on the scope
                (((v as f64).ln_1p() / (max_bin as f64).ln_1p()) * 1000.0).round() as u32
            }
        })
        .collect();
    Ok(json!({
        "size": 32,
        "pixels": total,
        "avgSat": ((sat_sum / total as f64) * 1000.0).round() as u32,
        "skinRatio": ((skin_hits * 1000) / total) as u32,
        "grid": grid,
    }))
}

/// Dispatches shared `film.*` JSON ops for both `/api/rules` and browser WASM.
pub fn dispatch(op: &str, r: &Value) -> Result<Value, String> {
    match op {
        "film.looks" => Ok(json!(look_names())),
        "film.lookTable" => {
            let name = r.get("look").and_then(Value::as_str).unwrap_or("原始色彩");
            let (n, bytes) = look_table(name);
            Ok(json!({ "n": n, "bytesB64": encode_base64(&bytes) }))
        }
        "film.basicTable" => {
            let (n, bytes) = basic_table(
                num_arg(r, "exposure", 0.0),
                num_arg(r, "brightness", 0.0),
                num_arg(r, "contrast", 0.0),
                num_arg(r, "saturation", 1.0),
                num_arg(r, "warmth", 0.0),
                r.get("tone").and_then(Value::as_str).unwrap_or("原色"),
                num_arg(r, "mix", 1.0),
            );
            Ok(json!({ "n": n, "bytesB64": encode_base64(&bytes) }))
        }
        "film.parseCube" => {
            let text = r.get("text").and_then(Value::as_str).ok_or("缺少色表文本")?;
            Ok(json!(parse_cube(text)?))
        }
        "film.pack" => {
            let n = r.get("n").and_then(Value::as_u64).ok_or("缺少色表阶数")? as usize;
            if !(2..=65).contains(&n) {
                return Err("色表阶数需在 2 到 65 之间".into());
            }
            let b64 = r.get("dataB64").and_then(Value::as_str).ok_or("缺少色表数据")?;
            let raw = decode_base64(b64)?;
            let expected = 3 * n * n * n;
            let data: Vec<f32> = if raw.len() == expected {
                raw.into_iter().map(|v| v as f32 / 255.0).collect()
            } else if raw.len() == expected * 4 {
                raw.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|c| f32::from_le_bytes(*c))
                    .collect()
            } else {
                return Err("色表数据长度不匹配".into());
            };
            let lo = triple_arg(r, "lo", [0.0, 0.0, 0.0]);
            let hi = triple_arg(r, "hi", [1.0, 1.0, 1.0]);
            Ok(json!(pack_lut(n, &data, lo, hi)?))
        }
        "film.unpack" => {
            let raw = r.get("raw").and_then(Value::as_str).ok_or("缺少色表字符串")?;
            let (n, bytes) = unpack_lut(raw).ok_or("色表格式无效")?;
            Ok(json!({ "n": n, "bytesB64": encode_base64(&bytes) }))
        }
        "film.exportCube" => {
            let (title, n, bytes) = if let Some(raw) = r.get("raw").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                let (n, bytes) = unpack_lut(raw).ok_or("自定义色表数据无效")?;
                (r.get("title").and_then(Value::as_str).unwrap_or("自定义色表").to_string(), n, bytes)
            } else if let Some(look) = r.get("look").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                let (n, bytes) = look_table(look);
                let title = r.get("title").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or(look).to_string();
                (title, n, bytes)
            } else {
                let (n, bytes) = basic_table(
                    num_arg(r, "exposure", 0.0),
                    num_arg(r, "brightness", 0.0),
                    num_arg(r, "contrast", 0.0),
                    num_arg(r, "saturation", 1.0),
                    num_arg(r, "warmth", 0.0),
                    r.get("tone").and_then(Value::as_str).unwrap_or("原色"),
                    num_arg(r, "mix", 1.0),
                );
                (r.get("title").and_then(Value::as_str).unwrap_or("基础调色").to_string(), n, bytes)
            };
            let text = format_cube(&title, n, &bytes)?;
            let safe_name: String = title
                .chars()
                .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
                .collect();
            let filename = format!("{}.cube", if safe_name.trim().is_empty() { "moworkshop-lut" } else { safe_name.trim() });
            Ok(json!({ "title": title, "filename": filename, "n": n, "text": text }))
        }
        "film.histogram" => {
            let b64 = r.get("rgbaB64").and_then(Value::as_str).ok_or("缺少像素数据")?;
            let bytes = decode_base64(b64)?;
            histogram(&bytes)
        }
        "film.autoWhiteBalance" => {
            let b64 = r.get("rgbaB64").and_then(Value::as_str).ok_or("缺少像素数据")?;
            let bytes = decode_base64(b64)?;
            auto_white_balance(&bytes)
        }
        "film.cdlTable" => {
            let (n, bytes) = cdl_table(r);
            let b64 = encode_base64(&bytes);
            Ok(json!({ "n": n, "bytesB64": b64, "raw": format!("{n}:{b64}") }))
        }
        "film.vectorscope" => {
            let b64 = r.get("rgbaB64").and_then(Value::as_str).ok_or("缺少像素数据")?;
            let bytes = decode_base64(b64)?;
            vectorscope(&bytes)
        }
        _ => Err("不支持的调色规则操作".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_preserve_legacy_indices_and_add_new_presets() {
        let names = look_names();
        assert_eq!(names.len(), 28);
        assert_eq!(names[0], "原始色彩");
        assert_eq!(names[7], "青橙电影");
        assert_eq!(names[17], "梦境柔光");
        assert_eq!(names[18], "克苏鲁幽绿");
        assert_eq!(names[27], "胶片高感");
        // Identity look maps corners accurately
        let (n, id) = look_table("原始色彩");
        assert_eq!(n, 17);
        assert_eq!(id.len(), 17 * 17 * 17 * 3);
        assert_eq!(&id[0..3], &[0, 0, 0]);
        assert_eq!(&id[id.len() - 3..], &[255, 255, 255]);
        // New look produces non-identity tinted output
        let (_, cthulhu) = look_table("克苏鲁幽绿");
        assert_ne!(cthulhu, id);
        let mid = ((8 * 17 + 8) * 17 + 8) * 3;
        assert!(cthulhu[mid + 1] > cthulhu[mid], "克苏鲁幽绿中间灰应偏绿");
    }

    #[test]
    fn cube_roundtrip_and_validation() {
        let mut lines = vec![
            "TITLE \"Test Identity\"".to_string(),
            "# comment".to_string(),
            "LUT_3D_SIZE 2".to_string(),
            "DOMAIN_MIN 0 0 0".to_string(),
            "DOMAIN_MAX 1 1 1".to_string(),
        ];
        for b in [0, 1] {
            for g in [0, 1] {
                for r in [0, 1] {
                    lines.push(format!("{r} {g} {b}"));
                }
            }
        }
        let packed = parse_cube(&lines.join("\n")).unwrap();
        let (n, bytes) = unpack_lut(&packed).unwrap();
        assert_eq!(n, 2);
        assert_eq!(bytes, vec![0, 0, 0, 255, 0, 0, 0, 255, 0, 255, 255, 0, 0, 0, 255, 255, 0, 255, 0, 255, 255, 255, 255, 255]);
        assert!(parse_cube("LUT_3D_SIZE 1\n0 0 0\n").is_err());
        assert!(parse_cube("LUT_3D_SIZE 2\n0 0 0\n").is_err());
    }

    #[test]
    fn basic_lut_and_dispatch_work() {
        let (n, neutral) = basic_table(0.0, 0.0, 0.0, 1.0, 0.0, "原色", 1.0);
        assert_eq!(n, 33);
        assert_eq!(neutral.len(), 33 * 33 * 33 * 3);
        let (_, sepia) = basic_table(0.0, 0.0, 0.0, 1.0, 0.0, "棕褐", 1.0);
        assert_ne!(neutral, sepia);
        let out = dispatch("film.lookTable", &json!({ "look": "青橙电影" })).unwrap();
        assert_eq!(out["n"], 17);
        assert!(!out["bytesB64"].as_str().unwrap().is_empty());
        let packed = dispatch("film.pack", &json!({
            "n": 2,
            "dataB64": encode_base64(&[0, 0, 0, 255, 0, 0, 0, 255, 0, 255, 255, 0, 0, 0, 255, 255, 0, 255, 0, 255, 255, 255, 255, 255])
        })).unwrap();
        assert!(unpack_lut(packed.as_str().unwrap()).is_some());
    }

    #[test]
    fn export_cube_roundtrips_with_parse_cube() {
        let exported = dispatch("film.exportCube", &json!({ "look": "克苏鲁幽绿" })).unwrap();
        assert_eq!(exported["n"], 17);
        assert_eq!(exported["filename"], "克苏鲁幽绿.cube");
        let text = exported["text"].as_str().unwrap();
        assert!(text.starts_with("TITLE \"克苏鲁幽绿\"\nLUT_3D_SIZE 17\n"));
        let repacked = parse_cube(text).unwrap();
        let (n, parsed_bytes) = unpack_lut(&repacked).unwrap();
        let (orig_n, orig_bytes) = look_table("克苏鲁幽绿");
        assert_eq!(n, orig_n);
        assert_eq!(parsed_bytes, orig_bytes);
        // Basic grade export works and sanitizes path chars
        let basic = dispatch("film.exportCube", &json!({ "title": "a/b:c", "exposure": 0.4, "warmth": 0.2, "tone": "原色" })).unwrap();
        assert_eq!(basic["filename"], "a_b_c.cube");
        assert_eq!(basic["n"], 33);
        assert!(format_cube("bad", 2, &[0, 0]).is_err());
    }

    #[test]
    fn histogram_computes_rgb_luma_and_auto_levels() {
        // 4 pixels: pure shadow (0), mid red, bright cyan, transparent ignored
        let px = [
            0, 0, 0, 255,
            200, 40, 40, 255,
            100, 220, 255, 255,
            255, 255, 255, 0,
        ];
        let h = dispatch("film.histogram", &json!({ "rgbaB64": encode_base64(&px) })).unwrap();
        assert_eq!(h["pixels"], 3);
        assert_eq!(h["r"].as_array().unwrap().len(), 64);
        assert_eq!(h["g"].as_array().unwrap().len(), 64);
        assert_eq!(h["b"].as_array().unwrap().len(), 64);
        assert_eq!(h["luma"].as_array().unwrap().len(), 64);
        assert_eq!(h["shadowClip"], 333);
        assert_eq!(h["highlightClip"], 0);
        let auto_b = h["autoBlack"].as_f64().unwrap();
        let auto_w = h["autoWhite"].as_f64().unwrap();
        assert!(auto_w > auto_b);
        assert!(histogram(&[1, 2, 3]).is_err());
    }

    #[test]
    fn auto_white_balance_cdl_and_vectorscope_work() {
        // Warm orange-cast midtone image -> negative warmth correction lowers red / lifts blue
        let px = [200, 140, 80, 255, 190, 130, 70, 255, 0, 0, 0, 255, 255, 255, 255, 0];
        let wb = dispatch("film.autoWhiteBalance", &json!({ "rgbaB64": encode_base64(&px) })).unwrap();
        assert_eq!(wb["pixels"], 2);
        assert!(wb["rGain"].as_f64().unwrap() < 1.0);
        assert!(wb["bGain"].as_f64().unwrap() > 1.0);
        assert!(wb["warmth"].as_f64().unwrap() < 0.0);

        // CDL 3-way table identity preserves corners and packs cleanly
        let id = dispatch("film.cdlTable", &json!({})).unwrap();
        assert_eq!(id["n"], 17);
        let raw = id["raw"].as_str().unwrap();
        let (n, bytes) = unpack_lut(raw).unwrap();
        assert_eq!(n, 17);
        assert_eq!(&bytes[0..3], &[0, 0, 0]);
        assert_eq!(&bytes[bytes.len() - 3..], &[255, 255, 255]);

        // Warm gain shifts neutral grey towards warm red
        let warm = dispatch("film.cdlTable", &json!({ "gainR": 1.3, "gainB": 0.7, "size": 33 })).unwrap();
        assert_eq!(warm["n"], 33);
        let (_, wb_bytes) = unpack_lut(warm["raw"].as_str().unwrap()).unwrap();
        let mid = ((16 * 33 + 16) * 33 + 16) * 3;
        assert!(wb_bytes[mid] > wb_bytes[mid + 2]);

        // Vectorscope returns 32×32 grid and detects chrominance saturation
        let vs = dispatch("film.vectorscope", &json!({ "rgbaB64": encode_base64(&px) })).unwrap();
        assert_eq!(vs["size"], 32);
        assert_eq!(vs["pixels"], 3);
        assert_eq!(vs["grid"].as_array().unwrap().len(), 1024);
        assert!(vs["avgSat"].as_u64().unwrap() > 0);
        assert!(vectorscope(&[1, 2]).is_err());
    }
}
