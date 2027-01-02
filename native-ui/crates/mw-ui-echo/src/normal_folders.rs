//! 普通模式 · 媒体虚拟文件夹（对齐 `frontend/js/features/echo-normal/media-folders.js` v0.2.2）。
//!
//! 真值来源：
//! - 存储：`doc.media` 里的 `# mw-folders: <json>` 注释行（`{类型键: [{id,name,items:[...]}]}`），
//!   与 media 定义行共同往返；无该行视为无文件夹。
//! - 行为：`folderBaseName`（`.` 优先，`_`/`-`/`－` 回退）、建夹/改名/解散/删除/移入/移出/
//!   成员改名同步、搜索穿透与所属角标、文件夹卡片拼贴、面包屑、右键菜单、拖拽入夹。
//! - 角色页：按文件夹分组的立绘下拉 + 可折叠缩略图选立绘弹窗（底部空间不足自动向上弹出）。
//!
//! 跨帧 UI 状态放模块内 `OnceLock<Mutex<...>>`；文档写入统一走 [`apply_doc_edit`]，会压入
//! 原生 History（与 `st.undo()/redo()` 并行对齐的快照），保证媒体/角色/立绘映射改动可 Ctrl+Z 撤销。

use super::{c, text, tw, Pal, FS1, FS2, HEAD_H};
use crate::model::{self, MediaItem};
use crate::uistate::EchoUi;
use crate::widgets::{self, BtnStyle};
use egui::{Align2, Color32, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, OnceLock};

// ============================ 基础工具 ============================

const LINE_PREFIX: &str = "# mw-folders:";

fn lock_fui() -> MutexGuard<'static, FolderUi> {
    static S: OnceLock<Mutex<FolderUi>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(FolderUi::default())).lock().unwrap_or_else(|e| e.into_inner())
}

fn lock_track() -> MutexGuard<'static, UndoTrack> {
    static S: OnceLock<Mutex<UndoTrack>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(UndoTrack::default())).lock().unwrap_or_else(|e| e.into_inner())
}

pub fn load_ui(_ui: &Ui) -> FolderUi {
    lock_fui().clone()
}

pub fn save_ui(_ui: &Ui, fui: FolderUi) {
    *lock_fui() = fui;
}

fn to_base36(mut n: u64) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut out: Vec<char> = Vec::new();
    while n > 0 {
        let d = (n % 36) as u32;
        out.push(char::from_digit(d, 36).unwrap_or('0'));
        n /= 36;
    }
    out.iter().rev().collect()
}

pub fn new_folder_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering as AO};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let seq = SEQ.fetch_add(1, AO::Relaxed);
    let pid = std::process::id() as u64;
    let mut seed = now ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ pid.rotate_left(17);
    let mut rnd = String::new();
    for _ in 0..5 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let v = ((seed >> 33) % 36) as u32;
        rnd.push(char::from_digit(v, 36).unwrap_or('0'));
    }
    format!("fld_{}_{}", to_base36(now), rnd)
}

fn json_quote(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

/// JS `String(v == null ? '' : v)` 的近似（JSON 标量转字符串）。
fn json_scalar_string(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

/// `# mw-folders:` 行：`trim()` 后匹配 `^# mw-folders:\s*(.+)$`。
fn folder_line_payload(line: &str) -> Option<&str> {
    let t = line.trim();
    let rest = t.strip_prefix(LINE_PREFIX)?;
    let rest = rest.trim_start();
    if rest.is_empty() {
        None
    } else {
        Some(rest)
    }
}

fn media_line_name(line: &str) -> Option<&str> {
    let eq = line.find('=')?;
    let lhs = line[..eq].trim();
    if lhs.is_empty() {
        None
    } else {
        Some(lhs)
    }
}

// ============================ 文件夹数据模型 ============================

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub items: Vec<String>,
}

/// 保持类型键插入顺序的文件夹映射（对齐 JS 对象 / `JSON.stringify` 键顺序）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FolderMap {
    pub entries: Vec<(String, Vec<Folder>)>,
}

impl FolderMap {
    pub fn get(&self, type_key: &str) -> Option<&Vec<Folder>> {
        self.entries.iter().find(|(k, _)| k == type_key).map(|(_, v)| v)
    }
    pub fn get_mut(&mut self, type_key: &str) -> Option<&mut Vec<Folder>> {
        self.entries.iter_mut().find(|(k, _)| k == type_key).map(|(_, v)| v)
    }
    /// 等价 JS `map[typeKey] = map[typeKey] || []`。
    pub fn list_mut(&mut self, type_key: &str) -> &mut Vec<Folder> {
        if let Some(pos) = self.entries.iter().position(|(k, _)| k == type_key) {
            return &mut self.entries[pos].1;
        }
        self.entries.push((type_key.to_string(), Vec::new()));
        &mut self.entries.last_mut().expect("just pushed").1
    }
    pub fn remove_type_if_empty(&mut self, type_key: &str) {
        if let Some(pos) = self.entries.iter().position(|(k, _)| k == type_key) {
            if self.entries[pos].1.is_empty() {
                self.entries.remove(pos);
            }
        }
    }
    pub fn is_empty(&self) -> bool {
        self.entries.iter().all(|(_, v)| v.is_empty())
    }
    pub fn to_json(&self) -> String {
        let mut s = String::from("{");
        let mut first_t = true;
        for (tk, list) in &self.entries {
            if list.is_empty() {
                continue;
            }
            if !first_t {
                s.push(',');
            }
            first_t = false;
            s.push_str(&json_quote(tk));
            s.push_str(":[");
            for (fi, f) in list.iter().enumerate() {
                if fi > 0 {
                    s.push(',');
                }
                s.push_str("{\"id\":");
                s.push_str(&json_quote(&f.id));
                s.push_str(",\"name\":");
                s.push_str(&json_quote(&f.name));
                s.push_str(",\"items\":[");
                for (ii, it) in f.items.iter().enumerate() {
                    if ii > 0 {
                        s.push(',');
                    }
                    s.push_str(&json_quote(it));
                }
                s.push_str("]}");
            }
            s.push(']');
        }
        s.push('}');
        s
    }
}

/// 顶层 JSON 值扫描（字符串/数组/对象/标量），保留对象键顺序。
fn skip_ws(b: &[u8], i: &mut usize) {
    while *i < b.len() && matches!(b[*i], b' ' | b'\t' | b'\r' | b'\n') {
        *i += 1;
    }
}

fn scan_json_value(s: &str, b: &[u8], i: &mut usize) -> Option<serde_json::Value> {
    skip_ws(b, i);
    if *i >= b.len() {
        return None;
    }
    let start = *i;
    match b[*i] {
        b'[' | b'{' => {
            let mut depth = 0i32;
            let mut in_str = false;
            while *i < b.len() {
                let ch = b[*i];
                if in_str {
                    if ch == b'\\' {
                        *i += 2;
                        continue;
                    }
                    if ch == b'"' {
                        in_str = false;
                    }
                    *i += 1;
                } else {
                    match ch {
                        b'"' => {
                            in_str = true;
                            *i += 1;
                        }
                        b'[' | b'{' => {
                            depth += 1;
                            *i += 1;
                        }
                        b']' | b'}' => {
                            depth -= 1;
                            *i += 1;
                            if depth == 0 {
                                let sub = &s[start..*i];
                                return serde_json::from_str::<serde_json::Value>(sub).ok();
                            }
                        }
                        _ => *i += 1,
                    }
                }
            }
            None
        }
        b'"' => {
            *i += 1;
            while *i < b.len() {
                match b[*i] {
                    b'\\' => *i += 2,
                    b'"' => {
                        *i += 1;
                        let sub = &s[start..*i];
                        return serde_json::from_str::<serde_json::Value>(sub).ok();
                    }
                    _ => *i += 1,
                }
            }
            None
        }
        _ => {
            while *i < b.len() && !matches!(b[*i], b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n') {
                *i += 1;
            }
            let sub = &s[start..*i];
            serde_json::from_str::<serde_json::Value>(sub).ok()
        }
    }
}

/// 解析顶层对象并保留键顺序（返回 `(key, value)` 列表）；非法 JSON 返回 None。
fn parse_map_json(s: &str) -> Option<Vec<(String, serde_json::Value)>> {
    let b = s.as_bytes();
    let mut i = 0usize;
    skip_ws(b, &mut i);
    if b.get(i) != Some(&b'{') {
        return None;
    }
    i += 1;
    let mut out: Vec<(String, serde_json::Value)> = Vec::new();
    loop {
        skip_ws(b, &mut i);
        match b.get(i) {
            Some(b'}') => {
                i += 1;
                break;
            }
            Some(b',') => {
                i += 1;
                continue;
            }
            Some(b'"') => {}
            _ => return None,
        }
        let kstart = i;
        i += 1;
        let mut closed = false;
        while i < b.len() {
            match b[i] {
                b'\\' => i += 2,
                b'"' => {
                    i += 1;
                    closed = true;
                    break;
                }
                _ => i += 1,
            }
        }
        if !closed {
            return None;
        }
        let key: String = serde_json::from_str(&s[kstart..i]).ok()?;
        skip_ws(b, &mut i);
        if b.get(i) != Some(&b':') {
            return None;
        }
        i += 1;
        let val = scan_json_value(s, b, &mut i)?;
        // JS 对象重复键：覆盖值、保留首次插入位置。
        if let Some(pos) = out.iter().position(|(k, _)| k == &key) {
            out[pos].1 = val;
        } else {
            out.push((key, val));
        }
    }
    skip_ws(b, &mut i);
    if i != b.len() {
        return None;
    }
    Some(out)
}

fn sanitize_map(raw: &[(String, serde_json::Value)]) -> FolderMap {
    let mut map = FolderMap::default();
    for (type_key, value) in raw {
        let Some(list) = value.as_array() else { continue };
        let mut used_ids: HashSet<String> = HashSet::new();
        let mut used_names: HashSet<String> = HashSet::new();
        let mut seen_items: HashSet<String> = HashSet::new();
        let mut cleaned: Vec<Folder> = Vec::new();
        for item in list {
            let Some(obj) = item.as_object() else { continue };
            let name = obj.get("name").map(json_scalar_string).unwrap_or_default().trim().to_string();
            if name.is_empty() || used_names.contains(&name) {
                continue;
            }
            let mut id = obj.get("id").map(json_scalar_string).unwrap_or_default().trim().to_string();
            if id.is_empty() {
                id = new_folder_id();
            }
            while used_ids.contains(&id) {
                id = new_folder_id();
            }
            let mut items: Vec<String> = Vec::new();
            if let Some(arr) = obj.get("items").and_then(|v| v.as_array()) {
                for m in arr {
                    let nm = json_scalar_string(m).trim().to_string();
                    if nm.is_empty() || seen_items.contains(&nm) {
                        continue;
                    }
                    seen_items.insert(nm.clone());
                    items.push(nm);
                }
            }
            used_ids.insert(id.clone());
            used_names.insert(name.clone());
            cleaned.push(Folder { id, name, items });
        }
        if !cleaned.is_empty() {
            map.entries.push((type_key.clone(), cleaned));
        }
    }
    map
}

/// 读取 `doc.media` 中的 `# mw-folders:` 注释行（无该行视为无文件夹）。
pub fn read_folders(media_text: &str) -> FolderMap {
    let text = media_text.replace('\r', "");
    for line in text.split('\n') {
        if let Some(payload) = folder_line_payload(line) {
            return match parse_map_json(payload) {
                Some(raw) => sanitize_map(&raw),
                None => FolderMap::default(),
            };
        }
    }
    FolderMap::default()
}

/// 写回：移除全部 `# mw-folders:` 行、补齐到末尾（去掉尾部空行），有分组才追加新行。
pub fn write_folders(media_text: &str, map: &FolderMap) -> String {
    let has_any = !map.is_empty();
    let mut kept: Vec<String> = media_text
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .filter(|line| folder_line_payload(line).is_none())
        .collect();
    while kept.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
        kept.pop();
    }
    if has_any {
        kept.push(format!("{} {}", LINE_PREFIX, map.to_json()));
    }
    kept.join("\n")
}

/// 文件夹名基础前缀：`.` 优先，其次 `_` / `-` / `－` 回退（对齐 `folderBaseName`）。
pub fn folder_base_name(name: &str) -> String {
    let raw = name.trim();
    if raw.is_empty() {
        return "新建文件夹".to_string();
    }
    if let Some(dot_idx) = raw.find('.') {
        if dot_idx > 0 {
            let prefix = raw[..dot_idx].trim();
            if !prefix.is_empty() {
                return prefix.to_string();
            }
        }
    }
    for (idx, ch) in raw.char_indices() {
        if matches!(ch, '_' | '-' | '－') {
            if idx > 0 {
                let head = raw[..idx].trim();
                if !head.is_empty() {
                    return head.to_string();
                }
            }
            break;
        }
    }
    raw.to_string()
}

pub fn normalize_folder_name(raw: &str) -> String {
    let mut out = String::new();
    let mut last_was_nl = false;
    for ch in raw.trim().chars() {
        if matches!(ch, '\r' | '\n') {
            if !last_was_nl {
                out.push(' ');
                last_was_nl = true;
            }
        } else {
            last_was_nl = false;
            out.push(ch);
        }
    }
    out
}

pub fn alive_from_media_text(media_text: &str) -> HashSet<String> {
    model::parse_media(media_text).into_iter().map(|m| m.name).collect()
}

pub fn folder_alive_set(media: &[MediaItem]) -> HashSet<String> {
    media.iter().map(|m| m.name.clone()).collect()
}

pub fn folders_of(map: &FolderMap, type_key: &str, alive: &HashSet<String>) -> Vec<Folder> {
    map.get(type_key)
        .map(|list| {
            list.iter()
                .map(|f| Folder {
                    id: f.id.clone(),
                    name: f.name.clone(),
                    items: f.items.iter().filter(|nm| alive.contains(*nm)).cloned().collect(),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn folder_of(map: &FolderMap, type_key: &str, media_name: &str, alive: &HashSet<String>) -> Option<Folder> {
    if type_key.is_empty() || media_name.is_empty() {
        return None;
    }
    folders_of(map, type_key, alive)
        .into_iter()
        .find(|f| f.items.iter().any(|nm| nm == media_name))
}

/// 把 items 移入指定文件夹（先从所有文件夹移除，再压入目标末尾）。
pub fn place_items_in_folder(map: &mut FolderMap, type_key: &str, folder_id: &str, names: &[String]) -> usize {
    let mut clean: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for n in names {
        let nm = n.trim().to_string();
        if nm.is_empty() || !seen.insert(nm.clone()) {
            continue;
        }
        clean.push(nm);
    }
    if clean.is_empty() {
        return 0;
    }
    let move_set: HashSet<String> = clean.iter().cloned().collect();
    let list = map.list_mut(type_key);
    for f in list.iter_mut() {
        f.items.retain(|nm| !move_set.contains(nm));
    }
    let Some(target) = list.iter_mut().find(|f| f.id == folder_id) else {
        return 0;
    };
    for nm in &clean {
        if !target.items.contains(nm) {
            target.items.push(nm.clone());
        }
    }
    clean.len()
}

// ---------------------------- 文档级操作（纯函数） ----------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum CreateFolderErr {
    EmptyName,
    Duplicate(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum RenameFolderResult {
    Ok(String),
    Unchanged,
    Empty,
    Duplicate(String),
    Missing,
}

/// 新建文件夹（可同时放入初始 items）。返回 `(新 media 文本, 新文件夹, 放入数量)`。
pub fn create_folder(media_text: &str, type_key: &str, raw_name: &str, initial_items: &[String]) -> Result<(String, Folder, usize), CreateFolderErr> {
    let name = normalize_folder_name(raw_name);
    if name.is_empty() {
        return Err(CreateFolderErr::EmptyName);
    }
    let mut map = read_folders(media_text);
    let list = map.list_mut(type_key);
    if list.iter().any(|f| f.name == name) {
        return Err(CreateFolderErr::Duplicate(name));
    }
    let created = Folder { id: new_folder_id(), name: name.clone(), items: Vec::new() };
    list.push(created.clone());
    let count = if initial_items.is_empty() { 0 } else { place_items_in_folder(&mut map, type_key, &created.id, initial_items) };
    Ok((write_folders(media_text, &map), created, count))
}

/// 同名分组：按 `primary` 推断前缀；同名文件夹已存在则直接移入（不重复建夹）。
/// 返回 `(新 media 文本, 文件夹名, 移入数量, 是否沿用已有文件夹)`。
pub fn group_into_named_folder(media_text: &str, type_key: &str, names: &[String], primary: &str, alive: &HashSet<String>) -> Option<(String, String, usize, bool)> {
    let mut targets: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for n in names {
        if alive.contains(n) && seen.insert(n.clone()) {
            targets.push(n.clone());
        }
    }
    if targets.is_empty() {
        return None;
    }
    let base = folder_base_name(if primary.is_empty() { &targets[0] } else { primary });
    let mut map = read_folders(media_text);
    let list = map.list_mut(type_key);
    let existing_idx = list.iter().position(|f| f.name == base);
    let existed = existing_idx.is_some();
    let target_id = match existing_idx {
        Some(i) => list[i].id.clone(),
        None => {
            let created = Folder { id: new_folder_id(), name: base.clone(), items: Vec::new() };
            let id = created.id.clone();
            list.push(created);
            id
        }
    };
    let moved = place_items_in_folder(&mut map, type_key, &target_id, &targets);
    if moved == 0 {
        return None;
    }
    Some((write_folders(media_text, &map), base, moved, existed))
}

/// 移动到指定 id 的文件夹。返回 `(新 media 文本, 目标文件夹名, 移入数量)`。
pub fn move_to_folder(media_text: &str, type_key: &str, names: &[String], folder_id: &str) -> Option<(String, String, usize)> {
    let mut map = read_folders(media_text);
    let target_name = map.get(type_key)?.iter().find(|f| f.id == folder_id)?.name.clone();
    let moved = place_items_in_folder(&mut map, type_key, folder_id, names);
    if moved == 0 {
        return None;
    }
    Some((write_folders(media_text, &map), target_name, moved))
}

/// 从所有文件夹中移出这些成员。返回 `(新 media 文本, 移出数量)`。
pub fn remove_from_folder(media_text: &str, type_key: &str, names: &[String]) -> Option<(String, usize)> {
    let move_set: HashSet<String> = names.iter().map(|n| n.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if move_set.is_empty() {
        return None;
    }
    let mut map = read_folders(media_text);
    let list = map.get_mut(type_key)?;
    let mut changed = 0usize;
    for f in list.iter_mut() {
        let before = f.items.len();
        f.items.retain(|nm| !move_set.contains(nm));
        changed += before - f.items.len();
    }
    if changed == 0 {
        return None;
    }
    Some((write_folders(media_text, &map), changed))
}

pub fn rename_folder(media_text: &str, type_key: &str, folder_id: &str, next_raw: &str) -> RenameFolderResult {
    let next = normalize_folder_name(next_raw);
    if next.is_empty() {
        return RenameFolderResult::Empty;
    }
    let mut map = read_folders(media_text);
    let Some(list) = map.get_mut(type_key) else { return RenameFolderResult::Missing };
    let Some(idx) = list.iter().position(|f| f.id == folder_id) else {
        return RenameFolderResult::Missing;
    };
    if list[idx].name == next {
        return RenameFolderResult::Unchanged;
    }
    if list.iter().any(|f| f.id != folder_id && f.name == next) {
        return RenameFolderResult::Duplicate(next);
    }
    list[idx].name = next;
    RenameFolderResult::Ok(write_folders(media_text, &map))
}

/// 解散文件夹（只删分组，保留所有立绘定义）。返回 `(新 media 文本, 文件夹名, 成员数)`。
pub fn dissolve_folder(media_text: &str, type_key: &str, folder_id: &str, alive: &HashSet<String>) -> Option<(String, String, usize)> {
    let map0 = read_folders(media_text);
    let cur = folders_of(&map0, type_key, alive).into_iter().find(|f| f.id == folder_id)?;
    let count = cur.items.len();
    let mut map = map0;
    if let Some(list) = map.get_mut(type_key) {
        list.retain(|f| f.id != folder_id);
    }
    map.remove_type_if_empty(type_key);
    Some((write_folders(media_text, &map), cur.name, count))
}

/// 删除文件夹及其中的素材定义（绝不删除磁盘原文件）。
/// 返回 `(新 media 文本, 文件夹名, 移除的成员数)`。
pub fn delete_folder(media_text: &str, type_key: &str, folder_id: &str, alive: &HashSet<String>) -> Option<(String, String, usize)> {
    let map0 = read_folders(media_text);
    let cur = folders_of(&map0, type_key, alive).into_iter().find(|f| f.id == folder_id)?;
    let items = cur.items.clone();
    let remove_set: HashSet<String> = items.iter().cloned().collect();
    let mut filtered = media_text.to_string();
    if !remove_set.is_empty() {
        let lines: Vec<&str> = filtered.split('\n').collect();
        let kept: Vec<&str> = lines
            .into_iter()
            .filter(|line| match media_line_name(line) {
                Some(nm) => !remove_set.contains(nm),
                None => true,
            })
            .collect();
        filtered = kept.join("\n");
    }
    let mut map = read_folders(&filtered);
    if let Some(list) = map.get_mut(type_key) {
        list.retain(|f| f.id != folder_id);
    }
    map.remove_type_if_empty(type_key);
    Some((write_folders(&filtered, &map), cur.name, items.len()))
}

/// 删除素材定义（只移除 media 行）。返回 `(新 media 文本, 移除数量)`。
pub fn delete_media_defs(media_text: &str, names: &[String]) -> Option<(String, usize)> {
    let remove_set: HashSet<&str> = names.iter().map(|s| s.as_str()).collect();
    if remove_set.is_empty() {
        return None;
    }
    let mut removed = 0usize;
    let mut kept: Vec<&str> = Vec::new();
    for line in media_text.split('\n') {
        match media_line_name(line) {
            Some(nm) if remove_set.contains(nm) => removed += 1,
            _ => kept.push(line),
        }
    }
    if removed == 0 {
        return None;
    }
    Some((kept.join("\n"), removed))
}

/// 成员改名同步（遍历所有类型的文件夹，把 old 换成 new）。
pub fn rename_member(media_text: &str, old_name: &str, new_name: &str) -> Option<String> {
    if old_name.is_empty() || new_name.is_empty() || old_name == new_name {
        return None;
    }
    let mut map = read_folders(media_text);
    let mut changed = false;
    for (_, list) in map.entries.iter_mut() {
        for f in list.iter_mut() {
            for nm in f.items.iter_mut() {
                if nm == old_name {
                    *nm = new_name.to_string();
                    changed = true;
                }
            }
        }
    }
    if !changed {
        return None;
    }
    Some(write_folders(media_text, &map))
}

/// 重排当前分类命中素材的槽位（其他分类、注释、空行原位保留），对齐 `reorderDocMedia`。
pub fn reorder_doc_media(media_text: &str, ordered_names: &[String]) -> Option<String> {
    let chosen: HashSet<&str> = ordered_names.iter().map(|s| s.as_str()).collect();
    if chosen.len() != ordered_names.len() || chosen.is_empty() {
        return None;
    }
    let lines: Vec<&str> = media_text.split('\n').collect();
    let mut slots: Vec<usize> = Vec::new();
    let mut row_by_name: HashMap<String, &str> = HashMap::new();
    for (i, line) in lines.iter().enumerate() {
        if let Some(nm) = media_line_name(line) {
            if chosen.contains(nm) {
                slots.push(i);
                row_by_name.insert(nm.to_string(), *line);
            }
        }
    }
    if slots.len() != chosen.len() || row_by_name.len() != chosen.len() {
        return None;
    }
    let mut out: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
    for (slot, name) in slots.iter().zip(ordered_names.iter()) {
        let line = row_by_name.get(name)?;
        out[*slot] = (*line).to_string();
    }
    let next = out.join("\n");
    if next == media_text {
        None
    } else {
        Some(next)
    }
}

// ============================ 角色表（TSV）与立绘选择数据 ============================

fn char_lines(tsv: &str) -> Vec<String> {
    tsv.replace('\r', "").split('\n').filter(|l| !l.is_empty()).map(|s| s.to_string()).collect()
}

/// 取某角色某差分的 Animation 列（空/缺失 → "NA"）。
pub fn char_anim_value(tsv: &str, cname: &str, diff: &str) -> String {
    let lines = char_lines(tsv);
    if lines.len() < 2 {
        return "NA".to_string();
    }
    let head: Vec<String> = lines[0].split('\t').map(|h| h.trim().to_string()).collect();
    let ni = head.iter().position(|h| h == "Name");
    let si = head.iter().position(|h| h == "Subtype");
    let ai = head.iter().position(|h| h == "Animation");
    let (Some(ni), Some(si), Some(ai)) = (ni, si, ai) else { return "NA".to_string() };
    let want_sub = if diff.is_empty() { "default" } else { diff };
    for line in lines.iter().skip(1) {
        let cols: Vec<&str> = line.split('\t').collect();
        let name = cols.get(ni).copied().unwrap_or("").trim();
        let sub_raw = cols.get(si).copied().unwrap_or("").trim();
        let sub = if sub_raw.is_empty() { "default" } else { sub_raw };
        if name == cname && sub == want_sub {
            let val = cols.get(ai).copied().unwrap_or("").trim();
            return if val.is_empty() { "NA".to_string() } else { val.to_string() };
        }
    }
    "NA".to_string()
}

/// 改写 chars TSV 某行某列（对齐 `chars.patchCell` 的最小实现）。
pub fn patch_char_cell(tsv: &str, cname: &str, diff: &str, key: &str, value: &str) -> Option<String> {
    let mut lines = char_lines(tsv);
    if lines.is_empty() {
        return None;
    }
    let mut head: Vec<String> = lines[0].split('\t').map(|h| h.trim().to_string()).collect();
    if head.is_empty() || head.iter().all(|h| h.is_empty()) {
        head = ["Name", "Subtype", "Animation", "Bubble", "Voice", "SpeechRate", "PitchRate"].iter().map(|s| s.to_string()).collect();
        lines[0] = head.join("\t");
    }
    let need = ["Name", "Subtype", key];
    let mut added_any = false;
    for col in need {
        if !head.iter().any(|h| h == col) {
            head.push(col.to_string());
            added_any = true;
        }
    }
    let ni = head.iter().position(|h| h == "Name")?;
    let si = head.iter().position(|h| h == "Subtype")?;
    let ki = head.iter().position(|h| h == key)?;
    let mut rows: Vec<Vec<String>> = Vec::new();
    for line in lines.iter().skip(1) {
        let mut cols: Vec<String> = line.split('\t').map(|s| s.to_string()).collect();
        while cols.len() < head.len() {
            cols.push(String::new());
        }
        rows.push(cols);
    }
    let want_sub = if diff.is_empty() { "default" } else { diff };
    let mut found = false;
    for cols in rows.iter_mut() {
        let name = cols.get(ni).map(|s| s.trim()).unwrap_or("");
        let sub_raw = cols.get(si).map(|s| s.trim()).unwrap_or("");
        let sub = if sub_raw.is_empty() { "default" } else { sub_raw };
        if name == cname && sub == want_sub {
            cols[ki] = value.to_string();
            found = true;
            break;
        }
    }
    if !found {
        return None;
    }
    let _ = added_any;
    let mut out_lines: Vec<String> = vec![head.join("\t")];
    for cols in rows {
        out_lines.push(cols.join("\t"));
    }
    Some(out_lines.join("\n"))
}

#[derive(Clone, Debug)]
pub struct AnimGroup {
    pub id: String,
    pub name: String,
    pub members: Vec<MediaItem>,
    pub is_char_match: bool,
    pub has_current: bool,
}

#[derive(Clone, Debug, Default)]
pub struct AnimGroups {
    pub groups: Vec<AnimGroup>,
    pub loose: Vec<MediaItem>,
    pub has_folders: bool,
}

/// 立绘选择分组：文件夹按成员过滤后保留非空；当前角色同名文件夹置顶、含当前立绘的次之；未分组独立。
pub fn build_anim_groups(folders: &[Folder], anim_media: &[MediaItem], char_name: &str, current_anim: &str) -> AnimGroups {
    let by_name: HashMap<&str, &MediaItem> = anim_media.iter().map(|m| (m.name.as_str(), m)).collect();
    let mut grouped: HashSet<String> = HashSet::new();
    let mut groups: Vec<AnimGroup> = Vec::new();
    for f in folders {
        let members: Vec<MediaItem> = f.items.iter().filter_map(|nm| by_name.get(nm.as_str()).map(|m| (*m).clone())).collect();
        if members.is_empty() {
            continue;
        }
        for m in &members {
            grouped.insert(m.name.clone());
        }
        let is_char_match = !char_name.is_empty() && f.name == char_name;
        let has_current = members.iter().any(|m| m.name == current_anim);
        groups.push(AnimGroup { id: f.id.clone(), name: f.name.clone(), members, is_char_match, has_current });
    }
    groups.sort_by(|a, b| {
        if a.is_char_match != b.is_char_match {
            return if a.is_char_match { Ordering::Less } else { Ordering::Greater };
        }
        if a.has_current != b.has_current {
            return if a.has_current { Ordering::Less } else { Ordering::Greater };
        }
        Ordering::Equal
    });
    let loose: Vec<MediaItem> = anim_media.iter().filter(|m| !grouped.contains(&m.name)).cloned().collect();
    let has_folders = !groups.is_empty();
    AnimGroups { groups, loose, has_folders }
}

pub fn anim_groups_from_es(es: &EchoUi, char_name: &str, current_anim: &str) -> AnimGroups {
    let map = read_folders(&es.wb_media_src);
    let alive = folder_alive_set(&es.wb_media);
    let folders = folders_of(&map, "Animation", &alive);
    let anim_media: Vec<MediaItem> = es
        .wb_media
        .iter()
        .filter(|m| m.kind == "Animation" || m.kind == "Sprite")
        .cloned()
        .collect();
    build_anim_groups(&folders, &anim_media, char_name, current_anim)
}

// ============================ 跨帧 UI 状态 ============================

#[derive(Clone, Debug, Default)]
pub struct DragState {
    pub names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    NewFolder { type_key: String },
    SmartFolders { type_key: String },
    OpenFolder { type_key: String, id: String },
    BackFolder { type_key: String },
    RenameFolder { type_key: String, id: String },
    DissolveFolder { type_key: String, id: String },
    DeleteFolder { type_key: String, id: String },
    GroupNamed { type_key: String, names: Vec<String>, primary: String },
    MoveTo { type_key: String, names: Vec<String>, folder_id: String },
    NewFolderMove { type_key: String, names: Vec<String> },
    RemoveFromFolder { type_key: String, names: Vec<String> },
    RenameCard { name: String },
    DeleteCards { type_key: String, names: Vec<String> },
    SortByName { type_key: String },
    SortByType { type_key: String },
    SortByLabel { type_key: String },
    ReloadMedia,
    NewTab,
}

#[derive(Clone, Debug, Default)]
pub struct MenuItem {
    pub label: String,
    pub icon: String,
    pub kbd: String,
    pub danger: bool,
    pub disabled: bool,
    pub checked: bool,
    pub sep: bool,
    pub children: Vec<MenuItem>,
    pub action: Option<Action>,
}

impl MenuItem {
    fn new(label: impl Into<String>, icon: &str, action: Action) -> Self {
        MenuItem { label: label.into(), icon: icon.to_string(), action: Some(action), ..Default::default() }
    }
    fn danger(label: impl Into<String>, icon: &str, action: Action) -> Self {
        MenuItem { label: label.into(), icon: icon.to_string(), danger: true, action: Some(action), ..Default::default() }
    }
    fn sep_before(mut self) -> Self {
        self.sep = true;
        self
    }
    fn with_kbd(mut self, kbd: &str) -> Self {
        self.kbd = kbd.to_string();
        self
    }
    fn group(label: impl Into<String>, children: Vec<MenuItem>) -> Self {
        MenuItem { label: label.into(), icon: "boxes".into(), children, ..Default::default() }
    }
}

#[derive(Clone, Debug)]
pub struct MenuState {
    pub key: &'static str,
    pub pos: Pos2,
    pub items: Vec<MenuItem>,
    pub sub: Option<usize>,
}

#[derive(Clone, Debug)]
pub enum PromptKind {
    NewFolder { type_key: String, initial_items: Vec<String> },
    RenameFolder { type_key: String, id: String },
}

#[derive(Clone, Debug)]
pub struct PromptState {
    pub title: String,
    pub hint: String,
    pub placeholder: String,
    pub buf: String,
    pub focus_pending: bool,
    pub kind: PromptKind,
}

#[derive(Clone, Debug)]
pub enum ConfirmKind {
    DissolveFolder { type_key: String, id: String, name: String, count: usize },
    DeleteFolder { type_key: String, id: String, name: String, count: usize, remove_items: Vec<String> },
    DeleteMedia { type_key: String, names: Vec<String> },
}

#[derive(Clone, Debug)]
pub struct ConfirmState {
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub danger: bool,
    pub kind: ConfirmKind,
}

#[derive(Clone, Debug)]
pub struct AnimDropState {
    pub anchor: Rect,
    pub char_name: String,
    pub diff: String,
    pub current: String,
    pub scroll: f32,
}

#[derive(Clone, Debug)]
pub struct PickerState {
    pub anchor: Rect,
    pub char_name: String,
    pub diff: String,
    pub current: String,
    pub query: String,
    pub expanded: HashSet<String>,
    pub loose_open: bool,
    pub scroll: f32,
    pub focus_pending: bool,
}

#[derive(Clone, Debug, Default)]
pub struct FolderUi {
    pub open: HashMap<String, String>,
    pub sel_folder: Option<String>,
    pub multi: Vec<String>,
    pub drag: Option<DragState>,
    pub menu: Option<MenuState>,
    pub prompt: Option<PromptState>,
    pub confirm: Option<ConfirmState>,
    pub picker: Option<PickerState>,
    pub anim_drop: Option<AnimDropState>,
    pub last_active: String,
    pub last_seen: f64,
}

impl FolderUi {
    fn clear_transient(&mut self) {
        self.menu = None;
        self.prompt = None;
        self.confirm = None;
        self.picker = None;
        self.anim_drop = None;
        self.drag = None;
    }
}

/// 工程切换/重新打开时重置全部会话状态。
pub fn reset_all() {
    *lock_fui() = FolderUi::default();
    *lock_track() = UndoTrack::default();
    crate::normal::smart_folders::reset();
}

// ============================ 文档事务 + 撤销/重做对齐 ============================

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DocSnap {
    pub media: String,
    pub chars: String,
    pub portraits: serde_json::Value,
}

#[derive(Clone, Debug)]
pub struct EditEntry {
    pub before: DocSnap,
    pub after: DocSnap,
}

#[derive(Debug, Default)]
pub struct UndoTrack {
    pub project: Option<String>,
    pub undo: Vec<Option<EditEntry>>,
    pub redo: Vec<Option<EditEntry>>,
    /// 上一次同步时观察到的 rgl（用于识别「撤销栈已满时外部新记录挤掉队首」）。
    pub last_rgl: String,
}

fn doc_snap(doc: &serde_json::Value) -> DocSnap {
    DocSnap {
        media: doc.get("media").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        chars: doc.get("chars").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        portraits: doc.get("portraits").cloned().unwrap_or(serde_json::Value::Null),
    }
}

fn write_snap_to_doc(st: &mut AppState, snap: &DocSnap) {
    let Some(doc) = st.doc_raw.as_mut() else { return };
    if let Some(obj) = doc.as_object_mut() {
        obj.insert("media".into(), serde_json::Value::String(snap.media.clone()));
        obj.insert("chars".into(), serde_json::Value::String(snap.chars.clone()));
        if snap.portraits.is_null() {
            obj.remove("portraits");
        } else {
            obj.insert("portraits".into(), snap.portraits.clone());
        }
    }
}

fn sync_es_caches(st: &AppState, es: &mut EchoUi) {
    let doc = st.doc_raw.clone().unwrap_or(serde_json::Value::Null);
    let media_src = doc["media"].as_str().unwrap_or("").to_string();
    if es.wb_media_src != media_src {
        es.wb_media_src = media_src.clone();
        es.wb_media = model::parse_media(&media_src);
    }
    let chars_src = doc["chars"].as_str().unwrap_or("").to_string();
    if es.wb_chars_src != chars_src {
        es.wb_chars_src = chars_src.clone();
        es.wb_chars = model::parse_chars(&chars_src);
    }
}

/// 与原生 `History`（`st.undo()/redo()`）并行对齐的撤销栈同步：
/// 外部产生的历史条目（剧本编辑等）用 None 占位；本模块的编辑携带 before/after 文档快照，
/// 在检测到撤销/重做时还原 `media` / `chars` / `portraits`。
fn sync_track_locked(st: &mut AppState, tr: &mut UndoTrack) -> bool {
    let mut applied = false;
    if tr.project != st.project_name {
        tr.project = st.project_name.clone();
        tr.undo.clear();
        tr.redo.clear();
        tr.last_rgl = st.rgl.clone();
        return false;
    }
    // 撤销栈已满（60）时外部新记录不会改变栈长度，但会挤掉队首：用 rgl 变化识别并同步移位。
    {
        let ul = st.history.undo_len();
        let rl = st.history.redo_len();
        if ul == mw_ui_core::state::UNDO_LIMIT
            && tr.undo.len() == ul
            && tr.redo.len() == rl
            && tr.redo.is_empty()
            && tr.last_rgl != st.rgl
        {
            tr.undo.remove(0);
            tr.undo.push(None);
        }
    }
    let mut guard_iter = 0;
    loop {
        guard_iter += 1;
        if guard_iter > 1000 {
            break;
        }
        let ul = st.history.undo_len();
        let rl = st.history.redo_len();
        if tr.undo.len() == ul && tr.redo.len() == rl {
            break;
        }
        if ul == 0 && rl == 0 {
            tr.undo.clear();
            tr.redo.clear();
            break;
        }
        if tr.undo.len() < ul {
            // 新历史条目产生（History::record 会清空重做栈）。
            if tr.redo_len_mismatch(rl) {
                tr.redo.clear();
            }
            if tr.undo.len() >= mw_ui_core::state::UNDO_LIMIT {
                tr.undo.remove(0);
            }
            tr.undo.push(None);
            continue;
        }
        if tr.undo.len() > ul {
            // 撤销：从撤销栈顶弹出并压入重做栈；若为本模块条目则还原 before。
            if let Some(entry) = tr.undo.pop() {
                let snap = entry.as_ref().map(|e| e.before.clone());
                tr.redo.push(entry);
                if let Some(snap) = snap {
                    write_snap_to_doc(st, &snap);
                    applied = true;
                }
            }
            continue;
        }
        if tr.redo.len() > rl {
            // 重做：从重做栈顶弹出并压回撤销栈；若为本模块条目则还原 after。
            if let Some(entry) = tr.redo.pop() {
                let snap = entry.as_ref().map(|e| e.after.clone());
                tr.undo.push(entry);
                if let Some(snap) = snap {
                    write_snap_to_doc(st, &snap);
                    applied = true;
                }
            }
            continue;
        }
        if tr.redo.len() < rl {
            tr.redo.push(None);
            continue;
        }
        break;
    }
    if applied {
        st.mark_dirty();
        st.compile_now();
    }
    tr.last_rgl = st.rgl.clone();
    applied
}

impl UndoTrack {
    fn redo_len_mismatch(&self, rl: usize) -> bool {
        self.redo.len() > rl
    }
}

/// 在普通工作台每帧绘制前调用：把原生撤销/重做对文档的影响同步到 `doc.media/chars/portraits`。
pub fn sync_history(st: &mut AppState) {
    let mut tr = lock_track();
    let _ = sync_track_locked(st, &mut tr);
}

/// 普通工作台同步解析缓存后调用：清理已失效的选中项。
pub fn post_sync(es: &mut EchoUi) {
    if super::active_editor(&es.wb_active).is_some() && !es.wb_sel.is_empty() && !es.wb_media.iter().any(|m| m.name == es.wb_sel) {
        es.wb_sel.clear();
        es.wb_renaming = false;
        es.wb_pick_pos = false;
    }
    if super::active_editor(&es.wb_active).is_some() {
        let mut fui = lock_fui();
        fui.multi.retain(|n| es.wb_media.iter().any(|m| &m.name == n));
    }
}

/// 统一文档写回：压入原生 History（可 Ctrl+Z 撤销）→ 更新 doc → 标脏 → 立即编译 → 刷新解析缓存。
/// 返回是否真的发生了变更。
pub fn apply_doc_edit(
    st: &mut AppState,
    es: &mut EchoUi,
    new_media: Option<&str>,
    new_chars: Option<&str>,
    new_portraits: Option<&serde_json::Value>,
    label: &str,
) -> bool {
    if st.doc_raw.is_none() {
        return false;
    }
    let mut tr = lock_track();
    let _ = sync_track_locked(st, &mut tr);
    let before = doc_snap(st.doc_raw.as_ref().unwrap());
    let after = DocSnap {
        media: new_media.map(|s| s.to_string()).unwrap_or_else(|| before.media.clone()),
        chars: new_chars.map(|s| s.to_string()).unwrap_or_else(|| before.chars.clone()),
        portraits: new_portraits.cloned().unwrap_or_else(|| before.portraits.clone()),
    };
    if after == before {
        return false;
    }
    let rgl_before = st.rgl.clone();
    st.history.record(&rgl_before, label);
    if tr.undo.len() >= mw_ui_core::state::UNDO_LIMIT {
        tr.undo.remove(0);
    }
    tr.undo.push(Some(EditEntry { before, after: after.clone() }));
    tr.redo.clear();
    if let Some(doc) = st.doc_raw.as_mut() {
        if let Some(obj) = doc.as_object_mut() {
            if new_media.is_some() {
                obj.insert("media".into(), serde_json::Value::String(after.media.clone()));
            }
            if new_chars.is_some() {
                obj.insert("chars".into(), serde_json::Value::String(after.chars.clone()));
            }
            if let Some(p) = new_portraits {
                if p.is_null() {
                    obj.remove("portraits");
                } else {
                    obj.insert("portraits".into(), p.clone());
                }
            }
        }
    }
    drop(tr);
    sync_es_caches(st, es);
    st.mark_dirty();
    st.compile_now();
    true
}

pub fn on_media_renamed(old_name: &str, new_name: &str) {
    let mut fui = lock_fui();
    for n in fui.multi.iter_mut() {
        if n == old_name {
            *n = new_name.to_string();
        }
    }
}

/// 智能整理应用后清理选中态（对齐 applyPlan：`S.selFolder = null; S.sel = null; S.multi = []`）。
pub fn after_smart_apply(es: &mut EchoUi) {
    es.wb_sel.clear();
    es.wb_renaming = false;
    es.wb_pick_pos = false;
    es.wb_color_open = false;
    let mut fui = lock_fui();
    fui.sel_folder = None;
    fui.multi.clear();
}

fn current_media(st: &AppState) -> String {
    st.doc_raw.as_ref().and_then(|d| d.get("media")).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

// ============================ 视图数据 ============================

#[derive(Clone, Debug, Default)]
pub struct MediaView {
    pub folder: Option<Folder>,
    pub folders: Vec<Folder>,
    pub items: Vec<MediaItem>,
    pub searching: bool,
    pub owner: HashMap<String, String>,
}

/// 对齐 `Folders.viewEntries`：搜索/筛选时穿透全部文件夹；进入文件夹时只显示成员；根层显示文件夹 + 未分组素材。
pub fn build_view(media_src: &str, all_media: &[MediaItem], fui: &mut FolderUi, type_key: &str, list: Vec<MediaItem>, searching: bool) -> MediaView {
    let map = read_folders(media_src);
    let alive = folder_alive_set(all_media);
    let all_folders = folders_of(&map, type_key, &alive);
    let mut owner: HashMap<String, String> = HashMap::new();
    for f in &all_folders {
        for nm in &f.items {
            owner.insert(nm.clone(), f.name.clone());
        }
    }
    if searching {
        return MediaView { folder: None, folders: Vec::new(), items: list, searching: true, owner };
    }
    if let Some(sid) = fui.sel_folder.clone() {
        if !all_folders.iter().any(|f| f.id == sid) {
            fui.sel_folder = None;
        }
    }
    let open_id = fui.open.get(type_key).cloned().filter(|s| !s.is_empty());
    let cur = open_id.and_then(|id| {
        match all_folders.iter().find(|f| f.id == id).cloned() {
            Some(f) => Some(f),
            None => {
                fui.open.remove(type_key);
                None
            }
        }
    });
    if let Some(cur) = cur {
        let set: HashSet<&str> = cur.items.iter().map(|s| s.as_str()).collect();
        let items = list.into_iter().filter(|m| set.contains(m.name.as_str())).collect();
        return MediaView { folder: Some(cur), folders: Vec::new(), items, searching: false, owner };
    }
    let items = list.into_iter().filter(|m| !owner.contains_key(&m.name)).collect();
    MediaView { folder: None, folders: all_folders, items, searching: false, owner }
}

// ============================ 绘制辅助（媒体页） ============================

pub fn accent_soft(pal: &Pal) -> Color32 {
    if pal.dark {
        c(0x3a2c47)
    } else {
        c(0xe2f2f8)
    }
}

pub fn accent_line(pal: &Pal) -> Color32 {
    if pal.dark {
        c(0x6a4c7f)
    } else {
        c(0x8bb8e7)
    }
}

fn sunken_bg(pal: &Pal) -> Color32 {
    if pal.dark {
        c(0x2b2a2d)
    } else {
        c(0xf3f5f7)
    }
}

/// 立绘/素材缩略图纹理：优先本地 assets 立绘，再走通用图片拉取（与卡片同一套兜底）。
pub fn texture_for_key(ctx: &egui::Context, st: &AppState, es: &mut EchoUi, key: &str) -> Option<egui::TextureHandle> {
    if key.is_empty() {
        return None;
    }
    let pathish = key.ends_with(".png") && (key.contains('/') || key.contains('\\') || key.contains(':'));
    if !pathish {
        if let Some(t) = es.assets.portrait(ctx, key) {
            return Some(t.clone());
        }
    }
    super::normal_edit::media_image_texture(ctx, &st.backend.base_url(), key)
}

fn draw_contain_tex(ui: &Ui, clip: Rect, rect: Rect, tex: &egui::TextureHandle) {
    let size = tex.size_vec2();
    if size.x <= 0.0 || size.y <= 0.0 {
        return;
    }
    let avail = rect.size();
    let sc = (avail.x / size.x).min(avail.y / size.y);
    let dr = Rect::from_center_size(rect.center(), size * sc);
    let p = ui.painter().with_clip_rect(clip);
    p.image(tex.id(), dr, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
}

/// 通用媒体缩略图（文件夹拼贴 / 选立绘弹窗共用）。
pub fn draw_media_thumb(ui: &Ui, st: &AppState, es: &mut EchoUi, clip: Rect, rect: Rect, m: &MediaItem, bg: Color32) {
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(rect, 0.0, bg);
    }
    let ctx = ui.ctx().clone();
    match m.kind.as_str() {
        "Animation" | "Sprite" | "GroupedAnimation" | "BuiltInAnimation" => {
            let key = super::normal_edit::resolve_card_portrait_key(st, es, m);
            if let Some(tex) = texture_for_key(&ctx, st, es, &key) {
                draw_contain_tex(ui, clip, rect, &tex);
                return;
            }
            let p = ui.painter().with_clip_rect(clip);
            let sz = (rect.width().min(rect.height()) * 0.42).max(12.0);
            crate::svgicon::draw(&p, Rect::from_center_size(rect.center(), Vec2::splat(sz)), "user", c(0x919191), 1.85);
        }
        "Background" => {
            let fp = m.arg("filepath").or_else(|| m.arg("image")).unwrap_or("").trim().trim_matches(['\'', '"']).to_string();
            let key = if fp.is_empty() { m.name.clone() } else { fp };
            if let Some(tex) = super::normal_edit::media_image_texture(&ctx, &st.backend.base_url(), &key) {
                draw_contain_tex(ui, clip, rect, &tex);
                return;
            }
            let p = ui.painter().with_clip_rect(clip);
            crate::svgicon::draw(&p, Rect::from_center_size(rect.center(), Vec2::splat(26.0)), "image", c(0x919191), 1.85);
        }
        _ => {
            let fp = m.arg("filepath").or_else(|| m.arg("image")).unwrap_or("").trim().trim_matches(['\'', '"']).to_string();
            if !fp.is_empty() {
                if let Some(tex) = super::normal_edit::media_image_texture(&ctx, &st.backend.base_url(), &fp) {
                    draw_contain_tex(ui, clip, rect, &tex);
                    return;
                }
            }
            let icon = match m.kind.as_str() {
                "Audio" | "BGM" => "volume",
                "Text" | "RichText" | "StrokeText" | "HPLabel" => "text",
                "Bubble" | "Balloon" | "DynamicBubble" | "ChatWindow" => "bubble",
                "Video" => "film",
                _ => "layers",
            };
            let p = ui.painter().with_clip_rect(clip);
            crate::svgicon::draw(&p, Rect::from_center_size(rect.center(), Vec2::splat(24.0)), icon, c(0x919191), 1.85);
        }
    }
}

/// 搜索穿透时卡片左下角的「所在文件夹」角标（`.en-card-folder`）。
pub fn draw_card_folder_badge(ui: &Ui, pal: &Pal, clip: Rect, body: Rect, name: &str) {
    let clip2 = clip.intersect(body);
    if clip2.width() <= 4.0 || clip2.height() <= 4.0 {
        return;
    }
    let max_w = (body.width() - 8.0).max(24.0);
    let w = (tw(ui, name, FS1) + 13.0 + 4.0 + 12.0).min(max_w);
    let r = Rect::from_min_size(Pos2::new(body.left() + 4.0, body.bottom() - 4.0 - 18.0), Vec2::new(w, 18.0));
    let p = ui.painter().with_clip_rect(clip2);
    p.rect_filled(r, 2.0, pal.surface);
    p.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, pal.border));
    crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(r.left() + 9.0, r.center().y), Vec2::splat(11.0)), "folder", pal.accent_ink, 1.85);
    widgets::draw_text_fit(ui, clip2, Rect::from_min_max(Pos2::new(r.left() + 16.0, r.top()), Pos2::new(r.right() - 4.0, r.bottom())), name, FS1, pal.fg2, Align2::LEFT_CENTER);
}

fn mini_btn(ui: &mut Ui, pal: &Pal, id: impl std::hash::Hash, r: Rect, label: &str, danger: bool, enabled: bool) -> bool {
    let resp = ui.interact(r, ui.id().with(id), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && resp.hovered();
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    let (bg, edge, fg) = if !enabled {
        (Color32::TRANSPARENT, pal.border, pal.muted)
    } else if danger {
        let fg = if pal.dark { c(0xf08a82) } else { Color32::from_rgb(0xb4, 0x23, 0x18) };
        let edge = if pal.dark { c(0x6f3b3b) } else { Color32::from_rgb(0xe0, 0xa8, 0xa2) };
        let bg = if hovered {
            if pal.dark { Color32::from_rgb(0x4a, 0x2a, 0x2a) } else { Color32::from_rgb(0xfd, 0xe8, 0xe6) }
        } else {
            pal.surface
        };
        (bg, edge, fg)
    } else {
        (if hovered { accent_soft(pal) } else { pal.surface }, if hovered { pal.accent } else { pal.border }, pal.fg2)
    };
    p.rect_filled(r, 2.0, bg);
    p.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, edge));
    widgets::draw_text(ui, clip, r, label, FS1, fg, Align2::CENTER_CENTER);
    resp.clicked() && enabled
}

pub fn open_folder_in(fui: &mut FolderUi, es: &mut EchoUi, type_key: &str, id: &str) {
    fui.open.insert(type_key.to_string(), id.to_string());
    fui.sel_folder = None;
    fui.multi.clear();
    es.wb_sel.clear();
    es.wb_renaming = false;
    es.wb_pick_pos = false;
    es.wb_color_open = false;
}

pub fn close_folder_in(fui: &mut FolderUi, es: &mut EchoUi, type_key: &str) {
    fui.open.remove(type_key);
    fui.sel_folder = None;
    fui.multi.clear();
    es.wb_sel.clear();
    es.wb_renaming = false;
    es.wb_pick_pos = false;
    es.wb_color_open = false;
}

/// 文件夹卡片：28px 文件夹头（图标 + 名称 + N 项）+ 2×2 拼贴体 / 空态。
#[allow(clippy::too_many_arguments)]
pub fn draw_folder_card(
    ui: &mut Ui,
    st: &AppState,
    es: &mut EchoUi,
    pal: &Pal,
    clip: Rect,
    r: Rect,
    type_key: &str,
    folder: &Folder,
    fui: &mut FolderUi,
    drop_over: bool,
) {
    let sel = fui.sel_folder.as_deref() == Some(folder.id.as_str());
    let resp = ui.interact(r, ui.id().with(("wb-folder-card", type_key, folder.id.as_str())), Sense::click());
    let hovered = resp.hovered();
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(r, 0.0, if drop_over { accent_soft(pal) } else { pal.surface });
        p.rect_stroke(
            r.shrink(0.5),
            0.0,
            Stroke::new(if drop_over { 2.0 } else { 1.0 }, if sel || hovered || drop_over { pal.accent } else { pal.border }),
        );
        if sel {
            p.rect_filled(Rect::from_min_size(r.min + Vec2::new(1.0, 1.0), Vec2::new(3.0, r.height() - 2.0)), 0.0, pal.accent);
        }
    }
    let head = Rect::from_min_size(r.min + Vec2::new(1.0, 1.0), Vec2::new(r.width() - 2.0, HEAD_H));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(head, 0.0, accent_soft(pal));
        p.line_segment([Pos2::new(head.left(), head.bottom() - 0.5), Pos2::new(head.right(), head.bottom() - 0.5)], Stroke::new(1.0, accent_line(pal)));
        crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(head.left() + 13.0, head.center().y), Vec2::splat(13.0)), "folder", pal.accent_ink, 1.85);
    }
    let count_s = format!("{} 项", folder.items.len());
    let cnt_w = tw(ui, &count_s, FS1);
    let title_l = head.left() + 24.0;
    let title_r = (head.right() - 7.0 - cnt_w - 6.0).max(title_l + 20.0);
    widgets::draw_bold_fit(ui, clip, Rect::from_min_max(Pos2::new(title_l, head.top()), Pos2::new(title_r, head.bottom())), &folder.name, FS2, pal.fg, Align2::LEFT_CENTER);
    widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(title_r + 2.0, head.top()), Pos2::new(head.right() - 7.0, head.bottom())), &count_s, FS1, pal.fg3, Align2::RIGHT_CENTER);
    let body = Rect::from_min_max(Pos2::new(r.left() + 1.0, head.bottom()), Pos2::new(r.right() - 1.0, r.bottom() - 1.0));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(body, 0.0, pal.surface);
    }
    let thumbs: Vec<MediaItem> = folder
        .items
        .iter()
        .filter_map(|nm| es.wb_media.iter().find(|m| &m.name == nm).cloned())
        .take(4)
        .collect();
    if thumbs.is_empty() {
        let p = ui.painter().with_clip_rect(clip);
        crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(body.center().x, body.center().y - 10.0), Vec2::splat(28.0)), "folder", pal.fg3, 1.85);
        text(ui, clip, Rect::from_min_size(Pos2::new(body.left(), body.center().y + 6.0), Vec2::new(body.width(), 18.0)), "空文件夹", FS1, pal.fg3, Align2::CENTER_CENTER);
    } else {
        let inner = body.shrink(4.0);
        let n = thumbs.len();
        let cols = if n == 1 { 1 } else { 2 };
        let rows = if n <= 2 { 1 } else { 2 };
        let gap = 2.0_f32;
        let cw = ((inner.width() - gap * (cols - 1) as f32) / cols as f32).max(4.0);
        let ch = ((inner.height() - gap * (rows - 1) as f32) / rows as f32).max(4.0);
        for (i, m) in thumbs.iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            if row >= rows {
                break;
            }
            let cell = Rect::from_min_size(
                Pos2::new(inner.left() + col as f32 * (cw + gap), inner.top() + row as f32 * (ch + gap)),
                Vec2::new(cw, ch),
            );
            draw_media_thumb(ui, st, es, clip, cell, m, sunken_bg(pal));
        }
    }
    if resp.double_clicked() {
        open_folder_in(fui, es, type_key, &folder.id);
        es.wb_grid_scroll = 0.0;
        return;
    }
    if resp.clicked() {
        fui.sel_folder = Some(folder.id.clone());
        fui.multi.clear();
        es.wb_sel.clear();
        es.wb_renaming = false;
        es.wb_pick_pos = false;
        es.wb_color_open = false;
    }
    if resp.secondary_clicked() {
        let pos = ui.input(|i| i.pointer.latest_pos()).unwrap_or_else(|| r.center());
        fui.sel_folder = Some(folder.id.clone());
        fui.multi.clear();
        es.wb_sel.clear();
        es.wb_renaming = false;
        es.wb_pick_pos = false;
        es.wb_color_open = false;
        fui.menu = Some(open_folder_menu(pos, type_key, folder));
    }
}

/// 文件夹面包屑：返回全部 / 名称+数量 / 改名·解散·删除。
pub fn draw_crumb(ui: &mut Ui, es: &mut EchoUi, pal: &Pal, fui: &mut FolderUi, type_key: &str, folder: &Folder, rect: Rect) {
    let clip = rect;
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(rect, 0.0, sunken_bg(pal));
        p.line_segment([Pos2::new(rect.left(), rect.bottom() - 0.5), Pos2::new(rect.right(), rect.bottom() - 0.5)], Stroke::new(1.0, pal.border));
    }
    let cy = rect.center().y;
    let back_w = tw(ui, "返回全部", FS1) + 13.0 + 4.0 + 16.0;
    let back_r = Rect::from_min_size(Pos2::new(rect.left() + 12.0, cy - 12.0), Vec2::new(back_w, 24.0));
    {
        let p = ui.painter().with_clip_rect(clip);
        crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(back_r.left() + 10.0, cy), Vec2::splat(13.0)), "chevron-left", pal.fg2, 1.85);
    }
    text(ui, clip, Rect::from_min_max(Pos2::new(back_r.left() + 19.0, back_r.top()), Pos2::new(back_r.right() - 6.0, back_r.bottom())), "返回全部", FS1, pal.fg2, Align2::LEFT_CENTER);
    let back_resp = ui.interact(back_r, ui.id().with(("wb-fol-back", type_key)), Sense::click());
    if back_resp.hovered() {
        ui.painter().with_clip_rect(clip).rect_filled(back_r, 2.0, accent_soft(pal));
    }
    if back_resp.clicked() {
        close_folder_in(fui, es, type_key);
    }
    let x = back_r.right() + 10.0;
    let ren_w = tw(ui, "改名", FS1) + 16.0;
    let dis_w = tw(ui, "解散", FS1) + 16.0;
    let del_w = tw(ui, "删除", FS1) + 16.0;
    let acts_w = ren_w + dis_w + del_w + 8.0;
    let name_right = (rect.right() - 12.0 - acts_w - 8.0).max(x + 40.0);
    let count_s = folder.items.len().to_string();
    let cnt_w = tw(ui, &count_s, FS1) + 12.0;
    {
        let p = ui.painter().with_clip_rect(clip);
        crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(x + 7.0, cy), Vec2::splat(14.0)), "folder", pal.accent_ink, 1.85);
    }
    let name_r = Rect::from_min_max(Pos2::new(x + 18.0, rect.top()), Pos2::new((name_right - cnt_w - 4.0).max(x + 24.0), rect.bottom()));
    widgets::draw_bold_fit(ui, clip, name_r, &folder.name, FS2, pal.fg, Align2::LEFT_CENTER);
    let cnt_r = Rect::from_center_size(Pos2::new(name_right - cnt_w * 0.5, cy), Vec2::new(cnt_w, 18.0));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(cnt_r, 9.0, pal.info);
    }
    text(ui, clip, cnt_r, &count_s, FS1, pal.fg3, Align2::CENTER_CENTER);
    let del_r = Rect::from_min_size(Pos2::new(rect.right() - 12.0 - del_w, cy - 12.0), Vec2::new(del_w, 24.0));
    let dis_r = Rect::from_min_size(Pos2::new(del_r.left() - 4.0 - dis_w, cy - 12.0), Vec2::new(dis_w, 24.0));
    let ren_r = Rect::from_min_size(Pos2::new(dis_r.left() - 4.0 - ren_w, cy - 12.0), Vec2::new(ren_w, 24.0));
    if mini_btn(ui, pal, ("wb-fol-act", "rename", folder.id.as_str()), ren_r, "改名", false, true) {
        fui.prompt = Some(rename_folder_prompt(type_key, folder));
    }
    if mini_btn(ui, pal, ("wb-fol-act", "dissolve", folder.id.as_str()), dis_r, "解散", false, true) {
        fui.confirm = Some(dissolve_folder_confirm(type_key, folder));
    }
    if mini_btn(ui, pal, ("wb-fol-act", "delete", folder.id.as_str()), del_r, "删除", true, true) {
        fui.confirm = Some(delete_folder_confirm(type_key, folder));
    }
}

// ============================ 右键菜单构建 ============================

pub fn find_folder(media_src: &str, type_key: &str, id: &str, all_media: &[MediaItem]) -> Option<Folder> {
    let map = read_folders(media_src);
    let alive = folder_alive_set(all_media);
    folders_of(&map, type_key, &alive).into_iter().find(|f| f.id == id)
}

/// 当前打开的文件夹（即使正在搜索也会返回，对齐 `Folders.currentFolder`）。
pub fn current_folder(media_src: &str, all_media: &[MediaItem], type_key: &str, open: &HashMap<String, String>) -> Option<Folder> {
    let id = open.get(type_key)?;
    if id.is_empty() {
        return None;
    }
    find_folder(media_src, type_key, id, all_media)
}

pub fn open_blank_menu(pos: Pos2, type_key: &str, cur_folder: Option<&Folder>) -> MenuState {
    let mut items: Vec<MenuItem> = vec![
        MenuItem::new("新建文件夹", "folder", Action::NewFolder { type_key: type_key.to_string() }),
        MenuItem::new("智能整理文件夹…", "sparkle", Action::SmartFolders { type_key: type_key.to_string() }),
    ];
    if let Some(f) = cur_folder {
        items.push(MenuItem::new("返回上一级", "chevron-left", Action::BackFolder { type_key: type_key.to_string() }));
        items.push(MenuItem::new("重命名当前文件夹", "pencil-line", Action::RenameFolder { type_key: type_key.to_string(), id: f.id.clone() }));
        items.push(MenuItem::new("解散当前文件夹（保留立绘）", "boxes", Action::DissolveFolder { type_key: type_key.to_string(), id: f.id.clone() }));
        items.push(MenuItem::danger(
            format!("删除当前文件夹（含 {} 项引用）", f.items.len()),
            "trash",
            Action::DeleteFolder { type_key: type_key.to_string(), id: f.id.clone() },
        ));
    }
    items.push(MenuItem::new("按名称排序", "list-filter", Action::SortByName { type_key: type_key.to_string() }).sep_before());
    items.push(MenuItem::new("按类型排序", "list-filter", Action::SortByType { type_key: type_key.to_string() }));
    items.push(MenuItem::new("按标签色排序", "list-filter", Action::SortByLabel { type_key: type_key.to_string() }));
    items.push(MenuItem::new("刷新媒体库", "refresh", Action::ReloadMedia).sep_before());
    items.push(MenuItem::new("新开媒体页签", "plus", Action::NewTab));
    MenuState { key: "blank", pos, items, sub: None }
}

pub fn open_folder_menu(pos: Pos2, type_key: &str, folder: &Folder) -> MenuState {
    let items = vec![
        MenuItem::new("打开文件夹", "folder", Action::OpenFolder { type_key: type_key.to_string(), id: folder.id.clone() }),
        MenuItem::new("重命名", "pencil-line", Action::RenameFolder { type_key: type_key.to_string(), id: folder.id.clone() }).with_kbd("F2").sep_before(),
        MenuItem::new("解散文件夹（保留立绘）", "boxes", Action::DissolveFolder { type_key: type_key.to_string(), id: folder.id.clone() }),
        MenuItem::danger(
            format!("删除文件夹（含 {} 项引用）", folder.items.len()),
            "trash",
            Action::DeleteFolder { type_key: type_key.to_string(), id: folder.id.clone() },
        )
        .sep_before(),
    ];
    MenuState { key: "folder", pos, items, sub: None }
}

pub fn open_card_menu(pos: Pos2, type_key: &str, media_name: &str, picked: Vec<String>, media_src: &str, all_media: &[MediaItem]) -> MenuState {
    let alive = folder_alive_set(all_media);
    let map = read_folders(media_src);
    let base = folder_base_name(media_name);
    let owner = if picked.len() == 1 { folder_of(&map, type_key, media_name, &alive) } else { None };
    let all_folders = folders_of(&map, type_key, &alive);
    let mut items: Vec<MenuItem> = Vec::new();
    items.push(MenuItem::new("重命名", "pencil-line", Action::RenameCard { name: media_name.to_string() }).with_kbd("F2"));
    if owner.as_ref().map(|o| o.name.as_str()) != Some(base.as_str()) {
        let label = if picked.len() > 1 {
            format!("将选中的 {} 项放入「{}」文件夹", picked.len(), base)
        } else {
            format!("放入「{}」文件夹", base)
        };
        items.push(
            MenuItem::new(label, "folder", Action::GroupNamed { type_key: type_key.to_string(), names: picked.clone(), primary: media_name.to_string() }).sep_before(),
        );
    }
    let mut sub: Vec<MenuItem> = Vec::new();
    for f in &all_folders {
        let mut it = MenuItem::new(
            format!("{} ({})", f.name, f.items.len()),
            "folder",
            Action::MoveTo { type_key: type_key.to_string(), names: picked.clone(), folder_id: f.id.clone() },
        );
        it.checked = owner.as_ref().map(|o| o.id == f.id).unwrap_or(false);
        sub.push(it);
    }
    let mut new_move = MenuItem::new("新建文件夹并移入…", "plus", Action::NewFolderMove { type_key: type_key.to_string(), names: picked.clone() });
    if !sub.is_empty() {
        new_move.sep = true;
    }
    sub.push(new_move);
    if picked.iter().any(|nm| folder_of(&map, type_key, nm, &alive).is_some()) {
        let mut rm = MenuItem::new("移出文件夹", "chevron-left", Action::RemoveFromFolder { type_key: type_key.to_string(), names: picked.clone() });
        rm.sep = true;
        sub.push(rm);
    }
    items.push(MenuItem::group("移到文件夹", sub));
    if let Some(o) = &owner {
        items.push(MenuItem::new(
            format!("移出「{}」文件夹", o.name),
            "chevron-left",
            Action::RemoveFromFolder { type_key: type_key.to_string(), names: picked.clone() },
        ));
    }
    items.push(MenuItem::danger(
        if picked.len() > 1 { format!("删除选中的 {} 项", picked.len()) } else { "删除".to_string() },
        "trash",
        Action::DeleteCards { type_key: type_key.to_string(), names: picked },
    )
    .sep_before());
    MenuState { key: "card", pos, items, sub: None }
}

pub fn new_folder_prompt(type_key: &str, initial_items: Vec<String>) -> PromptState {
    PromptState {
        title: if initial_items.is_empty() { "新建文件夹".into() } else { "新建文件夹并移入".into() },
        hint: "输入新文件夹名称".into(),
        placeholder: "新建文件夹".into(),
        buf: "新建文件夹".into(),
        focus_pending: true,
        kind: PromptKind::NewFolder { type_key: type_key.to_string(), initial_items },
    }
}

pub fn rename_folder_prompt(type_key: &str, folder: &Folder) -> PromptState {
    PromptState {
        title: "重命名文件夹".into(),
        hint: "新的文件夹名称".into(),
        placeholder: "文件夹名称".into(),
        buf: folder.name.clone(),
        focus_pending: true,
        kind: PromptKind::RenameFolder { type_key: type_key.to_string(), id: folder.id.clone() },
    }
}

pub fn dissolve_folder_confirm(type_key: &str, folder: &Folder) -> ConfirmState {
    let count = folder.items.len();
    let tip = if count > 0 {
        format!("解散文件夹「{}」？\n文件夹会被移除，里面的 {} 个立绘/素材引用全部保留在当前分类根目录。", folder.name, count)
    } else {
        format!("解散空文件夹「{}」？", folder.name)
    };
    ConfirmState {
        title: "解散文件夹".into(),
        message: tip,
        confirm_label: "解散".into(),
        danger: false,
        kind: ConfirmKind::DissolveFolder { type_key: type_key.to_string(), id: folder.id.clone(), name: folder.name.clone(), count },
    }
}

pub fn delete_folder_confirm(type_key: &str, folder: &Folder) -> ConfirmState {
    let count = folder.items.len();
    let msg = if count > 0 {
        format!(
            "删除文件夹「{}」及其中的 {} 个素材引用？\n这将直接移除工程里的这些素材定义（不会删除磁盘上的原始图片文件）。引用它们的剧本行不会自动改写，可 Ctrl+Z 撤销。",
            folder.name, count
        )
    } else {
        format!("删除空文件夹「{}」？", folder.name)
    };
    ConfirmState {
        title: "删除文件夹".into(),
        message: msg,
        confirm_label: "删除".into(),
        danger: true,
        kind: ConfirmKind::DeleteFolder {
            type_key: type_key.to_string(),
            id: folder.id.clone(),
            name: folder.name.clone(),
            count,
            remove_items: folder.items.clone(),
        },
    }
}

pub fn delete_media_confirm(type_key: &str, names: &[String]) -> ConfirmState {
    let msg = if names.len() > 1 {
        format!("删除选中的 {} 个素材？\n只移除工程里的素材定义，不会删除原文件。引用它们的剧本行不会自动改写。", names.len())
    } else {
        format!(
            "删除素材「{}」？\n只移除工程里的素材定义，不会删除原文件。引用它们的剧本行不会自动改写。",
            names.first().cloned().unwrap_or_default()
        )
    };
    ConfirmState {
        title: "移除引用".into(),
        message: msg,
        confirm_label: "移除".into(),
        danger: true,
        kind: ConfirmKind::DeleteMedia { type_key: type_key.to_string(), names: names.to_vec() },
    }
}

// ============================ 动作执行（菜单 / 弹窗确认） ============================

fn name_cmp(a: &str, b: &str) -> Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b))
}

fn sort_media(st: &mut AppState, es: &mut EchoUi, type_key: &str, by: &str) {
    let Some(ed) = model::editor(type_key) else { return };
    let q = es.wb_q.trim().to_lowercase();
    let list: Vec<MediaItem> = es
        .wb_media
        .iter()
        .filter(|m| ed.types.contains(&m.kind.as_str()))
        .filter(|m| q.is_empty() || m.name.to_lowercase().contains(&q))
        .filter(|m| es.wb_filter.is_empty() || m.kind == es.wb_filter)
        .cloned()
        .collect();
    if list.len() < 2 {
        st.toast(ToastLevel::Warn, "当前分类不足两个素材");
        return;
    }
    let mut sorted = list.clone();
    match by {
        "type" => sorted.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| name_cmp(&a.name, &b.name))),
        "label" => sorted.sort_by(|a, b| {
            let la = a.arg("label_color").unwrap_or("");
            let lb = b.arg("label_color").unwrap_or("");
            la.cmp(lb).then_with(|| name_cmp(&a.name, &b.name))
        }),
        _ => sorted.sort_by(|a, b| name_cmp(&a.name, &b.name)),
    }
    let order: Vec<String> = sorted.iter().map(|m| m.name.clone()).collect();
    let media = current_media(st);
    let label = match by {
        "type" => "类型",
        "label" => "标签色",
        _ => "名称",
    };
    if let Some(next) = reorder_doc_media(&media, &order) {
        apply_doc_edit(st, es, Some(&next), None, None, "排序素材");
        st.toast(ToastLevel::Success, &format!("已按{}排序", label));
    } else {
        st.toast(ToastLevel::Warn, "已经是排序状态");
    }
}

pub fn run_action(st: &mut AppState, es: &mut EchoUi, fui: &mut FolderUi, action: Action) {
    match action {
        Action::NewFolder { type_key } => {
            fui.prompt = Some(new_folder_prompt(&type_key, Vec::new()));
        }
        Action::NewFolderMove { type_key, names } => {
            fui.prompt = Some(new_folder_prompt(&type_key, names));
        }
        Action::SmartFolders { type_key } => {
            crate::normal::smart_folders::open(st, es, &type_key);
        }
        Action::OpenFolder { type_key, id } => {
            let alive = folder_alive_set(&es.wb_media);
            let map = read_folders(&es.wb_media_src);
            if folders_of(&map, &type_key, &alive).iter().any(|f| f.id == id) {
                open_folder_in(fui, es, &type_key, &id);
                es.wb_grid_scroll = 0.0;
            }
        }
        Action::BackFolder { type_key } => {
            close_folder_in(fui, es, &type_key);
            es.wb_grid_scroll = 0.0;
        }
        Action::RenameFolder { type_key, id } => {
            if let Some(f) = find_folder(&es.wb_media_src, &type_key, &id, &es.wb_media) {
                fui.prompt = Some(rename_folder_prompt(&type_key, &f));
            }
        }
        Action::DissolveFolder { type_key, id } => {
            if let Some(f) = find_folder(&es.wb_media_src, &type_key, &id, &es.wb_media) {
                fui.confirm = Some(dissolve_folder_confirm(&type_key, &f));
            }
        }
        Action::DeleteFolder { type_key, id } => {
            if let Some(f) = find_folder(&es.wb_media_src, &type_key, &id, &es.wb_media) {
                fui.confirm = Some(delete_folder_confirm(&type_key, &f));
            }
        }
        Action::GroupNamed { type_key, names, primary } => {
            let media = current_media(st);
            let alive = alive_from_media_text(&media);
            if let Some((next, base, moved, existed)) = group_into_named_folder(&media, &type_key, &names, &primary, &alive) {
                apply_doc_edit(st, es, Some(&next), None, None, if existed { "放入同名文件夹" } else { "新建同名文件夹" });
                let map_after = read_folders(&next);
                let alive_after = alive_from_media_text(&next);
                let target_id = folders_of(&map_after, &type_key, &alive_after).into_iter().find(|f| f.name == base).map(|f| f.id);
                if let (Some(open_id), Some(tid)) = (fui.open.get(&type_key).cloned(), target_id) {
                    if open_id != tid {
                        es.wb_sel.clear();
                        fui.multi.clear();
                    }
                }
                if existed {
                    st.toast(ToastLevel::Success, &format!("已将 {} 项放入「{}」文件夹", moved, base));
                } else {
                    st.toast(ToastLevel::Success, &format!("已新建「{}」文件夹并放入 {} 项", base, moved));
                }
            }
        }
        Action::MoveTo { type_key, names, folder_id } => {
            let media = current_media(st);
            if let Some((next, fname, moved)) = move_to_folder(&media, &type_key, &names, &folder_id) {
                apply_doc_edit(st, es, Some(&next), None, None, "移动到文件夹");
                if fui.open.get(&type_key).map(|x| x != &folder_id).unwrap_or(false) {
                    es.wb_sel.clear();
                    fui.multi.clear();
                }
                st.toast(ToastLevel::Success, &format!("已将 {} 项移动到「{}」", moved, fname));
            }
        }
        Action::RemoveFromFolder { type_key, names } => {
            let media = current_media(st);
            if let Some((next, changed)) = remove_from_folder(&media, &type_key, &names) {
                apply_doc_edit(st, es, Some(&next), None, None, "移出文件夹");
                st.toast(ToastLevel::Success, &format!("已将 {} 项移出文件夹", changed));
            }
        }
        Action::RenameCard { name } => {
            es.wb_sel = name.clone();
            es.wb_renaming = true;
            es.wb_rename_buf = name;
            es.wb_pick_pos = false;
            es.wb_color_open = false;
            fui.sel_folder = None;
        }
        Action::DeleteCards { type_key, names } => {
            fui.confirm = Some(delete_media_confirm(&type_key, &names));
        }
        Action::SortByName { type_key } => sort_media(st, es, &type_key, "name"),
        Action::SortByType { type_key } => sort_media(st, es, &type_key, "type"),
        Action::SortByLabel { type_key } => sort_media(st, es, &type_key, "label"),
        Action::ReloadMedia => {
            es.wb_media_src.clear();
            es.wb_chars_src.clear();
            st.compile_now();
        }
        Action::NewTab => {
            if !es.wb_tabs.iter().any(|t| t == "media-Pos") {
                es.wb_tabs.push("media-Pos".into());
            }
            es.wb_active = "media-Pos".into();
            es.wb_sel = super::first_media_for(es, "media-Pos");
            es.wb_q.clear();
            es.wb_filter.clear();
            es.wb_filter_open = false;
            es.wb_color_open = false;
            es.wb_grid_scroll = 0.0;
            es.wb_props_scroll = 0.0;
            es.wb_renaming = false;
            es.wb_pick_pos = false;
            fui.multi.clear();
            fui.sel_folder = None;
        }
    }
}

fn run_prompt_confirm(st: &mut AppState, es: &mut EchoUi, fui: &mut FolderUi, prompt: PromptState) {
    match prompt.kind {
        PromptKind::NewFolder { type_key, initial_items } => {
            let name = normalize_folder_name(&prompt.buf);
            if name.is_empty() {
                st.toast(ToastLevel::Warn, "文件夹名称不能为空");
                return;
            }
            let media = current_media(st);
            match create_folder(&media, &type_key, &name, &initial_items) {
                Err(CreateFolderErr::EmptyName) => {
                    st.toast(ToastLevel::Warn, "文件夹名称不能为空");
                }
                Err(CreateFolderErr::Duplicate(n)) => {
                    st.toast(ToastLevel::Warn, &format!("已有同名文件夹「{}」", n));
                }
                Ok((next, created, count)) => {
                    apply_doc_edit(st, es, Some(&next), None, None, "新建文件夹");
                    fui.sel_folder = Some(created.id);
                    fui.multi.clear();
                    es.wb_sel.clear();
                    es.wb_renaming = false;
                    es.wb_pick_pos = false;
                    if count > 0 {
                        st.toast(ToastLevel::Success, &format!("已新建「{}」文件夹并放入 {} 项", name, count));
                    } else {
                        st.toast(ToastLevel::Success, &format!("已新建文件夹「{}」", name));
                    }
                }
            }
        }
        PromptKind::RenameFolder { type_key, id } => {
            let next_name = normalize_folder_name(&prompt.buf);
            if next_name.is_empty() {
                return;
            }
            let media = current_media(st);
            match rename_folder(&media, &type_key, &id, &next_name) {
                RenameFolderResult::Ok(next) => {
                    apply_doc_edit(st, es, Some(&next), None, None, "重命名文件夹");
                    st.toast(ToastLevel::Success, &format!("文件夹已改名为「{}」", next_name));
                }
                RenameFolderResult::Duplicate(n) => {
                    st.toast(ToastLevel::Warn, &format!("已有同名文件夹「{}」", n));
                }
                RenameFolderResult::Empty => {
                    st.toast(ToastLevel::Warn, "文件夹名称不能为空");
                }
                RenameFolderResult::Unchanged | RenameFolderResult::Missing => {}
            }
        }
    }
}

fn run_confirm(st: &mut AppState, es: &mut EchoUi, fui: &mut FolderUi, confirm: ConfirmState) {
    match confirm.kind {
        ConfirmKind::DissolveFolder { type_key, id, name, count } => {
            let media = current_media(st);
            let alive = alive_from_media_text(&media);
            if let Some((next, fname, cnt)) = dissolve_folder(&media, &type_key, &id, &alive) {
                apply_doc_edit(st, es, Some(&next), None, None, "解散文件夹");
                if fui.open.get(&type_key).map(|x| x == &id).unwrap_or(false) {
                    fui.open.remove(&type_key);
                }
                if fui.sel_folder.as_deref() == Some(id.as_str()) {
                    fui.sel_folder = None;
                }
                let _ = (name, count);
                if cnt > 0 {
                    st.toast(ToastLevel::Success, &format!("已解散「{}」，保留了 {} 项引用", fname, cnt));
                } else {
                    st.toast(ToastLevel::Success, &format!("已解散「{}」", fname));
                }
            }
        }
        ConfirmKind::DeleteFolder { type_key, id, name, count, remove_items } => {
            let media = current_media(st);
            let alive = alive_from_media_text(&media);
            if let Some((next, fname, cnt)) = delete_folder(&media, &type_key, &id, &alive) {
                apply_doc_edit(st, es, Some(&next), None, None, "删除文件夹");
                let remove_set: HashSet<String> = remove_items.into_iter().collect();
                if remove_set.contains(&es.wb_sel) {
                    es.wb_sel.clear();
                    es.wb_renaming = false;
                    es.wb_pick_pos = false;
                }
                fui.multi.retain(|n| !remove_set.contains(n));
                if fui.open.get(&type_key).map(|x| x == &id).unwrap_or(false) {
                    fui.open.remove(&type_key);
                }
                if fui.sel_folder.as_deref() == Some(id.as_str()) {
                    fui.sel_folder = None;
                }
                let _ = (name, count);
                if cnt > 0 {
                    st.toast(ToastLevel::Success, &format!("已删除「{}」及其中 {} 项引用（原文件已保留）", fname, cnt));
                } else {
                    st.toast(ToastLevel::Success, &format!("已删除空文件夹「{}」", fname));
                }
            }
        }
        ConfirmKind::DeleteMedia { type_key: _type_key, names } => {
            let media = current_media(st);
            if let Some((next, removed)) = delete_media_defs(&media, &names) {
                apply_doc_edit(st, es, Some(&next), None, None, "删除素材");
                let remove_set: HashSet<String> = names.into_iter().collect();
                if remove_set.contains(&es.wb_sel) {
                    es.wb_sel.clear();
                    es.wb_renaming = false;
                    es.wb_pick_pos = false;
                }
                fui.multi.retain(|n| !remove_set.contains(n));
                if removed > 0 {
                    st.toast(ToastLevel::Success, &format!("已移除 {} 个素材引用，原文件已保留", removed));
                }
            }
        }
    }
}

// ============================ 菜单 / 弹窗 / 选立绘浮层绘制 ============================

const MENU_ITEM_H: f32 = 28.0;
const MENU_SEP_H: f32 = 7.0;
const MENU_PAD: f32 = 4.0;

fn menu_item_width(ui: &Ui, it: &MenuItem) -> f32 {
    let mut w = 12.0 + 20.0 + tw(ui, &it.label, FS2) + 14.0;
    if !it.kbd.is_empty() {
        w += 18.0 + tw(ui, &it.kbd, FS1);
    }
    if !it.children.is_empty() {
        w += 14.0;
    }
    w
}

fn menu_panel_size(ui: &Ui, items: &[MenuItem]) -> (f32, f32) {
    let mut w = 160.0_f32;
    let mut h = MENU_PAD * 2.0;
    let mut first = true;
    for it in items {
        if it.sep && !first {
            h += MENU_SEP_H;
        }
        first = false;
        h += MENU_ITEM_H;
        w = w.max(menu_item_width(ui, it));
    }
    (w, h)
}

fn layout_menu_items(items: &[MenuItem], left: f32, top: f32, width: f32) -> Vec<(Rect, Option<Rect>)> {
    let mut out = Vec::with_capacity(items.len());
    let mut y = top + MENU_PAD;
    let mut first = true;
    for it in items {
        let mut sep_rect = None;
        if it.sep && !first {
            sep_rect = Some(Rect::from_min_size(Pos2::new(left + 8.0, y + MENU_SEP_H * 0.5 - 0.5), Vec2::new(width - 16.0, 1.0)));
            y += MENU_SEP_H;
        }
        first = false;
        out.push((Rect::from_min_size(Pos2::new(left + MENU_PAD, y), Vec2::new(width - MENU_PAD * 2.0, MENU_ITEM_H)), sep_rect));
        y += MENU_ITEM_H;
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn draw_menu_items(
    ui: &mut Ui,
    t: &Tokens,
    clip: Rect,
    items: &[MenuItem],
    layout: &[(Rect, Option<Rect>)],
    pointer: Option<Pos2>,
    menu_key: &'static str,
    id_tag: &str,
    open_idx: Option<usize>,
) -> Option<Action> {
    let mut action: Option<Action> = None;
    for (i, it) in items.iter().enumerate() {
        let Some((r, sep)) = layout.get(i).copied() else { continue };
        {
            let p = ui.painter().with_clip_rect(clip);
            if let Some(sr) = sep {
                p.line_segment([Pos2::new(sr.left(), sr.center().y), Pos2::new(sr.right(), sr.center().y)], Stroke::new(1.0, t.line1));
            }
            let hovered = pointer.map(|pt| r.contains(pt)).unwrap_or(false) && !it.disabled;
            let is_sub_parent = !it.children.is_empty();
            if hovered || (is_sub_parent && open_idx == Some(i)) {
                p.rect_filled(r, 2.0, t.hover);
            }
            let fg = if it.disabled {
                t.fg_disabled
            } else if it.danger {
                t.danger_ink
            } else if it.checked {
                t.accent_ink
            } else {
                t.fg1
            };
            let ico_r = Rect::from_center_size(Pos2::new(r.left() + 14.0, r.center().y), Vec2::splat(13.0));
            if it.checked {
                crate::svgicon::draw(&p, ico_r, "check", t.accent_ink, 1.85);
            } else if !it.icon.is_empty() {
                let ic = if it.disabled { t.fg_disabled } else if it.danger { t.danger_ink } else { t.fg2 };
                crate::svgicon::draw(&p, ico_r, &it.icon, ic, 1.85);
            }
            let mut text_right = r.right() - 8.0;
            if is_sub_parent {
                crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(r.right() - 10.0, r.center().y), Vec2::splat(12.0)), "chevron-right", t.fg3, 1.85);
                text_right -= 14.0;
            }
            if !it.kbd.is_empty() {
                let kw = tw(ui, &it.kbd, FS1);
                widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(r.right() - 10.0 - kw, r.top()), Pos2::new(r.right() - 10.0, r.bottom())), &it.kbd, FS1, t.fg3, Align2::RIGHT_CENTER);
                text_right = text_right.min(r.right() - 10.0 - kw - 8.0);
            }
            widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 24.0, r.top()), Pos2::new(text_right.max(r.left() + 30.0), r.bottom())), &it.label, FS2, fg, Align2::LEFT_CENTER);
        }
        if !it.disabled && action.is_none() {
            let resp = ui.interact(r, ui.id().with(("wb-fol-menu-item", menu_key, id_tag, i, it.label.as_str())), Sense::click());
            if resp.clicked() && it.children.is_empty() {
                if let Some(a) = it.action.clone() {
                    action = Some(a);
                }
            }
        }
    }
    action
}

fn draw_menu(ui: &mut Ui, full: Rect, t: &Tokens, mut menu: MenuState) -> (Option<MenuState>, Option<Action>) {
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let (tw_, th_) = menu_panel_size(ui, &menu.items);
    let x = menu.pos.x.min(full.right() - tw_ - 4.0).max(full.left() + 4.0);
    let y = menu.pos.y.min(full.bottom() - th_ - 4.0).max(full.top() + 4.0);
    let top_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(tw_, th_));
    let top_layout = layout_menu_items(&menu.items, x, y, tw_);
    let mut hovered_idx: Option<usize> = None;
    if let Some(p) = pointer {
        for (i, (r, _)) in top_layout.iter().enumerate() {
            if r.contains(p) && !menu.items[i].disabled {
                hovered_idx = Some(i);
                break;
            }
        }
    }
    let sub_info_for = |ui: &Ui, menu: &MenuState| -> Option<(Rect, Vec<(Rect, Option<Rect>)>)> {
        let si = menu.sub?;
        let it = menu.items.get(si)?;
        if it.children.is_empty() {
            return None;
        }
        let (sw, sh) = menu_panel_size(ui, &it.children);
        let sx = if x + tw_ + 1.0 + sw <= full.right() - 4.0 { x + tw_ + 1.0 } else { (x - sw - 1.0).max(full.left() + 4.0) };
        let py = top_layout.get(si).map(|(r, _)| r.top()).unwrap_or(y);
        let sy = py.min(full.bottom() - sh - 4.0).max(full.top() + 4.0);
        let rect = Rect::from_min_size(Pos2::new(sx, sy), Vec2::new(sw, sh));
        let layout = layout_menu_items(&it.children, sx, sy, sw);
        Some((rect, layout))
    };
    let cur_sub_rect = sub_info_for(ui, &menu).map(|(r, _)| r);
    match hovered_idx {
        Some(i) if !menu.items[i].children.is_empty() => menu.sub = Some(i),
        Some(_) => menu.sub = None,
        None => {
            let keep = match (pointer, cur_sub_rect) {
                (Some(p), Some(r)) => r.contains(p),
                _ => false,
            };
            if !keep {
                menu.sub = None;
            }
        }
    }
    let sub_info = sub_info_for(ui, &menu);
    {
        let p = ui.painter().with_clip_rect(full);
        p.rect_filled(top_rect, 3.0, t.bg_raised);
        p.rect_stroke(top_rect.shrink(0.5), 3.0, Stroke::new(1.0, t.line2));
    }
    let _ = ui.interact(top_rect, ui.id().with(("wb-fol-menu-panel", menu.key)), Sense::click());
    if let Some(a) = draw_menu_items(ui, t, full, &menu.items, &top_layout, pointer, menu.key, "top", menu.sub) {
        return (None, Some(a));
    }
    if let Some((sub_rect, sub_layout)) = sub_info {
        {
            let p = ui.painter().with_clip_rect(full);
            p.rect_filled(sub_rect, 3.0, t.bg_raised);
            p.rect_stroke(sub_rect.shrink(0.5), 3.0, Stroke::new(1.0, t.line2));
        }
        let _ = ui.interact(sub_rect, ui.id().with(("wb-fol-menu-subpanel", menu.key, menu.sub.unwrap_or(0))), Sense::click());
        if let Some(si) = menu.sub {
            if let Some(it) = menu.items.get(si) {
                if let Some(a) = draw_menu_items(ui, t, full, &it.children, &sub_layout, pointer, menu.key, "sub", None) {
                    return (None, Some(a));
                }
            }
        }
    }
    (Some(menu), None)
}

fn draw_prompt(ui: &mut Ui, t: &Tokens, full: Rect, p: &mut PromptState) -> Option<bool> {
    let (close, _, body, foot) = super::normal_edit::modal_frame(ui, t, full, &p.title, "wb-fol-prompt", 420.0, 210.0);
    if close {
        return Some(false);
    }
    widgets::draw_text(ui, body, Rect::from_min_size(Pos2::new(body.left(), body.top()), Vec2::new(body.width(), 20.0)), &p.hint, 12.0, t.fg2, Align2::LEFT_CENTER);
    let input_r = Rect::from_min_size(Pos2::new(body.left(), body.top() + 26.0), Vec2::new(body.width(), 30.0));
    let resp = widgets::text_input(ui, t, input_r, "wb-fol-prompt-input", &mut p.buf, &p.placeholder);
    if p.focus_pending {
        resp.request_focus();
        p.focus_pending = false;
    }
    let enter = ui.input(|i| i.key_pressed(Key::Enter));
    let cancel_r = Rect::from_min_size(Pos2::new(foot.right() - 230.0, foot.top() + 4.0), Vec2::new(100.0, 28.0));
    let mut result = None;
    if widgets::button_ex(ui, "wb-fol-prompt-cancel", cancel_r, "取消", BtnStyle::Secondary, t, true, Some(12.0)).clicked() {
        result = Some(false);
    }
    let ok_r = Rect::from_min_size(Pos2::new(foot.right() - 120.0, foot.top() + 4.0), Vec2::new(120.0, 28.0));
    if widgets::button_ex(ui, "wb-fol-prompt-ok", ok_r, "确定", BtnStyle::Primary, t, true, Some(12.0)).clicked() {
        result = Some(true);
    }
    if result.is_none() && enter {
        result = Some(true);
    }
    result
}

fn draw_confirm(ui: &mut Ui, t: &Tokens, full: Rect, c: &ConfirmState) -> Option<bool> {
    let (close, _, body, foot) = super::normal_edit::modal_frame(ui, t, full, &c.title, "wb-fol-confirm", 520.0, 250.0);
    if close {
        return Some(false);
    }
    widgets::draw_wrapped(ui, body, body.min, body.width(), &c.message, 12.5, t.fg1, 20.0);
    let cancel_r = Rect::from_min_size(Pos2::new(foot.right() - 230.0, foot.top() + 4.0), Vec2::new(100.0, 28.0));
    let mut result = None;
    if widgets::button_ex(ui, "wb-fol-confirm-cancel", cancel_r, "取消", BtnStyle::Secondary, t, true, Some(12.0)).clicked() {
        result = Some(false);
    }
    let ok_r = Rect::from_min_size(Pos2::new(foot.right() - 120.0, foot.top() + 4.0), Vec2::new(120.0, 28.0));
    let style = if c.danger { BtnStyle::Danger } else { BtnStyle::Primary };
    if widgets::button_ex(ui, "wb-fol-confirm-ok", ok_r, &c.confirm_label, style, t, true, Some(12.0)).clicked() {
        result = Some(true);
    }
    result
}

enum DropOutcome {
    Keep,
    Pick(String),
}

fn anim_drop_entries(groups: &AnimGroups) -> Vec<(String, Option<String>)> {
    let mut out: Vec<(String, Option<String>)> = vec![("（无）".to_string(), Some("NA".to_string()))];
    if !groups.has_folders {
        for m in &groups.loose {
            out.push((m.name.clone(), Some(m.name.clone())));
        }
        return out;
    }
    for g in &groups.groups {
        out.push((format!("{} ({})", g.name, g.members.len()), None));
        for m in &g.members {
            out.push((m.name.clone(), Some(m.name.clone())));
        }
    }
    if !groups.loose.is_empty() {
        out.push((format!("未分组 ({})", groups.loose.len()), None));
        for m in &groups.loose {
            out.push((m.name.clone(), Some(m.name.clone())));
        }
    }
    out
}

fn draw_anim_drop(ui: &mut Ui, t: &Tokens, es: &EchoUi, full: Rect, ad: &mut AnimDropState) -> DropOutcome {
    let groups = anim_groups_from_es(es, &ad.char_name, &ad.current);
    let entries = anim_drop_entries(&groups);
    let item_h = 26.0_f32;
    let head_h = 22.0_f32;
    let pad = 4.0_f32;
    let mut w = ad.anchor.width().max(180.0);
    for (label, val) in &entries {
        let lw = if val.is_some() { tw(ui, label, FS2) + 36.0 } else { tw(ui, label, FS1) + 30.0 };
        w = w.max(lw);
    }
    w = w.min(320.0);
    let mut content_h = pad;
    for (_, val) in &entries {
        content_h += if val.is_some() { item_h } else { head_h };
    }
    content_h += pad;
    let space_below = full.bottom() - ad.anchor.bottom() - 6.0;
    let space_above = ad.anchor.top() - full.top() - 6.0;
    let desired = content_h.min(280.0);
    let open_below = space_below >= desired || space_below >= space_above;
    let max_h = desired.min(if open_below { space_below } else { space_above }).max(80.0);
    let h = content_h.min(max_h);
    let x = ad.anchor.left().min(full.right() - w - 4.0).max(full.left() + 4.0);
    let y = if open_below {
        (ad.anchor.bottom() + 2.0).min(full.bottom() - h - 4.0).max(full.top() + 4.0)
    } else {
        (ad.anchor.top() - h - 2.0).max(full.top() + 4.0)
    };
    let panel = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
    {
        let p = ui.painter().with_clip_rect(full);
        p.rect_filled(panel, 3.0, t.bg_raised);
        p.rect_stroke(panel.shrink(0.5), 3.0, Stroke::new(1.0, t.line2));
    }
    let _ = ui.interact(panel, ui.id().with("wb-ad-panel"), Sense::click());
    let pointer = ui.input(|i| i.pointer.interact_pos());
    if pointer.map(|p| panel.contains(p)).unwrap_or(false) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy != 0.0 {
            ad.scroll -= dy;
        }
    }
    let max_scroll = (content_h - h).max(0.0);
    ad.scroll = ad.scroll.clamp(0.0, max_scroll);
    let mut outcome = DropOutcome::Keep;
    let mut y0 = panel.top() + pad - ad.scroll;
    for (i, (label, val)) in entries.iter().enumerate() {
        let ih = if val.is_some() { item_h } else { head_h };
        let r = Rect::from_min_size(Pos2::new(panel.left() + pad, y0), Vec2::new(panel.width() - pad * 2.0, ih));
        let visible = r.bottom() > panel.top() && r.top() < panel.bottom();
        if visible {
            if let Some(v) = val {
                let selected = v == &ad.current || (ad.current.is_empty() && v == "NA");
                let resp = ui.interact(r, ui.id().with(("wb-ad-item", i, label.as_str())), Sense::click());
                let hovered = resp.hovered() || pointer.map(|pt| r.contains(pt)).unwrap_or(false);
                {
                    let p = ui.painter().with_clip_rect(panel);
                    if selected || hovered {
                        p.rect_filled(r, 2.0, if selected { t.accent_soft } else { t.hover });
                    }
                    if selected {
                        crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(r.left() + 9.0, r.center().y), Vec2::splat(11.0)), "check", t.accent_ink, 1.85);
                    }
                }
                widgets::draw_text_fit(ui, panel, Rect::from_min_max(Pos2::new(r.left() + 22.0, r.top()), Pos2::new(r.right() - 6.0, r.bottom())), label, FS2, if selected { t.accent_ink } else { t.fg1 }, Align2::LEFT_CENTER);
                if resp.clicked() {
                    outcome = DropOutcome::Pick(v.clone());
                }
            } else {
                widgets::draw_bold(ui, panel, Rect::from_min_max(Pos2::new(r.left() + 6.0, r.top()), Pos2::new(r.right() - 6.0, r.bottom())), label, FS1, t.fg3, Align2::LEFT_CENTER);
            }
        }
        y0 += ih;
    }
    outcome
}

enum PickerOutcome {
    Keep,
    Close,
    Pick(String),
}

fn draw_picker(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, full: Rect, _pal: &Pal, pk: &mut PickerState) -> PickerOutcome {
    let groups = anim_groups_from_es(es, &pk.char_name, &pk.current);
    let w = 440.0_f32.min(full.width() - 24.0).max(260.0);
    let desired_h = 460.0_f32.min(full.height() - 24.0).max(220.0);
    let left = (pk.anchor.right() - w).min(full.right() - w - 12.0).max(full.left() + 12.0);
    let space_below = full.bottom() - pk.anchor.bottom() - 16.0;
    let space_above = pk.anchor.top() - full.top() - 16.0;
    let open_below = space_below >= desired_h || space_below >= space_above;
    let h = desired_h.min(if open_below { space_below } else { space_above }).max(220.0);
    let top = if open_below {
        (pk.anchor.bottom() + 6.0).max(full.top() + 12.0)
    } else {
        (pk.anchor.top() - h - 6.0).max(full.top() + 12.0)
    };
    let panel = Rect::from_min_size(Pos2::new(left, top), Vec2::new(w, h));
    {
        let p = ui.painter().with_clip_rect(full);
        p.rect_filled(panel, 3.0, t.bg_raised);
        p.rect_stroke(panel.shrink(0.5), 3.0, Stroke::new(1.0, t.line2));
    }
    let _ = ui.interact(panel, ui.id().with("wb-ap-panel"), Sense::click());
    let header_h = 44.0_f32;
    let header = Rect::from_min_size(panel.min, Vec2::new(panel.width(), header_h));
    {
        let p = ui.painter().with_clip_rect(panel);
        p.line_segment([Pos2::new(header.left(), header.bottom() - 0.5), Pos2::new(header.right(), header.bottom() - 0.5)], Stroke::new(1.0, t.line1));
    }
    let close_r = Rect::from_center_size(Pos2::new(header.right() - 8.0 - 13.0, header.center().y), Vec2::new(26.0, 26.0));
    let na_w = (tw(ui, "（无）", FS1) + 18.0).max(40.0);
    let na_r = Rect::from_min_size(Pos2::new(close_r.left() - 6.0 - na_w, header.center().y - 14.0), Vec2::new(na_w, 28.0));
    let search_r = Rect::from_min_size(Pos2::new(header.left() + 8.0, header.center().y - 14.0), Vec2::new((na_r.left() - 8.0 - 8.0).max(60.0), 28.0));
    let sresp = widgets::text_input(ui, t, search_r, "wb-ap-search", &mut pk.query, "搜索立绘名或文件夹…");
    if pk.focus_pending {
        sresp.request_focus();
        pk.focus_pending = false;
    }
    if widgets::button_ex(ui, "wb-ap-na", na_r, "（无）", BtnStyle::Secondary, t, true, Some(11.0)).on_hover_text("清除当前立绘").clicked() {
        return PickerOutcome::Pick("NA".to_string());
    }
    if widgets::button_ex(ui, "wb-ap-close", close_r, "×", BtnStyle::Icon, t, true, Some(14.0)).clicked() {
        return PickerOutcome::Close;
    }
    let body = Rect::from_min_max(Pos2::new(panel.left(), header.bottom()), panel.max);
    let inner = Rect::from_min_max(Pos2::new(body.left() + 8.0, body.top() + 6.0), Pos2::new(body.right() - 8.0, body.bottom() - 4.0));
    let q = pk.query.trim().to_lowercase();
    struct Section {
        id: String,
        name: String,
        members: Vec<MediaItem>,
        is_char_match: bool,
        is_loose: bool,
        open: bool,
    }
    let mut sections: Vec<Section> = Vec::new();
    for g in &groups.groups {
        let folder_hit = !q.is_empty() && g.name.to_lowercase().contains(&q);
        let matched: Vec<MediaItem> = if !q.is_empty() && !folder_hit {
            g.members.iter().filter(|m| m.name.to_lowercase().contains(&q)).cloned().collect()
        } else {
            g.members.clone()
        };
        if !q.is_empty() && !folder_hit && matched.is_empty() {
            continue;
        }
        let is_open = if !q.is_empty() { true } else { pk.expanded.contains(&g.id) };
        sections.push(Section { id: g.id.clone(), name: g.name.clone(), members: matched, is_char_match: g.is_char_match, is_loose: false, open: is_open });
    }
    let loose_matched: Vec<MediaItem> = if !q.is_empty() {
        groups.loose.iter().filter(|m| m.name.to_lowercase().contains(&q)).cloned().collect()
    } else {
        groups.loose.clone()
    };
    if !loose_matched.is_empty() {
        let is_open = if !q.is_empty() { true } else { pk.loose_open };
        sections.push(Section { id: "__loose__".to_string(), name: "未分组".to_string(), members: loose_matched, is_char_match: false, is_loose: true, open: is_open });
    }
    let cols = (((inner.width() + 6.0) / (84.0 + 6.0)).floor().max(1.0)) as usize;
    let col_w = ((inner.width() - 6.0 * (cols as f32 - 1.0).max(0.0) - 2.0) / cols as f32).max(40.0);
    let tile_h = col_w + 24.0;
    let sec_head_h = 28.0_f32;
    let row_gap = 6.0_f32;
    let mut content_h = 4.0_f32;
    for sec in &sections {
        content_h += sec_head_h;
        if sec.open && !sec.members.is_empty() {
            let rows = ((sec.members.len() as f32) / cols as f32).ceil() as usize;
            if rows > 0 {
                content_h += 4.0 + rows as f32 * tile_h + (rows as f32 - 1.0) * row_gap + 4.0;
            }
        }
        content_h += 6.0;
    }
    content_h = content_h.max(60.0);
    let pointer = ui.input(|i| i.pointer.interact_pos());
    if pointer.map(|p| body.contains(p)).unwrap_or(false) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy != 0.0 {
            pk.scroll -= dy;
        }
    }
    let max_scroll = (content_h - inner.height()).max(0.0);
    pk.scroll = pk.scroll.clamp(0.0, max_scroll);
    if sections.is_empty() {
        widgets::draw_text(ui, body, Rect::from_center_size(body.center(), Vec2::new(body.width(), 40.0)), "没有匹配的立绘", FS2, t.fg3, Align2::CENTER_CENTER);
        return PickerOutcome::Keep;
    }
    let mut outcome = PickerOutcome::Keep;
    let old_clip = ui.clip_rect();
    ui.set_clip_rect(body);
    let mut y = inner.top() - pk.scroll;
    for sec in &sections {
        let head_r = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), sec_head_h));
        if head_r.bottom() > body.top() - 2.0 && head_r.top() < body.bottom() + 2.0 {
            let gid = sec.id.as_str();
            let resp = ui.interact(head_r, ui.id().with(("wb-ap-ghead", gid)), Sense::click());
            let hovered = resp.hovered() || pointer.map(|p| head_r.contains(p)).unwrap_or(false);
            {
                let p = ui.painter().with_clip_rect(body);
                p.rect_filled(head_r, 2.0, if hovered { t.accent_soft } else { t.bg_sunken });
                p.rect_stroke(head_r.shrink(0.5), 2.0, Stroke::new(1.0, if hovered { t.accent_line } else { t.line1 }));
                crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(head_r.left() + 11.0, head_r.center().y), Vec2::splat(13.0)), if sec.open { "chevron-down" } else { "chevron-right" }, t.fg2, 1.85);
                crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(head_r.left() + 29.0, head_r.center().y), Vec2::splat(13.0)), "folder", t.accent_ink, 1.85);
            }
            let cnt_s = sec.members.len().to_string();
            let cnt_w = tw(ui, &cnt_s, FS1) + 6.0;
            let tag_w = if sec.is_char_match { tw(ui, "本角色", FS1) + 14.0 } else { 0.0 };
            let name_r = Rect::from_min_max(
                Pos2::new(head_r.left() + 40.0, head_r.top()),
                Pos2::new((head_r.right() - 8.0 - cnt_w - tag_w - 4.0).max(head_r.left() + 60.0), head_r.bottom()),
            );
            widgets::draw_text_fit(ui, body, name_r, &sec.name, FS2, t.fg1, Align2::LEFT_CENTER);
            if sec.is_char_match {
                let tag_r = Rect::from_min_size(Pos2::new(name_r.right() + 4.0, head_r.center().y - 8.0), Vec2::new(tw(ui, "本角色", FS1) + 10.0, 16.0));
                let p = ui.painter().with_clip_rect(body);
                p.rect_filled(tag_r, 8.0, t.accent_soft);
                widgets::draw_text(ui, body, tag_r, "本角色", FS1, t.accent_ink, Align2::CENTER_CENTER);
            }
            widgets::draw_text(ui, body, Rect::from_min_max(Pos2::new(head_r.right() - 8.0 - cnt_w, head_r.top()), Pos2::new(head_r.right() - 8.0, head_r.bottom())), &cnt_s, FS1, t.fg3, Align2::RIGHT_CENTER);
            if resp.clicked() {
                if sec.is_loose {
                    pk.loose_open = !pk.loose_open;
                } else if pk.expanded.contains(&sec.id) {
                    pk.expanded.remove(&sec.id);
                } else {
                    pk.expanded.insert(sec.id.clone());
                }
            }
        }
        y += sec_head_h;
        if sec.open && !sec.members.is_empty() {
            let grid_top = y + 4.0;
            for (i, m) in sec.members.iter().enumerate() {
                let col = i % cols;
                let row = i / cols;
                let tr = Rect::from_min_size(
                    Pos2::new(inner.left() + col as f32 * (col_w + 6.0), grid_top + row as f32 * (tile_h + row_gap)),
                    Vec2::new(col_w, tile_h),
                );
                if tr.bottom() < body.top() - 2.0 || tr.top() > body.bottom() + 2.0 {
                    continue;
                }
                let active = m.name == pk.current;
                let resp = ui.interact(tr, ui.id().with(("wb-ap-tile", m.name.as_str())), Sense::click());
                let hovered = resp.hovered() || pointer.map(|p| tr.contains(p)).unwrap_or(false);
                {
                    let p = ui.painter().with_clip_rect(body);
                    p.rect_filled(tr, 2.0, if active || hovered { t.accent_soft } else { t.bg_raised });
                    p.rect_stroke(tr.shrink(0.5), 2.0, Stroke::new(if active { 1.5 } else { 1.0 }, if active || hovered { t.accent } else { t.line1 }));
                }
                let thumb_r = Rect::from_min_size(Pos2::new(tr.left() + 1.0, tr.top() + 1.0), Vec2::new(tr.width() - 2.0, (col_w - 2.0).max(10.0)));
                draw_media_thumb(ui, st, es, body, thumb_r, m, t.bg_sunken);
                widgets::draw_text_fit(ui, body, Rect::from_min_max(Pos2::new(tr.left() + 3.0, tr.bottom() - 22.0), Pos2::new(tr.right() - 3.0, tr.bottom() - 2.0)), &m.name, FS1, if active { t.accent_ink } else { t.fg2 }, Align2::CENTER_CENTER);
                if resp.clicked() {
                    outcome = PickerOutcome::Pick(m.name.clone());
                }
            }
            let rows = ((sec.members.len() as f32) / cols as f32).ceil() as usize;
            if rows > 0 {
                y += 4.0 + rows as f32 * tile_h + (rows as f32 - 1.0) * row_gap + 4.0;
            }
        }
        y += 6.0;
    }
    ui.set_clip_rect(old_clip);
    outcome
}

/// 普通工作台浮层统一入口：拖拽幽灵、右键菜单、重命名/确认弹窗、立绘下拉、折叠缩略图选立绘、智能整理弹窗。
pub fn draw_overlays(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, full: Rect, pal: &Pal) {
    let mut fui = load_ui(ui);
    let now = ui.input(|i| i.time);
    if fui.last_seen > 0.0 && now - fui.last_seen > 0.8 {
        fui.clear_transient();
        fui.multi.clear();
        fui.sel_folder = None;
        crate::normal::smart_folders::reset();
    }
    fui.last_seen = now;
    if fui.last_active != es.wb_active {
        fui.clear_transient();
        fui.multi.clear();
        fui.sel_folder = None;
        fui.last_active = es.wb_active.clone();
        crate::normal::smart_folders::reset();
    }
    let esc = ui.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Escape, pressed: true, .. })));
    if esc {
        if fui.menu.is_some() {
            fui.menu = None;
        } else if fui.anim_drop.is_some() {
            fui.anim_drop = None;
        } else if fui.picker.is_some() {
            fui.picker = None;
        } else if fui.prompt.is_some() {
            fui.prompt = None;
        } else if fui.confirm.is_some() {
            fui.confirm = None;
        } else if fui.drag.is_some() {
            fui.drag = None;
        } else if crate::normal::smart_folders::is_open() {
            crate::normal::smart_folders::reset();
        }
    }
    let pointer = ui.input(|i| i.pointer.interact_pos());
    if let Some(d) = fui.drag.clone() {
        if let Some(p) = pointer {
            let label = if d.names.len() > 1 {
                format!("移动 {} 项 → 拖到文件夹上松开", d.names.len())
            } else {
                format!("移动「{}」→ 拖到文件夹上松开", d.names.first().cloned().unwrap_or_default())
            };
            let w = (tw(ui, &label, FS1) + 18.0).min(300.0);
            let r = Rect::from_min_size(Pos2::new(p.x + 12.0, p.y + 14.0), Vec2::new(w, 22.0));
            let pr = ui.painter().with_clip_rect(full);
            pr.rect_filled(r, 3.0, Color32::from_rgba_unmultiplied(0x1f, 0x2a, 0x33, 220));
            widgets::draw_text_fit(ui, full, r.shrink2(Vec2::new(8.0, 0.0)), &label, FS1, Color32::WHITE, Align2::LEFT_CENTER);
        }
    }
    // 1) 右键菜单
    if let Some(menu) = fui.menu.take() {
        let blocker = ui.interact(full, ui.id().with("wb-fol-blk-menu"), Sense::click());
        let (new_menu, action) = draw_menu(ui, full, t, menu);
        if let Some(act) = action {
            run_action(st, es, &mut fui, act);
        } else if blocker.clicked() || blocker.secondary_clicked() {
            // 点击菜单外部关闭
        } else {
            fui.menu = new_menu;
        }
    }
    // 2) 输入弹窗（新建/重命名）
    if let Some(mut prompt) = fui.prompt.take() {
        let _ = ui.interact(full, ui.id().with("wb-fol-blk-prompt"), Sense::click());
        match draw_prompt(ui, t, full, &mut prompt) {
            Some(true) => run_prompt_confirm(st, es, &mut fui, prompt),
            Some(false) => {}
            None => fui.prompt = Some(prompt),
        }
    }
    // 3) 确认弹窗（解散/删除）
    if let Some(confirm) = fui.confirm.take() {
        let _ = ui.interact(full, ui.id().with("wb-fol-blk-confirm"), Sense::click());
        match draw_confirm(ui, t, full, &confirm) {
            Some(true) => run_confirm(st, es, &mut fui, confirm),
            Some(false) => {}
            None => fui.confirm = Some(confirm),
        }
    }
    // 4) 角色页「立绘」下拉
    if let Some(mut ad) = fui.anim_drop.take() {
        let blocker = ui.interact(full, ui.id().with("wb-fol-blk-addrop"), Sense::click());
        match draw_anim_drop(ui, t, es, full, &mut ad) {
            DropOutcome::Pick(v) => {
                set_char_media(st, es, &ad.char_name, &ad.diff, &v, false);
            }
            DropOutcome::Keep => {
                if !(blocker.clicked() || blocker.secondary_clicked()) {
                    fui.anim_drop = Some(ad);
                }
            }
        }
    }
    // 5) 可折叠缩略图选立绘弹窗
    if let Some(mut pk) = fui.picker.take() {
        let blocker = ui.interact(full, ui.id().with("wb-fol-blk-picker"), Sense::click());
        match draw_picker(ui, st, t, es, full, pal, &mut pk) {
            PickerOutcome::Pick(v) => {
                set_char_media(st, es, &pk.char_name, &pk.diff, &v, true);
            }
            PickerOutcome::Close => {}
            PickerOutcome::Keep => {
                if !(blocker.clicked() || blocker.secondary_clicked()) {
                    fui.picker = Some(pk);
                }
            }
        }
    }
    // 6) 智能整理预览弹窗（应用后 after_smart_apply 会清理选中态，需重读避免覆盖）
    if crate::normal::smart_folders::is_open() {
        save_ui(ui, fui.clone());
        crate::normal::smart_folders::draw_overlay(ui, st, t, es, full);
        fui = load_ui(ui);
    }
    save_ui(ui, fui);
}

// ============================ 角色页立绘选择 ============================

pub fn open_picker_in(fui: &mut FolderUi, media_src: &str, media: &[MediaItem], cname: &str, diff: &str, current: &str, anchor: Rect) {
    let map = read_folders(media_src);
    let alive = folder_alive_set(media);
    let folders = folders_of(&map, "Animation", &alive);
    let anim_media: Vec<MediaItem> = media.iter().filter(|m| m.kind == "Animation" || m.kind == "Sprite").cloned().collect();
    let groups = build_anim_groups(&folders, &anim_media, cname, current);
    let mut expanded: HashSet<String> = HashSet::new();
    let all_count = groups.groups.len();
    for g in &groups.groups {
        if g.is_char_match || g.has_current || all_count <= 2 {
            expanded.insert(g.id.clone());
        }
    }
    let loose_open = groups.groups.is_empty() || groups.loose.iter().any(|m| m.name == current);
    fui.picker = Some(PickerState {
        anchor,
        char_name: cname.to_string(),
        diff: diff.to_string(),
        current: current.to_string(),
        query: String::new(),
        expanded,
        loose_open,
        scroll: 0.0,
        focus_pending: true,
    });
}

/// 写回某角色某差分的立绘绑定（`setCharMedia`：改 Animation 列 + 同步 doc.portraits）。
pub fn set_char_media(st: &mut AppState, es: &mut EchoUi, cname: &str, diff: &str, value: &str, toast: bool) -> bool {
    let tsv = st.doc_raw.as_ref().and_then(|d| d.get("chars")).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let Some(new_chars) = patch_char_cell(&tsv, cname, diff, "Animation", value) else {
        return false;
    };
    let mut new_portraits: Option<serde_json::Value> = None;
    if value != "NA" && !value.is_empty() {
        let fp_opt: Option<String> = es.wb_media.iter().find(|m| m.name == value).and_then(|m| m.arg("filepath")).filter(|s| !s.is_empty()).map(|s| s.to_string());
        if let Some(fp) = fp_opt {
            let mut obj = st.doc_raw.as_ref().and_then(|d| d.get("portraits")).cloned().unwrap_or_else(|| serde_json::json!({}));
            if !obj.is_object() {
                obj = serde_json::json!({});
            }
            if !obj.get(cname).map(|v| v.is_object()).unwrap_or(false) {
                obj[cname] = serde_json::json!({});
            }
            obj[cname][diff] = serde_json::Value::String(fp);
            new_portraits = Some(obj);
        }
    }
    let changed = apply_doc_edit(st, es, None, Some(&new_chars), new_portraits.as_ref(), "修改角色表");
    if toast {
        if value == "NA" || value.is_empty() {
            st.toast(ToastLevel::Success, "已清除立绘绑定");
        } else {
            st.toast(ToastLevel::Success, &format!("已设为立绘「{}」", value));
        }
    }
    changed
}

/// 角色属性面板「立绘」行：分组下拉选择框 + 「选择」折叠缩略图弹窗入口。返回下一行 y。
#[allow(clippy::too_many_arguments)]
pub fn draw_anim_select_row(ui: &mut Ui, t: &Tokens, es: &EchoUi, fui: &mut FolderUi, clip: Rect, x0: f32, x1: f32, y: f32, cname: &str, diff: &str) -> f32 {
    let cur_anim = char_anim_value(&es.wb_chars_src, cname, diff);
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(44.0, 26.0)), "立绘", 12.0, t.fg2, Align2::LEFT_CENTER);
    let btn_w = 52.0_f32;
    let sel_r = Rect::from_min_size(Pos2::new(x0 + 48.0, y), Vec2::new((x1 - (x0 + 48.0) - btn_w - 6.0).max(60.0), 26.0));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(sel_r, 2.0, t.bg_raised);
        p.rect_stroke(sel_r.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
    }
    let disp = if cur_anim == "NA" || cur_anim.is_empty() { "（无）".to_string() } else { cur_anim.clone() };
    widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(sel_r.left() + 7.0, sel_r.top()), Pos2::new(sel_r.right() - 20.0, sel_r.bottom())), &disp, FS1, t.fg1, Align2::LEFT_CENTER);
    {
        let p = ui.painter().with_clip_rect(clip);
        widgets::draw_icon(&p, Rect::from_center_size(Pos2::new(sel_r.right() - 11.0, sel_r.center().y), Vec2::splat(10.0)), widgets::Icon::ChevronDown, t.fg2);
    }
    let sel_resp = ui.interact(sel_r, ui.id().with(("wb-anim-sel", cname, diff)), Sense::click());
    if sel_resp.clicked() {
        let same = fui.anim_drop.as_ref().map(|a| a.char_name == cname && a.diff == diff).unwrap_or(false);
        if same {
            fui.anim_drop = None;
        } else {
            fui.anim_drop = Some(AnimDropState { anchor: sel_r, char_name: cname.to_string(), diff: diff.to_string(), current: cur_anim.clone(), scroll: 0.0 });
            fui.picker = None;
        }
    }
    let btn_r = Rect::from_min_size(Pos2::new(x1 - btn_w, y), Vec2::new(btn_w, 26.0));
    if super::normal_edit::pal_btn(ui, ("wb-anim-pick-btn", cname, diff), btn_r, "选择", false, true) {
        let same = fui.picker.as_ref().map(|p| p.char_name == cname && p.diff == diff).unwrap_or(false);
        if same {
            fui.picker = None;
        } else {
            open_picker_in(fui, &es.wb_media_src, &es.wb_media, cname, diff, &cur_anim, btn_r);
            fui.anim_drop = None;
        }
    }
    y + 34.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_roundtrip_and_sanitize() {
        let media = "甲 = Animation(filepath='a')\n乙 = Animation(filepath='b')\n# mw-folders: {\"Animation\":[{\"id\":\"fld_1\",\"name\":\"组\",\"items\":[\"甲\",\"甲\",\"\"]}]}\n";
        let map = read_folders(media);
        let list = map.get("Animation").unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "组");
        assert_eq!(list[0].items, vec!["甲".to_string()]);
        let out = write_folders(media, &map);
        assert!(out.ends_with("# mw-folders: {\"Animation\":[{\"id\":\"fld_1\",\"name\":\"组\",\"items\":[\"甲\"]}]}"), "{out}");
        assert_eq!(read_folders(&out), map);
        let empty = write_folders(media, &FolderMap::default());
        assert_eq!(empty, "甲 = Animation(filepath='a')\n乙 = Animation(filepath='b')");
    }

    #[test]
    fn folder_base_name_prefers_dot_then_separators() {
        assert_eq!(folder_base_name("小明.日常"), "小明");
        assert_eq!(folder_base_name("阿丽塔_恐惧"), "阿丽塔");
        assert_eq!(folder_base_name("阿丽塔-笑"), "阿丽塔");
        assert_eq!(folder_base_name("阿丽塔－怒"), "阿丽塔");
        assert_eq!(folder_base_name("无名"), "无名");
        assert_eq!(folder_base_name(""), "新建文件夹");
        assert_eq!(folder_base_name("_pre"), "_pre");
    }

    #[test]
    fn group_move_and_delete_keep_media_lines() {
        let media = "小明.日常 = Animation(filepath='a')\n小明.笑 = Animation(filepath='b')\n背景 = Background(filepath='bg')";
        let alive = alive_from_media_text(media);
        let names = vec!["小明.日常".to_string(), "小明.笑".to_string()];
        let (next, base, moved, existed) = group_into_named_folder(media, "Animation", &names, "小明.日常", &alive).unwrap();
        assert_eq!(base, "小明");
        assert_eq!(moved, 2);
        assert!(!existed);
        let map = read_folders(&next);
        let f = folders_of(&map, "Animation", &alive)[0].clone();
        assert_eq!(f.name, "小明");
        assert_eq!(f.items.len(), 2);
        // 解散保留全部媒体行
        let (dissolved, _, cnt) = dissolve_folder(&next, "Animation", &f.id, &alive).unwrap();
        assert_eq!(cnt, 2);
        assert_eq!(model::parse_media(&dissolved).len(), 3);
        assert!(read_folders(&dissolved).is_empty());
        // 再建后删除文件夹：仅移除引用的媒体行（绝不涉及磁盘原件）
        let (next2, _, _, _) = group_into_named_folder(media, "Animation", &names, "小明.日常", &alive).unwrap();
        let map2 = read_folders(&next2);
        let f2 = folders_of(&map2, "Animation", &alive)[0].clone();
        let (deleted, name, cnt2) = delete_folder(&next2, "Animation", &f2.id, &alive).unwrap();
        assert_eq!(name, "小明");
        assert_eq!(cnt2, 2);
        assert_eq!(deleted, "背景 = Background(filepath='bg')");
    }

    #[test]
    fn rename_member_syncs_folder_items() {
        let media = "a1 = Animation()\n# mw-folders: {\"Animation\":[{\"id\":\"x\",\"name\":\"组\",\"items\":[\"a1\",\"a2\"]}]}";
        let next = rename_member(media, "a1", "b1").unwrap();
        assert_eq!(read_folders(&next).get("Animation").unwrap()[0].items, vec!["b1".to_string(), "a2".to_string()]);
    }

    #[test]
    fn patch_char_cell_and_anim_value() {
        let tsv = "Name\tSubtype\tAnimation\tBubble\n小白\tdefault\tbai\tNA\n小白\t生气\tbai\tNA";
        assert_eq!(char_anim_value(tsv, "小白", "default"), "bai");
        let next = patch_char_cell(tsv, "小白", "生气", "Animation", "bai2").unwrap();
        assert_eq!(char_anim_value(&next, "小白", "生气"), "bai2");
        assert_eq!(char_anim_value(&next, "小白", "default"), "bai");
    }

    #[test]
    fn reorder_doc_media_only_moves_slots() {
        let media = "# 注释\nb = Animation()\na = Animation()\nc = Background()\n# mw-folders: {}";
        let next = reorder_doc_media(media, &["a".to_string(), "b".to_string()]).unwrap();
        assert_eq!(next, "# 注释\na = Animation()\nb = Animation()\nc = Background()\n# mw-folders: {}");
    }
}
