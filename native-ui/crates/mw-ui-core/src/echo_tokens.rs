//! 三套皮肤 token 构建（v3）：直接消费 `gen_assets::tokens::TOKEN_TABLE`（由
//! `frontend/skins/{echo,macos,studio}/tokens.css` 自动同步），把 CSS 变量（hex / rgba /
//! color-mix / var）解析成 `Tokens`，保证原生端配色与 Web 真值同源，不再手抄旧色值。
//!
//! - echo：回声工坊原版视觉（浅灰容器、白底输入、#158CBA 主色、小圆角、纯平）。
//! - macos：Sequoia / AppKit v3（#ececee 画布、白色内容面板、#006ee6 系统蓝、绿开关、圆角分段）。
//! - studio：Adobe Spectrum 2 v3（亮 #3b63fb / 暗同色、深石墨图标轨、极紧凑 38px 顶栏、2px 圆角）。

use crate::gen_assets::tokens::scheme_tokens;
use crate::tokens::{alpha, hex, hex_a, mix, Scheme, Shadow, Skin, Tokens};
use egui::Color32;
use std::collections::HashMap;

fn table(skin: &str, scheme: &str) -> HashMap<&'static str, &'static str> {
    scheme_tokens(skin, scheme).into_iter().collect()
}

/// 按顶层分隔符切分（忽略括号内部）。
fn split_top(s: &str, sep: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            c if c == sep && depth == 0 => {
                out.push(&s[start..i]);
                start = i + ch.len_utf8();
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

fn parse_hex_str(s: &str) -> Option<Color32> {
    let h = s.trim().trim_start_matches('#');
    let bytes = |c: u8| -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    };
    let b = h.as_bytes();
    match b.len() {
        3 | 4 => {
            let r = bytes(b[0])? * 17;
            let g = bytes(b[1])? * 17;
            let bl = bytes(b[2])? * 17;
            let a = if b.len() == 4 { bytes(b[3])? * 17 } else { 255 };
            Some(Color32::from_rgba_unmultiplied(r, g, bl, a))
        }
        6 | 8 => {
            let pair = |i: usize| -> Option<u8> { Some(bytes(b[i])? * 16 + bytes(b[i + 1])?) };
            let r = pair(0)?;
            let g = pair(2)?;
            let bl = pair(4)?;
            let a = if b.len() == 8 { pair(6)? } else { 255 };
            Some(Color32::from_rgba_unmultiplied(r, g, bl, a))
        }
        _ => None,
    }
}

fn parse_rgb_str(s: &str) -> Option<Color32> {
    let open = s.find('(')?;
    let close = s.rfind(')')?;
    let inner = &s[open + 1..close];
    let parts: Vec<&str> = inner
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() < 3 {
        return None;
    }
    let ch = |p: &str| -> Option<u8> {
        let p = p.trim();
        if let Some(pct) = p.strip_suffix('%') {
            let v: f32 = pct.parse().ok()?;
            return Some((v / 100.0 * 255.0).round().clamp(0.0, 255.0) as u8);
        }
        let v: f32 = p.parse().ok()?;
        Some(v.round().clamp(0.0, 255.0) as u8)
    };
    let r = ch(parts[0])?;
    let g = ch(parts[1])?;
    let b = ch(parts[2])?;
    let a = if parts.len() >= 4 {
        let p = parts[3].trim();
        if let Some(pct) = p.strip_suffix('%') {
            let v: f32 = pct.parse().ok()?;
            (v / 100.0 * 255.0).round().clamp(0.0, 255.0) as u8
        } else {
            let v: f32 = p.parse().ok()?;
            (v * 255.0).round().clamp(0.0, 255.0) as u8
        }
    } else {
        255
    };
    Some(Color32::from_rgba_unmultiplied(r, g, b, a))
}

fn mix_weighted(c1: Color32, w1: f32, c2: Color32, w2: f32) -> Color32 {
    let a1 = (c1.a() as f32 / 255.0) * w1;
    let a2 = (c2.a() as f32 / 255.0) * w2;
    let a = a1 + a2;
    if a <= 0.0001 {
        return Color32::TRANSPARENT;
    }
    let ch = |x: u8, y: u8| -> u8 { (((x as f32 * a1) + (y as f32 * a2)) / a).round().clamp(0.0, 255.0) as u8 };
    Color32::from_rgba_unmultiplied(
        ch(c1.r(), c2.r()),
        ch(c1.g(), c2.g()),
        ch(c1.b(), c2.b()),
        (a * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// 解析一个 CSS 颜色表达式（支持 var() / color-mix(in srgb, ...) / hex / rgb() / rgba() / transparent）。
fn parse_color(map: &HashMap<&'static str, &'static str>, expr: &str, depth: u8) -> Option<Color32> {
    if depth > 10 {
        return None;
    }
    let s = expr.trim().trim_end_matches(',').trim();
    if s.is_empty() || s == "none" {
        return None;
    }
    if s == "transparent" {
        return Some(Color32::TRANSPARENT);
    }
    if s == "white" || s == "#fff" {
        return Some(hex(0xffffff));
    }
    if s == "black" {
        return Some(hex(0x000000));
    }
    if let Some(rest) = s.strip_prefix("var(") {
        let inner = rest.strip_suffix(')').unwrap_or(rest);
        let parts = split_top(inner, ',');
        let name = parts[0].trim();
        if let Some(v) = map.get(name) {
            if let Some(c) = parse_color(map, v, depth + 1) {
                return Some(c);
            }
        }
        if let Some(fb) = parts.get(1) {
            return parse_color(map, fb, depth + 1);
        }
        return None;
    }
    if let Some(rest) = s.strip_prefix("color-mix(") {
        let inner = rest.strip_suffix(')').unwrap_or(rest);
        let parts = split_top(inner, ',');
        // parts[0] = "in srgb"；parts[1] / parts[2] = 两个颜色 + 可选百分比
        if parts.len() >= 3 {
            let parse_side = |side: &str| -> (Option<Color32>, Option<f32>) {
                let side = side.trim();
                let (expr_part, pct) = {
                    if let Some(stripped) = side.strip_suffix('%') {
                        // 从后往前找最后一个顶层空白，分离颜色与百分比
                        let mut depth = 0i32;
                        let mut cut = None;
                        let bytes = stripped.as_bytes();
                        for i in (0..bytes.len()).rev() {
                            match bytes[i] {
                                b')' => depth += 1,
                                b'(' => depth -= 1,
                                b' ' | b'\t' | b'\n' if depth == 0 => {
                                    cut = Some(i);
                                    break;
                                }
                                _ => {}
                            }
                        }
                        match cut {
                            Some(i) => (&side[..i], stripped[i..].trim().parse::<f32>().ok()),
                            None => (side, None),
                        }
                    } else {
                        (side, None)
                    }
                };
                (parse_color(map, expr_part, depth + 1), pct)
            };
            let (c1, p1) = parse_side(parts[1]);
            let (c2, p2) = parse_side(parts[2]);
            let c1 = c1?;
            let c2 = c2?;
            let (w1, w2) = match (p1, p2) {
                (Some(a), Some(b)) => (a, b),
                (Some(a), None) => (a, 100.0 - a),
                (None, Some(b)) => (100.0 - b, b),
                (None, None) => (50.0, 50.0),
            };
            let sum = (w1 + w2).max(0.0001);
            return Some(mix_weighted(c1, w1 / sum, c2, w2 / sum));
        }
        return None;
    }
    if s.starts_with('#') {
        return parse_hex_str(s);
    }
    if s.starts_with("rgb(") || s.starts_with("rgba(") {
        return parse_rgb_str(s);
    }
    if s.starts_with("linear-gradient(") || s.starts_with("radial-gradient(") {
        return first_color_in(map, s);
    }
    None
}

/// 从渐变字符串里取第一个颜色（用于 --mac-btn-bg / --mac-primary-grad）。
fn first_color_in(map: &HashMap<&'static str, &'static str>, s: &str) -> Option<Color32> {
    if let Some(i) = s.find('#') {
        let tail = &s[i..];
        let end = tail
            .char_indices()
            .take_while(|(idx, c)| *idx == 0 || c.is_ascii_hexdigit())
            .last()
            .map(|(i, c)| i + c.len_utf8())
            .unwrap_or(tail.len());
        if let Some(c) = parse_hex_str(&tail[..end]) {
            return Some(c);
        }
    }
    for pat in ["rgba(", "rgb("] {
        if let Some(i) = s.find(pat) {
            let tail = &s[i..];
            if let Some(close) = tail.find(')') {
                if let Some(c) = parse_color(map, &tail[..=close], 0) {
                    return Some(c);
                }
            }
        }
    }
    None
}

fn color_of(map: &HashMap<&'static str, &'static str>, key: &str) -> Option<Color32> {
    let v = map.get(key)?;
    parse_color(map, v, 0)
}

fn px(map: &HashMap<&'static str, &'static str>, key: &str, def: f32) -> f32 {
    map.get(key)
        .and_then(|v| v.trim().trim_end_matches("px").trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(def)
}

fn num(map: &HashMap<&'static str, &'static str>, key: &str, def: f32) -> f32 {
    map.get(key)
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(def)
}

fn ms_to_s(map: &HashMap<&'static str, &'static str>, key: &str, def: f32) -> f32 {
    match map.get(key) {
        Some(v) => {
            let s = v.trim();
            if let Some(ms) = s.strip_suffix("ms") {
                ms.trim().parse::<f32>().map(|x| x / 1000.0).unwrap_or(def)
            } else if let Some(sec) = s.strip_suffix('s') {
                sec.trim().parse::<f32>().unwrap_or(def)
            } else {
                def
            }
        }
        None => def,
    }
}

fn shadow_of(map: &HashMap<&'static str, &'static str>, key: &str) -> Shadow {
    let Some(v) = map.get(key) else { return Shadow::NONE };
    let s = v.trim();
    if s == "none" || s.is_empty() {
        return Shadow::NONE;
    }
    let color_pos = {
        let p1 = s.find("rgba(");
        let p2 = s.find("rgb(");
        let p3 = s.find('#');
        [p1, p2, p3].into_iter().flatten().min()
    };
    let Some(cpos) = color_pos else { return Shadow::NONE };
    let pre = &s[..cpos];
    let vals: Vec<f32> = pre
        .split_whitespace()
        .filter_map(|p| p.trim_end_matches("px").parse::<f32>().ok())
        .collect();
    let dx = vals.first().copied().unwrap_or(0.0);
    let dy = vals.get(1).copied().unwrap_or(0.0);
    let blur = vals.get(2).copied().unwrap_or(0.0);
    let color = parse_color(map, &s[cpos..], 0).unwrap_or(Color32::TRANSPARENT);
    Shadow { dx, dy, blur, color }
}

fn build_from_table(skin_name: &str, scheme_name: &str) -> Tokens {
    let map = table(skin_name, scheme_name);
    let dark = scheme_name == "dark";
    let skin = match skin_name {
        "macos" => Skin::Macos,
        "studio" => Skin::Studio,
        _ => Skin::Echo,
    };
    let is_echo = skin.is_echo();
    let is_macos = skin.is_macos();
    let is_studio = skin.is_studio();

    let c = |key: &str| color_of(&map, key);
    let cf = |key: &str, fb: Color32| c(key).unwrap_or(fb);

    // ---------- 表面 ----------
    let bg_app = cf("--bg-app", hex(0xf0f0f0));
    let bg_surface = cf("--bg-surface", bg_app);
    let bg_sunken = cf("--bg-sunken", bg_app);
    let bg_raised = cf("--bg-raised", hex(0xffffff));
    let bg_rail = cf("--bg-rail", hex(0x555555));
    let fg_rail = cf("--fg-rail", hex(0xf5f5f5));
    let fg_rail_active = cf("--fg-rail-active", hex(0xffffff));
    let rail_hover = cf("--rail-hover", hex_a(0xffffff, 0x24));
    let bg_inverse = cf("--bg-inverse", hex(0x333333));
    let fg_inverse = cf("--fg-inverse", hex(0xeeeeee));

    // ---------- 文字 ----------
    let fg1 = cf("--fg-1", hex(0x3b3b3b));
    let fg2 = cf("--fg-2", hex(0x555555));
    let fg3 = cf("--fg-3", hex(0x606060));
    let fg_disabled = cf("--fg-disabled", hex(0x919191));
    let fg_on_accent = cf("--fg-on-accent", hex(0xffffff));

    // ---------- 强调 ----------
    let accent = cf("--accent", hex(0x158cba));
    let accent_hover = cf("--accent-hover", accent);
    let accent_press = cf("--accent-press", accent_hover);
    let accent_ink = cf("--accent-ink", accent_press);
    let accent_soft = cf("--accent-soft", mix(accent, bg_raised, 14.0));
    let accent_line = cf("--accent-line", alpha(accent, 42.0));
    let accent2 = cf("--accent-2", accent);

    // ---------- 状态 ----------
    let ok = cf("--ok", hex(0x1d7021));
    let ok_soft = cf("--ok-soft", mix(ok, bg_raised, 12.0));
    let ok_ink = cf("--ok-ink", ok);
    let warn = cf("--warn", hex(0xff851b));
    let warn_soft = cf("--warn-soft", mix(warn, bg_raised, 14.0));
    let warn_ink = cf("--warn-ink", hex(0x8f4700));
    let danger = cf("--danger", hex(0xff4136));
    let danger_soft = cf("--danger-soft", mix(danger, bg_raised, 10.0));
    let danger_ink = cf("--danger-ink", hex(0xc60000));
    let info = cf("--info", accent);
    let info_soft = cf("--info-soft", mix(info, bg_raised, 12.0));
    let info_ink = cf("--info-ink", accent_ink);

    // ---------- 线条 / 交互罩 ----------
    let line1 = cf("--line-1", hex(0xced4da));
    let line2 = cf("--line-2", hex(0xbfc6cd));
    let hover = cf("--hover", hex(0xe5e5e5));
    let press = cf("--press", hex(0xd8d8d8));
    let selected = cf("--selected", accent_soft);
    let focus = cf("--focus", alpha(accent, 45.0));
    let selection = cf("--selection", alpha(accent, 22.0));
    let scrim = cf("--scrim", hex_a(0x000000, 0x59));
    let highlight = cf("--highlight", hex_a(0xffffff, 31));
    let rail_active_bg = if is_echo { cf("--ec-rail-active-bg", hex(0x434343)) } else { rail_hover };

    // ---------- 声音 / 实心按钮 ----------
    let solid = if is_echo { cf("--ec-solid", accent) } else { accent };
    let solid_hover = if is_echo { cf("--ec-solid-hover", solid) } else { accent_hover };
    let solid_press = if is_echo { cf("--ec-solid-press", solid_hover) } else { accent_press };
    let danger_solid = if is_echo { cf("--ec-danger-solid", danger) } else { danger };
    let danger_solid_hover = if is_echo { cf("--ec-danger-solid-hover", mix(danger_solid, hex(0), 85.0)) } else { mix(danger_solid, hex(0x000000), 85.0) };
    let danger_solid_press = if is_echo { cf("--ec-danger-solid-press", mix(danger_solid_hover, hex(0), 85.0)) } else { mix(danger_solid_hover, hex(0x000000), 85.0) };

    // ---------- 按钮（按皮肤取原生质感槽）----------
    let (btn, btn_hover, btn_press, btn_edge, btn_edge_hover, btn_fg, outline) = if is_echo {
        (
            cf("--ec-btn", bg_sunken),
            cf("--ec-btn-hover", hover),
            cf("--ec-btn-press", press),
            cf("--ec-btn-edge", line1),
            cf("--ec-btn-edge-hover", fg3),
            cf("--ec-btn-fg", fg1),
            cf("--ec-outline", hex(0x919191)),
        )
    } else if is_macos {
        let bg0 = map
            .get("--mac-btn-bg")
            .and_then(|v| first_color_in(&map, v))
            .unwrap_or(if dark { hex(0x3a3a40) } else { hex(0xffffff) });
        (
            bg0,
            cf("--mac-btn-hover", bg_sunken),
            cf("--mac-btn-press", bg_sunken),
            cf("--mac-btn-border", line1),
            cf("--line-2", line2),
            fg1,
            line2,
        )
    } else {
        (
            cf("--pr-btn", bg_sunken),
            cf("--pr-btn-hover", hover),
            cf("--pr-btn-press", press),
            Color32::TRANSPARENT,
            cf("--pr-field-hover", line2),
            fg1,
            cf("--pr-field-hover", hex(0x8f8f8f)),
        )
    };

    // ---------- v3 原生槽 ----------
    let panel_head = if is_macos {
        cf("--mac-panel-head", bg_sunken)
    } else if is_studio {
        cf("--pr-panel-head", bg_sunken)
    } else {
        bg_sunken
    };
    let sidebar_bg = if is_macos {
        cf("--mac-sidebar-solid", bg_surface)
    } else if is_studio {
        cf("--pr-bar", bg_surface)
    } else {
        bg_surface
    };
    let field_bg = if is_macos {
        cf("--mac-field-bg", bg_raised)
    } else if is_studio {
        cf("--pr-field-bg", bg_raised)
    } else {
        cf("--ec-input-bg", bg_raised)
    };
    let field_border = if is_macos {
        cf("--mac-field-border", line1)
    } else if is_studio {
        cf("--pr-field-border", line2)
    } else {
        cf("--ec-border", line1)
    };
    let field_hover = if is_macos {
        mix(fg3, bg_app, 55.0)
    } else if is_studio {
        cf("--pr-field-hover", fg3)
    } else {
        cf("--ec-btn-edge-hover", fg3)
    };
    let switch_on = if is_macos { cf("--mac-switch-on", hex(0x34c759)) } else { accent };
    let switch_off = if is_macos {
        cf("--mac-switch-off", hex(0xdedee3))
    } else if is_studio {
        cf("--pr-btn-active-bg", bg_sunken)
    } else {
        line2
    };
    let knob = hex(0xffffff);
    let row_sel_bg = if is_macos {
        cf("--mac-row-sel-bg", accent_soft)
    } else if is_studio {
        accent_soft
    } else {
        selected
    };
    let row_sel_ink = if is_macos {
        cf("--mac-row-sel-ink", accent_ink)
    } else {
        accent_ink
    };
    let seg_bg = if is_macos {
        cf("--mac-seg-bg", hex_a(0x000000, 17))
    } else {
        bg_sunken
    };
    let seg_thumb = if is_macos {
        cf("--mac-seg-thumb", if dark { hex(0x48484f) } else { hex(0xffffff) })
    } else if is_studio {
        cf("--pr-btn-active-bg", bg_sunken)
    } else {
        solid
    };
    let seg_active_fg = if is_macos {
        cf("--mac-seg-active-fg", fg1)
    } else if is_studio {
        fg1
    } else {
        fg_on_accent
    };
    let monitor_bg = if is_macos {
        cf("--mac-monitor", hex(0x141417))
    } else if is_studio {
        cf("--pr-stage", hex(0x151515))
    } else {
        bg_inverse
    };
    let monitor_bar = if is_macos {
        cf("--mac-monitor-bar", hex(0x212125))
    } else if is_studio {
        cf("--pr-stagebar", hex(0x232323))
    } else {
        bg_inverse
    };
    let monitor_bar2 = if is_macos {
        cf("--mac-monitor-bar-2", hex(0x2b2b30))
    } else if is_studio {
        cf("--pr-stage-active", hex(0x3d3d44))
    } else {
        bg_rail
    };
    let monitor_fg = if is_macos {
        cf("--mac-monitor-fg", hex(0xececf0))
    } else if is_studio {
        cf("--pr-stage-ink", hex(0xececec))
    } else {
        fg_inverse
    };
    let monitor_muted = if is_macos {
        cf("--mac-monitor-muted", hex(0xb4b4bd))
    } else if is_studio {
        cf("--pr-stage-muted", hex(0xb4b4b4))
    } else {
        fg3
    };
    let monitor_blue = if is_macos {
        cf("--mac-monitor-blue", hex(0x6eb6ff))
    } else if is_studio {
        cf("--pr-stage-blue", hex(0x8eb9fc))
    } else {
        accent
    };
    let monitor_line = if is_macos {
        cf("--mac-monitor-line", hex_a(0xffffff, 26))
    } else if is_studio {
        cf("--pr-stage-line", hex_a(0xffffff, 28))
    } else {
        line1
    };
    let monitor_btn = if is_macos {
        cf("--mac-monitor-btn", hex_a(0xffffff, 20))
    } else if is_studio {
        cf("--pr-stage-btn", hex_a(0xffffff, 20))
    } else {
        rail_hover
    };
    let monitor_btn_hover = if is_macos {
        cf("--mac-monitor-btn-hover", hex_a(0xffffff, 38))
    } else if is_studio {
        cf("--pr-stage-btn-hover", hex_a(0xffffff, 41))
    } else {
        press
    };
    let rail_border = if is_studio { hex(0x101010) } else if is_macos { line1 } else { Color32::TRANSPARENT };
    let topbar_bg = if is_studio { cf("--pr-bar", bg_raised) } else { bg_raised };
    let status_bg = if is_studio { cf("--pr-status-bg", bg_sunken) } else { bg_raised };

    // ---------- 首页（echo 六角底纹纯白方正主卡；mac/studio 点阵画布 + 圆角白卡）----------
    let (home_bg, home_sheet, home_tile, home_tile_hover, home_fg) = if is_echo {
        (
            cf("--ec-home-bg", hex(0xf4f4f4)),
            cf("--ec-home-sheet", hex(0xffffff)),
            cf("--ec-home-tile", hex(0xe6e6e6)),
            cf("--ec-home-tile-hover", hex(0xdcdcdc)),
            cf("--ec-home-fg", hex(0x444444)),
        )
    } else {
        (bg_sunken, bg_surface, bg_sunken, accent_soft, fg1)
    };
    let grid_bg = if is_echo { cf("--ec-n-grid-bg", bg_sunken) } else { bg_sunken };

    // ---------- 分类色 ----------
    let kind = [
        cf("--kind-dialog", hex(0x729acc)),
        cf("--kind-narration", hex(0xa690e0)),
        cf("--kind-scene", hex(0xe60074)),
        cf("--kind-perf", hex(0xeda63b)),
        cf("--kind-logic", hex(0x51b858)),
        cf("--kind-music", hex(0x970097)),
        cf("--kind-sfx", hex(0x008080)),
        cf("--kind-bg", hex(0x29d698)),
        cf("--kind-fx", hex(0x2fbfde)),
        cf("--kind-title", hex(0xe2e264)),
        cf("--kind-dice", hex(0xf76fa4)),
        cf("--ec-label-tan", hex(0xbfbfbf)),
    ];

    let radius = [
        px(&map, "--r-1", 0.0),
        px(&map, "--r-2", 2.0),
        px(&map, "--r-3", 2.0),
        px(&map, "--r-4", 2.0),
        px(&map, "--r-5", 3.0),
    ];
    let fs = [
        px(&map, "--fs-1", 11.0),
        px(&map, "--fs-2", 12.0),
        px(&map, "--fs-3", 13.0),
        px(&map, "--fs-4", 14.0),
        px(&map, "--fs-5", 18.0),
        px(&map, "--fs-6", 24.0),
    ];
    let dur = [
        ms_to_s(&map, "--dur-fast", 0.07),
        ms_to_s(&map, "--dur", 0.12),
        ms_to_s(&map, "--dur-slow", 0.18),
    ];
    let shadows = [shadow_of(&map, "--shadow-1"), shadow_of(&map, "--shadow-2"), shadow_of(&map, "--shadow-3")];

    let tip_bg = if is_echo { cf("--ec-tip-bg", hex(0x444444)) } else { bg_inverse };
    let tip_fg = if is_echo { cf("--ec-tip-fg", hex(0xffffff)) } else { fg_inverse };

    Tokens {
        skin,
        dark,
        panel_head,
        sidebar_bg,
        field_bg,
        field_border,
        field_hover,
        switch_on,
        switch_off,
        knob,
        row_sel_bg,
        row_sel_ink,
        seg_bg,
        seg_thumb,
        seg_active_fg,
        monitor_bg,
        monitor_bar,
        monitor_bar2,
        monitor_fg,
        monitor_muted,
        monitor_blue,
        monitor_line,
        monitor_btn,
        monitor_btn_hover,
        rail_border,
        topbar_bg,
        status_bg,
        highlight,
        danger_banner_bg: hex(0xc5221f),
        danger_banner_hover: hex(0xb01e19),
        danger_banner_line: hex(0x8f1412),
        danger_banner_ink: hex(0xffffff),
        ok_banner_bg: hex(0x1e7e34),
        ok_banner_line: hex(0x145c26),

        bg_app,
        bg_surface,
        bg_sunken,
        bg_raised,
        bg_rail,
        fg_rail,
        fg_rail_active,
        rail_hover,
        rail_active_bg,
        bg_inverse,
        fg_inverse,
        home_bg,
        home_sheet,
        home_tile,
        home_tile_hover,
        home_fg,
        grid_bg,

        fg1,
        fg2,
        fg3,
        fg_disabled,
        fg_on_accent,

        accent,
        accent_hover,
        accent_press,
        accent_ink,
        accent_soft,
        accent_line,
        accent2,

        ok,
        ok_soft,
        ok_ink,
        warn,
        warn_soft,
        warn_ink,
        danger,
        danger_soft,
        danger_ink,
        info,
        info_soft,
        info_ink,

        solid,
        solid_hover,
        solid_press,
        danger_solid,
        danger_solid_hover,
        danger_solid_press,
        btn,
        btn_fg,
        btn_edge,
        btn_edge_hover,
        btn_hover,
        btn_press,
        outline,

        line1,
        line2,
        hover,
        press,
        selected,
        focus,
        selection,
        scrim,

        tip_bg,
        tip_fg,
        playhead: cf("--playhead", hex(0xff4136)),
        wave: cf("--wave", accent),

        kind,

        radius,
        space: [2.0, 4.0, 6.0, 8.0, 12.0, 16.0],
        fs,
        lh_tight: num(&map, "--lh-tight", 1.25),
        lh: num(&map, "--lh", 1.45),
        dur,
        shadows,

        top_h: px(&map, "--top-h", 40.0),
        rail_w: px(&map, "--rail-w", 50.0),
        status_h: px(&map, "--status-h", 24.0),
        bar_h: px(&map, "--bar-h", 32.0),
        bar_h_lg: px(&map, "--bar-h-lg", 40.0),
        ctl_h: px(&map, "--ctl-h", 26.0),
        ctl_h_sm: px(&map, "--ctl-h-sm", 23.0),
        ctl_h_lg: px(&map, "--ctl-h-lg", 30.0),
    }
}

/// echo 亮色（来源 frontend/skins/echo/tokens.css，v3 表驱动）。
pub fn echo_light() -> Tokens {
    build_from_table("echo", "light")
}

/// echo 暗色（来源 tokens.css `:root[data-theme="dark"]`）。
pub fn echo_dark() -> Tokens {
    build_from_table("echo", "dark")
}

/// macOS v3（AppKit / Sequoia）。
pub fn macos(scheme: Scheme) -> Tokens {
    build_from_table("macos", match scheme {
        Scheme::Light => "light",
        Scheme::Dark => "dark",
    })
}

/// 剪辑台 v3（Adobe Spectrum 2 / PR 骨架）。
pub fn studio(scheme: Scheme) -> Tokens {
    build_from_table("studio", match scheme {
        Scheme::Light => "light",
        Scheme::Dark => "dark",
    })
}

pub fn build_tokens(skin: Skin, scheme: Scheme) -> Tokens {
    match skin {
        Skin::Echo => match scheme {
            Scheme::Light => echo_light(),
            Scheme::Dark => echo_dark(),
        },
        Skin::Macos => macos(scheme),
        Skin::Studio => studio(scheme),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(r: u8, g: u8, b: u8) -> Color32 {
        Color32::from_rgb(r, g, b)
    }

    #[test]
    fn table_driven_v3_wiring_parses_macos_tokens() {
        let t = macos(Scheme::Light);
        assert_eq!(t.skin, Skin::Macos);
        assert!(!t.dark);
        assert_eq!((t.top_h, t.rail_w, t.status_h, t.ctl_h), (38.0, 50.0, 22.0, 25.0));
        assert_eq!(t.radius, [4.0, 6.0, 6.0, 8.0, 12.0]);
        // color-mix / rgba / var 解析
        assert_eq!(t.bg_app, rgb(0xec, 0xec, 0xee));
        assert_eq!(t.bg_raised, rgb(0xff, 0xff, 0xff));
        assert_eq!(t.accent, rgb(0x00, 0x6e, 0xe6));
        assert_eq!(t.accent2, rgb(0x00, 0x7a, 0xff));
        assert_eq!(t.fg1, rgb(0x1d, 0x1d, 0x1f));
        // line-1 = rgba(0,0,0,.08) → 有透明度但非全透明
        assert!(t.line1.a() > 0 && t.line1.a() < 255);
        // --bg-rail rgba(234,234,238,.86)
        assert_eq!(t.bg_rail, Color32::from_rgba_unmultiplied(0xea, 0xea, 0xee, 219));
        // AppKit 自有槽
        assert_eq!(t.switch_on, rgb(0x34, 0xc7, 0x59));
        assert_eq!(t.row_sel_bg, rgb(0xd6, 0xe6, 0xfa));
        assert_eq!(t.row_sel_ink, rgb(0x00, 0x54, 0xc4));
        assert_eq!(t.field_bg, rgb(0xff, 0xff, 0xff));
        assert_eq!(t.seg_thumb, rgb(0xff, 0xff, 0xff));
        assert_eq!(t.monitor_bg, rgb(0x14, 0x14, 0x17));
        assert_eq!(t.panel_head, rgb(0xf5, 0xf5, 0xf7));
        assert_eq!(t.sidebar_bg, rgb(0xef, 0xef, 0xf2));
        assert_eq!(t.home_bg, t.bg_sunken);
        assert_eq!(t.home_sheet, rgb(0xff, 0xff, 0xff));
        assert_eq!(t.home_tile_hover, t.accent_soft);
        // 暗色继承 / 覆盖
        let d = macos(Scheme::Dark);
        assert!(d.dark);
        assert_eq!(d.bg_app, rgb(0x1e, 0x1e, 0x21));
        assert_eq!(d.accent, rgb(0x0b, 0x6c, 0xf0));
        assert_eq!(d.accent_ink, rgb(0x6e, 0xb6, 0xff));
        assert_eq!(d.switch_on, rgb(0x30, 0xd1, 0x58));
    }

    #[test]
    fn table_driven_v3_wiring_parses_studio_tokens() {
        let t = studio(Scheme::Light);
        assert_eq!(t.skin, Skin::Studio);
        assert_eq!((t.top_h, t.rail_w, t.status_h, t.ctl_h), (38.0, 44.0, 22.0, 25.0));
        assert_eq!(t.radius, [2.0, 3.0, 4.0, 4.0, 6.0]);
        assert_eq!(t.bg_app, rgb(0xd4, 0xd4, 0xd4));
        assert_eq!(t.bg_surface, rgb(0xec, 0xec, 0xec));
        assert_eq!(t.bg_raised, rgb(0xf6, 0xf6, 0xf6));
        // 深石墨图标轨（亮暗主题统一）
        assert_eq!(t.bg_rail, rgb(0x1b, 0x1b, 0x1b));
        assert_eq!(t.fg_rail, rgb(0xa3, 0xa3, 0xa3));
        assert_eq!(t.fg_rail_active, rgb(0xff, 0xff, 0xff));
        assert_eq!(t.rail_active_bg, t.rail_hover);
        // Adobe Spectrum 2 蓝阶与状态色
        assert_eq!(t.accent, rgb(0x3b, 0x63, 0xfb));
        assert_eq!(t.accent_soft, rgb(0xe0, 0xe7, 0xfd));
        assert_eq!(t.ok, rgb(0x05, 0x83, 0x4e));
        assert_eq!(t.warn, rgb(0xc2, 0x4e, 0x00));
        assert_eq!(t.danger, rgb(0xd7, 0x32, 0x20));
        assert_eq!(t.line1, rgb(0xd5, 0xd5, 0xd5));
        // PR 槽位
        assert_eq!(t.topbar_bg, rgb(0xe2, 0xe2, 0xe2));
        assert_eq!(t.status_bg, rgb(0xdc, 0xdc, 0xdc));
        assert_eq!(t.panel_head, rgb(0xe4, 0xe4, 0xe4));
        assert_eq!(t.field_bg, rgb(0xff, 0xff, 0xff));
        assert_eq!(t.field_border, rgb(0xc2, 0xc2, 0xc2));
        assert_eq!(t.seg_thumb, rgb(0xd4, 0xd4, 0xd4));
        assert_eq!(t.monitor_bg, rgb(0x15, 0x15, 0x15));
        assert_eq!(t.monitor_bar, rgb(0x23, 0x23, 0x23));
        assert_eq!(t.monitor_fg, rgb(0xec, 0xec, 0xec));
        assert_eq!(t.monitor_blue, rgb(0x8e, 0xb9, 0xfc));
        assert_eq!(t.rail_border, rgb(0x10, 0x10, 0x10));
        assert_eq!(t.home_bg, t.bg_sunken);
        assert_eq!(t.home_sheet, t.bg_surface);
        assert_eq!(t.home_tile_hover, t.accent_soft);
        // 暗色覆盖
        let d = studio(Scheme::Dark);
        assert_eq!(d.bg_app, rgb(0x14, 0x14, 0x14));
        assert_eq!(d.bg_surface, rgb(0x23, 0x23, 0x23));
        assert_eq!(d.bg_rail, rgb(0x18, 0x18, 0x18));
        assert_eq!(d.accent, rgb(0x3b, 0x63, 0xfb));
        assert_eq!(d.accent_ink, rgb(0x8e, 0xb9, 0xfc));
        assert_eq!(d.panel_head, rgb(0x1f, 0x1f, 0x1f));
        assert_eq!(d.field_bg, rgb(0x19, 0x19, 0x19));
        assert_eq!(d.topbar_bg, rgb(0x1e, 0x1e, 0x1e));
        assert_eq!(d.status_bg, rgb(0x18, 0x18, 0x18));
        assert_eq!(d.monitor_bg, rgb(0x14, 0x14, 0x14));
    }

    #[test]
    fn color_mix_and_dark_inheritance() {
        let e = echo_light();
        assert_eq!(e.home_bg, rgb(0xf4, 0xf4, 0xf4));
        assert_eq!(e.accent_line, alpha(rgb(0x15, 0x8c, 0xba), 46.0));
        // ok_soft = color-mix(in srgb, var(--ok) 12%, var(--bg-raised))
        assert_eq!(e.ok_soft, mix(rgb(0x1d, 0x70, 0x21), rgb(0xff, 0xff, 0xff), 12.0));
        let d = echo_dark();
        assert_eq!(d.line2, rgb(0x73, 0x79, 0x80));
        // var / color-mix in dark (accent-soft 18% of accent over #262626)
        assert_eq!(d.accent_soft, mix(rgb(0x83, 0x52, 0xa4), rgb(0x26, 0x26, 0x26), 18.0));
        assert_eq!(d.home_bg, rgb(0x26, 0x26, 0x26));
        assert_eq!(d.bg_rail, rgb(0x25, 0x24, 0x26));
    }
}
