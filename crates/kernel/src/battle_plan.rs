//! A shot list, not an automatic game: validation, replay, paths and perspective
//! are shared by the editor, native project reader, WASM and offline renderer.
use crate::builtin_cast::MAIN_CAST;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

mod camera;
mod script;

type Result<T> = std::result::Result<T, String>;
type Tile = [i16; 2];
const MAX_ACTIONS: usize = 160;
use crate::battle_fx::IMPACT;

#[derive(Deserialize)]
struct Log {
    version: u8,
    #[serde(default)]
    map: Board,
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
    #[serde(rename = "faceCamera")]
    face_camera: Option<bool>,
}
#[derive(Deserialize)]
struct Skill {
    id: u32,
    name: String,
    style: String,
    preset: Option<String>,
    #[serde(rename = "fxX")]
    fx_x: Option<i16>,
    #[serde(rename = "fxY")]
    fx_y: Option<i16>,
    #[serde(rename = "fxScale")]
    fx_scale: Option<u16>,
    // Reference an Audio library entry, never a second copy of its file path.
    sound: Option<String>,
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
    Shoulder,
    First,
    Third,
}
#[derive(Deserialize, Clone, Copy, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    #[default]
    Attack,
    Walk,
    Say,
    Interact,
    Rotate,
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
    #[serde(default)]
    degrees: i16,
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
// The origin of stored tiles stays compatible with v1/v2. User coordinates
// start at (1,1) in the top left, independent of board size and camera angle.
#[derive(Deserialize, Clone)]
#[serde(default)]
struct Board {
    cols: i16,
    rows: i16,
    src: String,
    width: i16,
    height: i16,
    dx: i16,
    dy: i16,
    lines: i16,
    rotation: i16,
}
impl Default for Board {
    fn default() -> Self {
        Self {
            cols: 7,
            rows: 5,
            src: String::new(),
            width: 100,
            height: 100,
            dx: 0,
            dy: 0,
            lines: 52,
            rotation: 0,
        }
    }
}
impl Board {
    fn check(&self) -> Result<()> {
        if !(2..=20).contains(&self.cols) || !(2..=20).contains(&self.rows) {
            return Err("地图的行数和列数需为 2–20 的整数".into());
        }
        if !(-360..=360).contains(&self.rotation) {
            return Err("地图初始角度需在 -360° 到 360° 之间".into());
        }
        if !self.src.is_empty() && !texture(&self.src) {
            return Err("地图必须使用已导入的本地图片".into());
        }
        if ![self.width, self.height]
            .iter()
            .all(|x| (25..=300).contains(x))
            || ![self.dx, self.dy].iter().all(|x| (-100..=100).contains(x))
            || !(0..=100).contains(&self.lines)
        {
            return Err("请检查地图宽高、偏移和格线浓度".into());
        }
        Ok(())
    }
    // The two most distant cells of a 20×20 map are 38 steps apart.
    fn step_limit(&self) -> usize {
        if self.cols > 7 || self.rows > 5 {
            48
        } else {
            32
        }
    }
    fn contains(&self, [x, z]: Tile) -> bool {
        (-3..self.cols - 3).contains(&x) && (-2..self.rows - 2).contains(&z)
    }
    fn neighbours(&self, [x, z]: Tile, occupied: &[Tile]) -> Vec<Tile> {
        [[x - 1, z], [x + 1, z], [x, z - 1], [x, z + 1]]
            .into_iter()
            .filter(|p| self.contains(*p) && !occupied.contains(p))
            .collect()
    }
}
// Only relocate stranded spawn points, never silently clip a recorded route.
fn resize(r: &Value) -> Result<Value> {
    let base = parse(&r["log"])?;
    let map =
        Board::deserialize(&r["map"]).map_err(|_| "请检查地图参数，行列必须为整数".to_owned())?;
    map.check()?;
    let mut next = r["log"].clone();
    next["map"] = r["map"].clone();
    next["version"] = json!(3);
    let mut occupied = base
        .log
        .cast
        .iter()
        .map(|a| [a.x, a.z])
        .filter(|&p| map.contains(p))
        .collect::<BTreeSet<_>>();
    let mut moved = Vec::new();
    for (i, a) in base.log.cast.iter().enumerate() {
        if map.contains([a.x, a.z]) {
            continue;
        }
        let [x, z] = (-2..map.rows - 2)
            .flat_map(|z| (-3..map.cols - 3).map(move |x| [x, z]))
            .filter(|t| !occupied.contains(t))
            .min_by_key(|[x, z]| (a.x - x).abs() + (a.z - z).abs())
            .ok_or("地图格子少于角色数，请扩大棋盘")?;
        occupied.insert([x, z]);
        next["cast"][i]["x"] = json!(x);
        next["cast"][i]["z"] = json!(z);
        moved.push(format!("{} → ({},{})", a.name, x + 4, z + 3));
    }
    validate(&next)?;
    Ok(json!({"log":next,"moved":moved}))
}
fn check_path(map: &Board, start: Tile, occupied: &[Tile], path: &[Tile]) -> Result<Tile> {
    if path.len() > map.step_limit() {
        return Err(format!("一次最多走 {} 格，请分两次移动", map.step_limit()));
    }
    let mut pos = start;
    for (step, p) in path.iter().enumerate() {
        if !map.neighbours(pos, occupied).contains(p) {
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
    log.map.check()?;
    if !matches!(log.version, 1..=3)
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
        // Keep future preset names readable via the base style on older players.
        if skill.preset.as_deref().is_some_and(|id| {
            id.is_empty()
                || id.len() > 48
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        }) || !(-100..=100).contains(&skill.fx_x.unwrap_or(0))
            || !(-100..=100).contains(&skill.fx_y.unwrap_or(0))
            || !(50..=180).contains(&skill.fx_scale.unwrap_or(100))
        {
            return Err("请检查技能预设，偏移范围为 ±100%，大小范围为 50%–180%".into());
        }
        if let Some(key) = &skill.sound {
            if key.trim().is_empty()
                || key.len() > 1024
                || key.contains(['/', '\\', ':'])
                || key.chars().any(char::is_control)
            {
                return Err("技能音效请选择媒体库中的音效名称，不要填写路径".into());
            }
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
        if !log.map.contains([a.x, a.z]) || tiles.contains(&[a.x, a.z]) {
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
        // A turn of the board has no owner. Index the first active tile only
        // as an internal projection anchor, never as a reference to its card.
        let (actor, target) = if m.kind == Kind::Rotate {
            if m.actor != 0
                || m.target != 0
                || m.shot != Shot::Wide
                || m.degrees == 0
                || !(-360..=360).contains(&m.degrees)
            {
                return Err(err(
                    "地图旋转请用非零整数 -360 到 360，全景镜头，不指定角色",
                ));
            }
            (active[0], active[0])
        } else {
            if m.degrees != 0 {
                return Err(err("只有地图旋转可指定角度"));
            }
            (
                on_board(m.actor).ok_or_else(|| err("行动角色未上场"))?,
                on_board(m.target).ok_or_else(|| err("目标未上场"))?,
            )
        };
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
            Kind::Rotate => {}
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
                tiles[actor] = check_path(&log.map, tiles[actor], &occupied, &m.path)
                    .map_err(|msg| err(&msg))?;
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
    let mut sounds = Vec::new();
    let mut camera = Vec::new();
    let mut old_camera = Vec::new();
    let mut turn = 0i32;
    let facing: Vec<_> = log
        .cast
        .iter()
        .map(|a| a.face_camera.unwrap_or(true))
        .collect();
    let (mut start, mut elapsed) = (0u32, 0u32);
    for (action, b) in log.moves.iter().zip(beats) {
        elapsed += action.ms;
        let end = ((f64::from(elapsed) * fps / 1000.).round() as u32).max(start + 1);
        let hit = start + (f64::from(end - start - 1) * IMPACT).round() as u32;
        let before = hp.clone();
        if action.kind == Kind::Attack {
            hp[b.target] = (hp[b.target] - action.amount).clamp(0, log.cast[b.target].hp);
            // One non-looping sound per cast. A new attack restarts even the same
            // skill. Keep the interval inside this action so edits cannot leave tails.
            if let Some(src) = b.skill.and_then(|i| log.skills[i].sound.as_deref()) {
                sounds.push(json!({"id":action.id,"src":src,"start":start,"end":end}));
            }
        }
        rows.push(json!({"id":action.id,"round":action.round,"actor":b.actor,"target":b.target,"skill":b.skill,"start":start,"hit":hit,"end":end,"before":before,"after":hp,"tiles":b.tiles,"turn":turn,"degrees":action.degrees}));
        turn += i32::from(action.degrees);
        let neutral = |frame| json!([frame, 960, 540, 100, 0]);
        camera.push(neutral(start));
        old_camera.push(neutral(start));
        // A walk is already framed by the lens. The pre-106 automatic layer
        // also zoomed on every footstep; recognise it without touching custom keys.
        if hit > start && hit + 1 < end && matches!(action.shot, Shot::Push | Shot::Orbit) {
            let side = if b.tiles[b.actor][0] > b.tiles[b.target][0] {
                1
            } else {
                -1
            };
            let key = json!([
                hit,
                960 + side * 16,
                546,
                if action.shot == Shot::Orbit { 105 } else { 108 },
                0
            ]);
            old_camera.push(key.clone());
            if action.kind != Kind::Walk {
                camera.push(key);
            }
        }
        if end > start + 1 {
            camera.push(neutral(end - 1));
            old_camera.push(neutral(end - 1));
        }
        start = end;
    }
    let legacy = (old_camera != camera).then_some(old_camera);
    let turntable = log.moves.iter().any(|m| m.kind == Kind::Rotate);
    Ok(
        json!({"items":rows,"sounds":sounds,"total":start,"camera":camera,"legacyCamera":legacy,"hp":hp,"tiles":tiles,"active":active,"turn":turn,"turntable":turntable,"facing":facing}),
    )
}
#[derive(Deserialize)]
struct Route {
    #[serde(default)]
    map: Board,
    start: Tile,
    occupied: Vec<Tile>,
    path: Vec<Tile>,
}
fn steps(route: Route) -> Result<Value> {
    route.map.check()?;
    if route.occupied.len() > 9
        || !route.map.contains(route.start)
        || !route.occupied.iter().all(|&p| route.map.contains(p))
    {
        return Err("棋盘位置无效".into());
    }
    let end = check_path(&route.map, route.start, &route.occupied, &route.path)?;
    let cells = if route.path.len() == route.map.step_limit() {
        vec![]
    } else {
        route.map.neighbours(end, &route.occupied)
    };
    Ok(json!({"end":end,"cells":cells}))
}
#[derive(Deserialize)]
struct Frame {
    map: Option<Board>,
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
    #[serde(default)]
    turn: i32,
    #[serde(default)]
    turntable: bool,
    #[serde(default)]
    degrees: i16,
    #[serde(default)]
    facing: Vec<bool>,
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
/// A single projected mesh for paint-only calls. The public JSON API remains
/// self-contained. An unchanged lens never needs another coordinate transfer.
#[derive(Default)]
pub struct ProjectionBuffer {
    last: Option<(camera::Rig, i16, i16, i16)>,
    data: Vec<i32>,
    generation: u32,
}

impl ProjectionBuffer {
    pub fn coordinates(&self) -> &[i32] {
        &self.data
    }

    pub fn sample(&mut self, request: &Value) -> Result<Value> {
        project_with_buffer(
            Frame::deserialize(request).map_err(|_| "镜头参数不完整".to_owned())?,
            Some(self),
        )
    }

    fn mesh(&mut self, rig: &camera::Rig, cols: i16, rows: i16, pad: i16) -> Value {
        let key = (rig.clone(), cols, rows, pad);
        if self.last.as_ref() != Some(&key) {
            let lens = rig.lens();
            self.data.clear();
            self.data.reserve((cols * rows * 2) as usize);
            for j in 0..rows {
                for i in 0..cols {
                    let (x, y) = vertex(i, j, pad);
                    let [u, v, _] = lens(x, y);
                    self.data.extend([u.round() as i32, v.round() as i32]);
                }
            }
            self.generation = self.generation.wrapping_add(1);
            self.last = Some(key);
        }
        json!([self.generation, cols, rows])
    }
}

fn vertex(i: i16, j: i16, pad: i16) -> (f64, f64) {
    (f64::from(i - pad) - 3.5, f64::from(j - pad) - 2.5)
}

fn project(f: Frame) -> Result<Value> {
    project_with_buffer(f, None)
}

/// Shared pinhole camera: project the same world-space grid, feet and moving path.
fn project_with_buffer(f: Frame, output: Option<&mut ProjectionBuffer>) -> Result<Value> {
    let board = f.map.clone().unwrap_or_default();
    board.check()?;
    if !(2..=10).contains(&f.tiles.len())
        || f.actor >= f.tiles.len()
        || f.target >= f.tiles.len()
        || !f.view.valid()
        || f.turn.unsigned_abs() > MAX_ACTIONS as u32 * 360
        || !(-360..=360).contains(&f.degrees)
        || (!f.facing.is_empty() && f.facing.len() != f.tiles.len())
        || f.frames.max(f.cast).max(f.flight) > 60
        || !f.tiles.iter().chain(&f.path).all(|&p| board.contains(p))
        || f.path.len() > board.step_limit()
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
    let kick = if p < IMPACT || f.kind != Kind::Attack {
        0.
    } else {
        (1. - (p - IMPACT) / 0.25).max(0.)
    };
    let world = |i: usize| (f64::from(f.tiles[i][0]), f64::from(f.tiles[i][1]));
    let (ax, az) = world(f.actor);
    let (tx, tz) = world(f.target);
    let walk = walk_at(f.tiles[f.actor], &f.path, p);
    let rig = camera::Rig::new(&f, &board, walk);
    let lens = rig.lens();
    let pad = if f.staged || f.map.is_some() { 0 } else { 1 };
    let (cols, rows) = (board.cols + 1 + 2 * pad, board.rows + 1 + 2 * pad);
    let grid = if let Some(buffer) = output {
        buffer.mesh(&rig, cols, rows, pad)
    } else {
        Value::Array(
            (0..rows)
                .map(|j| {
                    Value::Array(
                        (0..cols)
                            .map(|i| {
                                let (x, y) = vertex(i, j, pad);
                                let [u, v, _] = lens(x, y);
                                json!([u.round(), v.round()])
                            })
                            .collect(),
                    )
                })
                .collect(),
        )
    };
    let mut figures = Vec::new();
    for i in 0..f.tiles.len() {
        if f.active_ids.as_ref().is_some_and(|ids| !ids.contains(&i)) {
            continue;
        }
        let (mut x, mut z) = world(i);
        if i == f.actor {
            if f.kind == Kind::Walk {
                (x, z) = walk;
            } else if (!f.staged || f.flight == 0) && !rig.close {
                x += (tx - ax) * 0.56 * step;
                z += (tz - az) * 0.56 * step;
            }
        }
        if i == f.target && i != f.actor {
            x += (tx - ax).signum() * 0.22 * kick;
        }
        let [u, v, depth] = lens(x, z);
        let mut h = rig.height(depth);
        let first = f.shot == Shot::First && i == f.actor;
        let hidden =
            first || (rig.close && (depth < 0.35 || (i != f.actor && depth < rig.foreground)));
        // Keep a finite origin for projectiles and self-healing in first person.
        let (u, v) = if first {
            h = 480.;
            (960., if f.target == i { 825. } else { 1200. })
        } else {
            (u, v)
        };
        let width = if f.facing.get(i) == Some(&false) {
            rig.face_width()
        } else {
            1.
        };
        figures.push((depth,json!({"index":i,"x":u,"y":v,"height":h,"depth":depth,"tile":[x,z],"widthScale":width,"hidden":hidden})));
    }
    figures.sort_by(|a, b| b.0.total_cmp(&a.0));
    let ordered: Vec<Value> = figures.into_iter().map(|x| x.1).collect();
    let (stage, phase, frame, active) = effect(&f);
    let mut scene = json!({"figures":ordered,"camera":rig.info(),"step":step,"kick":kick,"stage":stage,"phase":phase,"frame":frame,"active":active});
    scene["grid"] = grid;
    Ok(scene)
}
pub(crate) fn dispatch(op: &str, r: &Value) -> Result<Value> {
    match op {
        "battle.presets" => Ok(Value::Array(
            crate::battle_fx::PRESETS.iter().map(|p| {
                json!({"id":p.id,"name":p.name,"style":p.style,"amount":p.amount,"ms":p.ms,"shot":p.shot})
            }).collect(),
        )),
        "battle.resize" => resize(r),
        "battle.script" => script::dispatch(r),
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
    fn preset_cards_validate_offsets_and_keep_the_old_fallback() {
        let catalog = dispatch("battle.presets", &json!({})).unwrap();
        let cards = catalog.as_array().unwrap();
        let mut ids = BTreeSet::new();
        for card in cards {
            assert!(ids.insert(card["id"].as_str().unwrap()));
            let mut log = example();
            log["skills"][0] = json!({"id":10,"name":card["name"],"style":card["style"],
                "preset":card["id"],"fxX":-100,"fxY":100,"fxScale":180});
            log["moves"][0]["ms"] = card["ms"].clone();
            log["moves"][0]["amount"] = card["amount"].clone();
            log["moves"][0]["shot"] = card["shot"].clone();
            validate(&log).unwrap();
            for (key, bad) in [
                ("fxScale", json!(181)),
                ("fxScale", json!(49)),
                ("fxY", json!(101)),
                ("fxX", json!(-101)),
                ("preset", json!("../private")),
            ] {
                let mut invalid = log.clone();
                invalid["skills"][0][key] = bad;
                assert!(validate(&invalid).is_err(), "{key}");
            }
            log["skills"][0]["preset"] = json!("future-card");
            validate(&log).unwrap();
        }
        assert_eq!(ids.len(), 12);
    }
    #[test]
    fn packed_paint_grid_matches_full_projection_and_never_leaks_across_seeks() {
        let mut store = ProjectionBuffer::default();
        let mut r = json!({"tiles":[[-2,1],[2,-1]],"actor":0,"target":1,"shot":"wide","progress":0.,"frames":0,"staged":true});
        for size in [7, 20, 9] {
            r["map"] = json!({"cols":size,"rows":size});
            for shot in ["wide", "push", "orbit", "third", "first", "shoulder"] {
                r["shot"] = json!(shot);
                let mut previous = 0;
                for p in [0.0, 0.48, 0.86, 0.11, 0.48] {
                    r["progress"] = json!(p);
                    let regular = dispatch("battle.frame", &r).unwrap();
                    let mut compact = store.sample(&r).unwrap();
                    let generation = compact["grid"][0].as_u64().unwrap();
                    if shot == "wide" && previous != 0 {
                        assert_eq!(previous, generation);
                    }
                    previous = generation;
                    let expected: Vec<_> = regular["grid"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .flat_map(|row| row.as_array().unwrap())
                        .flat_map(|point| point.as_array().unwrap())
                        .map(|v| v.as_f64().unwrap() as i32)
                        .collect();
                    assert_eq!(store.coordinates(), expected);
                    compact["grid"] = regular["grid"].clone();
                    assert_eq!(compact, regular);
                }
            }
        }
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
                map: None,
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
                turn: 0,
                turntable: false,
                degrees: 0,
                facing: vec![],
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

    #[test]
    fn board_keeps_coordinates_and_only_moves_stranded_spawns() {
        let log = example();
        let resized =
            resize(&json!({"log":log,"map":{"cols":12,"rows":8,"src":"@texture/场地-1.png"}}))
                .unwrap();
        assert_eq!(resized["log"]["cast"], log["cast"]);
        assert_eq!(resized["moved"], json!([]));
        let small = resize(&json!({"log":log,"map":{"cols":2,"rows":2}})).unwrap();
        assert_eq!(small["moved"].as_array().unwrap().len(), 2);
        assert!(validate(&small["log"]).is_ok());
        for map in [
            json!({"cols":21}),
            json!({"rows":1}),
            json!({"src":"../foo.png"}),
            json!({"dx":-101}),
            json!({"width":0}),
            json!({"lines":101}),
        ] {
            assert!(resize(&json!({"log":log,"map":map})).is_err());
        }
        assert!(resize(&json!({"log":sequence(),"map":{"cols":3,"rows":3}})).is_err());
        let scene=dispatch("battle.frame",&json!({"map":{"cols":12,"rows":8},"tiles":[[-3,-2],[8,5]],"actor":0,"target":1,"shot":"wide","progress":0,"frames":0})).unwrap();
        assert_eq!(scene["grid"].as_array().unwrap().len(), 9);
        assert_eq!(scene["grid"][0].as_array().unwrap().len(), 13);
        assert_eq!(
            dispatch(
                "battle.steps",
                &json!({"map":{"cols":12,"rows":8},"start":[8,5],"occupied":[],"path":[]})
            )
            .unwrap()["cells"],
            json!([[7, 5], [8, 4]])
        );
    }
    #[test]
    fn skill_sounds_follow_cast_ids_and_do_not_add_actions() {
        let mut log = sequence();
        let old = plan(parse(&log).unwrap(), 29.97).unwrap();
        assert_eq!(old["sounds"], json!([]));
        log["skills"][0]["sound"] = json!("斩击_01");
        let mut again = log["moves"][3].clone();
        again["id"] = json!(5);
        log["moves"].as_array_mut().unwrap().push(again);
        let built = plan(parse(&log).unwrap(), 29.97).unwrap();
        assert_eq!(built["sounds"].as_array().unwrap().len(), 2);
        for i in 0..2 {
            let item = &built["items"][i + 3];
            assert_eq!(
                built["sounds"][i],
                json!({"src":"斩击_01","id":i+4,"start":item["start"],"end":item["end"]})
            );
        }
        assert_eq!(built["sounds"][1]["start"], old["total"]);
        log["moves"].as_array_mut().unwrap().remove(3);
        let changed = plan(parse(&log).unwrap(), 29.97).unwrap();
        assert_eq!(changed["sounds"][0]["id"], 5);
        assert_eq!(changed["total"], old["total"]);
        assert_eq!(changed["hp"], old["hp"]);
        for bad in ["", "   ", "@/test.wav", "https://example.invalid/a", "a\nb"] {
            log["skills"][0]["sound"] = json!(bad);
            assert!(validate(&log).is_err());
        }
    }
    #[test]
    fn multilingual_script_roundtrip_and_safe_names() {
        let mut log = sequence();
        log["cast"][1]["name"] = json!("小:黑; \"二\"");
        log["skills"][0]["name"] = json!("#1,=斩");
        log["moves"][0]["text"] = json!("⭐：先说；[先=别动]，\"Okay\"！");
        log["moves"][3]["legacy"] = json!(true);
        for lang in ["en", "zh", "ja", "zh-Hant", "ko"] {
            let out = script::dispatch(&json!({"lang":lang,"log":log})).unwrap();
            let parsed =
                script::dispatch(&json!({"log":log,"text":out["text"],"lang":lang})).unwrap();
            assert_eq!(parsed["moves"], log["moves"]);
            assert_eq!(parsed["text"], out["text"]);
        }
        log["cast"][1]["name"] = json!("小白");
        assert!(script::dispatch(&json!({"log":log,"text":"【小白:移动=(1,5)】"})).is_err());
        let out = script::dispatch(&json!({"log":log})).unwrap();
        assert!(out["text"].as_str().unwrap().contains("#4:"));
        assert_eq!(
            script::dispatch(&json!({"log":log,"text":out["text"]})).unwrap()["moves"],
            log["moves"]
        );
    }
    #[test]
    fn korean_script_preserves_names_dialogue_and_source_lines() {
        let mut log = example();
        log["cast"][0]["name"] = json!("하양");
        log["cast"][1]["name"] = json!("검정");
        log["skills"][0]["name"] = json!("별,빛");
        let text = r#"// 테스트
[하양:이동=(3,4)>(4,4);카메라=3인칭;번호=32]
【맵:회전=-45;초=2】
[검정:대사="잠깐; [이동=대사]！";카메라=1인칭]
[하양:공격=검정,"별,빛",25;턴=2;카메라=어깨 너머]
[검정:상호작용=하양,인사;카메라=선회]
[검정:상호작용=하양,환호;카메라=전경]
[하양:상호작용=검정,끄덕이기;카메라=줌인]"#;
        let out = script::dispatch(&json!({"log":log,"lang":"ko-KR","text":text})).unwrap();
        let source = out["text"].as_str().unwrap();
        assert!(source.contains("[지도:회전=-45;초=2;번호="));
        assert!(source.contains("카메라=어깨너머"));
        assert_eq!(out["moves"][0]["id"], 32);
        assert_eq!(out["moves"][2]["text"], "잠깐; [이동=대사]！");
        for lang in ["zh", "en", "ja", "zh-Hant", "ko"] {
            let parsed = script::dispatch(&json!({"log":log,"lang":lang,"text":source})).unwrap();
            assert_eq!(parsed["moves"], out["moves"]);
        }
        for (line, hint) in [
            ("[하양:이동=(6,2)]", "빈칸"),
            ("[하양:이동=(0,1)]", "좌표"),
            ("[지도:회전=0]", "지도 회전"),
            ("[하양:대사=안녕;번호=7]", "중복"),
            ("[하양:대사=안녕;초=100]", "60초"),
        ] {
            let source = format!("// 주석\n[지도:회전=60;번호=7]\n\n{line}");
            let err = script::dispatch(&json!({"log":log,"lang":"ko","text":source})).unwrap_err();
            assert!(err.starts_with("4행: ") && err.contains(hint), "{err}");
        }
    }
    #[test]
    fn mixed_languages_route_around_pieces_and_report_source_lines() {
        let mut log = example();
        log["cast"][0]["z"] = json!(-1);
        let text="【小黑:移动=（1,5）】\n[小白:say=\"Hi!\";shot=wide]\n【小白：攻撃＝小黑，交锋，8；秒=1.234】\n【小黑:互動=小白,鞠躬;回合=2】";
        let parsed = script::dispatch(&json!({"log":log,"text":text})).unwrap();
        assert_eq!(
            parsed["moves"][0]["path"]
                .as_array()
                .unwrap()
                .last()
                .unwrap(),
            &json!([-3, 2])
        );
        assert!(!parsed["moves"][0]["path"]
            .as_array()
            .unwrap()
            .contains(&json!([-2, -1])));
        assert_eq!(parsed["moves"][2]["ms"], 1234);
        for bad in [
            "【小黑:移动=(2,2)】",
            "【小黑:移动=(9,9)】",
            "【小黑:移动=(1,0)】",
            "【小黑:移动=(1,-32768)】",
            "[小黑:attack=小白,交锋,xx]",
            "【小黑:表演=飞】",
            "【小黑:攻击=小白,交锋,0;秒=NaN】",
            "【小黑:对白=\"未闭合】",
            "【小白:互动=小白,欢呼】",
        ] {
            let source = format!("// note\n\n{bad}");
            let e = script::dispatch(&json!({"log":log,"text":source})).unwrap_err();
            assert!(e.starts_with("第 3 行"), "{e}");
        }
    }
    #[test]
    fn one_shorthand_move_reaches_the_opposite_corner() {
        let mut log = example();
        log["map"] = json!({"cols":20,"rows":20});
        log["version"] = json!(3);
        log["cast"][0]["x"] = json!(-3);
        log["cast"][0]["z"] = json!(-2);
        let data = script::dispatch(&json!({"log":log,"text":"[小白:move=(20,20)]"})).unwrap();
        assert_eq!(data["moves"][0]["path"].as_array().unwrap().len(), 38);
        assert_eq!(data["moves"][0]["path"][37], json!([16, 17]));
    }

    #[test]
    fn walk_profiles_hold_one_step_and_cap_only_the_camera() {
        let mut req = json!({"tiles":[[-2,1],[2,-1]],"actor":0,"target":0,"shot":"push","progress":0.5,"frames":0,"kind":"walk","staged":true});
        let mut distances = vec![];
        for n in 1..=32 {
            let path: Vec<_> = (0..n)
                .map(|i| [if i % 2 == 0 { -1 } else { -2 }, 1])
                .collect();
            req["path"] = json!(path);
            req["progress"] = json!(0.5);
            let mid = dispatch("battle.frame", &req).unwrap();
            assert_eq!(mid["camera"]["walkTier"], n.min(12));
            let distance = mid["camera"]["distance"].as_f64().unwrap();
            if n > 12 {
                assert_eq!(distance, distances[11]);
            } else if n > 1 {
                assert!(distance < distances[n - 2]);
            }
            distances.push(distance);
            req["progress"] = json!(1.);
            let end = dispatch("battle.frame", &req).unwrap();
            if n == 1 {
                assert_eq!(mid["grid"], end["grid"]);
            }
            assert_eq!(
                end["figures"][1]["tile"][0].as_f64(),
                Some(f64::from(path[n - 1][0]))
            );
        }
        let mut log = example();
        log["moves"] = json!([{"kind":"walk","id":1,"actor":4,"target":4,"path":[[-1,1]],"round":1,"shot":"push","ms":600}]);
        let built = plan(parse(&log).unwrap(), 30.).unwrap();
        assert_eq!(
            built["camera"],
            json!([[0, 960, 540, 100, 0], [17, 960, 540, 100, 0]])
        );
        assert_eq!(built["legacyCamera"][1][3], 108);
    }
    #[test]
    fn rotations_are_relative_card_free_and_multilingual() {
        let mut log = example();
        log["map"] = json!({"rotation":-20});
        log["cast"][0]["faceCamera"] = json!(false);
        let text="【地图:旋转=90;秒=2】\n【小白:攻击=小黑,交锋,10;镜头=越肩】\n[map:rotate=-30]\n【小白:对白=\"你好\";镜头=第一人称】\n【小白:移动=(3,4);镜头=第三人称】";
        log["moves"] =
            dispatch("battle.script", &json!({"log":log,"text":text})).unwrap()["moves"].clone();
        for lang in ["zh", "zh-Hant", "ja", "en", "ko"] {
            let fmt = dispatch("battle.script", &json!({"log":log,"lang":lang})).unwrap();
            let parsed = dispatch(
                "battle.script",
                &json!({"log":log,"lang":lang,"text":fmt["text"]}),
            )
            .unwrap();
            assert_eq!(parsed["moves"], log["moves"]);
        }
        let built = plan(parse(&log).unwrap(), 30.).unwrap();
        assert_eq!(built["facing"], json!([false, true]));
        assert_eq!(built["items"][0]["after"], json!([80, 95]));
        assert_eq!(built["items"][1]["turn"], 90);
        assert_eq!(built["turn"], 60);
        for text in [
            "[map:rotate=0]",
            "[map:rotate=-361]",
            "[map:rotate=360;shot=first]",
            "[map:rotate=1.2]",
            "[#4:rotate=20]",
        ] {
            assert!(
                dispatch("battle.script", &json!({"log":log,"text":text})).is_err(),
                "{text}"
            );
        }
        log["moves"][0]["actor"] = json!(4);
        assert!(validate(&log).is_err());
    }
    #[test]
    fn a_full_spin_keeps_the_rim_in_frame_without_zoom_pulses() {
        let mut req = json!({"tiles":[[-3,-2],[3,2]],"actor":0,"target":0,"frames":0,"staged":true,"shot":"wide","kind":"rotate","degrees":360,"facing":[false,true]});
        for i in 0..=72 {
            req["progress"] = json!(f64::from(i) / 72.);
            let scene = dispatch("battle.frame", &req).unwrap();
            for row in scene["grid"].as_array().unwrap() {
                for p in row.as_array().unwrap() {
                    assert!((0.0..=1920.0).contains(&p[0].as_f64().unwrap()));
                    assert!((0.0..=1040.0).contains(&p[1].as_f64().unwrap()));
                }
            }
            assert_eq!(scene["camera"]["distance"], 12.9);
        }
    }
    #[test]
    fn near_rigs_keep_a_projectile_anchor_and_hide_only_the_pov_body() {
        let mut req = json!({"tiles":[[0,0],[0,-1],[0,2]],"actor":0,"target":1,"progress":0.48,"frames":0,"kind":"attack","staged":true});
        for shot in ["first", "third", "shoulder"] {
            req["shot"] = json!(shot);
            let scene = dispatch("battle.frame", &req).unwrap();
            let figure = |i: u64| {
                scene["figures"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|v| v["index"] == i)
                    .unwrap()
            };
            assert_eq!(figure(0)["hidden"], shot == "first");
            assert_eq!(figure(1)["hidden"], false);
            assert_eq!(figure(2)["hidden"], true);
            assert!(figure(0)["height"].as_f64().unwrap() > 0.);
            assert!((300.0..=1600.0).contains(&figure(1)["x"].as_f64().unwrap()));
        }
    }
}
