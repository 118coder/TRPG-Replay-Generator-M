//! 更新记录独立双栏整窗视图（`cl-view`）：
//! 左栏 = 分类筛选（全部 / 功能添加 / 体验优化 / BUG修复 / 文档教程）+ 版本目录 + 匹配条目列表（分页）；
//! 右栏 = 选中条目完整小节/子标题/要点正文 + 版本小结；顶栏 = 搜索框 + 上一页/下一页分页 + 返回首页。
//! 状态全部通过 `widgets::load_state` / `save_state` 存本地，无需改共享文件。

use crate::changelog_data::{self, ChEntry, ChVersion};
use crate::widgets::{self, BtnStyle};
use egui::{Align2, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::{alpha, Tokens};

const PAGE_SIZE: usize = 10;

#[derive(Clone)]
pub struct ClViewState {
    pub open: bool,
    pub cat: String, // "all" 或具体 category key
    pub ver: String, // "all" 或具体 version 字符串
    pub query: String,
    pub page: usize,
    pub sel: usize, // 当前页内选中下标 (0..items_on_page.len())
    pub scroll: f32,
    pub left_scroll: f32,
}

impl Default for ClViewState {
    fn default() -> Self {
        Self {
            open: false,
            cat: "all".to_string(),
            ver: "all".to_string(),
            query: String::new(),
            page: 0,
            sel: 0,
            scroll: 0.0,
            left_scroll: 0.0,
        }
    }
}

fn cat_label(cat: &str) -> &'static str {
    match cat {
        "feature" => "功能添加",
        "fix" => "BUG修复",
        "optimize" => "体验优化",
        "docs" => "文档教程",
        _ => "更新",
    }
}

fn cat_colors(cat: &str, t: &Tokens) -> (egui::Color32, egui::Color32) {
    match cat {
        "feature" => (t.info_soft, t.info_ink),
        "fix" => (t.danger_soft, t.danger_ink),
        "optimize" => (t.warn_soft, t.warn_ink),
        "docs" => (t.ok_soft, t.ok_ink),
        _ => (t.bg_sunken, t.fg2),
    }
}

fn strip_md(s: &str) -> String {
    s.replace("**", "").replace('`', "").replace("==", "")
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
    hay.to_lowercase().contains(&q.to_lowercase())
}

/// 收集 `(version_idx, entry_idx)` 的扁平列表，按 `cat` / `ver` / `query` 过滤。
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

pub fn draw(ui: &mut Ui, st: &mut AppState, t: &Tokens, full: Rect) {
    let mut cs = widgets::load_state(ui, "home_cl_view", ClViewState::default);
    let clip = full;
    let esc = ui.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Escape, pressed: true, .. })));
    if esc {
        cs.open = false;
        cs.scroll = 0.0;
        widgets::save_state(ui, "home_cl_view", cs);
        return;
    }

    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(full, 0.0, t.bg_app);

    // 顶栏 52px
    let top_h = 52.0;
    let top = Rect::from_min_size(full.min, Vec2::new(full.width(), top_h));
    p.rect_filled(top, 0.0, t.bg_raised);
    p.line_segment([Pos2::new(top.left(), top.bottom() - 0.5), Pos2::new(top.right(), top.bottom() - 0.5)], Stroke::new(1.0, t.line1));

    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(top.left() + 20.0, top.top()), Vec2::new(220.0, top_h)), "更新记录 · 完整视图", 15.0, t.fg1, Align2::LEFT_CENTER);;

    let mut rx = top.right() - 20.0;
    let back_r = Rect::from_min_size(Pos2::new(rx - 108.0, top.center().y - 14.0), Vec2::new(108.0, 28.0));
    if widgets::button_ex(ui, "cl-view-back", back_r, "返回首页 Esc", BtnStyle::Primary, t, true, Some(12.0)).clicked() {
        cs.open = false;
        cs.scroll = 0.0;
    }
    rx = back_r.left() - 14.0;

    let search_w = (rx - (top.left() + 256.0) - 16.0).clamp(120.0, 420.0);
    let sr = Rect::from_min_size(Pos2::new(top.left() + 246.0, top.center().y - 14.0), Vec2::new(search_w, 28.0));
    widgets::text_input(ui, t, sr, "cl-view-search", &mut cs.query, "搜索更新标题、要点或版本号…");
    if !cs.query.is_empty() {
        let cr = Rect::from_min_size(Pos2::new(sr.right() - 26.0, sr.center().y - 10.0), Vec2::splat(20.0));
        if widgets::button_ex(ui, "cl-view-search-clear", cr, "×", BtnStyle::Icon, t, true, Some(13.0)).clicked() {
            cs.query.clear();
        }
    }

    let filtered = filter_entries(&cs.cat, &cs.ver, &cs.query);
    let total_pages = ((filtered.len() + PAGE_SIZE - 1) / PAGE_SIZE).max(1);
    if cs.page >= total_pages {
        cs.page = total_pages - 1;
    }
    let page_start = cs.page * PAGE_SIZE;
    let page_end = (page_start + PAGE_SIZE).min(filtered.len());
    let page_items = &filtered[page_start.min(filtered.len())..page_end];
    if cs.sel >= page_items.len() {
        cs.sel = 0;
    }

    // 键盘翻页与切换
    if !ui.ctx().wants_keyboard_input() {
        let keys: Vec<Key> = ui.input(|i| {
            i.raw.events.iter().filter_map(|e| match e {
                egui::Event::Key { key, pressed: true, .. } => Some(*key),
                _ => None,
            }).collect()
        });
        if keys.contains(&Key::ArrowDown) && cs.sel + 1 < page_items.len() {
            cs.sel += 1;
            cs.scroll = 0.0;
        } else if keys.contains(&Key::ArrowUp) && cs.sel > 0 {
            cs.sel -= 1;
            cs.scroll = 0.0;
        } else if keys.contains(&Key::PageDown) && cs.page + 1 < total_pages {
            cs.page += 1;
            cs.sel = 0;
            cs.scroll = 0.0;
        } else if keys.contains(&Key::PageUp) && cs.page > 0 {
            cs.page -= 1;
            cs.sel = 0;
            cs.scroll = 0.0;
        }
    }

    // 左栏宽 300px（双栏）
    let left_w = 300.0_f32.min(full.width() * 0.34);
    let left = Rect::from_min_max(full.min + Vec2::new(0.0, top_h), Pos2::new(full.left() + left_w, full.bottom()));
    p.rect_filled(left, 0.0, t.bg_surface);
    p.line_segment([Pos2::new(left.right() - 0.5, left.top()), Pos2::new(left.right() - 0.5, left.bottom())], Stroke::new(1.0, t.line1));
    let lclip = left;

    // 分类页签网格
    let cats: [(&str, &str); 5] = [
        ("all", "全部"),
        ("feature", "新功能"),
        ("fix", "修复"),
        ("optimize", "体验"),
        ("docs", "文档"),
    ];
    let mut cy = left.top() + 12.0;
    widgets::draw_text(ui, lclip, Rect::from_min_size(Pos2::new(left.left() + 14.0, cy), Vec2::new(200.0, 18.0)), "按分类筛选", 11.5, t.fg3, Align2::LEFT_CENTER);
    cy += 24.0;
    let cw = (left.width() - 28.0 - 16.0) / 5.0;
    for (i, (key, label)) in cats.iter().enumerate() {
        let count = filter_entries(key, &cs.ver, &cs.query).len();
        let r = Rect::from_min_size(Pos2::new(left.left() + 14.0 + i as f32 * (cw + 4.0), cy), Vec2::new(cw, 42.0));
        let on = cs.cat == *key;
        if widgets::button_ex(ui, ("cl-cat", i), r, "", BtnStyle::Secondary, t, true, None).clicked() {
            cs.cat = key.to_string();
            cs.page = 0;
            cs.sel = 0;
        }
        ui.painter().with_clip_rect(lclip).rect_filled(r, 2.0, if on { t.accent_soft } else { t.bg_raised });
        ui.painter().with_clip_rect(lclip).rect_stroke(r.shrink(0.5), egui::Rounding::same(2.0), Stroke::new(1.0, if on { t.accent } else { t.line1 }));
        widgets::draw_bold(ui, lclip, Rect::from_min_size(Pos2::new(r.left(), r.top() + 5.0), Vec2::new(r.width(), 18.0)), &count.to_string(), 12.0, if on { t.accent_ink } else { t.fg1 }, Align2::CENTER_CENTER);;
        widgets::draw_text(ui, lclip, Rect::from_min_size(Pos2::new(r.left(), r.top() + 22.0), Vec2::new(r.width(), 16.0)), label, 10.5, if on { t.accent_ink } else { t.fg2 }, Align2::CENTER_CENTER);
    }
    cy += 52.0;

    // 版本下拉式列表（横向 wrap chips，最多 21 版本一行太多：改成版本 chips 竖向滚动带或紧凑下拉）
    let ver_label = if cs.ver == "all" { "全部版本".to_string() } else { cs.ver.clone() };
    let vsel_r = Rect::from_min_size(Pos2::new(left.left() + 14.0, cy), Vec2::new(left.width() - 28.0, 26.0));
    if widgets::button_ex(ui, "cl-ver-cycle", vsel_r, &format!("版本：{ver_label}（点击切换下一版）"), BtnStyle::Ghost, t, true, Some(11.5)).on_hover_text("点击在「全部版本」与各个版本间依次切换，或在下方点击具体版本行").clicked() {
        let all_vers: Vec<&str> = std::iter::once("all").chain(changelog_data::VERSIONS.iter().map(|v| v.version)).collect();
        let cur = all_vers.iter().position(|v| *v == cs.ver).unwrap_or(0);
        cs.ver = all_vers[(cur + 1) % all_vers.len()].to_string();
        cs.page = 0;
        cs.sel = 0;
    }
    cy += 34.0;
    let ver_chips_h = 52.0;
    // 画前 6 个版本 + 当前版本的快捷胶囊
    let mut vx = left.left() + 14.0;
    let vy0 = cy;
    let mut vy = vy0;
    for (vi, v) in changelog_data::VERSIONS.iter().take(5).enumerate() {
        let vw = widgets::text_width(ui, v.version, 11.0) + 16.0;
        if vx + vw > left.right() - 14.0 {
            vx = left.left() + 14.0;
            vy += 25.0;
        }
        let vr = Rect::from_min_size(Pos2::new(vx, vy), Vec2::new(vw, 22.0));
        let on = cs.ver == v.version;
        if widgets::button_ex(ui, ("cl-ver-chip", vi), vr, v.version, BtnStyle::Tab(on), t, true, Some(11.0)).clicked() {
            cs.ver = if on { "all".to_string() } else { v.version.to_string() };
            cs.page = 0;
            cs.sel = 0;
        }
        vx += vw + 4.0;
    }
    let _ = ver_chips_h;
    cy = vy + 34.0;
    p.line_segment([Pos2::new(left.left() + 12.0, cy), Pos2::new(left.right() - 12.0, cy)], Stroke::new(1.0, t.line1));
    cy += 8.0;

    // 版本号完整列表区（高度 112，可滚轮滚动）
    let ver_list_h = 110.0;
    let ver_box = Rect::from_min_size(Pos2::new(left.left() + 8.0, cy), Vec2::new(left.width() - 16.0, ver_list_h));
    ui.painter().with_clip_rect(lclip).rect_filled(ver_box, 2.0, t.bg_sunken);
    let ver_row_h = 22.0;
    let total_ver_h = changelog_data::VERSIONS.len() as f32 * ver_row_h + 8.0;
    cs.left_scroll = (cs.left_scroll - if ui.rect_contains_pointer(ver_box) { ui.input(|i| i.smooth_scroll_delta.y) } else { 0.0 }).clamp(0.0, (total_ver_h - ver_box.height()).max(0.0));
    for (vi, v) in changelog_data::VERSIONS.iter().enumerate() {
        let vr = Rect::from_min_size(Pos2::new(ver_box.left() + 4.0, ver_box.top() + 4.0 + vi as f32 * ver_row_h - cs.left_scroll), Vec2::new(ver_box.width() - 8.0, ver_row_h));
        if vr.bottom() < ver_box.top() || vr.top() > ver_box.bottom() {
            continue;
        }
        let on = cs.ver == v.version;
        let resp = ui.interact(vr, ui.id().with(("cl-ver-row", vi)), Sense::click());
        let p2 = ui.painter().with_clip_rect(ver_box);
        if on {
            p2.rect_filled(vr, 2.0, t.accent_soft);
        } else if resp.hovered() {
            p2.rect_filled(vr, 2.0, t.hover);
        }
        widgets::draw_text(ui, ver_box, Rect::from_min_max(Pos2::new(vr.left() + 6.0, vr.top()), Pos2::new(vr.right() - 80.0, vr.bottom())), v.version, 11.5, if on { t.accent_ink } else { t.fg1 }, Align2::LEFT_CENTER);
        widgets::draw_text(ui, ver_box, Rect::from_min_max(Pos2::new(vr.right() - 84.0, vr.top()), Pos2::new(vr.right() - 6.0, vr.bottom())), v.date, 10.5, t.fg3, Align2::RIGHT_CENTER);
        if resp.clicked() {
            cs.ver = if on { "all".to_string() } else { v.version.to_string() };
            cs.page = 0;
            cs.sel = 0;
        }
    }
    cy = ver_box.bottom() + 10.0;
    p.line_segment([Pos2::new(left.left() + 12.0, cy), Pos2::new(left.right() - 12.0, cy)], Stroke::new(1.0, t.line1));
    cy += 6.0;
    widgets::draw_text(ui, lclip, Rect::from_min_size(Pos2::new(left.left() + 14.0, cy), Vec2::new(left.width() - 28.0, 20.0)), &format!("匹配 {} 条 · 第 {}/{} 页", filtered.len(), cs.page + 1, total_pages), 11.5, t.fg2, Align2::LEFT_CENTER);
    cy += 24.0;

    // 条目列表（当前页）
    let pager_h = 44.0;
    let list_bottom = left.bottom() - pager_h;
    let row_h = 42.0;
    let max_rows = ((list_bottom - cy) / row_h).floor().max(1.0) as usize;
    let mut changed_sel = false;
    for (k, (vi, ei)) in page_items.iter().take(max_rows).enumerate() {
        let v = &changelog_data::VERSIONS[*vi];
        let e = &v.entries[*ei];
        let r = Rect::from_min_size(Pos2::new(left.left() + 8.0, cy + k as f32 * row_h), Vec2::new(left.width() - 16.0, row_h - 3.0));
        let on = cs.sel == k;
        let resp = ui.interact(r, ui.id().with(("cl-page-item", k)), Sense::click());
        let p2 = ui.painter().with_clip_rect(lclip);
        p2.rect_filled(r, 2.0, if on { t.accent_soft } else if resp.hovered() { t.hover } else { egui::Color32::TRANSPARENT });
        if on {
            p2.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 0.0, t.accent);
        }
        let (ct, _, ccol) = crate::home::cl_cat_style_for_view(e.category, t);
        let cw_chip = widgets::text_width(ui, ct, 10.0) + 8.0;
        let chip = Rect::from_min_size(Pos2::new(r.left() + 10.0, r.top() + 4.0), Vec2::new(cw_chip, 15.0));
        p2.rect_filled(chip, 2.0, cat_colors(e.category, t).0);
        widgets::draw_text(ui, lclip, chip, ct, 10.0, ccol, Align2::CENTER_CENTER);
        widgets::draw_text(ui, lclip, Rect::from_min_size(Pos2::new(chip.right() + 6.0, r.top() + 3.0), Vec2::new(60.0, 20.0)), v.version, 10.5, t.fg3, Align2::LEFT_CENTER);
        widgets::draw_text_fit(ui, lclip, Rect::from_min_max(Pos2::new(r.left() + 10.0, r.top() + 22.0), Pos2::new(r.right() - 8.0, r.bottom())), e.short_title, 11.0, if on { t.accent_ink } else { t.fg1 }, Align2::LEFT_CENTER);
        if resp.clicked() {
            cs.sel = k;
            cs.scroll = 0.0;
            changed_sel = true;
        }
    }
    let _ = changed_sel;

    // 底部分页按钮
    let prev_p = Rect::from_min_size(Pos2::new(left.left() + 12.0, left.bottom() - 34.0), Vec2::new(74.0, 26.0));
    let next_p = Rect::from_min_size(Pos2::new(left.right() - 86.0, left.bottom() - 34.0), Vec2::new(74.0, 26.0));
    if widgets::button_ex(ui, "cl-page-prev", prev_p, "← 上一页", BtnStyle::Secondary, t, cs.page > 0, Some(11.5)).clicked() && cs.page > 0 {
        cs.page -= 1;
        cs.sel = 0;
    }
    widgets::draw_text(ui, lclip, Rect::from_min_max(Pos2::new(prev_p.right(), left.bottom() - 34.0), Pos2::new(next_p.left(), left.bottom() - 8.0)), &format!("{}/{}", cs.page + 1, total_pages), 11.5, t.fg3, Align2::CENTER_CENTER);
    if widgets::button_ex(ui, "cl-page-next", next_p, "下一页 →", BtnStyle::Secondary, t, cs.page + 1 < total_pages, Some(11.5)).clicked() && cs.page + 1 < total_pages {
        cs.page += 1;
        cs.sel = 0;
    }

    // 右栏正文区
    let right = Rect::from_min_max(Pos2::new(left.right(), top.bottom()), full.max);
    p.rect_filled(right, 0.0, t.bg_app);
    let rclip = right;
    if let Some((vi, ei)) = page_items.get(cs.sel).copied() {
        let v = &changelog_data::VERSIONS[vi];
        let e = &v.entries[ei];
        let pad = 36.0_f32.min(right.width() * 0.06);
        let cw_max = (right.width() - pad * 2.0).min(900.0);
        let x0 = right.left() + (right.width() - cw_max) * 0.5;
        let mut y = right.top() + 26.0 - cs.scroll;

        // 标签行
        let (ct, cbg, cfg) = crate::home::cl_cat_style_for_view(e.category, t);
        let vw = widgets::text_width(ui, v.version, 12.5) + 20.0;
        let vr = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(vw, 22.0));
        p.rect_filled(vr, 3.0, t.accent_soft);
        widgets::draw_text(ui, rclip, vr, v.version, 12.5, t.accent_ink, Align2::CENTER_CENTER);
        let cw_chip = widgets::text_width(ui, ct, 11.5) + 16.0;
        let cr = Rect::from_min_size(Pos2::new(vr.right() + 8.0, y), Vec2::new(cw_chip, 22.0));
        p.rect_filled(cr, 3.0, cbg);
        widgets::draw_text(ui, rclip, cr, ct, 11.5, cfg, Align2::CENTER_CENTER);
        widgets::draw_text(ui, rclip, Rect::from_min_size(Pos2::new(cr.right() + 12.0, y), Vec2::new(120.0, 22.0)), v.date, 12.0, t.fg3, Align2::LEFT_CENTER);
        y += 34.0;

        widgets::draw_bold(ui, rclip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw_max, 38.0)), e.short_title, 26.0, t.fg1, Align2::LEFT_CENTER);;
        y += 46.0;
        if !v.summary.is_empty() {
            let used = widgets::draw_wrapped(ui, rclip, Pos2::new(x0, y), cw_max, &format!("版本主题：{} —— {}", v.title, v.summary), 13.0, t.fg2, 21.0);
            y += used + 12.0;
        }

        // 正文体卡
        let body_top = y + 8.0;
        // 先计算内容总高度（与绘制一致）
        let mut total = 80.0;
        for s in e.sections {
            total += 44.0;
            for it in s.items {
                if !it.sub.is_empty() {
                    total += 30.0;
                }
                for b in it.bullets {
                    let clean = strip_md(b);
                    let mut lines = 1;
                    let est_w = widgets::text_width(ui, &clean, 13.5);
                    lines = ((est_w / (cw_max - 40.0).max(100.0)).ceil().max(1.0)) as usize;
                    total += lines as f32 * 22.0 + 6.0;
                }
                total += 8.0;
            }
            total += 10.0;
        }
        let max_scroll = (total - (right.height() - 120.0)).max(0.0);
        if ui.rect_contains_pointer(right) {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.01 {
                cs.scroll = (cs.scroll - dy).clamp(0.0, max_scroll);
            }
        }
        cs.scroll = cs.scroll.clamp(0.0, max_scroll);
        let body_clip = rclip.intersect(Rect::from_min_max(Pos2::new(right.left(), body_top - 10.0), rect_end_x(right)));
        let p2 = ui.painter().with_clip_rect(body_clip);
        p2.rect_filled(Rect::from_min_size(Pos2::new(x0 - 20.0, body_top - cs.scroll * 0.0 - 4.0), Vec2::new(cw_max + 40.0, 8.0)), 0.0, egui::Color32::TRANSPARENT);

        let mut by = body_top - cs.scroll;
        let mut sec_no = 0usize;
        for s in e.sections {
            sec_no += 1;
            if by < right.bottom() + 30.0 && by + 30.0 > right.top() {
                p2.rect_filled(Rect::from_min_size(Pos2::new(x0, by + 3.0), Vec2::new(3.0, 19.0)), 0.0, t.accent);
                widgets::draw_bold(ui, body_clip, Rect::from_min_size(Pos2::new(x0 + 10.0, by), Vec2::new(cw_max - 10.0, 26.0)), &format!("{sec_no}. {}", s.heading), 16.0, t.fg1, Align2::LEFT_CENTER);
            }
            by += 34.0;
            for it in s.items {
                if !it.sub.is_empty() {
                    if by + 24.0 > right.top() && by < right.bottom() {
                        widgets::draw_bold(ui, body_clip, Rect::from_min_size(Pos2::new(x0 + 12.0, by), Vec2::new(cw_max - 24.0, 22.0)), &strip_md(it.sub), 14.0, t.fg1, Align2::LEFT_CENTER);
                    }
                    by += 28.0;
                }
                for b in it.bullets {
                    let clean = strip_md(b);
                    let est_w = widgets::text_width(ui, &clean, 13.5);
                    let lines = (est_w / (cw_max - 40.0).max(100.0)).ceil().max(1.0);
                    let hh = (lines * 22.0 + 4.0).max(24.0);
                    if by + hh > right.top() && by < right.bottom() {
                        p2.circle_filled(Pos2::new(x0 + 18.0, by + 11.0), 2.5, t.accent);
                        widgets::draw_wrapped(ui, body_clip, Pos2::new(x0 + 28.0, by), cw_max - 30.0, &clean, 13.5, t.fg1, 21.0);
                    }
                    by += hh + 2.0;
                }
                by += 6.0;
            }
            by += 10.0;
        }

        // 底部动作：打开阅读弹窗（放大专注看）+ 复制条目内容
        let foot = Rect::from_min_size(Pos2::new(x0, right.bottom() - 40.0), Vec2::new(cw_max, 30.0));
        if widgets::button_ex(ui, "cl-open-modal", Rect::from_min_size(foot.min, Vec2::new(150.0, 28.0)), "专注弹窗阅读", BtnStyle::Secondary, t, true, Some(12.0)).clicked() {
            es_set_ch_modal(ui, vi, ei);
        }
        if widgets::button_ex(ui, "cl-copy-entry", Rect::from_min_size(Pos2::new(foot.left() + 160.0, foot.top()), Vec2::new(150.0, 28.0)), "复制本条内容", BtnStyle::Ghost, t, true, Some(12.0)).clicked() {
            let mut txt = format!("{} {} [{}]\n", v.version, v.date, cat_label(e.category));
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

        // 右侧滚动条
        if total > right.height() - 120.0 {
            let tr = Rect::from_min_size(Pos2::new(right.right() - 8.0, right.top() + 16.0), Vec2::new(5.0, right.height() - 32.0));
            p2.rect_filled(tr, 2.0, alpha(t.fg3, 25.0));
            let th = (tr.height() / total * tr.height()).max(30.0);
            let ty = tr.top() + (cs.scroll / max_scroll.max(1.0)) * (tr.height() - th);
            p2.rect_filled(Rect::from_min_size(Pos2::new(tr.left(), ty), Vec2::new(tr.width(), th)), 2.0, alpha(t.fg3, 110.0));
        }
    } else {
        widgets::draw_text(ui, rclip, right, "没有匹配的更新记录。试试清空搜索或选择「全部」分类。", 14.0, t.fg2, Align2::CENTER_CENTER);
    }

    widgets::save_state(ui, "home_cl_view", cs);
}

fn rect_end_x(right: Rect) -> Pos2 {
    Pos2::new(right.right(), right.bottom())
}

fn es_set_ch_modal(ui: &Ui, vi: usize, ei: usize) {
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cl_view_open_modal"), Some((vi, ei))));
}
