//! Stage particles with articulated motion or shared anchors. Positions are
//! functions of the original cue time so seeking never needs a warm-up pass.
use super::{hsla, rgba, Canvas, Particle, WIDTH};
use std::f32::consts::{PI, TAU};

type Point = (f32, f32);
fn segment(g: &mut Canvas, a: Point, b: Point, w: f32, color: u32) {
    g.line(a.0, a.1, b.0, b.1, w, color);
}
fn pose(x: f32, y: f32, scale: f32, angle: f32, face: f32) -> impl Fn(f32, f32) -> Point {
    let (s, c) = angle.sin_cos();
    move |u, v| {
        (
            x + scale * (face * c * u - s * v),
            y + scale * (face * s * u + c * v),
        )
    }
}

fn spark(g: &mut Canvas, (x, y): Point, r: f32, hue: f32, alpha: f32) {
    g.glow(x, y, r * 2.8, r * 2.8, hsla(hue, 100., 67., alpha * 0.52));
    let c = hsla(hue, 100., 87., alpha);
    let a = r * 0.18;
    g.polygon(
        &[
            (x - r, y),
            (x - a, y - a),
            (x, y - r * 1.46),
            (x + a, y - a),
            (x + r, y),
            (x + a, y + a),
            (x, y + r * 1.46),
            (x - a, y + a),
        ],
        c,
    );
    g.circle(x, y, r * 0.22, rgba(255, 255, 251, alpha));
}

fn stars(g: &mut Canvas, p: &Particle<'_>, seeds: &[[f32; 4]]) {
    // Use the same transform for both ends of every edge. Wrapping an
    // individual point would draw a line across the entire screen.
    let j = p.i % 7;
    let [a, b, c, d] = seeds[p.i - j];
    let t = p.t;
    let span = p.y1 - p.y0;
    let x = ((a as f64 * 1920. + t as f64 * (0.19 + p.wind as f64 * 0.75)).rem_euclid(2300.) - 190.)
        as f32;
    let y = p.y0 + span * (0.12 + b * 0.76) + (t * 0.009 + d * TAU).sin() * 14.;
    let r = (0.8 + 0.38 * c) * p.size.sqrt();
    let at = pose(x, y, r, d * TAU + t * 0.0018 * (c - 0.45), 1.);
    let point = |k: usize| {
        let [u, v, _, ph] = seeds[p.i - j + k];
        let axis = (k as f32 - 3.) * 52.;
        at(
            axis + (u - 0.5) * 34.,
            (k as f32 * 1.08 + c * TAU).sin() * 53.
                + (v - 0.5) * 78.
                + (t * 0.021 + ph * TAU).sin() * 5.,
        )
    };
    let here = point(j);
    let alpha = 0.71 + 0.26 * (t * 0.052 + p.seed[2] * TAU).cos();
    if j != 0 {
        let prev = point(j - 1);
        segment(g, prev, here, 3.3 * r, rgba(72, 141, 255, 0.13));
        segment(g, prev, here, 1.25 * r, rgba(154, 218, 255, alpha * 0.78));
    }
    let major = j == 2 || j == 5;
    let size = (if major { 11. } else { 5.6 }) * (0.72 + 0.55 * p.seed[1]) * p.size;
    spark(g, here, size, if major { 43. } else { 200. }, alpha);
    if major {
        g.ring(
            here.0,
            here.1,
            size * 0.93,
            1.0 * r,
            rgba(255, 210, 119, alpha * 0.7),
        );
    }
}

fn flight(p: &Particle<'_>, speed: f32, amplitude: f32) -> (f32, f32, f32, f32) {
    let [a, b, c, d] = p.seed;
    let face = if p.wind < 0. { -1. } else { 1. };
    let velocity = face * speed * (0.7 + c * 0.68 + p.wind.abs() * 0.38);
    let margin = 130. * p.size;
    let x = ((a as f64 * (WIDTH + margin * 2.) as f64 + velocity as f64 * p.t as f64)
        .rem_euclid((WIDTH + margin * 2.) as f64)) as f32
        - margin;
    let phase = p.t * (0.016 + c * 0.01) + d * TAU;
    let y = p.y0 + (p.y1 - p.y0) * (0.08 + b * 0.84) + amplitude * phase.sin();
    (x, y, face, phase)
}

fn crane(g: &mut Canvas, p: &Particle<'_>) {
    let [a, _, c, d] = p.seed;
    let (x, y, face, phase) = flight(p, 3.4, 48.);
    let s = p.size * (0.61 + c * 0.73);
    let at = pose(x, y, s, face * (phase.cos() * 0.19 - 0.09), face);
    let flap = (p.t * (0.105 + c * 0.04) + d * TAU).sin();
    let hue = if a < 0.32 {
        348.
    } else if a < 0.66 {
        198.
    } else {
        36.
    };
    let shadow = hsla(hue, 54., 57., 0.99);
    let mid = hsla(hue, 72., 77., 0.99);
    let faint = hsla(hue, 92., 91., 0.99);
    let light = rgba(255, 252, 241, 1.);
    let tip = at(-24. - 6. * flap, -29. - 19. * flap);
    let base = at(-14., 2.);
    let front = at(16., -2.);
    let body = at(2., 10.);
    // Far wing, folded tail, raised neck and turned-down beak.
    g.polygon(&[base, tip, front], mid);
    g.polygon(&[tip, at(2., 2.), front], faint);
    g.polygon(&[at(-49., -12.), at(-8., -4.), body], light);
    g.polygon(&[at(-49., -12.), base, body], mid);
    let crown = at(31., -24.);
    g.polygon(&[at(4., 5.), crown, at(21., 4.)], shadow);
    g.polygon(&[at(12., 6.), crown, at(21., 4.)], faint);
    g.polygon(
        &[crown, at(43., -15.), at(28., -17.)],
        rgba(244, 132, 83, 1.),
    );
    g.polygon(&[at(-24., -2.), at(0., -9.), at(24., 0.), body], light);
    g.polygon(&[at(0., -9.), at(24., 0.), body], mid);
    let wing = at(-24. + 6. * flap, 7. - 40. * flap);
    let fold = at(-2., 2.);
    g.polygon(
        &[base, wing, at(12., 0.), body],
        if flap < 0. { mid } else { light },
    );
    g.polygon(&[wing, base, fold], if flap < 0. { shadow } else { mid });
    segment(g, wing, at(12., 0.), 1.35 * s, light);
    segment(g, wing, fold, 0.9 * s, faint);
    let (ex, ey) = at(30.5, -20.2);
    g.circle(ex, ey, 0.92 * s, 0x704353ff);
}

fn koi(g: &mut Canvas, p: &Particle<'_>) {
    let [a, _, c, d] = p.seed;
    let (x, y, face, phase) = flight(p, 2.6, 76.);
    let s = p.size * (0.72 + 0.74 * c);
    let swim = p.t * (0.109 + c * 0.034) + d * TAU;
    let angle = face * (phase.cos() * 0.47 + swim.sin() * 0.065);
    let at = pose(x, y, s, angle, face);
    let hue = if a < 0.6 { 13. } else { 177. + 25. * d };
    let tail = swim.sin() * 11.;
    let tip = (swim - 0.88).sin() * 22.;
    let accent = hsla(hue, 91., 55., 1.);
    let shade = hsla(hue + 10., 88., 41., 0.96);
    let gold = rgba(255, 210, 109, 0.95);
    let pearl = rgba(255, 249, 221, 0.98);
    let fin = hsla(hue + 13., 98., 79., 0.74);
    let front = at(11., 0.);
    g.glow(x, y, 78. * s, 48. * s, hsla(hue + 16., 100., 66., 0.32));
    let root = at(-30., tail * 0.58);
    for side in [-1., 1.] {
        let lob = at(-61., tip + side * 14.);
        let crest = at(-48., tip * 0.83 + side * 12.);
        g.polygon(
            &[root, crest, lob, at(-52., tip + side * 3.), at(-41., tail)],
            fin,
        );
        segment(g, root, crest, s * 1.55, pearl);
        segment(g, crest, lob, s * 1.4, gold);
        segment(g, root, at(-54., tip + side * 7.), s * 0.88, pearl);
        let fin_tip = at(-10. + 3. * swim.sin(), side * (23. + swim.cos() * 3.));
        g.polygon(
            &[front, at(6., side * 15.), fin_tip, at(-6., side * 8.)],
            fin,
        );
        segment(g, at(9., side * 10.), fin_tip, 1.6 * s, gold);
        segment(g, front, fin_tip, 1.2 * s, pearl);
    }
    g.polygon(
        &[
            at(-4., -11.),
            at(-21., tail * 0.22 - 7.),
            at(-41., tail - 2.),
            at(-41., tail + 2.),
            at(-21., tail * 0.22 + 7.),
            at(-4., 11.),
        ],
        pearl,
    );
    segment(g, at(-26., tail * 0.35), at(-40., tail), 4. * s, accent);
    g.ellipse(x, y, 25. * s, 11.8 * s, angle, pearl);
    let spot = |g: &mut Canvas, u, v, w, h, color| {
        let q = at(u, v);
        g.ellipse(q.0, q.1, w * s, h * s, angle, color);
    };
    spot(g, -13., -1.8, 8.1, 7.2, accent);
    spot(g, -3., 3.1, 6.2, 7.0, shade);
    spot(g, 5., -6., 4.5, 3.8, accent);
    spot(g, 15., 0., 6.8, 7.2, accent);
    spot(g, 17., -1., 3.2, 3.8, gold);
    segment(g, at(2., 0.), at(-18., 0.), 1.4 * s, gold);
    for side in [-1., 1.] {
        let eye = at(18., 6.2 * side);
        g.circle(eye.0, eye.1, 2.2 * s, pearl);
        g.circle(eye.0, eye.1, 1.5 * s, 0x1e3240ff);
        segment(g, at(23., 2.7 * side), at(29., 7. * side), s, pearl);
        for j in 0..3 {
            let u = -42. - j as f32 * 15.;
            let q = at(
                u,
                side * (12. + j as f32 * 3.) + tip * (0.4 + j as f32 * 0.23),
            );
            g.circle(
                q.0,
                q.1,
                (1. + 1.25 * (swim + j as f32).cos().abs()) * s,
                rgba(255, 227, 149, 0.78 - j as f32 * 0.18),
            );
        }
    }
}

fn ripples(g: &mut Canvas, p: &Particle<'_>) {
    let [a, b, c, d] = p.seed;
    let span = p.y1 - p.y0;
    let phase = (p.t / (68. + c * 20.) + d).rem_euclid(1.);
    let depth = 0.57 + b * 0.64;
    let s = p.size * depth;
    let x = WIDTH * a;
    let y = p.y0 + span * (0.07 + 0.87 * b);
    let hue = 185. + 24. * c;
    if phase < 0.16 {
        let dy = (0.16 - phase) * span * 3.1;
        let tip = (x - dy * p.wind * 0.13, y - dy);
        segment(
            g,
            (tip.0 - 0.13 * p.wind * 63. * s, tip.1 - 63. * s),
            tip,
            s * 1.9,
            hsla(hue, 88., 83., 0.72),
        );
        g.circle(tip.0, tip.1, 2.55 * s, rgba(248, 253, 255, 0.91));
        return;
    }
    let u = (phase - 0.16) / 0.84;
    // Wave fronts travel fastest at impact and flatten in the distance.
    for (delay, opacity) in [(0., 1.), (0.17, 0.68)] {
        if u <= delay {
            continue;
        }
        let age = (u - delay) / (1. - delay);
        let r = (6. + 105. * (1. - (1. - age).powi(2))) * s;
        let h = r * (0.16 + 0.14 * b);
        let alpha = opacity * (1. - age).powf(1.24);
        let mut prev = (x + r, y);
        for j in 1..=40 {
            let rad = j as f32 * TAU / 40.;
            let (sn, cs) = rad.sin_cos();
            let next = (x + r * cs, y + h * sn);
            let light = (0.34 + 0.66 * sn.abs()) * (0.78 + 0.21 * (3. * rad + age * 3.).sin());
            segment(
                g,
                prev,
                next,
                (1.65 + 1.8 * light) * s,
                hsla(hue, 87., 88., alpha * light),
            );
            if j % 20 >= 6 && j % 20 <= 15 {
                segment(
                    g,
                    (prev.0, prev.1 + 2.75 * s),
                    (next.0, next.1 + 2.75 * s),
                    1.75 * s,
                    hsla(hue + 8., 95., 62., alpha * 0.53),
                );
            }
            prev = next;
        }
    }
    if u < 0.31 {
        let k = u / 0.31;
        g.glow(x, y, 70. * s, 20. * s, hsla(hue, 100., 80., 0.6 * (1. - k)));
        for j in 0..6 {
            let axis = (j as f32 + 0.5) * TAU / 6. + a;
            let cx = x + k * axis.cos() * 35. * s;
            let cy = y - (k * (1. - k) * (96. + 56. * (axis * 3.).sin()) - axis.sin() * 5. * k) * s;
            g.ellipse(
                cx,
                cy,
                s * 2.,
                s * (2. + 3. * (1. - k)),
                axis.cos() * 0.65,
                hsla(hue, 100., 90., 1. - k * k),
            );
        }
    }
}

fn aurora(g: &mut Canvas, p: &Particle<'_>, count: usize) {
    let [a, b, c, d] = p.seed;
    let span = p.y1 - p.y0;
    let t = p.t;
    let u = (p.i as f32 + 0.5) / count as f32;
    let z = u * TAU + t * (0.004 + p.wind * 0.003);
    let x = u * 2020. - 50. + (z * 2.0 + t * 0.012).sin() * 66. + (a - 0.5) * 7.;
    let y = p.y0
        + span
            * (0.46
                + 0.11 * (z * 1.8 + t * 0.009).sin()
                + 0.045 * (z * 3.6 - t * 0.015).sin()
                + 0.026 * (z * 5.2 - t * 0.006).cos());
    let h = span * (0.37 + 0.22 * b + 0.095 * (z * 4. + t * 0.03).cos()) * p.size.sqrt();
    let hue = 169. + 27. * (z * 1.1 - t * 0.011).sin() + 7. * d;
    let tilt = -0.19 + (z * 1.5 + t * 0.006).sin() * 0.15 + p.wind * 0.034;
    let light = 0.69 + 0.22 * (z * 3. + t * 0.026).cos() + 0.09 * (z * 9. + t * 0.05).sin();
    let s = p.size.sqrt();
    // A high violet veil, a very thin green fringe, and a second, much
    // fainter fold behind it. No accumulator or cross-frame glow history.
    g.shaft(
        x + tilt * h * 0.23,
        y - h * 0.23,
        29. * s,
        h * 0.96,
        tilt,
        hsla(234. + 36. * c, 95., 73., 0.26 * light),
    );
    g.shaft(
        x,
        y,
        16. * s,
        h * 0.87,
        tilt,
        hsla(hue, 94., 64., light * (0.29 + c * 0.25)),
    );
    g.shaft(
        x,
        y + (d - 0.4) * 11.,
        (2. + a * 4.) * s,
        h * 0.81,
        tilt,
        hsla(hue - 5., 96., 79., 0.4 * light),
    );
    g.glow(x, y, 32. * s, 39. * s, hsla(hue, 99., 74., 0.29 * light));
    let edge = p.y0 + span * (0.28 + 0.085 * (z * 1.6 - t * 0.008).cos());
    g.shaft(
        x,
        edge,
        22. * s,
        h * 0.56,
        tilt,
        hsla(hue + 34., 89., 70., 0.17 * light),
    );
    if d < 0.32 {
        let alpha = 0.42 + 0.33 * (t * 0.046 + c * TAU).sin();
        g.circle(
            x,
            p.y0 + span * b * 0.64,
            (2. + c * 2.1) * s,
            rgba(226, 249, 255, alpha),
        );
    }
}

fn fireworks(g: &mut Canvas, p: &Particle<'_>, seeds: &[[f32; 4]]) {
    const RAYS: usize = 28;
    let j = p.i % RAYS;
    let group = p.i - j;
    let [a, b, c, d] = seeds[group];
    let span = p.y1 - p.y0;
    let cycle = (p.t / (94. + c * 14.) + d + (group / RAYS) as f32 * 0.21).rem_euclid(1.);
    let x = WIDTH * (0.14 + 0.72 * a);
    let y = p.y0 + span * (0.21 + 0.36 * b);
    let s = p.size;
    let hue = [38., 333., 197., 8., 264., 159.][(c * 6.) as usize % 6];
    if cycle < 0.26 {
        if j != 0 {
            return;
        }
        let launch = |u: f32| {
            let h = (p.y1 - y) * (1. - u).powi(2);
            (x - h * (p.wind * 0.085 + (a - 0.5) * 0.28), y + h)
        };
        let u = cycle / 0.26;
        let mut prev = launch(u);
        spark(g, prev, 10. * s, 42., 1.);
        for k in 1..10 {
            let trail = launch(u - k as f32 * 0.018);
            segment(
                g,
                prev,
                trail,
                (4.6 - k as f32 * 0.4) * s,
                hsla(26. + k as f32, 97., 77., 1. - k as f32 * 0.1),
            );
            prev = trail;
        }
        return;
    }
    let u = (cycle - 0.26) / 0.74;
    let [r1, r2, r3, r4] = p.seed;
    let angle = TAU * (j as f32 / RAYS as f32 + d) + r2 * 0.061;
    let (sy, sx) = angle.sin_cos();
    let radius = (136. + r1 * 90.) * s * (span / 1080.).sqrt();
    let hit = |v: f32| {
        let r = radius * (1. - (1. - v).powi(4));
        (
            x + sx * r + v * p.wind * 35.,
            y + sy * r * 0.96 + v * v * radius * 0.72,
        )
    };
    let alpha = (1. - u * u) * (0.85 + 0.15 * (p.t * 0.41 + r4 * TAU).sin());
    if j == 0 && u < 0.25 {
        let fade = (1. - u * 4.).powi(2);
        g.glow(x, y, 172. * s, 155. * s, hsla(hue, 98., 74., fade * 0.65));
        spark(g, (x, y), 34. * s, hue, fade);
    }
    let mut prev = hit(u);
    let tint = if j.is_multiple_of(4) {
        43.
    } else {
        hue + r3 * 14.
    };
    let spark_size = (3.6 + r1 * 3.1) * s;
    g.glow(
        prev.0,
        prev.1,
        3.5 * spark_size,
        3.5 * spark_size,
        hsla(tint, 100., 65., alpha * 0.7),
    );
    g.circle(
        prev.0,
        prev.1,
        0.64 * spark_size,
        hsla(tint, 99., 90., alpha),
    );
    for k in 1..=6 {
        let part = k as f32 / 6.;
        let tail = hit((u - part * 0.19).max(0.));
        if u < 0.57 || !(k + j).is_multiple_of(3) {
            segment(
                g,
                prev,
                tail,
                (4.6 - 3.1 * part) * s,
                hsla(tint, 98., 81. - part * 23., alpha * (1. - 0.86 * part)),
            );
        }
        prev = tail;
    }
    if j.is_multiple_of(3) {
        let inner = (0.52 + 0.08 * r4) * (1. - (1. - u).powi(5)) * radius;
        let pos = (
            x + sx * inner + p.wind * 22. * u,
            y + sy * inner + u * u * radius * 0.82,
        );
        spark(g, pos, (4. + 4. * (r3 * PI).sin()) * s, 42., alpha);
    }
}

pub(super) fn paint(g: &mut Canvas, p: &Particle<'_>, seeds: &[[f32; 4]]) {
    match p.kind {
        "constellation" => stars(g, p, seeds),
        "paper_crane" => crane(g, p),
        "koi" => koi(g, p),
        "ripples" => ripples(g, p),
        "aurora" => aurora(g, p, seeds.len()),
        "fireworks" => fireworks(g, p, seeds),
        _ => unreachable!(),
    }
}
