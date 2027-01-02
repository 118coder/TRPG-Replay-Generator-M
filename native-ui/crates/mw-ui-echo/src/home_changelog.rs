//! 更新记录独立双栏整窗视图（`cl-view`，v3 · 对照 -wt v0.2.2 `frontend/js/features/guide/changelog.js`）：
//! - 顶栏 40px：左侧「更新记录 + 版本 chip」；右侧 28px 搜索框（搜索本篇公告）+「返回首页」按钮。
//! - 左栏 300px：40px 头部（更新记录 + N 篇 + 关闭）、分类筛选等宽网格（全部/版本总览/功能添加/BUG修复/体验优化/文档教程，
//!   窄 3×2、宽 6 列一次看全不横向滚动，左缘 12px 对齐、2px 焦点环）、分组列表（版本 → 总公告 isOverview 粗体 + 分类子条目缩进、
//!   active 高亮）、底部分页（每页 10 个版本组，« ‹ 页号 › »）。
//! - 右栏：文章头（非总公告显示「↑ 返回总更新公告」、标题/日期/当前、版本小结、分类大标签）、正文小节（3px 左饰条、圆点要点）、
//!   总公告的「本版分更新记录」索引卡、上/下一条导航、复制本条；右侧滚动条。
//! - 状态（分类 / 选中条目 / 列表滚动 / 正文滚动）存 `ClViewState`：返回首页后左栏分类/滚动/高亮保留，再进全屏无缝衔接。

use crate::changelog_data::{self, ChEntry, ChSection, ChItem, ChVersion};
use crate::widgets::{self, BtnStyle};
use egui::{Align2, Color32, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::{alpha, Tokens};

const PAGE_SIZE: usize = 10;

pub const CATS: [(&str, &str); 6] = [
    ("all", "全部"),
    ("summary", "版本总览"),
    ("feature", "功能添加"),
    ("fix", "BUG修复"),
    ("optimize", "体验优化"),
    ("docs", "文档教程"),
];

#[derive(Clone)]
pub struct ClViewState {
    pub open: bool,
    pub cat: String,
    /// 兼容旧字段（版本筛选）；新视图默认 all
    pub ver: String,
    /// 搜索本篇公告
    pub query: String,
    /// 当前版本组页码（1-based）
    pub page: usize,
    /// 当前选中条目在分类过滤后扁平列表中的下标（缓存）
    pub sel: usize,
    /// 正文滚动（像素）
    pub scroll: f32,
    /// 左栏列表滚动（像素）
    pub left_scroll: f32,
    /// 当前选中条目 key：`<version>:<entry_idx>`（返回首页后左栏高亮同一行）
    pub active_key: String,
}

impl Default for ClViewState {
    fn default() -> Self {
        Self {
            open: false,
            cat: "all".to_string(),
            ver: "all".to_string(),
            query: String::new(),
            page: 1,
            sel: 0,
            scroll: 0.0,
            left_scroll: 0.0,
            active_key: String::new(),
        }
    }
}

pub fn cat_label(cat: &str) -> &'static str {
    match cat {
        "summary" => "版本总览",
        "feature" => "功能添加",
        "fix" => "BUG修复",
        "optimize" => "体验优化",
        "docs" => "文档教程",
        _ => "更新",
    }
}

pub fn cat_colors(cat: &str, t: &Tokens) -> (Color32, Color32) {
    match cat {
        "summary" => (t.accent_soft, t.accent_ink),
        "feature" => (t.info_soft, t.info_ink),
        "fix" => (t.danger_soft, t.danger_ink),
        "optimize" => (t.warn_soft, t.warn_ink),
        "docs" => (t.ok_soft, t.ok_ink),
        _ => (t.bg_sunken, t.fg2),
    }
}

pub fn is_overview(e: &ChEntry) -> bool {
    e.category == "summary" || e.category == "overview"
}

pub fn key_for(vi: usize, ei: usize) -> String {
    let v = &changelog_data::VERSIONS[vi];
    format!("{}:{}", v.version, ei)
}

pub fn find_key(key: &str) -> Option<(usize, usize)> {
    let (ver, ei_s) = key.rsplit_once(':')?;
    let ei: usize = ei_s.parse().ok()?;
    let vi = changelog_data::VERSIONS.iter().position(|v| v.version == ver)?;
    let e = changelog_data::VERSIONS[vi].entries.get(ei)?;
    let _ = e;
    Some((vi, ei))
}

fn strip_md(s: &str) -> String {
    s.replace("**", "").replace('`', "").replace("==", "")
}

fn contains_ci(hay: &str, q: &str) -> bool {
    q.is_empty() || hay.to_lowercase().contains(&q.to_lowercase())
}

fn matches_entry(v: &ChVersion, e: &ChEntry, q: &str) -> bool {
    if q.is_empty() {
        return true;
    }
    let mut hay = format!("{} {} {} {} {} ", v.version, v.date, v.title, v.summary, e.short_title);
    for s in e.sections {
        hay.push_str(s.heading);
        hay.push(' ');
        for it in s.items {
            hay.push_str(it.sub);
            hay.push(' ');
            for b in it.bullets {
                hay.push_str(b);
                hay.push(' ');
            }
        }
    }
    contains_ci(&hay, q)
}

fn item_matches(it: &ChItem, q: &str) -> bool {
    if q.is_empty() {
        return true;
    }
    if contains_ci(it.sub, q) {
        return true;
    }
    it.bullets.iter().any(|b| contains_ci(b, q))
}

fn sec_matches(s: &ChSection, q: &str) -> bool {
    if q.is_empty() {
        return true;
    }
    if contains_ci(s.heading, q) {
        return true;
    }
    s.items.iter().any(|it| item_matches(it, q))
}

/// 旧接口保留：按分类/版本/关键词过滤出 (version_idx, entry_idx)。
pub fn filter_entries(cat: &str, ver: &str, query: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let q = query.trim();
    for (vi, v) in changelog_data::VERSIONS.iter().enumerate() {
        if ver != "all" && v.version != ver {
            continue;
        }
        for (ei, e) in v.entries.iter().enumerate() {
            if cat != "all" && e.category != cat {
                continue;
            }
            if matches_entry(v, e, q) {
                out.push((vi, ei));
            }
        }
    }
    out
}

/// 分类过滤后的扁平列表（最新在前）；用于上一条/下一条与默认选中。
pub fn flat_for_cat(cat: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (vi, v) in changelog_data::VERSIONS.iter().enumerate() {
        for (ei, e) in v.entries.iter().enumerate() {
            if cat == "all" || e.category == cat {
                out.push((vi, ei));
            }
        }
    }
    out
}

/// 分类过滤后的版本分组：(version_idx, entry_idx 列表)。
pub fn groups_for_cat(cat: &str) -> Vec<(usize, Vec<usize>)> {
    let mut out: Vec<(usize, Vec<usize>)> = Vec::new();
    for (vi, v) in changelog_data::VERSIONS.iter().enumerate() {
        let mut es: Vec<usize> = Vec::new();
        for (ei, e) in v.entries.iter().enumerate() {
            if cat == "all" || e.category == cat {
                es.push(ei);
            }
        }
        if !es.is_empty() {
            out.push((vi, es));
        }
    }
    out
}

fn set_cat(cs: &mut ClViewState, cat: &str) {
    cs.cat = cat.to_string();
    cs.page = 1;
    cs.left_scroll = 0.0;
    cs.scroll = 0.0;
    cs.query.clear();
    let flat = flat_for_cat(cat);
    cs.active_key = flat.first().map(|(vi, ei)| key_for(*vi, *ei)).unwrap_or_default();
    cs.sel = 0;
}

fn ensure_active(cs: &mut ClViewState) {
    let flat = flat_for_cat(&cs.cat);
    if flat.is_empty() {
        cs.active_key.clear();
        return;
    }
    let valid = find_key(&cs.active_key)
        .map(|(vi, ei)| flat.iter().any(|(a, b)| *a == vi && *b == ei))
        .unwrap_or(false);
    if !valid {
        cs.active_key = key_for(flat[0].0, flat[0].1);
    }
    if let Some(idx) = flat.iter().position(|(vi, ei)| key_for(*vi, *ei) == cs.active_key) {
        cs.sel = idx;
    }
    // 找到当前条目所在版本组，确保页码可见
    let groups = groups_for_cat(&cs.cat);
    if let Some((vi, _)) = find_key(&cs.active_key) {
        if let Some(gi) = groups.iter().position(|(gv, _)| *gv == vi) {
            let total_pages = ((groups.len() + PAGE_SIZE - 1) / PAGE_SIZE).max(1);
            let want_page = gi / PAGE_SIZE + 1;
            if cs.page == 0 || cs.page > total_pages {
                cs.page = want_page;
            }
            if (cs.page - 1) * PAGE_SIZE > gi || cs.page * PAGE_SIZE <= gi {
                cs.page = want_page;
            }
        }
    }
}

/// 左侧首页更新栏点条目进入全屏：带入分类、条目、列表滚动位置。
pub fn open_with(ui: &Ui, key: &str, cat: &str, left_scroll: f32) {
    let mut cs = widgets::load_state(ui, "home_cl_view", ClViewState::default);
    cs.open = true;
    cs.cat = if CATS.iter().any(|(c, _)| *c == cat) { cat.to_string() } else { "all".to_string() };
    cs.active_key = key.to_string();
    if find_key(key).is_none() {
        let flat = flat_for_cat(&cs.cat);
        cs.active_key = flat.first().map(|(vi, ei)| key_for(*vi, *ei)).unwrap_or_default();
    }
    cs.query.clear();
    cs.scroll = 0.0;
    cs.left_scroll = left_scroll.max(0.0);
    cs.page = 0;
    ensure_active(&mut cs);
    widgets::save_state(ui, "home_cl_view", cs);
}

/// 首页左栏复用：读取当前分类 / 高亮条目（返回首页后保持）。
pub fn current_selection(ui: &Ui) -> (String, String, f32) {
    let cs: ClViewState = widgets::load_state(ui, "home_cl_view", ClViewState::default);
    (cs.cat, cs.active_key, cs.left_scroll)
}

/// 首页左栏切换分类：写回 ClViewState（分类 / 默认首条 / 页码 / 滚动），返回首页后全屏视图也沿用。
pub fn set_rail_cat(ui: &Ui, cat: &str) {
    let mut cs: ClViewState = widgets::load_state(ui, "home_cl_view", ClViewState::default);
    let valid = CATS.iter().any(|(c, _)| *c == cat);
    let cat = if valid { cat } else { "all" };
    set_cat(&mut cs, cat);
    cs.page = 1;
    widgets::save_state(ui, "home_cl_view", cs);
}

/// 首页左栏「查看全部」：全屏打开最新版本总公告（分类 all）。
pub fn open_all_latest(ui: &Ui) {
    let mut cs: ClViewState = widgets::load_state(ui, "home_cl_view", ClViewState::default);
    cs.open = true;
    cs.cat = "all".to_string();
    cs.active_key = key_for(0, 0);
    cs.query.clear();
    cs.scroll = 0.0;
    cs.left_scroll = 0.0;
    cs.page = 1;
    widgets::save_state(ui, "home_cl_view", cs);
}

fn wrap_h(ui: &Ui, text: &str, size: f32, max_w: f32, row_h: f32) -> f32 {
    let fid = widgets::font(size);
    let mut total = 0.0;
    for para in text.split('\n') {
        let g = ui.painter().layout(para.to_owned(), fid.clone(), Color32::WHITE, max_w.max(24.0));
        total += g.size().y.max(row_h);
    }
    total
}

fn draw_wrapped(ui: &Ui, clip: Rect, x: f32, y: f32, w: f32, text: &str, size: f32, color: Color32, row_h: f32) -> f32 {
    widgets::draw_wrapped(ui, clip, Pos2::new(x, y), w, text, size, color, row_h)
}

fn draw_doc_icon(p: &egui::Painter, r: Rect, c: Color32) {
    // 与 Web `#i-doc` 同源的文档线性图标（14px）
    p.rect_stroke(r.shrink2(Vec2::new(2.0, 1.0)), 1.5, Stroke::new(1.3, c));
    p.line_segment([Pos2::new(r.left() + 5.0, r.center().y), Pos2::new(r.right() - 4.0, r.center().y)], Stroke::new(1.1, c));
    p.line_segment([Pos2::new(r.left() + 5.0, r.center().y + 3.0), Pos2::new(r.right() - 6.0, r.center().y + 3.0)], Stroke::new(1.1, c));
}

/// 28px 搜索框（Web `.cl-searchbox`：bg-sunken + 1px line-1，focus accent + focus ring）。
fn cl_search(ui: &mut Ui, t: &Tokens, clip: Rect, r: Rect, id: &str, value: &mut String, hint: &str) -> egui::Response {
    let p = ui.painter().with_clip_rect(clip);
    let rad = t.r(1);
    p.rect_filled(r, rad, t.bg_sunken);
    p.rect_stroke(r.shrink(0.5), rad, Stroke::new(1.0, t.line1));
    crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(r.left() + 16.0, r.center().y), Vec2::splat(14.0)), "search", t.fg3, 1.7);
    let clear_w = if value.is_empty() { 0.0 } else { 26.0 };
    let inner = Rect::from_min_max(Pos2::new(r.left() + 29.0, r.top() + 3.0), Pos2::new(r.right() - 6.0 - clear_w, r.bottom() - 3.0));
    let resp = widgets::hosted(ui, inner, |ui| {
        ui.add(
            egui::TextEdit::singleline(value)
                .id(egui::Id::new(("cl-search", id)))
                .frame(false)
                .font(widgets::font(13.0))
                .text_color(t.fg1)
                .hint_text(egui::RichText::new(hint).color(t.fg3).size(12.0))
                .margin(egui::Margin::symmetric(0.0, 1.0))
                .desired_width(inner.width()),
        )
    });
    if resp.has_focus() {
        ui.painter().with_clip_rect(clip).rect_stroke(r.shrink(0.5), rad, Stroke::new(1.0, t.accent));
        ui.painter().with_clip_rect(clip).rect_stroke(r.expand(2.0), rad + 2.0, Stroke::new(2.0, t.focus));
    }
    if !value.is_empty() {
        let cr = Rect::from_min_size(Pos2::new(r.right() - 26.0, r.center().y - 11.0), Vec2::splat(22.0));
        let cresp = ui.interact(cr, ui.id().with(("cl-search-clear", id)), Sense::click());
        let ep = ui.painter().with_clip_rect(clip);
        if cresp.hovered() {
            ep.rect_filled(cr, t.r(1), t.hover);
        }
        widgets::draw_icon(&ep, Rect::from_center_size(cr.center(), Vec2::splat(12.0)), widgets::Icon::Close, if cresp.hovered() { t.fg1 } else { t.fg3 });
        if cresp.clicked() {
            value.clear();
        }
    }
    resp
}

fn small_btn(ui: &mut Ui, t: &Tokens, clip: Rect, r: Rect, id: impl std::hash::Hash, label: &str, active: bool, enabled: bool) -> egui::Response {
    let p = ui.painter().with_clip_rect(clip);
    let resp = ui.interact(r, ui.id().with(id), if enabled { Sense::click() } else { Sense::hover() });
    let rad = t.r(1);
    let bg = if active { t.accent } else if resp.hovered() && enabled { t.bg_raised } else { t.bg_raised };
    let edge = if active { t.accent } else if resp.hovered() && enabled { t.accent_line } else { t.line1 };
    let fg = if !enabled { alpha(t.fg1, 40.0) } else if active { t.fg_on_accent } else if resp.hovered() { t.accent_ink } else { t.fg1 };
    p.rect_filled(r, rad, if !enabled { alpha(t.bg_raised, 60.0) } else { bg });
    p.rect_stroke(r.shrink(0.5), rad, Stroke::new(1.0, edge));
    if resp.has_focus() {
        p.rect_stroke(r.expand(1.0), rad + 1.0, Stroke::new(2.0, t.focus));
    }
    widgets::draw_text(ui, clip, r, label, 11.5, fg, Align2::CENTER_CENTER);
    resp
}

/// 等宽分类网格：窄 3×2、宽 6 列；返回占用高度与各项 rect 供绘制。
fn cat_grid_rects(area: Rect) -> ([Rect; 6], f32) {
    let inner_x = area.left() + 12.0;
    let inner_w = (area.width() - 24.0).max(40.0);
    let gap = 4.0;
    let cols = if inner_w >= 6.0 * 72.0 + 5.0 * gap {
        6
    } else if inner_w >= 3.0 * 72.0 + 2.0 * gap {
        3
    } else {
        2
    };
    let rows = (CATS.len() + cols - 1) / cols;
    let cw = (inner_w - gap * (cols - 1) as f32) / cols as f32;
    let mut rects = [Rect::NOTHING; 6];
    for (i, slot) in rects.iter_mut().enumerate() {
        let col = i % cols;
        let row = i / cols;
        *slot = Rect::from_min_size(Pos2::new(inner_x + col as f32 * (cw + gap), area.top() + 8.0 + row as f32 * (28.0 + gap)), Vec2::new(cw, 28.0));
    }
    let h = 8.0 + rows as f32 * 28.0 + (rows.saturating_sub(1)) as f32 * gap + 10.0;
    (rects, h)
}

pub fn draw(ui: &mut Ui, st: &mut AppState, t: &Tokens, full: Rect) {
    let mut cs: ClViewState = widgets::load_state(ui, "home_cl_view", ClViewState::default);
    let clip = full;
    let esc = ui.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Escape, pressed: true, .. })));
    if esc {
        cs.open = false;
        widgets::save_state(ui, "home_cl_view", cs);
        return;
    }
    ensure_active(&mut cs);

    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(full, 0.0, t.bg_surface);

    // ---------- 顶栏 40px（与首页/手册统一）----------
    let top_h = 40.0;
    let top = Rect::from_min_size(full.min, Vec2::new(full.width(), top_h));
    p.rect_filled(top, 0.0, t.bg_surface);
    p.line_segment([Pos2::new(top.left(), top.bottom() - 0.5), Pos2::new(top.right(), top.bottom() - 0.5)], Stroke::new(1.0, t.line1));

    // 左上「更新记录 + 版本」chip
    {
        let latest = changelog_data::LATEST_VERSION;
        let label = "更新记录";
        let tw = widgets::bold_width(ui, label, 12.0);
        let vw = widgets::text_width(ui, latest, 10.5) + 10.0;
        let chip_w = 9.0 + 14.0 + 5.0 + tw + 5.0 + vw + 8.0;
        let chip = Rect::from_min_size(Pos2::new(top.left() + 14.0, top.center().y - 14.0), Vec2::new(chip_w, 28.0));
        let cp = ui.painter().with_clip_rect(clip);
        cp.rect_filled(chip, t.r(1), t.bg_surface);
        cp.rect_stroke(chip.shrink(0.5), t.r(1), Stroke::new(1.0, t.line2));
        let ic = Rect::from_min_size(Pos2::new(chip.left() + 9.0, chip.center().y - 7.0), Vec2::splat(14.0));
        draw_doc_icon(&cp, ic, t.fg1);
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(ic.right() + 5.0, chip.top()), Vec2::new(tw + 2.0, chip.height())), label, 12.0, t.fg1, Align2::LEFT_CENTER);
        let pill = Rect::from_min_size(Pos2::new(ic.right() + 5.0 + tw + 5.0, chip.center().y - 8.0), Vec2::new(vw, 16.0));
        cp.rect_filled(pill, t.r(1), t.accent_soft);
        widgets::draw_text(ui, clip, pill, latest, 10.5, t.accent_ink, Align2::CENTER_CENTER);
    }

    // 右上：返回首页 + 搜索本篇公告
    let mut rx = top.right() - 14.0;
    let back_w = 104.0;
    let back_r = Rect::from_min_size(Pos2::new(rx - back_w, top.center().y - 14.0), Vec2::new(back_w, 28.0));
    rx = back_r.left() - 8.0;
    {
        let resp = ui.interact(back_r, ui.id().with("cl-view-back"), Sense::click());
        let cp = ui.painter().with_clip_rect(clip);
        let hov = resp.hovered();
        cp.rect_filled(back_r, t.r(1), if hov { t.accent_soft } else { t.bg_surface });
        cp.rect_stroke(back_r.shrink(0.5), t.r(1), Stroke::new(1.0, if hov { t.accent_line } else { t.line2 }));
        if resp.has_focus() {
            cp.rect_stroke(back_r.expand(1.0), t.r(1) + 1.0, Stroke::new(2.0, t.focus));
        }
        let fg = if hov { t.accent_ink } else { t.fg1 };
        crate::svgicon::draw(&cp, Rect::from_center_size(Pos2::new(back_r.left() + 17.0, back_r.center().y), Vec2::splat(14.0)), "arrow-up", fg, 1.8);
        let tw = widgets::bold_width(ui, "返回首页", 12.0);
        widgets::draw_bold(ui, clip, Rect::from_min_max(Pos2::new(back_r.left() + 28.0, back_r.top()), Pos2::new(back_r.right() - 8.0, back_r.bottom())), "返回首页", 12.0, fg, Align2::LEFT_CENTER);
        let _ = tw;
        if resp.on_hover_text("返回首页（Esc）").clicked() {
            cs.open = false;
            widgets::save_state(ui, "home_cl_view", cs);
            return;
        }
    }
    let search_w = (top.width() * 0.32).clamp(140.0, 260.0).min((rx - (top.left() + 220.0)).max(100.0));
    let sr = Rect::from_min_size(Pos2::new(rx - search_w, top.center().y - 14.0), Vec2::new(search_w, 28.0));
    cl_search(ui, t, clip, sr, "cl-view", &mut cs.query, "搜索本篇公告…");

    // 过滤与分页
    let groups = groups_for_cat(&cs.cat);
    let total_pages = ((groups.len() + PAGE_SIZE - 1) / PAGE_SIZE).max(1);
    cs.page = cs.page.clamp(1, total_pages);
    let flat = flat_for_cat(&cs.cat);
    let count = flat.len();
    ensure_active(&mut cs);

    // 键盘翻页（非输入态）
    if !ui.ctx().wants_keyboard_input() {
        let keys: Vec<Key> = ui.input(|i| {
            i.raw.events.iter().filter_map(|e| match e {
                egui::Event::Key { key, pressed: true, .. } => Some(*key),
                _ => None,
            }).collect()
        });
        if keys.contains(&Key::PageDown) && cs.page + 1 < total_pages {
            cs.page += 1;
            cs.left_scroll = 0.0;
        } else if keys.contains(&Key::PageUp) && cs.page > 1 {
            cs.page -= 1;
            cs.left_scroll = 0.0;
        }
    }

    // ---------- 左栏 300px ----------
    let left_w = 300.0_f32.min((full.width() * 0.42).max(236.0));
    let left = Rect::from_min_max(Pos2::new(full.left(), top.bottom()), Pos2::new(full.left() + left_w, full.bottom()));
    p.rect_filled(left, 0.0, t.bg_surface);
    p.line_segment([Pos2::new(left.right() - 0.5, left.top()), Pos2::new(left.right() - 0.5, left.bottom())], Stroke::new(1.0, t.line1));

    // 左侧头部 40px
    let shead = Rect::from_min_size(left.min, Vec2::new(left.width(), 40.0));
    p.rect_filled(shead, 0.0, t.bg_sunken);
    p.line_segment([Pos2::new(shead.left(), shead.bottom() - 0.5), Pos2::new(shead.right(), shead.bottom() - 0.5)], Stroke::new(1.0, t.line1));
    {
        let ic = Rect::from_min_size(Pos2::new(shead.left() + 12.0, shead.center().y - 7.0), Vec2::splat(14.0));
        draw_doc_icon(&ui.painter().with_clip_rect(clip), ic, t.fg1);
        let tw = widgets::bold_width(ui, "更新记录", 13.0);
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(ic.right() + 6.0, shead.top()), Vec2::new(tw + 2.0, shead.height())), "更新记录", 13.0, t.fg1, Align2::LEFT_CENTER);
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(ic.right() + 6.0 + tw + 6.0, shead.top()), Vec2::new(70.0, shead.height())), &format!("{count} 篇"), 11.0, t.fg3, Align2::LEFT_CENTER);
        // 关闭按钮（×，22px，右 12px 对齐）
        let cr = Rect::from_min_size(Pos2::new(shead.right() - 12.0 - 22.0, shead.center().y - 11.0), Vec2::splat(22.0));
        let cresp = ui.interact(cr, ui.id().with("cl-side-close"), Sense::click());
        let cp = ui.painter().with_clip_rect(clip);
        if cresp.hovered() {
            cp.rect_filled(cr, t.r(1), t.hover);
        }
        if cresp.has_focus() {
            cp.rect_stroke(cr.expand(1.0), t.r(1) + 1.0, Stroke::new(2.0, t.focus));
        }
        widgets::draw_icon(&cp, Rect::from_center_size(cr.center(), Vec2::splat(12.0)), widgets::Icon::Close, if cresp.hovered() { t.fg1 } else { t.fg3 });
        if cresp.on_hover_text("关闭更新记录（返回首页）").clicked() {
            cs.open = false;
            widgets::save_state(ui, "home_cl_view", cs);
            return;
        }
    }

    // 分类等宽网格（左缘 12px 对齐、28px 高、4px gap）
    let cats_area = Rect::from_min_max(Pos2::new(left.left(), shead.bottom()), Pos2::new(left.right(), shead.bottom() + 100.0));
    let (cat_rects, cats_h) = cat_grid_rects(cats_area);
    for (i, (key, label)) in CATS.iter().enumerate() {
        let r = cat_rects[i];
        let resp = ui.interact(r, ui.id().with(("cl-cat", i)), Sense::click());
        let on = cs.cat == *key;
        let cp = ui.painter().with_clip_rect(clip);
        let bg = if on { t.accent_soft } else if resp.hovered() { t.bg_raised } else { t.bg_sunken };
        let edge = if on { t.accent_line } else if resp.hovered() { t.accent_line } else { t.line1 };
        cp.rect_filled(r, t.r(1), bg);
        cp.rect_stroke(r.shrink(0.5), t.r(1), Stroke::new(1.0, edge));
        if resp.has_focus() {
            cp.rect_stroke(r.expand(1.0), t.r(1) + 1.0, Stroke::new(2.0, t.focus));
        }
        let fg = if on { t.accent_ink } else { t.fg2 };
        if on {
            widgets::draw_bold(ui, clip, r.shrink2(Vec2::new(4.0, 0.0)), label, 12.0, fg, Align2::CENTER_CENTER);
        } else {
            widgets::draw_text(ui, clip, r.shrink2(Vec2::new(4.0, 0.0)), label, 12.0, fg, Align2::CENTER_CENTER);
        }
        if resp.clicked() && cs.cat != *key {
            set_cat(&mut cs, key);
            cs.page = 1;
        }
    }
    let cats_bottom = shead.bottom() + cats_h;
    p.line_segment([Pos2::new(left.left(), cats_bottom - 0.5), Pos2::new(left.right(), cats_bottom - 0.5)], Stroke::new(1.0, t.line1));

    // 底部分页 40px
    let pager_h = 40.0;
    let pager = Rect::from_min_max(Pos2::new(left.left(), left.bottom() - pager_h), left.max);
    let list_area = Rect::from_min_max(Pos2::new(left.left(), cats_bottom), Pos2::new(left.right(), pager.top()));
    let list_clip = clip.intersect(list_area);

    // 列表（按版本分组，每页 10 组）
    let page_start_g = (cs.page - 1) * PAGE_SIZE;
    let page_groups: Vec<(usize, Vec<usize>)> = groups.iter().skip(page_start_g).take(PAGE_SIZE).cloned().collect();
    // 量列表总高
    let row_h = 28.0;
    let group_head_h = 26.0;
    let mut list_total = 6.0;
    for (_, es) in &page_groups {
        list_total += group_head_h + es.len() as f32 * row_h + 8.0;
    }
    list_total += 12.0;
    if ui.rect_contains_pointer(list_area) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.01 {
            cs.left_scroll = (cs.left_scroll - dy).max(0.0);
        }
    }
    let max_ls = (list_total - list_area.height()).max(0.0);
    cs.left_scroll = cs.left_scroll.clamp(0.0, max_ls);
    if page_groups.is_empty() {
        widgets::draw_text(ui, clip, list_area, "该分类下暂无更新记录", 13.5, t.fg3, Align2::CENTER_CENTER);
    } else {
        let mut y = list_area.top() + 6.0 - cs.left_scroll;
        let lp = ui.painter().with_clip_rect(list_clip);
        let mut clicked_key: Option<String> = None;
        for (gi_local, (vi, es)) in page_groups.iter().enumerate() {
            let v = &changelog_data::VERSIONS[*vi];
            // 版本组头
            let gh = Rect::from_min_size(Pos2::new(list_area.left() + 12.0, y + 3.0), Vec2::new(list_area.width() - 22.0, group_head_h - 6.0));
            if y + group_head_h >= list_area.top() - 4.0 && y <= list_area.bottom() + 4.0 {
                let vw = widgets::bold_width(ui, v.version, 12.0);
                widgets::draw_bold(ui, list_clip, Rect::from_min_size(Pos2::new(gh.left() + 7.0, gh.top()), Vec2::new(vw + 4.0, gh.height())), v.version, 12.0, t.fg1, Align2::LEFT_CENTER);
                let mut x = gh.left() + 7.0 + vw + 6.0;
                if v.current {
                    let now_txt = "当前";
                    let nw = widgets::text_width(ui, now_txt, 10.5) + 12.0;
                    let pill = Rect::from_min_size(Pos2::new(x, gh.center().y - 8.0), Vec2::new(nw, 16.0));
                    lp.rect_filled(pill, t.r(1), t.ok_soft);
                    lp.rect_stroke(pill, t.r(1), Stroke::new(1.0, alpha(t.ok, 92.0)));
                    widgets::draw_text(ui, list_clip, pill, now_txt, 10.5, t.ok_ink, Align2::CENTER_CENTER);
                }
                widgets::draw_text(ui, list_clip, Rect::from_min_size(Pos2::new(gh.right() - 80.0, gh.top()), Vec2::new(80.0, gh.height())), v.date, 11.0, t.fg3, Align2::RIGHT_CENTER);
            }
            y += group_head_h;
            for ei in es {
                let e = &v.entries[*ei];
                let key = key_for(*vi, *ei);
                let overview = is_overview(e);
                let row_x = if overview { list_area.left() + 12.0 } else { list_area.left() + 22.0 };
                let row_w = list_area.right() - 10.0 - row_x;
                let r = Rect::from_min_size(Pos2::new(row_x, y + 1.0), Vec2::new(row_w, row_h - 2.0));
                if r.bottom() > list_area.top() - 4.0 && r.top() < list_area.bottom() + 4.0 {
                    let resp = ui.interact(r, ui.id().with(("cl-row", *vi, *ei)), Sense::click());
                    let rp = ui.painter().with_clip_rect(list_clip);
                    let active = cs.active_key == key;
                    if active {
                        rp.rect_filled(r, t.r(1), t.accent_soft);
                        rp.rect_filled(Rect::from_min_size(r.min, Vec2::new(if overview { 3.0 } else { 3.0 }, r.height())), 0.0, t.accent);
                        rp.rect_stroke(r.shrink(0.5), t.r(1), Stroke::new(1.0, t.accent_line));
                    } else if overview {
                        rp.rect_filled(r, t.r(1), alpha(t.accent_soft, 45.0));
                    } else if resp.hovered() {
                        rp.rect_filled(r, t.r(1), t.hover);
                    }
                    if !overview && !active {
                        // 子条目左侧 2px 竖线（缩进层级）
                        rp.rect_filled(Rect::from_min_size(Pos2::new(r.left() - 8.0, r.top() + 2.0), Vec2::new(2.0, r.height() - 4.0)), 1.0, t.line2);
                    }
                    if resp.has_focus() {
                        rp.rect_stroke(r.expand(1.0), t.r(1) + 1.0, Stroke::new(2.0, t.focus));
                    }
                    let (cbg, cfg) = cat_colors(e.category, t);
                    let ctxt = cat_label(e.category);
                    let cw = (widgets::text_width(ui, ctxt, 10.5) + 10.0).max(46.0);
                    let chip = Rect::from_min_size(Pos2::new(r.left() + 6.0, r.center().y - 9.0), Vec2::new(cw, 18.0));
                    rp.rect_filled(chip, t.r(1), cbg);
                    if e.category == "summary" {
                        rp.rect_stroke(chip, t.r(1), Stroke::new(1.0, t.accent_line));
                    }
                    widgets::draw_text(ui, list_clip, chip, ctxt, 10.5, cfg, Align2::CENTER_CENTER);
                    let title = if e.short_title.is_empty() { v.title } else { e.short_title };
                    let tf = if active { t.accent_ink } else if overview { t.fg1 } else { t.fg2 };
                    let tr = Rect::from_min_max(Pos2::new(chip.right() + 6.0, r.top()), Pos2::new(r.right() - 4.0, r.bottom()));
                    if overview || active {
                        widgets::draw_bold_fit(ui, list_clip, tr, title, 12.0, tf, Align2::LEFT_CENTER);
                    } else {
                        widgets::draw_text_fit(ui, list_clip, tr, title, 12.0, tf, Align2::LEFT_CENTER);
                    }
                    if resp.clicked() {
                        clicked_key = Some(key);
                    }
                }
                y += row_h;
            }
            // 组底分隔线
            let ly = y + 4.0;
            if ly > list_area.top() && ly < list_area.bottom() && gi_local + 1 < page_groups.len() {
                lp.line_segment([Pos2::new(list_area.left() + 12.0, ly), Pos2::new(list_area.right() - 10.0, ly)], Stroke::new(1.0, t.line1));
            }
            y += 8.0;
        }
        if let Some(k) = clicked_key {
            cs.active_key = k;
            cs.query.clear();
            cs.scroll = 0.0;
        }
    }
    // 左栏滚动条
    if max_ls > 0.5 {
        let lp = ui.painter().with_clip_rect(list_clip);
        let track = Rect::from_min_max(Pos2::new(list_area.right() - 8.0, list_area.top() + 4.0), Pos2::new(list_area.right() - 4.0, list_area.bottom() - 4.0));
        lp.rect_filled(track, 2.0, alpha(t.fg3, 18.0));
        let th = (list_area.height() / list_total * track.height()).max(28.0);
        let ty = track.top() + (cs.left_scroll / max_ls) * (track.height() - th);
        lp.rect_filled(Rect::from_min_size(Pos2::new(track.left(), ty), Vec2::new(track.width(), th)), 2.0, alpha(t.fg3, 90.0));
    }

    // 分页条
    {
        let pp = ui.painter().with_clip_rect(clip);
        pp.rect_filled(pager, 0.0, t.bg_sunken);
        pp.line_segment([Pos2::new(pager.left(), pager.top() + 0.5), Pos2::new(pager.right(), pager.top() + 0.5)], Stroke::new(1.0, t.line1));
        let mut labels: Vec<(String, usize)> = Vec::new();
        if total_pages <= 7 {
            for i in 1..=total_pages {
                labels.push((i.to_string(), i));
            }
        } else {
            labels.push(("1".into(), 1));
            if cs.page > 3 {
                labels.push(("…".into(), 0));
            }
            let lo = cs.page.saturating_sub(1).max(2);
            let hi = (cs.page + 1).min(total_pages - 1);
            for i in lo..=hi {
                labels.push((i.to_string(), i));
            }
            if cs.page + 2 < total_pages {
                labels.push(("…".into(), 0));
            }
            labels.push((total_pages.to_string(), total_pages));
        }
        // 估算宽度居中
        let bw = 24.0;
        let gap = 3.0;
        let nav_w = bw * 2.0 + gap * 2.0;
        let pages_w: f32 = labels.iter().map(|(s, _)| if s == "…" { 16.0 } else { bw } + gap).sum();
        let total_w = nav_w + pages_w;
        let mut px = pager.center().x - total_w * 0.5;
        let by = pager.center().y - 12.0;
        if small_btn(ui, t, clip, Rect::from_min_size(Pos2::new(px, by), Vec2::new(bw, 24.0)), "cl-first", "«", false, cs.page > 1).clicked() && cs.page > 1 {
            cs.page = 1;
            cs.left_scroll = 0.0;
        }
        px += bw + gap;
        if small_btn(ui, t, clip, Rect::from_min_size(Pos2::new(px, by), Vec2::new(bw, 24.0)), "cl-prev", "‹", false, cs.page > 1).clicked() && cs.page > 1 {
            cs.page -= 1;
            cs.left_scroll = 0.0;
        }
        px += bw + gap;
        for (idx, (txt, pg)) in labels.iter().enumerate() {
            let w = if txt == "…" { 16.0 } else { bw };
            let r = Rect::from_min_size(Pos2::new(px, by), Vec2::new(w, 24.0));
            if *pg == 0 {
                widgets::draw_text(ui, clip, r, "…", 11.5, t.fg3, Align2::CENTER_CENTER);
            } else if small_btn(ui, t, clip, r, ("cl-pg", *pg, idx), txt, *pg == cs.page, true).clicked() && *pg != cs.page {
                cs.page = *pg;
                cs.left_scroll = 0.0;
            }
            px += w + gap;
        }
        if small_btn(ui, t, clip, Rect::from_min_size(Pos2::new(px, by), Vec2::new(bw, 24.0)), "cl-next", "›", false, cs.page < total_pages).clicked() && cs.page < total_pages {
            cs.page += 1;
            cs.left_scroll = 0.0;
        }
        px += bw + gap;
        if small_btn(ui, t, clip, Rect::from_min_size(Pos2::new(px, by), Vec2::new(bw, 24.0)), "cl-last", "»", false, cs.page < total_pages).clicked() && cs.page < total_pages {
            cs.page = total_pages;
            cs.left_scroll = 0.0;
        }
    }

    // ---------- 右栏文章 ----------
    let right = Rect::from_min_max(Pos2::new(left.right(), top.bottom()), full.max);
    p.rect_filled(right, 0.0, t.bg_surface);
    let rclip = clip.intersect(right);

    let active = find_key(&cs.active_key);
    if let Some((vi, ei)) = active {
        let v = &changelog_data::VERSIONS[vi];
        let e = &v.entries[ei];
        let pad_x = if right.width() < 760.0 { 20.0 } else { 42.0 };
        let cw_max = (right.width() - pad_x * 2.0).min(880.0).max(200.0);
        let x0 = right.left() + (right.width() - cw_max) * 0.5;
        let q = cs.query.trim().to_string();
        let overview = is_overview(e);
        // 非总公告：回总公告链接
        let overview_idx = v.entries.iter().position(is_overview);
        let back_link = !overview && overview_idx.is_some();
        // 过滤后的分节（查询为空时保留全部）
        // 先量高度
        let mut total_h = 28.0; // 顶部间距
        if back_link {
            total_h += 34.0;
        }
        let title = format!("{} {}", v.version, e.short_title);
        total_h += wrap_h(ui, &title, 24.0, cw_max, 32.0) + 4.0;
        total_h += 26.0; // date/current 行
        let sub_txt = if v.summary.is_empty() { format!("版本主题：{}", v.title) } else { format!("版本主题：{} —— {}", v.title, v.summary) };
        total_h += wrap_h(ui, &sub_txt, 13.5, cw_max, 22.0) + 12.0;
        total_h += 26.0 + 12.0 + 14.0; // 分类 bar + 分隔线后间距
        let mut sec_heights: Vec<f32> = Vec::new();
        for s in e.sections {
            if !sec_matches(s, &q) {
                sec_heights.push(0.0);
                continue;
            }
            let mut h = 26.0 + 12.0; // h2 + margin
            for it in s.items {
                if !item_matches(it, &q) {
                    continue;
                }
                if !it.sub.is_empty() && contains_ci(it.sub, &q) {
                    h += 26.0;
                } else if !it.sub.is_empty() && it.bullets.iter().any(|b| contains_ci(b, &q)) {
                    h += 26.0;
                }
                for b in it.bullets {
                    if !contains_ci(b, &q) {
                        continue;
                    }
                    let clean = strip_md(b);
                    h += wrap_h(ui, &clean, 13.5, cw_max - 26.0, 22.0).max(22.0) + 4.0;
                }
                h += 4.0;
            }
            h += 8.0;
            sec_heights.push(h);
        }
        for h in &sec_heights {
            total_h += h;
        }
        let sub_entries: Vec<usize> = if overview {
            v.entries.iter().enumerate().filter(|(_, x)| !is_overview(x)).map(|(i, _)| i).collect()
        } else {
            Vec::new()
        };
        if overview && q.is_empty() && !sub_entries.is_empty() {
            total_h += 30.0 + sub_entries.len() as f32 * 42.0 + 12.0;
        }
        // 上/下一条
        let flat_idx = flat.iter().position(|(a, b)| *a == vi && *b == ei).unwrap_or(0);
        total_h += 30.0 + 54.0;
        total_h += 56.0; // 底部留白
        let view_h = right.height();
        let max_scroll = (total_h - view_h).max(0.0);
        if ui.rect_contains_pointer(right) {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.01 {
                cs.scroll = (cs.scroll - dy).clamp(0.0, max_scroll);
            }
        }
        cs.scroll = cs.scroll.clamp(0.0, max_scroll);

        let ap = ui.painter().with_clip_rect(rclip);
        let mut y = right.top() + 28.0 - cs.scroll;

        // 返回总公告链接
        if let (true, Some(oi)) = (back_link, overview_idx) {
            let label = format!("↑ 返回 {} 总更新公告", v.version);
            let w = widgets::bold_width(ui, &label, 12.0) + 20.0;
            let r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 24.0));
            let resp = ui.interact(r, ui.id().with("cl-parent-link"), Sense::click());
            let hov = resp.hovered();
            ap.rect_filled(r, 12.0, if hov { t.accent } else { t.accent_soft });
            ap.rect_stroke(r.shrink(0.5), 12.0, Stroke::new(1.0, t.accent_line));
            if resp.has_focus() {
                ap.rect_stroke(r.expand(1.0), 13.0, Stroke::new(2.0, t.focus));
            }
            widgets::draw_bold(ui, rclip, r, &label, 12.0, if hov { t.fg_on_accent } else { t.accent_ink }, Align2::CENTER_CENTER);
            if resp.clicked() {
                cs.active_key = key_for(vi, oi);
                cs.scroll = 0.0;
                cs.query.clear();
            }
            y += 34.0;
        }

        // 标题行（h1 可换行）
        let title_h = wrap_h(ui, &title, 24.0, cw_max, 32.0).max(32.0);
        draw_wrapped(ui, rclip, x0, y, cw_max, &title, 24.0, t.fg1, 32.0);
        y += title_h + 4.0;
        // 日期行 + 当前 pill
        {
            let date_txt = format!("（{}）", v.date);
            let dw = widgets::text_width(ui, &date_txt, 13.5);
            widgets::draw_text(ui, rclip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(dw + 8.0, 22.0)), &date_txt, 13.5, t.fg3, Align2::LEFT_CENTER);
            if v.current {
                let pr = Rect::from_min_size(Pos2::new(x0 + dw + 8.0, y + 2.0), Vec2::new(38.0, 18.0));
                ap.rect_filled(pr, t.r(1), t.ok_soft);
                ap.rect_stroke(pr.shrink(0.5), t.r(1), Stroke::new(1.0, alpha(t.ok, 92.0)));
                widgets::draw_text(ui, rclip, pr, "当前", 10.5, t.ok_ink, Align2::CENTER_CENTER);
            }
        }
        y += 26.0;
        // 版本小结
        y += draw_wrapped(ui, rclip, x0, y, cw_max, &sub_txt, 13.5, t.fg2, 22.0) + 12.0;
        // 分类大标签 + 复制本条
        {
            let (cbg, cfg) = cat_colors(e.category, t);
            let ctxt = cat_label(e.category);
            let cw = widgets::text_width(ui, ctxt, 11.5) + 16.0;
            let cr = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 24.0));
            ap.rect_filled(cr, t.r(1), cbg);
            if e.category == "summary" {
                ap.rect_stroke(cr.shrink(0.5), t.r(1), Stroke::new(1.0, t.accent_line));
            }
            widgets::draw_text(ui, rclip, cr, ctxt, 11.5, cfg, Align2::CENTER_CENTER);
            let copy_r = Rect::from_min_size(Pos2::new(x0 + cw_max - 104.0, y), Vec2::new(104.0, 24.0));
            if widgets::button_ex(ui, "cl-copy-entry", copy_r, "复制本条内容", BtnStyle::Ghost, t, true, Some(11.5)).clicked() {
                let mut txt = format!("{} {} [{}]\n{}\n", v.version, v.date, cat_label(e.category), title);
                for s in e.sections {
                    txt.push_str(&format!("\n{}\n", s.heading));
                    for it in s.items {
                        if !it.sub.is_empty() {
                            txt.push_str(&format!("  {}\n", it.sub));
                        }
                        for b in it.bullets {
                            txt.push_str(&format!("  - {}\n", strip_md(b)));
                        }
                    }
                }
                ui.ctx().copy_text(txt);
                st.toast(ToastLevel::Success, "本条更新内容已复制到剪贴板");
            }
            y += 26.0;
        }
        ap.line_segment([Pos2::new(x0, y), Pos2::new(x0 + cw_max, y)], Stroke::new(1.0, t.line1));
        y += 14.0;

        // 正文小节
        let mut any_visible = false;
        let mut sec_no = 0usize;
        let mut new_active: Option<String> = None;
        for (si, s) in e.sections.iter().enumerate() {
            if !sec_matches(s, &q) {
                continue;
            }
            any_visible = true;
            sec_no += 1;
            let hh = sec_heights.get(si).copied().unwrap_or(0.0);
            let _ = (hh, sec_no);
            if y + 30.0 > right.top() && y < right.bottom() {
                widgets::draw_bold(ui, rclip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw_max, 26.0)), &format!("{}. {}", si + 1, s.heading), 17.5, t.fg1, Align2::LEFT_CENTER);
            }
            y += 26.0;
            ap.line_segment([Pos2::new(x0, y), Pos2::new(x0 + cw_max, y)], Stroke::new(1.0, t.line1));
            y += 12.0;
            for it in s.items {
                if !item_matches(it, &q) {
                    continue;
                }
                if !it.sub.is_empty() {
                    if y + 26.0 > right.top() && y < right.bottom() {
                        ap.rect_filled(Rect::from_min_size(Pos2::new(x0, y + 4.0), Vec2::new(3.0, 18.0)), 0.0, t.accent);
                        widgets::draw_bold(ui, rclip, Rect::from_min_size(Pos2::new(x0 + 10.0, y), Vec2::new(cw_max - 10.0, 26.0)), &strip_md(it.sub), 14.5, t.fg1, Align2::LEFT_CENTER);
                    }
                    y += 26.0;
                }
                for b in it.bullets {
                    if !contains_ci(b, &q) {
                        continue;
                    }
                    let clean = strip_md(b);
                    let bh = wrap_h(ui, &clean, 13.5, cw_max - 26.0, 22.0).max(22.0);
                    if y + bh > right.top() && y < right.bottom() {
                        ap.circle_filled(Pos2::new(x0 + 12.0, y + 11.0), 2.2, t.accent);
                        draw_wrapped(ui, rclip, x0 + 22.0, y, cw_max - 26.0, &clean, 13.5, t.fg1, 22.0);
                    }
                    y += bh + 4.0;
                }
                y += 4.0;
            }
            y += 8.0;
        }
        if !any_visible {
            let msg = if q.is_empty() { "暂无可显示的公告".to_string() } else { format!("本篇公告中没有匹配「{}」的条目。", q) };
            widgets::draw_text(ui, rclip, Rect::from_min_size(Pos2::new(x0, y + 20.0), Vec2::new(cw_max, 24.0)), &msg, 13.5, t.fg3, Align2::LEFT_CENTER);
            y += 60.0;
        }

        // 总公告：本版分更新记录索引卡
        if overview && q.is_empty() && !sub_entries.is_empty() {
            if y + 30.0 > right.top() && y < right.bottom() {
                widgets::draw_bold(ui, rclip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw_max, 26.0)), &format!("本版分更新记录（{} 条）", sub_entries.len()), 17.5, t.fg1, Align2::LEFT_CENTER);
            }
            y += 30.0;
            for xi in &sub_entries {
                let x = &v.entries[*xi];
                let r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw_max, 38.0));
                if r.bottom() > right.top() && r.top() < right.bottom() {
                    let resp = ui.interact(r, ui.id().with(("cl-sub-card", *xi)), Sense::click());
                    let hov = resp.hovered();
                    ap.rect_filled(r, t.r(1), if hov { t.accent_soft } else { t.bg_sunken });
                    ap.rect_stroke(r.shrink(0.5), t.r(1), Stroke::new(1.0, if hov { t.accent_line } else { t.line1 }));
                    if resp.has_focus() {
                        ap.rect_stroke(r.expand(1.0), t.r(1) + 1.0, Stroke::new(2.0, t.focus));
                    }
                    let (cbg, cfg) = cat_colors(x.category, t);
                    let ctxt = cat_label(x.category);
                    let cw = (widgets::text_width(ui, ctxt, 10.5) + 10.0).max(46.0);
                    let chip = Rect::from_min_size(Pos2::new(r.left() + 12.0, r.center().y - 9.0), Vec2::new(cw, 18.0));
                    ap.rect_filled(chip, t.r(1), cbg);
                    widgets::draw_text(ui, rclip, chip, ctxt, 10.5, cfg, Align2::CENTER_CENTER);
                    let tf = if hov { t.accent_ink } else { t.fg1 };
                    widgets::draw_bold_fit(ui, rclip, Rect::from_min_max(Pos2::new(chip.right() + 9.0, r.top()), Pos2::new(r.right() - 64.0, r.bottom())), x.short_title, 13.0, tf, Align2::LEFT_CENTER);
                    widgets::draw_text(ui, rclip, Rect::from_min_max(Pos2::new(r.right() - 60.0, r.top()), Pos2::new(r.right() - 12.0, r.bottom())), "查看 →", 12.0, if hov { t.accent_ink } else { t.fg3 }, Align2::RIGHT_CENTER);
                    if resp.clicked() {
                        new_active = Some(key_for(vi, *xi));
                    }
                }
                y += 42.0;
            }
            y += 12.0;
        }

        // 上/下一条导航
        y += 6.0;
        let prev = if flat_idx > 0 { flat.get(flat_idx - 1).copied() } else { None };
        let next = flat.get(flat_idx + 1).copied();
        let nav_w = ((cw_max - 12.0) * 0.48).min(420.0);
        let nav_h = 54.0;
        if let Some((pv, pe)) = prev {
            let pvx = &changelog_data::VERSIONS[pv];
            let pex = &pvx.entries[pe];
            let r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(nav_w, nav_h));
            if r.bottom() > right.top() && r.top() < right.bottom() {
                let resp = ui.interact(r, ui.id().with("cl-nav-prev"), Sense::click());
                let hov = resp.hovered();
                ap.rect_filled(r, t.r(1), if hov { t.accent_soft } else { t.bg_surface });
                ap.rect_stroke(r.shrink(0.5), t.r(1), Stroke::new(1.0, if hov { t.accent_line } else { t.line1 }));
                if resp.has_focus() {
                    ap.rect_stroke(r.expand(1.0), t.r(1) + 1.0, Stroke::new(2.0, t.focus));
                }
                widgets::draw_text(ui, rclip, Rect::from_min_size(Pos2::new(r.left() + 12.0, r.top() + 7.0), Vec2::new(r.width() - 24.0, 16.0)), "← 较新一条", 11.0, t.fg3, Align2::LEFT_CENTER);
                widgets::draw_bold_fit(ui, rclip, Rect::from_min_size(Pos2::new(r.left() + 12.0, r.top() + 25.0), Vec2::new(r.width() - 24.0, 20.0)), &format!("{} · {}", pvx.version, pex.short_title), 12.5, if hov { t.accent_ink } else { t.fg1 }, Align2::LEFT_CENTER);
                if resp.clicked() {
                    new_active = Some(key_for(pv, pe));
                }
            }
        }
        if let Some((nv, ne)) = next {
            let nvx = &changelog_data::VERSIONS[nv];
            let nex = &nvx.entries[ne];
            let r = Rect::from_min_size(Pos2::new(x0 + cw_max - nav_w, y), Vec2::new(nav_w, nav_h));
            if r.bottom() > right.top() && r.top() < right.bottom() {
                let resp = ui.interact(r, ui.id().with("cl-nav-next"), Sense::click());
                let hov = resp.hovered();
                ap.rect_filled(r, t.r(1), if hov { t.accent_soft } else { t.bg_surface });
                ap.rect_stroke(r.shrink(0.5), t.r(1), Stroke::new(1.0, if hov { t.accent_line } else { t.line1 }));
                if resp.has_focus() {
                    ap.rect_stroke(r.expand(1.0), t.r(1) + 1.0, Stroke::new(2.0, t.focus));
                }
                widgets::draw_text(ui, rclip, Rect::from_min_size(Pos2::new(r.left() + 12.0, r.top() + 7.0), Vec2::new(r.width() - 24.0, 16.0)), "较早一条 →", 11.0, t.fg3, Align2::RIGHT_CENTER);
                widgets::draw_bold_fit(ui, rclip, Rect::from_min_size(Pos2::new(r.left() + 12.0, r.top() + 25.0), Vec2::new(r.width() - 24.0, 20.0)), &format!("{} · {}", nvx.version, nex.short_title), 12.5, if hov { t.accent_ink } else { t.fg1 }, Align2::RIGHT_CENTER);
                if resp.clicked() {
                    new_active = Some(key_for(nv, ne));
                }
            }
        }
        if let Some(k) = new_active {
            cs.active_key = k;
            cs.scroll = 0.0;
            cs.query.clear();
        }

        // 右侧滚动条
        if max_scroll > 0.5 {
            let track = Rect::from_min_max(Pos2::new(right.right() - 10.0, right.top() + 16.0), Pos2::new(right.right() - 5.0, right.bottom() - 16.0));
            ap.rect_filled(track, 2.0, alpha(t.fg3, 22.0));
            let th = (view_h / total_h * track.height()).max(30.0);
            let ty = track.top() + (cs.scroll / max_scroll) * (track.height() - th);
            ap.rect_filled(Rect::from_min_size(Pos2::new(track.left(), ty), Vec2::new(track.width(), th)), 2.0, alpha(t.fg3, 110.0));
        }
    } else {
        widgets::draw_text(ui, rclip, right, "暂无可显示的公告", 14.0, t.fg3, Align2::CENTER_CENTER);
    }

    widgets::save_state(ui, "home_cl_view", cs);
}
