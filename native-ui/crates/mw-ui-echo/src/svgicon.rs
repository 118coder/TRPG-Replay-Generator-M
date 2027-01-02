//! 与 Web 前端同源的 SVG 线性图标：直接从 `frontend/index.html` 的 `<symbol id="i-*">`
//! 提取路径、填充与线宽（唯一真值生成物 `mw_ui_core::gen_assets::icons`，由 sync_from_web.py 生成），
//! 按原 viewBox 与线宽绘制。支持凹多边形与带孔路径（扫描线梯形剖分 NonZero 填充），不再用方块占位。

use mw_ui_core::gen_assets::icons::{SvgIconDef, ICONS};
use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke};

#[derive(Clone)]
struct SubPath {
    pts: Vec<(f32, f32)>,
    closed: bool,
}

struct Lexer<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Lexer<'a> {
    fn new(s: &'a str) -> Self {
        Self { b: s.as_bytes(), i: 0 }
    }
    fn skip(&mut self) {
        while self.i < self.b.len() && (self.b[self.i].is_ascii_whitespace() || self.b[self.i] == b',') {
            self.i += 1;
        }
    }
    fn peek_cmd(&mut self) -> Option<u8> {
        self.skip();
        if self.i >= self.b.len() {
            None
        } else {
            let c = self.b[self.i];
            if c.is_ascii_alphabetic() {
                Some(c)
            } else {
                None
            }
        }
    }
    fn take_cmd(&mut self) -> Option<u8> {
        let c = self.peek_cmd()?;
        self.i += 1;
        Some(c)
    }
    fn has_num(&mut self) -> bool {
        self.skip();
        if self.i >= self.b.len() {
            return false;
        }
        let c = self.b[self.i];
        c.is_ascii_digit() || c == b'-' || c == b'+' || c == b'.'
    }
    fn num(&mut self) -> f32 {
        self.skip();
        let start = self.i;
        if self.i < self.b.len() && (self.b[self.i] == b'-' || self.b[self.i] == b'+') {
            self.i += 1;
        }
        let mut seen_dot = false;
        while self.i < self.b.len() {
            let c = self.b[self.i];
            if c.is_ascii_digit() {
                self.i += 1;
            } else if c == b'.' && !seen_dot {
                seen_dot = true;
                self.i += 1;
            } else {
                break;
            }
        }
        if self.i < self.b.len() && (self.b[self.i] == b'e' || self.b[self.i] == b'E') {
            let save = self.i;
            self.i += 1;
            if self.i < self.b.len() && (self.b[self.i] == b'-' || self.b[self.i] == b'+') {
                self.i += 1;
            }
            if self.i < self.b.len() && self.b[self.i].is_ascii_digit() {
                while self.i < self.b.len() && self.b[self.i].is_ascii_digit() {
                    self.i += 1;
                }
            } else {
                self.i = save;
            }
        }
        std::str::from_utf8(&self.b[start..self.i]).ok().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0)
    }
    fn flag(&mut self) -> f32 {
        self.skip();
        if self.i < self.b.len() && (self.b[self.i] == b'0' || self.b[self.i] == b'1') {
            let v = (self.b[self.i] - b'0') as f32;
            self.i += 1;
            v
        } else {
            self.num()
        }
    }
}

fn arc_to(x0: f32, y0: f32, rx: f32, ry: f32, phi_deg: f32, large: bool, sweep: bool, x: f32, y: f32, out: &mut Vec<(f32, f32)>) {
    if (x - x0).abs() < 1e-6 && (y - y0).abs() < 1e-6 {
        return;
    }
    let mut rx = rx.abs();
    let mut ry = ry.abs();
    if rx < 1e-6 || ry < 1e-6 {
        out.push((x, y));
        return;
    }
    let phi = phi_deg.to_radians();
    let (cos_p, sin_p) = (phi.cos(), phi.sin());
    let dx = (x0 - x) / 2.0;
    let dy = (y0 - y) / 2.0;
    let x1p = cos_p * dx + sin_p * dy;
    let y1p = -sin_p * dx + cos_p * dy;
    let lam = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lam > 1.0 {
        let s = lam.sqrt();
        rx *= s;
        ry *= s;
    }
    let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let co = if den.abs() < 1e-12 { 0.0 } else { (num / den).max(0.0).sqrt() * if large == sweep { -1.0 } else { 1.0 } };
    let cxp = co * (rx * y1p) / ry;
    let cyp = -co * (ry * x1p) / rx;
    let cx = cos_p * cxp - sin_p * cyp + (x0 + x) / 2.0;
    let cy = sin_p * cxp + cos_p * cyp + (y0 + y) / 2.0;
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let len = (ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt();
        let a = (dot / len.max(1e-12)).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 { -a } else { a }
    };
    let th1 = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dth = angle((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry);
    if !sweep && dth > 0.0 {
        dth -= std::f32::consts::TAU;
    } else if sweep && dth < 0.0 {
        dth += std::f32::consts::TAU;
    }
    let steps = ((dth.abs() / 0.22).ceil() as usize).clamp(4, 48);
    for i in 1..=steps {
        let th = th1 + dth * (i as f32 / steps as f32);
        let px = rx * th.cos();
        let py = ry * th.sin();
        out.push((cos_p * px - sin_p * py + cx, sin_p * px + cos_p * py + cy));
    }
}

fn parse_subs(d: &str) -> Vec<SubPath> {
    let mut lex = Lexer::new(d);
    let mut subs = Vec::new();
    let mut cur: Vec<(f32, f32)> = Vec::new();
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let (mut cx, mut cy, mut qx, mut qy) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut cmd = 0u8;
    let mut last_cmd = 0u8;
    while lex.i < lex.b.len() {
        if let Some(c) = lex.peek_cmd() {
            lex.take_cmd();
            cmd = c;
        } else if cmd == 0 {
            break;
        } else if !lex.has_num() {
            lex.i += 1;
            continue;
        }
        let rel = cmd.is_ascii_lowercase();
        let u = cmd.to_ascii_uppercase();
        match u {
            b'M' => {
                let (nx, ny) = (lex.num(), lex.num());
                if !cur.is_empty() {
                    subs.push(SubPath { pts: std::mem::take(&mut cur), closed: false });
                }
                x = if rel { x + nx } else { nx };
                y = if rel { y + ny } else { ny };
                sx = x;
                sy = y;
                cur.push((x, y));
                cmd = if rel { b'l' } else { b'L' };
                last_cmd = b'M';
            }
            b'L' => {
                let (nx, ny) = (lex.num(), lex.num());
                x = if rel { x + nx } else { nx };
                y = if rel { y + ny } else { ny };
                cur.push((x, y));
                last_cmd = b'L';
            }
            b'H' => {
                let nx = lex.num();
                x = if rel { x + nx } else { nx };
                cur.push((x, y));
                last_cmd = b'H';
            }
            b'V' => {
                let ny = lex.num();
                y = if rel { y + ny } else { ny };
                cur.push((x, y));
                last_cmd = b'V';
            }
            b'C' => {
                let (a, b, c, dd, ex, ey) = (lex.num(), lex.num(), lex.num(), lex.num(), lex.num(), lex.num());
                let (x1, y1) = if rel { (x + a, y + b) } else { (a, b) };
                let (x2, y2) = if rel { (x + c, y + dd) } else { (c, dd) };
                let (x3, y3) = if rel { (x + ex, y + ey) } else { (ex, ey) };
                for k in 1..=12 {
                    let t = k as f32 / 12.0;
                    let mt = 1.0 - t;
                    let px = mt * mt * mt * x + 3.0 * mt * mt * t * x1 + 3.0 * mt * t * t * x2 + t * t * t * x3;
                    let py = mt * mt * mt * y + 3.0 * mt * mt * t * y1 + 3.0 * mt * t * t * y2 + t * t * t * y3;
                    cur.push((px, py));
                }
                cx = x2;
                cy = y2;
                x = x3;
                y = y3;
                last_cmd = b'C';
            }
            b'S' => {
                let (c, dd, ex, ey) = (lex.num(), lex.num(), lex.num(), lex.num());
                let (x1, y1) = if last_cmd == b'C' || last_cmd == b'S' { (2.0 * x - cx, 2.0 * y - cy) } else { (x, y) };
                let (x2, y2) = if rel { (x + c, y + dd) } else { (c, dd) };
                let (x3, y3) = if rel { (x + ex, y + ey) } else { (ex, ey) };
                for k in 1..=12 {
                    let t = k as f32 / 12.0;
                    let mt = 1.0 - t;
                    cur.push((
                        mt * mt * mt * x + 3.0 * mt * mt * t * x1 + 3.0 * mt * t * t * x2 + t * t * t * x3,
                        mt * mt * mt * y + 3.0 * mt * mt * t * y1 + 3.0 * mt * t * t * y2 + t * t * t * y3,
                    ));
                }
                cx = x2;
                cy = y2;
                x = x3;
                y = y3;
                last_cmd = b'S';
            }
            b'Q' => {
                let (a, b, ex, ey) = (lex.num(), lex.num(), lex.num(), lex.num());
                let (x1, y1) = if rel { (x + a, y + b) } else { (a, b) };
                let (x2, y2) = if rel { (x + ex, y + ey) } else { (ex, ey) };
                for k in 1..=10 {
                    let t = k as f32 / 10.0;
                    let mt = 1.0 - t;
                    cur.push((mt * mt * x + 2.0 * mt * t * x1 + t * t * x2, mt * mt * y + 2.0 * mt * t * y1 + t * t * y2));
                }
                qx = x1;
                qy = y1;
                x = x2;
                y = y2;
                last_cmd = b'Q';
            }
            b'T' => {
                let (ex, ey) = (lex.num(), lex.num());
                let (x1, y1) = if last_cmd == b'Q' || last_cmd == b'T' { (2.0 * x - qx, 2.0 * y - qy) } else { (x, y) };
                let (x2, y2) = if rel { (x + ex, y + ey) } else { (ex, ey) };
                for k in 1..=10 {
                    let t = k as f32 / 10.0;
                    let mt = 1.0 - t;
                    cur.push((mt * mt * x + 2.0 * mt * t * x1 + t * t * x2, mt * mt * y + 2.0 * mt * t * y1 + t * t * y2));
                }
                qx = x1;
                qy = y1;
                x = x2;
                y = y2;
                last_cmd = b'T';
            }
            b'A' => {
                let (rx, ry, rot) = (lex.num(), lex.num(), lex.num());
                let large = lex.flag() != 0.0;
                let sweep = lex.flag() != 0.0;
                let (x2, y2) = (lex.num(), lex.num());
                let (nx, ny) = if rel { (x + x2, y + y2) } else { (x2, y2) };
                arc_to(x, y, rx, ry, rot, large, sweep, nx, ny, &mut cur);
                x = nx;
                y = ny;
                last_cmd = b'A';
            }
            b'Z' => {
                if !cur.is_empty() {
                    cur.push((sx, sy));
                    subs.push(SubPath { pts: std::mem::take(&mut cur), closed: true });
                }
                x = sx;
                y = sy;
                cmd = 0;
                last_cmd = b'Z';
            }
            _ => break,
        }
    }
    if !cur.is_empty() {
        subs.push(SubPath { pts: cur, closed: false });
    }
    subs
}

fn map_subs(d: &str, rect: Rect, vb: f32) -> Vec<SubPath> {
    if d.trim().is_empty() {
        return Vec::new();
    }
    let s = rect.width().min(rect.height()) / vb.max(1.0);
    let o = rect.center() - egui::vec2(vb * 0.5 * s, vb * 0.5 * s);
    d.split(';')
        .filter(|part| !part.trim().is_empty())
        .flat_map(parse_subs)
        .map(|sub| SubPath {
            pts: sub.pts.into_iter().map(|(px, py)| (o.x + px * s, o.y + py * s)).collect(),
            closed: sub.closed,
        })
        .collect()
}

/// NonZero 规则扫描线梯形剖分填充（支持凹多边形与内孔）。
fn fill_nonzero(painter: &Painter, subs: &[SubPath], color: Color32) {
    let mut edges: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut ys: Vec<f32> = Vec::new();
    for sub in subs {
        let n = sub.pts.len();
        if n < 3 {
            continue;
        }
        let m = if sub.closed { n } else { n - 1 };
        for i in 0..m {
            let (x0, y0) = sub.pts[i];
            let (x1, y1) = sub.pts[(i + 1) % n];
            if (y1 - y0).abs() > 1e-4 && x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite() {
                edges.push((x0, y0, x1, y1));
                ys.push(y0);
                ys.push(y1);
            }
        }
    }
    if edges.is_empty() {
        return;
    }
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.03);
    if ys.len() < 2 {
        return;
    }
    let mut mesh = Mesh::default();
    for w in ys.windows(2) {
        let (ya, yb) = (w[0], w[1]);
        if yb - ya < 0.02 {
            continue;
        }
        let ym = (ya + yb) * 0.5;
        let mut act: Vec<(f32, f32, f32, i32)> = Vec::new();
        for &(x0, y0, x1, y1) in &edges {
            if (y0 <= ym && y1 > ym) || (y1 <= ym && y0 > ym) {
                let xa = x0 + (ya - y0) / (y1 - y0) * (x1 - x0);
                let xb = x0 + (yb - y0) / (y1 - y0) * (x1 - x0);
                act.push(((xa + xb) * 0.5, xa, xb, if y1 > y0 { 1 } else { -1 }));
            }
        }
        act.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut wind = 0i32;
        for i in 0..act.len().saturating_sub(1) {
            wind += act[i].3;
            if wind != 0 {
                let (la, lb) = (act[i].1, act[i].2);
                let (ra, rb) = (act[i + 1].1, act[i + 1].2);
                if (ra - la).abs() > 0.01 || (rb - lb).abs() > 0.01 {
                    let base = mesh.vertices.len() as u32;
                    mesh.colored_vertex(Pos2::new(la, ya), color);
                    mesh.colored_vertex(Pos2::new(ra, ya), color);
                    mesh.colored_vertex(Pos2::new(rb, yb), color);
                    mesh.colored_vertex(Pos2::new(lb, yb), color);
                    mesh.add_triangle(base, base + 1, base + 2);
                    mesh.add_triangle(base, base + 2, base + 3);
                }
            }
        }
    }
    if !mesh.indices.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

fn draw_stroke_subs(painter: &Painter, subs: &[SubPath], color: Color32, width: f32) {
    let st = Stroke::new(width.max(0.6), color);
    for sub in subs {
        if sub.pts.len() < 2 {
            continue;
        }
        painter.add(Shape::line(sub.pts.iter().map(|&(x, y)| Pos2::new(x, y)).collect::<Vec<_>>(), st));
    }
}

/// 绘制 path 字符串（`;` 分隔独立子路径，不会互相连线）。`vb` 为 viewBox 边长。
pub fn draw_path_vb(painter: &Painter, rect: Rect, d: &str, color: Color32, stroke_w: f32, fill: bool, vb: f32) {
    let subs = map_subs(d, rect, vb);
    if fill {
        fill_nonzero(painter, &subs, color);
    } else {
        draw_stroke_subs(painter, &subs, color, stroke_w * (rect.width().min(rect.height()) / vb.max(1.0)));
    }
}

pub fn draw_path(painter: &Painter, rect: Rect, d: &str, color: Color32, stroke_w: f32, fill: bool) {
    draw_path_vb(painter, rect, d, color, stroke_w, fill, 24.0);
}

/// 旧版硬编码兼容图标 → Web symbol 名映射。
fn alias(name: &str) -> &str {
    match name {
        "new" => "note",
        "cards" => "layers",
        "script" => "book-open-text",
        "lineup" => "film",
        "map" => "list-tree",
        "appearance" => "sliders-horizontal",
        "log" => "note",
        "focus" => "crosshair",
        "restore" => "refresh",
        "walk" => "arrow-right",
        "say" => "bubble",
        "interact" => "arrow-right",
        "attack" => "wand",
        "ally" => "circle-check",
        "enemy" => "warning",
        "skill" => "sparkle",
        "spark" => "sparkle",
        other => other,
    }
}

fn find_icon(name: &str) -> Option<&'static SvgIconDef> {
    let a = alias(name);
    ICONS.iter().find(|i| i.name == name).or_else(|| ICONS.iter().find(|i| i.name == a))
}

/// 兼容旧接口：返回 (描边或填充路径, 是否填充)。
pub fn path_of(name: &str) -> Option<(&'static str, bool)> {
    find_icon(name).map(|ic| {
        if !ic.stroke_d.is_empty() {
            (ic.stroke_d, false)
        } else {
            (ic.fill_d, true)
        }
    })
}

/// 按 Web symbol 名绘制图标（同源原线宽，支持填充 + 描边复合图标）。
pub fn draw(painter: &Painter, rect: Rect, name: &str, color: Color32, _stroke_w: f32) {
    if let Some(ic) = find_icon(name) {
        if !ic.fill_d.is_empty() {
            let subs = map_subs(ic.fill_d, rect, ic.vb);
            fill_nonzero(painter, &subs, color);
        }
        if !ic.stroke_d.is_empty() {
            let s = rect.width().min(rect.height()) / ic.vb.max(1.0);
            let subs = map_subs(ic.stroke_d, rect, ic.vb);
            draw_stroke_subs(painter, &subs, color, ic.stroke_w * s);
        }
    } else {
        painter.circle_stroke(rect.center(), rect.width().min(rect.height()) * 0.2, Stroke::new(1.3, color));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_icons_parse_without_panic() {
        assert!(ICONS.len() >= 100, "图标表至少 100 个");
        for ic in ICONS {
            for d in [ic.fill_d, ic.stroke_d] {
                if d.is_empty() {
                    continue;
                }
                let subs = map_subs(d, Rect::from_min_size(Pos2::ZERO, egui::vec2(20.0, 20.0)), ic.vb);
                assert!(!subs.is_empty(), "{} 应解析出子路径", ic.name);
                for s in &subs {
                    assert!(s.pts.iter().all(|(x, y)| x.is_finite() && y.is_finite()), "{} 含非有限坐标", ic.name);
                }
            }
        }
    }

    #[test]
    fn common_names_resolve() {
        for n in ["folder", "import", "play", "pause", "prev", "next", "loop", "volume", "download", "bubble", "code", "plus", "search", "warning", "chevron-down", "fullscreen", "grid", "safe", "subtitles"] {
            assert!(path_of(n).is_some(), "缺少图标 {n}");
        }
    }

    #[test]
    fn relative_move_and_arc() {
        let subs = parse_subs("m14 2-10 12h7l-1 8 10-12h-7z");
        assert_eq!(subs.len(), 1);
        assert!(subs[0].closed);
        assert!((subs[0].pts[0].0 - 14.0).abs() < 1e-4);
        let arcs = parse_subs("M4 6h13v15H4zM7 18a3.5 3.5 0 0 1 7 0");
        assert!(arcs.len() >= 2);
        assert!(arcs[1].pts.len() > 8);
    }
}
