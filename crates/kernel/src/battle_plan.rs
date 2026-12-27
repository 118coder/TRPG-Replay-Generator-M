//! A shot list, not an automatic game: validation, replay, paths and perspective
//! are shared by the editor, native project reader, WASM and offline renderer.
use crate::builtin_cast::MAIN_CAST;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

type Result<T> = std::result::Result<T, String>;
type Tile = [i16; 2];
const MAX_ACTIONS: usize = 160;
const MAX_STEPS: usize = 32;
const IMPACT: f64 = 0.48;

#[derive(Deserialize)]
struct Log {
    version: u8,
    cast: Vec<Actor>,
    skills: Vec<Skill>,
    moves: Vec<Action>,
    lineup: Option<Vec<u32>>,
    #[serde(default)]
    view: View,
}
#[derive(Deserialize)]
struct Actor {
    id: u32,
    name: String,
    src: String,
    hp: i32,
    x: i16,
    z: i16,
    // Old logs have no loadout. An explicit empty list means no attacking skills.
    #[serde(rename = "skillIds")]
    skill_ids: Option<Vec<u32>>,
}
#[derive(Deserialize)]
struct Skill {
    id: u32,
    name: String,
    style: String,
    #[serde(default)]
    frames: Vec<String>,
    #[serde(default, rename = "castFrames")]
    cast_frames: Vec<String>,
    #[serde(default, rename = "flightFrames")]
    flight_frames: Vec<String>,
}
#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Shot {
    Wide,
    Push,
    Orbit,
}
#[derive(Deserialize, Clone, Copy, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    #[default]
    Attack,
    Walk,
    Say,
    Interact,
}
#[derive(Deserialize)]
struct Action {
    id: u32,
    round: u32,
    actor: u32,
    target: u32,
    #[serde(default)]
    kind: Kind,
    #[serde(default)]
    skill: u32,
    #[serde(default)]
    amount: i32,
    #[serde(default)]
    path: Vec<Tile>,
    #[serde(default)]
    text: String,
    #[serde(default)]
    gesture: String,
    ms: u32,
    shot: Shot,
}
#[derive(Deserialize, Clone, Copy)]
struct View {
    yaw: f64,
    pitch: f64,
    zoom: f64,
}
impl Default for View {
    fn default() -> Self {
        Self {
            yaw: 0.,
            pitch: 0.,
            zoom: 1.,
        }
    }
}
impl View {
    fn valid(&self) -> bool {
        (-180.0..=180.0).contains(&self.yaw)
            && (-15.0..=35.0).contains(&self.pitch)
            && (0.7..=1.5).contains(&self.zoom)
    }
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
fn valid_position([x, z]: Tile) -> bool {
    (-3..=3).contains(&x) && (-2..=2).contains(&z)
}
// The same neighbouring cells power the clickable map and replay validation.
fn neighbours([x, z]: Tile, occupied: &[Tile]) -> Vec<Tile> {
    [[x - 1, z], [x + 1, z], [x, z - 1], [x, z + 1]]
        .into_iter()
        .filter(|p| valid_position(*p) && !occupied.contains(p))
        .collect()
}
fn check_path(start: Tile, occupied: &[Tile], path: &[Tile]) -> Result<Tile> {
    if path.len() > MAX_STEPS {
        return Err("一次最多走 32 格，请分两次移动".into());
    }
    let mut pos = start;
    for (step, p) in path.iter().enumerate() {
        if !neighbours(pos, occupied).contains(p) {
            return Err(format!(
                "路线第 {} 步不通，只能走到上下左右相邻的空格",
                step + 1
            ));
        }
        pos = *p;
    }
    Ok(pos)
}
struct Beat {
    actor: usize,
    target: usize,
    skill: Option<usize>,
    tiles: Vec<Tile>,
}
struct Replay {
    log: Log,
    active: Vec<usize>,
    beats: Vec<Beat>,
    tiles: Vec<Tile>,
}
fn parse(data: &Value) -> Result<Replay> {
    let log = Log::deserialize(data)
        .map_err(|_| "战斗剧本字段不完整，请检查回合、角色和技能卡".to_owned())?;
    if !matches!(log.version, 1 | 2)
        || !(2..=10).contains(&log.cast.len())
        || !(1..=16).contains(&log.skills.len())
        || log.moves.len() > MAX_ACTIONS
    {
        return Err("战斗剧本需要 2–10 名角色、1–16 个技能，最多 160 步".into());
    }
    if !log.view.valid() {
        return Err("镜头角度或缩放超出范围".into());
    }
    let mut skills = BTreeSet::new();
    let mut count = 0;
    for skill in &log.skills {
        if skill.id == 0
            || !skills.insert(skill.id)
            || !valid_name(&skill.name)
            || !matches!(skill.style.as_str(), "slash" | "pulse" | "heal" | "frames")
            || (skill.style == "frames") == skill.frames.is_empty()
        {
            return Err("请检查技能卡名称和命中动画".into());
        }
        for seq in [&skill.cast_frames, &skill.flight_frames, &skill.frames] {
            count += seq.len();
            if seq.len() > 60 || count > 240 || !seq.iter().all(|src| texture(src)) {
                return Err("每段动画最多 60 张本地序列帧，全部技能合计不超过 240 张".into());
            }
        }
    }
    let mut ids = BTreeSet::new();
    let mut tiles = Vec::new();
    let mut active = Vec::new();
    for (i, a) in log.cast.iter().enumerate() {
        if a.id == 0 || !ids.insert(a.id) || !valid_name(&a.name) || !(1..=999_999).contains(&a.hp)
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
        if let Some(held) = &a.skill_ids {
            if held.len() > skills.len()
                || held.iter().collect::<BTreeSet<_>>().len() != held.len()
                || !held.iter().all(|k| skills.contains(k))
            {
                return Err(format!("{} 持有的技能不存在或重复", a.name));
            }
        }
        if !valid_position([a.x, a.z]) || tiles.contains(&[a.x, a.z]) {
            return Err("站位超出棋盘或重叠，请为每个角色选一个空格".into());
        }
        tiles.push([a.x, a.z]);
        if log.lineup.as_ref().is_none_or(|line| line.contains(&a.id)) {
            active.push(i);
        }
    }
    if active.len() < 2
        || log
            .lineup
            .as_ref()
            .is_some_and(|line| line.len() != active.len())
    {
        return Err("请选择至少 2 名不同的上场角色".into());
    }
    let mut seen = BTreeSet::new();
    let mut last = 1;
    let mut duration = 0u64;
    let mut beats = Vec::new();
    let on_board = |id| active.iter().copied().find(|&j| log.cast[j].id == id);
    for (i, m) in log.moves.iter().enumerate() {
        let err = |why: &str| format!("第 {} 步：{why}", i + 1);
        let actor = on_board(m.actor).ok_or_else(|| err("行动角色未上场"))?;
        let target = on_board(m.target).ok_or_else(|| err("目标未上场"))?;
        if m.id == 0
            || !seen.insert(m.id)
            || m.round < last
            || m.round > 9999
            || !(600..=if m.kind == Kind::Say { 60000 } else { 8000 }).contains(&m.ms)
            || !(-999_999..=999_999).contains(&m.amount)
        {
            return Err(err("请检查回合、时长和数值，回合不能倒退"));
        }
        if (m.kind != Kind::Attack && (m.amount != 0 || m.skill != 0))
            || (m.kind != Kind::Walk && !m.path.is_empty())
            || (m.kind != Kind::Say && !m.text.is_empty())
            || (m.kind != Kind::Interact && !m.gesture.is_empty())
        {
            return Err(err("行动类型和内容不符"));
        }
        let mut beat = Beat {
            actor,
            target,
            skill: None,
            tiles: tiles.clone(),
        };
        match m.kind {
            Kind::Attack => {
                beat.skill = log.skills.iter().position(|s| s.id == m.skill);
                if beat.skill.is_none()
                    || log.cast[actor]
                        .skill_ids
                        .as_ref()
                        .is_some_and(|held| !held.contains(&m.skill))
                {
                    return Err(err("出手人没有这张技能卡，请先在角色卡里勾选"));
                }
            }
            Kind::Walk => {
                if target != actor || m.path.is_empty() {
                    return Err(err("请先为行动角色选择路线"));
                }
                let occupied = active
                    .iter()
                    .filter(|&&j| j != actor)
                    .map(|&j| tiles[j])
                    .collect::<Vec<_>>();
                tiles[actor] =
                    check_path(tiles[actor], &occupied, &m.path).map_err(|msg| err(&msg))?;
            }
            Kind::Say => {
                if target != actor
                    || m.text.trim().is_empty()
                    || m.text.chars().count() > 120
                    || m.text.chars().any(char::is_control)
                {
                    return Err(err("请填写 1–120 字的单句对白"));
                }
            }
            Kind::Interact => {
                if actor == target || !matches!(m.gesture.as_str(), "nod" | "cheer" | "bow") {
                    return Err(err("请选择另一名角色互动，并指定动作"));
                }
            }
        }
        last = m.round;
        duration += u64::from(m.ms);
        beats.push(beat);
    }
    if duration > 600_000 {
        return Err("单段战斗演出最多 10 分钟，请拆成两段".into());
    }
    Ok(Replay {
        log,
        active,
        beats,
        tiles,
    })
}
pub(crate) fn validate(data: &Value) -> Result<()> {
    parse(data).map(|_| ())
}

/// Use cumulative duration: rounding individual clips would drift at 23.976 fps.
fn plan(replay: Replay, fps: f64) -> Result<Value> {
    if !(1.0..=240.0).contains(&fps) {
        return Err("战斗演出的帧率无效".into());
    }
    let Replay {
        log,
        active,
        beats,
        tiles,
    } = replay;
    let mut hp: Vec<_> = log.cast.iter().map(|a| a.hp).collect();
    let mut rows = Vec::with_capacity(beats.len());
    let mut camera = Vec::new();
    let (mut start, mut elapsed) = (0u32, 0u32);
    for (action, b) in log.moves.iter().zip(beats) {
        elapsed += action.ms;
        let end = ((f64::from(elapsed) * fps / 1000.).round() as u32).max(start + 1);
        let hit = start + (f64::from(end - start - 1) * IMPACT).round() as u32;
        let before = hp.clone();
        if action.kind == Kind::Attack {
            hp[b.target] = (hp[b.target] - action.amount).clamp(0, log.cast[b.target].hp);
        }
        rows.push(json!({"id":action.id,"round":action.round,"actor":b.actor,"target":b.target,"skill":b.skill,"start":start,"hit":hit,"end":end,"before":before,"after":hp,"tiles":b.tiles}));
        camera.push(json!([start, 960, 540, 100, 0]));
        if hit > start && hit + 1 < end && action.shot != Shot::Wide {
            let side = if b.tiles[b.actor][0] > b.tiles[b.target][0] {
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
    Ok(json!({"items":rows,"total":start,"camera":camera,"hp":hp,"tiles":tiles,"active":active}))
}
#[derive(Deserialize)]
struct Route {
    start: Tile,
    occupied: Vec<Tile>,
    path: Vec<Tile>,
}
fn steps(route: Route) -> Result<Value> {
    if route.occupied.len() > 9
        || !valid_position(route.start)
        || !route.occupied.iter().all(|&p| valid_position(p))
    {
        return Err("棋盘位置无效".into());
    }
    let end = check_path(route.start, &route.occupied, &route.path)?;
    let cells = if route.path.len() == MAX_STEPS {
        vec![]
    } else {
        neighbours(end, &route.occupied)
    };
    Ok(json!({"end":end,"cells":cells}))
}
#[derive(Deserialize)]
struct Frame {
    tiles: Vec<Tile>,
    actor: usize,
    target: usize,
    shot: Shot,
    progress: f64,
    frames: usize,
    active_ids: Option<Vec<usize>>,
    #[serde(default)]
    kind: Kind,
    #[serde(default)]
    path: Vec<Tile>,
    #[serde(default)]
    view: View,
    #[serde(default)]
    cast: usize,
    #[serde(default)]
    flight: usize,
    #[serde(default)]
    staged: bool,
}
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn walk_at(start: Tile, path: &[Tile], p: f64) -> (f64, f64) {
    let d = p * path.len() as f64;
    let n = d as usize;
    let from = if n == 0 { start } else { path[n - 1] };
    let to = path.get(n).unwrap_or(&from);
    let mix = |i: usize| f64::from(from[i]) + f64::from(to[i] - from[i]) * smooth(d.fract());
    (mix(0), mix(1))
}
// The impact frame is the first hit image and the *only* HP transition. Logs
// from the original editor retain their old pre-impact timing and projection.
fn effect(f: &Frame) -> (&'static str, f64, usize, bool) {
    let p = f.progress;
    let (stage, phase, count, active) = if f.kind != Kind::Attack {
        ("none", 0., 0, false)
    } else if !f.staged {
        (
            "hit",
            (p - 0.30) / 0.44,
            f.frames,
            (0.30..=0.74).contains(&p),
        )
    } else if p >= IMPACT {
        ("hit", (p - IMPACT) / 0.42, f.frames, p <= 0.9)
    } else if f.flight > 0 && (f.cast == 0 || p >= 0.2) {
        let start = if f.cast == 0 { 0. } else { 0.2 };
        ("flight", (p - start) / (IMPACT - start), f.flight, true)
    } else {
        (
            "cast",
            p / if f.flight > 0 { 0.2 } else { IMPACT },
            f.cast,
            f.cast > 0,
        )
    };
    let phase = phase.clamp(0., 1.);
    (
        stage,
        phase,
        ((count as f64 * phase) as usize).min(count.saturating_sub(1)),
        active,
    )
}
/// Shared pinhole camera: project the same world-space grid, feet and moving path.
fn project(f: Frame) -> Result<Value> {
    if !(2..=10).contains(&f.tiles.len())
        || f.actor >= f.tiles.len()
        || f.target >= f.tiles.len()
        || !f.view.valid()
        || f.frames.max(f.cast).max(f.flight) > 60
        || !f.tiles.iter().chain(&f.path).all(|&p| valid_position(p))
        || f.path.len() > MAX_STEPS
        || !(0.0..=1.0).contains(&f.progress)
        || f.active_ids
            .as_ref()
            .is_some_and(|ids| ids.len() > 10 || ids.iter().any(|&i| i >= f.tiles.len()))
    {
        return Err("棋盘坐标或镜头时间无效".into());
    }
    let p = f.progress;
    let step = if f.kind == Kind::Attack {
        smooth((p - 0.12) / 0.30) * (1. - smooth((p - 0.55) / 0.38))
    } else {
        0.
    };
    let focus = smooth(p / 0.45) * (1. - smooth((p - 0.64) / 0.36));
    let kick = if p < IMPACT || f.kind != Kind::Attack {
        0.
    } else {
        (1. - (p - IMPACT) / 0.25).max(0.)
    };
    let world = |i: usize| (f64::from(f.tiles[i][0]), f64::from(f.tiles[i][1]));
    let (ax, az) = world(f.actor);
    let (tx, tz) = world(f.target);
    let walk = walk_at(f.tiles[f.actor], &f.path, p);
    let (cx, cz) = match f.kind {
        Kind::Walk => walk,
        Kind::Interact => ((ax + tx) / 2., (az + tz) / 2.),
        _ => (tx, tz),
    };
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
    let (sy, cy) = (yaw + f.view.yaw.to_radians()).sin_cos();
    let (st, ct) = (tilt + f.view.pitch.to_radians()).sin_cos();
    let lens = |x: f64, y: f64, z: f64| {
        let (dx, dz) = (x - cx * tracking, z - cz * tracking);
        let side = cy * dx - sy * dz;
        let front = sy * dx + cy * dz;
        let depth = distance - front * ct - y * st;
        let k = 1900. * f.view.zoom / depth.max(1.);
        [960. + k * side, 635. + k * (front * st - y * ct), depth]
    };
    let pad = if f.staged { 0 } else { 1 };
    let grid: Vec<_> = (0..6 + 2 * pad)
        .map(|j| {
            (0..8 + 2 * pad)
                .map(|i| {
                    let [x, y, _] = lens(f64::from(i - pad) - 3.5, 0., f64::from(j - pad) - 2.5);
                    [x.round(), y.round()]
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let mut figures = Vec::new();
    for i in 0..f.tiles.len() {
        if f.active_ids.as_ref().is_some_and(|ids| !ids.contains(&i)) {
            continue;
        }
        let (mut x, mut z) = world(i);
        if i == f.actor {
            if f.kind == Kind::Walk {
                (x, z) = walk;
            } else if !f.staged || f.flight == 0 {
                x += (tx - ax) * 0.56 * step;
                z += (tz - az) * 0.56 * step;
            }
        }
        if i == f.target && i != f.actor {
            x += (tx - ax).signum() * 0.22 * kick;
        }
        let [u, v, depth] = lens(x, 0., z);
        figures.push((depth,json!({"index":i,"x":u,"y":v,"height":3100.*f.view.zoom/depth,"depth":depth,"tile":[x,z]})));
    }
    figures.sort_by(|a, b| b.0.total_cmp(&a.0));
    let ordered: Vec<Value> = figures.into_iter().map(|x| x.1).collect();
    let (stage, phase, frame, active) = effect(&f);
    Ok(
        json!({"grid":grid,"figures":ordered,"step":step,"kick":kick,"stage":stage,"phase":phase,"frame":frame,"active":active}),
    )
}
pub(crate) fn dispatch(op: &str, r: &Value) -> Result<Value> {
    match op {
        "battle.plan" => plan(parse(&r["log"])?, r["fps"].as_f64().unwrap_or(30.)),
        "battle.frame" => project(Frame::deserialize(r).map_err(|_| "镜头参数不完整".to_owned())?),
        "battle.steps" => {
            steps(Route::deserialize(r).map_err(|_| "请先选一个上场角色".to_owned())?)
        }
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
                active_ids: None,
                kind: Kind::Attack,
                path: vec![],
                view: View::default(),
                cast: 0,
                flight: 0,
                staged: false,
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
    fn sequence() -> Value {
        let mut l = example();
        l["version"] = json!(2);
        l["cast"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":9,"name":"候场","hp":20,"src":"bai-angry","x":-1,"z":1}));
        l["lineup"] = json!([4, 7]);
        l["cast"][0]["skillIds"] = json!([10]);
        l["moves"] = json!([
            {"id":1,"kind":"say","round":1,"actor":4,"target":4,"text":"轮到我了！","ms":1200,"shot":"push"},
            {"id":2,"kind":"walk","round":1,"actor":4,"target":4,"path":[[-1,1],[0,1],[0,0]],"ms":1200,"shot":"push"},
            {"id":3,"kind":"interact","round":1,"actor":4,"target":7,"gesture":"nod","ms":800,"shot":"wide"},
            {"id":4,"kind":"attack","round":1,"actor":4,"target":7,"skill":10,"amount":8,"ms":1700,"shot":"orbit"}]);
        l
    }
    #[test]
    fn speech_then_walk_then_hit_round_trip() {
        let l = sequence();
        let p = plan(parse(&l).unwrap(), 25.).unwrap();
        assert_eq!(p["active"], json!([0, 1]));
        assert_eq!(p["items"][1]["start"], 30);
        assert_eq!(p["items"][1]["tiles"][0], json!([-2, 1]));
        assert_eq!(p["items"][2]["tiles"][0], json!([0, 0]));
        assert_eq!(p["items"][3]["before"], json!([80, 95, 20]));
        assert_eq!(p["hp"], json!([80, 87, 20]));
        let data = json!({"版本":2,"帧率":25,"图层":[{"类型":"场景","编号":1,"素材":"black","关键帧":[[0,960,540]],"battleLog":l}]});
        let d =
            crate::rules::decode(&format!("<compose>:name=战棋,time=(0,123),data={data}")).unwrap();
        let encoded = crate::rules::dispatch(&json!({"op":"encode","doc":d})).unwrap();
        assert_eq!(
            crate::rules::decode(encoded.as_str().unwrap()).unwrap()["layers"][0]["extra"]
                ["battleLog"],
            l
        );
    }
    #[test]
    fn rejects_benched_actors_unowned_attacks_collisions_and_invalid_dialogue() {
        let l = sequence();
        for (key, val) in [
            ("/lineup", json!([4, 4])),
            ("/lineup", json!([4, 7, 9])),
            ("/moves/2/target", json!(9)),
            ("/moves/0/text", json!("  ")),
            ("/moves/1/path", json!([[0, 1]])),
            ("/cast/0/skillIds", json!([])),
            ("/moves/2/gesture", json!("???")),
            ("/moves/1/amount", json!(1)),
            ("/skills/0/flightFrames", json!(["@texture/../flight.png"])),
            ("/skills/0/castFrames", json!(vec!["@texture/a.png"; 61])),
        ] {
            let mut bad = l.clone();
            let (parent, field) = key.rsplit_once('/').unwrap();
            bad.pointer_mut(parent).unwrap()[field] = val;
            assert!(validate(&bad).is_err(), "{key}");
        }
        let mut other = l;
        other["moves"][1]["path"] = json!([[-1, 1], [0, 1], [1, 1], [2, 1], [2, 0], [2, -1]]);
        assert!(validate(&other).is_err());
    }
    #[test]
    fn sampling_one_step_per_tile_and_three_effect_stages() {
        let mut req = json!({"tiles":[[-2,1],[2,-1],[0,2]],"actor":0,"target":1,"shot":"wide","progress":0,"frames":8,"cast":5,"flight":4,"staged":true,"active_ids":[0,1]});
        for (p, stage) in [
            (0.1, "cast"),
            (0.2, "flight"),
            (0.479, "flight"),
            (0.48, "hit"),
        ] {
            req["progress"] = json!(p);
            let frame = dispatch("battle.frame", &req).unwrap();
            assert_eq!(frame["stage"], stage);
            assert_eq!(frame["figures"].as_array().unwrap().len(), 2);
            if p == 0.48 {
                assert_eq!(frame["frame"], 0);
            }
        }
        req["kind"] = json!("walk");
        req["path"] = json!([[-1, 1], [-1, 0]]);
        req["progress"] = json!(0.5);
        let a = dispatch("battle.frame", &req).unwrap();
        assert_eq!(a["figures"][1]["tile"], json!([-1.0, 1.0]));
        assert_eq!(a["kick"], 0.0);
        req["view"] = json!({"yaw":35,"pitch":4,"zoom":1.1});
        assert_ne!(a["grid"], dispatch("battle.frame", &req).unwrap()["grid"]);
        let cells = dispatch(
            "battle.steps",
            &json!({"start":[-3,2],"occupied":[[-2,2]],"path":[]}),
        )
        .unwrap();
        assert_eq!(cells["cells"], json!([[-3, 1]]));
    }
}
