//! Deterministic camera rigs. Coordinates are in cells; the shot never changes
//! the legal path, action length or hit frame. No state is carried between seeks.
use super::{smooth, walk_at, Board, Frame, Kind, Shot};
use serde_json::{json, Value};
use std::f64::consts::{PI, TAU};
type Point = (f64, f64);

// Push distance, follow weight, tilt drop (degrees), orbit arc (degrees),
// half-width of the tracking filter (cells). One step holds the establishing shot.
const WALKS: [[f64; 5]; 12] = [
    [0.00, 0.000, 0.00, 0.35, 0.00],
    [0.10, 0.024, 0.20, 0.84, 0.24],
    [0.23, 0.052, 0.48, 1.60, 0.33],
    [0.39, 0.087, 0.86, 2.60, 0.42],
    [0.57, 0.126, 1.30, 3.85, 0.51],
    [0.76, 0.169, 1.82, 5.30, 0.59],
    [0.96, 0.214, 2.40, 6.95, 0.66],
    [1.15, 0.257, 3.02, 8.65, 0.72],
    [1.32, 0.296, 3.65, 10.3, 0.77],
    [1.47, 0.330, 4.22, 11.8, 0.82],
    [1.59, 0.358, 4.70, 13.0, 0.86],
    [1.68, 0.380, 5.10, 14.0, 0.90],
];
fn tile(f: &Frame, i: usize) -> Point {
    let [x, z] = f.tiles[i];
    (x.into(), z.into())
}
fn filtered(f: &Frame, r: f64) -> Point {
    let mut pos = (0., 0.);
    let length = f.path.len().max(1) as f64;
    for (offset, weight) in [(-1., 1.), (-0.5, 4.), (0., 6.), (0.5, 4.), (1., 1.)] {
        let p = (f.progress + r * offset / length).clamp(0., 1.);
        let (x, z) = walk_at(f.tiles[f.actor], &f.path, p);
        pos.0 += x * weight / 16.;
        pos.1 += z * weight / 16.;
    }
    pos
}
// Orient a character rig towards its target, or look down the user's actual
// route. Interpolate across the shortest turn, including across the +/-pi seam.
fn heading(f: &Frame) -> (f64, f64) {
    let (x, z) = tile(f, f.actor);
    if f.kind == Kind::Walk && !f.path.is_empty() {
        let d = f.progress * f.path.len() as f64;
        let heading_at = |n: usize| {
            let [x, z] = if n == 0 {
                f.tiles[f.actor]
            } else {
                f.path[n - 1]
            };
            let [u, v] = f.path[n];
            f64::from(x - u).atan2(f64::from(z - v))
        };
        let n = (d.round() as usize).min(f.path.len());
        let a = heading_at(n.saturating_sub(1));
        let b = heading_at(n.min(f.path.len() - 1));
        let diff = if (b - a).abs() > PI {
            (b - a + PI).rem_euclid(TAU) - PI
        } else {
            b - a
        };
        return (a + diff * smooth(d - n as f64 + 0.5), 3.);
    }
    let dist = |i| {
        let (u, v) = tile(f, i);
        (x - u).hypot(z - v)
    };
    let i = if f.target != f.actor {
        f.target
    } else {
        (0..f.tiles.len())
            .filter(|&i| i != f.actor && f.active_ids.as_ref().is_none_or(|ids| ids.contains(&i)))
            .min_by(|&a, &b| dist(a).total_cmp(&dist(b)))
            .unwrap_or(f.actor)
    };
    let (u, v) = tile(f, i);
    ((x - u).atan2(z - v), dist(i))
}

#[derive(Clone, PartialEq)]
pub(super) struct Rig {
    pub(super) close: bool,
    pub(super) foreground: f64,
    origin: Point,
    scale: f64,
    yaw: f64,
    pitch: f64,
    right: f64,
    back: f64,
    eye: f64,
    focal: f64,
    base: f64,
    tier: usize,
    turn: f64,
}
impl Rig {
    pub(super) fn new(f: &Frame, board: &Board, walk: Point) -> Self {
        let p = f.progress;
        let actor = tile(f, f.actor);
        let (tx, tz) = tile(f, f.target);
        let turn = f64::from(board.rotation) + f64::from(f.turn) + f64::from(f.degrees) * smooth(p);
        let tier = if f.kind == Kind::Walk {
            f.path.len().min(WALKS.len())
        } else {
            0
        };
        let [push, follow, drop, arc, radius] = WALKS[tier.max(1) - 1];
        let yaw = f.view.yaw.to_radians();
        let pitch = f.view.pitch.to_radians();
        let view = f.view.zoom;
        let w = smooth(p / 0.43) * smooth((1. - p) / 0.43);
        if matches!(f.shot, Shot::Shoulder | Shot::First | Shot::Third) {
            // Character-local rigs travel with the map. Turning the world must
            // not make a first-person attack face away from its target.
            let (heading, range) = heading(f);
            let origin = if tier > 1 {
                // Smooth the operator's travel, not the piece. Ease the filter out
                // at both ends so the view always starts and ends on the exact cell.
                let focus = filtered(f, radius);
                (
                    walk.0 + (focus.0 - walk.0) * w,
                    walk.1 + (focus.1 - walk.1) * w,
                )
            } else if tier == 1 {
                walk
            } else {
                actor
            };
            let (back, right, eye, tilt, focal, foreground) = match f.shot {
                Shot::First => (
                    0.,
                    0.,
                    1.15,
                    if tier > 0 {
                        0.43
                    } else {
                        (0.41 / range.max(1.)).clamp(0.095, 0.38)
                    },
                    (540. * range).clamp(540., 1140.),
                    0.38,
                ),
                Shot::Shoulder => (1.72, 0.91, 1.55, 0.215, 1160., 1.35),
                _ => (3.35, 1.08, 2.74, 0.38, 1220., 3.40),
            };
            // Leave room for the target and its health bar to the right of
            // the foreground actor, including a duel in neighbouring cells.
            let angle = match f.shot {
                Shot::First => 0.,
                _ if tier > 0 => (right / (back + range)).atan(),
                Shot::Shoulder => (1.52 / range.max(1.)).atan(),
                _ => (1.85 / range.max(1.)).atan(),
            };
            return Self {
                close: true,
                foreground,
                origin,
                scale: 1.,
                yaw: heading + yaw + angle,
                pitch: (tilt + pitch * 0.55).clamp(0.045, 0.81),
                right,
                back,
                eye,
                focal: focal * view * (1. - 0.12 * follow * w),
                base: 540.,
                tier,
                turn,
            };
        }
        let (cx, cz) = match f.kind {
            Kind::Walk if tier > 1 => filtered(f, radius),
            Kind::Walk => walk,
            Kind::Interact => ((actor.0 + tx) / 2., (actor.1 + tz) / 2.),
            _ => (tx, tz),
        };
        let focus = smooth(p / 0.45) * (1. - smooth((p - 0.64) / 0.36));
        // Ease in and out once, not once per cell. Even on a long zigzag the
        // lens has a single continuous arc, and comes home at both cuts.
        let (pan, tilt, distance, tracking) = match f.shot {
            Shot::Push if tier > 0 => (
                0.,
                0.60 - drop.to_radians() * w,
                11.9 - push * w,
                follow * w,
            ),
            Shot::Orbit if tier > 0 => (
                arc.to_radians() * w,
                0.60 - drop.to_radians() * w * 0.68,
                11.9 - push * w * 0.62,
                follow * w * 0.78,
            ),
            Shot::Push => (
                0.08 * focus,
                0.60 - 0.19 * focus,
                11.9 - 3.1 * focus,
                0.61 * focus,
            ),
            Shot::Orbit => (
                0.46 * (p * TAU).sin(),
                0.60 - 0.12 * focus,
                11.9 - 1.6 * focus,
                0.36 * focus,
            ),
            _ => (0., 0.60, 11.9, 0.),
        };
        let ox = f64::from(board.cols - 7) / 2.;
        let oz = f64::from(board.rows - 5) / 2.;
        let scale = (7. / f64::from(board.cols))
            .min(5. / f64::from(board.rows))
            .min(1.);
        // Fit the board's circumscribed circle for the entire take, not just
        // the rotation clip. Per-angle auto-fit made the lens pump every 90°.
        let rotating = f.turntable || f.turn != 0 || board.rotation != 0 || f.kind == Kind::Rotate;
        Self {
            close: false,
            foreground: 0.,
            origin: (ox + (cx - ox) * tracking, oz + (cz - oz) * tracking),
            scale,
            yaw: pan + yaw + turn.to_radians(),
            pitch: tilt + pitch,
            right: 0.,
            back: distance + if rotating { 1. } else { 0. },
            eye: 0.,
            focal: 1900. * view,
            base: if rotating { 526. } else { 635. },
            tier,
            turn,
        }
    }
    pub(super) fn lens(&self) -> impl Fn(f64, f64) -> [f64; 3] + '_ {
        let (sy, cy) = self.yaw.sin_cos();
        let (st, ct) = self.pitch.sin_cos();
        move |x, z| {
            let (dx, dz) = (
                (x - self.origin.0) * self.scale,
                (z - self.origin.1) * self.scale,
            );
            let side = cy * dx - sy * dz - self.right;
            let front = sy * dx + cy * dz;
            let (depth, down) = if self.close {
                let ahead = self.back - front;
                (ahead * ct + self.eye * st, self.eye * ct - ahead * st)
            } else {
                (self.back - front * ct, front * st)
            };
            // Never fold the ground back onto the image for vertices behind the eye.
            let k = self.focal / depth.max(0.22);
            [960. + side * k, self.base + down * k, depth]
        }
    }
    pub(super) fn height(&self, depth: f64) -> f64 {
        self.focal / depth.max(0.35)
            * if self.close {
                1.60
            } else {
                3100. / 1900. * self.scale.sqrt()
            }
    }
    pub(super) fn face_width(&self) -> f64 {
        // Keep a narrow edge when the cutout is side-on. Only flip the art,
        // never the floor marker, name label or HP text.
        let c = self.yaw.cos();
        c.abs().max(0.085).copysign(c)
    }
    pub(super) fn info(&self) -> Value {
        json!({"walkTier":self.tier,"rotation":self.turn,"yaw":self.yaw.to_degrees(),"pitch":self.pitch.to_degrees(),"distance":self.back,"close":self.close})
    }
}
