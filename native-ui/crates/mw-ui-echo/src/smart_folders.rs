//! 普通模式 · 智能文件夹一键整理（对齐 `frontend/js/features/echo-normal/smart-folders.js` v0.2.2）。
//!
//! 三层确定性聚类：
//! 1. 分隔符前缀（`.` 优先，`_`/`-`/`－` 回退；首段为通用词时自动剥一层取真实主体）；
//! 2. `doc.chars` 角色表名匹配（仅立绘分类启用，按长度降序保证 `水上明` 优先于 `水上`）；
//! 3. 剩余项最长公共前缀聚类。
//! 不生成仅含 1 项的零碎新文件夹；命中既有文件夹名时标记「追加已有」。
//! 预览弹窗支持改目标文件夹名、整组/逐项勾选，确认后单步原子写入（一次 Ctrl+Z 撤销）。

use super::normal_folders::{self, Folder, FolderMap};
use super::tw;
use crate::model::{self, MediaItem};
use crate::uistate::EchoUi;
use crate::widgets::{self, BtnStyle};
use egui::{Align2, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, OnceLock};

// ============================ 确定性三层聚类算法 ============================

const STOP_PREFIXES: [&str; 28] = [
    "新建", "默认", "未命名", "图片", "立绘", "背景", "音效", "音频", "音乐", "气泡", "字体", "位置", "测试", "素材", "人物", "角色",
    "bg", "se", "bgm", "sfx", "cg", "ui", "tmp", "test", "new", "img", "pic", "char",
];

fn is_stop(s: &str) -> bool {
    let low = s.to_lowercase();
    STOP_PREFIXES.iter().any(|p| *p == low)
}

fn has_cjk(s: &str) -> bool {
    s.chars().any(|ch| {
        let u = ch as u32;
        (0x4e00..=0x9fff).contains(&u) || (0x3040..=0x30ff).contains(&u) || (0xac00..=0xd7af).contains(&u)
    })
}

/// 分隔符前缀提取：优先 `.`，再 `_`/`-`/`－`；若首段是通用词且后段还有分隔符，自动剥一层。
pub fn delimiter_prefix(name: &str) -> String {
    let raw = normal_folders::normalize_folder_name(name);
    if raw.is_empty() {
        return String::new();
    }
    if let Some(dot_idx) = raw.find('.') {
        if dot_idx > 0 {
            let first = raw[..dot_idx].trim().to_string();
            let rest = raw[dot_idx + 1..].trim().to_string();
            if !first.is_empty() && is_stop(&first) && !rest.is_empty() {
                let inner = delimiter_prefix(&rest);
                if !inner.is_empty() {
                    return inner;
                }
            }
            return first;
        }
    }
    // /^([^_\-－]+)[_\-－](.+)$/
    let mut sep_at: Option<(usize, usize)> = None;
    for (idx, ch) in raw.char_indices() {
        if matches!(ch, '_' | '-' | '－') {
            sep_at = Some((idx, ch.len_utf8()));
            break;
        }
    }
    let Some((idx, sep_len)) = sep_at else { return String::new() };
    if idx == 0 {
        return String::new();
    }
    let tail = &raw[idx + sep_len..];
    if tail.is_empty() {
        return String::new();
    }
    let head = raw[..idx].trim().to_string();
    let tail = tail.trim().to_string();
    if !head.is_empty() && is_stop(&head) && !tail.is_empty() {
        let inner = delimiter_prefix(&tail);
        if !inner.is_empty() {
            return inner;
        }
    }
    head
}

fn longest_common_prefix(a: &str, b: &str) -> String {
    let mut prefix_len = 0usize;
    let mut ai = a.chars();
    let mut bi = b.chars();
    loop {
        match (ai.next(), bi.next()) {
            (Some(x), Some(y)) if x == y => prefix_len += x.len_utf8(),
            _ => break,
        }
    }
    let mut s = a[..prefix_len].to_string();
    // 去掉结尾的 [_\-－.\s\d]+
    loop {
        let Some(last) = s.chars().last() else { break };
        if matches!(last, '_' | '-' | '－' | '.' | ' ' | '\t' | '\u{3000}') || last.is_ascii_digit() {
            s.pop();
        } else {
            break;
        }
    }
    s.trim().to_string()
}

fn is_valid_cluster_prefix(prefix: &str) -> bool {
    if prefix.is_empty() {
        return false;
    }
    if is_stop(prefix) {
        return false;
    }
    let n = prefix.chars().count();
    if has_cjk(prefix) {
        n >= 2
    } else {
        n >= 3
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanGroup {
    pub key: String,
    pub name: String,
    pub existing_id: Option<String>,
    pub reason: String,
    pub members: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub groups: Vec<PlanGroup>,
    pub skipped: usize,
}

struct BucketBuilder {
    buckets: Vec<PlanGroup>,
    index: HashMap<String, usize>,
    assigned: HashSet<String>,
    existing_by_name: HashMap<String, Folder>,
}

impl BucketBuilder {
    fn has(&self, name: &str) -> bool {
        self.index.contains_key(name)
    }
    fn push(&mut self, name: &str, member: &str, reason: &str) {
        if name.is_empty() || self.assigned.contains(member) {
            return;
        }
        if let Some(&idx) = self.index.get(name) {
            self.buckets[idx].members.push(member.to_string());
            self.assigned.insert(member.to_string());
            return;
        }
        let existing_id = self.existing_by_name.get(name).map(|f| f.id.clone());
        let idx = self.buckets.len();
        self.buckets.push(PlanGroup {
            key: name.to_string(),
            name: name.to_string(),
            existing_id,
            reason: reason.to_string(),
            members: vec![member.to_string()],
        });
        self.index.insert(name.to_string(), idx);
        self.assigned.insert(member.to_string());
    }
}

/// 计算智能整理方案（仅分析当前分类尚未归入任何文件夹的散落素材）。
pub fn compute_plan(media: &[MediaItem], map: &FolderMap, char_names: &[String], type_key: &str) -> Plan {
    let Some(ed) = model::editor(type_key) else { return Plan::default() };
    if ed.types.is_empty() {
        return Plan::default();
    }
    let alive: HashSet<String> = media.iter().map(|m| m.name.clone()).collect();
    let existing_folders = normal_folders::folders_of(map, type_key, &alive);
    let existing_by_name: HashMap<String, Folder> = existing_folders.iter().map(|f| (f.name.clone(), f.clone())).collect();
    let mut grouped_already: HashSet<String> = HashSet::new();
    for f in &existing_folders {
        for nm in &f.items {
            grouped_already.insert(nm.clone());
        }
    }
    let loose: Vec<String> = media
        .iter()
        .filter(|m| ed.types.contains(&m.kind.as_str()) && !grouped_already.contains(&m.name))
        .map(|m| m.name.clone())
        .collect();
    if loose.is_empty() {
        return Plan::default();
    }
    let mut builder = BucketBuilder { buckets: Vec::new(), index: HashMap::new(), assigned: HashSet::new(), existing_by_name: existing_by_name.clone() };

    // 第一层：明确分隔符前缀（`.` 优先，其次 `_` / `-` / `－`）
    let mut tier1_of: HashMap<String, String> = HashMap::new();
    let mut tier1_counts: HashMap<String, usize> = HashMap::new();
    for nm in &loose {
        let pre = delimiter_prefix(nm);
        if !pre.is_empty() && !is_stop(&pre) {
            tier1_of.insert(nm.clone(), pre.clone());
            *tier1_counts.entry(pre).or_insert(0) += 1;
        }
    }
    for nm in &loose {
        let Some(pre) = tier1_of.get(nm) else { continue };
        let has_existing = existing_by_name.contains_key(pre);
        if has_existing || tier1_counts.get(pre).copied().unwrap_or(0) >= 2 {
            builder.push(pre, nm, if has_existing { "匹配已有文件夹" } else { "分隔符前缀" });
        }
    }
    // 无分隔符的本体名：匹配已有文件夹 / 与候选前缀合并 / 恰好一个带分隔符同名前缀凑组
    for nm in &loose {
        if builder.assigned.contains(nm) {
            continue;
        }
        if existing_by_name.contains_key(nm) {
            builder.push(nm, nm, "匹配已有文件夹");
        } else if builder.has(nm) {
            builder.push(nm, nm, "本体与差分同组");
        } else if tier1_counts.get(nm).copied().unwrap_or(0) >= 1 {
            builder.push(nm, nm, "本体与差分同组");
            let others: Vec<String> = loose.iter().filter(|o| !builder.assigned.contains(*o) && tier1_of.get(*o) == Some(nm)).cloned().collect();
            for other in others {
                builder.push(nm, &other, "分隔符前缀");
            }
        }
    }

    // 第二层：已知角色名匹配（仅立绘页签启用；按长度降序）
    if type_key == "Animation" {
        let mut known: Vec<String> = Vec::new();
        for cn in char_names {
            let c = normal_folders::normalize_folder_name(cn);
            if !c.is_empty() && !known.contains(&c) {
                known.push(c);
            }
        }
        known.sort_by(|a, b| b.chars().count().cmp(&a.chars().count()));
        let mut char_hits: Vec<(String, Vec<String>)> = Vec::new();
        for nm in &loose {
            if builder.assigned.contains(nm) {
                continue;
            }
            let hit = known.iter().find(|cn| nm == *cn || nm.starts_with(cn.as_str()));
            let Some(hit) = hit else { continue };
            if let Some(entry) = char_hits.iter_mut().find(|(k, _)| k == hit) {
                entry.1.push(nm.clone());
            } else {
                char_hits.push((hit.clone(), vec![nm.clone()]));
            }
        }
        for (cn, list) in char_hits {
            if existing_by_name.contains_key(&cn) || builder.has(&cn) || list.len() >= 2 {
                let reason = if existing_by_name.contains_key(&cn) { "匹配已有文件夹" } else { "匹配角色表" };
                for nm in list {
                    builder.push(&cn, &nm, reason);
                }
            }
        }
    }

    // 第三层：剩余散落项的最长公共前缀聚类
    let remaining: Vec<String> = loose.iter().filter(|nm| !builder.assigned.contains(*nm)).cloned().collect();
    let mut candidate_prefixes: Vec<String> = Vec::new();
    for i in 0..remaining.len() {
        for j in (i + 1)..remaining.len() {
            let lcp = longest_common_prefix(&remaining[i], &remaining[j]);
            if is_valid_cluster_prefix(&lcp) && !candidate_prefixes.contains(&lcp) {
                candidate_prefixes.push(lcp);
            }
        }
    }
    candidate_prefixes.sort_by(|a, b| b.chars().count().cmp(&a.chars().count()));
    for pre in &candidate_prefixes {
        let matched: Vec<String> = remaining
            .iter()
            .filter(|nm| !builder.assigned.contains(*nm) && nm.starts_with(pre.as_str()))
            .cloned()
            .collect();
        if existing_by_name.contains_key(pre) || matched.len() >= 2 {
            let reason = if existing_by_name.contains_key(pre) { "匹配已有文件夹" } else { "相似前缀" };
            for nm in matched {
                builder.push(pre, &nm, reason);
            }
        }
    }

    let mut groups: Vec<PlanGroup> = builder
        .buckets
        .into_iter()
        .filter(|b| b.existing_id.is_some() || b.members.len() >= 2)
        .collect();
    groups.sort_by(|a, b| {
        match (a.existing_id.is_some(), b.existing_id.is_some()) {
            (true, false) => return std::cmp::Ordering::Less,
            (false, true) => return std::cmp::Ordering::Greater,
            _ => {}
        }
        if a.members.len() != b.members.len() {
            return b.members.len().cmp(&a.members.len());
        }
        // Web 用 localeCompare('zh-Hans-CN')；原生离线无 ICU，退化为码点序（已知差异）。
        a.name.cmp(&b.name)
    });
    let total_grouped: usize = groups.iter().map(|g| g.members.len()).sum();
    let skipped = loose.len().saturating_sub(total_grouped);
    Plan { groups, skipped }
}

#[derive(Clone, Debug)]
pub struct ChosenGroup {
    pub name: String,
    pub existing_id: Option<String>,
    pub members: Vec<String>,
}

/// 原子应用智能整理方案（单步 apply_doc_edit → 一次 Ctrl+Z 完整撤销）。
pub fn apply_plan(st: &mut AppState, es: &mut EchoUi, type_key: &str, chosen: &[ChosenGroup]) -> (usize, usize) {
    let Some(doc) = st.doc_raw.as_ref() else { return (0, 0) };
    let media = doc.get("media").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let mut map = normal_folders::read_folders(&media);
    let mut valid: Vec<(String, Option<String>, Vec<String>)> = Vec::new();
    for g in chosen {
        let name = normal_folders::normalize_folder_name(&g.name);
        let mut members: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for m in &g.members {
            if !m.is_empty() && seen.insert(m.clone()) {
                members.push(m.clone());
            }
        }
        if name.is_empty() || members.is_empty() {
            continue;
        }
        valid.push((name, g.existing_id.clone(), members));
    }
    if valid.is_empty() {
        return (0, 0);
    }
    let mut folder_count = 0usize;
    let mut item_count = 0usize;
    for (name, existing_id, members) in valid {
        let list = map.list_mut(type_key);
        let mut target_idx: Option<usize> = None;
        if let Some(eid) = &existing_id {
            target_idx = list.iter().position(|f| &f.id == eid);
        }
        if target_idx.is_none() {
            target_idx = list.iter().position(|f| f.name == name);
        }
        if target_idx.is_none() {
            list.push(Folder { id: normal_folders::new_folder_id(), name: name.clone(), items: Vec::new() });
            target_idx = Some(list.len() - 1);
        }
        let ti = target_idx.unwrap_or(0);
        let move_set: HashSet<String> = members.iter().cloned().collect();
        for f in list.iter_mut() {
            f.items.retain(|nm| !move_set.contains(nm));
        }
        {
            let target = &mut list[ti];
            for nm in &members {
                if !target.items.contains(nm) {
                    target.items.push(nm.clone());
                }
            }
        }
        folder_count += 1;
        item_count += members.len();
    }
    let next = normal_folders::write_folders(&media, &map);
    normal_folders::apply_doc_edit(st, es, Some(&next), None, None, "智能整理文件夹");
    normal_folders::after_smart_apply(es);
    (folder_count, item_count)
}

// ============================ 预览弹窗状态 ============================

#[derive(Clone, Debug)]
pub struct SmartState {
    pub type_key: String,
    pub ed_label: String,
    pub groups: Vec<PlanGroup>,
    pub skipped: usize,
    pub names: Vec<String>,
    pub use_member: Vec<Vec<bool>>,
    pub scroll: f32,
}

fn state() -> &'static Mutex<Option<SmartState>> {
    static S: OnceLock<Mutex<Option<SmartState>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(None))
}

fn lock_state() -> MutexGuard<'static, Option<SmartState>> {
    state().lock().unwrap_or_else(|e| e.into_inner())
}

pub fn is_open() -> bool {
    lock_state().is_some()
}

pub fn reset() {
    *lock_state() = None;
}

pub fn open(st: &mut AppState, es: &EchoUi, type_key: &str) {
    let Some(doc) = st.doc_raw.as_ref() else {
        st.toast(ToastLevel::Warn, "请先打开工程");
        return;
    };
    let media_text = doc.get("media").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let media = model::parse_media(&media_text);
    let map = normal_folders::read_folders(&media_text);
    let chars = doc.get("chars").and_then(|v| v.as_str()).unwrap_or("");
    let mut char_names: Vec<String> = model::parse_chars(chars).into_iter().map(|g| g.name).filter(|n| !n.trim().is_empty()).collect();
    if let Some(p) = doc.get("portraits").and_then(|v| v.as_object()) {
        for k in p.keys() {
            if !char_names.contains(k) {
                char_names.push(k.clone());
            }
        }
    }
    let _ = es;
    let plan = compute_plan(&media, &map, &char_names, type_key);
    if plan.groups.is_empty() {
        st.toast(ToastLevel::Success, "没有可自动归类的素材（需要至少 2 个相似命名或匹配已有文件夹）");
        return;
    }
    let ed_label = model::editor(type_key).map(|e| e.zh.to_string()).unwrap_or_else(|| type_key.to_string());
    let names: Vec<String> = plan.groups.iter().map(|g| g.name.clone()).collect();
    let use_member: Vec<Vec<bool>> = plan.groups.iter().map(|g| vec![true; g.members.len()]).collect();
    *lock_state() = Some(SmartState { type_key: type_key.to_string(), ed_label, groups: plan.groups, skipped: plan.skipped, names, use_member, scroll: 0.0 });
}

fn box_state(flags: &[bool]) -> u8 {
    let on = flags.iter().filter(|b| **b).count();
    if on == 0 {
        0
    } else if on == flags.len() {
        1
    } else {
        2
    }
}

fn draw_tri_box(ui: &Ui, t: &Tokens, r: Rect, state: u8) {
    let p = ui.painter().with_clip_rect(ui.clip_rect());
    let bg = if state > 0 { t.solid } else { t.bg_raised };
    p.rect_filled(r, 2.0, bg);
    p.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, t.btn_edge));
    if state == 1 {
        widgets::draw_icon(&p, Rect::from_center_size(r.center(), Vec2::splat(11.0)), widgets::Icon::Check, t.fg_on_accent);
    } else if state == 2 {
        p.rect_filled(Rect::from_center_size(r.center(), Vec2::new(r.width() * 0.5, 2.0)), 0.0, t.fg_on_accent);
    }
}

/// 绘制智能整理预览弹窗（由 `normal_folders::draw_overlays` 调用）。
pub fn draw_overlay(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, full: Rect) {
    let esc = ui.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Escape, pressed: true, .. })));
    if esc {
        reset();
        return;
    }
    let sw_taken = { lock_state().take() };
    let Some(mut sw) = sw_taken else { return };
    let _blocker = ui.interact(full, ui.id().with("wb-sf-blk"), Sense::click());
    let title = format!("智能整理文件夹 · {}", sw.ed_label);
    let (close, _, body, foot) = super::normal_edit::modal_frame(ui, t, full, &title, "wb-smart", 720.0, 560.0);
    if close {
        return;
    }
    let note = if sw.skipped > 0 {
        format!("仅处理未分组的{}；另有 {} 个孤立项保持原样。应用后可一键 Ctrl+Z 撤销。", sw.ed_label, sw.skipped)
    } else {
        format!("仅处理未分组的{}；不会改动你已手工整理好的文件夹。应用后可一键 Ctrl+Z 撤销。", sw.ed_label)
    };
    widgets::draw_wrapped(ui, body, body.min, body.width(), &note, 12.0, t.fg2, 18.0);
    let list = Rect::from_min_max(Pos2::new(body.left(), body.top() + 36.0), body.max);
    let has_scroll = {
        // 预计算内容高度（决定是否保留滚动条宽度）
        let reserve = 10.0_f32;
        let row_w = list.width() - reserve;
        let chips_w = (row_w - 32.0 - 10.0).max(80.0);
        let mut total = 0.0_f32;
        for gi in 0..sw.groups.len() {
            let members = &sw.groups[gi].members;
            let mut chip_rows = 1usize;
            let mut x = 0.0_f32;
            for nm in members {
                let cw = (22.0 + tw(ui, nm, 11.0) + 14.0).min(220.0);
                if x > 0.0 && x + cw > chips_w {
                    chip_rows += 1;
                    x = 0.0;
                }
                x += cw + 4.0;
            }
            let chips_h = if members.is_empty() { 0.0 } else { chip_rows as f32 * 20.0 + (chip_rows as f32 - 1.0) * 4.0 + 6.0 };
            total += 8.0 + 30.0 + chips_h + 10.0 + 8.0;
        }
        total > list.height()
    };
    let reserve = if has_scroll { 10.0 } else { 0.0 };
    let row_w = list.width() - reserve;
    let chips_w = (row_w - 32.0 - 10.0).max(80.0);
    let mut row_heights: Vec<f32> = Vec::with_capacity(sw.groups.len());
    for g in &sw.groups {
        let mut chip_rows = 1usize;
        let mut x = 0.0_f32;
        for nm in &g.members {
            let cw = (22.0 + tw(ui, nm, 11.0) + 14.0).min(220.0);
            if x > 0.0 && x + cw > chips_w {
                chip_rows += 1;
                x = 0.0;
            }
            x += cw + 4.0;
        }
        let chips_h = if g.members.is_empty() { 0.0 } else { chip_rows as f32 * 20.0 + (chip_rows as f32 - 1.0) * 4.0 + 6.0 };
        row_heights.push(8.0 + 30.0 + chips_h + 10.0);
    }
    let content_h: f32 = row_heights.iter().sum::<f32>() + row_heights.len().saturating_sub(1) as f32 * 8.0 + 4.0;
    let pointer = ui.input(|i| i.pointer.interact_pos());
    if pointer.map(|p| list.contains(p)).unwrap_or(false) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy != 0.0 {
            sw.scroll -= dy;
        }
    }
    let max_scroll = (content_h - list.height()).max(0.0);
    sw.scroll = sw.scroll.clamp(0.0, max_scroll);

    let old_clip = ui.clip_rect();
    ui.set_clip_rect(list);
    let mut y = list.top() + 2.0 - sw.scroll;
    for gi in 0..sw.groups.len() {
        let row_h = row_heights[gi];
        let row = Rect::from_min_size(Pos2::new(list.left(), y), Vec2::new(row_w, row_h));
        if row.bottom() < list.top() - 2.0 || row.top() > list.bottom() + 2.0 {
            y += row_h + 8.0;
            continue;
        }
        {
            let p = ui.painter().with_clip_rect(list);
            p.rect_filled(row, 3.0, t.bg_sunken);
            p.rect_stroke(row.shrink(0.5), 3.0, Stroke::new(1.0, t.line1));
        }
        let head_y = row.top() + 8.0;
        let head_h = 30.0_f32;
        let cy = head_y + head_h * 0.5;
        // 整组复选框
        let grp_rect = Rect::from_min_size(Pos2::new(row.left() + 10.0, cy - 8.0), Vec2::splat(16.0));
        let grp_state = box_state(&sw.use_member[gi]);
        let grp_resp = ui.interact(grp_rect, ui.id().with(("wb-sf-grp", gi)), Sense::click());
        draw_tri_box(ui, t, grp_rect, grp_state);
        if grp_resp.clicked() {
            let all_on = sw.use_member[gi].iter().all(|b| *b);
            for b in sw.use_member[gi].iter_mut() {
                *b = !all_on;
            }
        }
        {
            let p = ui.painter().with_clip_rect(list);
            crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(row.left() + 40.0, cy), Vec2::splat(14.0)), "folder", t.accent_ink, 1.85);
        }
        let badge = if sw.groups[gi].existing_id.is_some() { "追加已有" } else { "新建" };
        let badge_w = tw(ui, badge, 11.0) + 12.0;
        let meta = format!("{} · {} 项", sw.groups[gi].reason, sw.groups[gi].members.len());
        let meta_w = tw(ui, &meta, 11.0) + 6.0;
        let name_l = row.left() + 54.0;
        let name_r = (row.right() - 10.0 - meta_w - badge_w - 10.0).max(name_l + 80.0);
        let name_rect = Rect::from_min_size(Pos2::new(name_l, cy - 13.0), Vec2::new((name_r - name_l).max(80.0), 26.0));
        widgets::text_input(ui, t, name_rect, ("wb-sf-name", gi), &mut sw.names[gi], "文件夹名称");
        let badge_r = Rect::from_min_size(Pos2::new(name_rect.right() + 6.0, cy - 9.0), Vec2::new(badge_w, 18.0));
        {
            let p = ui.painter().with_clip_rect(list);
            if sw.groups[gi].existing_id.is_some() {
                p.rect_filled(badge_r, 9.0, t.bg_raised);
                p.rect_stroke(badge_r.shrink(0.5), 9.0, Stroke::new(1.0, t.line2));
            } else {
                p.rect_filled(badge_r, 9.0, t.accent_soft);
            }
        }
        widgets::draw_text(ui, list, badge_r, badge, 11.0, if sw.groups[gi].existing_id.is_some() { t.fg2 } else { t.accent_ink }, Align2::CENTER_CENTER);
        widgets::draw_text(ui, list, Rect::from_min_max(Pos2::new(badge_r.right() + 6.0, head_y), Pos2::new(row.right() - 10.0, head_y + head_h)), &meta, 11.0, t.fg3, Align2::RIGHT_CENTER);
        // 成员 chips（可逐项勾选）
        let mut cx = row.left() + 32.0;
        let mut cyy = head_y + head_h + 2.0;
        let chip_members: Vec<String> = sw.groups[gi].members.clone();
        for (mi, nm) in chip_members.iter().enumerate() {
            let cw = (22.0 + tw(ui, nm, 11.0) + 14.0).min(220.0);
            if cx > row.left() + 32.0 && cx + cw > row.left() + 32.0 + chips_w {
                cx = row.left() + 32.0;
                cyy += 24.0;
            }
            let cr = Rect::from_min_size(Pos2::new(cx, cyy), Vec2::new(cw, 20.0));
            let on = *sw.use_member.get(gi).and_then(|v| v.get(mi)).unwrap_or(&false);
            let resp = ui.interact(cr, ui.id().with(("wb-sf-chip", gi, mi, nm.as_str())), Sense::click());
            let hovered = resp.hovered() || pointer.map(|p| cr.contains(p)).unwrap_or(false);
            {
                let p = ui.painter().with_clip_rect(list);
                p.rect_filled(cr, 2.0, if on { t.accent_soft } else { t.bg_raised });
                p.rect_stroke(cr.shrink(0.5), 2.0, Stroke::new(1.0, if on { t.accent_line } else if hovered { t.accent } else { t.line1 }));
            }
            let box_r = Rect::from_center_size(Pos2::new(cr.left() + 10.0, cr.center().y), Vec2::splat(12.0));
            let old_clip2 = ui.clip_rect();
            ui.set_clip_rect(list);
            draw_tri_box(ui, t, box_r, if on { 1 } else { 0 });
            ui.set_clip_rect(old_clip2);
            widgets::draw_text_fit(ui, list, Rect::from_min_max(Pos2::new(cr.left() + 20.0, cr.top()), Pos2::new(cr.right() - 6.0, cr.bottom())), nm, 11.0, t.fg2, Align2::LEFT_CENTER);
            if resp.clicked() {
                if let Some(flags) = sw.use_member.get_mut(gi) {
                    if let Some(slot) = flags.get_mut(mi) {
                        *slot = !*slot;
                    }
                }
            }
            cx += cw + 4.0;
        }
        y += row_h + 8.0;
    }
    ui.set_clip_rect(old_clip);
    if has_scroll {
        let track = Rect::from_min_size(Pos2::new(list.right() - 5.0, list.top()), Vec2::new(4.0, list.height()));
        let p = ui.painter().with_clip_rect(list);
        p.rect_filled(track, 2.0, t.bg_sunken);
        let th = (list.height() / content_h * list.height()).max(24.0);
        let ty = list.top() + (sw.scroll / max_scroll.max(1.0)) * (list.height() - th);
        p.rect_filled(Rect::from_min_size(Pos2::new(track.left(), ty), Vec2::new(track.width(), th)), 2.0, t.line2);
    }

    // 汇总 + 按钮
    let mut gc = 0usize;
    let mut ic = 0usize;
    for gi in 0..sw.groups.len() {
        let on = sw.use_member.get(gi).map(|v| v.iter().filter(|b| **b).count()).unwrap_or(0);
        if on > 0 {
            gc += 1;
            ic += on;
        }
    }
    let apply_label = if gc > 0 { format!("应用（{} 组 · {} 项）", gc, ic) } else { "应用整理".to_string() };
    let cancel_r = Rect::from_min_size(Pos2::new(foot.right() - 230.0, foot.top() + 4.0), Vec2::new(100.0, 28.0));
    let mut cancel = false;
    let mut apply = false;
    if widgets::button_ex(ui, "wb-sf-cancel", cancel_r, "取消", BtnStyle::Secondary, t, true, Some(12.0)).clicked() {
        cancel = true;
    }
    let ok_r = Rect::from_min_size(Pos2::new(foot.right() - 120.0, foot.top() + 4.0), Vec2::new(120.0, 28.0));
    if widgets::button_ex(ui, "wb-sf-apply", ok_r, &apply_label, BtnStyle::Primary, t, gc > 0, Some(12.0)).clicked() && gc > 0 {
        apply = true;
    }
    if cancel {
        return;
    }
    if apply {
        let mut chosen: Vec<ChosenGroup> = Vec::new();
        for gi in 0..sw.groups.len() {
            let g = &sw.groups[gi];
            let flags = &sw.use_member[gi];
            let members: Vec<String> = g.members.iter().enumerate().filter(|(mi, _)| *flags.get(*mi).unwrap_or(&false)).map(|(_, n)| n.clone()).collect();
            if members.is_empty() {
                continue;
            }
            let mut next_name = normal_folders::normalize_folder_name(&sw.names[gi]);
            if next_name.is_empty() {
                next_name = g.name.clone();
            }
            let existing_id = if next_name == g.name { g.existing_id.clone() } else { None };
            chosen.push(ChosenGroup { name: next_name, existing_id, members });
        }
        let type_key = sw.type_key.clone();
        let (folder_count, item_count) = apply_plan(st, es, &type_key, &chosen);
        if folder_count > 0 {
            st.toast(ToastLevel::Success, &format!("已智能整理 {} 个文件夹，归入 {} 项（可 Ctrl+Z 撤销）", folder_count, item_count));
        }
        return;
    }
    *lock_state() = Some(sw);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, kind: &str) -> MediaItem {
        MediaItem { name: name.to_string(), kind: kind.to_string(), args: Vec::new() }
    }

    #[test]
    fn delimiter_prefix_and_stop_stripping() {
        assert_eq!(delimiter_prefix("小明.日常"), "小明");
        assert_eq!(delimiter_prefix("阿丽塔_恐惧"), "阿丽塔");
        assert_eq!(delimiter_prefix("阿丽塔-笑"), "阿丽塔");
        // 通用外层剥一层：后段无分隔符时保持与 Web 一致退回外层原词
        assert_eq!(delimiter_prefix("bg.教室"), "bg");
        assert_eq!(delimiter_prefix("bg.小明.笑"), "小明");
        assert_eq!(delimiter_prefix("立绘_小明_笑"), "小明");
        assert_eq!(delimiter_prefix("plain"), "");
    }

    #[test]
    fn longest_common_prefix_trims_trailing_digits_and_seps() {
        assert_eq!(longest_common_prefix("侦探高兴", "侦探悲伤"), "侦探");
        assert_eq!(longest_common_prefix("hero_01", "hero_02"), "hero");
        assert_eq!(longest_common_prefix("abc", "xyz"), "");
    }

    #[test]
    fn compute_plan_three_tiers_no_singleton_groups() {
        let media = vec![
            item("小明.日常", "Animation"),
            item("小明.笑", "Animation"),
            item("阿丽塔_恐惧", "Animation"),
            item("阿丽塔_愤怒", "Animation"),
            item("水上明-高兴", "Animation"),
            item("水上明-悲伤", "Animation"),
            item("侦探高兴", "Animation"),
            item("侦探悲伤", "Animation"),
            item("孤零零", "Animation"),
        ];
        let map = FolderMap::default();
        let chars = vec!["水上明".to_string()];
        let plan = compute_plan(&media, &map, &chars, "Animation");
        let names: Vec<&str> = plan.groups.iter().map(|g| g.name.as_str()).collect();
        assert!(names.contains(&"小明"), "{names:?}");
        assert!(names.contains(&"阿丽塔"), "{names:?}");
        assert!(names.contains(&"水上明"), "{names:?}");
        assert!(names.contains(&"侦探"), "{names:?}");
        for g in &plan.groups {
            assert!(g.members.len() >= 2 || g.existing_id.is_some(), "不应生成单条文件夹: {g:?}");
        }
        assert_eq!(plan.skipped, 1);
    }

    #[test]
    fn compute_plan_marks_existing_folder_as_append() {
        let media_text = "小明.日常 = Animation()\n小明.笑 = Animation()\n# mw-folders: {\"Animation\":[{\"id\":\"f1\",\"name\":\"小明\",\"items\":[]}]}";
        let media = model::parse_media(media_text);
        let map = normal_folders::read_folders(media_text);
        let plan = compute_plan(&media, &map, &[], "Animation");
        assert_eq!(plan.groups.len(), 1);
        assert_eq!(plan.groups[0].existing_id.as_deref(), Some("f1"));
        assert_eq!(plan.groups[0].reason, "匹配已有文件夹");
    }
}
