//! Stage ornaments. Each frame can be drawn directly, including a backwards seek.
use super::{hsla, rgba, seeded, Canvas, Particle};

const WIDTH: f64 = 1920.;
type Point = (f32, f32);

/// A local drawing frame. Rotate and scale once per ornament, not once per vertex.
fn pose(x: f32, y: f32, scale: f32, angle: f32) -> impl Fn(f32, f32) -> Point {
    let (sin, cos) = angle.sin_cos();
    let (s, c) = (sin * scale, cos * scale);
    move |u, v| (x + u * c - v * s, y + u * s + v * c)
}

fn stroke(g: &mut Canvas, a: Point, b: Point, width: f32, color: u32) {
    g.line(a.0, a.1, b.0, b.1, width, color);
}

fn outline(g: &mut Canvas, path: &[Point], width: f32, color: u32) {
    let mut prev = path[path.len() - 1];
    for &next in path {
        stroke(g, prev, next, width, color);
        prev = next;
    }
}

fn bat(g: &mut Canvas, x: f32, y: f32, s: f32, flap: f32, shade: f32) {
    // Sample a single quadratic wing, then reflect its outline without a seam.
    let quad = |a: Point, b: Point, c: Point, t: f32| {
        let (u, v, w) = ((1. - t).powi(2), 2. * t * (1. - t), t * t);
        (u * a.0 + v * b.0 + w * c.0, u * a.1 + v * b.1 + w * c.1)
    };
    let shoulder = (0.22, -0.24);
    let apex = (0.58, -0.58 - flap * 0.55);
    let tip = (1.32, 0.06 - flap * 0.46);
    let joint = (0.72, 0.34);
    let hip = (0.24, 0.38);
    let mut path = [(x, y); 30];
    path[0].1 -= s * 0.28;
    path[15].1 += s * 0.22;
    for j in 1..15 {
        let (u, v) = match j {
            1 => (0.14, -0.46),
            2..=8 => quad(shoulder, apex, tip, (j - 2) as f32 / 6.),
            9..=11 => quad(tip, (0.92, 0.14), joint, (j - 8) as f32 / 3.),
            _ => quad(joint, (0.46, 0.16), hip, (j - 11) as f32 / 3.),
        };
        path[j] = (x + s * u, y + s * v);
        path[30 - j] = (x - s * u, y + s * v);
    }
    g.polygon(&path, rgba(38, 28, 50, 0.82 + shade * 0.16));
    let rim = rgba(178, 156, 220, 0.36 + shade * 0.18);
    for wing in [&path[2..=8], &path[22..=28]] {
        for edge in wing.windows(2) {
            stroke(g, edge[0], edge[1], (s * 0.055).max(1.), rim);
        }
    }
    if s > 16. {
        for dir in [-1., 1.] {
            g.circle(x + dir * s * 0.07, y - s * 0.1, s * 0.045, 0xff6060d9);
        }
    }
}

fn butterfly(g: &mut Canvas, x: f32, y: f32, s: f32, angle: f32, flap: f32, hue: f32) {
    let at = pose(x, y, s, angle);
    g.glow(x, y, s * 2.1, s * 2.1, hsla(hue, 95., 81., 0.32));
    let upper = hsla(hue, 94., 82., 0.88);
    let lower = hsla(hue + 14., 90., 74., 0.78);
    let body = hsla(hue, 45., 24., 0.85);
    for dir in [-1., 1.] {
        let axis = dir * flap;
        let (u, v) = at(axis * 0.56, -0.22);
        g.ellipse(u, v, s * 0.68 * flap, s * 0.42, angle - dir * 0.38, upper);
        let (u, v) = at(axis * 0.42, 0.34);
        g.ellipse(u, v, s * 0.46 * flap, s * 0.31, angle + dir * 0.34, lower);
        let (u, v) = at(axis * 0.48, -0.24);
        g.ellipse(
            u,
            v,
            s * 0.28 * flap,
            s * 0.14,
            angle - dir * 0.38,
            0xffffff73,
        );
        if s > 12. {
            let (u, v) = at(axis * 0.95, -0.47);
            g.circle(u, v, s * 0.065 * flap, 0xf4fbffcc);
            stroke(g, at(0., -0.28), at(dir * 0.14, -0.61), s * 0.04, body);
        }
    }
    stroke(g, at(0., -0.38), at(0., 0.4), (s * 0.1).max(1.6), body);
}

fn lantern(g: &mut Canvas, x: f32, y: f32, s: f32, angle: f32, flick: f32) {
    let at = pose(x, y, s, angle);
    let halo = s * 2.7 * flick;
    g.glow(x, y, halo, halo, 0xff983a73);
    g.polygon(
        &[
            at(-0.52, -0.85),
            at(-0.27, -0.93),
            at(0., -0.95),
            at(0.27, -0.93),
            at(0.52, -0.85),
            at(0.56, -0.38),
            at(0.54, -0.06),
            at(0.48, 0.28),
            at(0.36, 0.62),
            at(-0.36, 0.62),
            at(-0.48, 0.28),
            at(-0.54, -0.06),
            at(-0.56, -0.38),
        ],
        0xffb44cff,
    );
    // A warm paper shade, folded side panels and a narrow dark lip around the flame.
    g.polygon(
        &[
            at(-0.48, 0.28),
            at(-0.54, -0.06),
            at(0.54, -0.06),
            at(0.48, 0.28),
            at(0.36, 0.62),
            at(-0.36, 0.62),
        ],
        0xe5782aff,
    );
    for side in [-1., 1.] {
        g.polygon(
            &[
                at(side * 0.52, -0.85),
                at(side * 0.56, -0.38),
                at(side * 0.54, -0.06),
                at(side * 0.48, 0.28),
                at(side * 0.36, 0.62),
                at(side * 0.22, 0.62),
                at(side * 0.31, -0.91),
            ],
            0xb436234a,
        );
    }
    let (u, v) = at(0., -0.62);
    g.glow(u, v, s * 0.82, s * 0.95, 0xfff5c6ea);
    let (u, v) = at(0., 0.42);
    g.glow(u, v, s * 0.68, s * 0.82, 0xffc348cc);
    g.circle(u, v, s * 0.14 * flick, 0xfff8dce6);
    stroke(g, at(-0.34, 0.61), at(0.34, 0.61), s * 0.06, 0xab4726df);
}

fn meteor(g: &mut Canvas, x: f32, y: f32, size: f32, depth: f32, fade: f32) {
    let length = (140. + depth * 180.) * size;
    let radius = (1.3 + depth * 1.4) * size;
    // Nested tapered strokes keep the tail continuous at subpixel preview sizes.
    let at = |u: f32, v: f32| {
        (
            x + 0.88 * length * u + 0.48 * radius * v,
            y - 0.48 * length * u + 0.88 * radius * v,
        )
    };
    for (end, width, alpha) in [
        (1., 1.6, 0.2),
        (0.84, 1.35, 0.32),
        (0.65, 1.15, 0.4),
        (0.45, 1., 0.56),
    ] {
        g.polygon(
            &[at(0., -width), at(end, 0.), at(0., width)],
            rgba(159, 211, 255, alpha * fade),
        );
    }
    g.polygon(
        &[at(0., -0.82), at(0.32, 0.), at(0., 0.82)],
        rgba(255, 250, 232, 0.82 * fade),
    );
    g.glow(
        x,
        y,
        14. * size,
        14. * size,
        rgba(180, 225, 255, 0.88 * fade),
    );
    g.circle(x, y, radius * 1.18, rgba(255, 255, 244, 0.95 * fade));
}

pub(super) fn paint(g: &mut Canvas, p: &Particle<'_>) {
    let [a, b, c, d] = p.seed;
    let (t, i, wind) = (f64::from(p.t), p.i as f64, f64::from(p.wind));
    let (size, depth) = (p.size, f64::from(c));
    // Keep the original fractional phase through large frame numbers and negative drift.
    let span = f64::from(p.y1 - p.y0);
    let vertical = |speed: f64| (f64::from(b) * span + t * speed).rem_euclid(span) as f32;
    let drift = |speed: f64, wave: f64, pad: f64| {
        ((f64::from(a) * WIDTH + t * speed + wave).rem_euclid(WIDTH + pad * 2.) - pad) as f32
    };
    let spin = |rate: f64| (i + t * if d > 0.5 { rate } else { -rate }) as f32;
    match p.kind {
        "matrix" => {
            let x = ((f64::from(a) * WIDTH / 28.).floor() * 28. + 14.) as f32;
            let period = span + 320.;
            let y = p.y0
                + (f64::from(b) * period + t * (10. + depth * 14.)).rem_euclid(period) as f32
                - 160.;
            let count = 6 + (d * 6.) as usize;
            let step = 16. * size;
            for k in 0..count {
                let alpha = (1. - k as f32 / count as f32) * (0.55 + c * 0.4);
                let (width, color) = if k == 0 {
                    (3.5 * size, rgba(215, 255, 235, alpha))
                } else {
                    (2. * size, rgba(42, 242, 152, alpha * 0.78))
                };
                let top = y - k as f32 * step;
                if k > 0 && (p.i + k).is_multiple_of(3) {
                    // Code cells alternate a zero with the original narrow light trails.
                    let mid = top + step * 0.34;
                    let (rx, ry) = (size * 2.6, size * 4.4);
                    outline(
                        g,
                        &[
                            (x - rx, mid - ry),
                            (x + rx, mid - ry),
                            (x + rx, mid + ry),
                            (x - rx, mid + ry),
                        ],
                        size * 1.55,
                        color,
                    );
                    continue;
                }
                g.line(
                    x,
                    top + width * 0.5,
                    x,
                    top + step * 0.68 - width * 0.5,
                    width,
                    color,
                );
                if k == 0 {
                    g.glow(
                        x,
                        top + step * 0.34,
                        step * 0.58,
                        step,
                        rgba(90, 255, 196, alpha * 0.32),
                    );
                    stroke(
                        g,
                        (x - size * 3., top + size * 3.5),
                        (x, top + size * 1.5),
                        1.8 * size,
                        color,
                    );
                    stroke(
                        g,
                        (x - size * 3., top + size * 10.),
                        (x + size * 3., top + size * 10.),
                        1.8 * size,
                        color,
                    );
                }
            }
        }
        "note" => {
            let x = drift(wind * 6., (t * 0.03 + i).sin() * 44., 0.);
            let y = p.y1 - vertical(0.9 + depth * 0.9);
            let r = (6. + c * 5.) * size;
            let angle = (t * 0.04 + i).sin() as f32 * 0.18;
            let at = pose(x, y, r, angle);
            let color = if d > 0.5 {
                rgba(255, 214, 120, 0.5 + c * 0.4)
            } else {
                rgba(176, 220, 255, 0.5 + c * 0.4)
            };
            g.ellipse(x, y, r * 0.85, r * 0.6, angle - 0.35, color);
            let width = (2.2 * size).max(1.2);
            stroke(g, at(0.65, -0.1), at(0.65, -2.7), width, color);
            g.polygon(
                &[
                    at(0.56, -2.83),
                    at(1.67, -2.34),
                    at(1.84, -2.06),
                    at(1.86, -1.64),
                    at(1.55, -1.98),
                    at(0.58, -2.32),
                ],
                color,
            );
        }
        "bat" => {
            let dir = if wind < 0. { -1. } else { 1. };
            let x = ((f64::from(a) * (WIDTH + 300.) + t * (5.2 + depth * 4.5) * dir)
                .rem_euclid(WIDTH + 300.)
                - 150.) as f32;
            let y = p.y0
                + (f64::from(b) * span * 0.72 + (t * 0.08 + i * 1.9).sin() * 58.).rem_euclid(span)
                    as f32;
            bat(
                g,
                x,
                y,
                (16. + c * 18.) * size,
                (t * 0.36 + i * 2.1).sin() as f32,
                d,
            );
        }
        "butterfly" => {
            let x = drift(wind * 6., (t * 0.035 + i * 1.7).sin() * 95., 80.);
            let y = p.y0
                + (f64::from(b) * span + (t * 0.028 + i).cos() * 65. - t * 0.45).rem_euclid(span)
                    as f32;
            let flap = 0.26 + 0.74 * (t * 0.24 + i * 1.4).sin().abs() as f32;
            let angle = (t * 0.04 + i).sin() as f32 * 0.35;
            butterfly(
                g,
                x,
                y,
                (12. + c * 10.) * size,
                angle,
                flap,
                195. + (d * 78.).round(),
            );
        }
        "spores" => {
            let x = drift(wind * 7. + 1.2, (t * 0.018 + i).sin() * 68., 60.);
            let y = p.y1 - vertical(0.45 + depth * 0.65);
            let pulse = 0.38 + 0.62 * (t * 0.045 + i * 1.5).sin().abs() as f32;
            let r = (4.2 + c * 6.5) * size;
            g.glow(x, y, r * 3.4, r * 3.4, rgba(69, 232, 155, pulse * 0.58));
            g.glow(x, y, r * 1.85, r * 1.85, rgba(161, 255, 202, pulse * 0.68));
            g.circle(x, y, (r * 0.46).max(1.2), rgba(242, 255, 244, pulse * 0.92));
        }
        "confetti" => {
            const COLORS: [u32; 6] = [
                0xff5c7aff, 0xffd166ff, 0x56e39fff, 0x62b6ffff, 0xc78cffff, 0xff9f5aff,
            ];
            let x = drift(wind * 9., (t * 0.045 + i * 1.7).sin() * 72., 60.);
            let y = p.y0 + vertical(2.6 + depth * 2.2);
            let flip = (t * 0.16 + i).sin().abs() as f32;
            let h = 0.15 + 0.24 * flip;
            let at = pose(x, y, (10. + c * 11.) * size, spin(0.09));
            let strip = |v| [at(-0.5, -h), at(0.5, -h), at(0.5, v), at(-0.5, v)];
            g.polygon(&strip(h), COLORS[(d * 6.) as usize % 6]);
            if flip > 0.74 {
                g.polygon(&strip(-0.3 * h), 0xffffff52);
            }
        }
        "lantern" => {
            let x = drift(wind * 4., (t * 0.02 + i * 1.9).sin() * 52., 80.);
            let y = p.y1 - vertical(0.65 + depth * 0.85);
            let flick = 0.86 + 0.14 * (t * 0.12 + i * 2.7).sin() as f32;
            lantern(
                g,
                x,
                y,
                (16. + c * 22.) * size,
                (t * 0.03 + i).sin() as f32 * 0.09,
                flick,
            );
        }
        "rune" => {
            let x = drift(wind * 3., (t * 0.022 + i * 2.1).sin() * 42., 60.);
            let y = p.y1 - vertical(0.48 + depth * 0.65);
            let s = (12. + c * 14.) * size;
            let pulse = 0.35 + 0.65 * (t * 0.05 + i * 1.7).sin().abs() as f32;
            let warm = d > 0.48;
            let tint = |alpha| {
                if warm {
                    rgba(255, 214, 122, alpha)
                } else {
                    rgba(116, 232, 255, alpha)
                }
            };
            let angle = (i + t * if warm { 0.018 } else { -0.018 }) as f32;
            let at = pose(x, y, s, angle);
            let width = (s * 0.09).max(1.4);
            let ink = tint(pulse * 0.88);
            g.fog(x, y, s * 2.1, tint(pulse * 0.34));
            g.ring(x, y, s, width, ink);
            outline(
                g,
                &[at(0., -0.78), at(0.78, 0.), at(0., 0.78), at(-0.78, 0.)],
                width,
                ink,
            );
            if s > 18. {
                for (u, v) in [(0., 1.), (0., -1.), (1., 0.), (-1., 0.)] {
                    stroke(
                        g,
                        at(0.88 * u, 0.88 * v),
                        at(1.15 * u, 1.15 * v),
                        width * 0.7,
                        ink,
                    );
                }
                g.ring(x, y, s * 0.37, width * 0.43, tint(pulse * 0.7));
            }
            g.circle(x, y, (s * 0.14).max(1.5), rgba(255, 252, 240, pulse * 0.92));
        }
        "thunder_spark" => {
            // The flash uses a separate clock, independent of scene line and layer.
            let tick = (t * 0.42).floor() + i * 11.;
            if seeded(tick, 601.) <= 0.42 {
                return;
            }
            let x = drift(wind * 6., (f64::from(seeded(tick, 602.)) - 0.5) * 260., 0.);
            let y = p.y0
                + (f64::from(b) * span + (f64::from(seeded(tick, 603.)) - 0.5) * 180.)
                    .rem_euclid(span) as f32;
            let s = (16. + c * 28.) * size;
            let at = pose(x, y, s, seeded(tick, 604.) * std::f32::consts::TAU);
            let (mut prev, mut offset) = ((x, y), 0.);
            g.glow(x, y, s * 1.4, s * 1.4, 0x88d2ff8c);
            for seg in 1..=3 {
                offset += (seeded(tick * 7. + f64::from(seg), 605.) - 0.5) * 0.65;
                let next = at(seg as f32 * 0.48, offset);
                stroke(g, prev, next, s * 0.19, 0x70bcff5c);
                stroke(g, prev, next, (s * 0.09).max(1.8), 0xdcf8fff0);
                if seg == 2 && s > 18. {
                    let dir = if d > 0.5 { 1. } else { -1. };
                    let fork = at(1.12, offset + dir * 0.27);
                    stroke(g, next, fork, s * 0.052, 0xc0ecffe0);
                    stroke(
                        g,
                        fork,
                        at(1.44, offset + dir * 0.32),
                        s * 0.032,
                        0x94daffb0,
                    );
                }
                prev = next;
            }
        }
        "meteor" => {
            let cycle = 75. + depth * 65.;
            // The shortest cycle still takes over 26 frames to reach its midpoint.
            let phase = (t + i * 29.7).rem_euclid(cycle) / 26.;
            if phase >= 1. || phase <= 0. {
                return;
            }
            let x = (f64::from(a) * (WIDTH + 300.) + 120. - phase * (520. + depth * 460.)) as f32;
            let y =
                (f64::from(b) * (1080. * 0.58) - 40. + phase * (260. + f64::from(d) * 210.)) as f32;
            meteor(
                g,
                x,
                y,
                size,
                c,
                (phase * std::f64::consts::PI).sin() as f32,
            );
        }
        "talisman" => {
            let x = drift(wind * 8., (t * 0.045 + i * 1.9).sin() * 86., 60.);
            let y = p.y0 + vertical(1.8 + depth * 1.8);
            let w = (12. + c * 7.) * size;
            let twist = (t * 0.08 + i * 1.7).cos().abs().max(0.22) as f32;
            let at = pose(x, y, w, (t * 0.04 + i).sin() as f32 * 0.55);
            let rect = |u: f32, v: f32| [at(-u, -v), at(u, -v), at(u, v), at(-u, v)];
            let ink = 0x9c221eff;
            let width = (w * 0.085).max(1.);
            g.polygon(&rect(0.5 * twist, 1.3), 0xf4cf66ff);
            let border = rect(0.36 * twist, 1.092);
            for side in [0, 2] {
                stroke(g, border[side], border[side + 1], width, ink);
                stroke(
                    g,
                    border[side + 1],
                    border[(side + 2) % 4],
                    width * twist,
                    ink,
                );
            }
            let sign = |u: f32, v| at(u * twist, v);
            let brush = width * (0.35 + twist * 0.65);
            for (u, v) in [(0.18, -0.8), (0.24, -0.54), (0.19, 0.37)] {
                stroke(g, sign(-u, v + 0.04), sign(u, v - 0.04), brush, ink);
            }
            let glyph = [
                sign(0., -0.9),
                sign(0., -0.4),
                sign(-0.2, -0.12),
                sign(0.2, -0.21),
                sign(-0.12, 0.16),
                sign(0.12, 0.12),
                sign(0., 0.62),
                sign(-0.18, 0.84),
            ];
            for path in glyph.windows(2) {
                stroke(g, path[0], path[1], brush, ink);
            }
            stroke(g, sign(0., 0.57), sign(0.18, 0.78), brush, ink);
        }
        "gold_coin" => {
            let x = drift(wind * 7., (t * 0.05 + i).sin() * 32., 40.);
            let y = p.y0 + vertical(5.2 + depth * 4.2);
            let r = (9. + c * 7.) * size;
            let flip = (t * 0.18 + i * 2.3).cos() as f32;
            let angle = spin(0.06);
            let rx = r * flip.abs().max(0.2);
            let rim = (r * 0.08).max(0.5);
            let face = if flip > 0. { 0xffd85cff } else { 0xd69824ff };
            g.ellipse(x, y, rx + rim, r + rim, angle, 0xfff5bdff);
            g.ellipse(x, y, (rx - rim).max(0.), r - rim, angle, face);
            if flip.abs() > 0.45 {
                let at = pose(x, y, r, angle);
                let u = 0.22 * flip.abs();
                g.polygon(
                    &[at(-u, -0.22), at(u, -0.22), at(u, 0.22), at(-u, 0.22)],
                    0x82500a8c,
                );
                stroke(g, at(-u, 0.25), at(u, 0.25), rim, 0xfffadaad);
            }
        }
        "glass_shard" => {
            let x = drift(wind * 12. + 2.5, (t * 0.06 + i).sin() * 40., 50.);
            let y = p.y0 + vertical(4.6 + depth * 4.5);
            let s = (10. + c * 18.) * size;
            let glint = 0.55 + 0.45 * (t * 0.16 + i * 2.9).sin().abs() as f32;
            let at = pose(x, y, s, spin(0.11));
            let shard = [
                at(-0.8, -0.18),
                at(0.15, -0.65),
                at(0.95, 0.25),
                at(-0.25, 0.42),
            ];
            g.polygon(&shard, rgba(218, 244, 255, 0.32 + glint * 0.48));
            g.polygon(
                &[shard[1], shard[2], shard[3]],
                rgba(100, 184, 255, glint * 0.32),
            );
            outline(
                g,
                &shard,
                (s * 0.08).max(1.),
                rgba(255, 255, 255, 0.72 + glint * 0.25),
            );
        }
        "ink_petal" => {
            let x = drift(wind * 10. - 2.6, (t * 0.045 + i * 1.6).sin() * 58., 50.);
            let y = p.y0 + vertical(1.8 + depth * 1.9);
            let s = (9. + c * 9.) * size;
            let angle = (t * 0.065 + i * 1.3) as f32;
            let rim = (s * 0.055).max(0.5);
            let color = if d > 0.4 { 0x1a1222eb } else { 0x401020e6 };
            g.ellipse(x, y, s + rim, s * 0.48 + rim, angle, 0xdc385c94);
            g.ellipse(x, y, s - rim, s * 0.48 - rim, angle, color);
            let at = pose(x, y, s, angle);
            g.polygon(
                &[
                    at(-0.94, 0.),
                    at(-0.15, -0.12),
                    at(0.68, 0.08),
                    at(-0.18, 0.02),
                ],
                0xeb426073,
            );
            stroke(g, at(-0.67, -0.19), at(-0.28, -0.29), s * 0.058, 0xf86f946e);
        }
        "maple" => {
            const COLORS: [u32; 4] = [0xd62828ff, 0xe84a28ff, 0xc41e3aff, 0xf07138ff];
            let x = drift(wind * 9. + 1.8, (t * 0.038 + i * 2.2).sin() * 76., 60.);
            let y = p.y0 + vertical(2. + depth * 1.8);
            let s = (11. + c * 11.) * size;
            let at = pose(x, y, s, spin(0.055));
            let leaf = [
                at(0., -1.),
                at(0.16, -0.59),
                at(0.32, -0.72),
                at(0.23, -0.18),
                at(0.53, -0.48),
                at(0.56, -0.31),
                at(0.96, -0.4),
                at(0.81, -0.1),
                at(0.98, -0.02),
                at(0.46, 0.28),
                at(0.62, 0.51),
                at(0.12, 0.4),
                at(0., 0.46),
                at(-0.12, 0.4),
                at(-0.62, 0.51),
                at(-0.46, 0.28),
                at(-0.98, -0.02),
                at(-0.81, -0.1),
                at(-0.96, -0.4),
                at(-0.56, -0.31),
                at(-0.53, -0.48),
                at(-0.23, -0.18),
                at(-0.32, -0.72),
                at(-0.16, -0.59),
            ];
            g.polygon(&leaf, COLORS[(d * 4.) as usize % 4]);
            stroke(
                g,
                at(0., -0.72),
                at(0., 0.97),
                (s * 0.065).max(0.8),
                0xffb451cc,
            );
            for side in [-1., 1.] {
                stroke(
                    g,
                    at(0., 0.24),
                    at(side * 0.64, -0.18),
                    s * 0.05,
                    0xffb451a0,
                );
            }
        }
        _ => {}
    }
}
