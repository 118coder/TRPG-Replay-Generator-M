//! Stage weather in logical 1920 × 1080 coordinates. Motion is evaluated at
//! the requested frame so preview, scrubbing and export share the same path.
use super::{hsla, rgba, Canvas, Particle};

const WIDTH: f32 = 1920.;
const HEIGHT: f32 = 1080.;

// Keep fractional offsets even after long, high-speed or reverse playback.
// floor also wraps negative wind correctly without a floating-point remainder.
#[inline]
fn wrap(distance: f64, span: f32) -> f32 {
    let period = f64::from(span);
    (distance - (distance / period).floor() * period) as f32
}

#[inline]
fn travel(start: f32, time: f32, speed: f64, span: f32) -> f32 {
    wrap(f64::from(start) + f64::from(time) * speed, span)
}

pub(super) fn paint(g: &mut Canvas, p: &Particle<'_>) {
    let [a, b, c, d] = p.seed;
    let (i, t, z) = (p.i as f32, p.t, p.size);
    let (wind, depth) = (f64::from(p.wind), f64::from(c));
    let span = p.y1 - p.y0;
    let x0 = a * WIDTH;
    let along = |start, speed, width| travel(start, t, speed, width);
    let fall = |speed| p.y0 + along(b * span, speed, span);
    let rise = |speed| p.y1 - along(b * span, speed, span);
    let spin = |rate: f32| i + t * if d > 0.5 { rate } else { -rate };

    match p.kind {
        "rain" | "rain_s" | "rain_m" | "rain_l" => {
            let x = along(a * (WIDTH + 400.), wind * 70. + 50., WIDTH + 400.) - 200.;
            let y = fall(34. + depth * 22.);
            let len = (26. + c * 30.) * z;
            let width = if p.kind == "rain_l" { 2. } else { 1.4 } * z;
            g.line(
                x,
                y,
                x - len * 0.28,
                y + len,
                width,
                rgba(176, 204, 230, 0.2 + d * 0.3),
            );
        }
        "snow" | "snow_s" | "snow_m" | "snow_l" => {
            let drift = (t * 0.01 * (0.6 + c) + i).sin() * 40. * z;
            let x = along(x0 + drift, wind * 12., WIDTH);
            let y = fall((0.9 + depth * 1.6) * 1.6);
            g.circle(
                x,
                y,
                (1.4 + c * 3.2) * z,
                rgba(246, 249, 252, 0.3 + d * 0.5),
            );
        }
        "sakura" | "petal" | "leaf" => {
            let x = along(x0 + (t * 0.02 + i).sin() * 60., wind * 10., WIDTH);
            let y = fall((1.2 + depth) * 1.5);
            let (radius, palette) = match p.kind {
                "sakura" => (11., [0xffb7d5_u32, 0xff9cc4, 0xffd3e4]),
                "leaf" => (15., [0xe0a040, 0xc9802e, 0xb8702a]),
                _ => (11., [0xf7c6d9, 0xf4d6e6, 0xefc3cf]),
            };
            let color = (palette[p.i % 3] << 8) | rgba(0, 0, 0, 0.55 + d * 0.4);
            let r = radius * z;
            g.ellipse(x, y, r, r * 0.48, spin(0.05), color);
        }
        "ember" | "magic" => {
            let x = x0 + (t * 0.03 + i).sin() * 50.;
            let y = rise(1.5 + depth * 2.);
            let r = (1.6 + c * 2.6) * z;
            let (h, s) = if p.kind == "ember" {
                (18. + d * 18., 100.)
            } else {
                (d * 360., 85.)
            };
            let l = 60. + a * 15.;
            let alpha = 0.4 + d * 0.5;
            // A linear radial falloff averages 1/3 over the disk. Keep the
            // old halo's total light while softening its hard outer edge.
            g.fog(x, y, r * 3.4, hsla(h, s, l, alpha * 0.84));
            g.circle(x, y, r, hsla(h, s, l + 14., alpha));
        }
        "feather" => {
            let drift = (t * 0.025 + i * 1.3).sin() * 85.;
            let x = along(x0 + drift, wind * 9., WIDTH + 200.) - 100.;
            let y = fall(0.9 + depth * 0.85);
            let angle = (t * 0.03 + i).sin() * 0.55 + if d > 0.5 { 0.2 } else { -0.2 };
            let r = (16. + c * 12.) * z;
            g.ellipse(
                x,
                y,
                r,
                r * 0.34,
                angle,
                rgba(246, 250, 255, 0.48 + d * 0.4),
            );
            let (sin, cos) = angle.sin_cos();
            let (dx, dy) = (r * cos, r * sin);
            g.line(
                x - dx * 1.1,
                y - dy * 1.1,
                x + dx * 0.9,
                y + dy * 0.9,
                (1.3 * z).max(1.),
                rgba(205, 222, 245, 0.35 + d * 0.35),
            );
        }
        "blood" => {
            let x = along(a * (WIDTH + 400.), wind * 75. + 56., WIDTH + 400.) - 200.;
            let y = fall(38. + depth * 24.);
            let len = (24. + c * 34.) * z;
            let tip = (x - len * 0.26, y + len);
            let color = rgba(180 + (d * 55.).round() as u8, 22, 34, 0.35 + d * 0.42);
            g.line(x, y, tip.0, tip.1, (1.6 + c * 1.2) * z, color);
            if d > 0.65 {
                g.circle(tip.0, tip.1, 1.7 * z, rgba(255, 96, 108, 0.35 + d * 0.35));
            }
        }
        "snow_crystal" => {
            let drift = (t * 0.014 + i).sin() * 52. * z;
            let x = along(x0 + drift, wind * 10., WIDTH);
            let y = fall(0.75 + depth * 1.1);
            crystal(g, x, y, (9. + c * 12.) * z, spin(0.02), z, d);
        }
        "dandelion" => {
            let drift = (t * 0.018 + i * 1.1).sin() * 70.;
            let x = along(x0 + drift, wind * 8., WIDTH + 120.) - 60.;
            let y = rise(0.6 + depth * 0.85);
            let angle = (t * 0.02 + i).sin() * 0.35;
            dandelion(g, x, y, (9. + c * 11.) * z, angle, z, d);
        }
        "ash" => {
            let drift = (t * 0.03 + i * 2.1).sin() * 44.;
            let x = along(x0 + drift, wind * 11. + 1.4, WIDTH + 100.) - 50.;
            let y = fall(1.2 + depth * 1.8);
            let r = (3.5 + c * 6.5) * z;
            let color = if d > 0.82 {
                g.fog(x, y, r * 2.1, rgba(220, 76, 34, 0.59));
                g.fog(x, y, r, rgba(255, 168, 84, 0.64));
                0xffd59aff
            } else {
                rgba(
                    132 + (c * 55.).round() as u8,
                    126 + (c * 50.).round() as u8,
                    124 + (c * 45.).round() as u8,
                    0.38 + d * 0.42,
                )
            };
            let ry = r * (0.35 + 0.35 * (t * 0.09 + i).sin().abs());
            g.ellipse(x, y, r, ry, spin(0.05), color);
        }
        "bubble" => {
            let drift = (t * 0.026 + i * 1.6).sin() * 58.;
            let x = along(x0 + drift, wind * 5., WIDTH + 120.) - 60.;
            let y = rise(0.75 + depth * 1.15);
            let r = (9. + c * 22.) * z * (0.92 + 0.08 * (t * 0.08 + i).sin());
            let hue = 185. + (d * 125.).round();
            // The offset glint, tinted inner band and hairline rim approximate
            // the old off-centre multi-stop gradient with bounded primitives.
            g.circle(x, y, r, hsla(hue, 80., 82., 0.08));
            g.fog(
                x - r * 0.28,
                y - r * 0.30,
                r * 0.58,
                rgba(255, 255, 255, 0.21),
            );
            g.ring(x, y, r * 0.88, r * 0.17, hsla(hue + 40., 92., 84., 0.23));
            g.ring(x, y, r, (r * 0.07).max(1.), hsla(hue, 90., 88., 0.52));
            g.ellipse(
                x - r * 0.34,
                y - r * 0.34,
                r * 0.22,
                r * 0.11,
                -0.75,
                rgba(255, 255, 255, 0.78),
            );
        }
        "snow_storm" => {
            let dx = if wind >= 0. {
                10. + wind * 8.
            } else {
                -10. + wind * 8.
            };
            let x = along(x0, dx * (0.9 + depth * 0.8), WIDTH + 80.) - 40.;
            let y = fall(9. + depth * 7.);
            let r = (2.4 + c * 4.2) * z;
            g.line(
                x,
                y,
                x - dx as f32 * 1.15,
                y - 14. * z,
                (r * 0.65).max(1.),
                rgba(232, 246, 255, 0.32 + d * 0.42),
            );
            g.circle(x, y, r, rgba(255, 255, 255, 0.65 + d * 0.35));
        }
        "firefly" => {
            let x = x0 + (t * 0.013 * (0.7 + c) + i * 1.7).sin() * 140.;
            let sway = (t * 0.017 * (0.6 + d) + i).cos() * 70.;
            let y = p.y0 + wrap(f64::from(b * span + sway), span);
            let alpha = 0.12 + 0.88 * (t * 0.05 * (0.6 + c) + i).sin().abs();
            g.fog(x, y, 9. * z, rgba(214, 255, 150, alpha));
            g.circle(x, y, 2.6 * z, rgba(240, 255, 200, alpha));
        }
        "sparkle" | "star" => {
            let y = p.y0 + b * span;
            let alpha = 0.1 + 0.9 * (t * 0.09 * (0.6 + c) + i).sin().abs();
            let r = if p.kind == "star" { 2.2 } else { 3.4 } * z * (0.6 + d * 0.8);
            let color = rgba(255, 250, 225, alpha);
            g.line(x0 - r * 2.6, y, x0 + r * 2.6, y, 1.6, color);
            g.line(x0, y - r * 2.6, x0, y + r * 2.6, 1.6, color);
            g.circle(x0, y, r * 0.7, rgba(255, 255, 255, alpha));
        }
        "smoke" => {
            // Smoke crosses the full frame, including the original overscan.
            let x = along(x0 + (t * 0.01 + i).sin() * 90., wind * 6., WIDTH + 500.) - 250.;
            let y = HEIGHT + 200. - along(b * (HEIGHT + 400.), 1.1 + depth, HEIGHT + 400.);
            g.fog(
                x,
                y,
                (140. + c * 200.) * z,
                rgba(190, 195, 205, 0.16 * (0.5 + a * 0.5)),
            );
        }
        "light" => {
            let x = along(x0, 14. * (0.4 + f64::from(b)), WIDTH + 400.) - 200.;
            let sway = (t * 0.006 + i).sin() * 120.;
            let y = p.y0 + wrap(f64::from(b * span + sway), span);
            g.fog(
                x,
                y,
                (40. + c * 90.) * z,
                rgba(255, 240, 210, 0.14 * (0.4 + a * 0.6)),
            );
        }
        _ => {
            // Dust also handles unknown names in old projects.
            let x = along(x0 + (t * 0.01 + i).sin() * 30., wind * 8., WIDTH);
            let y = fall(0.18 * (0.6 + depth));
            g.circle(
                x,
                y,
                (0.9 + c * 2.) * z,
                rgba(255, 226, 180, 0.12 + d * 0.3),
            );
        }
    }
}

fn crystal(g: &mut Canvas, x: f32, y: f32, r: f32, angle: f32, z: f32, d: f32) {
    let color = rgba(220, 244, 255, 0.58 + d * 0.38);
    let width = (2. * z).max(1.4);
    let (sin, cos) = angle.sin_cos();
    let (mut ax, mut ay) = (r * cos, r * sin);
    // Rotate three diameters by 60°, with a pair of ±0.7 rad twigs at each end.
    const COS_60: f32 = 0.5;
    const SIN_60: f32 = 0.866_025_4;
    const FORWARD: f32 = 0.28 * 0.764_842_2;
    const SIDE: f32 = 0.28 * 0.644_217_67;
    for _ in 0..3 {
        g.line(x - ax, y - ay, x + ax, y + ay, width, color);
        for side in [-1., 1.] {
            let (dx, dy) = (ax * side, ay * side);
            let (bx, by) = (x + dx * 0.62, y + dy * 0.62);
            let (ex, ey) = (bx + dx * FORWARD, by + dy * FORWARD);
            g.line(bx, by, ex - dy * SIDE, ey + dx * SIDE, width, color);
            g.line(bx, by, ex + dy * SIDE, ey - dx * SIDE, width, color);
        }
        (ax, ay) = (ax * COS_60 - ay * SIN_60, ax * SIN_60 + ay * COS_60);
    }
    g.circle(x, y, r * 0.2, rgba(255, 255, 255, 0.72 + d * 0.25));
}

fn dandelion(g: &mut Canvas, x: f32, y: f32, r: f32, angle: f32, z: f32, d: f32) {
    let (sin, cos) = angle.sin_cos();
    let (up_x, up_y) = (r * sin, -r * cos);
    let (cx, cy) = (x + 0.15 * up_x, y + 0.15 * up_y);
    let width = (1.6 * z).max(1.2);
    let color = rgba(252, 253, 255, 0.65 + d * 0.3);
    g.circle(cx, cy, r * 1.15, rgba(255, 255, 245, 0.18 + d * 0.14));
    g.line(x - up_x * 1.25, y - up_y * 1.25, cx, cy, width, color);
    // Static fan angles (sin, cos) for k * 0.32 radians, k = -3..3.
    const FAN: [(f32, f32); 7] = [
        (-0.819_191_6, 0.573_52),
        (-0.597_195_45, 0.802_095_8),
        (-0.314_566_55, 0.949_235_44),
        (0., 1.),
        (0.314_566_55, 0.949_235_44),
        (0.597_195_45, 0.802_095_8),
        (0.819_191_6, 0.573_52),
    ];
    for (s, c) in FAN {
        g.line(
            cx,
            cy,
            cx + up_x * c - up_y * s,
            cy + up_y * c + up_x * s,
            width,
            color,
        );
    }
    g.circle(
        x - up_x * 1.28,
        y - up_y * 1.28,
        2.2 * z,
        rgba(255, 246, 214, 0.88),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wind_wraps_left_and_preserves_subpixels_on_long_timelines() {
        assert_eq!(travel(2., 1., -10., WIDTH), WIDTH - 8.);
        assert_eq!(travel(0., -2., 960., WIDTH), 0.);
        assert_eq!(travel(10.25, 180_000., 400., WIDTH), 10.25);
    }

    #[test]
    fn magic_keeps_a_bright_core_and_fades_towards_the_edge() {
        let mut g = Canvas::default();
        g.begin_surface(128, 128, 1., 0.);
        let p = Particle {
            kind: "magic",
            i: 0,
            t: 0.,
            size: 4.,
            wind: 0.,
            y0: 0.,
            y1: 128.,
            seed: [0.03125, 0.5, 0.75, 0.75],
        };
        paint(&mut g, &p);
        let pixels = g.finish().unwrap();
        let alpha = |x: usize| pixels[(64 * 128 + x) * 4 + 3];
        assert!(alpha(60) > alpha(78) && alpha(78) > alpha(98));
        assert!(alpha(98) > 0 && alpha(110) == 0);
    }

    #[test]
    fn weather_rewinds_and_keeps_legacy_aliases() {
        let mut g = Canvas::default();
        let mut render = |kind: &str, t| {
            g.begin_surface(320, 180, 1. / 6., 0.);
            let p = Particle {
                kind,
                i: 2,
                t,
                size: 2.,
                wind: -0.25,
                y0: 216.,
                y1: 864.,
                seed: [0.5, 0.5, 0.375, 0.875],
            };
            paint(&mut g, &p);
            let pixels = g.finish().unwrap();
            assert!(
                pixels.as_chunks::<4>().0.iter().any(|px| px[3] > 0),
                "{kind}"
            );
            pixels.to_vec()
        };
        for (alias, expected) in [("rain", "rain_m"), ("snow", "snow_m"), ("unknown", "dust")] {
            assert!(render(alias, 0.) == render(expected, 0.), "{alias}");
        }
        let dust = render("dust", 12.);
        for kind in [
            "rain_s",
            "rain_m",
            "rain_l",
            "snow_s",
            "snow_m",
            "snow_l",
            "sakura",
            "petal",
            "leaf",
            "firefly",
            "sparkle",
            "magic",
            "ember",
            "ash",
            "dust",
            "smoke",
            "bubble",
            "star",
            "light",
            "feather",
            "blood",
            "snow_crystal",
            "dandelion",
            "snow_storm",
        ] {
            let first = render(kind, 12.);
            assert!(kind == "dust" || first != dust, "{kind} fell back to dust");
            assert!(first != render(kind, 120.), "{kind} did not move or pulse");
            assert!(first == render(kind, 12.), "{kind} changed after rewind");
        }
    }
}
