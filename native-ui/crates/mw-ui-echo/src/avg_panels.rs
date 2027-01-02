//! AVG 左栏「剧本树」、中栏工具条/页签条、插入/更多/转场浮层。

use super::avg_insert;
use super::avg_state::{self, AvgLocal};
use crate::rgldoc::{RglBlock, RglDoc, RglFragment};
use crate::svgicon;
use crate::uistate::EchoUi;
use crate::widgets::{self, BtnStyle};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, Modal, ToastLevel};
use mw_ui_core::tokens::Tokens;

pub const CH_H: f32 = 28.0;
pub const FR_H: f32 = 26.0;

pub fn rgb(v: u32) -> Color32 {
    Color32::from_rgb(((v >> 16) & 255) as u8, ((v >> 8) & 255) as u8, (v & 255) as u8)
}

pub fn bold(ui: &Ui, clip: Rect, r: Rect, text: &str, size: f32, fg: Color32, align: Align2) {
    widgets::draw_bold(ui, clip, r, text, size, fg, align);
}

/// 小号按钮（默认 Web `.avg-head button`：#f0f0f0 底 + #ced4da 描边 + 11/12px 文案）。
#[allow(clippy::too_many_arguments)]
pub fn small_btn(ui: &mut Ui, t: &Tokens, id: impl std::hash::Hash, r: Rect, label: &str, size: f32, bold_txt: bool) -> egui::Response {
    let clip = ui.clip_rect();
    let resp = ui.interact(r, ui.id().with(id), Sense::click());
    let p = ui.painter().with_clip_rect(clip);
    let (bg, edge, fg) = if resp.is_pointer_button_down_on() {
        (t.press, t.fg2, t.fg1)
    } else if resp.hovered() {
        (t.hover, t.fg2, t.accent_ink)
    } else {
        (t.bg_app, t.line1, t.fg2)
    };
    p.rect_filled(r, 2.0, bg);
    p.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, edge));
    if bold_txt {
        bold(ui, clip, r, label, size, fg, Align2::CENTER_CENTER);
    } else {
        widgets::draw_text(ui, clip, r, label, size, fg, Align2::CENTER_CENTER);
    }
    resp
}

pub fn pill(ui: &Ui, clip: Rect, bg: Color32, r: Rect, text: &str, size: f32, fg: Color32, is_bold: bool) {
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(r, r.height() * 0.5, bg);
    if is_bold {
        bold(ui, clip, r, text, size, fg, Align2::CENTER_CENTER);
    } else {
        widgets::draw_text(ui, clip, r, text, size, fg, Align2::CENTER_CENTER);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_tree(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut AvgLocal, doc: &RglDoc, area: Rect, left_w: f32, fr_idx: usize) {
    let ly = area.top();
    let clip = ui.clip_rect();
    let head = Rect::from_min_size(area.min, Vec2::new(left_w, 32.0));
    bold(ui, clip, Rect::from_min_size(Pos2::new(head.left() + 8.0, ly), Vec2::new(60.0, 32.0)), "剧本", 12.0, t.fg1, Align2::LEFT_CENTER);
    let more_dd = Rect::from_min_size(Pos2::new(area.left() + left_w - 13.0 - 27.0, ly + 4.0), Vec2::new(27.0, 24.0));
    let add_r = Rect::from_min_size(Pos2::new(more_dd.left() - 5.0 - 49.0, ly + 4.0), Vec2::new(49.0, 24.0));
    if small_btn(ui, t, "avg-add-script", add_r, "+ 剧本", 11.0, true).clicked() {
        avg_insert::insert_after(st, st.line_count(), "#s 新剧本", "新建剧本");
        st.toast(ToastLevel::Success, "已在剧本末尾新建「#s 新剧本」，可在源码/检查器中改名");
    }
    let r_dd = small_btn(ui, t, "avg-script-menu", more_dd, "", 10.0, true);
    {
        let p = ui.painter().with_clip_rect(clip);
        svgicon::draw(&p, Rect::from_center_size(more_dd.center(), Vec2::splat(13.0)), "chevron-down", if r_dd.hovered() { t.accent_ink } else { t.fg2 }, 1.85);
    }
    if r_dd.clicked() {
        st.toast(ToastLevel::Info, "剧本树：点击剧本行展开/折叠并打开首个片段；底部可新建片段");
    }
    // 搜索（固定 left+28..left+228，右缘与 Web 78..278 对齐）
    let sy = ly + 32.0;
    {
        let p = ui.painter().with_clip_rect(clip);
        svgicon::draw(&p, Rect::from_min_size(Pos2::new(area.left() + 9.0, sy + 7.5), Vec2::splat(13.0)), "search", t.fg3, 1.8);
    }
    let input_r = Rect::from_min_size(Pos2::new(area.left() + 28.0, sy), Vec2::new(200.0, 28.0));
    // 自绘输入框背景（echo 亮色 Web 是 #f0f0f0）
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(input_r, 2.0, t.bg_app);
        p.rect_stroke(input_r.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
    }
    let _ = widgets::text_input(ui, t, input_r.shrink(1.0), "avg-search", &mut es.avg_search, "搜剧本、场景或台词…");

    // 树行
    let foot_top = area.bottom() - 85.0;
    let tree = Rect::from_min_max(Pos2::new(area.left(), ly + 60.0), Pos2::new(area.right(), foot_top));
    let term = es.avg_search.trim().to_lowercase();
    let fr_match = |f: &RglFragment| -> bool {
        if term.is_empty() {
            return true;
        }
        f.title.to_lowercase().contains(&term) || doc.fragment_blocks(f).iter().any(|b| b.raw.to_lowercase().contains(&term) || mw_ui_core::showzh::show_line(&b.raw).to_lowercase().contains(&term))
    };
    enum Row {
        Ch(usize),
        Fr(usize),
    }
    let mut rows = Vec::new();
    for (ci, ch) in doc.chapters.iter().enumerate() {
        let ch_hit = !term.is_empty() && ch.title.to_lowercase().contains(&term);
        let child_hits: Vec<usize> = doc.fragments.iter().enumerate().filter(|(_, f)| f.chapter == ci && (fr_match(f) || ch_hit)).map(|(fi, _)| fi).collect();
        if child_hits.is_empty() && !(term.is_empty()) {
            continue;
        }
        rows.push(Row::Ch(ci));
        let expanded = !local.collapsed_ch.contains(&ci) || !term.is_empty();
        if expanded {
            for fi in child_hits {
                rows.push(Row::Fr(fi));
            }
        }
    }
    let content_h: f32 = rows.iter().map(|r| match r { Row::Ch(_) => CH_H, Row::Fr(_) => FR_H }).sum::<f32>() + 8.0;
    let max_scroll = (content_h - tree.height()).max(0.0);
    if ui.rect_contains_pointer(tree) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy != 0.0 {
            es.avg_tree_scroll = (es.avg_tree_scroll - dy).clamp(0.0, max_scroll);
        }
    }
    es.avg_tree_scroll = es.avg_tree_scroll.clamp(0.0, max_scroll);
    let clip_tree = clip.intersect(tree);
    let mut y = tree.top() + 4.0 - es.avg_tree_scroll;
    let p = ui.painter().with_clip_rect(clip_tree);
    for row in rows {
        match row {
            Row::Ch(ci) => {
                let r = Rect::from_min_size(Pos2::new(tree.left(), y), Vec2::new(left_w - 1.0, CH_H));
                y += CH_H;
                if r.bottom() < tree.top() || r.top() > tree.bottom() {
                    continue;
                }
                let resp = ui.interact(r, ui.id().with(("avg-ch-row", ci)), Sense::click());
                let collapsed = local.collapsed_ch.contains(&ci) && term.is_empty();
                if resp.hovered() {
                    p.rect_filled(r, 0.0, t.hover);
                }
                let cicon = Rect::from_center_size(Pos2::new(r.left() + 15.0, r.center().y), Vec2::splat(11.0));
                svgicon::draw(&p, cicon, if collapsed { "chevron-right" } else { "chevron-down" }, t.fg3, 1.85);
                let ch = &doc.chapters[ci];
                let title = if ch.title.is_empty() { format!("剧本 {}", ci + 1) } else { ch.title.clone() };
                bold(ui, clip_tree, Rect::from_min_max(Pos2::new(r.left() + 26.0, r.top()), Pos2::new(r.right() - 52.0, r.bottom())), &title, 12.0, t.fg1, Align2::LEFT_CENTER);
                let segs = doc.fragments.iter().filter(|f| f.chapter == ci).count();
                let txt = format!("{} 段", segs);
                let pw = widgets::text_width(ui, &txt, 11.0) + 10.0;
                pill(ui, clip_tree, t.bg_sunken, Rect::from_min_size(Pos2::new(r.right() - 8.0 - pw, r.center().y - 8.5), Vec2::new(pw, 17.0)), &txt, 11.0, t.fg3, true);
                if resp.clicked() {
                    if collapsed {
                        local.collapsed_ch.retain(|c| *c != ci);
                    } else {
                        local.collapsed_ch.push(ci);
                    }
                }
            }
            Row::Fr(fi) => {
                let r = Rect::from_min_size(Pos2::new(tree.left(), y), Vec2::new(left_w - 1.0, FR_H));
                y += FR_H;
                if r.bottom() < tree.top() || r.top() > tree.bottom() || fi >= doc.fragments.len() {
                    continue;
                }
                let f = &doc.fragments[fi];
                let selected = fi == fr_idx;
                let resp = ui.interact(r, ui.id().with(("avg-fr", fi)), Sense::click());
                if selected {
                    p.rect_filled(r, 0.0, t.accent_soft);
                } else if resp.hovered() {
                    p.rect_filled(r, 0.0, t.hover);
                }
                // 左侧 2px accent 选中条（Web 选中树项左缘）
                if selected {
                    p.rect_filled(Rect::from_min_size(r.min, Vec2::new(2.0, r.height())), 0.0, t.accent);
                }
                let fg = if selected { t.accent_ink } else { t.fg2 };
                let dot_c = Pos2::new(r.left() + 19.0, r.center().y);
                p.circle_filled(dot_c, 1.6, if selected { t.accent_ink } else { t.fg3 });
                widgets::draw_text_fit(ui, clip_tree, Rect::from_min_max(Pos2::new(r.left() + 30.0, r.top()), Pos2::new(r.right() - 54.0, r.bottom())), &f.title, 12.0, fg, Align2::LEFT_CENTER);
                let cnt = doc.fragment_blocks(f).len();
                let txt = format!("{} 条", cnt);
                let pw = widgets::text_width(ui, &txt, 11.0) + 10.0;
                pill(ui, clip_tree, t.bg_sunken, Rect::from_min_size(Pos2::new(r.right() - 8.0 - pw, r.center().y - 8.5), Vec2::new(pw, 17.0)), &txt, 11.0, fg, false);
                if resp.clicked() {
                    let first = doc.fragment_blocks(f).into_iter().next().map(|b| b.line).unwrap_or(f.start);
                    avg_state::select_fragment(es, st, fi, first);
                    if first > 0 {
                        st.select_line(first - 1);
                    }
                }
            }
        }
    }
}

/// 左栏底部：新建片段按钮 + 统计胶囊。
pub fn draw_tree_footer(ui: &mut Ui, st: &mut AppState, t: &Tokens, doc: &RglDoc, area: Rect) {
    let ly = area.top();
    let clip = ui.clip_rect();
    let foot_top = area.bottom() - 85.0;
    widgets::hline(ui, clip, foot_top + 0.5, area.left(), area.right(), t.line1);
    let r = Rect::from_min_size(Pos2::new(area.left() + 8.0, area.bottom() - 79.0), Vec2::new(area.width() - 16.0, 32.0));
    let resp = small_btn(ui, t, "avg-new-fr", r, "+ 新建片段", 11.0, false);
    if resp.clicked() {
        // 插到当前片段末尾（或全文末），用分段标记切新段并立即切到新片段
        let doc_now = RglDoc::parse(&st.rgl);
        let insert_line = doc_now.fragments.last().map(|f| f.end).unwrap_or(st.line_count()).max(1);
        let new_line = avg_insert::insert_after(st, insert_line, "# mw-fragment 新片段\n<background><cross=24>:black", "新建片段");
        let d2 = RglDoc::parse(&st.rgl);
        if let Some((fi, f)) = d2.fragments.iter().enumerate().find(|(_, f)| new_line >= f.start && new_line <= f.end) {
            es_frag_jump(st, &d2, fi, f.start);
            st.toast(ToastLevel::Success, "已新建片段（# mw-fragment 新片段）");
        }
    }
    let foot = Rect::from_min_size(Pos2::new(area.left(), area.bottom() - 39.0), Vec2::new(area.width(), 31.0));
    widgets::hline(ui, clip, foot.top() + 0.5, area.left(), area.right(), t.line1);
    let text = format!("{} 部剧本 · {} 段", doc.chapters.len(), doc.fragments.len());
    let tw = widgets::text_width(ui, &text, 11.0) + 12.0;
    let br = Rect::from_min_size(Pos2::new(foot.left() + 8.0, foot.top() + 7.0), Vec2::new(tw, 18.0));
    pill(ui, clip, t.bg_sunken, br, &text, 11.0, t.fg2, false);
    let _ = ly;
}

fn es_frag_jump(st: &mut AppState, d: &RglDoc, fi: usize, line1: usize) {
    st.selection_line = line1.saturating_sub(1);
    if let Some(s) = st.stmt_of_line(line1) {
        st.playhead_frame = s.start;
    }
    let _ = (d, fi);
}

/// 插入锚点行（1-based）：优先当前选中块，其次 st.selection_line+1。
pub fn anchor_line(st: &AppState, blocks: &[RglBlock], blk_idx: usize) -> usize {
    if let Some(b) = blocks.get(blk_idx) {
        return b.line;
    }
    if st.selection_line > 0 || !blocks.is_empty() {
        let l = st.selection_line.max(1);
        return l.min(st.line_count().max(1));
    }
    blocks.first().map(|b| b.line).unwrap_or(1)
}

/// 执行菜单项插入：写回 rgl、重编译、更新 es.avg_fr / es.avg_blk 指向新块。
pub fn run_insert_item(ui: &Ui, st: &mut AppState, es: &mut EchoUi, cat_i: usize, item_i: usize, after_line1: usize) {
    let Some(cat) = avg_insert::INSERT_CATS.get(cat_i) else { return };
    let Some(item) = cat.items.get(item_i) else { return };
    let raw = avg_insert::expand_template(st, after_line1, item.text);
    let first_line = avg_insert::insert_after(st, after_line1, &raw, &format!("插入·{}", item.name));
    let last_line = first_line + raw.split('\n').count() - 1;
    let doc = RglDoc::parse(&st.rgl);
    let mut target_fr = es.avg_fr.unwrap_or(0);
    if let Some((fi, _)) = doc.fragments.iter().enumerate().find(|(_, f)| first_line >= f.start && first_line <= f.end) {
        target_fr = fi;
        es.avg_fr = Some(fi);
        if !es.avg_tabs.contains(&fi) {
            es.avg_tabs.push(fi);
        }
    }
    if let Some(f) = doc.fragments.get(target_fr) {
        let blks = doc.fragment_blocks(f);
        if let Some(pos) = blks.iter().position(|b| b.line >= first_line && b.line <= last_line) {
            es.avg_blk = Some(pos);
        } else if let Some(pos) = blks.iter().position(|b| b.line > first_line) {
            es.avg_blk = Some(pos);
        }
    }
    // 选中块若不是被打断的下一行，把选中行设回插入的第一行，与 Web 保持一致
    st.selection_line = first_line.saturating_sub(1);
    st.toast(ToastLevel::Success, &format!("已插入「{}」（第 {} 行）", item.name, first_line));
    ui.ctx().request_repaint();
}

#[allow(clippy::too_many_arguments)]
pub fn draw_toolbar(
    ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut AvgLocal,
    cx0: f32, ly: f32, cw: f32, blocks: &[RglBlock], blk_idx: usize, range: Option<(u32, u32)>,
) {
    let clip = ui.clip_rect();
    let tb = Rect::from_min_size(Pos2::new(cx0, ly), Vec2::new(cw, 40.0));
    ui.painter().with_clip_rect(clip).rect_filled(tb, 0.0, t.bg_app);
    // 卡片 / 源码
    let seg = Rect::from_min_size(Pos2::new(cx0 + 12.0, ly + 6.0), Vec2::new(92.0, 28.0));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(seg, 2.0, t.bg_sunken);
        p.rect_stroke(seg.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
    }
    for (i, label) in ["卡片", "源码"].iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(seg.left() + 3.0 + i as f32 * 44.0, ly + 8.0), Vec2::new(42.0, 24.0));
        let resp = ui.interact(r, ui.id().with(("avg-vseg", i)), Sense::click());
        let active = es.avg_viewseg == i;
        let p = ui.painter().with_clip_rect(clip);
        if active {
            p.rect_filled(r, 0.0, t.bg_app);
            p.rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.0, t.line1));
        }
        let fg = if active { t.accent_ink } else { t.fg3 };
        if active {
            bold(ui, clip, r, label, 12.0, fg, Align2::CENTER_CENTER);
        } else {
            widgets::draw_text(ui, clip, r, label, 12.0, fg, Align2::CENTER_CENTER);
        }
        if resp.clicked() {
            es.avg_viewseg = i;
            local.insert_open = false;
        }
    }
    // 剧本跟随播放（药丸）
    {
        let on = es.avg_follow;
        let label = "剧本跟随播放";
        let badge_w = 18.0;
        let tw = widgets::bold_width(ui, label, 12.0);
        let w = (14.0 + 6.0 + tw + 5.0 + badge_w + 8.0).max(126.0);
        let r = Rect::from_min_size(Pos2::new(cx0 + 112.0, ly + 8.0), Vec2::new(w, 24.0));
        let resp = ui.interact(r, ui.id().with("avg-follow"), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        let (bg, fg, edge) = if on { (rgb(0xffeedf), t.warn_ink, rgb(0xf6c89a)) } else { (t.bg_app, t.fg2, t.line1) };
        p.rect_filled(r, 12.0, bg);
        p.rect_stroke(r.shrink(0.5), 12.0, Stroke::new(1.0, edge));
        if on {
            p.circle_filled(Pos2::new(r.left() + 10.0, r.center().y), 2.5, t.warn);
        }
        let tx = if on { r.left() + 17.0 } else { r.left() + 10.0 };
        bold(ui, clip, Rect::from_min_max(Pos2::new(tx, r.top()), Pos2::new(r.right() - 4.0, r.bottom())), label, 12.0, fg, Align2::LEFT_CENTER);
        let br = Rect::from_min_size(Pos2::new(r.right() - 8.0 - badge_w, r.center().y - 8.0), Vec2::new(badge_w, 16.0));
        p.rect_filled(br, 8.0, if on { t.warn } else { t.bg_sunken });
        widgets::draw_text(ui, clip, br, if on { "开" } else { "关" }, 10.0, if on { Color32::WHITE } else { t.fg3 }, Align2::CENTER_CENTER);
        if resp.clicked() {
            es.avg_follow = !es.avg_follow;
        }
    }
    // 写对白 / ＋插入 / 试播 / ⋯（位置与 Web DOM 完全一致）
    let write_r = Rect::from_min_size(Pos2::new(cx0 + 506.0, ly + 8.0), Vec2::new(60.0, 24.0));
    let ins_r = Rect::from_min_size(Pos2::new(cx0 + 574.0, ly + 8.0), Vec2::new(55.0, 24.0));
    let play_r = Rect::from_min_size(Pos2::new(cx0 + 637.0, ly + 8.0), Vec2::new(60.0, 24.0));
    let more_r = Rect::from_min_size(Pos2::new(cx0 + 705.0, ly + 8.0), Vec2::new(31.0, 23.0));
    let r_write = widgets::button_ex(ui, "avg-write", write_r, "写对白", BtnStyle::Primary, t, true, Some(12.0));
    let r_ins = widgets::button_ex(ui, "avg-insert", ins_r, "＋ 插入", BtnStyle::Primary, t, true, Some(12.0));
    // 试播：Web 是无底色描边按钮 + play 图标
    let r_play = ui.interact(play_r, ui.id().with("avg-play"), Sense::click());
    {
        let p = ui.painter().with_clip_rect(clip);
        let bg = if r_play.hovered() { t.hover } else { t.bg_app };
        p.rect_filled(play_r, 2.0, bg);
        p.rect_stroke(play_r.shrink(0.5), 2.0, Stroke::new(1.0, t.line2));
        let pr = Rect::from_center_size(Pos2::new(play_r.left() + 13.0, play_r.center().y), Vec2::splat(13.0));
        svgicon::draw(&p, pr, if local.preview_playing && st.playing { "pause" } else { "play" }, t.fg2, 1.85);
        widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(play_r.left() + 23.0, play_r.top()), Pos2::new(play_r.right(), play_r.bottom())), if local.preview_playing && st.playing { "暂停" } else { "试播" }, 12.0, t.fg2, Align2::LEFT_CENTER);
    }
    // 循环试播 / 调试控制台（位于「剧本跟随」与「写对白」之间的空白区）
    {
        let mut ext: super::avg_right::avg_ext::AvgExtLocal = widgets::load_state(ui, "avg_ext_local", super::avg_right::avg_ext::AvgExtLocal::default);
        let lp_r = Rect::from_min_size(Pos2::new(cx0 + 382.0, ly + 8.0), Vec2::new(54.0, 24.0));
        if small_btn(ui, t, "avg-tb-loop", lp_r, if ext.loop_play { "循环开" } else { "循环" }, 11.0, ext.loop_play).clicked() {
            super::avg_right::avg_ext::toggle_loop_play(st, local, &mut ext, range);
        }
        let dbg_r2 = Rect::from_min_size(Pos2::new(cx0 + 442.0, ly + 8.0), Vec2::new(58.0, 24.0));
        if small_btn(ui, t, "avg-tb-dbg", dbg_r2, "调试台", 11.0, ext.debug_open).clicked() {
            ext.debug_open = !ext.debug_open;
        }
        widgets::save_state(ui, "avg_ext_local", ext);
    }
    let r_more = small_btn(ui, t, "avg-more", more_r, "", 13.0, false);
    {
        let p = ui.painter().with_clip_rect(clip);
        svgicon::draw(&p, Rect::from_center_size(more_r.center(), Vec2::splat(15.0)), "more", if r_more.hovered() { t.accent_ink } else { t.fg2 }, 1.85);
    }
    if r_write.clicked() {
        let after = anchor_line(st, blocks, blk_idx);
        let new_line = avg_insert::insert_after(st, after, "[旁白]:", "写对白");
        es.avg_viewseg = 0;
        st.selection_line = new_line - 1;
        sync_blk_to_line(es, &RglDoc::parse(&st.rgl), new_line);
        local.insp_dirty = false;
        st.toast(ToastLevel::Success, "已插入旁白行，可在右侧检查器输入正文");
    }
    if r_ins.clicked() {
        local.insert_open = !local.insert_open;
        local.more_open = false;
        local.trans_open = false;
        local.card_menu = None;
        local.menu_anchor = Some(anchor_line(st, blocks, blk_idx));
    }
    if r_play.clicked() {
        avg_state::toggle_preview(local, st, range);
    }
    if r_more.clicked() {
        local.more_open = !local.more_open;
        local.insert_open = false;
        local.trans_open = false;
        local.card_menu = None;
    }
}

pub fn sync_blk_to_line(es: &mut EchoUi, doc: &RglDoc, line1: usize) {
    for (fi, f) in doc.fragments.iter().enumerate() {
        if line1 >= f.start && line1 <= f.end {
            let blks = doc.fragment_blocks(f);
            if let Some(pos) = blks.iter().position(|b| b.line == line1) {
                es.avg_fr = Some(fi);
                es.avg_blk = Some(pos);
                return;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_tabs(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut AvgLocal, doc: &RglDoc, cx0: f32, ly: f32, cw: f32, fr_idx: usize) {
    let clip = ui.clip_rect();
    let tabs = Rect::from_min_size(Pos2::new(cx0, ly + 40.0), Vec2::new(cw, 28.0));
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(tabs, 0.0, t.bg_sunken);
    widgets::hline(ui, clip, tabs.bottom() - 0.5, tabs.left(), tabs.right(), t.line1);
    let mut x = tabs.left() + 8.0;
    let mut close_tab: Option<usize> = None;
    let mut click_tab: Option<usize> = None;
    let tabs_snapshot: Vec<usize> = es.avg_tabs.iter().copied().filter(|v| *v < doc.fragments.len()).collect();
    for (i, ti) in tabs_snapshot.iter().enumerate() {
        let title = &doc.fragments[*ti].title;
        let tw = widgets::bold_width(ui, title, 12.0);
        let w = (8.0 + tw + 6.0 + 16.0 + 8.0).max(64.0);
        let r = Rect::from_min_size(Pos2::new(x, ly + 42.0), Vec2::new(w, 24.0));
        x += r.width() + 4.0;
        let active = *ti == fr_idx;
        let resp = ui.interact(r, ui.id().with(("avg-tab", ti)), Sense::click());
        let xr = Rect::from_min_size(Pos2::new(r.right() - 8.0 - 16.0, r.center().y - 8.0), Vec2::splat(16.0));
        let xresp = ui.interact(xr, ui.id().with(("avg-tab-x", ti)), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        if active {
            p.rect_filled(r, 2.0, t.solid);
        } else if resp.hovered() {
            p.rect_filled(r, 2.0, t.hover);
        }
        let fg = if active { t.fg_on_accent } else { t.fg2 };
        let txt_r = Rect::from_min_max(Pos2::new(r.left() + 8.0, r.top()), Pos2::new(xr.left() - 2.0, r.bottom()));
        if active {
            bold(ui, clip, txt_r, title, 12.0, fg, Align2::LEFT_CENTER);
        } else {
            widgets::draw_text_fit(ui, clip, txt_r, title, 12.0, fg, Align2::LEFT_CENTER);
        }
        widgets::draw_text(ui, clip, xr, "×", 13.0, if active { t.fg_on_accent } else { t.fg3 }, Align2::CENTER_CENTER);
        if xresp.clicked() {
            close_tab = Some(*ti);
        } else if resp.clicked() {
            click_tab = Some(*ti);
        }
    }
    if let Some(ti) = close_tab {
        let pos = es.avg_tabs.iter().position(|v| *v == ti);
        if es.avg_tabs.len() > 1 {
            if let Some(i) = pos {
                es.avg_tabs.remove(i);
                if es.avg_fr == Some(ti) {
                    let next_i = i.saturating_sub(1).min(es.avg_tabs.len() - 1);
                    let next = es.avg_tabs[next_i];
                    open_fragment_tab(ui.ctx(), es, st, doc, next);
                }
            }
        }
    } else if let Some(ti) = click_tab {
        open_fragment_tab(ui.ctx(), es, st, doc, ti);
    }
    // 右侧 转场 / 短片 / 遮幅
    let strip = Rect::from_min_size(Pos2::new(cx0 + 578.0, ly + 42.0), Vec2::new(166.0, 23.0));
    ui.painter().with_clip_rect(clip).rect_filled(strip, 0.0, t.bg_sunken);
    let btns = [("avg-strip-transition", "转场", "layers", cx0 + 580.0, 56.0), ("avg-strip-video", "短片", "film", cx0 + 645.0, 56.0), ("avg-strip-bars", "遮幅", "", cx0 + 704.0, 36.0)];
    for (id, label, icon, bx, bw) in btns {
        let r = Rect::from_min_size(Pos2::new(bx, ly + 42.0), Vec2::new(bw, 23.0));
        let resp = ui.interact(r, ui.id().with(id), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        if resp.hovered() {
            p.rect_filled(r, 2.0, t.hover);
        }
        let fg = if resp.hovered() { t.accent_ink } else { t.fg2 };
        if icon.is_empty() {
            widgets::draw_text(ui, clip, r, label, 12.0, fg, Align2::CENTER_CENTER);
        } else {
            svgicon::draw(&p, Rect::from_center_size(Pos2::new(r.left() + 13.0, r.center().y), Vec2::splat(13.0)), icon, fg, 1.85);
            widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 22.0, r.top()), Pos2::new(r.right(), r.bottom())), label, 12.0, fg, Align2::LEFT_CENTER);
        }
        if resp.clicked() {
            let after = if st.selection_line == 0 { doc.fragments.get(fr_idx).map(|f| f.start).unwrap_or(1) } else { st.selection_line };
            let (txt, label): (String, &str) = match id {
                "avg-strip-transition" => ("<fx:trans.dissolve>:time=(0,24)".into(), "转场叠化"),
                "avg-strip-video" => ("<fx:video.play>:time=(0,21),src=@builtin/impact.webm".into(), "短片"),
                _ => {
                    let frag_start = doc.fragments.get(fr_idx).map(|f| f.start).unwrap_or(1);
                    let has_bars = (frag_start..=after.max(frag_start)).any(|ln| st.line_text(ln).contains("fx.bars") && st.line_text(ln).contains("size=(100,100)"));
                    if has_bars { ("<fx:fx.bars>:size=(0,0)".into(), "去掉电影遮幅") } else { ("<fx:fx.bars>:size=(100,100)".into(), "加上电影遮幅") }
                }
            };
            let nl = avg_insert::insert_after(st, after, &txt, label);
            sync_blk_to_line(es, &RglDoc::parse(&st.rgl), nl);
            st.toast(ToastLevel::Success, &format!("已插入{}（第 {} 行）", label, nl));
        }
    }
}

pub fn open_fragment_tab(ctx: &egui::Context, es: &mut EchoUi, st: &mut AppState, doc: &RglDoc, fi: usize) {
    if fi >= doc.fragments.len() {
        return;
    }
    es.avg_fr = Some(fi);
    if !es.avg_tabs.contains(&fi) {
        es.avg_tabs.push(fi);
    }
    let f = &doc.fragments[fi];
    let blks = doc.fragment_blocks(f);
    // Web openTab：优先选中片段内第一张有帧的卡片，否则第一张卡
    let pick = blks.iter().position(|b| st.stmt_of_line(b.line).map(|s| s.frames).or_else(|| st.segment_of_line(b.line).map(|s| s.frames)).unwrap_or(0) > 0).unwrap_or(0);
    es.avg_blk = Some(pick);
    es.avg_scroll = 0.0;
    if let Some(b) = blks.get(pick) {
        st.select_line(b.line - 1);
        // 新页签打开后自动滚到选中卡片（对应 Web revealIn(selected)）
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-avg-reveal-line"), b.line));
    }
}

fn draw_menu_frame(ui: &Ui, t: &Tokens, r: Rect) -> egui::Painter {
    let p = ui.painter().with_clip_rect(ui.clip_rect());
    p.rect_filled(r, 3.0, t.bg_raised);
    p.rect_stroke(r.shrink(0.5), 3.0, Stroke::new(1.0, t.line2));
    p
}

/// 「⋯」更多菜单：含 `线性视频剧本（非游戏引擎）` 说明行、JSON 预览、循环视图提示、插入片段、快捷键等。
pub fn draw_more_menu(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut AvgLocal, cx0: f32, ly: f32, cw: f32, fr_idx: usize, blocks: &[RglBlock], blk_idx: usize) {
    if !local.more_open {
        return;
    }
    let w = 196.0;
    let row_h = 25.0;
    let items = ["JSON 预览", "循环切换视图 Alt+M（卡片/源码/JSON）", "插入片段", "切到基础/高级布局", "对话框设计", "快捷键"];
    let h = 34.0 + items.len() as f32 * row_h + 10.0;
    let r = Rect::from_min_size(Pos2::new(cx0 + cw - 12.0 - w, ly + 32.0), Vec2::new(w, h));
    let _p = draw_menu_frame(ui, t, r);
    let clip = r.shrink(2.0);
    let note_r = Rect::from_min_size(Pos2::new(r.left() + 4.0, r.top() + 4.0), Vec2::new(w - 8.0, 28.0));
    widgets::draw_text(ui, clip, note_r, "线性视频剧本（非游戏引擎）", 11.0, t.fg3, Align2::LEFT_CENTER);
    ui.painter().line_segment([Pos2::new(r.left() + 4.0, note_r.bottom()), Pos2::new(r.right() - 4.0, note_r.bottom())], Stroke::new(1.0, t.line1));
    for (i, label) in items.iter().enumerate() {
        let ir = Rect::from_min_size(Pos2::new(r.left() + 5.0, note_r.bottom() + 3.0 + i as f32 * row_h), Vec2::new(w - 10.0, row_h - 2.0));
        let resp = ui.interact(ir, ui.id().with(("avg-more-item", i)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(ir, 2.0, t.accent_soft);
        }
        widgets::draw_text_fit(ui, clip, ir.shrink2(Vec2::new(6.0, 0.0)), label, 12.0, if resp.hovered() { t.accent_ink } else { t.fg2 }, Align2::LEFT_CENTER);
        if resp.clicked() {
            local.more_open = false;
            match i {
                0 => {
                    let mut ext: super::avg_right::avg_ext::AvgExtLocal = widgets::load_state(ui, "avg_ext_local", super::avg_right::avg_ext::AvgExtLocal::default);
                    ext.view_idx = 2;
                    widgets::save_state(ui, "avg_ext_local", ext);
                    st.toast(ToastLevel::Info, "已切到 JSON 视图（Alt+M 循环切换）");
                }
                1 => {
                    let mut ext: super::avg_right::avg_ext::AvgExtLocal = widgets::load_state(ui, "avg_ext_local", super::avg_right::avg_ext::AvgExtLocal::default);
                    ext.view_idx = super::avg_right::avg_ext::cycle_view_index(ext.view_idx, 1);
                    ext.last_viewseg = if ext.view_idx == 1 { 1 } else { 0 };
                    es.avg_viewseg = ext.last_viewseg;
                    let vname = super::avg_right::avg_ext::VIEW_NAMES[ext.view_idx];
                    widgets::save_state(ui, "avg_ext_local", ext);
                    st.toast(ToastLevel::Info, &format!("卡片视图：{vname} · 选中与预览保持不变"));
                }
                2 => {
                    let doc = RglDoc::parse(&st.rgl);
                    let f_end = doc.fragments.get(fr_idx).map(|f| f.end).unwrap_or(st.line_count());
                    let nl = avg_insert::insert_after(st, f_end, "# mw-fragment 新片段
<background><cross=24>:black", "插入片段");
                    let d2 = RglDoc::parse(&st.rgl);
                    open_fragment_for_line(es, st, &d2, nl);
                    st.toast(ToastLevel::Success, &format!("已插入新片段（第 {} 行）", nl));
                }
                3 => { st.toast(ToastLevel::Info, "当前使用与 Web 基准一致的卡片网格布局"); }
                4 => { st.toast(ToastLevel::Info, "对话框设计：请在普通模式气泡样式或顶部「布局」中调整"); }
                _ => st.modal = Some(Modal::Shortcuts),
            }
        }
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape) || i.keys_down.contains(&egui::Key::Escape)) || ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().map(|p| !r.contains(p)).unwrap_or(false)) {
        local.more_open = false;
    }
}

fn open_fragment_for_line(es: &mut EchoUi, st: &mut AppState, doc: &RglDoc, line1: usize) {
    for (fi, f) in doc.fragments.iter().enumerate() {
        if line1 >= f.start && line1 <= f.end {
            es.avg_fr = Some(fi);
            if !es.avg_tabs.contains(&fi) {
                es.avg_tabs.push(fi);
            }
            let blks = doc.fragment_blocks(f);
            es.avg_blk = blks.iter().position(|b| b.line == line1).or_else(|| Some(0));
            return;
        }
    }
}

/// 卡片右上 `⋯` 弹出的卡片菜单（上/下移、复制/粘贴属性、创建副本、删除本行）。
#[allow(clippy::too_many_arguments)]
pub fn draw_card_menu(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut AvgLocal, anchor_r: Rect, blocks_lines: &[usize]) {
    let Some(bi) = local.card_menu else { return };
    if bi >= blocks_lines.len() {
        local.card_menu = None;
        return;
    }
    let line = blocks_lines[bi];
    let w = 156.0;
    let rh = 24.0;
    let labels = ["上移卡片", "下移卡片", "复制属性", "粘贴属性", "创建副本", "删除此行"];
    let h = labels.len() as f32 * rh + 10.0;
    let r = Rect::from_min_size(Pos2::new(anchor_r.right() - w, anchor_r.bottom() + 2.0), Vec2::new(w, h));
    let _p = draw_menu_frame(ui, t, r);
    for (i, label) in labels.iter().enumerate() {
        let ir = Rect::from_min_size(Pos2::new(r.left() + 5.0, r.top() + 5.0 + i as f32 * rh), Vec2::new(w - 10.0, rh - 2.0));
        let resp = ui.interact(ir, ui.id().with(("avg-cmenu-item", i)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(ir, 2.0, t.accent_soft);
        }
        widgets::draw_text(ui, r, ir.shrink2(Vec2::new(6.0, 0.0)), label, 11.5, t.fg2, Align2::LEFT_CENTER);
        if resp.clicked() {
            local.card_menu = None;
            match i {
                0 => { if bi > 0 { avg_insert::move_block_lines(st, line, blocks_lines[bi - 1]); es.avg_blk = Some(bi - 1); } }
                1 => { if bi + 1 < blocks_lines.len() { avg_insert::move_block_lines(st, line, blocks_lines[bi + 1]); es.avg_blk = Some(bi + 1); } }
                2 => { avg_state::copy_props(local, es, st, line); }
                3 => { if avg_state::paste_props(es, st, line) { st.selection_line = line - 1; } }
                4 => { avg_state::duplicate_line(es, st, line, blocks_lines); }
                _ => {
                    if line <= st.line_count() {
                        let mut lines: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
                        if line - 1 < lines.len() {
                            lines.remove(line - 1);
                            st.set_script(lines.join("\n"), "删除卡片", true);
                            st.compile_now();
                            st.selection_line = line.saturating_sub(2);
                            es.avg_blk = Some(bi.saturating_sub(1));
                            st.toast(ToastLevel::Success, &format!("已删除第 {} 行", line));
                        }
                    }
                }
            }
        }
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape) || i.keys_down.contains(&egui::Key::Escape)) || ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().map(|p| !r.contains(p)).unwrap_or(false)) {
        local.card_menu = None;
    }
}
