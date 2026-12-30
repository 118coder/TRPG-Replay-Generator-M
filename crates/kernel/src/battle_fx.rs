//! Stateless combat artwork. Native tests and the browser sample the very same
//! Rust pixels. One reusable target per player, no particle list crosses the ABI.
#[path = "battle_fx/art.rs"]
mod art;
use crate::raster::Canvas;
pub const IMPACT: f64 = 0.48;

#[derive(Clone, Copy)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub style: &'static str,
    pub amount: i32,
    pub ms: u32,
    pub shot: &'static str,
}

const fn card(
    id: &'static str,
    name: &'static str,
    style: &'static str,
    amount: i32,
    ms: u32,
    shot: &'static str,
) -> Preset {
    Preset {
        id,
        name,
        style,
        amount,
        ms,
        shot,
    }
}

// Store IDs in projects, never these ordinal positions. They are used for one
// running module only. style is also a fallback for older portable players.
pub const PRESETS: [Preset; 12] = [
    card("moon", "月弧斩", "slash", 24, 1600, "push"),
    card("blaze", "焚星陨", "pulse", 36, 2400, "wide"),
    card("frost", "寒晶棘", "pulse", 20, 2000, "push"),
    card("storm", "天雷引", "pulse", 32, 1800, "wide"),
    card("lotus", "青莲愈", "heal", -24, 2400, "push"),
    card("aegis", "星镜护盾", "pulse", 0, 2200, "orbit"),
    card("void", "蚀日涡", "pulse", 38, 2600, "wide"),
    card("meteor", "流星雨", "pulse", 30, 2600, "wide"),
    card("thorn", "荆棘囚笼", "pulse", 16, 2100, "push"),
    card("blade", "千刃归一", "slash", 34, 2100, "wide"),
    card("tide", "沧海潮生", "pulse", 28, 2400, "orbit"),
    card("butterfly", "蝶灵回春", "heal", -32, 2600, "wide"),
];

#[derive(Default)]
pub struct Renderer {
    canvas: Canvas,
    pub stage: u32,
    pub phase: f32,
}

impl Renderer {
    /// RGBA8, straight alpha. The slice belongs to this renderer until its next draw.
    pub fn render(
        &mut self,
        index: usize,
        progress: f64,
        front: bool,
        size: usize,
    ) -> Option<&[u8]> {
        let id = PRESETS.get(index)?.id;
        if !(0.0..=1.0).contains(&progress) || !matches!(size, 256 | 384 | 512 | 768) {
            return None;
        }
        let (stage, local) = if progress < 0.20 {
            (0, progress / 0.20)
        } else if progress < IMPACT {
            (1, (progress - 0.20) / (IMPACT - 0.20))
        } else {
            (2, (progress - IMPACT) / (1.0 - IMPACT))
        };
        self.stage = stage;
        self.phase = local as f32;
        self.canvas.begin(size);
        let fade = (progress / 0.065).min((1. - progress) / 0.24).clamp(0., 1.);
        if fade == 0. {
            return None;
        }
        self.canvas.opacity = (fade * fade * (3. - 2. * fade)) as f32;
        art::draw(
            &mut self.canvas,
            id,
            ["cast", "flight", "hit"][stage as usize],
            self.phase,
            front,
        );
        self.canvas.finish()
    }
}
