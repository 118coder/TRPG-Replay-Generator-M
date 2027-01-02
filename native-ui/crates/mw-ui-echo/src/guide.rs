//! 引导与文档（整窗 `#guideView`）：接入完整离线手册（81 篇文档 + 28 词条 + 19 课 + 57 UI 案例）。
//! - 首页：Hero + 两栏目录（教程 / 其他，按 `catalog.json` / `ui.json` 顺序），点卷名进入该卷目录
//! - 阅读页：左侧「完整目录」树（可折叠卷组、232px）+ 中间正文（富文本 Markdown）+ 右侧词条卡与跟练课栏
//! - 搜索：标题/摘要/正文全文检索，标题命中排前，回车或点击打开；支持上一条/下一条、本页目录跳转、悬停词条释义

#[path = "guide_data.rs"]
pub mod guide_data;
#[path = "guide_md.rs"]
pub mod guide_md;

#[path = "guide_more.rs"]
mod guide_more;

use egui::{Align2, Key, Modifiers, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::{alpha, Tokens};
use std::collections::HashSet;

use crate::widgets::{self, BtnStyle, Icon};

const KEY_LOCAL: &str = "guide_local_v2";

#[derive(Clone)]
pub struct GuideLocal {
    /// home | volume | doc | search
    pub view: String,
    pub volume_id: String,
    pub scroll: f32,
    pub tree_scroll: f32,
    pub right_scroll: f32,
    pub collapsed: HashSet<String>,
    pub search_pick: usize,
    pub last_query: String,
    pub last_st_selected: Option<usize>,
    pub lightbox: Option<String>,
    pub history: Vec<(String, String)>,
    pub h_index: usize,
    pub narrow_right: bool,
    pub narrow_left: bool,
    pub right_tab: usize,
    pub lb_actual: bool,
    pub pending_scroll_off: Option<f32>,
}

impl Default for GuideLocal {
    fn default() -> Self {
        Self {
            view: "home".to_string(),
            volume_id: String::new(),
            scroll: 0.0,
            tree_scroll: 0.0,
            right_scroll: 0.0,
            collapsed: HashSet::new(),
            search_pick: 0,
            last_query: String::new(),
            last_st_selected: None,
            lightbox: None,
            history: vec![("home".to_string(), String::new())],
            h_index: 0,
            narrow_right: false,
            narrow_left: false,
            right_tab: 0,
            lb_actual: false,
            pending_scroll_off: None,
        }
    }
}

/// 全文检索（标题权重最高，其次摘要、正文；多关键词 AND 匹配）。返回按相关度排序的 ENTRIES 下标。
pub fn search_entries(query: &str) -> Vec<usize> {
    search_scored(query).into_iter().map(|(i, _, _)| i).collect()
}

/// 返回 `(entry_idx, score, snippet)` 列表。
pub fn search_scored(query: &str) -> Vec<(usize, i32, String)> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let tokens: Vec<&str> = q.split_whitespace().filter(|s| !s.is_empty()).collect();
    let mut out: Vec<(usize, i32, String)> = Vec::new();
    for (i, e) in guide_data::ENTRIES.iter().enumerate() {
        let title_l = e.title.to_lowercase();
        let sum_l = e.summary.to_lowercase();
        let body_l = e.body.to_lowercase();
        let vol_l = e.vol.to_lowercase();
        let mut ok = true;
        let mut score = 0i32;
        for t in &tokens {
            let in_t = title_l.contains(t);
            let in_s = sum_l.contains(t);
            let in_b = body_l.contains(t);
            let in_v = vol_l.contains(t);
            if !(in_t || in_s || in_b || in_v) {
                ok = false;
                break;
            }
            if in_t {
                score += 60;
            }
            if in_s {
                score += 20;
            }
            if in_b {
                score += 4;
            }
        }
        if ok {
            if title_l == q {
                score += 500;
            } else if title_l.starts_with(&q) {
                score += 260;
            } else if title_l.contains(&q) {
                score += 150;
            }
            // 摘要片段
            let snippet = make_snippet(&e.body, &tokens, &e.summary);
            out.push((i, score, snippet));
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

fn make_snippet(body: &str, tokens: &[&str], summary: &str) -> String {
    let plain: String = body
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with("![") && !l.starts_with("|---") && !l.starts_with("```"))
        .collect::<Vec<_>>()
        .join(" ")
        .replace("**", "")
        .replace('`', "");
    let low = plain.to_lowercase();
    for t in tokens {
        if let Some(pos) = low.find(t) {
            let start = plain[..pos].char_indices().rev().nth(24).map(|(i, _)| i).unwrap_or(0);
            let end = (pos + 90).min(plain.len());
            let end = plain.floor_char_boundary(end);
            let prefix = if start > 0 { "…" } else { "" };
            let suffix = if end < plain.len() { "…" } else { "" };
            return format!("{prefix}{}{suffix}", &plain[start..end]);
        }
    }
    summary.to_string()
}

pub(crate) fn push_history(loc: &mut GuideLocal, view: &str, param: &str) {
    if loc.h_index + 1 < loc.history.len() {
        loc.history.truncate(loc.h_index + 1);
    }
    loc.history.push((view.to_string(), param.to_string()));
    loc.h_index = loc.history.len() - 1;
}

pub(crate) fn open_doc(ui: &mut Ui, st: &mut AppState, loc: &mut GuideLocal, idx: usize, push: bool) {
    if idx >= guide_data::ENTRIES.len() {
        return;
    }
    st.guide.selected = Some(idx);
    loc.view = "doc".to_string();
    loc.scroll = 0.0;
    loc.narrow_right = false;
    if push {
        push_history(loc, "doc", &guide_data::ENTRIES[idx].id);
    }
    st.guide.left_open = true;
    let _ = ui;
}

pub(crate) fn open_volume(st: &mut AppState, loc: &mut GuideLocal, vol: &str, push: bool) {
    st.guide.selected = None;
    loc.view = "volume".to_string();
    loc.volume_id = vol.to_string();
    loc.scroll = 0.0;
    loc.narrow_right = false;
    if push {
        push_history(loc, "volume", vol);
    }
}

pub(crate) fn go_home_view(st: &mut AppState, loc: &mut GuideLocal, push: bool) {
    st.guide.selected = None;
    loc.view = "home".to_string();
    loc.volume_id.clear();
    loc.scroll = 0.0;
    loc.narrow_right = false;
    if push {
        push_history(loc, "home", "");
    }
}

pub(crate) fn handle_link(ui: &mut Ui, st: &mut AppState, loc: &mut GuideLocal, target: &str) {
    let u = target.trim();
    if u.is_empty() {
        return;
    }
    if u == "home" {
        go_home_view(st, loc, true);
        return;
    }
    if let Some(anchor) = u.strip_prefix("anchor:") {
        let label = anchor.replace('-', " ");
        st.guide.query = label.clone();
        loc.view = "search".to_string();
        loc.scroll = 0.0;
        return;
    }
    // Relative path or direct id lookup
    let clean = u.trim_start_matches("./");
    if let Some(idx) = guide_data::find_by_id(clean) {
        open_doc(ui, st, loc, idx, true);
        return;
    }
    if let Some(tid) = u.strip_prefix("term:") {
        let full = format!("term:{tid}");
        if let Some(idx) = guide_data::find_by_id(&full) {
            open_doc(ui, st, loc, idx, true);
            return;
        }
    }
    if let Some((p, anch)) = clean.split_once('#') {
        let full_doc = guide_data::find_by_id(p);
        let term_id = format!("term:{}", p.trim_start_matches("term:"));
        if let Some(idx) = full_doc.or_else(|| guide_data::find_by_id(&term_id)) {
            open_doc(ui, st, loc, idx, true);
            let _ = anch;
            return;
        }
    }
    // 可能在子目录相对链接：用文件名后缀在 ENTRIES 里匹配
    let fname = clean.rsplit('/').next().unwrap_or(clean).trim_end_matches(".md");
    for (i, e) in guide_data::ENTRIES.iter().enumerate() {
        if e.id.ends_with(&format!("/{fname}")) || e.id == fname {
            open_doc(ui, st, loc, i, true);
            return;
        }
    }
    st.toast(ToastLevel::Info, &format!("相关条目：{u}"));
}

pub fn draw(ui: &mut Ui, st: &mut AppState, t: &Tokens) {
    guide_md::clear_hover_card();
    let area = ui.max_rect();
    let clip = ui.clip_rect();
    let w = area.width();
    let compact_top = w <= 720.0;

    let mut loc = widgets::load_state(ui, KEY_LOCAL, GuideLocal::default);
    static INIT_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !INIT_DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        if let Ok(target) = std::env::var("MW_GUIDE_OPEN") {
            let t_trim = target.trim();
            if t_trim != "home" {
                if let Some(idx) = guide_data::find_by_id(t_trim) {
                    st.guide.selected = Some(idx);
                    loc.last_st_selected = Some(idx);
                    loc.view = "doc".to_string();
                } else {
                    st.guide.query = t_trim.to_string();
                    loc.view = "search".to_string();
                    loc.last_query = t_trim.to_string();
                }
            }
        }
    }

    // 外部（如测试/命令）直接设置 st.guide.selected 时同步视图
    if st.guide.selected != loc.last_st_selected {
        if let Some(idx) = st.guide.selected {
            if idx < guide_data::ENTRIES.len() {
                loc.view = "doc".to_string();
                loc.scroll = 0.0;
            }
        }
        loc.last_st_selected = st.guide.selected;
    }

    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(area, 0.0, t.bg_surface);

    // ---------- 顶栏 40px（对齐 Web .mg-top，v0.2.1 统一顶栏高度）----------
    let top_h = 40.0_f32.min(area.height() * 0.2);
    let top = Rect::from_min_size(area.min, Vec2::new(area.width(), top_h));
    p.rect_filled(top, 0.0, t.bg_surface);
    p.line_segment([Pos2::new(top.left(), top.bottom() - 0.5), Pos2::new(top.right(), top.bottom() - 0.5)], Stroke::new(1.0, t.line1));

    // 品牌块（点回手册首页）
    let brand_w = if compact_top { 0.0 } else { 190.0 };
    if brand_w > 0.0 {
        let br = Rect::from_min_size(Pos2::new(top.left() + 16.0, top.top() + 6.0), Vec2::new(brand_w, top_h - 12.0));
        let r = ui.interact(br, ui.id().with("guide-brand-home"), Sense::click());
        if r.hovered() {
            ui.painter().with_clip_rect(clip).rect_filled(br, 2.0, t.hover);
        }
        let ic = Rect::from_min_size(Pos2::new(br.left() + 4.0, br.center().y - 13.0), Vec2::splat(26.0));
        ui.painter().with_clip_rect(clip).rect_filled(ic, 2.0, t.accent);
        widgets::draw_icon(&ui.painter().with_clip_rect(clip), ic.shrink(7.0), Icon::Book, t.fg_on_accent);
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(ic.right() + 10.0, br.top() + 2.0), Pos2::new(br.right(), br.top() + 22.0)), guide_data::CATALOG_TITLE, 14.0, t.fg1, Align2::LEFT_CENTER);
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(ic.right() + 10.0, br.top() + 22.0), Pos2::new(br.right(), br.bottom() - 2.0)), "内置离线文档中心", 11.0, t.fg3, Align2::LEFT_CENTER);
        if r.clicked() {
            go_home_view(st, &mut loc, true);
        }
    }

    // 右侧动作区（从右往左排：返回摸工坊、前进、后退、自由练习、左右栏开关）
    let mut rx = top.right() - 16.0;
    let exit_w = if compact_top { 74.0 } else { 102.0 };
    let exit_r = Rect::from_min_size(Pos2::new(rx - exit_w, top.center().y - 14.0), Vec2::new(exit_w, 28.0));
    if widgets::button_ex(ui, "guide-exit", exit_r, "返回摸工坊", BtnStyle::Secondary, t, true, Some(12.0)).clicked() {
        st.go_home();
    }
    rx = exit_r.left() - 6.0;

    let fwd_r = Rect::from_min_size(Pos2::new(rx - 28.0, top.center().y - 14.0), Vec2::splat(28.0));
    let fwd_ok = loc.h_index + 1 < loc.history.len();
    if widgets::button_ex(ui, "guide-fwd", fwd_r, "→", BtnStyle::Ghost, t, fwd_ok, Some(14.0)).clicked() && fwd_ok {
        loc.h_index += 1;
        let (v, param) = loc.history[loc.h_index].clone();
        loc.view = v.clone();
        loc.scroll = 0.0;
        if v == "doc" {
            st.guide.selected = guide_data::find_by_id(&param);
        } else if v == "volume" {
            loc.volume_id = param;
            st.guide.selected = None;
        } else {
            st.guide.selected = None;
        }
    }
    rx = fwd_r.left() - 4.0;
    let back_r = Rect::from_min_size(Pos2::new(rx - 28.0, top.center().y - 14.0), Vec2::splat(28.0));
    let back_ok = loc.h_index > 0;
    if widgets::button_ex(ui, "guide-back-hist", back_r, "←", BtnStyle::Ghost, t, back_ok, Some(14.0)).on_hover_text("返回上一页").clicked() && back_ok {
        loc.h_index -= 1;
        let (v, param) = loc.history[loc.h_index].clone();
        loc.view = v.clone();
        loc.scroll = 0.0;
        if v == "doc" {
            st.guide.selected = guide_data::find_by_id(&param);
        } else if v == "volume" {
            loc.volume_id = param;
            st.guide.selected = None;
        } else {
            st.guide.selected = None;
        }
    }
    rx = back_r.left() - 8.0;

    // 顶栏右侧统计徽标（如实显示真实接入条数）
    if !compact_top && w > 1080.0 {
        let badge = format!("{} 篇 · {} 词条 · {} 课 · {} 案例", guide_data::DOC_COUNT, guide_data::TERM_COUNT, guide_data::LESSON_COUNT, guide_data::CASE_COUNT);
        let bw = widgets::text_width(ui, &badge, 11.0) + 16.0;
        if rx - bw - 8.0 > top.left() + brand_w + 280.0 {
            let br = Rect::from_min_size(Pos2::new(rx - bw, top.center().y - 10.0), Vec2::new(bw, 20.0));
            ui.painter().with_clip_rect(clip).rect_filled(br, 10.0, t.ok_soft);
            widgets::draw_text(ui, clip, br, &badge, 11.0, t.ok_ink, Align2::CENTER_CENTER);
            rx = br.left() - 8.0;
        }
    }

    // 右栏（词条 / 跟练）切换按钮
    let in_doc_like = loc.view == "doc" || loc.view == "volume" || loc.view == "search";
    let right_btn = Rect::from_min_size(Pos2::new(rx - 64.0, top.center().y - 14.0), Vec2::new(64.0, 28.0));
    let rb_style = if (w > 1180.0 && st.guide.right_open) || loc.narrow_right { BtnStyle::Primary } else { BtnStyle::Ghost };
    if widgets::button_ex(ui, "guide-toggle-right", right_btn, "词条/课", rb_style, t, true, Some(11.5)).on_hover_text("显示 / 隐藏右侧词条与跟练栏").clicked() {
        if w > 1180.0 {
            st.guide.right_open = !st.guide.right_open;
            loc.narrow_right = false;
        } else {
            loc.narrow_right = !loc.narrow_right;
        }
    }
    rx = right_btn.left() - 6.0;
    let _ = in_doc_like;

    // 左栏目录按钮（仅阅读态显示）
    if loc.view != "home" {
        let lb = Rect::from_min_size(Pos2::new(rx - 64.0, top.center().y - 14.0), Vec2::new(64.0, 28.0));
        let ls = if (w > 850.0 && st.guide.left_open) || loc.narrow_left { BtnStyle::Primary } else { BtnStyle::Ghost };
        if widgets::button_ex(ui, "guide-toggle-left", lb, "目录树", ls, t, true, Some(11.5)).on_hover_text("显示 / 隐藏左侧完整目录树").clicked() {
            if w > 850.0 {
                st.guide.left_open = !st.guide.left_open;
            } else {
                loc.narrow_left = !loc.narrow_left;
            }
        }
        rx = lb.left() - 8.0;
    }

    // 搜索框
    let sx = if brand_w > 0.0 { top.left() + brand_w + 20.0 } else { top.left() + 10.0 };
    let sw = (rx - sx - 8.0).clamp(110.0, 660.0);
    if sw >= 100.0 {
        let sr = Rect::from_min_size(Pos2::new(sx, top.center().y - 14.0), Vec2::new(sw, 28.0));
        let resp = widgets::text_input(ui, t, sr, "guide-search", &mut st.guide.query, "搜索问题、词条或指令，例如：只删配音、BGM…");
        let p2 = ui.painter().with_clip_rect(clip);
        let icx = if st.guide.query.is_empty() { sr.right() - 24.0 } else { sr.right() - 48.0 };
        widgets::draw_icon(&p2, Rect::from_min_size(Pos2::new(icx, sr.center().y - 7.0), Vec2::splat(14.0)), Icon::Search, t.fg3);
        if !st.guide.query.is_empty() {
            let clr = Rect::from_min_size(Pos2::new(sr.right() - 28.0, sr.center().y - 11.0), Vec2::splat(22.0));
            if widgets::button_ex(ui, "guide-search-clear", clr, "×", BtnStyle::Icon, t, true, Some(14.0)).clicked() {
                st.guide.query.clear();
            }
        }
        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            let hits = search_entries(&st.guide.query);
            if let Some(&first) = hits.first() {
                open_doc(ui, st, &mut loc, first, true);
                st.guide.query.clear();
            }
        }
        if st.guide.query.trim() != loc.last_query.trim() {
            let had = !loc.last_query.trim().is_empty();
            loc.last_query = st.guide.query.clone();
            loc.search_pick = 0;
            if !st.guide.query.trim().is_empty() {
                loc.view = "search".to_string();
                loc.scroll = 0.0;
                if had {
                    st.guide.selected = search_entries(&st.guide.query).first().copied();
                }
            } else if loc.view == "search" {
                go_home_view(st, &mut loc, false);
            }
        }
    }

    // ---------- 键盘导航（PageUp/PageDown/Home/End/Esc//）----------
    let in_input = ui.ctx().wants_keyboard_input();
    let raw_keys: Vec<(Key, Modifiers)> = ui.input(|i| {
        i.raw.events.iter().filter_map(|e| match e {
            egui::Event::Key { key, modifiers, pressed: true, .. } => Some((*key, *modifiers)),
            _ => None,
        }).collect()
    });
    let has_key = |k: Key| raw_keys.iter().any(|(ek, m)| *ek == k && !m.ctrl && !m.alt && !m.shift);
    if loc.lightbox.is_some() {
        if has_key(Key::Escape) {
            loc.lightbox = None;
        }
    } else if has_key(Key::Escape) {
        if !st.guide.query.trim().is_empty() {
            st.guide.query.clear();
            loc.last_query.clear();
            if loc.view == "search" {
                go_home_view(st, &mut loc, false);
            }
        } else if loc.view != "home" {
            go_home_view(st, &mut loc, true);
        }
    }
    if !in_input && has_key(Key::Slash) {
        // 聚焦搜索框
        ui.ctx().memory_mut(|m| m.request_focus(ui.id().with(("mw-input", "guide-search"))));
    }
    if loc.view == "search" && !in_input {
        let hits = search_scored(&st.guide.query);
        if has_key(Key::ArrowDown) && !hits.is_empty() {
            loc.search_pick = (loc.search_pick + 1).min(hits.len() - 1);
        }
        if has_key(Key::ArrowUp) && loc.search_pick > 0 {
            loc.search_pick -= 1;
        }
        if has_key(Key::Enter) {
            if let Some(&(idx, _, _)) = hits.get(loc.search_pick) {
                let title = guide_data::ENTRIES[idx].title.to_string();
                let id = guide_data::ENTRIES[idx].id.to_string();
                open_doc(ui, st, &mut loc, idx, true);
                push_history(&mut loc, "doc", &id);
                st.guide.query.clear();
                loc.last_query.clear();
                st.toast(ToastLevel::Info, &format!("打开：{title}"));
            }
        }
    }
    if !in_input && (loc.view == "doc" || loc.view == "volume") {
        let vh = (area.height() - top_h).max(100.0);
        if has_key(Key::PageDown) {
            loc.scroll += vh * 0.85;
        }
        if has_key(Key::PageUp) {
            loc.scroll = (loc.scroll - vh * 0.85).max(0.0);
        }
        if has_key(Key::Home) {
            loc.scroll = 0.0;
        }
        if has_key(Key::End) {
            loc.scroll = f32::MAX / 2.0;
        }
    }

    // ---------- 内容区三栏布局 ----------
    let body = Rect::from_min_max(Pos2::new(area.left(), top.bottom()), area.max);
    let is_home = loc.view == "home";
    // 窄屏抽屉临时开关
    let left_docked = !is_home && st.guide.left_open && w > 850.0;
    let right_docked = st.guide.right_open && w > 1180.0;
    let left_w = 232.0;
    let right_w = 264.0;

    let left_rect = Rect::from_min_size(body.min, Vec2::new(if left_docked { left_w } else { 0.0 }, body.height()));
    let right_left = if right_docked { body.right() - right_w } else { body.right() };
    let right_rect = Rect::from_min_max(Pos2::new(right_left, body.top()), body.max);
    let center = Rect::from_min_max(
        Pos2::new(if left_docked { left_rect.right() } else { body.left() }, body.top()),
        Pos2::new(right_left, body.bottom()),
    );

    if left_docked {
        guide_more::draw_tree(ui, st, t, left_rect, clip, &mut loc);
        p.line_segment([Pos2::new(left_rect.right() - 0.5, body.top()), Pos2::new(left_rect.right() - 0.5, body.bottom())], Stroke::new(1.0, t.line1));
    }
    if right_docked {
        guide_more::draw_right(ui, st, t, right_rect, clip, &mut loc);
        p.line_segment([Pos2::new(right_rect.left() + 0.5, body.top()), Pos2::new(right_rect.left() + 0.5, body.bottom())], Stroke::new(1.0, t.line1));
    }

    match loc.view.as_str() {
        "home" => draw_home_catalog(ui, st, t, center, clip, &mut loc),
        "volume" => draw_volume_view(ui, st, t, center, clip, &mut loc),
        "search" => draw_search_view(ui, st, t, center, clip, &mut loc),
        _ => draw_doc_view(ui, st, t, center, clip, &mut loc),
    }

    // 窄屏抽屉（≤850 左栏目录树；≤1180 右栏词条/课栏）
    if !is_home && loc.narrow_left && w <= 850.0 {
        let dw = left_w.min(body.width() * 0.78);
        let dr = Rect::from_min_size(body.min, Vec2::new(dw, body.height()));
        ui.painter().with_clip_rect(clip).rect_filled(Rect::from_min_max(Pos2::new(dr.right(), dr.top()), Pos2::new(dr.right() + 8.0, dr.bottom())), 0.0, alpha(t.scrim, 70.0));
        guide_more::draw_tree(ui, st, t, dr, clip, &mut loc);
    }
    if loc.narrow_right && w <= 1180.0 && !right_docked {
        let dw = right_w.min(body.width() * 0.68);
        let dr = Rect::from_min_max(Pos2::new(body.right() - dw, body.top()), body.max);
        ui.painter().with_clip_rect(clip).rect_filled(Rect::from_min_max(Pos2::new(dr.left() - 8.0, dr.top()), Pos2::new(dr.left(), dr.bottom())), 0.0, alpha(t.scrim, 70.0));
        guide_more::draw_right(ui, st, t, dr, clip, &mut loc);
    }

    // 窄屏右栏小悬浮按钮
    if !right_docked && w <= 1180.0 {
        let fab = Rect::from_min_size(Pos2::new(body.right() - 96.0, body.bottom() - 42.0), Vec2::new(88.0, 28.0));
        let lbl = if loc.narrow_right { "收起词条栏" } else { "词条 / 跟练" };
        if widgets::button_ex(ui, "guide-fab-right", fab, lbl, BtnStyle::Secondary, t, true, Some(11.0)).clicked() {
            loc.narrow_right = !loc.narrow_right;
        }
    }

    if let Some(url) = loc.lightbox.clone() {
        guide_more::draw_lightbox(ui, st, t, area, clip, &mut loc, &url);
    }

    guide_md::paint_hover_card(ui.ctx(), t);
    widgets::save_state(ui, KEY_LOCAL, loc);
}

fn scroll_area(ui: &Ui, rect: Rect, scroll: &mut f32, content_h: f32) {
    if ui.rect_contains_pointer(rect) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.01 {
            *scroll -= dy;
            ui.ctx().request_repaint();
        }
    }
    *scroll = scroll.clamp(0.0, (content_h - rect.height()).max(0.0));
}

fn draw_scrollbar(ui: &Ui, track: Rect, content_h: f32, scroll: f32, color: egui::Color32) {
    if content_h <= track.height() + 1.0 || track.width() < 4.0 {
        return;
    }
    let p = ui.painter().with_clip_rect(track);
    p.rect_filled(track, 3.0, alpha(color, 22.0));
    let th = (track.height() / content_h * track.height()).max(26.0);
    let max_off = (content_h - track.height()).max(1.0);
    let ty = track.top() + (scroll / max_off).clamp(0.0, 1.0) * (track.height() - th);
    p.rect_filled(Rect::from_min_size(Pos2::new(track.left() + 1.0, ty), Vec2::new(track.width() - 2.0, th)), 3.0, alpha(color, 110.0));
}

fn draw_home_catalog(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect, clip: Rect, loc: &mut GuideLocal) {
    p_rect_fill(ui, clip, rect, t.bg_surface);
    let pad_x = 32.0_f32.min(rect.width() * 0.05);
    let max_w = (rect.width() - pad_x * 2.0).min(1080.0).max(220.0);
    let x0 = rect.center().x - max_w * 0.5;
    let col_left: [(&str, &str); 6] = [
        ("first", "第一次上手"),
        ("basic", "基础教程"),
        ("advanced", "进阶教程"),
        ("courses", "实战训练"),
        ("detail", "细节"),
        ("intro", "简介"),
    ];
    let col_right: [(&str, &str); 3] = [
        ("qa", "常见问题Q&A"),
        ("glossary", "词条卡（28 词条）"),
        ("courses", "跟练课（19 课）"),
    ];
    let two_col = max_w >= 640.0;
    let gap = if two_col { 44.0 } else { 20.0 };
    let col_w = if two_col { (max_w - gap) * 0.5 } else { max_w };
    let calc_h = |items: &[(&str, &str)]| -> f32 {
        items.iter().map(|(sid, _)| 40.0 + guide_data::section_items(sid).len() as f32 * 28.0 + 14.0).sum::<f32>()
    };
    let content_h = 190.0 + calc_h(&col_left).max(calc_h(&col_right)) + 60.0;
    scroll_area(ui, rect, &mut loc.scroll, content_h);
    let cclip = clip.intersect(rect);
    let mut y = rect.top() + 22.0 - loc.scroll;

    widgets::draw_text(ui, cclip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(max_w, 20.0)), &format!("{} · {}", guide_data::CATALOG_TITLE, guide_data::KICKER), 12.0, t.accent_ink, Align2::LEFT_CENTER);
    y += 22.0;
    widgets::draw_bold(ui, cclip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(max_w - 210.0, 46.0)), "目录", 34.0, t.fg1, Align2::LEFT_CENTER);
    let hb1 = Rect::from_min_size(Pos2::new(x0 + max_w - 196.0, y + 8.0), Vec2::new(92.0, 28.0));
    if widgets::button_ex(ui, "guide-quick-start", hb1, "开始上手", BtnStyle::Primary, t, true, Some(12.0)).clicked() {
        if let Some(&i) = guide_data::section_items("first").first() {
            open_doc(ui, st, loc, i, true);
        }
    }
    let hb2 = Rect::from_min_size(Pos2::new(hb1.right() + 8.0, y + 8.0), Vec2::new(92.0, 28.0));
    if widgets::button_ex(ui, "guide-quick-tree", hb2, "完整目录树", BtnStyle::Ghost, t, true, Some(12.0)).clicked() {
        st.guide.left_open = true;
        loc.narrow_left = true;
        open_doc(ui, st, loc, 0, true);
    }
    y += 50.0;
    let stats = format!("内置离线手册：{} 篇文档 · {} 词条 · {} 课 · {} 案例（全部可离线阅读）", guide_data::DOC_COUNT, guide_data::TERM_COUNT, guide_data::LESSON_COUNT, guide_data::CASE_COUNT);
    let used = widgets::draw_wrapped(ui, cclip, Pos2::new(x0, y), max_w, &format!("{} {}", guide_data::TOC_LEAD, stats), 12.5, t.fg2, 20.0);
    y += used + 10.0;
    ui.painter().with_clip_rect(cclip).line_segment([Pos2::new(x0, y), Pos2::new(x0 + max_w, y)], Stroke::new(1.0, t.line1));
    y += 16.0;

    let mut draw_col = |ui: &mut Ui, col_defs: &[(&str, &str)], cx: f32, cw: f32, y_start: f32, tag: &str| {
        let mut ly = y_start;
        for (sid, label) in col_defs {
            let items = guide_data::section_items(sid);
            let hr = Rect::from_min_size(Pos2::new(cx, ly), Vec2::new(cw, 32.0));
            if hr.bottom() > rect.top() - 20.0 && hr.top() < rect.bottom() + 20.0 {
                let resp = ui.interact(hr, ui.id().with(("home-vol-head", tag, *sid)), Sense::click());
                if resp.hovered() {
                    ui.painter().with_clip_rect(cclip).rect_filled(hr, 2.0, t.accent_soft);
                }
                let ic = Rect::from_min_size(Pos2::new(hr.left() + 2.0, hr.center().y - 12.0), Vec2::splat(24.0));
                ui.painter().with_clip_rect(cclip).rect_filled(ic, 4.0, t.bg_sunken);
                let ch: String = label.chars().next().unwrap_or('文').to_string();
                widgets::draw_text(ui, cclip, ic, &ch, 12.0, t.accent_ink, Align2::CENTER_CENTER);
                let fg = if resp.hovered() { t.accent_ink } else { t.fg1 };
                widgets::draw_bold(ui, cclip, Rect::from_min_max(Pos2::new(ic.right() + 10.0, hr.top()), Pos2::new(hr.right() - 84.0, hr.bottom())), label, 15.5, fg, Align2::LEFT_CENTER);
                widgets::draw_text(ui, cclip, Rect::from_min_max(Pos2::new(hr.right() - 82.0, hr.top()), Pos2::new(hr.right() - 22.0, hr.bottom())), &format!("{} 篇", items.len()), 11.0, t.fg3, Align2::RIGHT_CENTER);
                widgets::draw_text(ui, cclip, Rect::from_min_max(Pos2::new(hr.right() - 22.0, hr.top()), Pos2::new(hr.right(), hr.bottom())), "›", 14.0, t.accent_ink, Align2::CENTER_CENTER);
                if resp.clicked() {
                    open_volume(st, loc, sid, true);
                }
            }
            ly += 36.0;
            for (k, &ei) in items.iter().enumerate() {
                let e = &guide_data::ENTRIES[ei];
                let row = Rect::from_min_size(Pos2::new(cx + 18.0, ly), Vec2::new(cw - 18.0, 26.0));
                if row.bottom() > rect.top() && row.top() < rect.bottom() {
                    let r = ui.interact(row, ui.id().with(("home-item", tag, *sid, k)), Sense::click());
                    if r.hovered() {
                        ui.painter().with_clip_rect(cclip).rect_filled(row, 2.0, t.hover);
                    }
                    let fg = if r.hovered() { t.accent_ink } else { t.fg2 };
                    widgets::draw_text_fit(ui, cclip, Rect::from_min_max(Pos2::new(row.left() + 8.0, row.top()), Pos2::new(row.right() - 24.0, row.bottom())), &format!("{}. {}", k + 1, e.title), 12.5, fg, Align2::LEFT_CENTER);
                    let badge = match e.kind {
                        "term" => "词",
                        "lesson" => "练",
                        "case" => "图",
                        _ => "",
                    };
                    if !badge.is_empty() {
                        widgets::draw_text(ui, cclip, Rect::from_min_max(Pos2::new(row.right() - 24.0, row.top()), Pos2::new(row.right() - 4.0, row.bottom())), badge, 10.5, t.ok_ink, Align2::CENTER_CENTER);
                    }
                    if r.hovered() {
                        guide_md::queue_hover_card(row, e.title.to_string(), guide_md::entry_brief_text(e));
                    }
                    if r.clicked() {
                        open_doc(ui, st, loc, ei, true);
                    }
                }
                ly += 28.0;
            }
            ly += 14.0;
        }
    };
    draw_col(ui, &col_left, x0, col_w, y, "left");
    if two_col {
        draw_col(ui, &col_right, x0 + col_w + gap, col_w, y, "other");
    } else {
        draw_col(ui, &col_right, x0, col_w, y + calc_h(&col_left), "other");
    }
    draw_scrollbar(ui, Rect::from_min_size(Pos2::new(rect.right() - 6.0, rect.top()), Vec2::new(6.0, rect.height())), content_h, loc.scroll, t.fg3);
}

fn p_rect_fill(ui: &Ui, clip: Rect, r: Rect, col: egui::Color32) {
    ui.painter().with_clip_rect(clip).rect_filled(r, 0.0, col);
}

fn draw_volume_view(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect, clip: Rect, loc: &mut GuideLocal) {
    p_rect_fill(ui, clip, rect, t.bg_surface);
    let sec = guide_data::SECTIONS.iter().find(|s| s.id == loc.volume_id).or(guide_data::SECTIONS.first());
    let Some(sec) = sec else { return };
    let items = guide_data::section_items(sec.id).to_vec();
    let is_courses = sec.kind == "courses";
    let pad_x = 36.0f32.min(rect.width() * 0.06);
    let max_w = (rect.width() - pad_x * 2.0).min(960.0).max(200.0);
    let x0 = rect.center().x - max_w * 0.5;

    // 估算高度（课程页卡片更高）
    let card_h = if is_courses { 122.0 } else { 46.0 };
    let cols = if is_courses && max_w >= 640.0 { 2 } else { 1 };
    let rows_n = (items.len() + cols - 1) / cols;
    let content_h = 180.0 + rows_n as f32 * (card_h + 8.0) + 80.0;
    scroll_area(ui, rect, &mut loc.scroll, content_h);
    let cclip = clip.intersect(rect);
    let mut y = rect.top() + 26.0 - loc.scroll;

    // 面包屑
    let back_r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(88.0, 24.0));
    if widgets::button_ex(ui, "guide-vol-back", back_r, "← 返回目录", BtnStyle::Link, t, true, Some(12.5)).clicked() {
        go_home_view(st, loc, true);
    }
    widgets::draw_text_fit(ui, cclip, Rect::from_min_max(Pos2::new(back_r.right() + 10.0, y), Pos2::new(x0 + max_w, y + 24.0)), &format!("目录 › {}", sec.title), 12.5, t.fg3, Align2::LEFT_CENTER);
    y += 38.0;
    widgets::draw_bold(ui, cclip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(max_w, 42.0)), sec.title, 30.0, t.fg1, Align2::LEFT_CENTER);;
    y += 50.0;
    let used = widgets::draw_wrapped(ui, cclip, Pos2::new(x0, y), max_w, sec.summary, 13.5, t.fg2, 21.0);
    y += used + 8.0;
    widgets::draw_text(ui, cclip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(max_w, 20.0)), "本章节包含以下内容，逻辑上存在先后顺序，建议从前到后阅读：", 12.0, t.fg3, Align2::LEFT_CENTER);
    y += 32.0;

    let gap = 10.0f32;
    let cw = (max_w - (cols as f32 - 1.0) * gap) / cols as f32;
    for (k, &ei) in items.iter().enumerate() {
        let e = &guide_data::ENTRIES[ei];
        let col = k % cols;
        let row = k / cols;
        let r = Rect::from_min_size(Pos2::new(x0 + col as f32 * (cw + gap), y + row as f32 * (card_h + 8.0)), Vec2::new(cw, card_h));
        if r.bottom() < rect.top() || r.top() > rect.bottom() {
            continue;
        }
        let resp = ui.interact(r, ui.id().with(("vol-item", sec.id, k)), Sense::click());
        let p = ui.painter().with_clip_rect(cclip);
        p.rect_filled(r, 2.0, if resp.hovered() { t.accent_soft } else { t.bg_raised });
        p.rect_stroke(r.shrink(0.5), egui::Rounding::same(2.0), Stroke::new(1.0, if resp.hovered() { t.accent_line } else { t.line1 }));
        let num_s = format!("{:02}", k + 1);
        widgets::draw_text(ui, cclip, Rect::from_min_size(Pos2::new(r.left() + 12.0, r.top() + 10.0), Vec2::new(32.0, 22.0)), &num_s, 14.0, t.accent_ink, Align2::LEFT_CENTER);
        widgets::draw_bold_fit(ui, cclip, Rect::from_min_max(Pos2::new(r.left() + 48.0, r.top() + 8.0), Pos2::new(r.right() - 14.0, r.top() + 34.0)), e.title, if is_courses { 14.5 } else { 14.0 }, t.fg1, Align2::LEFT_CENTER);
        let sum_area = Rect::from_min_max(Pos2::new(r.left() + 48.0, r.top() + 36.0), Pos2::new(r.right() - 14.0, r.bottom() - 8.0));
        widgets::draw_wrapped(ui, cclip, sum_area.min, sum_area.width(), &e.summary, 12.0, t.fg3, 18.0);
        if is_courses {
            let tag_r = Rect::from_min_size(Pos2::new(r.right() - 70.0, r.bottom() - 26.0), Vec2::new(58.0, 18.0));
            ui.painter().with_clip_rect(cclip).rect_filled(tag_r, 8.0, t.ok_soft);
            widgets::draw_text(ui, cclip, tag_r, "实战课", 10.5, t.ok_ink, Align2::CENTER_CENTER);
        }
        if resp.clicked() {
            open_doc(ui, st, loc, ei, true);
        }
    }
    draw_scrollbar(ui, Rect::from_min_size(Pos2::new(rect.right() - 6.0, rect.top()), Vec2::new(6.0, rect.height())), content_h, loc.scroll, t.fg3);
}

fn draw_search_view(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect, clip: Rect, loc: &mut GuideLocal) {
    p_rect_fill(ui, clip, rect, t.bg_surface);
    let q = st.guide.query.clone();
    let hits = search_scored(&q);
    let pad_x = 32.0f32.min(rect.width() * 0.06);
    let max_w = (rect.width() - pad_x * 2.0).min(920.0).max(200.0);
    let x0 = rect.center().x - max_w * 0.5;
    let item_h = 72.0;
    let content_h = 86.0 + (hits.len().max(1) as f32) * item_h + 40.0;
    scroll_area(ui, rect, &mut loc.scroll, content_h);
    let cclip = clip.intersect(rect);
    let mut y = rect.top() + 22.0 - loc.scroll;
    widgets::draw_bold(ui, cclip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(max_w - 90.0, 28.0)), &format!("搜索结果「{q}」"), 20.0, t.fg1, Align2::LEFT_CENTER);;
    if widgets::button_ex(ui, "guide-search-home", Rect::from_min_size(Pos2::new(x0 + max_w - 86.0, y), Vec2::new(86.0, 28.0)), "回目录", BtnStyle::Ghost, t, true, Some(12.0)).clicked() {
        st.guide.query.clear();
        loc.last_query.clear();
        go_home_view(st, loc, true);
    }
    y += 36.0;
    widgets::draw_text(ui, cclip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(max_w, 22.0)), &format!("共 {} 条匹配（按标题/摘要/正文相关度排序 · ↑↓ 选择，Enter 打开）", hits.len()), 12.5, t.fg3, Align2::LEFT_CENTER);
    y += 34.0;
    if hits.is_empty() {
        widgets::draw_text(ui, cclip, Rect::from_min_size(Pos2::new(x0, y + 20.0), Vec2::new(max_w, 28.0)), "没有找到相关内容。换短一点的词，或者清空搜索从目录进入。", 14.0, t.fg2, Align2::LEFT_CENTER);
        return;
    }
    for (k, (ei, _score, snip)) in hits.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(x0, y + k as f32 * item_h), Vec2::new(max_w, item_h - 8.0));
        if r.bottom() < rect.top() || r.top() > rect.bottom() {
            continue;
        }
        let e = &guide_data::ENTRIES[*ei];
        let resp = ui.interact(r, ui.id().with(("search-hit", k)), Sense::click());
        let p = ui.painter().with_clip_rect(cclip);
        let sel = loc.search_pick == k;
        p.rect_filled(r, 2.0, if sel { t.accent_soft } else if resp.hovered() { t.hover } else { t.bg_raised });
        p.rect_stroke(r.shrink(0.5), egui::Rounding::same(2.0), Stroke::new(1.0, if sel { t.accent_line } else { t.line1 }));
        let kind_zh = match e.kind {
            "term" => "词条",
            "lesson" => "实战课",
            "case" => "UI 案例",
            _ => "文档",
        };
        widgets::draw_bold_fit(ui, cclip, Rect::from_min_max(Pos2::new(r.left() + 14.0, r.top() + 8.0), Pos2::new(r.right() - 130.0, r.top() + 32.0)), e.title, 14.5, t.fg1, Align2::LEFT_CENTER);
        let kchip = Rect::from_min_size(Pos2::new(r.right() - 118.0, r.top() + 11.0), Vec2::new(104.0, 20.0));
        p.rect_filled(kchip, 3.0, t.bg_sunken);
        widgets::draw_text_fit(ui, cclip, kchip, &format!("{kind_zh} · {}", e.vol), 10.5, t.fg3, Align2::CENTER_CENTER);
        widgets::draw_text_fit(ui, cclip, Rect::from_min_max(Pos2::new(r.left() + 14.0, r.top() + 34.0), Pos2::new(r.right() - 14.0, r.bottom() - 4.0)), snip.as_str(), 12.0, t.fg2, Align2::LEFT_CENTER);
        if resp.clicked() {
            open_doc(ui, st, loc, *ei, true);
            st.guide.query.clear();
            loc.last_query.clear();
        }
    }
    draw_scrollbar(ui, Rect::from_min_size(Pos2::new(rect.right() - 6.0, rect.top()), Vec2::new(6.0, rect.height())), content_h, loc.scroll, t.fg3);
}

pub(crate) fn cached_blocks(idx: usize) -> Vec<guide_md::Block> {
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<std::collections::HashMap<usize, Vec<guide_md::Block>>>> = OnceLock::new();
    let c = CACHE.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    if let Ok(mut m) = c.lock() {
        if let Some(b) = m.get(&idx) {
            return b.clone();
        }
        let b = guide_md::parse_blocks(guide_data::ENTRIES[idx].body);
        m.insert(idx, b.clone());
        return b;
    }
    guide_md::parse_blocks(guide_data::ENTRIES[idx].body)
}

/// 供测试 / 其他模块调用的块级纯解析（验证正文解析与渲染块数）。
pub fn parse_doc_blocks(entry_idx: usize) -> Vec<guide_md::Block> {
    guide_md::parse_blocks(guide_data::ENTRIES.get(entry_idx).map(|e| e.body).unwrap_or(""))
}

fn draw_doc_view(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect, clip: Rect, loc: &mut GuideLocal) {
    let Some(idx) = st.guide.selected.filter(|i| *i < guide_data::ENTRIES.len()) else {
        draw_home_catalog(ui, st, t, rect, clip, loc);
        return;
    };
    p_rect_fill(ui, clip, rect, t.bg_surface);
    let e = guide_data::ENTRIES[idx];
    let blocks = cached_blocks(idx);

    let pad_x = 36.0f32.min(rect.width() * 0.06);
    let max_w = (rect.width() - pad_x * 2.0).min(860.0).max(200.0);
    let x0 = rect.center().x - max_w * 0.5;
    let content_w = max_w;
    let doc_top_y = rect.top() + 24.0;

    // 估算头部高度（面包屑 + 标题 + 摘要 + 本页目录 chips）
    let mut headings: Vec<(usize, String, String)> = Vec::new();
    let mut h2n = 0usize;
    let mut h3n = 0usize;
    for (bi, b) in blocks.iter().enumerate() {
        if let guide_md::Block::Heading(lv, txt) = b {
            if *lv == 2 {
                h2n += 1;
                h3n = 0;
                headings.push((bi, format!("{h2n}."), txt.clone()));
            } else if *lv == 3 && h2n > 0 {
                h3n += 1;
                headings.push((bi, format!("{h2n}.{h3n}"), txt.clone()));
            }
        }
    }
    let crumb_h = 34.0f32;
    let tag_h = 24.0f32;
    let title_h = 48.0f32;
    let sum_h = guide_md::text_height(ui, e.summary, 13.5, content_w - 40.0, t) + 12.0;
    let toc_chip_h = if headings.is_empty() { 0.0 } else { 52.0f32.min(26.0 + (headings.len().min(8) as f32).ceil() * 0.0) };
    let toc_h = if headings.is_empty() { 0.0 } else { 64.0f32.min(34.0 + (headings.len().min(10) as f32 / 4.0).ceil() * 28.0) };
    let _ = toc_chip_h;
    let lesson_extra = if e.kind == "lesson" { 58.0 } else { 0.0 };
    let body_start_off = crumb_h + tag_h + title_h + sum_h + toc_h + 20.0 + lesson_extra;

    // 测量正文总高度（与 render_blocks 完全一致的两遍算法，先量一遍）
    let body_top_abs = doc_top_y + body_start_off;
    let measure_res = guide_md::render_blocks(ui, t, Rect::from_min_max(Pos2::new(0.0, -1.0e9), Pos2::new(10.0, -1.0e8)), x0, content_w, body_top_abs, &blocks, 0.0);
    let pager_h = 64.0f32;
    let total_content_h = body_start_off + measure_res.height + pager_h + 40.0;
    let _ = total_content_h;
    scroll_area(ui, rect, &mut loc.scroll, total_content_h);
    let cclip = clip.intersect(rect);

    // ---- 头部（随内容一起滚动，固定在顶部锚点目录单独用悬浮行）----
    let mut y = doc_top_y - loc.scroll;
    // 面包屑：首页 › 卷名 › 标题 + 右侧返回按钮
    let home_btn = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(64.0, 24.0));
    if widgets::button_ex(ui, "guide-crumb-home", home_btn, "⌂ 首页", BtnStyle::Link, t, true, Some(12.0)).clicked() {
        go_home_view(st, loc, true);
    }
    let vol_btn_w = widgets::text_width(ui, &e.vol, 12.0) + 16.0;
    let vol_btn = Rect::from_min_size(Pos2::new(home_btn.right() + 6.0, y), Vec2::new(vol_btn_w, 24.0));
    if widgets::button_ex(ui, "guide-crumb-vol", vol_btn, &format!("› {}", e.vol), BtnStyle::Link, t, true, Some(12.0)).clicked() {
        let vid = if guide_data::SECTIONS.iter().any(|s| s.id == e.group) { e.group.to_string() } else { e.vol.to_string().clone() };
        let vid = guide_data::SECTIONS.iter().find(|s| s.title == vid || s.id == vid).map(|s| s.id).unwrap_or(e.group);
        open_volume(st, loc, vid, true);
    }
    widgets::draw_text_fit(ui, cclip, Rect::from_min_max(Pos2::new(vol_btn.right() + 4.0, y), Pos2::new(x0 + content_w - 120.0, y + 24.0)), &format!("› {}", e.title), 12.0, t.fg3, Align2::LEFT_CENTER);
    // 右上：完整目录按钮（抽屉/侧栏切换）+ 词条百科回跳
    if e.kind == "term" {
        let back_g = Rect::from_min_size(Pos2::new(x0 + content_w - 112.0, y), Vec2::new(112.0, 24.0));
        if widgets::button_ex(ui, "guide-back-glossary", back_g, "← 词条百科", BtnStyle::Ghost, t, true, Some(11.5)).clicked() {
            if let Some(gi) = guide_data::find_by_id("reference/glossary") {
                open_doc(ui, st, loc, gi, true);
            }
        }
    } else {
        let toc_b = Rect::from_min_size(Pos2::new(x0 + content_w - 112.0, y), Vec2::new(112.0, 24.0));
        if widgets::button_ex(ui, "guide-open-vol-list", toc_b, "返回目录首页", BtnStyle::Ghost, t, true, Some(11.5)).clicked() {
            go_home_view(st, loc, true);
        }
    }
    y += crumb_h;

    // 标签行
    let mut tx = x0;
    let kind_tag = match e.kind {
        "term" => "词条百科",
        "lesson" => "跟练课",
        "case" => "UI 案例",
        _ => "",
    };
    if !kind_tag.is_empty() {
        let kw = widgets::text_width(ui, kind_tag, 11.0) + 14.0;
        let kr = Rect::from_min_size(Pos2::new(tx, y + 1.0), Vec2::new(kw, 20.0));
        ui.painter().with_clip_rect(cclip).rect_filled(kr, 3.0, t.accent_soft);
        widgets::draw_text(ui, cclip, kr, kind_tag, 11.0, t.accent_ink, Align2::CENTER_CENTER);
        tx += kw + 8.0;
    }
    widgets::draw_text(ui, cclip, Rect::from_min_size(Pos2::new(tx, y), Vec2::new(240.0, 22.0)), "内置离线文档中心 · 约 5 分钟阅读", 11.5, t.fg3, Align2::LEFT_CENTER);
    y += tag_h;

    // 标题与摘要
    widgets::draw_bold(ui, cclip, Rect::from_min_size(Pos2::new(x0, y - 4.0), Vec2::new(content_w, 44.0)), e.title, 28.0, t.fg1, Align2::LEFT_CENTER);;
    y += title_h;
    let su = widgets::draw_wrapped(ui, cclip, Pos2::new(x0, y), content_w - 20.0, e.summary, 13.5, t.fg2, 20.0);
    let _ = sum_h;
    y += su.max(sum_h - 12.0) + 16.0;

    // 跟练课实操入口（看说明已在正文，开始跟练跳对应模式）
    if e.kind == "lesson" {
        let lid = e.id.trim_start_matches("lesson:").to_string();
        let box_r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(content_w, 48.0));
        ui.painter().with_clip_rect(cclip).rect_filled(box_r, 3.0, t.accent_soft);
        widgets::draw_text(ui, cclip, Rect::from_min_size(Pos2::new(box_r.left() + 14.0, box_r.top()), Vec2::new(content_w - 230.0, box_r.height())), "边看说明边动手 · 练习不会覆盖你的原工程", 12.5, t.accent_ink, Align2::LEFT_CENTER);
        let pb = Rect::from_min_size(Pos2::new(box_r.right() - 130.0, box_r.center().y - 14.0), Vec2::new(118.0, 28.0));
        if widgets::button_ex(ui, ("guide-start-lesson", idx), pb, "▶ 开始跟练", BtnStyle::Primary, t, true, Some(12.5)).clicked() {
            guide_more::start_lesson_in_workspace(st, &lid);
        }
        y += 58.0;
    }

    // 本页目录 chips
    if !headings.is_empty() {
        let mut cx = x0;
        let mut cy = y;
        widgets::draw_text(ui, cclip, Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(70.0, 24.0)), "本页目录", 11.5, t.fg3, Align2::LEFT_CENTER);
        cx += 66.0;
        for (hi, (_, num, htxt)) in headings.iter().take(10).enumerate() {
            let label = format!("{num} {htxt}");
            let wchip = widgets::text_width(ui, &label, 11.5).min(200.0) + 14.0;
            if cx + wchip > x0 + content_w {
                cx = x0;
                cy += 26.0;
            }
            if cy + 26.0 > rect.bottom() {
                break;
            }
            let cr = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(wchip, 23.0));
            let r = ui.interact(cr, ui.id().with(("toc-chip", hi)), Sense::click());
            if r.hovered() {
                ui.painter().with_clip_rect(cclip).rect_filled(cr, 2.0, t.accent_soft);
            }
            widgets::draw_text_fit(ui, cclip, cr.shrink2(Vec2::new(7.0, 0.0)), &label, 11.5, if r.hovered() { t.accent_ink } else { t.fg2 }, Align2::LEFT_CENTER);
            if r.clicked() {
                let off: f32 = blocks[..headings[hi].0].iter().map(|b| guide_md::block_height(ui, t, content_w, b)).sum();
                loc.scroll = (off - 8.0).max(0.0);
            }
            cx += wchip + 4.0;
        }
        y = cy + 36.0;
    }
    y += 6.0;
    ui.painter().with_clip_rect(cclip).line_segment([Pos2::new(x0, y), Pos2::new(x0 + content_w, y)], Stroke::new(1.0, t.line1));
    y += 16.0;

    // ---- 正文渲染（两遍渲染的第二遍：带真实 clip 和 scroll）----
    let body_region = Rect::from_min_max(Pos2::new(rect.left(), y - 16.0), Pos2::new(rect.right(), rect.bottom() - 46.0));
    let _ = body_region;
    let render_clip = cclip;
    let body_top_draw = y;
    if let Some(off) = loc.pending_scroll_off.take() {
        let body_h_off = (y - loc.scroll) - (doc_top_y - loc.scroll);
        loc.scroll = (off + body_h_off - 14.0).max(0.0);
        loc.last_st_selected = st.guide.selected;
    }
    let res = guide_md::render_blocks(ui, t, render_clip, x0, content_w, body_top_draw, &blocks, 0.0);
    let exact_header_h = (body_top_draw - (doc_top_y - loc.scroll)).max(0.0);
    let exact_total = exact_header_h + res.height + 90.0;
    loc.scroll = loc.scroll.clamp(0.0, (exact_total - (rect.height() - 46.0)).max(0.0));
    if let Some(link) = res.link {
        handle_link(ui, st, loc, &link);
    }
    if let Some(img) = res.lightbox {
        loc.lightbox = Some(img);
    }

    // ---- 底部导航：上一篇 / 返回目录 / 下一篇 + 页码 ----
    let nav_bar = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - 42.0), rect.max);
    ui.painter().with_clip_rect(clip).rect_filled(nav_bar, 0.0, t.bg_surface);
    ui.painter().with_clip_rect(clip).line_segment([Pos2::new(nav_bar.left(), nav_bar.top() + 0.5), Pos2::new(nav_bar.right(), nav_bar.top() + 0.5)], Stroke::new(1.0, t.line1));

    let nav_base = Rect::from_min_size(Pos2::new(x0, nav_bar.top() + 8.0), Vec2::new(content_w, 26.0));
    // 同组导航（上一条/下一条在同一卷或当前搜索结果内）
    let nav_list: Vec<usize> = {
        let g = e.group;
        let sitems = guide_data::section_items(g);
        if sitems.contains(&idx) && !sitems.is_empty() {
            sitems.to_vec()
        } else if e.kind == "doc" {
            (0..guide_data::DOC_COUNT).collect()
        } else {
            vec![idx]
        }
    };
    let pos_in = nav_list.iter().position(|&x| x == idx);
    let prev = pos_in.and_then(|p| if p > 0 { Some(nav_list[p - 1]) } else { None });
    let next = pos_in.and_then(|p| if p + 1 < nav_list.len() { Some(nav_list[p + 1]) } else { None });
    let prev_label = prev.map(|i| format!("← 上一篇 · {}", guide_data::ENTRIES[i].title)).unwrap_or_else(|| "← 上一篇".to_string());
    let next_label = next.map(|i| format!("{} · 下一篇 →", guide_data::ENTRIES[i].title)).unwrap_or_else(|| "下一篇 →".to_string());
    let nav_w = ((content_w - 140.0) * 0.5).max(80.0);
    let prev_r = Rect::from_min_size(nav_base.min, Vec2::new(nav_w, 26.0));
    if widgets::button_ex(ui, "guide-prev-entry", prev_r, &prev_label, BtnStyle::Ghost, t, prev.is_some(), Some(11.5)).on_hover_text(&prev_label).clicked() {
        if let Some(p) = prev {
            open_doc(ui, st, loc, p, true);
        }
    }
    let home_mid = Rect::from_min_size(Pos2::new(nav_base.left() + nav_w + 6.0, nav_base.top()), Vec2::new(content_w - nav_w * 2.0 - 12.0, 26.0));
    let pos_txt = format!("{} / {}", pos_in.map(|p| p + 1).unwrap_or(1), nav_list.len());
    if widgets::button_ex(ui, "guide-nav-toc-mid", home_mid, &format!("目录首页 · {pos_txt}"), BtnStyle::Ghost, t, true, Some(11.0)).clicked() {
        go_home_view(st, loc, true);
    }
    let next_r = Rect::from_min_size(Pos2::new(nav_base.right() - nav_w, nav_base.top()), Vec2::new(nav_w, 26.0));
    if widgets::button_ex(ui, "guide-next-entry", next_r, &next_label, BtnStyle::Ghost, t, next.is_some(), Some(11.5)).on_hover_text(&next_label).clicked() {
        if let Some(n) = next {
            open_doc(ui, st, loc, n, true);
        }
    }

    draw_scrollbar(ui, Rect::from_min_size(Pos2::new(rect.right() - 6.0, rect.top() + 4.0), Vec2::new(6.0, rect.height() - 50.0)), exact_total, loc.scroll, t.fg3);

    // 页面右侧浮动「标题目录」按钮（当有目录且右栏关闭时也可快速展开右栏大纲）
    if !headings.is_empty() && !st.guide.right_open && rect.width() > 700.0 {
        let hb = Rect::from_min_size(Pos2::new(rect.right() - 94.0, rect.top() + 8.0), Vec2::new(86.0, 24.0));
        if widgets::button_ex(ui, "guide-float-toc", hb, "本页大纲", BtnStyle::Secondary, t, true, Some(11.0)).clicked() {
            loc.narrow_right = true;
            st.guide.right_open = true;
            loc.right_tab = 2;
        }
    }
}
