//! A battle is an ordered, editable shot list, not a game engine. Users supply
//! every actor, target, result and round. Native validation and WASM use the
//! same timing, HP replay, projection and depth order, including offline export.
use crate::builtin_cast::MAIN_CAST;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

type Result<T> = std::result::Result<T, String>;
const MAX_ACTIONS: usize = 160;
const IMPACT: f64 = 0.48;

#[derive(Deserialize)]
struct Log {
    version: u8,
    cast: Vec<Actor>,
    skills: Vec<Skill>,
    moves: Vec<Action>,
}
#[derive(Deserialize)]
struct Actor {
    id: u32,
    name: String,
    src: String,
    hp: i32,
    x: i16,
    z: i16,
}
#[derive(Deserialize)]
struct Skill {
    id: u32,
    name: String,
    style: String,
    #[serde(default)]
    frames: Vec<String>,
}
#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Shot {
    Wide,
    Push,
    Orbit,
}
#[derive(Deserialize)]
struct Action {
    id: u32,
    round: u32,
    actor: u32,
    target: u32,
    skill: u32,
    amount: i32,
    ms: u32,
    shot: Shot,
}
fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 24 && !name.chars().any(char::is_control)
}
/// Native asset indexing must use exactly the same local texture keys as the renderer.
pub fn texture(src: &str) -> bool {
    src.strip_prefix("@texture/")
        .and_then(|s| s.strip_suffix(".png"))
        .is_some_and(|s| {
            !s.is_empty()
                && s.len() <= 240
                && s.chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
        })
}
fn valid_position(x: i16, z: i16) -> bool {
    (-3..=3).contains(&x) && (-2..=2).contains(&z)
}
fn parse(data: &Value) -> Result<Log> {
    let log = Log::deserialize(data)
        .map_err(|_| "战斗日志字段不完整，请检查回合、角色和技能数据".to_owned())?;
    if log.version != 1
        || !(2..=10).contains(&log.cast.len())
        || !(1..=16).contains(&log.skills.len())
        || log.moves.len() > MAX_ACTIONS
    {
        return Err("战斗日志需要 2–10 名角色、1–16 个技能，最多 160 次行动".into());
    }
    let mut actors = BTreeSet::new();
    let mut tiles = BTreeSet::new();
    for a in &log.cast {
        if a.id == 0
            || !actors.insert(a.id)
            || !valid_name(&a.name)
            || !(1..=999_999).contains(&a.hp)
        {
            return Err("请检查角色编号、姓名和初始 HP（1–999999）".into());
        }
        if !texture(&a.src)
            && !MAIN_CAST
                .iter()
                .any(|r| r.variants.iter().any(|v| v.1 == a.src))
        {
            return Err("人物图片必须使用内置立绘或已导入的本地图片".into());
        }
        if !valid_position(a.x, a.z) || !tiles.insert((a.x, a.z)) {
            return Err("站位超出棋盘或重叠，请为每个角色选一个空格".into());
        }
    }
    let mut skills = BTreeSet::new();
    let mut total_frames = 0;
    for skill in &log.skills {
        total_frames += skill.frames.len();
        if skill.id == 0
            || !skills.insert(skill.id)
            || !valid_name(&skill.name)
            || !matches!(skill.style.as_str(), "slash" | "pulse" | "heal" | "frames")
        {
            return Err("技能名称或动画类型无效".into());
        }
        if skill.frames.len() > 60
            || total_frames > 240
            || (skill.style == "frames") == skill.frames.is_empty()
            || !skill.frames.iter().all(|f| texture(f))
        {
            return Err("自定义技能需要 1–60 张本地序列帧，总数不超过 240 张".into());
        }
    }
    let mut ids = BTreeSet::new();
    let mut last = 1;
    let mut duration = 0u64;
    for (i, m) in log.moves.iter().enumerate() {
        if m.id == 0
            || !ids.insert(m.id)
            || !actors.contains(&m.actor)
            || !actors.contains(&m.target)
            || !skills.contains(&m.skill)
        {
            return Err(format!(
                "第 {} 次行动引用了不存在的角色或技能，或编号重复",
                i + 1
            ));
        }
        if m.round < last
            || m.round > 9999
            || !(600..=8000).contains(&m.ms)
            || !(-999_999..=999_999).contains(&m.amount)
        {
            return Err(format!(
                "第 {} 次行动无效：回合需递增或相同，镜头为 0.6–8 秒，伤害绝对值不超过 999999",
                i + 1
            ));
        }
        last = m.round;
        duration += u64::from(m.ms);
    }
    if duration > 600_000 {
        return Err("单段战斗演出最多 10 分钟，请拆成两段".into());
    }
    Ok(log)
}
pub(crate) fn validate(data: &Value) -> Result<()> {
    parse(data).map(|_| ())
}

/// Round cumulative times instead of rounding each duration: fractional frames
/// otherwise compound into visible drift on long logs and non-integer rates.
fn plan(log: Log, fps: f64) -> Result<Value> {
    if !(1.0..=240.0).contains(&fps) {
        return Err("战斗演出的帧率无效".into());
    }
    let mut hp: Vec<_> = log.cast.iter().map(|c| c.hp).collect();
    let mut rows = Vec::with_capacity(log.moves.len());
    let mut camera = Vec::new();
    let mut start = 0u32;
    let mut elapsed = 0u32;
    for action in &log.moves {
        let actor = log
            .cast
            .iter()
            .position(|c| c.id == action.actor)
            .ok_or("行动角色不存在")?;
        let target = log
            .cast
            .iter()
            .position(|c| c.id == action.target)
            .ok_or("目标角色不存在")?;
        let skill = log
            .skills
            .iter()
            .position(|s| s.id == action.skill)
            .ok_or("技能不存在")?;
        elapsed += action.ms;
        let end = ((f64::from(elapsed) * fps / 1000.).round() as u32).max(start + 1);
        let hit = start + (f64::from(end - start - 1) * IMPACT).round() as u32;
        let before = hp.clone();
        hp[target] = (hp[target] - action.amount).clamp(0, log.cast[target].hp);
        rows.push(json!({"id":action.id,"round":action.round,"actor":actor,"target":target,"skill":skill,"start":start,"hit":hit,"end":end,"before":before,"after":hp}));
        // Real transform keys on the board layer, editable like any scene.
        camera.push(json!([start, 960, 540, 100, 0]));
        if hit > start && hit + 1 < end && action.shot != Shot::Wide {
            let side = if log.cast[actor].x > log.cast[target].x {
                1
            } else {
                -1
            };
            camera.push(json!([
                hit,
                960 + side * 16,
                546,
                if action.shot == Shot::Orbit { 105 } else { 108 },
                0
            ]));
        }
        if end > start + 1 {
            camera.push(json!([end - 1, 960, 540, 100, 0]));
        }
        start = end;
    }
    Ok(json!({"items":rows,"total":start,"camera":camera,"hp":hp}))
}

#[derive(Deserialize)]
struct Frame {
    tiles: Vec<[i16; 2]>,
    actor: usize,
    target: usize,
    shot: Shot,
    progress: f64,
    frames: usize,
}
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// Look at the board from a camera moving about its vertical axis. World
/// units are tiles. Both grid vertices and upright standees use the same lens.
fn project(f: Frame) -> Result<Value> {
    if !(2..=10).contains(&f.tiles.len())
        || f.actor >= f.tiles.len()
        || f.target >= f.tiles.len()
        || f.frames > 60
        || !f.tiles.iter().all(|p| valid_position(p[0], p[1]))
        || !(0.0..=1.0).contains(&f.progress)
    {
        return Err("棋盘坐标或镜头时间无效".into());
    }
    let p = f.progress;
    let step = smooth((p - 0.12) / 0.30) * (1. - smooth((p - 0.55) / 0.38));
    let focus = smooth(p / 0.45) * (1. - smooth((p - 0.64) / 0.36));
    let kick = if p < IMPACT {
        0.
    } else {
        (1. - (p - IMPACT) / 0.25).max(0.)
    };
    let world = |i: usize| (f64::from(f.tiles[i][0]), f64::from(f.tiles[i][1]));
    let (ax, az) = world(f.actor);
    let (tx, tz) = world(f.target);
    let (yaw, tilt, distance, tracking) = match f.shot {
        Shot::Wide => (0.0_f64, 0.60_f64, 11.9, 0.),
        Shot::Push => (
            0.08 * focus,
            0.60 - focus * 0.19,
            11.9 - 3.1 * focus,
            0.61 * focus,
        ),
        Shot::Orbit => (
            0.46 * (p * std::f64::consts::TAU).sin(),
            0.60 - focus * 0.12,
            11.9 - 1.6 * focus,
            0.36 * focus,
        ),
    };
    let (sy, cy) = yaw.sin_cos();
    let (st, ct) = tilt.sin_cos();
    let lens = |x: f64, y: f64, z: f64| {
        let (dx, dz) = (x - tx * tracking, z - tz * tracking);
        let side = cy * dx - sy * dz;
        let front = sy * dx + cy * dz;
        let depth = distance - front * ct - y * st;
        let k = 1900. / depth.max(1.);
        [960. + k * side, 635. + k * (front * st - y * ct), depth]
    };
    let grid: Vec<_> = (0..8)
        .map(|j| {
            (0..10)
                .map(|i| {
                    let [x, y, _] = lens(f64::from(i) - 4.5, 0., f64::from(j) - 3.5);
                    [x.round(), y.round()]
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let mut figures = Vec::new();
    for i in 0..f.tiles.len() {
        let (mut x, mut z) = world(i);
        if i == f.actor {
            x += (tx - ax) * 0.56 * step;
            z += (tz - az) * 0.56 * step;
        }
        if i == f.target && i != f.actor {
            x += (tx - ax).signum() * 0.22 * kick;
        }
        let [u, v, depth] = lens(x, 0., z);
        figures.push((
            depth,
            json!({"index":i,"x":u,"y":v,"height":3100./depth,"depth":depth}),
        ));
    }
    figures.sort_by(|a, b| b.0.total_cmp(&a.0));
    let ordered: Vec<Value> = figures.into_iter().map(|x| x.1).collect();
    let phase = ((p - 0.30) / 0.44).clamp(0., 1.);
    let frame = ((f.frames as f64 * phase) as usize).min(f.frames.saturating_sub(1));
    Ok(
        json!({"grid":grid,"figures":ordered,"step":step,"kick":kick,"phase":phase,"frame":frame,"active":(0.30..=0.74).contains(&p)}),
    )
}
pub(crate) fn dispatch(op: &str, r: &Value) -> Result<Value> {
    match op {
        "battle.plan" => plan(parse(&r["log"])?, r["fps"].as_f64().unwrap_or(30.)),
        "battle.frame" => project(Frame::deserialize(r).map_err(|_| "镜头参数不完整".to_owned())?),
        _ => Err("未知的战斗演出操作".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> Value {
        json!({"version":1,"cast":[{"id":4,"name":"小白","hp":80,"src":"bai-normal","x":-2,"z":1},{"id":7,"name":"小黑","hp":95,"src":"hei-normal","x":2,"z":-1}],
        "skills":[{"id":10,"name":"交锋","style":"slash"}],
        "moves":[{"id":101,"round":1,"actor":4,"target":7,"skill":10,"amount":17,"ms":1750,"shot":"push"},
        {"id":102,"round":2,"actor":7,"target":7,"skill":10,"amount":-7,"ms":1750,"shot":"wide"}]})
    }
    #[test]
    fn replay_edits_and_healing_without_mutating_input() {
        let mut log = example();
        let a = plan(parse(&log).unwrap(), 30.).unwrap();
        assert_eq!(a["total"], 105);
        assert_eq!(a["items"][0]["end"], a["items"][1]["start"]);
        assert_eq!(a["items"][1]["before"], json!([80, 78]));
        assert_eq!(a["hp"], json!([80, 85]));
        log["moves"][0]["amount"] = json!(125);
        let b = plan(parse(&log).unwrap(), 30.).unwrap();
        assert_eq!(b["items"][1]["before"], json!([80, 0]));
        assert_eq!(b["hp"], json!([80, 7]));
        assert_eq!(log["cast"][1]["hp"], 95);
        assert_eq!(b["camera"][1][0], b["items"][0]["hit"]);
        log["moves"][0]["amount"] = json!(-99);
        assert_eq!(
            plan(parse(&log).unwrap(), 30.).unwrap()["hp"],
            json!([80, 95])
        );
    }
    #[test]
    fn reject_unknown_media_references_overlaps_and_backwards_rounds() {
        for (path, v) in [
            ("/cast/0/src", json!("@texture/../bad.png")),
            ("/cast/1/id", json!(4)),
            ("/moves/1/skill", json!(9)),
            ("/moves/1/target", json!(0)),
            ("/moves/1/ms", json!(-100)),
            ("/moves/0/round", json!(3)),
            ("/skills/0/style", json!("frames")),
            ("/cast/0/x", json!(5)),
        ] {
            let mut log = example();
            *log.pointer_mut(path).unwrap() = v;
            assert!(validate(&log).is_err(), "{path}");
        }
        let mut log = example();
        log["cast"][0]["x"] = json!(2);
        log["cast"][0]["z"] = json!(-1);
        assert!(validate(&log).is_err());
        log["cast"][0]["x"] = json!(1);
        log["skills"][0] =
            json!({"id":10,"name":"自定义","style":"frames","frames":["@texture/霜-123.png"]});
        assert!(validate(&log).is_ok());
    }
    #[test]
    fn depth_order_perspective_and_repeatable_sampling() {
        let view = |p: f64| {
            project(Frame {
                tiles: vec![[-2, 2], [2, -2]],
                actor: 0,
                target: 1,
                shot: Shot::Orbit,
                progress: p,
                frames: 12,
            })
            .unwrap()
        };
        let a = view(0.);
        assert_eq!(a["figures"][0]["index"], 1);
        assert!(
            a["figures"][1]["height"].as_f64().unwrap()
                > a["figures"][0]["height"].as_f64().unwrap()
        );
        let hit = view(0.48);
        assert!(hit["active"].as_bool().unwrap());
        assert_eq!(hit["frame"], 4);
        assert_ne!(hit["grid"], a["grid"]);
        assert_eq!(hit, view(0.48));
        assert_eq!(view(1.)["grid"], a["grid"]);
    }
    #[test]
    fn log_round_trips_with_real_composition_and_rule_dispatch() {
        let request = json!({"op":"battle.plan","fps":30,"log":example()});
        let compiled = crate::rules::dispatch(&request).unwrap();
        assert_eq!(compiled["total"], 105);
        let data = json!({"版本":2,"帧率":30,"图层":[{"类型":"场景","编号":1,"名称":"战棋","素材":"black","入点":0,"出点":105,"关键帧":[[0,960,540,100,0,100,"平滑"]],"battleLog":example()}]});
        let line = format!("<compose>:name=战棋,time=(0,105),data={data}");
        let decoded = crate::rules::decode(&line).unwrap();
        assert_eq!(decoded["layers"][0]["extra"]["battleLog"], example());
        let encoded = crate::rules::dispatch(&json!({"op":"encode","doc":decoded})).unwrap();
        assert_eq!(
            crate::rules::decode(encoded.as_str().unwrap()).unwrap()["layers"][0]["extra"]
                ["battleLog"],
            example()
        );
    }
}
