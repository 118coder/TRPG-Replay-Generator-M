//! AVG 模式（1:1 复刻 Web `#avgStudio` / `js/avg-studio.js` + echo 皮肤）。
//! 子模块通过 `#[path]` 局部挂载，零共享文件改动：
//! - `avg_zh`：中文指令 → 内核英文 RGL（对应 `CommandZh.read`）
//! - `avg_insert`：8 类 46 项插入菜单数据与行写回工具
//! - `avg_state`：页内模块私有状态与试播/复制粘贴/副本逻辑
//! - `avg_panels`：左栏剧本树、工具条、页签条、浮层菜单
//! - `avg_cards`：卡片列表与源码列表
//! - `avg_right`：右侧预览与检查器

#[path = "avg_zh.rs"]
pub(crate) mod avg_zh;
#[path = "avg_insert.rs"]
pub(crate) mod avg_insert;
#[path = "avg_state.rs"]
pub(crate) mod avg_state;
#[path = "avg_panels.rs"]
pub(crate) mod avg_panels;
#[path = "avg_menu.rs"]
pub(crate) mod avg_menu;
#[path = "avg_cards.rs"]
pub(crate) mod avg_cards;
#[path = "avg_right.rs"]
pub(crate) mod avg_right;

use avg_state::AvgLocal;
use crate::rgldoc::RglDoc;
use crate::uistate::EchoUi;
use crate::widgets;
use egui::{Align2, Id, Key, Modifiers, Pos2, Rect, Ui, Vec2};
use mw_ui_core::state::{AppState, Mode, View};
use mw_ui_core::tokens::Tokens;

const LEFT_W: f32 = 237.0;
const CENTER_W: f32 = 749.0;

fn frag_of<'a>(doc: &'a RglDoc, fi: usize) -> &'a crate::rgldoc::RglFragment {
    &doc.fragments[fi.min(doc.fragments.len() - 1)]
}

/// 选中卡片按 Tab 弹出与专业模式共用的卡片快捷菜单；未选卡片（或源码/JSON 视图）时打开插入菜单。
/// 由 lib.rs 的 `handle_keys` / `handle_virtual_key` 调用；返回 true 表示已消费本次 Tab。
pub fn open_tab_menu_ctx(ctx: &egui::Context, st: &mut AppState) -> bool {
    if st.view != View::Workspace || st.mode != Mode::Avg {
        return false;
    }
    if crate::pro::pro_quick::is_open(ctx) {
        return true;
    }
    let (card_view, has_sel, debug, sel_line) = ctx
        .data(|d| d.get_temp::<(bool, bool, bool, usize)>(Id::new("mw-avg-tab-ctx")))
        .unwrap_or((true, false, false, 0));
    if debug || !card_view || !has_sel || sel_line == 0 {
        ctx.data_mut(|d| d.insert_temp(Id::new("mw-avg-tab-insert"), true));
    } else {
        ctx.data_mut(|d| d.insert_temp(Id::new("mw-avg-tab-open"), sel_line));
    }
    ctx.request_repaint();
    true
}

pub fn handle_tab_key(ctx: &egui::Context, st: &mut AppState) -> bool {
    if st.view != View::Workspace || st.mode != Mode::Avg || st.modal.is_some() {
        return false;
    }
    if !crate::pro::pro_quick::raw_tab_pressed(ctx) {
        return false;
    }
    let (prev_kb, prev_fp) = crate::pro::pro_quick::tab_prev_state(ctx);
    if prev_kb {
        // 正在输入框/焦点控件里打字：不劫持 Tab
        return false;
    }
    if prev_fp {
        // 上一帧处于专注预览：本次 Tab 交给 lib.rs 退出预览，不弹菜单
        return false;
    }
    // lib.rs 非专业模式把 Tab 当成「专注预览」开关键，这里撤销并改为卡片快捷菜单/插入菜单
    st.focus_preview = false;
    let _ = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
    crate::pro::pro_quick::sink_tab_focus(ctx);
    if crate::pro::pro_quick::is_open(ctx) {
        return true;
    }
    open_tab_menu_ctx(ctx, st);
    true
}

pub fn draw(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi) {
    let area = ui.max_rect();
    let clip = ui.clip_rect();
    ui.painter().with_clip_rect(clip).rect_filled(area, 0.0, t.bg_app);

    let mut local: AvgLocal = widgets::load_state(ui, "avg_local", AvgLocal::default);
    let _ = handle_tab_key(ui.ctx(), st);
    let shortcuts_blocked = local.insert_open || local.more_open || local.trans_open || st.show_search || st.focus_preview;
    avg_right::avg_ext::handle_shortcut_events(ui.ctx(), st, es, shortcuts_blocked);
    let doc = RglDoc::parse(&st.rgl);
    if doc.fragments.is_empty() {
        widgets::draw_text(ui, clip, Rect::from_min_size(area.min + Vec2::new(24.0, 24.0), Vec2::new(460.0, 24.0)), "剧本为空：打开工程或点「+ 剧本」新建剧本。", 13.0, t.fg2, Align2::LEFT_CENTER);
        crate::pro::pro_quick::save_tab_prev_state(ui.ctx(), st.focus_preview);
        return;
    }
    es.avg_tabs.retain(|&ti| ti < doc.fragments.len());
    // 去重但保留插入顺序（开场 0 始终作为初始页签在最前）
    let mut seen_tabs: Vec<usize> = Vec::new();
    for &ti in &es.avg_tabs {
        if !seen_tabs.contains(&ti) {
            seen_tabs.push(ti);
        }
    }
    es.avg_tabs = seen_tabs;
    let fr_idx = es.avg_fr.unwrap_or(0).min(doc.fragments.len() - 1);
    if !es.avg_tabs.contains(&fr_idx) {
        es.avg_tabs.push(fr_idx);
    }
    if !es.avg_tabs.contains(&0) {
        es.avg_tabs.insert(0, 0);
    }
    // 外部选中行变化（例如从普通/专业模式点选语句后切进 AVG）时，切到对应片段
    if local.last_sel_line == usize::MAX {
        local.last_sel_line = st.selection_line;
    }
    if local.last_sel_line != st.selection_line && es.avg_follow {
        let sel1 = st.selection_line + 1;
        if let Some((fi, _)) = doc.fragments.iter().enumerate().find(|(_, f)| sel1 >= f.start && sel1 <= f.end) {
            if fi != fr_idx && st.selection_line < st.line_count() {
                // 若当前卡片已经是该行则不重复跳
                let cur_line = doc.fragments.get(fr_idx).map(|f| doc.fragment_blocks(f).get(es.avg_blk.unwrap_or(0)).map(|b| b.line)).flatten();
                if cur_line != Some(sel1) {
                    es.avg_fr = Some(fi);
                    if !es.avg_tabs.contains(&fi) {
                        es.avg_tabs.push(fi);
                    }
                }
            } else if fi == fr_idx {
                let blks = doc.fragment_blocks(frag_of(&doc, fi));
                if let Some(pos) = blks.iter().position(|b| b.line == sel1) {
                    if pos != es.avg_blk.unwrap_or(usize::MAX) && !ui.ctx().wants_keyboard_input() {
                        es.avg_blk = Some(pos);
                    }
                }
            }
        }
    }
    local.last_sel_line = st.selection_line;

    let frag = &doc.fragments[es.avg_fr.unwrap_or(0).min(doc.fragments.len() - 1)];
    let fr_idx = es.avg_fr.unwrap_or(0).min(doc.fragments.len() - 1);
    let blocks = doc.fragment_blocks(frag);
    let blk_idx = es.avg_blk.unwrap_or(0).min(blocks.len().saturating_sub(1));
    es.avg_blk = Some(blk_idx);
    // Tab 打开插入菜单 / 卡片间距右键「插入演出/指令…」：由本处统一落到插入菜单状态
    let ins_tab = ui.ctx().data_mut(|d| d.remove_temp::<bool>(Id::new("mw-avg-tab-insert"))).unwrap_or(false);
    let ins_at = ui.ctx().data_mut(|d| d.remove_temp::<usize>(Id::new("mw-avg-open-insert-at")));
    if ins_tab || ins_at.is_some() {
        local.insert_open = true;
        local.more_open = false;
        local.card_menu = None;
        local.menu_anchor = Some(ins_at.unwrap_or_else(|| avg_panels::anchor_line(st, &blocks, blk_idx)).max(1));
    }
    let cur_sel = blocks.get(blk_idx).map(|b| avg_cards::card_of(st, b));
    let sel_lines: Vec<usize> = blocks.iter().map(|b| b.line).collect();
    let range = avg_state::fragment_range(st, frag.start, frag.end);
    avg_state::tick_preview(&mut local, st, range);

    let ly = area.top();
    let avail_w = area.width();
    let (left_w, center_w) = if avail_w >= LEFT_W + CENTER_W + 360.0 {
        (LEFT_W, CENTER_W)
    } else {
        let lw = LEFT_W.min(avail_w * 0.24);
        (lw, (avail_w - lw) * 0.63)
    };
    let left_area = Rect::from_min_size(area.min, Vec2::new(left_w, area.height()));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(left_area, 0.0, t.bg_app);
        widgets::vline(ui, clip, left_area.right() - 0.5, left_area.top(), left_area.bottom(), t.line1);
    }
    avg_panels::draw_tree(ui, st, t, es, &mut local, &doc, left_area, left_w, fr_idx);
    avg_panels::draw_tree_footer(ui, st, t, &doc, left_area);

    let cx0 = area.left() + left_w;
    avg_panels::draw_toolbar(ui, st, t, es, &mut local, cx0, ly, center_w, &blocks, blk_idx, range);
    avg_panels::draw_tabs(ui, st, t, es, &mut local, &doc, cx0, ly, center_w, fr_idx);
    let list = Rect::from_min_size(Pos2::new(cx0, ly + 68.0), Vec2::new(center_w, (area.height() - 68.0).max(40.0)));
    let cur_sel_now = blocks.get(es.avg_blk.unwrap_or(0).min(blocks.len().saturating_sub(1))).map(|b| avg_cards::card_of(st, b)).or(cur_sel);
    let _ = cur_sel_now;
    avg_cards::draw_card_list(ui, st, t, es, &mut local, list, &doc, &blocks, blk_idx);

    let rx0 = cx0 + center_w;
    let rw = (area.right() - rx0).max(0.0);
    let cur_sel_after = blocks.get(es.avg_blk.unwrap_or(0).min(blocks.len().saturating_sub(1))).map(|b| avg_cards::card_of(st, b));
    if rw >= 200.0 {
        avg_right::draw_right(ui, st, t, es, &mut local, area, rx0, rw, cur_sel_after, &sel_lines, range);
    }

    // 高 z 序浮层最后绘制（插入菜单 / 更多菜单 / 共享卡片菜单与悬浮预览）
    avg_menu::draw_insert_menu(ui, st, t, es, &mut local, cx0, ly, &blocks, blk_idx);
    avg_panels::draw_more_menu(ui, st, t, es, &mut local, cx0, ly, center_w, fr_idx, &blocks, blk_idx);
    // 记录本帧 Tab 快捷菜单判定信息（供下一帧 lib.rs / 本模块 handle_tab_key 使用）
    {
        let sel_line = blocks.get(es.avg_blk.unwrap_or(0).min(blocks.len().saturating_sub(1))).map(|b| b.line).unwrap_or(0);
        let ext_now: avg_right::avg_ext::AvgExtLocal = widgets::load_state(ui, "avg_ext_local", avg_right::avg_ext::AvgExtLocal::default);
        let card_view = es.avg_viewseg == 0 && ext_now.view_idx != 2;
        let has_sel = es.avg_blk.is_some() && sel_line > 0;
        ui.ctx().data_mut(|d| d.insert_temp(Id::new("mw-avg-tab-ctx"), (card_view, has_sel, ext_now.debug_open, sel_line)));
    }
    crate::pro::pro_quick::draw_menu(ui.ctx(), st, es, t, crate::pro::pro_quick::MODE_AVG, None, Some(&mut local));
    crate::pro::pro_quick::save_tab_prev_state(ui.ctx(), st.focus_preview);
    widgets::save_state(ui, "avg_local", local);
}
