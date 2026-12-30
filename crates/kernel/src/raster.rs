//! Small bounded raster target for additive trails and translucent marks.
//! Either a centered skill square or an origin-aligned 16:9 stage.
#[derive(Default)]
pub(super) struct Canvas {
    n: usize,
    height: usize,
    origin: f32,
    pub(super) opacity: f32,
    scale: f32,
    add: bool,
    straight: bool,
    rgba: Vec<u8>,
    // A bit per 32 pixels. Two flakes on opposite sides of the screen
    // must not force a transparent row to be converted and cleared.
    touched: Vec<u64>,
    coverage: Vec<f32>,
    crossings: Vec<f32>,
}

#[inline]
fn div255(v: u32) -> u32 {
    let t = v + 128;
    (t + (t >> 8)) >> 8
}

#[inline]
fn unpremultiply(channel: u32, factor: u32) -> u8 {
    ((channel * factor + (1 << 19)) >> 20) as u8
}

/// ceil(255 * 2^20 / alpha). The error for any valid channel (c <= a)
/// is less than 255/2^20, below the nearest non-tie rounding margin.
const RECIPROCAL: [u32; 256] = {
    let mut lut = [0; 256];
    let mut a = 1;
    while a <= 255 {
        lut[a] = (255_u32 << 20).div_ceil(a as u32);
        a += 1;
    }
    lut
};

#[inline]
fn spans(mut bits: u64, width: usize, mut visit: impl FnMut(usize, usize)) {
    while bits != 0 {
        let first = bits.trailing_zeros();
        // All internal targets are at most 1920 pixels (60 cells) wide.
        let end = first + (bits >> first).trailing_ones();
        visit(first as usize * 32, (end as usize * 32).min(width));
        bits &= u64::MAX << end;
    }
}

impl Canvas {
    pub(super) fn begin(&mut self, n: usize) {
        self.begin_surface(n, n, n as f32 / 768., 384.);
    }

    pub(super) fn begin_surface(&mut self, n: usize, h: usize, scale: f32, origin: f32) {
        assert!(n <= 1920);
        self.add = false;
        self.straight = false;
        self.opacity = 1.;
        self.origin = origin;
        self.scale = scale;
        if self.n != n || self.height != h {
            self.n = n;
            self.height = h;
            self.rgba.resize(4 * n * h, 0);
            self.rgba.fill(0);
            self.touched.resize(h, 0);
            self.touched.fill(0);
            self.coverage.resize(n, 0.);
        } else {
            for (y, bits) in self.touched.iter_mut().enumerate() {
                spans(std::mem::take(bits), n, |a, b| {
                    self.rgba[4 * (y * n + a)..4 * (y * n + b)].fill(0);
                });
            }
        }
    }

    /// On a sparse source-over layer most pixels are written exactly once.
    /// Store straight RGBA at first touch, blending only where shapes overlap.
    /// Dense fog and additive battle effects keep premultiplied intermediates.
    pub(super) fn begin_sparse(&mut self, n: usize, h: usize, scale: f32) {
        self.begin_surface(n, h, scale, 0.);
        self.straight = true;
    }

    pub(super) fn finish(&mut self) -> Option<&[u8]> {
        if self.straight {
            debug_assert!(!self.add && self.opacity == 1.);
            return self
                .touched
                .iter()
                .any(|&bits| bits != 0)
                .then_some(&self.rgba);
        }
        let mut any = false;
        for (y, &bits) in self.touched.iter().enumerate() {
            if bits == 0 {
                continue;
            }
            any = true;
            let base = y * self.n;
            spans(bits, self.n, |a, b| {
                for pixel in self.rgba[4 * (base + a)..4 * (base + b)]
                    .as_chunks_mut::<4>()
                    .0
                {
                    // Internal compositing is premultiplied, ImageData is not.
                    let alpha = pixel[3] as u32;
                    if alpha != 0 && alpha < 255 {
                        let factor = RECIPROCAL[alpha as usize];
                        for c in &mut pixel[..3] {
                            *c = unpremultiply(*c as u32, factor);
                        }
                    }
                    if self.opacity < 1. {
                        pixel[3] = (alpha as f32 * self.opacity + 0.5) as u8;
                    }
                }
            });
        }
        any.then_some(&self.rgba)
    }

    pub(super) fn additive(&mut self, active: bool) {
        debug_assert!(!active || !self.straight);
        self.add = active;
    }

    /// Return non-overlapping, pixel-aligned strips. Above the crossover
    /// point one complete canvas upload is cheaper than many small copies.
    pub(super) fn regions(&self, out: &mut Vec<u16>) {
        out.clear();
        let mut area = 0;
        for (row, lines) in self.touched.chunks(32).enumerate() {
            let mask = lines.iter().fold(0, |a, &b| a | b);
            spans(mask, self.n, |a, b| {
                let w = b - a;
                area += w * lines.len();
                out.extend_from_slice(&[a as u16, (row * 32) as u16, w as u16, lines.len() as u16]);
            });
            if area > self.n * self.height / 3 || out.len() > 4 * 240 {
                out.clear();
                return;
            }
        }
    }

    #[inline(always)]
    fn place(&mut self, x: usize, y: usize, color: u32, coverage: f32) {
        let alpha = ((color & 255) as f32 * coverage.clamp(0., 1.) + 0.5) as u32;
        if alpha == 0 {
            return;
        }
        self.touched[y] |= 1u64 << (x >> 5);
        let i = 4 * (y * self.n + x);
        let p = &mut self.rgba[i..i + 4];
        if !self.add && alpha == 255 {
            p.copy_from_slice(&color.to_be_bytes());
            return;
        }
        let r = color >> 24;
        let g = (color >> 16) & 255;
        let b = (color >> 8) & 255;
        if self.straight {
            let under = p[3] as u32;
            if under == 0 {
                p.copy_from_slice(&((color & !255) | alpha).to_be_bytes());
                return;
            }
            let inv = 255 - alpha;
            let combined = alpha + div255(under * inv);
            let factor = RECIPROCAL[combined as usize];
            let blend = |channel: u32, old: u8| {
                let c = div255(channel * alpha + div255(old as u32 * under) * inv);
                unpremultiply(c, factor)
            };
            p[0] = blend(r, p[0]);
            p[1] = blend(g, p[1]);
            p[2] = blend(b, p[2]);
            p[3] = combined as u8;
        } else if self.add {
            p[0] = p[0].saturating_add(div255(r * alpha) as u8);
            p[1] = p[1].saturating_add(div255(g * alpha) as u8);
            p[2] = p[2].saturating_add(div255(b * alpha) as u8);
            p[3] = p[3].saturating_add(alpha as u8);
        } else {
            let inv = 255 - alpha;
            p[0] = div255(r * alpha + p[0] as u32 * inv) as u8;
            p[1] = div255(g * alpha + p[1] as u32 * inv) as u8;
            p[2] = div255(b * alpha + p[2] as u32 * inv) as u8;
            p[3] = (alpha + div255(p[3] as u32 * inv)) as u8;
        }
    }

    #[inline]
    fn device(&self, v: f32) -> f32 {
        (v + self.origin) * self.scale
    }

    #[inline]
    fn rows(&self, top: f32, bottom: f32) -> std::ops::Range<usize> {
        (top as usize).min(self.height)..(bottom.ceil() as usize).min(self.height)
    }

    #[inline]
    fn span(&self, left: f32, right: f32) -> std::ops::Range<usize> {
        // Rust's saturating float casts also clamp negative positions to 0.
        (left as usize).min(self.n)..(right.ceil() as usize).min(self.n)
    }

    pub(super) fn circle(&mut self, x: f32, y: f32, radius: f32, color: u32) {
        if radius <= 0. || color & 255 == 0 {
            return;
        }
        let (x, y, r) = (self.device(x), self.device(y), radius * self.scale);
        let edge = r + 0.5;
        let xr = self.span(x - edge, x + edge);
        for v in self.rows(y - edge, y + edge) {
            let dy = v as f32 + 0.5 - y;
            for u in xr.clone() {
                let dx = u as f32 + 0.5 - x;
                let d2 = dx * dx + dy * dy;
                if d2 < edge * edge {
                    self.place(u, v, color, (edge - d2.sqrt()).min(2. * r));
                }
            }
        }
    }

    pub(super) fn glow(&mut self, x: f32, y: f32, rx: f32, ry: f32, color: u32) {
        if rx <= 0. || ry <= 0. || color & 255 == 0 {
            return;
        }
        let (x, y, rx, ry) = (
            self.device(x),
            self.device(y),
            rx * self.scale,
            ry * self.scale,
        );
        let (ix, iy) = (1. / rx, 1. / ry);
        for v in self.rows(y - ry, y + ry) {
            let dy = (v as f32 + 0.5 - y) * iy;
            let weight = 1. - dy * dy;
            if weight <= 0. {
                continue;
            }
            let half = rx * weight.sqrt();
            for u in self.span(x - half, x + half) {
                let dx = (u as f32 + 0.5 - x) * ix;
                let a = (weight - dx * dx).max(0.);
                self.place(u, v, color, a * a * a);
            }
        }
    }

    /// One soft vertical shaft. Its two ends and both sides taper to zero.
    pub(super) fn shaft(
        &mut self,
        x: f32,
        y: f32,
        radius: f32,
        height: f32,
        tilt: f32,
        color: u32,
    ) {
        let (x, y, r, h) = (
            self.device(x),
            self.device(y),
            radius * self.scale,
            height * self.scale,
        );
        if r <= 0. || h <= 0. || color & 255 == 0 {
            return;
        }
        for v in self.rows(y - h, y + h * 0.08) {
            let dy = y - v as f32 - 0.5;
            let t = dy / h;
            let level = if t >= 0. {
                (1. - t).max(0.).powi(2)
            } else {
                (1. + t * 12.5).max(0.).powi(2)
            };
            let center = x + tilt * dy;
            let half = r * (1. + t * 0.7);
            for u in self.span(center - half, center + half) {
                let f = (u as f32 + 0.5 - center) / half;
                self.place(u, v, color, level * (1. - f * f).max(0.).powi(2));
            }
        }
    }

    pub(super) fn fog(&mut self, x: f32, y: f32, r: f32, color: u32) {
        if r <= 0. || color & 255 == 0 {
            return;
        }
        let (x, y, r) = (self.device(x), self.device(y), r * self.scale);
        let inv = 1. / r;
        for v in self.rows(y - r, y + r) {
            let dy = v as f32 + 0.5 - y;
            if dy.abs() >= r {
                continue;
            }
            let half = (r * r - dy * dy).sqrt();
            for u in self.span(x - half, x + half) {
                let dx = u as f32 + 0.5 - x;
                self.place(u, v, color, 1. - (dx * dx + dy * dy).sqrt() * inv);
            }
        }
    }

    pub(super) fn ring(&mut self, x: f32, y: f32, r: f32, width: f32, color: u32) {
        if r <= 0. || width <= 0. || color & 255 == 0 {
            return;
        }
        let (x, y, r, w) = (
            self.device(x),
            self.device(y),
            r * self.scale,
            width * self.scale,
        );
        let edge = 0.5 * (w + 1.);
        let outer = r + edge;
        let inner = (r - edge).max(0.);
        for v in self.rows(y - outer, y + outer) {
            let dy = v as f32 + 0.5 - y;
            let far = (outer * outer - dy * dy).max(0.).sqrt();
            let near = (inner * inner - dy * dy).max(0.).sqrt();
            let span = self.span(x - far, x + far);
            let a = ((x - near).ceil() as usize).min(span.end);
            let b = ((x + near) as usize).max(a);
            for u in (span.start..a).chain(b..span.end) {
                let dx = u as f32 + 0.5 - x;
                self.place(
                    u,
                    v,
                    color,
                    (edge - ((dx * dx + dy * dy).sqrt() - r).abs()).min(w),
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn ellipse(&mut self, x: f32, y: f32, rx: f32, ry: f32, angle: f32, color: u32) {
        if rx <= 0. || ry <= 0. || color & 255 == 0 {
            return;
        }
        let (x, y, rx, ry) = (
            self.device(x),
            self.device(y),
            rx * self.scale,
            ry * self.scale,
        );
        let (s, c) = angle.sin_cos();
        let (u0, u1, v0, v1) = (c / rx, s / rx, -s / ry, c / ry);
        let half_w = (c.abs() * rx + s.abs() * ry) + 0.5;
        let half_h = (s.abs() * rx + c.abs() * ry) + 0.5;
        let edge = rx.min(ry);
        let xspan = self.span(x - half_w, x + half_w);
        for j in self.rows(y - half_h, y + half_h) {
            let b = j as f32 + 0.5 - y;
            for i in xspan.clone() {
                let a = i as f32 + 0.5 - x;
                let (u, v) = (a * u0 + b * u1, a * v0 + b * v1);
                let coverage = (1. - (u * u + v * v).sqrt()) * edge + 0.5;
                if coverage > 0. {
                    self.place(i, j, color, coverage.min(2. * edge));
                }
            }
        }
    }

    /// Draw an already decoded RGBA sprite, centered on a particle. Sampling is
    /// alpha-weighted to avoid dark fringes around transparent edges.
    pub(super) fn sprite(
        &mut self,
        center: (f32, f32),
        width: f32,
        shape: (usize, usize),
        rgba: &[u8],
    ) {
        let (sw, sh) = shape;
        let w = width * self.scale;
        if w <= 0. || sw == 0 || sh == 0 || rgba.len() != 4 * sw * sh {
            return;
        }
        let h = w * sh as f32 / sw as f32;
        let (x, y) = (
            self.device(center.0) - 0.5 * w,
            self.device(center.1) - 0.5 * h,
        );
        let ratio = sw as f32 / w;
        let xr = self.span(x, x + w);
        for v in self.rows(y, y + h) {
            let py = ((v as f32 + 0.5 - y) * ratio - 0.5).clamp(0., (sh - 1) as f32);
            let sy = py as usize;
            let dy = py - sy as f32;
            let ty = (sy + 1).min(sh - 1);
            let ay = ((v as f32 + 1.).min(y + h) - (v as f32).max(y)).clamp(0., 1.);
            for u in xr.clone() {
                let px = ((u as f32 + 0.5 - x) * ratio - 0.5).clamp(0., (sw - 1) as f32);
                let sx = px as usize;
                let dx = px - sx as f32;
                let tx = (sx + 1).min(sw - 1);
                let (mut a, mut r, mut g, mut b) = (0., 0., 0., 0.);
                for (j, i, weight) in [
                    (sy, sx, (1. - dx) * (1. - dy)),
                    (sy, tx, dx * (1. - dy)),
                    (ty, sx, (1. - dx) * dy),
                    (ty, tx, dx * dy),
                ] {
                    let offset = (j * sw + i) * 4;
                    let opacity = rgba[offset + 3] as f32 * weight;
                    a += opacity;
                    r += rgba[offset] as f32 * opacity;
                    g += rgba[offset + 1] as f32 * opacity;
                    b += rgba[offset + 2] as f32 * opacity;
                }
                if a >= 0.5 {
                    let color = u32::from_be_bytes([
                        (r / a + 0.5) as u8,
                        (g / a + 0.5) as u8,
                        (b / a + 0.5) as u8,
                        (a + 0.5) as u8,
                    ]);
                    let ax = ((u as f32 + 1.).min(x + w) - (u as f32).max(x)).clamp(0., 1.);
                    self.place(u, v, color, ax * ay);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: u32) {
        self.stroke::<false>(x1, y1, x2, y2, width, color);
    }

    pub(super) fn rain_streak(&mut self, x: f32, y: f32, len: f32, color: u32) {
        self.stroke::<true>(x, y, x - 10., y + len, 1.6, color);
    }

    fn stroke<const TAPER: bool>(
        &mut self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        width: f32,
        color: u32,
    ) {
        if width <= 0. || color & 255 == 0 {
            return;
        }
        let (x, y, tx, ty) = (
            self.device(x1),
            self.device(y1),
            self.device(x2),
            self.device(y2),
        );
        let (dx, dy) = (tx - x, ty - y);
        let len2 = dx * dx + dy * dy;
        if len2 < 0.00001 {
            self.circle(x1, y1, width * 0.5, color);
            return;
        }
        let inv = 1. / len2;
        let w = width * self.scale;
        let radius = w * 0.5 + 0.5;
        let left = x.min(tx) - radius;
        let right = x.max(tx) + radius;
        let slope = if dy.abs() > 0.001 { dx / dy } else { 0. };
        let half = radius * (1. + slope.abs());
        for v in self.rows(y.min(ty) - radius, y.max(ty) + radius) {
            let py = v as f32 + 0.5 - y;
            // Clip each scanline to the thick segment, including round caps.
            let range = if dy.abs() > 0.001 {
                let mid = x + slope * py;
                self.span(left.max(mid - half), right.min(mid + half))
            } else {
                self.span(left, right)
            };
            for u in range {
                let px = u as f32 + 0.5 - x;
                let t = ((px * dx + py * dy) * inv).clamp(0., 1.);
                let (a, b) = (px - t * dx, py - t * dy);
                let d2 = a * a + b * b;
                if d2 < radius * radius {
                    let fade = if TAPER { 1. - (2. * t - 1.).abs() } else { 1. };
                    self.place(u, v, color, (radius - d2.sqrt()).min(w) * fade);
                }
            }
        }
    }

    pub(super) fn polygon(&mut self, points: &[(f32, f32)], color: u32) {
        if points.len() < 3 || color & 255 == 0 {
            return;
        }
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for &(_, y) in points {
            lo = lo.min(y);
            hi = hi.max(y);
        }
        for y in self.rows(self.device(lo), self.device(hi)) {
            let (mut left, mut right) = (self.n, 0);
            // Four subpixel scanlines, with exact horizontal coverage.
            for offset in [0.125, 0.375, 0.625, 0.875] {
                let py = (y as f32 + offset) / self.scale - self.origin;
                self.crossings.clear();
                let (mut x0, mut y0) = points[points.len() - 1];
                for &(x1, y1) in points {
                    if (y0 > py) != (y1 > py) {
                        let x = self.device(x0 + (py - y0) * (x1 - x0) / (y1 - y0));
                        self.crossings.push(x);
                    }
                    (x0, y0) = (x1, y1);
                }
                self.crossings.sort_unstable_by(f32::total_cmp);
                for pair in self.crossings.as_chunks::<2>().0 {
                    let (a, b) = (pair[0], pair[1]);
                    let span = self.span(a, b);
                    if span.is_empty() {
                        continue;
                    }
                    left = left.min(span.start);
                    right = right.max(span.end);
                    for x in span {
                        let p = x as f32;
                        self.coverage[x] += 0.25 * ((p + 1.).min(b) - p.max(a));
                    }
                }
            }
            for x in left..right {
                let amount = std::mem::take(&mut self.coverage[x]);
                self.place(x, y, color, amount);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_alpha_conversion_matches_integer_rounding() {
        for a in 1..=255_u32 {
            for c in 0..=a {
                let value = unpremultiply(c, RECIPROCAL[a as usize]);
                assert_eq!(value as u32, (c * 255 + a / 2) / a);
                assert_eq!(div255(value as u32 * a), c);
            }
        }
    }

    #[test]
    fn sparse_and_dense_paths_have_identical_premultiplied_pixels() {
        let mut canvas = Canvas::default();
        let mut pass = |sparse: bool| {
            if sparse {
                canvas.begin_sparse(1920, 100, 1.);
            } else {
                canvas.begin_surface(1920, 100, 1., 0.);
            }
            for x in [0., 31.5, 63.5, 120., 1919.] {
                canvas.circle(x, 50., 18., 0x9e6bc234);
                canvas.ring(x, 44., 13., 4., 0xffacd7aa);
                canvas.ellipse(x, 42., 6., 18., 1.23, 0xfbc900df);
                canvas.glow(x + 5., 45., 16., 28., 0x1740bf63);
                canvas.line(x - 10., 40., x + 10., 60., 3., 0x67efdbff);
            }
            let mut bytes = canvas.finish().unwrap().to_vec();
            for pixel in bytes.as_chunks_mut::<4>().0 {
                let a = pixel[3] as u32;
                for c in &mut pixel[..3] {
                    *c = div255(*c as u32 * a) as u8;
                }
            }
            bytes
        };
        let dense = pass(false);
        assert_eq!(dense, pass(true));
        let mut rects = Vec::new();
        canvas.regions(&mut rects);
        assert!(!rects.is_empty());
        let mut covered = vec![false; 1920 * 100];
        for rect in rects.as_chunks::<4>().0 {
            let [x, y, w, h] = std::array::from_fn(|i| rect[i] as usize);
            assert!(x + w <= 1920 && y + h <= 100);
            for j in y..y + h {
                for i in x..x + w {
                    assert!(!std::mem::replace(&mut covered[j * 1920 + i], true));
                }
            }
        }
        assert!(dense
            .as_chunks::<4>()
            .0
            .iter()
            .zip(covered)
            .all(|(p, inside)| p[3] == 0 || inside));
        canvas.begin_sparse(1920, 100, 1.);
        assert!(canvas.finish().is_none() && canvas.rgba.iter().all(|&v| v == 0));
    }

    #[test]
    fn alpha_blend_light_clipping_and_clear() {
        let mut c = Canvas::default();
        c.begin(256);
        c.circle(0., 0., 15., 0xff000080);
        c.polygon(
            &[(-40., -40.), (-40., 40.), (40., 40.), (40., -40.)],
            0x0000ff80,
        );
        c.glow(-370., -370., 100., 100., 0xffffff90);
        c.line(-550., 110., 550., 110., 2., 0xffffffaa);
        c.additive(true);
        c.circle(100., 10., 10., 0x60a000ff);
        c.circle(100., 10., 10., 0x60a000ff);
        let bytes = c.finish().unwrap();
        let center = 4 * (128 * 256 + 128);
        assert_eq!(&bytes[center..center + 4], &[85, 0, 170, 192]);
        let spot = 4 * (131 * 256 + 161);
        assert_eq!(&bytes[spot..spot + 4], &[192, 255, 0, 255]);
        for size in [256, 768, 256] {
            c.begin(size);
            assert!(c.finish().is_none());
            assert!(c.rgba.iter().all(|&b| b == 0));
        }
    }

    #[test]
    fn no_seams_in_thin_diagonal_strokes_and_reversed_polygons() {
        let mut c = Canvas::default();
        c.begin(768);
        c.line(-384., -384., 384., 384., 1., 0xc0ffffff);
        let bytes = c.finish().unwrap();
        assert!((0..768).all(|i| bytes[4 * (i * 768 + i) + 3] > 245));
        let mut shape = [(-221., -25.), (12., -57.), (220., -10.), (10., 26.)];
        c.begin(256);
        c.polygon(&shape, 0xffffffff);
        let left = c.finish().unwrap().to_vec();
        c.begin(256);
        shape.reverse();
        c.polygon(&shape, 0xffffffff);
        assert_eq!(left, c.finish().unwrap());
    }
}
