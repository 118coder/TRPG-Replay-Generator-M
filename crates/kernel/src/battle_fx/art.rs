//! One drawing unit = 1/300 of a projected character's height. Each call is a
//! closed-form sample. There is no particle simulation to reset when seeking.
use super::Canvas;
use std::f32::consts::{PI, TAU};
type P = (f32, f32);
type Ink = [u32; 3];
const WHITE: u32 = 0xfffdf1ff;

fn palette(id: &str) -> Ink {
    match id {
        "moon" => [0x58e9ffff, 0x5982ffff, 0xe3ffffff],
        "blaze" => [0xff6233ff, 0xffbf37ff, 0xfff7b2ff],
        "frost" => [0x79f1ffff, 0x477bfaff, 0xebffffff],
        "storm" => [0xb383ffff, 0x6455f8ff, 0xfcf1ffff],
        "lotus" => [0x44ebc4ff, 0xffe482ff, 0xeeffbdff],
        "aegis" => [0x67dfffff, 0xffcf63ff, 0xfff3b3ff],
        "void" => [0xa979ffff, 0xfd70ccff, 0xffe3f4ff],
        "meteor" => [0xff896dff, 0xffca61ff, 0xfffacfff],
        "thorn" => [0x8feaaeff, 0xff547aff, 0xeeffafff],
        "blade" => [0xffce61ff, 0xff8b39ff, 0xfffbd0ff],
        "tide" => [0x43dfffff, 0x2757d0ff, 0xe0ffffff],
        "butterfly" => [0xf394fcff, 0x8071ffff, 0xfff0ddff],
        _ => [WHITE; 3],
    }
}
fn alpha(ink: u32, t: f32) -> u32 {
    (ink & 0xffffff00) | ((ink & 255) as f32 * t.clamp(0., 1.)) as u32
}
fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}
fn rnd(seed: u32) -> f32 {
    let i = (seed + 19).wrapping_mul(0x9e3779b1);
    let i = (i ^ (i >> 16)).wrapping_mul(0x21f0aaad);
    let i = (i ^ (i >> 15)).wrapping_mul(0x735a2d97);
    (i ^ (i >> 15)) as f32 / 4294967296.
}
fn star(g: &mut Canvas, (x, y): P, r: f32, h: f32, ink: u32) {
    let d = r.min(h) * 0.17;
    g.polygon(
        &[
            (x, y - h),
            (x + d, y - d),
            (x + r, y),
            (x + d, y + d),
            (x, y + h),
            (x - d, y + d),
            (x - r, y),
            (x - d, y - d),
        ],
        ink,
    );
}
fn burst(g: &mut Canvas, t: f32, [a, b, c]: Ink, n: u32) {
    let first = 45. + ease(t) * 105.;
    for i in 0..n {
        let r = first * (0.4 + 1.66 * rnd(i + 31));
        let (dy, dx) = (i as f32 * 2.4 + 0.38 * rnd(i)).sin_cos();
        let l = (1. - t) * (7. + 60. * rnd(i + 195));
        let (x, y) = (dx * r, dy * r * 0.87 + 44. * t * t);
        if i % 7 == 0 {
            let d = 5. + 8. * rnd(i + 42);
            star(g, (x, y), d, d * 1.7, c);
        } else {
            let s = 1.1 + 3.4 * rnd(i);
            g.polygon(
                &[
                    (x - l * dx, y - l * dy),
                    (x + s * dy, y - s * dx),
                    (x + dx * 0.3 * l, y + dy * 0.3 * l),
                    (x - s * dy, y + s * dx),
                ],
                if i % 3 != 0 {
                    c
                } else if i % 2 != 0 {
                    a
                } else {
                    b
                },
            );
        }
    }
}

// Small local frames allow one ribbon, blade or crystal to be projected at
// any depth and angle, without an allocation or a scene graph per particle.
#[derive(Clone, Copy)]
struct Axis {
    x: f32,
    y: f32,
    c: f32,
    s: f32,
}
impl Axis {
    fn new((x, y): P, angle: f32, scale: f32) -> Self {
        let (s, c) = angle.sin_cos();
        Self {
            x,
            y,
            c: c * scale,
            s: s * scale,
        }
    }
    fn p(self, x: f32, y: f32) -> P {
        (
            self.x + self.c * x - self.s * y,
            self.y + self.s * x + self.c * y,
        )
    }
    fn shape<const N: usize>(self, g: &mut Canvas, pts: [P; N], ink: u32) {
        g.polygon(&pts.map(|(x, y)| self.p(x, y)), ink);
    }
}
fn join(g: &mut Canvas, a: P, b: P, w: f32, color: u32) {
    g.line(a.0, a.1, b.0, b.1, w, color);
}
fn polar((x, y): P, (rx, ry): P, k: f32) -> P {
    let (s, c) = k.sin_cos();
    (x + c * rx, y + s * ry)
}
fn arc(g: &mut Canvas, p: P, r: P, theta: (f32, f32), w: f32, ink: u32) {
    let n = (theta.1.abs() * r.0.max(r.1).sqrt() * 0.8).clamp(4., 90.) as i32;
    let mut a = polar(p, r, theta.0);
    for i in 1..=n {
        let b = polar(p, r, theta.0 + theta.1 * i as f32 / n as f32);
        join(g, a, b, w, ink);
        a = b;
    }
}
fn ring(g: &mut Canvas, p: P, r: P, w: f32, ink: u32) {
    arc(g, p, r, (0., TAU), w, ink);
}
fn glint(g: &mut Canvas, (x, y): P, size: f32, angle: f32, [a, _, c]: Ink) {
    let d = Axis::new((x, y), angle, size);
    g.additive(true);
    g.glow(x, y, 0.46 * size, 0.28 * size, alpha(a, 0.65));
    d.shape(g, [(-1., 0.), (0., -0.04), (1., 0.), (0., 0.04)], c);
    d.shape(g, [(-0.16, 0.), (0., -0.23), (0.16, 0.), (0., 0.23)], WHITE);
    g.additive(false);
}
fn motes(g: &mut Canvas, t: f32, [a, b, c]: Ink, n: u32, r: f32) {
    for i in 0..n {
        let u = (rnd(i) + t * 0.63).fract();
        let x = (i as f32 * 2.4 + u * 1.4).cos() * r * (0.38 + 0.82 * rnd(i + 73));
        let y = 157. - u * (245. + 185. * rnd(i + 111));
        let s = (u * PI).sin() * (3. + 9. * rnd(i + 47));
        star(g, (x, y), s, s * 1.6, if i % 3 != 0 { c } else { b });
        if i % 3 == 0 {
            g.glow(x, y, s * 3., s * 3., alpha(a, 0.5));
        }
    }
}
fn seal(g: &mut Canvas, t: f32, [a, b, c]: Ink, r: f32) {
    let p = (0., 137.);
    g.glow(p.0, p.1, r * 1.34, r * 0.35, alpha(a, 0.42));
    ring(g, p, (r, r * 0.26), 3.4, a);
    ring(g, p, (r * 0.91, r * 0.23), 1.7, c);
    for i in 0..12 {
        let k = i as f32 * PI / 6. + t * 0.8;
        arc(
            g,
            p,
            (r * 1.08, r * 0.28),
            (k - 0.2, 0.37),
            3.,
            if i % 2 == 0 { a } else { b },
        );
        let point = |q: f32, d: f32| polar(p, (r * q, r * q * 0.26), k + d);
        g.polygon(
            &[
                point(1.16, 0.),
                point(1.04, -0.034),
                point(0.97, 0.),
                point(1.04, 0.034),
            ],
            c,
        );
        join(g, point(0.76, -PI / 12.), point(0.94, 0.), 1.5, a);
        join(g, point(0.94, 0.), point(0.76, PI / 12.), 1.5, a);
    }
}
fn leaf(g: &mut Canvas, p: P, angle: f32, l: f32, w: f32, [a, b, c]: Ink) {
    let tr = Axis::new(p, angle, 1.);
    tr.shape(
        g,
        [
            (0., 0.),
            (-w * 0.45, -l * 0.22),
            (-w * 0.52, -l * 0.43),
            (-w * 0.39, -l * 0.67),
            (0., -l),
            (w * 0.45, -l * 0.59),
            (w * 0.47, -l * 0.32),
            (w * 0.3, -l * 0.14),
        ],
        a,
    );
    tr.shape(
        g,
        [
            (0., 0.),
            (0., -l),
            (w * 0.45, -l * 0.59),
            (w * 0.47, -l * 0.32),
            (w * 0.3, -l * 0.14),
        ],
        b,
    );
    tr.shape(
        g,
        [
            (0., -l * 0.09),
            (-w * 0.1, -l * 0.3),
            (0., -l),
            (w * 0.13, -l * 0.36),
        ],
        alpha(c, 0.8),
    );
    join(g, tr.p(0., -l), tr.p(w * 0.45, -l * 0.59), 1.6, c);
    join(g, tr.p(0., -l), tr.p(-w * 0.39, -l * 0.67), 1.6, c);
}
fn sword(g: &mut Canvas, p: P, angle: f32, length: f32, [a, b, c]: Ink) {
    let tr = Axis::new(p, angle, length / 180.);
    tr.shape(
        g,
        [(-9., -42.), (9., -42.), (7., 52.), (0., 100.), (-7., 52.)],
        c,
    );
    tr.shape(g, [(0., -40.), (8., -40.), (6., 51.), (0., 95.)], a);
    tr.shape(g, [(0., -42.), (-5., 18.), (0., 65.), (2., 18.)], WHITE);
    tr.shape(
        g,
        [(-3., -41.), (-3., -79.), (0., -87.), (3., -79.), (3., -41.)],
        b,
    );
    tr.shape(
        g,
        [
            (-28., -53.),
            (-9., -49.),
            (0., -61.),
            (9., -49.),
            (28., -53.),
            (13., -40.),
            (0., -34.),
            (-13., -40.),
        ],
        a,
    );
    tr.shape(g, [(0., -56.), (5., -46.), (0., -38.), (-5., -46.)], WHITE);
    join(g, tr.p(-28., -53.), tr.p(0., -43.), 2., c);
    join(g, tr.p(28., -53.), tr.p(0., -43.), 2., c);
}
fn butterfly(g: &mut Canvas, p: P, u: f32, s: f32, angle: f32, [a, b, c]: Ink) {
    let tr = Axis::new(p, angle, s);
    let open = 0.29 + 0.71 * (u * PI * 3.).cos().abs();
    for side in [-open, open] {
        tr.shape(
            g,
            [
                (0., 3.),
                (side * 9., -15.),
                (side * 20., -24.),
                (39. * side, -29.),
                (34. * side, -10.),
                (26. * side, 1.),
                (16. * side, 3.),
                (24. * side, 9.),
                (24. * side, 30.),
                (10. * side, 22.),
            ],
            a,
        );
        tr.shape(g, [(0., 2.), (30. * side, -23.), (13. * side, -3.)], b);
        tr.shape(g, [(0., 6.), (20. * side, 13.), (17. * side, 19.)], c);
        if s > 1. {
            // Veins and ocelli stay attached to the sweeping wing.
            for (x, y) in [(18., -20.), (34., -22.), (28., -4.), (21., 10.), (18., 22.)] {
                join(
                    g,
                    tr.p(side * 3., 3.),
                    tr.p(x * side, y),
                    0.68 * s,
                    alpha(c, 0.72),
                );
            }
            for j in 0..3 {
                let q = tr.p((29. + j as f32 * 2.6) * side, -9. - j as f32 * 5.9);
                g.circle(q.0, q.1, (2.3 - j as f32 * 0.36) * s, b);
                g.circle(q.0, q.1, s * 0.9, c);
            }
            let spot = tr.p(18. * side, 20.);
            g.circle(spot.0, spot.1, s * 4.1, b);
            g.circle(spot.0, spot.1, s * 2.3, c);
        }
        let q = tr.p(26. * side, -10.);
        g.circle(q.0, q.1, s * 2.6, c);
        join(
            g,
            tr.p(12. * side, -18.),
            tr.p(39. * side, -29.),
            s * 1.4,
            c,
        );
    }
    join(g, tr.p(0., -8.), tr.p(0., 14.), s * 3., WHITE);
}
fn crystal(g: &mut Canvas, p: P, angle: f32, l: f32, w: f32, [a, b, c]: Ink) {
    let tr = Axis::new(p, angle, 1.);
    let q = 0.12 * w;
    tr.shape(
        g,
        [
            (-w * 0.9, 0.),
            (-w, -l * 0.66),
            (q, -l),
            (w, -l * 0.76),
            (w * 0.79, 0.),
        ],
        alpha(a, 0.75),
    );
    tr.shape(
        g,
        [
            (-w * 0.9, 0.),
            (-w, -l * 0.66),
            (q, -l * 0.55),
            (w * 0.45, -l * 0.12),
        ],
        alpha(b, 0.87),
    );
    tr.shape(
        g,
        [(q, -l * 0.55), (w, -l * 0.76), (w * 0.79, 0.), (-q, 0.)],
        alpha(a, 0.62),
    );
    tr.shape(g, [(q, -l), (w, -l * 0.76), (q, -l * 0.55)], WHITE);
    tr.shape(g, [(q, -l * 0.55), (-w, -l * 0.66), (q, -l)], alpha(c, 0.5));
    tr.shape(
        g,
        [
            (q, -l * 0.55),
            (w, -l * 0.76),
            (q, -l * 0.58),
            (-w * 0.9, -l * 0.66),
        ],
        c,
    );
    tr.shape(
        g,
        [(q, -l * 0.55), (0., 0.), (3. * q, -l * 0.6)],
        alpha(c, 0.64),
    );
    join(g, tr.p(q, -l), tr.p(-w, -l * 0.66), 2.5, c);
    join(g, tr.p(w, -l * 0.76), tr.p(w * 0.79, 0.), 2., c);
}
fn snow(g: &mut Canvas, p: P, r: f32, k: f32, ink: u32) {
    for i in 0..6 {
        let tr = Axis::new(p, k + i as f32 * PI / 3., r);
        let w = (r * 0.065).max(1.8);
        join(g, p, tr.p(0., -1.), w, ink);
        for x in [-0.22, 0.22] {
            join(g, tr.p(x, -0.8), tr.p(0., -0.59), w, ink);
        }
    }
}
fn bolt(g: &mut Canvas, p: P, q: P, seed: u32, w: f32, [a, b, c]: Ink) {
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    let reach = dx.hypot(dy);
    let n = 3 + (reach / 27.).min(17.) as usize;
    let mut points = [p; 21];
    for (i, point) in points.iter_mut().enumerate().take(n + 1).skip(1) {
        let t = i as f32 / n as f32;
        let d = if i == n {
            0.
        } else {
            (rnd(i as u32 * 17 + seed) - 0.5) * (31. / reach.max(1.)).min(0.12) * 2.
        };
        *point = (p.0 + t * dx - d * dy, p.1 + t * dy + d * dx);
    }
    // Finish the entire corona before laying the luminous filament over it.
    // Painting segment by segment would cover the core at every bend.
    for (width, color) in [
        (w * 5., alpha(b, 0.15)),
        (w * 2.14, alpha(a, 0.64)),
        (w * 0.88, c),
    ] {
        for pair in points[..=n].windows(2) {
            join(g, pair[0], pair[1], width, color);
        }
    }
}

fn crescent(g: &mut Canvas, p: P, angle: f32, r: f32, w: f32, [a, b, c]: Ink) {
    let tr = Axis::new(p, angle, 1.);
    // Variable thickness: the two edges meet in a point at either tip.
    for (off, width, ink) in [(0., w, b), (1., 0.62 * w, a), (2., 0.18 * w, c)] {
        let pts: [P; 50] = std::array::from_fn(|i| {
            let u = (if i < 25 { i } else { 49 - i }) as f32 / 24.;
            let t = 2. * u - 1.;
            let f = 1. - t * t;
            tr.p(
                (0.59 * f - 0.39 * t * t) * r + off - if i < 25 { 0. } else { width * f },
                t * r,
            )
        });
        g.polygon(&pts, ink);
    }
}
fn comet(g: &mut Canvas, p: P, angle: f32, r: f32, tail: f32, [a, b, c]: Ink) {
    let tr = Axis::new(p, angle, 1.);
    let (x, y) = p;
    g.glow(x, y, r * 3.1, r * 3.1, alpha(a, 0.82));
    for (size, color) in [(1., alpha(a, 0.7)), (0.66, b), (0.3, c)] {
        let w = r * size;
        tr.shape(
            g,
            [
                (-tail * size, 0.),
                (-0.32 * tail, -w * 0.52),
                (0., -w),
                (0., w),
                (-0.32 * tail, w * 0.48),
            ],
            color,
        );
    }
    g.circle(x, y, r, a);
    g.circle(x, y, r * 0.78, b);
    g.circle(x, y, r * 0.5, c);
    star(g, (x, y), 1.64 * r, 1.6 * r, c);
}
fn fire(g: &mut Canvas, p: P, angle: f32, length: f32, width: f32, twist: f32, [a, b, c]: Ink) {
    let tr = Axis::new(p, angle, 1.);
    for (q, color) in [(1., alpha(a, 0.89)), (0.71, b), (0.44, c)] {
        let l = length * q;
        let w = width * q;
        let v = twist * w;
        tr.shape(
            g,
            [
                (-w, 0.),
                (-0.92 * w, -l * 0.3),
                (-0.5 * w + v, -l * 0.53),
                (-0.23 * w + 0.3 * v, -l * 0.76),
                (-v, -l),
                (0.72 * w + 0.7 * v, -0.68 * l),
                (0.8 * w + v, -0.38 * l),
                (w, -l * 0.18),
                (w * 0.85, 0.),
                (0., 0.09 * l),
            ],
            color,
        );
    }
}
fn hex(g: &mut Canvas, p: P, r: f32, fill: u32, edge: u32, w: f32) {
    let pts: [P; 6] = std::array::from_fn(|i| polar(p, (r, r), i as f32 * PI / 3. - PI * 0.5));
    g.polygon(&pts, fill);
    for i in 0..6 {
        join(g, pts[i], pts[(i + 1) % 6], w, edge);
    }
}
fn shield(g: &mut Canvas, p: P, r: f32, [a, b, c]: Ink) {
    let tr = Axis::new(p, 0., r);
    let border = [
        (0., -0.94),
        (0.74, -0.65),
        (0.62, 0.23),
        (0.42, 0.59),
        (0., 0.94),
        (-0.42, 0.59),
        (-0.62, 0.23),
        (-0.74, -0.65),
    ];
    tr.shape(g, border, alpha(a, 0.2));
    let outer = border.map(|(x, y)| tr.p(x, y));
    for i in 0..8 {
        join(g, outer[i], outer[(i + 1) % 8], (r * 0.063).max(1.5), b);
    }
    tr.shape(
        g,
        [
            (0., -0.82),
            (-0.64, -0.56),
            (-0.52, 0.18),
            (-0.34, 0.51),
            (0., 0.79),
        ],
        alpha(a, 0.36),
    );
    star(g, p, r * 0.42, r * 0.7, c);
    star(g, p, r * 0.13, r * 0.33, a);
}
fn petals(g: &mut Canvas, p: P, r: f32, t: f32, front: bool, [a, b, c]: Ink) {
    for i in -3i32..=3 {
        if !front && i.abs() % 2 == 1 || front && i.abs() % 2 == 0 {
            continue;
        }
        let angle = i as f32 * (0.18 + 0.22 * t);
        let l = r * (1. - i.abs() as f32 * 0.07);
        let colors = if front {
            [0x168d92d9, a, c]
        } else {
            [0x15ba9fe8, alpha(a, 0.72), c]
        };
        leaf(g, p, angle, l, r * 0.35, colors);
        let q = polar(p, (l, l), angle - PI / 2.);
        g.glow(q.0, q.1, r * 0.15, r * 0.15, alpha(b, 0.45));
    }
}
// An inclined ring: draw the far half behind the disk and the near half
// above the body, using the same angle and eccentricity for both.
fn horizon(g: &mut Canvas, p: P, r: f32, t: f32, front: bool, [a, b, c]: Ink) {
    let tr = Axis::new(p, -0.3 + 0.08 * (t * 6.).sin(), r);
    if !front {
        g.glow(p.0, p.1, r * 1.75, r * 1.75, alpha(a, 0.66));
        g.circle(p.0, p.1, r * 1.03, alpha(b, 0.8));
        g.circle(p.0, p.1, r, 0x110b2dff);
        ring(g, p, (r * 0.97, r * 0.97), r * 0.04, c);
        arc(g, p, (r * 1.13, r * 1.13), (t * 4., 4.8), 3., a);
    }
    for j in 0..4 {
        let radius = 1.57 + j as f32 * 0.17;
        let mut last = tr.p(radius, 0.);
        for i in 1..=48 {
            let angle = i as f32 * PI / 48. * if front { 1. } else { -1. };
            let (s, k) = angle.sin_cos();
            let next = tr.p(radius * k, radius * 0.23 * s);
            let f = 0.6 + 0.39 * (angle * 4. - t * 12. + j as f32).cos();
            join(
                g,
                last,
                next,
                1. + r * (0.062 - j as f32 * 0.014) * f,
                alpha([c, b, a, b][j], f),
            );
            last = next;
        }
    }
}
fn wave(g: &mut Canvas, p: P, r: f32, angle: f32, t: f32, [a, b, c]: Ink) {
    let tr = Axis::new(p, angle, r);
    let point = |u: f32, v: f32| {
        let k = 0.7 + u * 5.72;
        let d = (1. - 0.94 * u) * (0.48 + v * 0.52);
        tr.p(k.cos() * d - 0.2 * u, k.sin() * d + 0.24 * u)
    };
    for band in 0..4 {
        let q = band as f32 / 4.;
        let pts: [P; 66] = std::array::from_fn(|i| {
            let u = (if i <= 32 { i } else { 65 - i }) as f32 / 32.;
            point(u, if i <= 32 { q + 0.25 } else { q - 0.02 })
        });
        g.polygon(&pts, [b, 0x1689dbf5, a, c][band]);
    }
    for i in 0..18 {
        let u = (i as f32 / 18. + t * 0.28).fract();
        let (x, y) = point(u, 1.1 + 0.21 * rnd(i + 33));
        let size = r * (0.012 + rnd(i) * 0.067) * (1. - u);
        g.circle(x, y, size, c);
        g.circle(x + r * 0.06, y - size * 2., size * 0.46, c);
    }
}

fn cast(g: &mut Canvas, id: &str, t: f32, ink: Ink) {
    let [a, b, c] = ink;
    let r = 25. + 58. * ease(t);
    g.glow(0., 0., r * 1.8, r * 1.8, alpha(a, 0.59));
    // Light converges before release. Fragments spiral inward rather than
    // simply fading in at fixed radii.
    for i in 0..15 {
        let q = (rnd(i) + t * 0.96).fract();
        let d = r * (1.92 - q * 1.64);
        let p = polar((0., 0.), (d, d), q * 1.4 + i as f32 * 2.4);
        let s = (q * PI).sin() * (3. + 6. * rnd(i + 48));
        star(g, p, s, s * 1.75, if i % 3 == 0 { b } else { c });
    }
    match id {
        "moon" => {
            for k in [0., PI] {
                crescent(g, (0., 0.), k + t * 2.6, r, 0.19 * r, ink);
            }
            star(g, (0., 0.), r * 0.27, r * 0.38, c);
        }
        "blaze" => {
            for j in 0..5 {
                let f = j as f32 * TAU / 5. + t * 3.;
                fire(
                    g,
                    polar((0., 0.), (r * 0.4, r * 0.4), f),
                    f + PI * 0.95,
                    r * 0.87,
                    r * 0.19,
                    0.37,
                    ink,
                );
            }
            g.circle(0., 0., 0.3 * r, b);
            g.circle(0., 0., 0.19 * r, c);
        }
        "frost" => {
            ring(g, (0., 0.), (r * 0.69, r * 0.69), 2., a);
            snow(g, (0., 0.), r, t * 0.86, c);
        }
        "storm" => {
            for i in 0..5 {
                let p = polar((0., 0.), (r, r), i as f32 * TAU / 5. + t * 2.);
                bolt(g, p, (0., 0.), i * 61 + (t * 13.) as u32, 2.6, ink);
            }
            star(g, (0., 0.), r * 0.28, r * 0.68, c);
        }
        "lotus" => {
            let p = (0., r * 0.43);
            petals(g, p, r * 1.25, t, false, ink);
            petals(g, p, r, t, true, ink);
            glint(g, p, r * 0.85, 0., ink);
        }
        "aegis" => {
            hex(g, (0., 0.), r, alpha(a, 0.18), a, 2.7);
            shield(g, (0., 0.), r * 0.72, ink);
        }
        "void" => {
            horizon(g, (0., 0.), r * 0.69, t, false, ink);
            horizon(g, (0., 0.), r * 0.69, t, true, ink);
        }
        "meteor" => {
            ring(g, (0., 0.), (r, r), 2., b);
            for i in 0..5 {
                let k = t + i as f32 * TAU / 5.;
                let p = polar((0., 0.), (r, r), k);
                join(g, p, polar((0., 0.), (r, r), k + 2. * TAU / 5.), 2., a);
                star(g, p, 8., 12., c);
            }
            star(g, (0., 0.), 0.37 * r, 0.52 * r, c);
        }
        "thorn" => {
            for i in 0..7 {
                let k = i as f32 * TAU / 7. + t * 1.8;
                leaf(g, (0., 0.), k, r, r * 0.38, [0x218f6cff, a, c]);
            }
            g.circle(0., 0., r * 0.29, b);
            star(g, (0., 0.), r * 0.19, 0.24 * r, c);
        }
        "blade" => {
            for i in -2..=2 {
                let k = i as f32 * (0.12 + t * 0.15);
                sword(g, (r * k * 0.87, 0.), PI + k, r * 1.59, ink);
            }
        }
        "tide" => wave(g, (0., 0.), r * 1.1, 0.3 + t * 2.1, t, ink),
        "butterfly" => butterfly(g, (0., 0.), t, r / 35., -0.26 + t * 0.4, ink),
        _ => {}
    }
}
fn flight(g: &mut Canvas, id: &str, t: f32, ink: Ink) {
    let [a, b, c] = ink;
    let p = (0., 0.);
    let tail = 45. + 170. * ease(t * 2.);
    let radius = 1. + 0.12 * (t * TAU * 2.).cos();
    g.glow(0., 0., 125., 92., alpha(a, 0.51));
    // Comet tails always run opposite the tangent of the actual trajectory.
    for i in 0..17 {
        let d = (rnd(i) + t * 1.95).fract();
        let y = (rnd(i + 91) - 0.5) * (38. + d * 84.);
        let x = -tail * d;
        let w = 1. + 3. * (1. - d);
        join(
            g,
            (x, y),
            (x - 24. * (1. - d), y * 1.08),
            w,
            alpha(if i % 3 == 0 { b } else { c }, (1. - d) * 0.84),
        );
    }
    match id {
        "moon" => {
            crescent(g, p, 0.19 * (5. * t).sin(), 119. * radius, 24., ink);
            crescent(g, (-68., 0.), 0.12, 82., 12., ink);
            glint(g, (60., -14.), 87., -0.08, ink);
        }
        "blaze" => {
            for i in -2..=2 {
                let q = i as f32;
                fire(
                    g,
                    (2., q * 17.),
                    -PI / 2. + q * 0.12,
                    tail * (0.78 + 0.17 * (13. * t + q).sin()),
                    23.,
                    (q + t * 17.).sin(),
                    ink,
                );
            }
            comet(g, p, 0., 42., tail * 0.9, ink);
        }
        "frost" => {
            for i in [-1., 1.] {
                crystal(
                    g,
                    (-127., i * 18.),
                    PI / 2. + i * 0.23,
                    105. * radius,
                    12.,
                    ink,
                );
            }
            crystal(g, (-88., 0.), PI / 2., 166., 26., ink);
            snow(g, (-54., 0.), 42., t * 3., c);
        }
        "storm" => {
            for i in 0..3 {
                let y = (i as f32 - 1.) * 36.;
                bolt(
                    g,
                    (-tail, y),
                    (43., 0.),
                    i * 17 + (t * 10.) as u32,
                    3.2,
                    ink,
                );
            }
            glint(g, (43., 0.), 73., 0., ink);
        }
        "lotus" | "thorn" => {
            for side in [-1., 1.] {
                leaf(
                    g,
                    (-84., 0.),
                    PI / 2. + side * 0.48,
                    83.,
                    31.,
                    [0x159376ff, a, c],
                );
            }
            if id == "thorn" {
                for i in 0..5 {
                    let f = t * 5. + i as f32 * TAU / 5.;
                    leaf(g, p, f, 53., 34., [0xbd284dff, b, 0xffdfa9ff]);
                }
                star(g, p, 22., 25., c);
            } else {
                petals(g, (-16., 34.), 83., t, false, ink);
                petals(g, (-16., 34.), 69., t, true, ink);
                glint(g, p, 76., 0., ink);
            }
        }
        "aegis" => {
            for i in [-1., 1.] {
                join(g, (-tail, i * 38.), (0., i * 38.), 4., a);
            }
            hex(g, p, 71. * radius, alpha(a, 0.26), a, 3.);
            shield(g, p, 56., ink);
        }
        "void" => {
            horizon(g, p, 52. * radius, t, false, ink);
            horizon(g, p, 52. * radius, t, true, ink);
        }
        "meteor" => {
            for i in 0..3 {
                let phase = t * 5. + i as f32 * TAU / 3.;
                comet(
                    g,
                    (-63. - 35. * phase.sin(), phase.cos() * 61.),
                    phase.sin() * 0.11,
                    13.,
                    tail * 0.75,
                    ink,
                );
            }
            comet(g, p, 0., 31., tail, ink);
        }
        "blade" => {
            for i in [-1., 1.] {
                sword(g, (-71., i * 37. * radius), -PI / 2. - 0.09 * i, 121., ink);
            }
            sword(g, p, -PI / 2., 193., ink);
            glint(g, (42., 0.), 65., 0., ink);
        }
        "tide" => {
            wave(g, (-86., -8.), 55., -0.4, t, ink);
            wave(g, p, 80. * radius, PI / 2. + t * 0.29, t, ink);
        }
        "butterfly" => {
            for i in 0..5 {
                let q = (t + i as f32 / 5.).fract();
                butterfly(
                    g,
                    (-tail * q, 51. * (q * 9.).sin()),
                    q,
                    0.72 * (1. - q),
                    1.19,
                    ink,
                );
            }
            butterfly(g, p, t, 1.64, PI / 2., ink);
        }
        _ => {}
    }
}

// At t=0 the contact frame is already bright. Subsequent frames travel
// outward and settle; the global fade is applied once to the finished surface.
fn moon(g: &mut Canvas, t: f32, front: bool, ink: Ink) {
    let [a, b, c] = ink;
    let u = ease(t);
    if !front {
        let r = 126. + 79. * u;
        g.glow(0., 0., r * 1.53, r * 1.53, alpha(b, 0.62));
        arc(g, (0., 0.), (r, r), (-PI + t * 0.72, 4.95), 4., a);
        arc(
            g,
            (0., 0.),
            (r * 1.11, r * 1.11),
            (-1.1 - t * 2., 2.),
            2.,
            c,
        );
        return;
    }
    for i in 0..3 {
        let f = i as f32;
        let k = 0.73 - 0.18 * f + 0.48 * u;
        let p = (-117. + 124. * u - 49. * f, -68. + 56. * u + 13. * f);
        crescent(
            g,
            p,
            k,
            251. - f * 34.,
            (1. - 0.61 * t) * (40. - 11. * f),
            ink,
        );
    }
    glint(g, (0., 0.), 273. * (1. - 0.65 * t), -0.64, ink);
    burst(g, t, ink, 30);
}
fn blaze(g: &mut Canvas, t: f32, front: bool, ink: Ink) {
    let [a, b, c] = ink;
    if !front {
        g.glow(0., -28., 298., 322., alpha(a, 0.66));
        ring(
            g,
            (0., 128.),
            (192. + 90. * t, 47. + 34. * t),
            4.,
            alpha(b, 1. - t),
        );
    }
    let n = if front { 7 } else { 11 };
    for i in 0..n {
        let q = i as f32 / (n - 1) as f32 * 2. - 1.;
        let beat = (t * 12. + rnd(i) * TAU).sin();
        let amp = 0.8 + 0.34 * rnd(i + 44) + beat * 0.13;
        let h = if front { 110. } else { 332. };
        let length = h * (1. - q.abs() * 0.53) * amp * (0.79 + 0.32 * (t * PI).sin());
        let p = (q * (129. + 55. * t), if front { 142. } else { 114. });
        fire(
            g,
            p,
            q * 0.44,
            length,
            if front { 27. } else { 44. },
            beat * 0.55,
            ink,
        );
    }
    if !front {
        return;
    }
    for i in 0..28 {
        let u = (rnd(i) + t * 0.91).fract();
        let x = (rnd(i + 66) - 0.5) * (220. + 320. * u) + 22. * (u * 7. + i as f32).sin();
        let y = 135. - u * (285. + 150. * rnd(i + 58));
        let size = 2. + 6. * (u * PI).sin();
        g.glow(x, y, size * 1.6, size * 3., alpha(a, 0.82));
        g.polygon(
            &[
                (x - size, y),
                (x, y - size * 2.4),
                (x + size, y),
                (x, y + size),
            ],
            if i % 3 == 0 { c } else { b },
        );
    }
    g.glow(0., 103., 211., 65., alpha(b, 0.48));
    glint(g, (0., 0.), 176. * (1. - t).powi(4), -0.12, ink);
}
fn frost(g: &mut Canvas, t: f32, front: bool, ink: Ink) {
    let [a, b, c] = ink;
    let u = ease(t * 3.);
    if !front {
        g.glow(0., 0., 265., 277., alpha(b, 0.79));
        snow(g, (0., -54.), 146. + 37. * u, t * 0.54, alpha(a, 0.55));
        for i in -3i32..=3 {
            let q = i as f32 / 3.;
            let l = (270. + 112. * rnd((i + 7) as u32)) * (0.67 + 0.33 * u) * (1. - q.abs() * 0.19);
            crystal(g, (q * 87., 119.), q * 0.68, l, 36., ink);
        }
        return;
    }
    for i in -3i32..=3 {
        let q = i as f32 / 3.;
        let l = 42. + (49. + 65. * u) * q.abs() + 25. * rnd((i + 4) as u32);
        crystal(g, (q * 138., 153. - 24. * q.abs()), q * 0.7, l, 24., ink);
    }
    for i in 0..14 {
        let u = (rnd(i + 98) + 0.79 * t).fract();
        let p = ((rnd(i + 18) - 0.5) * 507., -267. + u * 427.);
        snow(
            g,
            p,
            (12. + 15. * rnd(i)) * (u * PI).sin(),
            u + 3. * rnd(i + 63),
            alpha(c, 0.85),
        );
    }
    glint(g, (-73., 63.), 132., -0.24, ink);
    glint(g, (148., -92.), 75., -0.32, ink);
}
fn storm(g: &mut Canvas, t: f32, front: bool, ink: Ink) {
    let [a, b, _] = ink;
    let seed = (t * 9.) as u32;
    let strength = 0.5 + 0.5 * (t * PI * 4.).cos().abs();
    let root = (81., -215.);
    let shoulder = (98., -50.);
    if !front {
        g.glow(0., -45., 230., 315., alpha(b, strength));
        for i in 0..6 {
            let angle = i as f32 * TAU / 6. + 0.18;
            let end = polar((0., -54.), (232., 206.), angle);
            bolt(g, (0., -65.), end, seed + 53 * i, 3. * strength, ink);
        }
        seal(g, t, ink, 121. + (t * 4.).sin().abs() * 89.);
        // Flash behind the face, then leap over the nearer shoulder.
        for i in 0..4 {
            let tip = ((i as f32 - 0.94) * 91., -254. - 84. * rnd(i + 14));
            bolt(
                g,
                tip,
                root,
                seed + i * 29,
                (2. + 3. * rnd(i)) * strength,
                ink,
            );
        }
        bolt(g, root, shoulder, seed * 7, 8.5 * strength, ink);
        bolt(g, root, (-92., -42.), seed + 17, 5. * strength, ink);
        return;
    }
    bolt(g, shoulder, (0., 65.), seed * 13, 6.6 * strength, ink);
    bolt(g, (-92., -42.), (0., 65.), seed * 11, 3.2 * strength, ink);
    g.glow(shoulder.0, shoulder.1, 57., 60., alpha(a, 0.46));
    for i in 0..5 {
        let end = ((i as f32 - 2.) * 89., 148. - 36. * rnd(i));
        bolt(g, (0., 65.), end, seed + i * 13, 3., ink);
    }
    g.glow(0., 42., 132., 71., alpha(a, 0.65));
    for j in 0..23 {
        let u = (rnd(j + 83) + 1.19 * t).fract();
        let k = TAU * rnd(j + 28);
        let d = 24. + u * (72. + 128. * rnd(j));
        let tr = Axis::new(polar((0., 65.), (d, d * 0.49), k), k, 1.);
        let l = 22. * (1. - u);
        tr.shape(
            g,
            [(-l, 0.), (0., -1.7), (l * 0.31, 0.), (0., 1.7)],
            alpha(ink[2], 1. - u),
        );
    }
    glint(g, (0., 56.), 148. * strength, 0., ink);
}
fn lotus(g: &mut Canvas, t: f32, front: bool, ink: Ink) {
    let [a, b, c] = ink;
    let u = 0.42 + 0.58 * ease(t * 1.8);
    if !front {
        g.glow(0., 0., 257., 234., alpha(a, 0.51));
        seal(g, t, ink, 181. + 42. * u);
        for i in -4..=4 {
            let q = i as f32 / 4.;
            let x = q * 147.;
            let reach = 324. - q.abs() * 148.;
            let w = 11. + 9. * (q * 3. + t * 6.).cos().abs();
            g.glow(x, 6., w, reach, alpha(b, 0.29));
        }
        petals(g, (0., 131.), 282. * u, u, false, ink);
        ring(
            g,
            (0., -34.),
            (98. + 40. * u, 98. + 40. * u),
            2.5,
            alpha(b, 0.79),
        );
        return;
    }
    petals(g, (0., 149.), 187. * u, u, true, ink);
    glint(g, (0., 134.), 171., 0., ink);
    motes(g, t, ink, 30, 200.);
    for i in 0..8 {
        let p = polar((0., 0.), (154., 98.), t * 1.35 + i as f32 * TAU / 8.);
        let q = (p.0, p.1 - 151. * t);
        star(g, q, 6., 13., c);
        g.glow(q.0, q.1, 24., 24., alpha(a, 0.52));
    }
}
fn aegis(g: &mut Canvas, t: f32, front: bool, ink: Ink) {
    let [a, b, c] = ink;
    let r = 169. + 20. * ease(t);
    if !front {
        seal(g, -t, ink, 174.);
        g.glow(0., -12., 255., 248., alpha(a, 0.58));
        ring(g, (0., -13.), (r, r), 6., a);
        for i in 0..8 {
            let k = i as f32 * PI * 0.25 + 0.64 * t;
            arc(g, (0., -13.), (r + 15., r + 15.), (k, 0.56), 4., b);
            star(g, polar((0., -13.), (r + 15., r + 15.), k), 9., 14., c);
        }
        return;
    }
    for i in -2i32..=2 {
        for j in -2i32..=2 {
            let p = (
                (i as f32 + 0.5 * (j & 1) as f32) * 66.,
                j as f32 * 57. - 14.,
            );
            let d = p.0.hypot(p.1);
            if d <= r && d > 74. {
                let q = 0.35 + 0.3 * (3. * PI * t + d * 0.037).cos();
                hex(g, p, 38., alpha(a, q * 0.27), alpha(c, q), 1.8);
            }
        }
    }
    let p = (97., 33. - 13. * (t * PI).sin());
    g.glow(p.0, p.1, 129., 136., 0x175883bd);
    shield(g, p, 100., ink);
    glint(g, (p.0 + 58., p.1 - 65.), 70., -0.13, ink);
}

fn eclipse(g: &mut Canvas, t: f32, front: bool, ink: Ink) {
    let [a, b, c] = ink;
    let r = 105. + 43. * (t * PI).sin();
    horizon(g, (0., 0.), r, t, front, ink);
    if !front {
        for i in 0..11 {
            let k = TAU * i as f32 / 11. + t * 1.2;
            let d = 1.1 * r + 34. * rnd(i);
            arc(
                g,
                (0., 0.),
                (d, d),
                (k, 0.25 + 0.7 * rnd(i + 17)),
                1.7 + 3. * rnd(i + 98),
                if i % 2 == 0 { a } else { b },
            );
        }
        return;
    }
    for i in 0..46 {
        let u = (rnd(i + 14) + t * 0.92).fract();
        let d = 79. + u * 246.;
        let k = TAU * rnd(i + 78) - 2.1 * u;
        let p = polar((0., 0.), (d, d * 0.7), k);
        let q = polar((0., 0.), (d + 17., d * 0.7 + 11.), k - 0.085);
        let w = (u * PI).sin();
        join(
            g,
            p,
            q,
            1. + 2.8 * w,
            alpha(if i % 3 == 0 { b } else { a }, w),
        );
        if i % 4 == 0 {
            star(g, p, 8. * w, 11. * w, c);
        }
    }
    glint(g, (-r * 1.42, r * 0.28), 72., -0.3, ink);
}
fn meteor(g: &mut Canvas, t: f32, front: bool, ink: Ink) {
    let [a, b, c] = ink;
    if !front {
        g.glow(0., 42., 234., 238., alpha(a, 0.52));
        let mut last = None;
        for i in 0..9 {
            let p = polar(
                (0., -5.),
                (205., 178.),
                t * 0.2 + TAU * (0.5 + i as f32 * 4. / 9.),
            );
            if let Some(q) = last {
                join(g, p, q, 1.6, alpha(b, 0.68));
            }
            star(g, p, 9., 16., c);
            last = Some(p);
        }
    }
    for i in 0..13 {
        if (i % 3 == 0) != front {
            continue;
        }
        let u = (0.95 + t * 1.72 + i as f32 * 0.381966).fract();
        let offset = if i == 0 {
            0.
        } else {
            (rnd(i + 68) - 0.5) * 346.
        };
        let x = offset + 141. - u * 170.;
        let y = -213. + u * (335. + 72. * rnd(i + 25));
        let r = if i == 0 { 28. } else { 10. + 11. * rnd(i) };
        let speed = (u * PI).sin();
        if u < 0.91 {
            comet(g, (x, y), 2.02, r * ease(u * 4.), 41. + speed * 132., ink);
        } else {
            let size = r * 3.6 * (1. - u) / 0.09;
            glint(g, (x, y), size, -0.13, ink);
        }
    }
    if front {
        burst(g, t, ink, 18);
        glint(g, (0., 0.), 167. * (1. - t).powi(3), -0.1, ink);
    }
}
fn thorn(g: &mut Canvas, t: f32, front: bool, ink: Ink) {
    let [a, b, c] = ink;
    if !front {
        g.glow(0., -14., 231., 264., 0x24ca9394);
        seal(g, t, ink, 167.);
    }
    let reach = 0.69 + 0.31 * ease(t * 2.);
    let stalk = |side: f32, i: f32, u: f32| {
        let angle = u * 4.4 + i * 0.78 + t * 0.8;
        let radius = 93. + i * 32.;
        let x = if front {
            (i * 0.3 + 0.48 - u * 0.9) * 213. + 36. * (u * 4. + t * 2.).sin()
        } else {
            radius * (angle.sin() * 0.41 + 0.86) + 21. * (u * 7. + i).cos()
        };
        (
            side * x,
            136. - u
                * reach
                * (if front {
                    162. + i * 28.
                } else {
                    316. + 44. * i
                }),
        )
    };
    for side in [-1., 1.] {
        for i in 0..if front { 2 } else { 3 } {
            let j = i as f32;
            let mut p = stalk(side, j, 0.);
            for n in 1..=22 {
                let u = n as f32 / 22.;
                let q = stalk(side, j, u);
                let w = 13. - u * 9.;
                join(g, p, q, w + 3., 0x083f3eff);
                join(g, p, q, w, 0x209773ff);
                join(g, (p.0 - 2., p.1), (q.0 - 2., q.1), w * 0.22, a);
                if n % 3 == 1 {
                    let k = side * if n % 2 == 0 { 1. } else { -1. };
                    g.polygon(&[p, q, (p.0 + k * (20. + 8. * rnd(n)), p.1 - 13.)], a);
                }
                if n % 7 == 2 {
                    leaf(
                        g,
                        p,
                        side * (0.81 + 0.3 * (u * 5.).sin()),
                        40.,
                        15.,
                        [0x138866ff, a, c],
                    );
                }
                p = q;
            }
            let r = if front { 14. } else { 22. };
            g.glow(p.0, p.1, r * 2.7, r * 2.7, alpha(b, 0.73));
            for l in 0..5 {
                let k = TAU * l as f32 * 0.2 + t;
                leaf(g, p, k, r, r * 0.75, [0xac2355ff, b, 0xffce92ff]);
            }
            star(g, p, 8., 9., c);
        }
    }
    if front {
        motes(g, t, ink, 14, 180.);
    }
}
fn blades(g: &mut Canvas, t: f32, front: bool, ink: Ink) {
    let [a, b, c] = ink;
    if !front {
        g.glow(0., 0., 237., 266., alpha(b, 0.51));
        seal(g, t, ink, 198.);
        for i in -4i32..=4 {
            let q = i as f32 / 4.;
            let k = q * 0.81;
            let h = 0.42 + 0.58 * ease((t - 0.12 * q.abs() + 0.1) * 3.7);
            let radius = 288. - h * 131.;
            let p = (k.sin() * radius * 1.4, -k.cos() * radius);
            let tr = Axis::new(p, k, 1.);
            // A pointed wake ends inside the texture. Parallax separates the
            // fine flying sparks from the larger, slower blade silhouettes.
            let tail = (307. - radius).clamp(69., 137.);
            for side in [-1., 1.] {
                tr.shape(
                    g,
                    [(0., -tail), (side * 14., -29.), (0., 64.)],
                    alpha(a, 0.21),
                );
                tr.shape(
                    g,
                    [
                        (side * 6., -tail * 0.81),
                        (side * 9., -22.),
                        (side * 6., 47.),
                    ],
                    alpha(c, 0.74),
                );
                for n in 0..3 {
                    let f = (rnd(((i + 4) * 4 + n) as u32) + 1.34 * t).fract();
                    let s = 1.5 + 3.5 * f;
                    let p = tr.p(side * (10. + f * 16.), 56. - f * (tail + 39.));
                    star(g, p, s, 2.2 * s, alpha(c, 1. - f));
                }
            }
            sword(g, p, k, 193. - q.abs() * 56., ink);
            star(g, tr.p(0., -65.), 5., 9., c);
        }
        return;
    }
    for i in [-1., 1.] {
        let p = (i * (141. - t * 22.), 57.);
        sword(g, p, i * 0.45, 186., ink);
        glint(g, (p.0 - i * 36., 135.), 69., 0., ink);
    }
    let d = 1. - t;
    glint(g, (0., 24.), 135. * d, 0., ink);
    g.glow(0., 0., 27. * d, 236., alpha(a, 0.59));
    burst(g, t, ink, 24);
}
fn tide(g: &mut Canvas, t: f32, front: bool, ink: Ink) {
    let [a, _, c] = ink;
    let u = ease(t * 1.4);
    if !front {
        g.glow(0., -12., 266., 238., alpha(a, 0.54));
        for i in 0..3 {
            let r = 132. + i as f32 * 33. + u * 33.;
            arc(g, (0., 120.), (r, r * 0.34), (PI, PI), 3.8, a);
        }
        wave(
            g,
            (-61. + u * 53., -38.),
            184. + 38. * u,
            -0.19 + t * 0.46,
            t,
            ink,
        );
        return;
    }
    wave(g, (112. - 31. * u, 43.), 125., 1.4 + t * 0.27, t, ink);
    wave(g, (-129. + 29. * u, 106.), 92., 0.15 + t * 0.3, t, ink);
    for i in 0..32 {
        let x = (rnd(i + 5) - 0.5) * 523.;
        let u = (rnd(i) + 0.69 * t).fract();
        let y = 133. - (u * PI).sin() * (149. + 221. * rnd(i + 91));
        let r = 3. + 6. * rnd(i + 38);
        let tr = Axis::new((x, y), x * 0.002 + u * 1.6 - 0.8, r);
        tr.shape(g, [(0., -2.2), (-1., 0.), (0., 1.), (1., 0.)], a);
        g.circle(x, y, r, alpha(c, 0.85));
    }
    glint(g, (0., 122.), 180., 0., ink);
}
fn butterflies(g: &mut Canvas, t: f32, front: bool, ink: Ink) {
    let [a, b, c] = ink;
    if !front {
        g.glow(0., -30., 222., 242., alpha(b, 0.53));
        for i in 0..2 {
            let r = 153. + 19. * i as f32;
            arc(
                g,
                (0., -51.),
                (r, r),
                (i as f32 * PI + t * 1.43, 5.1),
                2.4,
                a,
            );
        }
        butterfly(g, (0., -42.), t * 0.56 + 0.22, 5.6, -0.06, ink);
    }
    for i in 0..16 {
        let u = (i as f32 / 16. + t * 0.74).fract();
        let k = 3.12 * u * PI + 0.19 * i as f32;
        if (k.sin() > 0.) != front {
            continue;
        }
        let x = k.cos() * (109. + u * 89.);
        let y = 166. - u * 391.;
        let size = (0.45 + 0.54 * rnd(i + 66)) * (u * PI).sin().sqrt();
        g.glow(x, y, 49. * size, 40. * size, alpha(a, 0.52));
        butterfly(g, (x, y), u * 2. + rnd(i), size, k.cos() * 0.65, ink);
        if i % 2 == 0 {
            star(g, (x - 18., y + 19.), 5., 8., c);
        }
    }
    if front {
        motes(g, t, ink, 31, 193.);
        for i in 0..4 {
            let d = 89. + i as f32 * 29.;
            let k = TAU * t + i as f32 * PI / 2.;
            arc(
                g,
                (0., 137. - t * 78.),
                (d, d * 0.21),
                (k, 1.65),
                2.3,
                alpha(a, 0.86),
            );
            star(g, polar((0., 137. - t * 78.), (d, d * 0.21), k), 6., 12., c);
        }
    }
}
pub(super) fn draw(g: &mut Canvas, id: &str, stage: &str, t: f32, front: bool) {
    let ink = palette(id);
    match stage {
        "cast" if front => cast(g, id, t, ink),
        "flight" if front => flight(g, id, t, ink),
        "hit" => match id {
            "moon" => moon(g, t, front, ink),
            "blaze" => blaze(g, t, front, ink),
            "frost" => frost(g, t, front, ink),
            "storm" => storm(g, t, front, ink),
            "lotus" => lotus(g, t, front, ink),
            "aegis" => aegis(g, t, front, ink),
            "void" => eclipse(g, t, front, ink),
            "meteor" => meteor(g, t, front, ink),
            "thorn" => thorn(g, t, front, ink),
            "blade" => blades(g, t, front, ink),
            "tide" => tide(g, t, front, ink),
            "butterfly" => butterflies(g, t, front, ink),
            _ => {}
        },
        _ => {}
    }
}
