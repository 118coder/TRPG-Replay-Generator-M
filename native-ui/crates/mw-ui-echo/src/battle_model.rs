//! 战斗模式模块私有状态与卡库/剧本数据模型（存于 `"battle_local"`，不改 uistate.rs）。
//! 卡库格式严格兼容 Web `battle-document.js`：
//! `doc_raw["battleLibrary"] = { "cast": [{id,name,src,hp,skillIds:[...],team?}], "skills": [{id,name,style,frames:[],amount?}] }`
//! 阵营缺省规则与 Web `battle-widgets.js` 一致：`team == "enemy" || (team != "ally" && id % 2 == 0) ? enemy : ally`。

use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq)]
pub struct CastEntry {
    pub id: i64,
    pub name: String,
    pub src: String,
    pub hp: i64,
    pub skill_ids: Vec<i64>,
    pub team: String,
    pub face_camera: bool,
}

impl CastEntry {
    pub fn is_ally(&self) -> bool {
        self.team != "enemy" && !(self.team != "ally" && self.id % 2 == 0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SkillEntry {
    pub id: i64,
    pub name: String,
    pub style: String,
    pub amount: i64,
    pub preset: Option<String>,
    pub fx_x: i32,
    pub fx_y: i32,
    pub fx_scale: i32,
}

impl SkillEntry {
    pub fn with_preset(id: i64, preset: &str) -> Option<Self> {
        let p = super::battle_extra::fx_preset(preset)?;
        Some(Self {
            id,
            name: p.name.into(),
            style: p.style.into(),
            amount: p.amount as i64,
            preset: Some(p.id.into()),
            fx_x: 0,
            fx_y: 0,
            fx_scale: 100,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LibData {
    pub cast: Vec<CastEntry>,
    pub skills: Vec<SkillEntry>,
}

pub fn default_lib() -> LibData {
    LibData {
        cast: vec![
            CastEntry { id: 1, name: "小白".into(), src: "bai-normal".into(), hp: 100, skill_ids: vec![1, 2, 3], team: "ally".into(), face_camera: true },
            CastEntry { id: 2, name: "小黑".into(), src: "hei-normal".into(), hp: 100, skill_ids: vec![1, 2, 3], team: "enemy".into(), face_camera: true },
        ],
        skills: vec![
            SkillEntry { id: 1, name: "弧光斩".into(), style: "slash".into(), amount: 30, preset: Some("moon".into()), fx_x: 0, fx_y: 0, fx_scale: 100 },
            SkillEntry { id: 2, name: "星环".into(), style: "pulse".into(), amount: 22, preset: None, fx_x: 0, fx_y: 0, fx_scale: 100 },
            SkillEntry { id: 3, name: "回春".into(), style: "heal".into(), amount: 35, preset: Some("lotus".into()), fx_x: 0, fx_y: 0, fx_scale: 100 },
        ],
    }
}

pub fn style_label(style: &str) -> &'static str {
    match style {
        "slash" => "斩击",
        "heal" => "治疗",
        _ => "脉冲",
    }
}

pub fn style_from_label(lbl: &str) -> &'static str {
    match lbl {
        "斩击" => "slash",
        "治疗" => "heal",
        _ => "pulse",
    }
}

pub const PORTRAIT_CHOICES: [(&str, &str); 12] = [
    ("bai-normal", "小白 · 默认"),
    ("bai-happy", "小白 · 开心"),
    ("bai-think", "小白 · 思考"),
    ("bai-angry", "小白 · 生气"),
    ("bai-scared", "小白 · 害怕"),
    ("bai-relieved", "小白 · 释然"),
    ("hei-normal", "小黑 · 默认"),
    ("hei-happy", "小黑 · 开心"),
    ("hei-think", "小黑 · 思考"),
    ("hei-angry", "小黑 · 生气"),
    ("hei-scared", "小黑 · 害怕"),
    ("hei-cold", "小黑 · 冷淡"),
];

pub fn lib_from_doc(st: &mw_ui_core::state::AppState) -> LibData {
    let saved = st.doc_raw.as_ref().and_then(|d| d.get("battleLibrary"));
    let def = default_lib();
    let Some(lib) = saved else { return def };
    let cast_v = lib.get("cast").and_then(|v| v.as_array());
    let skill_v = lib.get("skills").and_then(|v| v.as_array());
    let (Some(cv), Some(sv)) = (cast_v, skill_v) else { return def };
    let skills: Vec<SkillEntry> = sv.iter().enumerate().map(|(i, s)| {
        let style = s.get("style").and_then(|v| v.as_str()).unwrap_or("pulse").to_string();
        let default_amt = match style.as_str() { "slash" => 30, "heal" => 35, _ => 22 };
        SkillEntry {
            id: s.get("id").and_then(|v| v.as_i64()).unwrap_or(i as i64 + 1),
            name: s.get("name").and_then(|v| v.as_str()).unwrap_or("技能").to_string(),
            amount: s.get("amount").and_then(|v| v.as_i64()).unwrap_or(default_amt),
            style,
            preset: s.get("preset").and_then(|v| v.as_str()).filter(|p| super::battle_extra::fx_preset(p).is_some()).map(str::to_string),
            fx_x: s.get("fxX").and_then(|v| v.as_i64()).unwrap_or(0).clamp(-100, 100) as i32,
            fx_y: s.get("fxY").and_then(|v| v.as_i64()).unwrap_or(0).clamp(-100, 100) as i32,
            fx_scale: s.get("fxScale").and_then(|v| v.as_i64()).unwrap_or(100).clamp(50, 180) as i32,
        }
    }).collect();
    let cast: Vec<CastEntry> = cv.iter().enumerate().map(|(i, c)| {
        let id = c.get("id").and_then(|v| v.as_i64()).unwrap_or(i as i64 + 1);
        let team = c.get("team").and_then(|v| v.as_str()).map(str::to_string).unwrap_or_else(|| if id % 2 == 0 { "enemy".into() } else { "ally".into() });
        CastEntry {
            id,
            name: c.get("name").and_then(|v| v.as_str()).unwrap_or("角色").to_string(),
            src: c.get("src").and_then(|v| v.as_str()).unwrap_or("bai-normal").to_string(),
            hp: c.get("hp").and_then(|v| v.as_i64()).unwrap_or(100),
            skill_ids: c.get("skillIds").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_else(|| skills.iter().map(|s| s.id).collect()),
            team,
            face_camera: c.get("faceCamera").and_then(|v| v.as_bool()).unwrap_or(true),
        }
    }).collect();
    LibData { cast, skills }
}

pub fn lib_to_value(lib: &LibData) -> Value {
    let cast: Vec<Value> = lib.cast.iter().map(|c| json!({
        "id": c.id, "name": c.name, "src": c.src, "hp": c.hp, "skillIds": c.skill_ids, "team": c.team, "faceCamera": c.face_camera
    })).collect();
    let skills: Vec<Value> = lib.skills.iter().map(|s| {
        let mut v = json!({
            "id": s.id, "name": s.name, "style": s.style, "frames": [], "amount": s.amount,
            "fxX": s.fx_x, "fxY": s.fx_y, "fxScale": s.fx_scale
        });
        if let Some(p) = &s.preset {
            v["preset"] = json!(p);
        }
        v
    }).collect();
    json!({ "cast": cast, "skills": skills })
}

/// 卡片库变更历史（用于顶栏撤销/重做，与 st.undo 剧本历史互不干扰；同时也支持 st.undo/redo）。
pub struct LibHistory {
    pub undo: Vec<LibData>,
    pub redo: Vec<LibData>,
}

impl Default for LibHistory {
    fn default() -> Self {
        Self { undo: Vec::new(), redo: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActionRow {
    pub id: i64,
    pub kind: String, // move / say / attack / actor
    pub actor: i64,
    pub target: i64,
    pub skill_id: i64,
    pub text: String,
    pub amount: i32,
    pub round: i32,
    pub path: Vec<(i32, i32)>, // 内核 tile 坐标（x+4,z+3 对应 1 起用户坐标）
    pub shot: String,
    pub ms: i32,
}

impl ActionRow {
    pub fn summary(&self, lib: &LibData) -> String {
        let aname = lib.cast.iter().find(|c| c.id == self.actor).map(|c| c.name.as_str()).unwrap_or("未知");
        let tname = lib.cast.iter().find(|c| c.id == self.target).map(|c| c.name.as_str()).unwrap_or("");
        let sname = lib.skills.iter().find(|s| s.id == self.skill_id).map(|s| s.name.as_str()).unwrap_or("");
        match self.kind.as_str() {
            "move" | "walk" => format!("{} 走 {} 格 · {}", aname, self.path.len(), super::battle_extra::shot_label(&self.shot)),
            "say" => format!("{} 说：「{}」", aname, if self.text.is_empty() { "（输入台词）" } else { &self.text }),
            "attack" => format!("{} 对 {} 使用 {}（伤害 {}）", aname, tname, sname, self.amount),
            _ => format!("{} 上场布阵", aname),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BattleDraft {
    pub name: String,
    pub rounds: i32,
    pub units: Vec<(i64, i32, i32)>, // (cast_id, col 0..cols, row 0..rows)，col/row 为 0 起棋盘索引
    pub rows: Vec<ActionRow>,
    pub cols: i32,
    pub rows_count: i32,
    pub scenery: String, // appearance.scenery：bamboo / snow / aether / maple
    pub atmosphere: String, // appearance.atmosphere
    pub atmosphere_power: i32, // 25 / 50 / 75 / 100
    pub rotation: i32, // map.rotation 度
    pub lines: i32, // map.lines 格线浓度 %
}

#[derive(Clone, Debug)]
pub struct BtLocal {
    pub hist_undo: Vec<LibData>,
    pub hist_redo: Vec<LibData>,
    pub drafts: Vec<BattleDraft>,
    pub cur_draft: usize,
    pub in_script: bool,
    pub sel_unit: usize, // cast id 存这里不方便负数，用 selected_cast_id
    pub place_cast_id: i64,
    pub edit_kind: String,
    pub edit_text: String,
    pub new_draft_name: String,
    pub new_draft_open: bool,
    pub sim: super::battle_sim::SimSession,
    pub sim_open: bool,
    // 卡库滚动位置保留（v0.2.1：点选卡片不归零/不跳动，按页签各自保留）
    pub lib_scroll_cast: f32,
    pub lib_scroll_skill: f32,
}

impl Default for BtLocal {
    fn default() -> Self {
        Self {
            hist_undo: Vec::new(),
            hist_redo: Vec::new(),
            drafts: Vec::new(),
            cur_draft: 0,
            in_script: false,
            sel_unit: 0,
            place_cast_id: 1,
            edit_kind: "attack".into(),
            edit_text: "轮到我了！".into(),
            new_draft_name: String::new(),
            new_draft_open: false,
            sim: super::battle_sim::SimSession::default(),
            sim_open: true,
            lib_scroll_cast: 0.0,
            lib_scroll_skill: 0.0,
        }
    }
}

/// 把卡库写回 `st.doc_raw["battleLibrary"]` 并记录撤销栈、标脏。
pub fn commit_lib(st: &mut mw_ui_core::state::AppState, local: &mut BtLocal, next: &LibData) -> bool {
    let prev = lib_from_doc(st);
    if prev == *next {
        return false;
    }
    local.hist_undo.push(prev);
    if local.hist_undo.len() > 50 {
        local.hist_undo.remove(0);
    }
    local.hist_redo.clear();
    let val = lib_to_value(next);
    if st.doc_raw.is_none() {
        st.doc_raw = Some(json!({ "rgl": st.rgl.clone() }));
    }
    if let Some(obj) = st.doc_raw.as_mut().and_then(|d| d.as_object_mut()) {
        obj.insert("battleLibrary".into(), val);
    }
    st.mark_dirty();
    true
}

pub fn undo_lib(st: &mut mw_ui_core::state::AppState, local: &mut BtLocal) -> bool {
    let Some(prev) = local.hist_undo.pop() else {
        // 兜底也尝试 st.undo()（撤销剧本栈）
        return false;
    };
    let cur = lib_from_doc(st);
    local.hist_redo.push(cur);
    write_lib_raw(st, &prev);
    true
}

pub fn redo_lib(st: &mut mw_ui_core::state::AppState, local: &mut BtLocal) -> bool {
    let Some(next) = local.hist_redo.pop() else {
        return false;
    };
    let cur = lib_from_doc(st);
    local.hist_undo.push(cur);
    write_lib_raw(st, &next);
    true
}

fn write_lib_raw(st: &mut mw_ui_core::state::AppState, lib: &LibData) {
    let val = lib_to_value(lib);
    if st.doc_raw.is_none() {
        st.doc_raw = Some(json!({ "rgl": st.rgl.clone() }));
    }
    if let Some(obj) = st.doc_raw.as_mut().and_then(|d| d.as_object_mut()) {
        obj.insert("battleLibrary".into(), val);
    }
    st.mark_dirty();
}

pub fn next_id(ids: impl Iterator<Item = i64>) -> i64 {
    ids.max().unwrap_or(0) + 1
}

/// 新增角色卡：自动命名「新角色 N」（若重名递增），HP 100，3 个默认技能（继承默认技能 id），我方。
pub fn add_cast_card(lib: &mut LibData, src: &str) -> usize {
    let id = next_id(lib.cast.iter().map(|c| c.id));
    let default_skill_ids: Vec<i64> = lib.skills.iter().take(3).map(|s| s.id).collect();
    let mut n = lib.cast.len().max(3);
    let mut name = format!("新角色 {}", n);
    while lib.cast.iter().any(|c| c.name == name) {
        n += 1;
        name = format!("新角色 {}", n);
    }
    lib.cast.push(CastEntry {
        id,
        name,
        src: if src.is_empty() { "bai-normal" } else { src }.to_string(),
        hp: 100,
        skill_ids: default_skill_ids,
        team: "ally".into(),
        face_camera: true,
    });
    lib.cast.len() - 1
}

pub fn add_skill_card(lib: &mut LibData, owner_cast_id: Option<i64>) -> usize {
    let id = next_id(lib.skills.iter().map(|s| s.id));
    lib.skills.push(SkillEntry { id, name: format!("技能 {}", id), style: "pulse".into(), amount: 25, preset: None, fx_x: 0, fx_y: 0, fx_scale: 100 });
    if let Some(cid) = owner_cast_id {
        if let Some(c) = lib.cast.iter_mut().find(|c| c.id == cid) {
            if !c.skill_ids.contains(&id) {
                c.skill_ids.push(id);
            }
        }
    }
    lib.skills.len() - 1
}

pub fn remove_cast_card(lib: &mut LibData, idx: usize) -> bool {
    if idx >= lib.cast.len() || lib.cast.len() <= 1 {
        return false;
    }
    lib.cast.remove(idx);
    true
}

pub fn remove_skill_card(lib: &mut LibData, idx: usize) -> bool {
    if idx >= lib.skills.len() || lib.skills.len() <= 1 {
        return false;
    }
    let sid = lib.skills[idx].id;
    lib.skills.remove(idx);
    for c in &mut lib.cast {
        c.skill_ids.retain(|&s| s != sid);
    }
    true
}

pub fn duplicate_cast_card(lib: &mut LibData, idx: usize) -> Option<usize> {
    let src = lib.cast.get(idx)?.clone();
    let mut copy = src.clone();
    copy.id = next_id(lib.cast.iter().map(|c| c.id));
    let base = format!("{} 副本", src.name);
    let mut name = base.clone();
    let mut n = 2;
    while lib.cast.iter().any(|c| c.name == name) {
        name = format!("{} {}", base, n);
        n += 1;
    }
    copy.name = name;
    lib.cast.push(copy);
    Some(lib.cast.len() - 1)
}

/// 新建战斗剧本草稿：默认名「战斗剧本 N」，默认带前 2 名角色上场与示例行动行。
pub fn create_draft(lib: &LibData, index_hint: usize) -> BattleDraft {
    let name = format!("战斗剧本 {}", index_hint.max(1));
    let mut units = Vec::new();
    for (i, c) in lib.cast.iter().take(4).enumerate() {
        let pos = [(1, 1), (6, 4), (2, 4), (5, 1)][i % 4];
        units.push((c.id, pos.0, pos.1));
    }
    let rows = if lib.cast.len() >= 2 {
        let a = lib.cast[0].id;
        let b = lib.cast[1].id;
        let sk = lib.cast[0].skill_ids.first().copied().unwrap_or(1);
        vec![
            ActionRow { id: 1, kind: "move".into(), actor: a, target: a, skill_id: sk, text: String::new(), amount: 0, round: 1, path: vec![(-1, -1)], shot: "push".into(), ms: 600 },
            ActionRow { id: 2, kind: "say".into(), actor: b, target: a, skill_id: 1, text: "想赢我？先过这招！".into(), amount: 0, round: 1, path: Vec::new(), shot: "push".into(), ms: 2400 },
            ActionRow { id: 3, kind: "attack".into(), actor: a, target: b, skill_id: sk, text: String::new(), amount: 30, round: 1, path: Vec::new(), shot: "push".into(), ms: 1800 },
        ]
    } else {
        Vec::new()
    };
    BattleDraft { name, rounds: 3, units, rows, cols: 8, rows_count: 6, scenery: "snow".into(), atmosphere: String::new(), atmosphere_power: 75, rotation: 0, lines: 52 }
}

/// 点击棋盘格子（布阵模式）：若已有棋子则交换位置；否则把当前选中角色落位到该格。
pub fn place_on_cell(draft: &mut BattleDraft, cast_id: i64, col: i32, row: i32) {
    place_on_cell_sized(draft, cast_id, col, row, draft.cols, draft.rows_count);
}

pub fn place_on_cell_sized(draft: &mut BattleDraft, cast_id: i64, col: i32, row: i32, cols: i32, rows_count: i32) {
    if col < 0 || col >= cols || row < 0 || row >= rows_count {
        return;
    }
    // 若该格已有其他单位：交换两者的位置
    let existing_idx = draft.units.iter().position(|&(id, c, r)| id != cast_id && c == col && r == row);
    if let Some(pos_idx) = draft.units.iter().position(|&(id, _, _)| id == cast_id) {
        if let Some(other_idx) = existing_idx {
            let old = (draft.units[pos_idx].1, draft.units[pos_idx].2);
            draft.units[other_idx].1 = old.0;
            draft.units[other_idx].2 = old.1;
        }
        draft.units[pos_idx].1 = col;
        draft.units[pos_idx].2 = row;
    } else {
        // 若格子已被占，不占新格，先移除占格者再落位（简单且确定）
        draft.units.retain(|&(_, c, r)| !(c == col && r == row));
        draft.units.push((cast_id, col, row));
    }
    if !draft.rows.iter().any(|r| r.kind == "actor" && r.actor == cast_id) {
        let next_row_id = draft.rows.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        draft.rows.push(ActionRow { id: next_row_id, kind: "actor".into(), actor: cast_id, target: cast_id, skill_id: 1, text: String::new(), amount: 0, round: 1, path: Vec::new(), shot: "push".into(), ms: 1800 });
    }
}

pub fn add_action_row(draft: &mut BattleDraft, kind: &str, text: &str) {
    let next_row_id = draft.rows.iter().map(|r| r.id).max().unwrap_or(0) + 1;
    let actor = draft.units.first().map(|u| u.0).unwrap_or(1);
    let target = draft.units.get(1).map(|u| u.0).unwrap_or(actor);
    draft.rows.push(ActionRow {
        id: next_row_id,
        kind: kind.to_string(),
        actor,
        target,
        skill_id: 1,
        text: text.to_string(),
        amount: 30,
        round: draft.rounds.max(1),
        path: Vec::new(),
        shot: "push".into(),
        ms: 1800,
    });
}

/// 棋盘格坐标名（列字母 A..T，行号 1..20；与 Web `battle-panels.js:23` 的 D+x 在 7 列默认盘一致需另用 web_address）。
pub fn cell_label(col: i32, row: i32) -> String {
    let letter = char::from_u32('A' as u32 + col.clamp(0, 25) as u32).unwrap_or('A');
    format!("{}{}", letter, row + 1)
}

/// Web `battle-panels.js:23` / `battle-showcase.js:9` 的地址：`String.fromCharCode(68+x) + (z+3)`。
/// 在默认 7×5 棋盘上首格 (x=-3,z=-2) 即 D1；左上 (1,1) 对应 (x,z)=(-3,-2)。
pub fn web_address(tile: (i32, i32)) -> String {
    let ch = char::from_u32(('D' as u32).wrapping_add(tile.0 as u32)).unwrap_or('D');
    format!("{}{}", ch, tile.1 + 3)
}
