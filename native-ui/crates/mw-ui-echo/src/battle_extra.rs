//! 战斗模式第 8 节补齐：地图卡库、手操走位校验、分档运镜与多机位、技能特效实时渲染。
//! 本文件纯逻辑自包含（仅依赖 serde_json），供 egui UI 与 `tests/battle_extra.rs` 共同引用。
//!
//! 规则出处（均为源码行号核对）：
//! - 镜头选项：`frontend/js/features/composer/battle-panels.js:9`（6 种 shot 与中文标签）、
//!   `battle-editor.js:329-341, 424-433`（写回动作行 `shot` 字段）、`battle_plan/script.rs:307-316`。
//! - 分档运镜：`crates/kernel/src/battle_plan/camera.rs:10-23`（WALKS 12 档参数表）、
//!   `camera.rs:102-107, 264-265`（`tier = min(path.len(), 12)`，输出 `walkTier`）。
//! - 地图主题/氛围：`frontend/js/features/stage/battle-scenery.js:9-14`（4 内置场景及配色）、
//!   `battle-scenery.js:614-624`（9 种战场氛围及强度 25/50/75/100，默认 75）、
//!   `battle-tools.js:7, 23-29, 49-68`（`map.cols/rows` 2–20、`rotation` -360..360、`lines` 0..100 与 `battle.resize`）。
//! - 手操走位：`crates/kernel/src/battle_plan.rs:194-209`（`step_limit` 48/32、范围 `-3..cols-3` / `-2..rows-2`、
//!   `neighbours` 仅上下左右 4 邻格且避开 `occupied`）、`battle_plan.rs:245-259`（`check_path`）、
//!   `frontend/js/features/composer/battle-editor.js:218-239`（直线拖动补格，拒绝斜走 `不能斜走。请从上一格横向或纵向拖动。`）、
//!   `battle-editor.js:362-380`（`pick` 点棋子选目标、`stepBack`/`emptyPath` 退一格/重画）、
//!   `battle-editor.js:421, 424-434`（`walkTime = clamp(len*420, 600, 8000)`，写回 `kind:'walk'` 动作行）、
//!   `battle_plan/script.rs:135-153, 242-254, 330-345`（脚本 `[角色:移动=(X1,Z1)>(X2,Z2);镜头=..]` 编码）。

use serde_json::{json, Value};

// ==================== 镜头与分档 ====================

pub const SHOTS: [(&str, &str); 6] = [
    ("push", "跟随推进"),
    ("orbit", "侧向环绕"),
    ("wide", "全景固定"),
    ("shoulder", "越肩视角"),
    ("first", "第一人称"),
    ("third", "第三人称"),
];

pub fn shot_label(key: &str) -> &'static str {
    SHOTS.iter().find(|(k, _)| *k == key).map(|(_, v)| *v).unwrap_or("跟随推进")
}

pub fn shot_script_word(key: &str) -> &'static str {
    match key {
        "push" => "推进",
        "orbit" => "环绕",
        "wide" => "全景",
        "shoulder" => "越肩",
        "first" => "第一人称",
        "third" => "第三人称",
        _ => "推进",
    }
}

/// `camera.rs:10-23` WALKS: [推进距离 push, 跟随权重 follow, 俯角下降 tilt_deg, 环绕弧角 arc_deg, 滤波半宽 radius]
pub const WALKS: [[f64; 5]; 12] = [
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

pub fn walk_tier(is_walk: bool, path_len: usize) -> usize {
    if is_walk { path_len.min(12) } else { 0 }
}
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn walk_at(start: (i32, i32), path: &[(i32, i32)], p: f64) -> (f64, f64) {
    if path.is_empty() { return (start.0 as f64, start.1 as f64); }
    let d = p * path.len() as f64;
    let n = (d as usize).min(path.len());
    let from = if n == 0 { start } else { path[n - 1] };
    let to = path.get(n).copied().unwrap_or(from);
    let mix = |a: i32, b: i32| a as f64 + (b - a) as f64 * smooth(d.fract());
    (mix(from.0, to.0), mix(from.1, to.1))
}

pub fn effect_stage_phase(kind: &str, staged: bool, p: f64, cast: usize, flight: usize) -> (&'static str, f64) {
    if kind != "attack" { return ("none", 0.0); }
    if !staged { return ("hit", ((p - 0.30) / 0.44).clamp(0.0, 1.0)); }
    if p >= 0.48 { return ("hit", ((p - 0.48) / 0.42).clamp(0.0, 1.0)); }
    if flight > 0 && (cast == 0 || p >= 0.2) {
        let start = if cast == 0 { 0.0 } else { 0.2 };
        return ("flight", ((p - start) / (0.48 - start)).clamp(0.0, 1.0));
    }
    ("cast", (p / if flight > 0 { 0.2 } else { 0.48 }).clamp(0.0, 1.0))
}


// ==================== 地图卡库（与 battle-scenery.js catalog 同源） ====================

#[derive(Clone, Debug, PartialEq)]
pub struct MapPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub top: &'static str,
    pub base: &'static str,
    pub rim: &'static str,
    pub cols: i32,
    pub rows: i32,
}

/// 4 内置战场主题（），附推荐棋盘尺寸。
pub const MAP_PRESETS: [MapPreset; 4] = [
    MapPreset { id: "bamboo", name: "月下竹庭", top: "#24545b", base: "#09232d", rim: "#84d4bd", cols: 8, rows: 6 },
    MapPreset { id: "snow", name: "雪岭山寺", top: "#4c6281", base: "#182542", rim: "#b3daff", cols: 7, rows: 5 },
    MapPreset { id: "aether", name: "云海浮城", top: "#3b576d", base: "#142b40", rim: "#ffe1a0", cols: 8, rows: 5 },
    MapPreset { id: "maple", name: "枫林夕照", top: "#674045", base: "#291527", rim: "#ffc487", cols: 7, rows: 6 },
];

pub fn map_preset(id: &str) -> Option<&'static MapPreset> {
    MAP_PRESETS.iter().find(|m| m.id == id)
}

// ==================== 手操走位校验（对齐内核 battle_plan.rs:194-259 与 battle-editor.js:218-239） ====================

/// 校验单步走位：仅上下左右 4 邻格、不越界、不穿其他单位占位。
pub fn check_walk_step(cols: i32, rows: i32, occupied: &[(i32, i32)], prev: (i32, i32), next: (i32, i32)) -> Result<(), String> {
    if next.0 < 0 || next.1 < 0 || next.0 >= cols || next.1 >= rows {
        return Err(format!("超出棋盘范围（0..{}，0..{}）", cols - 1, rows - 1));
    }
    let dx = (next.0 - prev.0).abs();
    let dz = (next.1 - prev.1).abs();
    if dx + dz != 1 {
        return Err("不能斜走或跳格，请从上一格横向或纵向移动一格。".into());
    }
    if occupied.contains(&next) {
        return Err("该格已有其他角色占用，不能穿人。".into());
    }
    Ok(())
}

/// 把一连串手操点击坐标转换为通过校验的路线：首格相邻则走一步，远端直格自动补格（同 Web battle-editor 直线补格），非法斜线报错。
pub fn extend_walk_path(cols: i32, rows: i32, start: (i32, i32), occupied: &[(i32, i32)], clicked: (i32, i32), current_path: &[(i32, i32)]) -> Result<Vec<(i32, i32)>, String> {
    // 若点在路径中已有位置：回撤到该位置（与 Web 折返语义一致）
    if let Some(idx) = current_path.iter().position(|p| *p == clicked) {
        return Ok(current_path[..=idx].to_vec());
    }
    let prev = current_path.last().copied().unwrap_or(start);
    let dx = clicked.0 - prev.0;
    let dz = clicked.1 - prev.1;
    // 斜角非同行/列点击拒绝
    if dx != 0 && dz != 0 {
        return Err("不能斜走。请从上一格横向或纵向点击。".into());
    }
    let dist = dx.abs() + dz.abs();
    if dist == 0 { return Ok(current_path.to_vec()); }
    let sx = if dx == 0 { 0 } else { dx / dx.abs() };
    let sz = if dz == 0 { 0 } else { dz / dz.abs() };
    let mut out = current_path.to_vec();
    let mut cur = prev;
    for _ in 0..dist {
        let next = (cur.0 + sx, cur.1 + sz);
        check_walk_step(cols, rows, occupied, cur, next)?;
        out.push(next);
        cur = next;
    }
    Ok(out)
}

/// 与内核 `battle_fx::PRESETS`（`crates/kernel/src/battle_fx.rs:42-55`）完全一致的 12 个技能预设表。
pub struct FxPresetMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub style: &'static str,
    pub amount: i32,
    pub ms: u32,
    pub shot: &'static str,
}


pub const FX_PRESETS: [FxPresetMeta; 12] = [
    FxPresetMeta { id: "moon", name: "月弧斩", style: "slash", amount: 24, ms: 1600, shot: "push" },
    FxPresetMeta { id: "blaze", name: "焚星陨", style: "pulse", amount: 36, ms: 2400, shot: "wide" },
    FxPresetMeta { id: "frost", name: "寒晶棘", style: "pulse", amount: 20, ms: 2000, shot: "push" },
    FxPresetMeta { id: "storm", name: "天雷引", style: "pulse", amount: 32, ms: 1800, shot: "wide" },
    FxPresetMeta { id: "lotus", name: "青莲愈", style: "heal", amount: -24, ms: 2400, shot: "push" },
    FxPresetMeta { id: "aegis", name: "星镜护盾", style: "pulse", amount: 0, ms: 2200, shot: "orbit" },
    FxPresetMeta { id: "void", name: "蚀日涡", style: "pulse", amount: 38, ms: 2600, shot: "wide" },
    FxPresetMeta { id: "meteor", name: "流星雨", style: "pulse", amount: 30, ms: 2600, shot: "wide" },
    FxPresetMeta { id: "thorn", name: "荆棘囚笼", style: "pulse", amount: 16, ms: 2100, shot: "push" },
    FxPresetMeta { id: "blade", name: "千刃归一", style: "slash", amount: 34, ms: 2100, shot: "wide" },
    FxPresetMeta { id: "tide", name: "沧海潮生", style: "pulse", amount: 28, ms: 2400, shot: "orbit" },
    FxPresetMeta { id: "butterfly", name: "蝶灵回春", style: "heal", amount: -32, ms: 2600, shot: "wide" },
];

pub fn fx_preset(id: &str) -> Option<&'static FxPresetMeta> {
    FX_PRESETS.iter().find(|p| p.id == id)
}
