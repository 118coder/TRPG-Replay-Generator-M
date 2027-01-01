//! 剧本行编辑后的行号迁移：界面（WASM `script.edit`）与服务端 `/api/remap` 共用同一套规则。
//!
//! 每一行的去向按优先级取一：结构化 `edits`（调用方声明插/删/换/移；回放到旧文本后必须逐行等于新文本，
//! 否则 `editsMismatch` 并退回内容对齐，最坏只是退化成纯文本编辑的结果）> 显式 `map`（旧→新行号表）>
//! 内容对齐（前后缀、同文配对、按位补配）。被迁移的是覆盖层 `lines`、行锚 `refs` 与 `# mw-pos:N` /
//! `# 机位:N` 标记；重复对白的身份冲突只在界面判定（服务端没有 `dialogParts`，`oldDialog` 全为 false）。

use crate::model::Overrides;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{hash_map::Entry, BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

type R = Result<Value, String>;

fn err(s: &str) -> String {
    s.into()
}

pub fn dispatch(op: &str, r: &Value) -> R {
    match op {
        "script.edit" => edit(r),
        _ => Err(err("不支持的内核规则操作")),
    }
}

fn rows(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_owned).collect()
}

/// JS `Number(key)` + `Number.isInteger`：只有整数才算行号（1 基）。
fn line_number(key: &str) -> Option<i64> {
    let x = key.trim().parse::<f64>().ok()?;
    (x.is_finite() && x.fract() == 0.0 && x.abs() <= 9_007_199_254_740_991.0).then_some(x as i64)
}

fn integer(v: &Value) -> Option<usize> {
    let x = v.as_f64()?;
    (x.is_finite() && x.fract() == 0.0 && (0.0..=9_007_199_254_740_991.0).contains(&x)).then_some(x as usize)
}

fn strings(v: &Value) -> Option<Vec<String>> {
    v.as_array().map(|a| {
        a.iter()
            .map(|s| match s {
                Value::String(x) => x.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            })
            .collect()
    })
}

fn flags(v: Option<&Value>) -> Vec<bool> {
    v.and_then(Value::as_array)
        .map(|a| a.iter().map(|x| x.as_bool().unwrap_or(false)).collect())
        .unwrap_or_default()
}

fn non_empty_object(v: &Value) -> bool {
    v.as_object().is_some_and(|m| !m.is_empty())
}

fn mark_head() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new("^\\s*#\\s*(?:mw-pos|机位):").expect("invalid built-in regex"))
}

fn mark_target() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new("(mw-pos|机位):([0-9]+)").expect("invalid built-in regex"))
}

/// 旧 0 基 → 新 0 基；None = 该行已删除。与前端原 applyScript 的内容对齐逐行一致。
fn align(a: &[String], b: &[String]) -> Vec<Option<usize>> {
    fn pair(map: &mut [Option<usize>], taken: &mut [bool], i: usize, j: usize) {
        map[i] = Some(j);
        taken[j] = true;
    }
    let mut map: Vec<Option<usize>> = vec![None; a.len()];
    let mut taken = vec![false; b.len()];
    let (mut l, mut i, mut j) = (0isize, a.len() as isize - 1, b.len() as isize - 1);
    while l <= i && l <= j && a[l as usize] == b[l as usize] {
        pair(&mut map, &mut taken, l as usize, l as usize);
        l += 1;
    }
    while i >= l && j >= l && a[i as usize] == b[j as usize] {
        pair(&mut map, &mut taken, i as usize, j as usize);
        i -= 1;
        j -= 1;
    }
    // 同文配对：从右往左入队，pop 取到的是最靠左的新行（与 JS 一致）。
    let mut queue: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut k = j;
    while k >= l {
        queue.entry(b[k as usize].as_str()).or_default().push(k as usize);
        k -= 1;
    }
    for k in l..=i {
        let k = k as usize;
        if let Some(dest) = queue.get_mut(a[k].as_str()).and_then(|q| q.pop()) {
            pair(&mut map, &mut taken, k, dest);
        }
    }
    // 同一行改字、改角色、改时长仍保留本行参数。
    for k in l..=i.min(j) {
        let k = k as usize;
        if map[k].is_none() && !taken[k] {
            pair(&mut map, &mut taken, k, k);
        }
    }
    map
}

/// 同文行数在编辑前后不一致且原本就有重复：哪一条是原件说不清，refs 与对白覆盖不猜。
fn ambiguous(a: &[String], b: &[String]) -> HashSet<String> {
    fn count(rows: &[String]) -> HashMap<&str, usize> {
        let mut out: HashMap<&str, usize> = HashMap::new();
        for raw in rows {
            *out.entry(raw.as_str()).or_insert(0) += 1;
        }
        out
    }
    let after = count(b);
    let mut out = HashSet::new();
    for (raw, before) in count(a) {
        let remaining = after.get(raw).copied().unwrap_or(0);
        if before != remaining && before.max(remaining) > 1 {
            out.insert(raw.to_string());
        }
    }
    out
}

enum Edit {
    Insert { at: usize, lines: Vec<String> },
    Delete { from: usize, to: usize },
    Replace { from: usize, to: usize, lines: Vec<String> },
    Move { from: usize, to: usize },
}

fn parse_edit(v: &Value) -> Option<Edit> {
    match v.get("op")?.as_str()? {
        "insert" => Some(Edit::Insert { at: v.get("at").and_then(integer)?, lines: strings(v.get("lines")?)? }),
        "delete" => Some(Edit::Delete { from: v.get("from").and_then(integer)?, to: v.get("to").and_then(integer)? }),
        "replace" => Some(Edit::Replace {
            from: v.get("from").and_then(integer)?,
            to: v.get("to").and_then(integer)?,
            lines: strings(v.get("lines")?)?,
        }),
        "move" => Some(Edit::Move { from: v.get("from").and_then(integer)?, to: v.get("to").and_then(integer)? }),
        _ => None,
    }
}

/// 把 edits 回放到旧行数组，同时带着每行的旧下标穿线；任何越界都视为无效。
fn replay(a: &[String], edits: &[Edit]) -> Option<(Vec<String>, Vec<Option<usize>>)> {
    let mut cur = a.to_vec();
    let mut ids: Vec<Option<usize>> = (0..a.len()).map(Some).collect();
    for edit in edits {
        match edit {
            Edit::Insert { at, lines } => {
                if *at > cur.len() {
                    return None;
                }
                drop(cur.splice(*at..*at, lines.iter().cloned()));
                drop(ids.splice(*at..*at, vec![None; lines.len()]));
            }
            Edit::Delete { from, to } => {
                if *from > *to || *to >= cur.len() {
                    return None;
                }
                drop(cur.drain(*from..=*to));
                drop(ids.drain(*from..=*to));
            }
            Edit::Replace { from, to, lines } => {
                if *from > *to || *to >= cur.len() {
                    return None;
                }
                // 按位配对：旧第 i 行对应新第 i 行（同一行改字保留参数），多出的旧行删除、多出的新行视为插入。
                let block = to - from + 1;
                for (k, line) in lines.iter().enumerate().take(block) {
                    cur[*from + k].clone_from(line);
                }
                if lines.len() > block {
                    let at = from + block;
                    drop(cur.splice(at..at, lines[block..].iter().cloned()));
                    drop(ids.splice(at..at, vec![None; lines.len() - block]));
                } else if block > lines.len() {
                    let at = from + lines.len();
                    drop(cur.drain(at..=*to));
                    drop(ids.drain(at..=*to));
                }
            }
            Edit::Move { from, to } => {
                if *from >= cur.len() || *to >= cur.len() {
                    return None;
                }
                let line = cur.remove(*from);
                let id = ids.remove(*from);
                cur.insert(*to, line);
                ids.insert(*to, id);
            }
        }
    }
    let mut to = vec![None; a.len()];
    for (k, id) in ids.iter().enumerate() {
        if let Some(old) = id {
            to[*old] = Some(k);
        }
    }
    Some((cur, to))
}

/// 显式映射：长度等于旧行数，值为新行号（1 基，0 = 删除）。
fn parse_map(v: &Value, old_len: usize) -> Option<Vec<Option<usize>>> {
    let arr = v.as_array()?;
    if arr.len() != old_len {
        return None;
    }
    let mut out = Vec::with_capacity(arr.len());
    for x in arr {
        out.push(integer(x)?.checked_sub(1));
    }
    Some(out)
}

/// 返回 (去向, 是否来自 edits/map, edits 是否无效或不一致)。
fn resolve(r: &Value, a: &[String], b: &[String]) -> (Vec<Option<usize>>, bool, bool) {
    if let Some(list) = r.get("edits").and_then(Value::as_array).filter(|l| !l.is_empty()) {
        let replayed = list.iter().map(parse_edit).collect::<Option<Vec<Edit>>>().and_then(|edits| replay(a, &edits));
        if let Some((_, to)) = replayed.filter(|(cur, _)| cur.as_slice() == b) {
            return (to, true, false);
        }
        return (align(a, b), false, true);
    }
    if let Some(to) = r.get("map").and_then(|m| parse_map(m, a.len())) {
        return (to, true, false);
    }
    if r.get("map").is_some() {
        return (align(a, b), false, true);
    }
    (align(a, b), false, false)
}

/// 一次编辑的行去向与判定依据；迁移覆盖层、行锚、标记共用。
struct Migration<'a> {
    a: &'a [String],
    b_len: usize,
    to: Vec<Option<usize>>,
    /// 去向来自 edits/map：调用方已明确指定，不再按重复对白规则丢弃或暂存。
    structured: bool,
    ambiguous: HashSet<String>,
    old_dialog: Vec<bool>,
    next_dialog: Vec<bool>,
}

impl Migration<'_> {
    /// 旧 1 基行号 → (旧下标, 新下标)。
    fn locate(&self, source: i64) -> Option<(usize, Option<usize>)> {
        let i = source.checked_sub(1).and_then(|i| usize::try_from(i).ok())?;
        Some((i, self.to.get(i).copied().flatten()))
    }

    /// 返回 (新 lines, 新增冲突, 新增数)。非整数键原样保留。
    fn migrate_lines(&self, lines: Option<&Map<String, Value>>) -> (Map<String, Value>, Vec<Value>, usize) {
        let (mut out, mut conflicts, mut added) = (Map::new(), Vec::new(), 0);
        for (key, value) in lines.into_iter().flatten() {
            let Some(source) = line_number(key) else {
                out.insert(key.clone(), value.clone());
                continue;
            };
            let Some((i, dest)) = self.locate(source) else {
                continue;
            };
            let raw = self.a.get(i);
            let conflict = !self.structured
                && raw.is_some_and(|raw| self.ambiguous.contains(raw.as_str()))
                && self.old_dialog.get(i).copied().unwrap_or(false)
                && non_empty_object(value);
            if conflict {
                let (id, mut saved) = (value.get("id").and_then(Value::as_str).unwrap_or("").to_string(), value.clone());
                if let Some(obj) = saved.as_object_mut() {
                    obj.insert("id".into(), Value::String(id.clone()));
                }
                if let Some(fade) = saved.get_mut("fade").and_then(Value::as_object_mut) {
                    fade.insert("id".into(), Value::String(id.clone()));
                }
                conflicts.push(json!({ "id": id, "sourceLine": source, "raw": raw.map(String::as_str), "overrideData": saved }));
                added += 1;
                continue;
            }
            if let Some(dest) = dest.filter(|d| *d < self.b_len) {
                out.insert((dest + 1).to_string(), value.clone());
            }
        }
        (out, conflicts, added)
    }

    /// refs 条目 `[旧行号, 任意载荷]` → `[[新行号, 载荷], ...]`；同一新行后者覆盖前者（同 JS Map.set）。
    fn migrate_refs(&self, refs: &[Value]) -> Vec<Value> {
        let (mut out, mut index): (Vec<Value>, HashMap<usize, usize>) = (Vec::new(), HashMap::new());
        for item in refs {
            let Some(pair) = item.as_array() else {
                continue;
            };
            let Some((i, dest)) = pair.first().and_then(integer).and_then(|n| self.locate(n as i64)) else {
                continue;
            };
            let Some(dest) = dest.filter(|d| *d < self.b_len) else {
                continue;
            };
            if !self.structured && self.a.get(i).is_some_and(|raw| self.ambiguous.contains(raw.as_str())) {
                continue;
            }
            let value = pair.get(1).cloned().unwrap_or(Value::Null);
            match index.entry(dest) {
                Entry::Occupied(e) => out[*e.get()][1] = value,
                Entry::Vacant(e) => {
                    e.insert(out.len());
                    out.push(json!([dest + 1, value]));
                }
            }
        }
        out
    }

    /// 标记行指向的对白改了行号就改编号，指向的不是对白就整行置空。返回是否有改动。
    fn rewrite_marks(&self, b: &mut [String]) -> bool {
        let mut mark_lines: HashSet<&str> = HashSet::new();
        for raw in self.a {
            if mark_head().is_match(raw) {
                mark_lines.insert(raw.as_str());
            }
        }
        let mut changed = false;
        for line in b {
            if !mark_lines.contains(line.as_str()) {
                continue;
            }
            let Some(c) = mark_target().captures(line.as_str()) else {
                continue;
            };
            let n: Option<u64> = c.get(2).and_then(|m| m.as_str().parse().ok());
            if n == Some(0) {
                continue;
            }
            let dest = n.and_then(|n| usize::try_from(n - 1).ok()).and_then(|i| self.to.get(i)).copied().flatten();
            let is_dialog = dest.is_some_and(|d| self.next_dialog.get(d).copied().unwrap_or(false));
            let replaced = match dest {
                Some(d) if is_dialog => {
                    let whole = c.get(0).expect("regex match always has group 0");
                    let kind = c.get(1).map_or("", |m| m.as_str());
                    let line_no = d + 1;
                    let mut s = line.clone();
                    s.replace_range(whole.start()..whole.end(), &format!("{kind}:{line_no}"));
                    s
                }
                _ => String::new(),
            };
            if replaced != *line {
                *line = replaced;
                changed = true;
            }
        }
        changed
    }
}

/// `script.edit`：`old`/`next` 为编辑前后全文；可选 `edits`、`map`、`overrides`、`refs`、`oldDialog`、
/// `nextDialog`、`marks`。返回 `text`（标记重写后的全文）、迁移后的 `overrides`/`refs`、新增冲突数、
/// `editsMismatch` 与调试用 `map`（旧 0 基下标 → 新 1 基行号，0 = 删除）。
pub fn edit(r: &Value) -> R {
    let old = r.get("old").and_then(Value::as_str).ok_or_else(|| err("script.edit 缺少 old"))?;
    let next = r.get("next").and_then(Value::as_str).ok_or_else(|| err("script.edit 缺少 next"))?;
    let a = rows(old);
    let mut b = rows(next);
    let (to, structured, edits_mismatch) = resolve(r, &a, &b);
    let refs: Option<&[Value]> = r.get("refs").and_then(Value::as_array).map(Vec::as_slice);
    let overrides = r.get("overrides").and_then(Value::as_object);
    let migration = Migration {
        a: &a,
        b_len: b.len(),
        to,
        structured,
        ambiguous: if structured || (refs.is_none() && overrides.is_none()) {
            HashSet::new()
        } else {
            ambiguous(&a, &b)
        },
        old_dialog: flags(r.get("oldDialog")),
        next_dialog: flags(r.get("nextDialog")),
    };
    let mut added = 0;
    let overrides_out = overrides.map(|ov| {
        let (lines, fresh, count) = migration.migrate_lines(ov.get("lines").and_then(Value::as_object));
        added = count;
        let mut conflicts: Vec<Value> = ov.get("lineConflicts").and_then(Value::as_array).cloned().unwrap_or_default();
        conflicts.extend(fresh);
        let mut out = Map::new();
        for (key, value) in ov {
            if key.as_str() != "lines" && key.as_str() != "lineConflicts" {
                out.insert(key.clone(), value.clone());
            }
        }
        out.insert("lines".into(), Value::Object(lines));
        out.insert("lineConflicts".into(), Value::Array(conflicts));
        Value::Object(out)
    });
    let refs_out = refs.map(|list| migration.migrate_refs(list));
    let marks = r.get("marks").and_then(Value::as_bool).unwrap_or(false);
    let text = if marks && migration.rewrite_marks(&mut b) { b.join("\n") } else { next.to_string() };
    Ok(json!({
        "text": text,
        "overrides": overrides_out,
        "refs": refs_out,
        "conflictsAdded": added,
        "editsMismatch": edits_mismatch,
        "map": migration.to.iter().map(|d| d.map_or(0, |x| x + 1)).collect::<Vec<usize>>(),
    }))
}

/// 服务端 `/api/remap`：没有 `dialogParts`，不会新增冲突；`global`/`markers`/`line_conflicts` 原样保留。
pub fn remap_overrides(old: &str, new: &str, overrides: &Overrides) -> Overrides {
    let a = rows(old);
    let to = align(&a, &rows(new));
    let mut out = overrides.clone();
    out.lines = BTreeMap::new();
    for (key, value) in &overrides.lines {
        match line_number(key) {
            None => {
                out.lines.insert(key.clone(), value.clone());
            }
            Some(source) => {
                let dest = source
                    .checked_sub(1)
                    .and_then(|i| usize::try_from(i).ok())
                    .and_then(|i| to.get(i))
                    .copied()
                    .flatten();
                if let Some(dest) = dest {
                    out.lines.insert((dest + 1).to_string(), value.clone());
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{LineIdentityConflict, LineOverride};

    fn one_based(to: &[Option<usize>]) -> Vec<usize> {
        to.iter().map(|d| d.map_or(0, |x| x + 1)).collect()
    }

    fn run(req: Value) -> Value {
        edit(&req).expect("script.edit should succeed")
    }

    #[test]
    fn align_keeps_prefix_suffix_and_pairs_by_position() {
        let a = rows("A\nB\nC");
        assert_eq!(one_based(&align(&a, &rows("A\nB\nC"))), [1, 2, 3]);
        assert_eq!(one_based(&align(&a, &rows("X\nA\nB\nC"))), [2, 3, 4]);
        assert_eq!(one_based(&align(&a, &rows("A\nC"))), [1, 0, 2]);
        // 同一行改字仍留在本行。
        assert_eq!(one_based(&align(&a, &rows("A\nX\nC"))), [1, 2, 3]);
        assert_eq!(one_based(&align(&a, &rows("A\nX\nB\nC"))), [1, 3, 4]);
        assert_eq!(one_based(&align(&a, &rows("B\nC\nA"))), [3, 1, 2]);
        assert!(align(&[], &rows("A")).is_empty());
        assert!(align(&rows("A"), &[])[0].is_none());
    }

    #[test]
    fn edits_insert_delete_move_replace() {
        let req = |old: &str, next: &str, edits: Value| run(json!({ "old": old, "next": next, "edits": edits }));
        let r = req("A\nB\nC", "A\nX\nY\nB\nC", json!([{ "op": "insert", "at": 1, "lines": ["X", "Y"] }]));
        assert_eq!(r["map"], json!([1, 4, 5]), "插 2 行后 B 在第 4 行、C 在第 5 行");
        assert_eq!(r["editsMismatch"], json!(false));
        let r = req("A\nB\nC", "A\nC", json!([{ "op": "delete", "from": 1, "to": 1 }]));
        assert_eq!(r["map"], json!([1, 0, 2]));
        let r = req("A\nB\nC", "B\nA\nC", json!([{ "op": "move", "from": 0, "to": 1 }]));
        assert_eq!(r["map"], json!([2, 1, 3]));
        let r = req("A\nB\nC\nD", "A\nZ\nD", json!([{ "op": "replace", "from": 1, "to": 2, "lines": ["Z"] }]));
        assert_eq!(r["map"], json!([1, 2, 0, 3]));
        let r = req("A\nB\nC", "A\nB\nX\nY\nC", json!([{ "op": "replace", "from": 1, "to": 1, "lines": ["B", "X", "Y"] }]));
        assert_eq!(r["map"], json!([1, 2, 5]), "B 按位保留，X/Y 插在其后，C 后移到第 5 行");
        // 多段改动按顺序作用于当前数组：先删再插。
        let r = req("A\nB\nC", "X\nA\nC", json!([{ "op": "delete", "from": 1, "to": 1 }, { "op": "insert", "at": 0, "lines": ["X"] }]));
        assert_eq!(r["map"], json!([2, 0, 3]));
    }

    #[test]
    fn edits_mismatch_falls_back_to_alignment() {
        let r = run(json!({ "old": "A\nB\nC", "next": "A\nB", "edits": [{ "op": "insert", "at": 0, "lines": ["Q"] }] }));
        assert_eq!(r["editsMismatch"], json!(true));
        assert_eq!(r["map"], json!([1, 2, 0]));
        let r = run(json!({ "old": "A\nB\nC", "next": "A\nB", "edits": [{ "op": "delete", "from": 1, "to": 9 }] }));
        assert_eq!(r["editsMismatch"], json!(true));
        let r = run(json!({ "old": "A\nB\nC", "next": "A\nB", "edits": [{ "op": "nope" }] }));
        assert_eq!(r["editsMismatch"], json!(true));
        let r = run(json!({ "old": "A\nB\nC", "next": "A\nB", "map": [1, 2] }));
        assert_eq!(r["editsMismatch"], json!(true));
        assert_eq!(r["map"], json!([1, 2, 0]));
    }

    #[test]
    fn duplicate_dialog_conflicts_only_with_old_dialog() {
        let old = "[A]:一\n[B]:二\n[A]:一";
        let mut req = json!({
            "old": old, "next": "[A]:一\n[B]:二",
            "overrides": { "lines": { "1": { "id": "x", "duration": 5 }, "2": { "duration": 7 }, "3": { "fade": { "frames": 3 } } }, "global": { "masterVolume": 0.5 } },
        });
        let plain = edit(&req).expect("script.edit");
        assert_eq!(plain["conflictsAdded"], json!(0));
        assert_eq!(plain["overrides"]["lines"], json!({ "1": { "id": "x", "duration": 5 }, "2": { "duration": 7 } }));
        assert_eq!(plain["overrides"]["global"], json!({ "masterVolume": 0.5 }));
        req["oldDialog"] = json!([true, true, true]);
        let conflicted = edit(&req).expect("script.edit");
        assert_eq!(conflicted["conflictsAdded"], json!(2));
        assert_eq!(conflicted["overrides"]["lines"], json!({ "2": { "duration": 7 } }));
        assert_eq!(
            conflicted["overrides"]["lineConflicts"],
            json!([
                { "id": "x", "sourceLine": 1, "raw": "[A]:一", "overrideData": { "id": "x", "duration": 5 } },
                { "id": "", "sourceLine": 3, "raw": "[A]:一", "overrideData": { "id": "", "fade": { "frames": 3, "id": "" } } },
            ])
        );
        // 结构化去向不再按重复对白规则暂存。
        req["edits"] = json!([{ "op": "delete", "from": 2, "to": 2 }]);
        let structured = edit(&req).expect("script.edit");
        assert_eq!(structured["conflictsAdded"], json!(0));
        assert_eq!(structured["overrides"]["lines"], json!({ "1": { "id": "x", "duration": 5 }, "2": { "duration": 7 } }));
    }

    #[test]
    fn refs_follow_lines_and_drop_ambiguous_copies() {
        let r = run(json!({ "old": "A\nB\nA", "next": "A\nB", "refs": [[1, "r1"], [2, "r2"], [3, "r3"]] }));
        assert_eq!(r["refs"], json!([[2, "r2"]]));
        let r = run(json!({ "old": "A\nB\nA", "next": "A\nB", "refs": [[1, "r1"], [2, "r2"], [3, "r3"]], "edits": [{ "op": "delete", "from": 2, "to": 2 }] }));
        assert_eq!(r["refs"], json!([[1, "r1"], [2, "r2"]]));
        let r = run(json!({ "old": "A", "next": "B", "refs": [[1, {}]] }));
        assert_eq!(r["refs"], json!([[1, {}]]));
        let r = run(json!({ "old": "A", "next": "A", "map": [0], "refs": [[1, 0]] }));
        assert_eq!(r["refs"], json!([]));
        // 显式映射把两条旧行并到同一新行：后者覆盖前者（同 JS Map.set）。
        let r = run(json!({ "old": "A\nB", "next": "A", "map": [1, 1], "refs": [[1, "a"], [2, "b"]] }));
        assert_eq!(r["refs"], json!([[1, "b"]]));
        let r = run(json!({ "old": "A", "next": "A" }));
        assert_eq!(r["refs"], json!(null));
        assert_eq!(r["overrides"], json!(null));
    }

    #[test]
    fn mark_lines_follow_dialog_or_blank_out() {
        let old = "[A]:一\n# mw-pos:1\n[B]:二";
        let r = run(json!({ "old": old, "next": "[X]:零\n[A]:一\n# mw-pos:1\n[B]:二", "marks": true, "nextDialog": [false, true, false, false] }));
        assert_eq!(r["text"], json!("[X]:零\n[A]:一\n# mw-pos:2\n[B]:二"));
        let old = "[A]:一\n# 机位:1\n[B]:二";
        let r = run(json!({ "old": old, "next": "<wait>:5\n[B]:二\n# 机位:1", "marks": true, "nextDialog": [false, true, false] }));
        assert_eq!(r["text"], json!("<wait>:5\n[B]:二\n"));
        // 没传 marks 就不做标记重写。
        let r = run(json!({ "old": old, "next": "<wait>:5\n[B]:二\n# 机位:1", "nextDialog": [false, true, false] }));
        assert_eq!(r["text"], json!("<wait>:5\n[B]:二\n# 机位:1"));
    }

    #[test]
    fn explicit_map_wins_over_content() {
        // 内容对齐会把 A→第 2 行、B→第 1 行；显式 map 说 A→1、B→2，以 map 为准；越界/为 0 的行丢弃。
        assert_eq!(one_based(&align(&rows("A\nB\nC"), &rows("B\nA"))), [2, 1, 0]);
        let r = run(json!({
            "old": "A\nB\nC", "next": "B\nA", "map": [1, 2, 0],
            "overrides": { "lines": { "1": { "duration": 1 }, "2": { "duration": 2 }, "abc": { "duration": 3 } } },
            "refs": [[1, "a"], [2, "b"], [3, "c"]],
        }));
        assert_eq!(r["map"], json!([1, 2, 0]));
        assert_eq!(r["editsMismatch"], json!(false));
        assert_eq!(r["overrides"]["lines"], json!({ "1": { "duration": 1 }, "2": { "duration": 2 }, "abc": { "duration": 3 } }));
        assert_eq!(r["refs"], json!([[1, "a"], [2, "b"]]));
        // map 指到不存在的行：丢弃（与 JS 旧实现 dest>b.length 跳过一致）。
        let r = run(json!({ "old": "A\nB", "next": "A\nB", "map": [3, 1], "refs": [[1, "a"], [2, "b"]] }));
        assert_eq!(r["refs"], json!([[2, "b"]]));
    }

    #[test]
    fn identical_text_maps_every_line_to_itself() {
        let r = run(json!({ "old": "A\n\nB", "next": "A\n\nB", "overrides": { "lines": { "3": { "duration": 1 } } }, "refs": [[2, "blank"]] }));
        assert_eq!(r["map"], json!([1, 2, 3]));
        assert_eq!(r["overrides"]["lines"], json!({ "3": { "duration": 1 } }));
        assert_eq!(r["refs"], json!([[2, "blank"]]));
        assert_eq!(r["text"], json!("A\n\nB"));
    }

    #[test]
    fn server_remap_uses_same_alignment() {
        let mut ov = Overrides::default();
        ov.lines.insert("2".into(), LineOverride { duration: Some(42), ..Default::default() });
        ov.lines.insert("abc".into(), LineOverride { duration: Some(7), ..Default::default() });
        ov.line_conflicts.push(LineIdentityConflict { id: "c".into(), source_line: 2, raw: "x".into(), override_data: LineOverride::default() });
        let mapped = remap_overrides("[A]:一\n[B]:二\n[C]:三", "[X]:零\n[A]:一\n[B]:二\n[C]:三", &ov);
        assert_eq!(mapped.lines["3"].duration, Some(42));
        assert_eq!(mapped.lines["abc"].duration, Some(7));
        assert_eq!(mapped.lines.len(), 2);
        assert_eq!(mapped.line_conflicts.len(), 1);
        let shrunk = remap_overrides("A\nB\nC", "B\nC", &Overrides::default());
        assert!(shrunk.lines.is_empty());
    }

    #[test]
    fn dispatch_routes_script_edit_only() {
        assert!(dispatch("script.edit", &json!({ "old": "", "next": "" })).is_ok());
        assert_eq!(dispatch("script.other", &json!({})), Err("不支持的内核规则操作".into()));
        assert_eq!(dispatch("script.edit", &json!({ "next": "" })), Err("script.edit 缺少 old".into()));
    }
}
