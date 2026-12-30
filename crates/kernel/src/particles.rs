//! Absolute-time particle layers. Randomness depends on the cue, layer and
//! particle number, never on how many preview frames were actually rendered.
use crate::raster::Canvas;
use std::sync::OnceLock;
mod ambient;
mod festival;
mod ornaments;
#[cfg(test)]
mod tests;
mod weather;

const WIDTH: f32 = 1920.;
const HEIGHT: f32 = 1080.;
const MAX_COUNT: usize = 800;
const SLOTS: usize = 8;

/// Reuse the effect palette's order. "stop" is a cue, never a drawable.
pub fn kinds() -> &'static [&'static str] {
    static KINDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    KINDS.get_or_init(|| {
        crate::perf::catalog()
            .iter()
            .filter(|d| d.tag == "particle" && d.kind != "stop")
            .map(|d| d.kind.as_str())
            .collect()
    })
}

#[inline]
fn seeded(i: f64, salt: f64) -> f32 {
    let x = (i * 12.9898 + salt * 78.233).sin() * 43758.5453;
    (x - x.floor()) as f32
}
#[inline]
fn rgba(r: u8, g: u8, b: u8, a: f32) -> u32 {
    u32::from_be_bytes([r, g, b, (a * 255. + 0.5) as u8])
}
fn hsla(h: f32, s: f32, l: f32, a: f32) -> u32 {
    let l = (l * 0.01).clamp(0., 1.);
    let c = (s * 0.01).clamp(0., 1.) * l.min(1. - l);
    let channel = |n: f32| {
        let k = (n + h / 30.).rem_euclid(12.);
        ((l - c * (k - 3.).min(9. - k).clamp(-1., 1.)) * 255. + 0.5) as u8
    };
    rgba(channel(0.), channel(8.), channel(4.), a)
}

struct Particle<'a> {
    kind: &'a str,
    i: usize,
    t: f32,
    size: f32,
    wind: f32,
    y0: f32,
    y1: f32,
    seed: [f32; 4],
}

#[derive(Default)]
struct Sprite {
    key: u32,
    shape: (usize, usize),
    pixels: Vec<u8>,
}
impl Sprite {
    fn paint(&self, g: &mut Canvas, p: &Particle<'_>) {
        let rain = p.kind.starts_with("rain");
        let rising = matches!(
            p.kind,
            "bubble" | "firefly" | "smoke" | "dandelion" | "lantern" | "rune" | "spores" | "magic"
        );
        let [a, b, c, _] = p.seed;
        let (span, t) = ((p.y1 - p.y0) as f64, p.t as f64);
        let sway = if rain {
            0.
        } else {
            (t * 0.021 + p.i as f64).sin() * 40.
        };
        let x = (a as f64 * 1920. + p.wind as f64 * t * if rain { 45. } else { 3. } + sway)
            .rem_euclid(1920.);
        let dy = (b as f64 * span + t * (if rain { 38. } else { 1.6 }) * (0.6 + c as f64))
            .rem_euclid(span) as f32;
        let y = if rising { p.y1 - dy } else { p.y0 + dy };
        g.sprite(
            (x as f32, y),
            (12. + 18. * c) * p.size,
            self.shape,
            &self.pixels,
        );
    }
}

/// Parameters for one complete front/back layer, in logical stage coordinates.
#[derive(Debug, Clone, Copy)]
pub struct Layer {
    pub kind: usize,
    pub amount: usize,
    pub size: f32,
    pub wind: f32,
    pub time: f32,
    pub base: i32,
    pub area: u32,
    pub texture: u32,
}

#[derive(Default)]
struct Seeds {
    base: i32,
    values: Vec<[f32; 4]>,
}
impl Seeds {
    fn get(&mut self, base: i32, n: usize) -> &[[f32; 4]] {
        if self.base != base {
            self.base = base;
            self.values.clear();
        }
        self.values.extend((self.values.len()..n).map(|i| {
            let k = base as f64 + i as f64;
            [seeded(k, 1.), seeded(k, 2.), seeded(k, 3.), seeded(k, 4.)]
        }));
        &self.values[..n]
    }
}

/// Two targets allow a soft fog pass between crisp particles without reallocating
/// the full-size surface every frame. Texture and seed caches are bounded.
#[derive(Default)]
pub struct Renderer {
    main: Canvas,
    soft: Canvas,
    seeds: [Seeds; SLOTS],
    textures: [Sprite; SLOTS],
    width: usize,
    regions: Vec<u16>,
}

impl Renderer {
    /// Opaque image IDs are owned by the decoding host. No path or user input
    /// is ever opened by this renderer.
    pub fn has_texture(&self, key: u32) -> bool {
        key != 0 && self.textures[key as usize % SLOTS].key == key
    }
    pub fn texture(&mut self, key: u32, w: usize, h: usize) -> Option<&mut [u8]> {
        if key == 0 || !(1..=256).contains(&w) || !(1..=256).contains(&h) {
            return None;
        }
        let sprite = &mut self.textures[key as usize % SLOTS];
        sprite.key = key;
        sprite.shape = (w, h);
        sprite.pixels.resize(w * h * 4, 0);
        Some(&mut sprite.pixels)
    }
    pub fn width(&self) -> usize {
        self.width
    }

    /// Dirty strips for an unscaled presentation of the latest full-size
    /// frame. Consumers doing any resampling must use the complete RGBA.
    pub fn regions(&mut self) -> &[u16] {
        if self.width <= 960 {
            return &[];
        }
        self.main.regions(&mut self.regions);
        &self.regions
    }

    fn start(target: &mut Canvas, width: usize, soft: bool) {
        let scale = width as f32 / WIDTH;
        if soft {
            target.begin_surface(width, width * 9 / 16, scale, 0.);
        } else {
            target.begin_sparse(width, width * 9 / 16, scale);
        }
    }

    fn resolution(request: usize) -> usize {
        match request {
            0..=640 => 640,
            641..=960 => 960,
            961..=1280 => 1280,
            _ => 1920,
        }
    }

    /// Estimate covered samples before drawing. At 800 large lanterns or a
    /// tall custom sprite, a full-resolution pass would shade the entire
    /// frame hundreds of times. Keep every particle and its logical position.
    fn layer_width(request: usize, kind: &str, n: usize, size: f32, tex: Option<&Sprite>) -> usize {
        let width = Self::resolution(request);
        let samples = if let Some(sprite) = tex {
            let side = 22. * size;
            let aspect = sprite.shape.1 as f32 / sprite.shape.0 as f32;
            // Four alpha-weighted texels per output sample.
            side * (side * aspect).min(HEIGHT) * 4.
        } else {
            let coverage = match kind {
                "lantern" => 17_000.,
                "koi" => 15_000.,
                "paper_crane" | "constellation" | "ripples" => 4_500.,
                "fireworks" => 1_800.,
                "rune" | "thunder_spark" => 6_000.,
                "butterfly" | "spores" | "meteor" | "matrix" => 3_500.,
                "rain_s" | "rain_m" | "rain_l" | "blood" | "snow_storm" => 180.,
                "snow_s" | "snow_m" | "snow_l" | "dust" | "firefly" => 100.,
                _ => 700.,
            };
            coverage * size * size
        };
        let load = n as f32 * samples;
        const BUDGET: f32 = 1_500_000.;
        if load <= BUDGET {
            return width;
        }
        let limit = WIDTH * (BUDGET / load).sqrt();
        let cap = [1920, 1280, 960, 640, 480, 320, 240, 160, 128, 96, 80]
            .into_iter()
            .find(|&w| w as f32 <= limit)
            .unwrap_or(64);
        width.min(cap)
    }

    pub fn render(&mut self, layer: Layer, request: usize) -> Option<&[u8]> {
        let kind = *kinds().get(layer.kind)?;
        let n = layer.amount.min(MAX_COUNT);
        if n == 0
            || !layer.time.is_finite()
            || !layer.wind.is_finite()
            || !layer.size.is_finite()
            || layer.size <= 0.
        {
            return None;
        }
        let size = layer.size.min(6.);
        let wind = layer.wind.clamp(-5., 5.);
        let tex = if self.has_texture(layer.texture) {
            Some(&self.textures[layer.texture as usize % SLOTS])
        } else {
            None
        };
        // The old smoke effect can cover the screen hundreds of times.
        // Lower only the continuous, very soft gradients, never the count.
        let soft = tex.is_none() && matches!(kind, "smoke" | "light" | "aurora");
        self.width = if soft {
            let load = n as f32
                * size
                * size
                * match kind {
                    "smoke" => 1.,
                    "aurora" => 0.071,
                    _ => 0.12,
                };
            // Several light curtains overlap each pixel. A slightly wider
            // target than smoke retains the vertical streaks at normal density.
            let cap = if kind == "aurora" && load <= 22. {
                384
            } else if load <= 6. {
                640
            } else if load <= 96. {
                320
            } else if load <= 1200. {
                160
            } else {
                80
            };
            Self::resolution(request).min(cap)
        } else {
            Self::layer_width(request, kind, n, size, tex)
        };
        let g = if soft { &mut self.soft } else { &mut self.main };
        Self::start(g, self.width, soft);
        let (y0, y1) = match layer.area {
            1 => (0., HEIGHT * 0.55),
            2 => (HEIGHT * 0.45, HEIGHT),
            3 => (HEIGHT * 0.2, HEIGHT * 0.8),
            _ => (0., HEIGHT),
        };
        let paint = match kind {
            "matrix" | "note" | "bat" | "butterfly" | "spores" | "confetti" | "lantern"
            | "rune" | "thunder_spark" | "meteor" | "talisman" | "gold_coin" | "glass_shard"
            | "ink_petal" | "maple" => ornaments::paint,
            _ => weather::paint,
        };
        let slot = layer.base as u32 as usize % SLOTS;
        let seeds = self.seeds[slot].get(layer.base, n);
        let clustered = matches!(
            kind,
            "constellation" | "paper_crane" | "koi" | "ripples" | "aurora" | "fireworks"
        );
        for (i, &seed) in seeds.iter().enumerate() {
            let p = Particle {
                kind,
                i,
                t: layer.time,
                size,
                wind,
                y0,
                y1,
                seed,
            };
            if let Some(s) = tex {
                s.paint(g, &p);
            } else if clustered {
                festival::paint(g, &p, seeds);
            } else {
                paint(g, &p);
            }
        }
        g.finish()
    }

    pub fn ambient(
        &mut self,
        t: f32,
        rain: f32,
        snow: f32,
        dust: f32,
        request: usize,
    ) -> Option<&[u8]> {
        if !t.is_finite() || ![rain, snow, dust].iter().any(|&v| v > 0.02) {
            return None;
        }
        self.width = Self::resolution(request);
        Self::start(&mut self.main, self.width, false);
        ambient::paint(&mut self.main, t, rain, snow, dust);
        self.main.finish()
    }
}
