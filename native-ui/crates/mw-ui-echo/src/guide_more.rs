//! guide.rs 的子模块（在 guide.rs 内以 `#[path = "guide_more.rs"] mod guide_more;` 声明）：
//! 左侧完整目录树、右侧词条/跟练/本页大纲栏、图片灯箱、跟练课跳转对应模式工作台。

use super::guide_data;
use super::guide_md;
use super::{handle_link, open_doc, push_history, GuideLocal};
use crate::widgets::{self, BtnStyle, Icon};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, Mode, ToastLevel};
use mw_ui_core::tokens::{alpha, Tokens};

pub fn start_lesson_in_workspace(st: &mut AppState, lesson_id: &str) {
    // 19 课与 catalog.courses 的 lesson id 对应到真实模式
    let mode = match lesson_id {
        "move" | "move-two-keys" | "layer-filter" | "stage-fx-browse" | "stage-workarea" => Mode::Composer,
        "pair" | "audio" | "review-range" | "script-bgm" | "pro-timeline-marker" | "export-preset" | "full-workflow" => Mode::Pro,
        "position" | "avg-source" => Mode::Avg,
        "battle-log" => Mode::Battle,
        _ => Mode::Normal,
    };
    // 没有工程时先打开示例工程作为练习副本（与 Web 练习用内置副本同理，提示不会覆盖原稿）
    let opened_copy = if !st.has_project() {
        st.open_project("示例·雪夜旧宅");
        st.has_project()
    } else {
        false
    };
    st.switch_mode(mode);
    st.selection_line = 0;
    st.playhead_frame = 0;
    let label = match mode {
        Mode::Normal => "普通模式",
        Mode::Pro => "专业模式",
        Mode::Avg => "AVG 模式",
        Mode::Composer => "演出台",
        Mode::Battle => "战斗剧本",
    };
    // 提取该课程的「操作步骤」列表，激活工作台内的分步跟练教练浮层
    let (course_title, steps) = crate::extras::extract_lesson_steps(lesson_id);
    if !steps.is_empty() {
        crate::extras::start_coach(st, &course_title, steps);
    }
    st.toast(
        ToastLevel::Success,
        &format!("已进入「{label}」开始跟练「{course_title}」（右侧分步引导卡可逐步推进，Esc 退出）。{}", if opened_copy { "已打开示例副本供练习，不影响原稿。" } else { "原稿修改请自行保存。" }),
    );
}

fn section_title_of(group_id: &str) -> String {
    guide_data::TREE_GROUPS
        .iter()
        .position(|g| g.id == group_id)
        .and_then(|i| guide_data::TREE_GROUP_TITLES.get(i).copied())
        .unwrap_or(group_id)
        .to_string()
}

pub fn draw_tree(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect, clip: Rect, loc: &mut GuideLocal) {
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(rect, 0.0, t.bg_surface);
    let rclip = clip.intersect(rect);
    let mut y = rect.top() + 16.0;
    widgets::draw_bold(ui, rclip, Rect::from_min_size(Pos2::new(rect.left() + 18.0, y), Vec2::new(rect.width() - 90.0, 20.0)), "完整目录", 11.5, t.fg2, Align2::LEFT_CENTER);;
    widgets::draw_text(ui, rclip, Rect::from_min_max(Pos2::new(rect.right() - 72.0, y), Pos2::new(rect.right() - 34.0, y + 20.0)), &format!("{} 篇", guide_data::DOC_COUNT), 11.0, t.fg3, Align2::RIGHT_CENTER);
    let collapse_all = Rect::from_min_size(Pos2::new(rect.right() - 30.0, y - 1.0), Vec2::splat(22.0));
    if widgets::button_ex(ui, "guide-collapse-tree", collapse_all, "«", BtnStyle::Icon, t, true, Some(12.0)).on_hover_text("收起目录树").clicked() {
        if rect.width() >= 850.0 {
            st.guide.left_open = false;
        }
        loc.narrow_left = false;
    }
    y += 30.0;

    let list = Rect::from_min_max(Pos2::new(rect.left(), y), Pos2::new(rect.right(), rect.bottom()));
    let lclip = rclip.intersect(list);
    // 计算总高度
    let mut total_h = 12.0;
    for g in guide_data::TREE_GROUPS {
        total_h += 34.0;
        if !loc.collapsed.contains(g.id) {
            total_h += g.items.len() as f32 * 28.0 + 4.0;
        }
    }
    let dy = if ui.rect_contains_pointer(list) { ui.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
    loc.tree_scroll = (loc.tree_scroll - dy).clamp(0.0, (total_h - list.height()).max(0.0));
    let off = loc.tree_scroll;
    let mut ty = list.top() + 4.0 - off;

    // 选中项对应卷自动展开
    if let Some(si) = st.guide.selected {
        let e = &guide_data::ENTRIES[si];
        loc.collapsed.remove(e.group);
    }

    let mut home_top = Rect::NOTHING;
    for (gi, g) in guide_data::TREE_GROUPS.iter().enumerate() {
        let title = guide_data::TREE_GROUP_TITLES.get(gi).copied().unwrap_or(g.id);
        let hr = Rect::from_min_size(Pos2::new(list.left() + 8.0, ty), Vec2::new(list.width() - 22.0, 30.0));
        if hr.bottom() > list.top() && hr.top() < list.bottom() {
            let resp = ui.interact(hr, ui.id().with(("tree-grp", gi)), Sense::click());
            if resp.hovered() {
                ui.painter().with_clip_rect(lclip).rect_filled(hr, 2.0, t.hover);
            }
            let open = !loc.collapsed.contains(g.id);
            widgets::draw_icon(&ui.painter().with_clip_rect(lclip), Rect::from_center_size(Pos2::new(hr.left() + 12.0, hr.center().y), Vec2::splat(11.0)), if open { Icon::ChevronDown } else { Icon::ChevronRight }, t.fg3);
            let is_act_grp = st.guide.selected.map(|si| guide_data::ENTRIES[si].group == g.id).unwrap_or(false);
            widgets::draw_bold_fit(ui, lclip, Rect::from_min_max(Pos2::new(hr.left() + 24.0, hr.top()), Pos2::new(hr.right() - 36.0, hr.bottom())), title, 12.5, if is_act_grp { t.accent_ink } else { t.fg1 }, Align2::LEFT_CENTER);
            widgets::draw_text(ui, lclip, Rect::from_min_max(Pos2::new(hr.right() - 34.0, hr.top()), Pos2::new(hr.right() - 4.0, hr.bottom())), &g.items.len().to_string(), 11.0, t.fg3, Align2::RIGHT_CENTER);
            if resp.clicked() {
                if loc.collapsed.contains(g.id) {
                    loc.collapsed.remove(g.id);
                } else {
                    loc.collapsed.insert(g.id.to_string());
                }
            }
        }
        ty += 34.0;
        if loc.collapsed.contains(g.id) {
            continue;
        }
        for (ii, &ei) in g.items.iter().enumerate() {
            let e = &guide_data::ENTRIES[ei];
            let row = Rect::from_min_size(Pos2::new(list.left() + 8.0, ty), Vec2::new(list.width() - 22.0, 27.0));
            if row.bottom() > list.top() && row.top() < list.bottom() {
                let selected = st.guide.selected == Some(ei);
                let resp = ui.interact(row, ui.id().with(("tree-link", gi, ii)), Sense::click());
                let p = ui.painter().with_clip_rect(lclip);
                if selected {
                    p.rect_filled(row, 2.0, t.accent_soft);
                    p.rect_filled(Rect::from_min_size(row.min, Vec2::new(3.0, row.height())), 0.0, t.accent);
                } else if resp.hovered() {
                    p.rect_filled(row, 2.0, t.hover);
                }
                let fg = if selected { t.accent_ink } else { t.fg2 };
                widgets::draw_text_fit(ui, lclip, Rect::from_min_max(Pos2::new(row.left() + 20.0, row.top()), Pos2::new(row.right() - 26.0, row.bottom())), e.title, 12.5, fg, Align2::LEFT_CENTER);
                if e.kind == "lesson" {
                    widgets::draw_text(ui, lclip, Rect::from_min_max(Pos2::new(row.right() - 26.0, row.top()), Pos2::new(row.right() - 4.0, row.bottom())), "练", 10.0, t.ok_ink, Align2::CENTER_CENTER);
                }
                if resp.hovered() {
                    guide_md::queue_hover_card(row, e.title.to_string(), guide_md::entry_brief_text(e));
                }
                if resp.clicked() {
                    open_doc(ui, st, loc, ei, true);
                    if rect.left() <= 1.0 || rect.width() < 260.0 && clip.width() <= 260.0 {
                        // 抽屉里点击后收起
                    }
                    if loc.narrow_left {
                        loc.narrow_left = false;
                    }
                }
                if selected {
                    home_top = row;
                }
            }
            ty += 28.0;
        }
        ty += 4.0;
    }
    let _ = section_title_of("intro");
    // 把当前选中项滚入视野（首次打开卷/词条时）
    if home_top.is_finite() {
        // no-op: user wheel remains primary
    }
    if total_h > list.height() + 0.5 {
        let track = Rect::from_min_size(Pos2::new(list.right() - 6.0, list.top()), Vec2::new(5.0, list.height()));
        let th = (list.height() / total_h * list.height()).max(24.0);
        let yy = list.top() + (loc.tree_scroll / (total_h - list.height()).max(1.0)) * (list.height() - th);
        ui.painter().with_clip_rect(lclip).rect_filled(Rect::from_min_size(Pos2::new(track.left(), yy), Vec2::new(track.width(), th)), 2.0, alpha(t.fg3, 90.0));
    }
}

pub fn draw_right(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect, clip: Rect, loc: &mut GuideLocal) {
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(rect, 0.0, t.bg_surface);
    let rclip = clip.intersect(rect);
    // 顶部三标签：词条 / 跟练课 / 本页大纲
    let tabs = [("词条卡", 28usize), ("跟练课", 19usize), ("大纲", 0usize)];
    let tw = (rect.width() - 20.0) / 3.0;
    for (i, (label, _)) in tabs.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(rect.left() + 8.0 + i as f32 * tw, rect.top() + 10.0), Vec2::new(tw - 2.0, 28.0));
        let on = loc.right_tab == i;
        if widgets::button_ex(ui, ("guide-rtab", i), r, label, BtnStyle::Tab(on), t, true, Some(11.5)).clicked() {
            loc.right_tab = i;
            loc.right_scroll = 0.0;
        }
    }
    let list = Rect::from_min_max(Pos2::new(rect.left(), rect.top() + 48.0), rect.max);
    let lclip = rclip.intersect(list);

    if loc.right_tab == 2 {
        // 本页大纲（标题目录）
        if let Some(idx) = st.guide.selected.filter(|i| *i < guide_data::ENTRIES.len()) {
            let blocks = super::cached_blocks(idx);
            let mut hs = Vec::new();
            let mut n2 = 0usize;
            let mut n3 = 0usize;
            for (bi, b) in blocks.iter().enumerate() {
                if let guide_md::Block::Heading(lv, txt) = b {
                    if *lv == 2 {
                        n2 += 1;
                        n3 = 0;
                        hs.push((bi, format!("{n2}."), txt.clone(), false));
                    } else if *lv == 3 {
                        n3 += 1;
                        hs.push((bi, format!("{n2}.{n3}"), txt.clone(), true));
                    }
                }
            }
            widgets::draw_text(ui, lclip, Rect::from_min_size(Pos2::new(list.left() + 12.0, list.top() + 6.0), Vec2::new(list.width() - 24.0, 22.0)), if hs.is_empty() { "本页无二级标题" } else { "本页标题目录" }, 12.0, t.fg3, Align2::LEFT_CENTER);
            let mut y = list.top() + 34.0 - loc.right_scroll;
            let total_h = 40.0 + hs.len() as f32 * 30.0;
            for (k, (bi, num, txt, sub)) in hs.iter().enumerate() {
                let row = Rect::from_min_size(Pos2::new(list.left() + 8.0, y + k as f32 * 30.0), Vec2::new(list.width() - 20.0, 28.0));
                if row.bottom() > list.top() && row.top() < list.bottom() {
                    let r = ui.interact(row, ui.id().with(("head-jump", k)), Sense::click());
                    if r.hovered() {
                        ui.painter().with_clip_rect(lclip).rect_filled(row, 2.0, t.hover);
                    }
                    let prefix = format!("{num} ");
                    let x0 = row.left() + if *sub { 24.0 } else { 12.0 };
                    widgets::draw_text(ui, lclip, Rect::from_min_size(Pos2::new(x0, row.top()), Vec2::new(38.0, row.height())), &prefix, 11.5, t.fg3, Align2::LEFT_CENTER);
                    widgets::draw_text_fit(ui, lclip, Rect::from_min_max(Pos2::new(x0 + 38.0, row.top()), Pos2::new(row.right() - 4.0, row.bottom())), txt, 12.0, if *sub { t.fg3 } else { t.fg2 }, Align2::LEFT_CENTER);
                    if r.clicked() {
                        let w_est = (rect.width() + 300.0).min(900.0);
                        let off: f32 = blocks[..*bi].iter().map(|b| guide_md::block_height(ui, t, w_est.max(320.0), b)).sum();
                        loc.pending_scroll_off = Some(off);
                        if loc.narrow_right {
                            loc.narrow_right = false;
                        }
                    }
                }
            }
            let _ = total_h;
            // 简易滚动支持
            if ui.rect_contains_pointer(list) {
                loc.right_scroll = (loc.right_scroll - ui.input(|i| i.smooth_scroll_delta.y)).clamp(0.0, (total_h - list.height()).max(0.0));
            }
        } else {
            widgets::draw_text(ui, lclip, list.shrink2(Vec2::new(12.0, 12.0)), "进入文档后可在此查看本页标题目录", 12.0, t.fg3, Align2::LEFT_TOP);
        }
        return;
    }
    let _ = handle_link;
    let _ = push_history;

    let source: Vec<usize> = if loc.right_tab == 0 {
        guide_data::section_items("glossary").to_vec()
    } else {
        guide_data::section_items("courses").to_vec()
    };
    let row_h = if loc.right_tab == 0 { 62.0 } else { 68.0 };
    let content_h = source.len() as f32 * (row_h + 6.0) + 40.0;
    if ui.rect_contains_pointer(list) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.01 {
            loc.right_scroll = (loc.right_scroll - dy).clamp(0.0, (content_h - list.height()).max(0.0));
        }
    }
    let mut y = list.top() + 10.0 - loc.right_scroll;
    for (k, &ei) in source.iter().enumerate() {
        let e = &guide_data::ENTRIES[ei];
        let row = Rect::from_min_size(Pos2::new(list.left() + 10.0, y + k as f32 * (row_h + 6.0)), Vec2::new(list.width() - 26.0, row_h));
        if row.bottom() < list.top() || row.top() > list.bottom() {
            continue;
        }
        let selected = st.guide.selected == Some(ei);
        let resp = ui.interact(row, ui.id().with(("right-entry", loc.right_tab, k)), Sense::click());
        let p = ui.painter().with_clip_rect(lclip);
        p.rect_filled(row, 3.0, if selected { t.accent_soft } else if resp.hovered() { t.hover } else { t.bg_raised });
        p.rect_stroke(row.shrink(0.5), egui::Rounding::same(3.0), Stroke::new(1.0, if selected { t.accent } else { t.line1 }));
        let fg = if selected { t.accent_ink } else { t.fg1 };
        if loc.right_tab == 0 {
            widgets::draw_bold_fit(ui, lclip, Rect::from_min_size(Pos2::new(row.left() + 10.0, row.top() + 7.0), Vec2::new(row.width() - 20.0, 22.0)), e.title, 12.5, fg, Align2::LEFT_CENTER);
            widgets::draw_wrapped(ui, lclip, Pos2::new(row.left() + 10.0, row.top() + 29.0), row.width() - 20.0, &e.summary, 10.5, t.fg3, 15.0);
        } else {
            let ic = Rect::from_min_size(Pos2::new(row.left() + 8.0, row.top() + 10.0), Vec2::splat(22.0));
            widgets::draw_icon(&p, ic, Icon::Play, t.accent_ink);
            widgets::draw_bold_fit(ui, lclip, Rect::from_min_max(Pos2::new(ic.right() + 6.0, row.top() + 6.0), Pos2::new(row.right() - 8.0, row.top() + 30.0)), e.title, 12.0, fg, Align2::LEFT_CENTER);
            widgets::draw_text_fit(ui, lclip, Rect::from_min_max(Pos2::new(ic.right() + 6.0, row.top() + 32.0), Pos2::new(row.right() - 8.0, row.top() + 50.0)), &e.summary, 10.5, t.fg3, Align2::LEFT_CENTER);
        }
        if resp.hovered() {
            guide_md::queue_hover_card(row, e.title.to_string(), guide_md::entry_brief_text(e));
        }
        if resp.clicked() {
            open_doc(ui, st, loc, ei, true);
            if loc.narrow_right {
                loc.narrow_right = false;
            }
        }
    }
    if content_h > list.height() + 0.5 {
        let track = Rect::from_min_size(Pos2::new(list.right() - 5.0, list.top()), Vec2::new(4.0, list.height()));
        let th = (list.height() / content_h * list.height()).max(24.0);
        let yy = list.top() + (loc.right_scroll / (content_h - list.height()).max(1.0)) * (list.height() - th);
        ui.painter().with_clip_rect(lclip).rect_filled(Rect::from_min_size(Pos2::new(track.left(), yy), Vec2::new(track.width(), th)), 2.0, alpha(t.fg3, 90.0));
    }
    let _ = Color32::TRANSPARENT;
}

pub fn draw_lightbox(ui: &mut Ui, _st: &mut AppState, t: &Tokens, full: Rect, clip: Rect, loc: &mut GuideLocal, url: &str) {
    let ctx = ui.ctx().clone();
    let esc = ui.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Escape, pressed: true, .. })));
    if esc {
        loc.lightbox = None;
        loc.lb_actual = false;
        return;
    }
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(full, 0.0, alpha(Color32::BLACK, 210.0));
    let top_bar = Rect::from_min_size(full.min, Vec2::new(full.width(), 52.0));
    p.rect_filled(top_bar, 0.0, alpha(Color32::from_rgb(0x20, 0x22, 0x28), 240.0));
    let title = guide_data::ENTRIES.iter().find(|e| e.kind == "case" && e.body.contains(url)).map(|e| e.title).unwrap_or("图片预览");
    widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(top_bar.left() + 22.0, top_bar.top()), Vec2::new(top_bar.width() - 320.0, top_bar.height())), &title, 14.0, Color32::WHITE, Align2::LEFT_CENTER);
    let actual_r = Rect::from_min_size(Pos2::new(top_bar.right() - 196.0, top_bar.top() + 12.0), Vec2::new(86.0, 28.0));
    if widgets::button_ex(ui, "guide-lb-actual", actual_r, if loc.lb_actual { "适应窗口" } else { "原尺寸" }, BtnStyle::Secondary, t, true, Some(12.0)).clicked() {
        loc.lb_actual = !loc.lb_actual;
    }
    let close_r = Rect::from_min_size(Pos2::new(top_bar.right() - 100.0, top_bar.top() + 12.0), Vec2::new(80.0, 28.0));
    if widgets::button_ex(ui, "guide-lb-close", close_r, "关闭", BtnStyle::Secondary, t, true, Some(12.0)).clicked() {
        loc.lightbox = None;
        loc.lb_actual = false;
        return;
    }
    let stage = Rect::from_min_max(Pos2::new(full.left(), top_bar.bottom()), full.max);
    let stage_resp = ui.interact(stage, ui.id().with("guide-lb-stage"), Sense::click());
    if stage_resp.clicked() {
        if let Some(pos) = stage_resp.interact_pointer_pos() {
            // 点在图片外关闭
            let (iw, ih) = guide_md::image_size(&ctx, url).unwrap_or((1280.0, 720.0));
            let pad = 40.0;
            let sc = if loc.lb_actual { 1.0 } else { ((stage.width() - pad) / iw).min((stage.height() - pad) / ih).min(1.0) };
            let rw = iw * sc;
            let rh = ih * sc;
            let img_r = Rect::from_center_size(stage.center(), Vec2::new(rw, rh));
            if !img_r.contains(pos) {
                loc.lightbox = None;
                loc.lb_actual = false;
                return;
            }
        }
    }
    let (iw, ih) = guide_md::image_size(&ctx, url).unwrap_or((1280.0, 720.0));
    let pad = 40.0;
    let sc = if loc.lb_actual { 1.0 } else { ((stage.width() - pad) / iw).min((stage.height() - pad) / ih).min(1.0) };
    let img_r = Rect::from_center_size(stage.center(), Vec2::new(iw * sc, ih * sc)).intersect(stage.shrink(8.0));
    if let Some((tex, _)) = guide_md::image_texture(&ctx, url) {
        ui.painter().with_clip_rect(clip).image(tex.id(), img_r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    } else {
        widgets::draw_text(ui, clip, stage, "图片文件不存在（离线环境未找到 guide/assets）", 15.0, Color32::WHITE, Align2::CENTER_CENTER);
    }
}
