//! 真实战斗求值（内核规则 `battle.plan` 的原生接入与离线同源回退）。
//!
//! 真实规则出处（源码核对，不臆造公式）：
//! - `crates/kernel/src/battle_plan.rs:477-547`（`plan`）：初始 HP 取角色 `hp`（487 行）；
//!   每步累计 `elapsed += action.ms`，`end = max(round(elapsed * fps / 1000), start + 1)`（500-501 行），
//!   命中帧 `hit = start + round((end - start - 1) * IMPACT)`（502 行，`IMPACT = 0.48` 见
//!   `crates/kernel/src/battle_fx.rs:6`）。
//! - 核心 HP 公式：`battle_plan.rs:504-505`：
//!   `if action.kind == Attack { hp[target] = (hp[target] - amount).clamp(0, cast[target].hp) }`
//!   （amount > 0 扣血，amount < 0 治疗并封顶 max_hp；治疗预设「青莲愈」amount = -24，见
//!   `battle_fx.rs:43`；预设「星镜护盾」amount = 0，只演出不扣血，`battle_fx.rs:44`）。
//! - 播放时 HP 切换规则：`frontend/js/features/stage/battle-scene.js:48`：
//!   `time < entry.hit ? entry.before : entry.after`（命中帧前保持 before，到达命中帧切到 after）。
//! - 内核校验约束：`battle_plan.rs:274-470`（棋盘坐标范围 `-3..cols-3` / `-2..rows-2`、
//!   默认 `cols=7, rows=5`（157-161 行）、`2..=10` 名角色、`1..=16` 技能、round 单调不减、
//!   ms 范围 600..=8000（say 至 60000）、仅 attack 可携带 amount/skill）。
//! - 内核无骰子/暴击随机：HP 变化完全由 `amount` 决定；本模块额外提供 `seed` 确定性接口，
//!   供「自动回合推演」在双方存活单位间挑选目标/行动顺序，保证相同 seed 结果完全可复现。

use serde_json::{json, Value};

/// 内核命中进度常量（`crates/kernel/src/battle_fx.rs:6`）。
pub const IMPACT: f64 = 0.48;
/// 服务端规则求值接口（`crates/server/src/infra/http/routes_core.rs:116`）。
pub const RULES_ENDPOINT: &str = "/api/rules";
pub const RULE_BATTLE_PLAN: &str = "battle.plan";

pub const BOARD_COLS: i32 = 7;
pub const BOARD_ROWS: i32 = 5;

/// 单名上场角色（对应内核 `Actor`，`battle_plan.rs:29-41`）。
#[derive(Clone, Debug, PartialEq)]
pub struct SimUnit {
    pub id: i64,
    pub name: String,
    pub src: String,
    pub hp: i64,
    pub skill_ids: Vec<i64>,
    pub x: i32,
    pub z: i32,
    pub ally: bool,
}

/// 单张技能卡（对应内核 `Skill`，`battle_plan.rs:43-62`）。
#[derive(Clone, Debug, PartialEq)]
pub struct SimSkill {
    pub id: i64,
    pub name: String,
    pub style: String,
    pub default_amount: i32,
    pub preset: Option<String>,
}

/// 一条草稿行动指令（与 `battle_model::ActionRow` 字段一一对应，保持本文件自包含）。
#[derive(Clone, Debug, PartialEq)]
pub struct SimOrder {
    pub id: i64,
    pub kind: String, // move / walk / say / attack / actor
    pub actor: i64,
    pub target: i64,
    pub skill_id: i64,
    pub text: String,
    pub amount: i32,
    pub round: i32,
}

/// 一次命中结算计划项（对应内核 `battle.plan` 的 `items[i]`，`battle_plan.rs:512`）。
#[derive(Clone, Debug, PartialEq)]
pub struct PlanItem {
    pub id: i64,
    pub round: i32,
    pub actor: usize, // cast 下标
    pub target: usize,
    pub skill: Option<usize>,
    pub start: u32,
    pub hit: u32,
    pub end: u32,
    pub before: Vec<i64>,
    pub after: Vec<i64>,
    pub tiles: Vec<(i32, i32)>,
    pub kind: String,
    pub text: String,
    pub amount: i32,
    pub shot: String,
    pub path: Vec<(i32, i32)>,
    pub ms: u32,
    pub start_tiles: Vec<(i32, i32)>,
}

/// 完整战斗推演计划。
#[derive(Clone, Debug, PartialEq)]
pub struct SimPlan {
    pub units: Vec<SimUnit>,
    pub skills: Vec<SimSkill>,
    pub items: Vec<PlanItem>,
    pub initial_hp: Vec<i64>,
    pub final_hp: Vec<i64>,
    pub total: u32,
    pub fps: f64,
    pub source: String, // "http:/api/rules (battle.plan)" 或 "local:battle_plan.rs 同源公式"
}

/// 单帧采样结果（对应 `battle-scene.js:27-48` 的 `sample`）。
#[derive(Clone, Debug, PartialEq)]
pub struct FrameSample {
    pub frame: u32,
    pub index: Option<usize>,
    pub hp: Vec<i64>,
    pub progress: f64,
    pub impacted: bool,
}

/// 将 0 起棋盘索引 (col, row) 映射为内核 tile 坐标（`battle_plan.rs:201-203`：`x∈-3..cols-3`，`z∈-2..rows-2`）。
/// 用户 1 起坐标 `(X,Z)` 对应 tile `(X-4, Z-3)`（`battle_plan/script.rs:152`），因此 0 起 col=0 即 x=-3。
pub fn cell_to_tile(col: i32, row: i32) -> (i32, i32) {
    (col - 3, row - 2)
}

pub fn tile_to_cell(x: i32, z: i32) -> (i32, i32) {
    (x + 3, z + 2)
}

/// 内核 `Board::step_limit`（`battle_plan.rs:194-200`）：大于默认 7×5 上限 48，否则 32。
pub fn step_limit(cols: i32, rows: i32) -> usize {
    if cols > 7 || rows > 5 { 48 } else { 32 }
}

pub fn board_contains(cols: i32, rows: i32, x: i32, z: i32) -> bool {
    x >= -3 && x < cols - 3 && z >= -2 && z < rows - 2
}

/// 内核 `check_path`（`battle_plan.rs:245-259`）：非空、不超过 step_limit、每步上下左右相邻空格且不踩其他单位。
pub fn validate_path(cols: i32, rows: i32, start: (i32, i32), occupied: &[(i32, i32)], path: &[(i32, i32)]) -> Result<(i32, i32), String> {
    if path.is_empty() {
        return Err("请先为行动角色选择路线".into());
    }
    if path.len() > step_limit(cols, rows) {
        return Err(format!("一次最多走 {} 格，请分两次移动", step_limit(cols, rows)));
    }
    if !board_contains(cols, rows, start.0, start.1) {
        return Err("棋盘位置无效".into());
    }
    let mut pos = start;
    for (i, &p) in path.iter().enumerate() {
        let adj = (p.0 - pos.0).abs() + (p.1 - pos.1).abs() == 1;
        if !adj || !board_contains(cols, rows, p.0, p.1) || occupied.contains(&p) {
            return Err(format!("路线第 {} 步不通，只能走到上下左右相邻的空格", i + 1));
        }
        pos = p;
    }
    Ok(pos)
}

pub fn valid_shot(s: &str) -> bool {
    matches!(s, "wide" | "push" | "orbit" | "shoulder" | "first" | "third")
}

fn skill_ms(ms_hint: u32) -> u32 {
    ms_hint.clamp(600, 8000)
}

/// 在给定格点范围内做 BFS 最短路（上下左右相邻空格，避开 `occupied`）。
pub fn find_path(cols: i32, rows: i32, start: (i32, i32), goal: (i32, i32), occupied: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let inside = |p: (i32, i32)| p.0 >= -3 && p.0 < cols - 3 && p.1 >= -2 && p.1 < rows - 2;
    if !inside(start) || !inside(goal) || start == goal {
        return Vec::new();
    }
    if occupied.contains(&goal) {
        return Vec::new();
    }
    let mut prev: Vec<((i32, i32), Option<(i32, i32)>)> = vec![(start, None)];
    let mut queue = std::collections::VecDeque::from([start]);
    while let Some(cur) = queue.pop_front() {
        if cur == goal {
            break;
        }
        for n in [(cur.0 - 1, cur.1), (cur.0 + 1, cur.1), (cur.0, cur.1 - 1), (cur.0, cur.1 + 1)] {
            if !inside(n) || occupied.contains(&n) || prev.iter().any(|(p, _)| *p == n) {
                continue;
            }
            prev.push((n, Some(cur)));
            queue.push_back(n);
        }
    }
    if !prev.iter().any(|(p, _)| *p == goal) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut cur = goal;
    while cur != start {
        out.push(cur);
        cur = prev.iter().find(|(p, _)| *p == cur).and_then(|(_, pr)| *pr).unwrap_or(start);
    }
    out.reverse();
    out
}

fn board_cols_for(max_col: i32) -> i32 {
    BOARD_COLS.max(max_col + 1).clamp(2, 20)
}

/// 原生 `move` 行未携带终点格，向目标角色方向沿 BFS 最短路前进最多 3 格。
fn walk_toward(tiles: &[(i32, i32)], ai: usize, ti: usize) -> Vec<(i32, i32)> {
    let start = tiles[ai];
    let goal = tiles[ti];
    let occupied: Vec<(i32, i32)> = tiles.iter().enumerate().filter(|(i, _)| *i != ai).map(|(_, t)| *t).collect();
    // 找目标周围距离自己最近且可达的空格
    let mut best: Option<Vec<(i32, i32)>> = None;
    for adj in [(goal.0 - 1, goal.1), (goal.0 + 1, goal.1), (goal.0, goal.1 - 1), (goal.0, goal.1 + 1)] {
        let p = find_path(7, 5, start, adj, &occupied);
        if !p.is_empty() && best.as_ref().map(|b| p.len() < b.len()).unwrap_or(true) {
            best = Some(p);
        }
    }
    best.map(|p| p.into_iter().take(3).collect()).unwrap_or_default()
}

fn free_tile_near(origin: (i32, i32), occupied: &[(i32, i32)]) -> (i32, i32) {
    for r in 0..8 {
        for z in -2..3 {
            for x in -3..4 {
                if (x - origin.0).abs() + (z - origin.1).abs() == r && !occupied.contains(&(x, z)) {
                    return (x, z);
                }
            }
        }
    }
    origin
}

/// 构建 `build_battle_log` 所需的角色元信息表 `(id, name, src, hp, skill_ids)`。
fn collect_cast(units: &[(i64, i32, i32)], cast_meta: &[(i64, String, String, i64, Vec<i64>)]) -> Vec<SimUnit> {
    let mut out: Vec<SimUnit> = Vec::new();
    let mut occupied = Vec::new();
    let cols = board_cols_for(units.iter().map(|u| u.1).max().unwrap_or(6));
    let rows = (BOARD_ROWS.max(units.iter().map(|u| u.2).max().unwrap_or(4) + 1)).clamp(2, 20);
    for &(cid, col, row) in units {
        if out.iter().any(|u| u.id == cid) {
            continue;
        }
        let mut tile = cell_to_tile(col, row);
        if !board_contains(cols, rows, tile.0, tile.1) || occupied.contains(&tile) {
            tile = free_tile_near(tile, &occupied);
        }
        occupied.push(tile);
        let meta = cast_meta.iter().find(|(id, ..)| *id == cid);
        let (name, src, hp, sids) = match meta {
            Some((_, n, s, h, sk)) => (n.clone(), s.clone(), (*h).clamp(1, 999_999), sk.clone()),
            None => (format!("角色{cid}"), "bai-normal".into(), 100, Vec::new()),
        };
        out.push(SimUnit { id: cid, name, src, hp, skill_ids: sids, x: tile.0, z: tile.1, ally: true });
    }
    out
}

fn ensure_skill(units: &mut [SimUnit], skills: &mut Vec<SimSkill>, ai: usize, want_id: i64, default_amt: i32) -> i64 {
    let fallback = units[ai].skill_ids.iter().find(|id| skills.iter().any(|s| s.id == **id)).copied();
    let sid = if skills.iter().any(|s| s.id == want_id) { want_id } else { fallback.unwrap_or_else(|| skills.first().map(|s| s.id).unwrap_or(want_id.max(1))) };
    if !skills.iter().any(|s| s.id == sid) {
        skills.push(SimSkill { id: sid, name: format!("技能{sid}"), style: "slash".into(), default_amount: default_amt, preset: None });
    }
    if !units[ai].skill_ids.contains(&sid) {
        units[ai].skill_ids.push(sid);
    }
    sid
}

/// 把原生草稿（布阵 `units` + 指令 `rows`）编译为内核 `battle.plan` 所需的 `log`。
pub fn build_battle_log(
    units: &[(i64, i32, i32)],
    orders: &[SimOrder],
    cast_meta: &[(i64, String, String, i64, Vec<i64>)],
    skills_meta: &[(i64, String, String, i32)],
) -> Result<Value, String> {
    let mut sim_units = collect_cast(units, cast_meta);
    if sim_units.len() < 2 {
        return Err("上场角色不足 2 人，无法推演战斗（请先在棋盘放置至少 2 名角色）".into());
    }
    let mut skills: Vec<SimSkill> = skills_meta.iter().take(16).map(|(id, name, style, amt)| SimSkill {
        id: id.max(&1).to_owned(), name: name.clone(), style: style.clone(), default_amount: *amt, preset: None,
    }).collect();
    let mut tiles: Vec<(i32, i32)> = sim_units.iter().map(|u| (u.x, u.z)).collect();
    let mut moves: Vec<Value> = Vec::new();
    let mut last_round = 1i32;
    let mut seq_id = 1i64;
    for o in orders {
        if moves.len() >= 160 {
            break;
        }
        let Some(ai) = sim_units.iter().position(|u| u.id == o.actor) else { continue };
        let round = o.round.clamp(last_round.max(1), 9999);
        last_round = round;
        match o.kind.as_str() {
            "attack" => {
                let ti = sim_units.iter().position(|u| u.id == o.target).unwrap_or(ai);
                let sid = ensure_skill(&mut sim_units, &mut skills, ai, o.skill_id, o.amount);
                moves.push(json!({
                    "id": seq_id, "round": round, "kind": "attack",
                    "actor": sim_units[ai].id, "target": sim_units[ti].id,
                    "skill": sid, "amount": o.amount.clamp(-999_999, 999_999),
                    "ms": skill_ms(1800), "shot": "push"
                }));
            }
            "say" => {
                let raw = if o.text.trim().is_empty() { "轮到我了！" } else { o.text.trim() };
                let txt: String = raw.chars().filter(|c| !c.is_control()).take(120).collect();
                let txt = if txt.is_empty() { "…".into() } else { txt };
                moves.push(json!({
                    "id": seq_id, "round": round, "kind": "say",
                    "actor": sim_units[ai].id, "target": sim_units[ai].id,
                    "skill": 0, "amount": 0, "text": txt, "ms": 1800, "shot": "wide"
                }));
            }
            "move" | "walk" => {
                let ti = sim_units.iter().position(|u| u.id == o.target).unwrap_or(ai);
                let path = if ti == ai { Vec::new() } else { walk_toward(&tiles, ai, ti) };
                if path.is_empty() {
                    continue;
                }
                tiles[ai] = *path.last().unwrap();
                sim_units[ai].x = tiles[ai].0;
                sim_units[ai].z = tiles[ai].1;
                let ms = (path.len() as u32 * 420).clamp(600, 8000);
                moves.push(json!({
                    "id": seq_id, "round": round, "kind": "walk",
                    "actor": sim_units[ai].id, "target": sim_units[ai].id,
                    "skill": 0, "amount": 0,
                    "path": path.iter().map(|(x, z)| json!([x, z])).collect::<Vec<_>>(),
                    "ms": ms, "shot": "push"
                }));
            }
            _ => {}
        }
        seq_id += 1;
    }
    if moves.is_empty() {
        return Err("当前剧本没有可推演的攻击/对白/移动指令（移动需目标单位与自身不在同格）".into());
    }
    if skills.is_empty() {
        skills.push(SimSkill { id: 1, name: "普攻".into(), style: "slash".into(), default_amount: 20, preset: None });
    }
    let cast_json: Vec<Value> = sim_units.iter().map(|u| json!({
        "id": u.id, "name": clean_name(&u.name), "src": u.src,
        "hp": u.hp, "x": u.x, "z": u.z, "skillIds": u.skill_ids, "faceCamera": true
    })).collect();
    let skill_json: Vec<Value> = skills.iter().take(16).map(|s| {
        let mut v = json!({
            "id": s.id.max(1), "name": clean_name(&s.name),
            "style": if matches!(s.style.as_str(), "slash" | "pulse" | "heal") { s.style.as_str() } else { "pulse" },
            "frames": []
        });
        if let Some(p) = &s.preset {
            v["preset"] = json!(p);
        }
        v
    }).collect();
    let map_cols = board_cols_for(units.iter().map(|u| u.1).max().unwrap_or(6)).max(7);
    let map_rows = (BOARD_ROWS.max(units.iter().map(|u| u.2).max().unwrap_or(4) + 1)).clamp(2, 20);
    Ok(json!({
        "version": 3, "hud": true,
        "map": { "cols": map_cols, "rows": map_rows },
        "cast": cast_json, "skills": skill_json,
        "lineup": sim_units.iter().map(|u| u.id).collect::<Vec<_>>(),
        "moves": moves
    }))
}

/// 完整草稿编译参数（供确认走位/套用地图后走真实内核 `battle.plan`）。
#[derive(Clone, Debug)]
pub struct LogBuildCfg {
    pub cols: i32,
    pub rows: i32,
    pub rotation: i32,
    pub lines: i32,
    pub scenery: String,
    pub atmosphere: String,
    pub atmosphere_power: i32,
    /// (id, preset, fxX, fxY, fxScale)
    pub skill_fx: Vec<(i64, Option<String>, i32, i32, i32)>,
    pub path_overrides: Vec<(i64, Vec<(i32, i32)>, String, i32)>,
}

impl Default for LogBuildCfg {
    fn default() -> Self {
        Self { cols: 7, rows: 5, rotation: 0, lines: 52, scenery: "snow".into(), atmosphere: String::new(), atmosphere_power: 75, skill_fx: Vec::new(), path_overrides: Vec::new() }
    }
}

pub fn build_battle_log_cfg(
    base_units: &[(i64, i32, i32)],
    orders: &[SimOrder],
    cast_meta: &[(i64, String, String, i64, Vec<i64>)],
    skills_meta: &[(i64, String, String, i32)],
    cfg: &LogBuildCfg,
) -> Result<Value, String> {
    let mut base_log = build_battle_log(base_units, orders, cast_meta, skills_meta)?;
    let cols = cfg.cols.clamp(2, 20);
    let rows = cfg.rows.clamp(2, 20);
    base_log["map"] = json!({
        "cols": cols, "rows": rows, "src": "", "width": 100, "height": 100,
        "dx": 0, "dy": 0, "lines": cfg.lines.clamp(0, 100), "rotation": cfg.rotation.clamp(-360, 360)
    });
    base_log["appearance"] = json!({
        "scenery": cfg.scenery, "atmosphere": cfg.atmosphere,
        "atmospherePower": if matches!(cfg.atmosphere_power, 25 | 50 | 75 | 100) { cfg.atmosphere_power } else { 75 },
        "dialogue": true, "widgets": { "round": { "enabled": true }, "order": { "enabled": true } }
    });
    if let Some(arr) = base_log["skills"].as_array_mut() {
        for sk in arr.iter_mut() {
            let id = sk.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
            if let Some((_, preset, fx_x, fx_y, fx_scale)) = cfg.skill_fx.iter().find(|(sid, ..)| *sid == id) {
                if let Some(p) = preset {
                    if let Some(meta) = super::battle_extra::fx_preset(p) {
                        sk["preset"] = json!(meta.id);
                        sk["style"] = json!(meta.style);
                    }
                }
                sk["fxX"] = json!((*fx_x).clamp(-100, 100));
                sk["fxY"] = json!((*fx_y).clamp(-100, 100));
                sk["fxScale"] = json!((*fx_scale).clamp(50, 180));
            }
        }
    }
    // 重放所有指令以维护真实 tiles 占用，再应用显式走位路线覆盖。
    let mut tiles: Vec<(i32, i32)> = base_log["cast"].as_array().into_iter().flatten()
        .map(|c| (c["x"].as_i64().unwrap_or(0) as i32, c["z"].as_i64().unwrap_or(0) as i32)).collect();
    for c in base_log["cast"].as_array_mut().into_iter().flatten() {
        // 收缩棋盘时把越界初始棋子安置到最近空格（对齐 battle_plan.rs resize 逻辑）
        let mut x = c["x"].as_i64().unwrap_or(0) as i32;
        let mut z = c["z"].as_i64().unwrap_or(0) as i32;
        if !board_contains(cols, rows, x, z) {
            if let Some(spot) = nearest_free_tile((x, z), cols, rows, &tiles) {
                x = spot.0; z = spot.1;
            }
        }
        c["x"] = json!(x); c["z"] = json!(z);
    }
    // 重建索引一致的 tiles
    for (i, c) in base_log["cast"].as_array().into_iter().flatten().enumerate() {
        if i < tiles.len() { tiles[i] = (c["x"].as_i64().unwrap_or(0) as i32, c["z"].as_i64().unwrap_or(0) as i32); }
    }
    let mut new_moves: Vec<Value> = Vec::new();
    let mut last_round = 1i32;
    let mut next_id = base_log["moves"].as_array().into_iter().flatten().map(|m| m["id"].as_i64().unwrap_or(0)).max().unwrap_or(0) + 1;
    for o in orders {
        if new_moves.len() >= 160 { break; }
        let Some(ai) = base_log["cast"].as_array().and_then(|a| a.iter().position(|c| c["id"].as_i64() == Some(o.actor))) else { continue };
        let round = o.round.clamp(last_round.max(1), 9999);
        last_round = round;
        let cast_v = base_log["cast"].as_array().unwrap();
        let actor_id = cast_v[ai]["id"].as_i64().unwrap_or(0);
        match o.kind.as_str() {
            "walk_override" => continue,
            "move" | "walk" => {
                if let Some((_, path, shot, ms)) = cfg.path_overrides.iter().find(|(row_id, ..)| *row_id == o.id) {
                    if path.is_empty() { continue; }
                    let occupied: Vec<(i32, i32)> = (0..cast_v.len()).filter(|&j| j != ai).map(|j| tiles[j]).collect();
                    validate_path(cols, rows, tiles[ai], &occupied, path).map_err(|e| format!("第 {} 条移动：{}", round, e))?;
                    tiles[ai] = *path.last().unwrap();
                    new_moves.push(json!({
                        "id": o.id.max(1), "round": round, "kind": "walk", "actor": actor_id, "target": actor_id,
                        "skill": 0, "amount": 0, "path": path.iter().map(|(x, z)| json!([x, z])).collect::<Vec<_>>(),
                        "ms": (*ms).clamp(600, 8000), "shot": if valid_shot(shot) { shot.as_str() } else { "push" }
                    }));
                } else {
                    let ti = cast_v.iter().position(|c| c["id"].as_i64() == Some(o.target)).unwrap_or(ai);
                    let occupied: Vec<(i32, i32)> = (0..cast_v.len()).filter(|&j| j != ai).map(|j| tiles[j]).collect();
                    let mut p = find_path(cols, rows, tiles[ai], tiles[ti], &occupied);
                    p.truncate(3);
                    if p.is_empty() { continue; }
                    tiles[ai] = *p.last().unwrap();
                    let _ = occupied;
                    new_moves.push(json!({
                        "id": next_id.max(1), "round": round, "kind": "walk", "actor": actor_id, "target": actor_id,
                        "skill": 0, "amount": 0, "path": p.iter().map(|(x, z)| json!([x, z])).collect::<Vec<_>>(),
                        "ms": (p.len() as i32 * 420).clamp(600, 8000), "shot": "push"
                    }));
                    next_id += 1;
                }
            }
            "attack" => {
                let ti = cast_v.iter().position(|c| c["id"].as_i64() == Some(o.target)).unwrap_or(ai);
                let target_id = cast_v[ti]["id"].as_i64().unwrap_or(actor_id);
                let sids = cast_v[ai]["skillIds"].as_array();
                let sid = sids.and_then(|a| a.iter().filter_map(|v| v.as_i64()).find(|id| *id == o.skill_id))
                    .or_else(|| sids.and_then(|a| a.first()).and_then(|v| v.as_i64())).unwrap_or(1);
                let ms = cfg.skill_fx.iter().find(|(id, ..)| *id == sid).and_then(|_| None::<i32>).unwrap_or(1800);
                new_moves.push(json!({
                    "id": o.id.max(1), "round": round, "kind": "attack", "actor": actor_id, "target": target_id,
                    "skill": sid, "amount": o.amount.clamp(-999_999, 999_999), "ms": ms, "shot": "push"
                }));
            }
            "say" => {
                let raw = if o.text.trim().is_empty() { "轮到我了！" } else { o.text.trim() };
                let txt: String = raw.chars().filter(|c| !c.is_control()).take(120).collect();
                new_moves.push(json!({
                    "id": o.id.max(1), "round": round, "kind": "say", "actor": actor_id, "target": actor_id,
                    "skill": 0, "amount": 0, "text": if txt.is_empty() { "…" } else { &txt }, "ms": 2400, "shot": "push"
                }));
            }
            _ => {}
        }
    }
    if new_moves.is_empty() {
        new_moves = base_log["moves"].as_array().cloned().unwrap_or_default();
    }
    base_log["moves"] = json!(new_moves);
    Ok(base_log)
}

fn nearest_free_tile(origin: (i32, i32), cols: i32, rows: i32, occupied: &[(i32, i32)]) -> Option<(i32, i32)> {
    (-2..rows - 2).flat_map(|z| (-3..cols - 3).map(move |x| (x, z)))
        .filter(|p| !occupied.contains(p))
        .min_by_key(|p| (p.0 - origin.0).abs() + (p.1 - origin.1).abs())
}

fn clean_name(s: &str) -> String {
    let v: String = s.chars().filter(|c| !c.is_control()).take(24).collect();
    if v.trim().is_empty() { "角色".into() } else { v }
}

/// 与 `battle_plan.rs:477-548` 的 `plan(replay, fps)` 等价的本地求值器。
/// 输入为 `battleLog` JSON，输出完整的 `SimPlan`；校验失败返回内核同文案错误。
pub fn local_plan(log: &Value, fps: f64) -> Result<SimPlan, String> {
    if !(1.0..=240.0).contains(&fps) {
        return Err("战斗演出的帧率无效".into());
    }
    let map = log.get("map").cloned().unwrap_or(Value::Null);
    let cols = map.get("cols").and_then(|v| v.as_i64()).unwrap_or(7) as i32;
    let rows = map.get("rows").and_then(|v| v.as_i64()).unwrap_or(5) as i32;
    if !(2..=20).contains(&cols) || !(2..=20).contains(&rows) {
        return Err("地图的行数和列数需为 2–20 的整数".into());
    }
    let contains = |x: i32, z: i32| x >= -3 && x < cols - 3 && z >= -2 && z < rows - 2;
    let cast_v = log.get("cast").and_then(|v| v.as_array()).ok_or("战斗剧本字段不完整")?;
    let skills_v = log.get("skills").and_then(|v| v.as_array()).ok_or("战斗剧本字段不完整")?;
    let moves_v = log.get("moves").and_then(|v| v.as_array()).ok_or("战斗剧本字段不完整")?;
    if cast_v.len() < 2 || cast_v.len() > 10 || skills_v.is_empty() || skills_v.len() > 16 || moves_v.len() > 160 {
        return Err("战斗剧本需要 2–10 名角色、1–16 个技能，最多 160 步".into());
    }
    let mut skills: Vec<SimSkill> = Vec::new();
    for s in skills_v {
        let id = s.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
        let style = s.get("style").and_then(|v| v.as_str()).unwrap_or("");
        if id == 0 || skills.iter().any(|k| k.id == id) || !matches!(style, "slash" | "pulse" | "heal" | "frames") {
            return Err("请检查技能卡名称和命中动画".into());
        }
        let name = s.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        skills.push(SimSkill { id, name, style: style.into(), default_amount: s.get("amount").and_then(|v| v.as_i64()).unwrap_or(0) as i32, preset: s.get("preset").and_then(|v| v.as_str()).map(str::to_string) });
    }
    let mut units: Vec<SimUnit> = Vec::new();
    let mut tiles: Vec<(i32, i32)> = Vec::new();
    for c in cast_v {
        let id = c.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
        let hp = c.get("hp").and_then(|v| v.as_i64()).unwrap_or(0);
        let x = c.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let z = c.get("z").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        if id == 0 || units.iter().any(|u| u.id == id) || !(1..=999_999).contains(&hp) {
            return Err("请检查角色编号、姓名和初始 HP（1–999999）".into());
        }
        if !contains(x, z) || tiles.contains(&(x, z)) {
            return Err("站位超出棋盘或重叠，请为每个角色选一个空格".into());
        }
        let sids: Vec<i64> = c.get("skillIds").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_i64()).collect()).unwrap_or_else(|| skills.iter().map(|s| s.id).collect());
        if sids.iter().any(|sid| !skills.iter().any(|s| s.id == *sid)) {
            return Err("角色持有的技能不存在".into());
        }
        tiles.push((x, z));
        units.push(SimUnit {
            id, name: c.get("name").and_then(|v| v.as_str()).unwrap_or("角色").into(),
            src: c.get("src").and_then(|v| v.as_str()).unwrap_or("bai-normal").into(),
            hp, skill_ids: sids, x, z, ally: true,
        });
    }
    let mut active: Vec<usize> = (0..units.len()).collect();
    if let Some(lu) = log.get("lineup").and_then(|v| v.as_array()) {
        active = lu.iter().filter_map(|id| id.as_i64().and_then(|id| units.iter().position(|u| u.id == id))).collect();
        if active.len() != lu.len() {
            return Err("上场名单包含未定义角色".into());
        }
    }
    if active.len() < 2 {
        return Err("请选择至少 2 名不同的上场角色".into());
    }
    let on_board = |id: i64| active.iter().copied().find(|&j| units[j].id == id);
    let initial_hp: Vec<i64> = units.iter().map(|u| u.hp).collect();
    let mut hp = initial_hp.clone();
    let mut items: Vec<PlanItem> = Vec::new();
    let mut last = 1i32;
    let mut elapsed: u64 = 0;
    let (mut start, mut total_ms) = (0u32, 0u64);
    for (i, m) in moves_v.iter().enumerate() {
        let kind = m.get("kind").and_then(|v| v.as_str()).unwrap_or("attack").to_string();
        if kind == "walk" && m.get("path").and_then(|v| v.as_array()).map(|a| a.is_empty()).unwrap_or(true) {
            return Err(format!("第 {} 步：请先为行动角色选择路线", i + 1));
        }
        let round = m.get("round").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
        let ms = m.get("ms").and_then(|v| v.as_i64()).unwrap_or(1800) as u32;
        let amount = m.get("amount").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let max_ms = if kind == "say" { 60_000 } else { 8_000 };
        if round < last || round > 9999 || ms < 600 || ms > max_ms || !(-999_999..=999_999).contains(&amount) {
            return Err(format!("第 {} 步：请检查回合、时长和数值，回合不能倒退", i + 1));
        }
        let actor_id = m.get("actor").and_then(|v| v.as_i64()).unwrap_or(0);
        let target_id = m.get("target").and_then(|v| v.as_i64()).unwrap_or(actor_id);
        let actor = on_board(actor_id).ok_or_else(|| format!("第 {} 步：行动角色未上场", i + 1))?;
        let target = on_board(target_id).ok_or_else(|| format!("第 {} 步：目标未上场", i + 1))?;
        let mut skill_idx = None;
        let start_tiles = tiles.clone();
        if kind == "attack" {
            let sid = m.get("skill").and_then(|v| v.as_i64()).unwrap_or(0);
            let sidx = skills.iter().position(|s| s.id == sid).ok_or_else(|| format!("第 {} 步：出手人没有这张技能卡", i + 1))?;
            if !units[actor].skill_ids.is_empty() && !units[actor].skill_ids.contains(&sid) {
                return Err(format!("第 {} 步：出手人没有这张技能卡，请先在角色卡里勾选", i + 1));
            }
            skill_idx = Some(sidx);
        } else {
            if amount != 0 || m.get("skill").and_then(|v| v.as_i64()).unwrap_or(0) != 0 {
                return Err(format!("第 {} 步：行动类型和内容不符", i + 1));
            }
            if kind == "walk" {
                if actor != target {
                    return Err(format!("第 {} 步：请先为行动角色选择路线", i + 1));
                }
                let raw_path: Vec<(i32, i32)> = m.get("path").and_then(|v| v.as_array()).into_iter().flatten()
                    .map(|p| (p.get(0).and_then(|v| v.as_i64()).unwrap_or(99) as i32, p.get(1).and_then(|v| v.as_i64()).unwrap_or(99) as i32))
                    .collect();
                if raw_path.is_empty() || raw_path.len() > step_limit(cols, rows) {
                    return Err(format!("第 {} 步：请先为行动角色选择路线（一次最多 {} 格）", i + 1, step_limit(cols, rows)));
                }
                let mut pos = tiles[actor];
                for &(nx, nz) in &raw_path {
                    let adj = (nx - pos.0).abs() + (nz - pos.1).abs() == 1;
                    if !adj || !contains(nx, nz) || (0..units.len()).any(|j| j != actor && tiles[j] == (nx, nz)) {
                        return Err(format!("第 {} 步：路线不通，只能走到上下左右相邻的空格", i + 1));
                    }
                    pos = (nx, nz);
                }
                tiles[actor] = pos;
            }
            if m.get("shot").and_then(|v| v.as_str()).map(|s| !valid_shot(s)).unwrap_or(false) {
                return Err(format!("第 {} 步：镜头参数无效", i + 1));
            }
        }
        last = round;
        elapsed += u64::from(ms);
        total_ms += u64::from(ms);
        let end = ((elapsed as f64 * fps / 1000.).round() as u32).max(start + 1);
        let hit = start + ((f64::from(end - start - 1) * IMPACT).round() as u32);
        let before = hp.clone();
        if kind == "attack" {
            // battle_plan.rs:505 —— 唯一 HP 变化公式：扣血为正、治疗为负、下限 0、上限初始 max_hp
            hp[target] = (hp[target] - i64::from(amount)).clamp(0, initial_hp[target]);
        }
        let text = m.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
        items.push(PlanItem {
            id: m.get("id").and_then(|v| v.as_i64()).unwrap_or(i as i64 + 1),
            round, actor, target, skill: skill_idx, start, hit, end,
            before, after: hp.clone(), tiles: tiles.clone(), kind, text, amount,
            shot: m.get("shot").and_then(|v| v.as_str()).unwrap_or("push").to_string(),
            path: m.get("path").and_then(|v| v.as_array()).into_iter().flatten()
                .map(|p| (p.get(0).and_then(|v| v.as_i64()).unwrap_or(0) as i32, p.get(1).and_then(|v| v.as_i64()).unwrap_or(0) as i32)).collect(),
            ms,
            start_tiles,
        });
        start = end;
    }
    if total_ms > 600_000 {
        return Err("单段战斗演出最多 10 分钟，请拆成两段".into());
    }
    for i in 0..units.len() {
        units[i].x = tiles[i].0;
        units[i].z = tiles[i].1;
    }
    Ok(SimPlan {
        units, skills, items, initial_hp, final_hp: hp, total: start, fps,
        source: "local:battle_plan.rs 同源公式".into(),
    })
}

/// 解析服务端 `/api/rules`（op=`battle.plan`）返回的 `value` 字段。
/// `value` 即 `battle_plan.rs:545-546` 返回的 `{items, total, hp, ...}`。
pub fn plan_from_http_value(value: &Value, log: &Value, fps: f64) -> Result<SimPlan, String> {
    let arr = value.get("items").and_then(|v| v.as_array()).ok_or("服务端 battle.plan 返回缺少 items")?;
    let local = local_plan(log, fps)?;
    let mut items = local.items.clone();
    if items.len() != arr.len() {
        return Err("服务端返回的推演步数与本地日志不一致".into());
    }
    let read_hp = |v: &Value| -> Option<Vec<i64>> {
        Some(v.as_array()?.iter().map(|x| x.as_i64()).collect::<Option<Vec<_>>>()?)
    };
    for (item, row) in items.iter_mut().zip(arr.iter()) {
        let Some(before) = row.get("before").and_then(read_hp) else { return Err("服务端返回缺少 before HP".into()) };
        let Some(after) = row.get("after").and_then(read_hp) else { return Err("服务端返回缺少 after HP".into()) };
        item.before = before;
        item.after = after;
        if let Some(n) = row.get("start").and_then(|v| v.as_u64()) { item.start = n as u32; }
        if let Some(n) = row.get("hit").and_then(|v| v.as_u64()) { item.hit = n as u32; }
        if let Some(n) = row.get("end").and_then(|v| v.as_u64()) { item.end = n as u32; }
    }
    let final_hp = value.get("hp").and_then(read_hp).unwrap_or(local.final_hp);
    Ok(SimPlan {
        items, initial_hp: local.initial_hp, final_hp, units: local.units, skills: local.skills,
        total: value.get("total").and_then(|v| v.as_u64()).unwrap_or(local.total as u64) as u32,
        fps, source: "http:/api/rules (battle.plan)".into(),
    })
}

impl SimPlan {
    /// 对应 `battle-scene.js:29-48`：找到 `time < entry.end` 的当前项，命中帧前用 before，之后用 after。
    pub fn sample(&self, frame: u32) -> FrameSample {
        let time = frame.min(self.total.saturating_sub(1));
        let index = self.items.iter().position(|m| time < m.end);
        let Some(idx) = index else {
            return FrameSample { frame: time, index: None, hp: self.final_hp.clone(), progress: 1.0, impacted: true };
        };
        let e = &self.items[idx];
        let impacted = time >= e.hit;
        let hp = if impacted { e.after.clone() } else { e.before.clone() };
        let progress = if e.end <= e.start + 1 {
            if impacted { 1.0 } else { 0.0 }
        } else if !impacted {
            IMPACT * (time - e.start) as f64 / (e.hit.max(e.start + 1) - e.start) as f64
        } else {
            IMPACT + (1.0 - IMPACT) * (time - e.hit) as f64 / (e.end.saturating_sub(1).max(e.hit + 1) - e.hit) as f64
        };
        FrameSample { frame: time, index: Some(idx), hp, progress: progress.clamp(0.0, 1.0), impacted }
    }

    /// 当前帧所处行动索引（尚未进入任何区间时返回 0 或 None）。
    pub fn active_index(&self, frame: u32) -> Option<usize> {
        self.sample(frame).index.or(if self.items.is_empty() { None } else { Some(self.items.len() - 1) })
    }
}

/// 确定性随机源（SplitMix64），用于自动回合推演中可复现的目标/技能挑选。
/// 注意：内核结算本身无随机（`battle_plan.rs:505`），seed 只影响自动生成的出手指令。
#[derive(Clone, Debug)]
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed.wrapping_add(0x9E37_79B9_7F4A_7C15) }
    }
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn pick(&mut self, len: usize) -> usize {
        if len == 0 { 0 } else { (self.next_u64() % len as u64) as usize }
    }
}

/// 用确定性 seed 为一回合生成双方存活角色的攻防指令。
/// - `alive`: `(cast_id, hp)`；`ally_of`: `(cast_id, is_ally)`；
/// - `owner_skills`: `(cast_id, Vec<skill_id>)`；
/// - `skills_meta`: `(skill_id, name, style, default_amount)`。
/// 治疗技能（`style == "heal"`）生成负 `amount`（与 `battle_fx.rs:43` 治疗为负一致）。
pub fn generate_round_orders(
    round: i32,
    alive: &[(i64, i64)],
    ally_of: &dyn Fn(i64) -> bool,
    owner_skills: &[(i64, Vec<i64>)],
    skills_meta: &[(i64, String, String, i32)],
    seed: u64,
    id_start: i64,
) -> Vec<SimOrder> {
    let mut rng = SeededRng::new(seed ^ (round as u64).wrapping_mul(0x9E37_79B9));
    let order: Vec<(i64, i64)> = alive.iter().copied().filter(|(_, hp)| *hp > 0).collect();
    let mut out = Vec::new();
    let mut next_id = id_start;
    for (cid, _hp) in order {
        let sids: Vec<i64> = owner_skills.iter().find(|(id, _)| *id == cid).map(|(_, v)| v.clone()).unwrap_or_default();
        if sids.is_empty() {
            continue;
        }
        let sid = sids[rng.pick(sids.len())];
        let (style, def_amt) = skills_meta.iter().find(|(id, ..)| *id == sid)
            .map(|(_, _, st, amt)| (st.as_str(), *amt)).unwrap_or(("slash", 22));
        if style == "heal" {
            let friends: Vec<i64> = alive.iter().filter(|(id, h)| *h > 0 && ally_of(*id) == ally_of(cid)).map(|(id, _)| *id).collect();
            if friends.is_empty() { continue; }
            let target = friends[rng.pick(friends.len())];
            let heal = def_amt.abs().max(1);
            out.push(SimOrder { id: next_id, kind: "attack".into(), actor: cid, target, skill_id: sid, text: String::new(), amount: -heal, round });
        } else {
            let foes: Vec<i64> = alive.iter().filter(|(id, h)| *h > 0 && ally_of(*id) != ally_of(cid)).map(|(id, _)| *id).collect();
            if foes.is_empty() { continue; }
            let target = foes[rng.pick(foes.len())];
            let amt = if def_amt == 0 { 22 } else { def_amt.abs() };
            out.push(SimOrder { id: next_id, kind: "attack".into(), actor: cid, target, skill_id: sid, text: String::new(), amount: amt, round });
        }
        next_id += 1;
    }
    out
}


/// 通用 `battle.plan` 求值：优先通过闭包发 HTTP（服务端 `st.backend.post_json_raw`），
/// 失败（离线、未启动服务端或网络错误）时回退到本地与 `battle_plan.rs` 逐行等价的求值器。
/// 通用 `battle.plan` 求值：优先通过闭包发 HTTP（服务端 `st.backend.post_json_raw`），
/// 失败（离线、未启动服务端或网络错误）时回退到本地与 `battle_plan.rs` 逐行等价的求值器。
/// 返回 `((Ok(plan) | Err(msg)), Option<回退/降级说明>)`。
pub fn resolve_plan_with<F>(log: &Value, fps: f64, http_post: F) -> (Result<SimPlan, String>, Option<String>)
where
    F: FnOnce(&Value) -> Result<Value, String>,
{
    let req = json!({ "op": RULE_BATTLE_PLAN, "log": log, "fps": fps });
    match http_post(&req) {
        Ok(resp) => {
            if resp.get("ok").and_then(|v| v.as_bool()) == Some(false) {
                let msg = resp.pointer("/error/message").and_then(|v| v.as_str()).unwrap_or("服务端规则返回失败");
                return (Err(msg.to_string()), None);
            }
            match plan_from_http_value(resp.get("value").unwrap_or(&resp), log, fps) {
                Ok(plan) => (Ok(plan), None),
                Err(e) => match local_plan(log, fps) {
                    Ok(mut p) => {
                        p.source = "local:battle_plan.rs 同源公式".into();
                        (Ok(p), Some(format!("HTTP 结果解析异常（{e}），已用本地同源公式")))
                    }
                    Err(le) => (Err(le), None),
                },
            }
        }
        Err(err) => match local_plan(log, fps) {
            Ok(plan) => (Ok(plan), Some(format!("服务端不可用（{err}），已用本地同源公式"))),
            Err(local_err) => (Err(format!("{local_err}（服务端：{err}）")), None),
        },
    }
}

/// 面向 UI 的推演会话状态（纯 Rust、无 egui 依赖，便于单元测试直接驱动）。
#[derive(Clone, Debug)]
pub struct SimSession {
    pub plan: Option<SimPlan>,
    /// 当前播放帧（0..plan.total）。
    pub frame: u32,
    /// 当前已执行到的计划步索引（0..=items.len()）。
    pub step: usize,
    pub playing: bool,
    pub seed: u64,
    pub last_error: Option<String>,
    pub note: Option<String>,
    pub source_label: String,
    pub log_lines: Vec<String>,
    pub last_tick_ms: u64,
}

impl Default for SimSession {
    fn default() -> Self {
        Self {
            plan: None, frame: 0, step: 0, playing: false, seed: 2026,
            last_error: None, note: None, source_label: String::new(),
            log_lines: Vec::new(), last_tick_ms: 0,
        }
    }
}

impl SimSession {
    pub fn set_plan(&mut self, res: Result<SimPlan, String>, note: Option<String>) {
        self.playing = false;
        self.frame = 0;
        self.step = 0;
        self.log_lines.clear();
        self.last_error = None;
        self.note = note;
        match res {
            Ok(p) => {
                self.source_label = p.source.clone();
                self.log_lines.push(format!("载入推演计划：{} 步，总帧数 {}，来源 {}", p.items.len(), p.total, p.source));
                self.plan = Some(p);
            }
            Err(e) => {
                self.plan = None;
                self.source_label.clear();
                self.last_error = Some(e);
            }
        }
    }

    /// 当前时刻各单位 HP（按命中帧切换 before/after）。
    pub fn current_hp(&self) -> Vec<i64> {
        let Some(p) = &self.plan else { return Vec::new() };
        p.sample(self.frame).hp
    }

    /// 单步推进：跳到下一个命中帧（或下一步区间末尾），记录伤害/治疗/移动/对白日志。
    pub fn step_next(&mut self) -> bool {
        let Some(p) = self.plan.clone() else { return false };
        if p.items.is_empty() {
            return false;
        }
        let next_step = self.step.min(p.items.len() - 1);
        let e = p.items[next_step].clone();
        self.frame = e.hit;
        self.step = next_step + 1;
        self.append_step_log(&p, &e);
        true
    }

    /// 单步后退：回到上一步命中前的状态。
    pub fn step_prev(&mut self) -> bool {
        let Some(p) = self.plan.clone() else { return false };
        if self.step == 0 {
            return false;
        }
        let back = self.step - 1;
        self.step = back;
        self.frame = p.items[back].start;
        true
    }
    pub fn reset(&mut self) {
        self.playing = false;
        self.frame = 0;
        self.step = 0;
        self.log_lines.clear();
        if let Some(p) = &self.plan {
            self.log_lines.push(format!("已重置至开场：共 {} 步待执行", p.items.len()));
        }
    }

    /// 推进到下一个回合边界（若当前回合未结束则先跳到回合末，再执行下一回合全部步骤）。
    pub fn step_round(&mut self) -> bool {
        let Some(p) = self.plan.clone() else { return false };
        if self.step >= p.items.len() {
            return false;
        }
        let cur_round = p.items[self.step].round;
        let mut moved = false;
        while self.step < p.items.len() && p.items[self.step].round == cur_round {
            moved = self.step_next() || moved;
        }
        moved
    }

    /// 推进一帧（用于播放）；若跨越命中帧则补充该步日志。返回是否仍在播放。
    pub fn advance_ms(&mut self, delta_ms: u32) -> bool {
        let Some(p) = self.plan.clone() else { self.playing = false; return false };
        if !self.playing {
            return false;
        }
        let fps = p.fps.max(1.0);
        let next_frame = self.frame.saturating_add((f64::from(delta_ms) * fps / 1000.0).round().max(1.0) as u32);
        let target = next_frame.min(p.total.saturating_sub(1));
        while self.step < p.items.len() && p.items[self.step].hit <= target {
            let e = p.items[self.step].clone();
            self.append_step_log(&p, &e);
            self.step += 1;
        }
        self.frame = target;
        if self.frame >= p.total.saturating_sub(1) {
            self.step = p.items.len();
            self.playing = false;
        }
        self.playing
    }

    fn append_step_log(&mut self, p: &SimPlan, e: &PlanItem) {
        let actor_name = p.units.get(e.actor).map(|u| u.name.as_str()).unwrap_or("?");
        let target_name = p.units.get(e.target).map(|u| u.name.as_str()).unwrap_or("?");
        match e.kind.as_str() {
            "attack" => {
                let skill_name = e.skill.and_then(|si| p.skills.get(si)).map(|s| s.name.as_str()).unwrap_or("技能");
                let t_before = e.before.get(e.target).copied().unwrap_or(0);
                let t_after = e.after.get(e.target).copied().unwrap_or(0);
                let delta = t_after - t_before;
                let tag = if delta < 0 { format!("伤害 {}", -delta) } else if delta > 0 { format!("治疗 +{}", delta) } else { "0 变化（护盾/未扣血）".into() };
                self.log_lines.push(format!("[R{} #{} f{}] {} 对 {} 施放「{}」→ {}（{} → {}）", e.round, e.id, e.hit, actor_name, target_name, skill_name, tag, t_before, t_after));
            }
            "say" => self.log_lines.push(format!("[R{} #{}] {} 说：「{}」（HP 不变）", e.round, e.id, actor_name, e.text)),
            "walk" => self.log_lines.push(format!("[R{} #{}] {} 移动到新格 ({},{})（HP 不变）", e.round, e.id, actor_name, e.tiles.get(e.actor).map(|t| t.0).unwrap_or(0), e.tiles.get(e.actor).map(|t| t.1).unwrap_or(0))),
            _ => self.log_lines.push(format!("[R{} #{}] {} 执行 {}", e.round, e.id, actor_name, e.kind)),
        }
        if self.log_lines.len() > 200 {
            let drop_n = self.log_lines.len() - 200;
            self.log_lines.drain(0..drop_n);
        }
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn battle_unit_hp_formula_clamps_and_heals_negative_amount() {
        let mut log = json!({
            "version": 3,
            "cast": [{"id":1,"name":"甲","src":"bai-normal","hp":100,"x":-2,"z":0}, {"id":2,"name":"乙","src":"hei-normal","hp":80,"x":2,"z":0}],
            "skills": [{"id":1,"name":"斩","style":"slash","frames":[]}],
            "moves": [
                {"id":1,"round":1,"kind":"attack","actor":1,"target":2,"skill":1,"amount":90,"ms":1800,"shot":"push"},
                {"id":2,"round":2,"kind":"attack","actor":2,"target":2,"skill":1,"amount":-50,"ms":1800,"shot":"wide"}
            ]
        });
        let p = local_plan(&log, 30.0).unwrap();
        assert_eq!(p.items[0].after, vec![100, 0], "80 - 90 截断为 0");
        assert_eq!(p.items[1].after, vec![100, 50], "0 - (-50) = 50，不超过 max_hp");
        log["moves"][0]["amount"] = json!(0);
        assert_eq!(local_plan(&log, 30.0).unwrap().items[0].after, vec![100, 80], "0 伤害（护盾预设）不改 HP");
    }

    #[test]
    fn battle_unit_http_plan_request_contract() {
        let log = json!({"version":3});
        let (res, _) = resolve_plan_with(&log, 30.0, |req| {
            assert_eq!(req["op"], json!("battle.plan"));
            assert_eq!(req["fps"], json!(30.0));
            Err("offline".to_string())
        });
        assert!(res.is_err(), "非法日志在本地和 HTTP 都不可通过校验时返回错误");
    }
}
