//! Persistent weather is independent of timed particle cues. Retain the old
//! signed remainder near the top/left edge when scrubbing backwards.
use super::{rgba, seeded, Canvas, HEIGHT, MAX_COUNT, WIDTH};

pub(super) fn paint(g: &mut Canvas, t: f32, rain: f32, snow: f32, dust: f32) {
    let count = |level: f32, rate: f32| {
        if level > 0.02 {
            (level * rate).round().min(MAX_COUNT as f32) as usize
        } else {
            0
        }
    };
    let motion = |start: f32, speed: f64, span: f32| {
        ((start as f64 + t as f64 * speed) % span as f64) as f32
    };
    for i in 0..count(dust, 70.) {
        let s = |k: f64| seeded(i as f64, k);
        let x = motion(s(1.) * WIDTH, 6. + s(2.) as f64 * 10., WIDTH);
        let y = (s(3.) * HEIGHT + (t * 0.01 + i as f32).sin() * 20.) % HEIGHT;
        g.circle(
            x,
            y,
            0.8 + s(4.) * 2.2,
            rgba(255, 226, 180, 0.12 + s(5.) * 0.28),
        );
    }
    for i in 0..count(snow, 110.) {
        let s = |k: f64| seeded(i as f64, k);
        let speed = 0.6 + s(6.) as f64 * 1.4;
        let x = (s(7.) * WIDTH + (t as f64 * 0.01 * speed + i as f64).sin() as f32 * 40.) % WIDTH;
        let y = motion(s(8.) * HEIGHT, 0.55 * speed, HEIGHT);
        let r = 1.2 + s(9.) * 3.2;
        g.circle(x, y, r, rgba(245, 248, 250, 0.2 + s(10.) * 0.5));
        if r > 3. {
            g.line(x - r, y, x + r, y, 0.8, 0xffffff33);
            g.line(x, y - r, x, y + r, 0.8, 0xffffff33);
        }
    }
    for i in 0..count(rain, 130.) {
        let s = |k: f64| seeded(i as f64, k);
        let x = motion(s(12.) * WIDTH, 2.2, WIDTH);
        let y = motion(
            s(13.) * HEIGHT,
            7. * (2. + s(11.) as f64 * 2.),
            HEIGHT + 80.,
        );
        g.rain_streak(
            x,
            y,
            26. + s(14.) * 34.,
            rgba(170, 200, 225, 0.18 + rain * 0.22),
        );
    }
}
