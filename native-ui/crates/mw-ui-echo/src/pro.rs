//! 专业模式（Pro）1:1 重写：对齐 Web `workbench.js` 二叉分栏（剧本对照 / 时间轴模式 / 完全预览）。
//!
//! 坐标约定：`area` = `ui.max_rect()`（Web `#workspace`，Web 绝对坐标 `(50, 40)`、尺寸 `1430×816`）。
//! 所有面板局部坐标均以「Web 绝对坐标 - (50, 40)」书写，经 `r(area, x, y, w, h)` 转为屏幕矩形。

#[path = "pro_cards.rs"]
pub mod pro_cards;
#[path = "pro_stage.rs"]
pub mod pro_stage;
#[path = "pro_timeline.rs"]
pub mod pro_timeline;
#[path = "pro_quick.rs"]
pub mod pro_quick;

use crate::{svgicon, widgets};
use egui::{Align2, Color32, Id, Modifiers, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, Mode, View};
use mw_ui_core::tokens::Tokens;

pub(crate) fn r(area: Rect, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(Pos2::new(area.left() + x, area.top() + y), Vec2::new(w.max(0.0), h.max(0.0)))
}

pub(crate) fn sub(rect: Rect, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(Pos2::new(rect.left() + x, rect.top() + y), Vec2::new(w.max(0.0), h.max(0.0)))
}

pub(crate) fn c(hex: u32) -> Color32 {
    Color32::from_rgb(((hex >> 16) & 255) as u8, ((hex >> 8) & 255) as u8, (hex & 255) as u8)
}

pub(crate) struct Pal {
    pub dark: bool,
    pub ws_bg: Color32,
    pub surface: Color32,
    pub head: Color32,
    pub list_bg: Color32,
    pub stage_bg: Color32,
    pub line: Color32,
    pub outline: Color32,
    pub fg1: Color32,
    pub fg2: Color32,
    pub fg3: Color32,
    pub accent: Color32,
    pub accent2: Color32,
    pub accent_ink: Color32,
    pub accent_soft: Color32,
    pub sel_bg: Color32,
    pub white: Color32,
}

impl Pal {
    pub fn from_t(t: &Tokens) -> Self {
        let dark = (t.bg_app.r() as u32 + t.bg_app.g() as u32 + t.bg_app.b() as u32) < 380;
        if !dark {
            Self {
                dark, ws_bg: c(0xced4da), surface: c(0xf0f0f0), head: c(0xe6e6e6), list_bg: c(0xe6e6e6),
                stage_bg: c(0x333333), line: c(0xced4da), outline: c(0x919191), fg1: c(0x3b3b3b), fg2: c(0x555555),
                fg3: c(0x606060), accent: c(0x1078a1), accent2: c(0x158cba), accent_ink: c(0x0e5f80),
                accent_soft: c(0xe2f2f8), sel_bg: c(0xe7f1f5), white: Color32::WHITE,
            }
        } else {
            Self {
                dark, ws_bg: t.bg_app, surface: t.bg_surface, head: t.bg_sunken, list_bg: t.bg_app,
                stage_bg: c(0x1b1f24), line: t.line1, outline: t.line2, fg1: t.fg1, fg2: t.fg2,
                fg3: t.fg3, accent: t.solid, accent2: t.accent, accent_ink: t.accent_ink,
                accent_soft: t.accent_soft, sel_bg: t.accent_soft, white: t.bg_raised,
            }
        }
    }
}

/// 专业模式自治 UI 状态（存于 egui temp data，不改 `uistate.rs`）。
#[derive(Clone)]
pub struct ProLocal {
    pub pro_focus: u8,
    pub prev_focus: u8,
    pub left_group_tab: u8,
    pub right_group_tab: u8,
    pub maximized: Option<usize>,
    pub ratios: Vec<(u32, f32)>,
    pub lib_tab: usize,
    pub lib_synced: bool,
    pub cast_open: Vec<String>,
    pub lib_body_scroll: f32,
    pub insp_tab: usize,
    pub insp_scroll: f32,
    pub insp_text: String,
    pub insp_line: usize,
    pub insp_dirty: bool,
    pub script_scroll: f32,
    pub script_search: String,
    pub script_search_open: bool,
    pub script_only_issues: bool,
    pub src_dirty: bool,
    pub src_commit_at: f64,
    pub last_follow_line: usize,
    pub safe_view: bool,
    pub stage_snap: bool,
    pub subtitle_burn: bool,
    pub quality_full: bool,
    pub vol: f32,
    pub muted: bool,
    pub edit_source: u8,
    pub tl_mode_all: bool,
    pub tl_filter_idx: usize,
    pub tl_layer_idx: usize,
    pub tl_jump: String,
    pub marks: Vec<u32>,
    pub section_pick: bool,
    pub range_only: bool,
    pub sel_clip_line: usize,
    pub hidden_tracks: Vec<i32>,
    pub locked_tracks: Vec<i32>,
    pub float_idx: Option<usize>,
    pub float_pos: [f32; 2],
    pub float_tab: usize,
    pub float_tab_active: u8,
    pub pos_choice: u8,
    pub spk_idx: usize,
    pub sub_idx: usize,
    pub insp_jump: String,
    pub es_tl_reset: bool,
}

impl Default for ProLocal {
    fn default() -> Self {
        Self {
            pro_focus: 0, prev_focus: 0, left_group_tab: 0, right_group_tab: 0, maximized: None,
            ratios: Vec::new(), lib_tab: 1, lib_synced: false, cast_open: Vec::new(), lib_body_scroll: 0.0,
            insp_tab: 0, insp_scroll: 0.0, insp_text: String::new(), insp_line: 0, insp_dirty: false,
            script_scroll: 0.0, script_search: String::new(), script_search_open: false, script_only_issues: false,
            src_dirty: false, src_commit_at: 0.0, last_follow_line: 0, safe_view: false, stage_snap: true,
            subtitle_burn: false, quality_full: false, vol: 0.8, muted: false, edit_source: 0, tl_mode_all: false,
            tl_filter_idx: 0, tl_layer_idx: 0, tl_jump: String::new(), marks: Vec::new(), section_pick: false,
            range_only: false, sel_clip_line: 0, hidden_tracks: Vec::new(), locked_tracks: Vec::new(),
            float_idx: None, float_pos: [340.0, 170.0], float_tab: 0, float_tab_active: 0, pos_choice: 7, spk_idx: 0, sub_idx: 0, insp_jump: String::new(), es_tl_reset: false,
        }
    }
}

// ---------------- 二叉分栏树（与 Web workbench.js 同构） ----------------
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Media,
    Settings,
    Lines,
    Screen,
    Time,
}

#[derive(Clone)]
pub(crate) enum Node {
    Group(Vec<Key>, usize),
    Split(char, usize, Box<Node>, Box<Node>),
}

fn ngrp(tabs: &[Key], active: usize) -> Node {
    Node::Group(tabs.to_vec(), active)
}

fn node_min(n: &Node, axis: char) -> f32 {
    match n {
        Node::Group(tabs, _) => {
            if axis == 'x' {
                tabs.iter().map(|k| match k { Key::Media => 180.0, Key::Screen => 336.0, Key::Settings => 216.0, Key::Lines => 228.0, Key::Time => 320.0 }).fold(0.0, f32::max)
            } else {
                30.0 + if tabs.iter().any(|k| *k == Key::Screen) { 170.0 } else { 113.0 }
            }
        }
        Node::Split(d, _, a, b) => {
            let (ma, mb) = (node_min(a, axis), node_min(b, axis));
            if *d == axis { ma + mb + 8.0 } else { ma.max(mb) }
        }
    }
}


/// 计算 workbench bounds（局部坐标，对应 Web `area()` 的 `{x:6, y:42, w:root.w-12, h:root.h-48}`）。
pub(crate) fn wb_bounds(area: Rect) -> Rect {
    r(area, 6.0, 42.0, area.width() - 12.0, area.height() - 48.0)
}

#[derive(Clone)]
pub(crate) struct Pane {
    pub key: Key,
    pub group_tabs: Vec<Key>,
    pub active_idx: usize,
    pub rect: Rect,
}

pub(crate) struct Cut {
    pub id: u32,
    pub dir: char,
    pub ratio: f32,
    pub hit: Rect,
}

fn default_tree(pro_focus: u8) -> Node {
    let media = ngrp(&[Key::Media, Key::Settings], 0);
    match pro_focus {
        2 => Node::Split('x', 20, Box::new(Node::Split('y', 21, Box::new(ngrp(&[Key::Screen], 0)), Box::new(ngrp(&[Key::Time], 0)))),
            Box::new(ngrp(&[Key::Settings, Key::Media, Key::Lines], 0))),
        _ => Node::Split('y', 1, Box::new(Node::Split('x', 2, Box::new(media), Box::new(Node::Split('x', 3,
            Box::new(ngrp(&[Key::Lines], 0)), Box::new(ngrp(&[Key::Screen], 0)))))), Box::new(ngrp(&[Key::Time], 0))),
    }
}

fn layout_node(n: &Node, rect: Rect, local: &ProLocal, panes: &mut Vec<Pane>, cuts: &mut Vec<Cut>) {
    match n {
        Node::Group(tabs, act) => {
            let active = if *act < tabs.len() { *act } else { 0 };
            panes.push(Pane { key: tabs[active], group_tabs: tabs.clone(), active_idx: active, rect });
        }
        Node::Split(d, id, a, b) => {
            let space = (if *d == 'x' { rect.width() } else { rect.height() }) - 8.0;
            let (ma, mb) = (node_min(a, *d), node_min(b, *d));
            let scale = (space / (ma + mb).max(1.0)).min(1.0);
            let factor = if scale < 1.0 { 0.78 * scale } else { (space * 0.86 / (ma + mb).max(1.0)).min(1.0) };
            let lo = (ma * factor).min(space * 0.83).ceil().min(space * 0.83);
            let hi = (space - (mb * factor).min(space * 0.83)).floor().max(lo);
            let cid = (*id as u32) * 31 + if *d == 'x' { 1 } else { 2 };
            let ratio = local.ratios.iter().find(|(k, _)| *k == cid).map(|(_, v)| *v).unwrap_or(match (*d, *id) {
                ('y', 1) => 0.69, ('x', 2) => 0.20, ('x', 3) => 0.36, ('x', 20) => 0.76, ('y', 21) => 0.43, _ => 0.5,
            });
            let pos = (space * ratio).round().clamp(lo, hi);
            if *d == 'x' {
                let ra = Rect::from_min_max(rect.min, Pos2::new(rect.left() + pos, rect.bottom()));
                let rb = Rect::from_min_max(Pos2::new(rect.left() + pos + 8.0, rect.top()), rect.max);
                cuts.push(Cut { id: cid, dir: 'x', ratio: pos / space.max(1.0), hit: Rect::from_min_size(Pos2::new(ra.right(), rect.top()), Vec2::new(8.0, rect.height())) });
                layout_node(a, ra, local, panes, cuts);
                layout_node(b, rb, local, panes, cuts);
            } else {
                let ra = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + pos));
                let rb = Rect::from_min_max(Pos2::new(rect.left(), rect.top() + pos + 8.0), rect.max);
                cuts.push(Cut { id: cid, dir: 'y', ratio: pos / space.max(1.0), hit: Rect::from_min_size(Pos2::new(rect.left(), ra.bottom()), Vec2::new(rect.width(), 8.0)) });
                layout_node(a, ra, local, panes, cuts);
                layout_node(b, rb, local, panes, cuts);
            }
        }
    }
}

/// 选中卡片按 Tab 弹出共享卡片快捷菜单（Web 专业模式 `editor.js` 窗口级 Tab 兜底）。
/// 由 `pro::draw` 与 lib.rs 的 `handle_virtual_key` 调用；返回 true 表示已消费本次 Tab。
pub fn open_tab_menu_ctx(ctx: &egui::Context, st: &mut AppState) -> bool {
    if st.view != View::Workspace || st.mode != Mode::Pro {
        return false;
    }
    if pro_quick::is_open(ctx) {
        return true;
    }
    let (code_mode, focus) = ctx
        .data(|d| d.get_temp::<(bool, u8)>(Id::new("mw-pro-tab-ctx")))
        .unwrap_or((false, 0));
    if focus == 3 || code_mode {
        return false;
    }
    let line = st.selection_line + 1;
    let raw = st.line_text(line).to_string();
    let trim = raw.trim();
    let is_chapter = trim.starts_with("#s") && (trim.len() == 2 || trim.as_bytes().get(2).map(|b| b.is_ascii_whitespace()).unwrap_or(false));
    if line == 0 || trim.is_empty() || is_chapter {
        return false;
    }
    ctx.data_mut(|d| d.insert_temp(Id::new("mw-pro-tab-open"), line));
    ctx.request_repaint();
    true
}

pub fn handle_tab_key(ctx: &egui::Context, st: &mut AppState) -> bool {
    if st.view != View::Workspace || st.mode != Mode::Pro || st.modal.is_some() {
        return false;
    }
    if !pro_quick::raw_tab_pressed(ctx) {
        return false;
    }
    let (prev_kb, prev_fp) = pro_quick::tab_prev_state(ctx);
    if pro_quick::is_open(ctx) {
        // 菜单已打开：吞掉 Tab（菜单内部用 keys_down 做条目移动），不再重复叠开
        let _ = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, egui::Key::Tab));
        pro_quick::sink_tab_focus(ctx);
        return true;
    }
    if prev_kb || prev_fp {
        // 正在输入框/焦点控件里或处于专注预览：不抢 Tab
        return false;
    }
    let _ = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, egui::Key::Tab));
    let _ = open_tab_menu_ctx(ctx, st);
    pro_quick::sink_tab_focus(ctx);
    true
}

pub fn draw(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi) {
    let area = ui.max_rect();
    let pal = Pal::from_t(t);
    ui.painter().with_clip_rect(ui.clip_rect()).rect_filled(area, 0.0, pal.ws_bg);
    ensure_media_cache(st, es);

    let mut local = widgets::load_state(ui, "pro_local_v2", ProLocal::default);
    let mut from_preset = false;
    if let Some(f) = ui.ctx().data_mut(|d| d.remove_temp::<u8>(egui::Id::new("mw-pro-quick-preset"))) {
        if f == 3 && local.pro_focus != 3 { local.prev_focus = local.pro_focus.min(2); }
        local.pro_focus = f;
        from_preset = true;
    }
    // 与 st.focus_preview（Esc/F 由 lib.rs handle_keys 维护）双向同步
    if st.focus_preview && local.pro_focus != 3 && !from_preset {
        local.prev_focus = local.pro_focus;
        local.pro_focus = 3;
    } else if !st.focus_preview && local.pro_focus == 3 && !from_preset {
        local.pro_focus = if local.prev_focus == 2 { 2 } else { 0 };
    }
    st.focus_preview = local.pro_focus == 3;
    if local.pro_focus != 3 {
        local.prev_focus = local.pro_focus;
    }

    if local.pro_focus == 3 {
        draw_full_preview(ui, st, t, es, area, &pal, &mut local);
        ui.ctx().data_mut(|d| d.insert_temp(Id::new("mw-pro-tab-ctx"), (es.code_mode, local.pro_focus)));
        pro_quick::save_tab_prev_state(ui.ctx(), st.focus_preview);
        widgets::save_state(ui, "pro_local_v2", local);
        return;
    }

    // 卡片 Tab 快捷菜单入口（物理按键；虚拟按键由 lib.rs 的 handle_virtual_key 调同一函数）
    let _ = handle_tab_key(ui.ctx(), st);
    ui.ctx().data_mut(|d| d.insert_temp(Id::new("mw-pro-tab-ctx"), (es.code_mode, local.pro_focus)));

    // 顶部 proQuick 条 [6, 0, W-12, 36]
    draw_quickbar(ui, st, &pal, r(area, 6.0, 0.0, area.width() - 12.0, 36.0), &mut local);

    let b = wb_bounds(area);
    let tree = default_tree(local.pro_focus);
    let mut panes = Vec::new();
    let mut cuts = Vec::new();
    layout_node(&tree, b, &local, &mut panes, &mut cuts);

    // 最大化覆盖
    if let Some(mi) = local.maximized {
        if mi < panes.len() {
            let p = &mut panes[mi];
            p.rect = b;
        }
    }

    // 分隔线拖拽
    for (ci, cut) in cuts.iter().enumerate() {
        if local.maximized.is_some() { continue; }
        let resp = ui.interact(cut.hit, ui.id().with(("pro-cut", cut.id)), Sense::drag());
        let cur = ui.painter().with_clip_rect(cut.hit.intersect(ui.clip_rect()));
        let (x0, y0, x1, y1) = if cut.dir == 'x' {
            let x = cut.hit.center().x;
            (x, cut.hit.top() + 4.0, x, cut.hit.bottom() - 4.0)
        } else {
            let y = cut.hit.center().y;
            (cut.hit.left() + 4.0, y, cut.hit.right() - 4.0, y)
        };
        if resp.hovered() || resp.dragged() {
            cur.line_segment([Pos2::new(x0.round() - 0.5, y0), Pos2::new(x1.round() - 0.5, y1)], Stroke::new(1.0, pal.accent2));
        }
        if resp.dragged() {
            let delta = if cut.dir == 'x' { ui.input(|i| i.pointer.delta().x) } else { ui.input(|i| i.pointer.delta().y) };
            let span = if cut.dir == 'x' { b.width() - 8.0 } else { b.height() - 8.0 };
            let nr = (cut.ratio + delta / span.max(1.0)).clamp(0.08, 0.92);
            if let Some(entry) = local.ratios.iter_mut().find(|(k, _)| *k == cut.id) {
                entry.1 = nr;
            } else {
                local.ratios.push((cut.id, nr));
            }
        }
        let _ = ci;
    }

    let rl_active: bool = ui.ctx().data(|d| d.get_temp::<crate::shell::skin_effects::ResponsiveLayout>(egui::Id::new("mw-responsive-layout"))).map(|r| r.single_column).unwrap_or(false);
    let narrow_single = area.width() <= 900.0 || rl_active;
    let active_pane_idx = ui.ctx().data(|d| d.get_temp::<u8>(egui::Id::new("mw-responsive-pane")).unwrap_or(1)) as usize;
    for (pi, pane) in panes.iter().enumerate() {
        if narrow_single {
            // 移动端/窄屏单栏模式：只绘制选中的那一个面板并铺满工作区（对应 Web @media 900px 单列）
            let want_key = match active_pane_idx {
                0 => Key::Media,
                2 => Key::Settings,
                _ => Key::Screen,
            };
            if pane.key != want_key { continue; }
            let mut sp = pane.clone();
            sp.rect = b;
            draw_pane(ui, st, t, es, &sp, &pal, &mut local);
        } else {
            draw_pane(ui, st, t, es, pane, &pal, &mut local);
        }
        let _ = pi;
    }
    if let Some(fi) = local.float_idx {
        let src = panes.iter().find(|p| p.key as usize == fi).cloned();
        if let Some(mut fp) = src {
            let fw = 560.0_f32.min(area.width() - 40.0);
            let fh = 480.0_f32.min(area.height() - 40.0);
            fp.rect = r(area, local.float_pos[0], local.float_pos[1], fw, fh);
            let fclip = fp.rect;
            let prev_clip = ui.clip_rect();
            ui.set_clip_rect(prev_clip.intersect(fclip));
            draw_panel_full(ui, st, t, es, &fp, &pal, &mut local, true);
            ui.set_clip_rect(prev_clip);
        }
    }
    pro_stage::draw_sub_screen(ui.ctx(), st, t, &local);
    pro_quick::draw_menu(ui.ctx(), st, es, t, pro_quick::MODE_PRO, Some(&mut local), None);
    pro_quick::save_tab_prev_state(ui.ctx(), st.focus_preview);
    widgets::save_state(ui, "pro_local_v2", local);
}


pub(crate) fn key_label(k: Key) -> &'static str {
    match k {
        Key::Media => "素材库",
        Key::Settings => "属性",
        Key::Lines => "剧本",
        Key::Screen => "监看",
        Key::Time => "时间轴",
    }
}

/// workbench `.wb-head`：高 30、bg `#e6e6e6`、r3、grip 竖点 + tab（选中 `#f0f0f0`/`#0e5f80`）+ 浮动/放大图标。
pub(crate) fn draw_wb_head(
    ui: &mut Ui, pal: &Pal, id_src: impl std::hash::Hash, head: Rect, tabs: &[Key], active_idx: usize,
    floating: bool, maximized: bool, show_float: bool, on_tab: &mut dyn FnMut(usize), on_float: &mut dyn FnMut(), on_max: &mut dyn FnMut(),
) {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(head, 3.0, pal.head);
    for col in 0..2 {
        let gx = head.left() + 9.0 + col as f32 * 4.0;
        for row in 0..3 {
            p.line_segment([Pos2::new(gx, head.top() + 8.0 + row as f32 * 4.0), Pos2::new(gx, head.top() + 9.5 + row as f32 * 4.0)], Stroke::new(1.0, c(0xababab)));
        }
    }
    let mut x = head.left() + 22.0;
    for (i, k) in tabs.iter().enumerate() {
        let label = key_label(*k);
        let w = (widgets::bold_width(ui, label, 12.0) + 18.0).max(if label == "属性" { 42.0 } else { 54.0 });
        let r_tab = Rect::from_min_size(Pos2::new(x, head.top() + 3.0), Vec2::new(w, 23.0));
        let resp = ui.interact(r_tab, ui.id().with(("wb-tab", &id_src, i)), Sense::click());
        let is_act = i == active_idx;
        let bg = if is_act { pal.surface } else { Color32::TRANSPARENT };
        ui.painter().with_clip_rect(clip).rect_filled(r_tab, 5.0, bg);
        if is_act {
            widgets::draw_bold(ui, clip, Rect::from_min_max(Pos2::new(r_tab.left() + 9.0, r_tab.top()), r_tab.right_bottom()), label, 12.0, pal.accent_ink, Align2::LEFT_CENTER);
        } else {
            widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(r_tab.left() + 9.0, r_tab.top()), r_tab.right_bottom()), label, 12.0, pal.fg3, Align2::LEFT_CENTER);
        }
        if resp.clicked() {
            on_tab(i);
        }
        x += w + 3.0;
    }
    let btn_y = head.top() + 3.0;
    let full_x = head.right() - 30.0;
    let flt_x = head.right() - 58.0;
    if show_float || floating {
        let fr = Rect::from_min_size(Pos2::new(flt_x, btn_y), Vec2::new(24.0, 23.0));
        if icon_btn(ui, fr, "copy", pal, floating, if floating { "放回工作区" } else { "浮动当前面板" }) {
            on_float();
        }
    }
    let mr = Rect::from_min_size(Pos2::new(full_x, btn_y), Vec2::new(24.0, 23.0));
    if icon_btn(ui, mr, if maximized { "close" } else { "fullscreen" }, pal, maximized, if maximized { "还原" } else { "临时放大" }) {
        on_max();
    }
}


pub(crate) fn icon_btn(ui: &mut Ui, rect: Rect, icon: &str, pal: &Pal, active: bool, tip: &str) -> bool {
    let resp = ui.interact(rect, ui.id().with(("pib", (rect.left() as i32) / 2, (rect.top() as i32) / 2)), Sense::click());
    let bg = if active { pal.accent_soft } else if resp.hovered() { pal.surface } else { Color32::TRANSPARENT };
    let fg = if active { pal.accent_ink } else { pal.fg2 };
    let p = ui.painter().with_clip_rect(ui.clip_rect());
    if bg.a() > 0 {
        p.rect_filled(rect, 2.0, bg);
    }
    let isz = rect.width().min(rect.height()).min(14.0);
    svgicon::draw(&p, Rect::from_center_size(rect.center(), Vec2::splat(isz)), icon, fg, 1.85);
    let _ = resp.clone().on_hover_text(tip);
    resp.clicked()
}

/// 指定固定位置的图标按钮（避免同排按钮 id 冲突）。
pub(crate) fn icon_btn_id(ui: &mut Ui, id_key: &str, rect: Rect, icon: &str, pal: &Pal, active: bool, tip: &str) -> bool {
    let resp = ui.interact(rect, ui.id().with(("pibk", id_key, rect.left() as i32, rect.top() as i32)), Sense::click());
    let bg = if active { pal.accent_soft } else if resp.hovered() { pal.surface } else { Color32::TRANSPARENT };
    let fg = if active { pal.accent_ink } else { pal.fg2 };
    let p = ui.painter().with_clip_rect(ui.clip_rect());
    if bg.a() > 0 {
        p.rect_filled(rect, 2.0, bg);
    }
    let isz = rect.width().min(rect.height()).min(14.0);
    svgicon::draw(&p, Rect::from_center_size(rect.center(), Vec2::splat(isz)), icon, fg, 1.85);
    let _ = resp.clone().on_hover_text(tip);
    resp.clicked()
}

pub(crate) fn ghost_btn(ui: &mut Ui, id_key: &str, rect: Rect, label: &str, pal: &Pal, tip: &str) -> bool {
    let resp = ui.interact(rect, ui.id().with(("pgb", id_key, rect.left() as i32, rect.top() as i32)), Sense::click());
    let bg = if resp.hovered() { pal.head } else { Color32::TRANSPARENT };
    let p = ui.painter().with_clip_rect(ui.clip_rect());
    if bg.a() > 0 { p.rect_filled(rect, 2.0, bg); }
    p.rect_stroke(rect.shrink(0.5), 2.0, Stroke::new(1.0, pal.outline));
    widgets::draw_text(ui, ui.clip_rect(), rect, label, 11.0, pal.fg1, Align2::CENTER_CENTER);
    let _ = resp.clone().on_hover_text(tip);
    resp.clicked()
}

fn draw_quickbar(ui: &mut Ui, st: &mut AppState, pal: &Pal, rect: Rect, local: &mut ProLocal) {
    let clip = ui.clip_rect();
    widgets::panel(ui, rect, pal.surface, 2.0, Some(pal.line));
    let items = [(0u8, "剧本对照", 78.0), (2u8, "时间轴模式", 91.0), (3u8, "完全预览", 78.0)];
    let total = 78.0 + 6.0 + 91.0 + 6.0 + 78.0;
    let mut x = rect.center().x - total * 0.5;
    for (key, label, w) in items {
        let r_btn = Rect::from_min_size(Pos2::new(x, rect.top() + 4.0), Vec2::new(w, 28.0));
        let active = local.pro_focus == key;
        let resp = ui.interact(r_btn, ui.id().with(("pro-quick", key)), Sense::click());
        let bg = if active { pal.accent } else if resp.hovered() { pal.head } else { pal.surface };
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(r_btn, 2.0, bg);
        if !active {
            p.rect_stroke(r_btn.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
        }
        if active {
            widgets::draw_bold(ui, clip, r_btn, label, 13.0, pal.white, Align2::CENTER_CENTER);
        } else {
            widgets::draw_text(ui, clip, r_btn, label, 13.0, pal.fg1, Align2::CENTER_CENTER);
        }
        if resp.clicked() {
            apply_quick(local, st, key);
        }
        x += w + 6.0;
    }
}

fn apply_quick(local: &mut ProLocal, st: &mut AppState, key: u8) {
    if key == 3 {
        if local.pro_focus != 3 { local.prev_focus = local.pro_focus; }
        local.pro_focus = 3;
        st.focus_preview = true;
    } else {
        local.pro_focus = key;
        local.prev_focus = key;
        local.maximized = None;
        st.focus_preview = false;
        if key == 0 {
            local.right_group_tab = 0;
        } else if key == 2 {
            local.right_group_tab = 0;
        }
    }
}

fn draw_pane(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, pane: &Pane, pal: &Pal, local: &mut ProLocal) {
    if local.float_idx == Some(pane.key as usize) {
        return;
    }
    if let Some(mi) = local.maximized {
        let is_this_max = {
            let b = wb_bounds(ui.max_rect());
            (pane.rect.width() - b.width()).abs() < 1.0 && (pane.rect.height() - b.height()).abs() < 1.0
        };
        if !is_this_max {
            return;
        }
        let _ = mi;
    }
    draw_panel_full(ui, st, t, es, pane, pal, local, false);
}

fn draw_panel_full(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, pane: &Pane, pal: &Pal, local: &mut ProLocal, floating: bool) {
    let rect = pane.rect;
    let head = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + 30.0));
    let is_max = local.maximized.is_some() && !floating && (rect.width() - wb_bounds(ui.max_rect()).width()).abs() < 1.0;
    let tabs = pane.group_tabs.clone();
    let mut active = pane.active_idx;
    // 同步自治字段到激活 tab
    if !floating {
        if tabs.len() == 2 && tabs.contains(&Key::Media) && tabs.contains(&Key::Settings) {
            active = local.left_group_tab.min(1) as usize;
        } else if tabs.len() == 3 {
            active = local.right_group_tab.min(2) as usize;
        }
    } else if local.float_tab < tabs.len() {
        active = local.float_tab;
    }
    let _ = floating;
    // 非根的 Lines 单独组也允许浮动；Screen / Time 根组也显示放大。统一多 tab 显示浮动。
    let show_float = !is_max || floating;
    let mut tab_sel = None;
    let mut do_float = false;
    let mut do_max = false;
    draw_wb_head(ui, pal, ("wbh", rect.left() as i32, rect.top() as i32, floating), head, &tabs, active, floating, is_max, show_float,
        &mut |i| tab_sel = Some(i), &mut || do_float = true, &mut || do_max = true);
    if let Some(i) = tab_sel {
        let k = tabs[i];
        if floating {
            local.float_tab = i;
            local.float_tab_active = i as u8;
        } else if tabs.len() == 2 && tabs.contains(&Key::Media) && tabs.contains(&Key::Settings) {
            local.left_group_tab = i as u8;
            if k == Key::Settings { es.inspector_open = true; }
        } else if tabs.len() == 3 {
            local.right_group_tab = i as u8;
        }
    }
    if do_float {
        if floating {
            local.float_idx = None;
        } else {
            local.float_idx = Some(pane.key as usize);
            local.float_tab = active;
            local.float_pos = [34.0, 120.0];
        }
    }
    if do_max {
        local.maximized = if is_max { None } else { Some(0) };
    }
    let body = Rect::from_min_max(Pos2::new(rect.left(), head.bottom()), rect.max);
    draw_pane_body(ui, st, t, es, pane.key, body, pal, local);
}

fn draw_pane_body(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, key: Key, body: Rect, pal: &Pal, local: &mut ProLocal) {
    match key {
        Key::Media => pro_cards::draw_library(ui, st, t, es, body, pal, local),
        Key::Settings => pro_cards::draw_inspector(ui, st, t, es, body, pal, local),
        Key::Lines => pro_cards::draw_script_dock(ui, st, t, es, body, pal, local),
        Key::Screen => {
            pro_stage::draw_monitor(ui, st, t, es, body, pal, local);
        }
        Key::Time => pro_timeline::draw_timeline(ui, st, t, es, body, pal, local),
    }
}

/// 完全预览（Web `cleanPreview`）：#stageArea 满铺 `[0,0,W,832]` + `#transport` `[0,832,W,40]` + 左下「退出预览 · Esc」胶囊。
fn draw_full_preview(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, area: Rect, pal: &Pal, local: &mut ProLocal) {
    let prev_h = (area.height() - 40.0).max(80.0);
    let stage_group = Rect::from_min_max(area.min, Pos2::new(area.right(), area.top() + prev_h));
    pro_stage::draw_full_preview_stage(ui, st, t, es, stage_group, pal, local);
    let tr = Rect::from_min_max(Pos2::new(area.left(), stage_group.bottom()), area.max);
    pro_stage::draw_transport_inset(ui, st, t, tr, pal, local, 104.0);
    // 左下退出预览按钮（Web 绝对 [10,836,95,23]）
    let exit_r = Rect::from_min_size(Pos2::new(tr.left() + 4.0, tr.top() + 8.0), Vec2::new(96.0, 23.0));
    if ghost_btn(ui, "leave-preview", exit_r, "退出预览 · Esc", pal, "退出完全预览（Esc / F）") {
        local.pro_focus = if local.prev_focus == 2 { 2 } else { 0 };
        st.focus_preview = false;
    }
}

pub(crate) fn ensure_media_cache(st: &AppState, es: &mut crate::uistate::EchoUi) {
    let media_src = st.doc_raw.as_ref().and_then(|d| d.get("media")).and_then(|v| v.as_str()).unwrap_or("");
    if es.wb_media_src != media_src {
        es.wb_media_src = media_src.to_string();
        es.wb_media = crate::model::parse_media(media_src);
    }
    let chars_src = st.doc_raw.as_ref().and_then(|d| d.get("chars")).and_then(|v| v.as_str()).unwrap_or("");
    if es.wb_chars_src != chars_src {
        es.wb_chars_src = chars_src.to_string();
        es.wb_chars = crate::model::parse_chars(chars_src);
    }
    let ckey = st.summary.to_string();
    if es.wb_colors_src != ckey {
        es.wb_colors_src = ckey;
        es.wb_colors.clear();
        if let Some(arr) = st.summary.get("characters").and_then(|v| v.as_array()) {
            for item in arr {
                if let (Some(name), Some(col)) = (item.get("name").and_then(|v| v.as_str()), item.get("color").and_then(|v| v.as_str())) {
                    if let Some(cc) = crate::model::parse_hex(col) {
                        es.wb_colors.insert(name.to_string(), (cc.r() as u32) << 16 | (cc.g() as u32) << 8 | cc.b() as u32);
                    }
                }
            }
        }
        for g in es.wb_chars.iter_mut() {
            g.color = es.wb_colors.get(&g.name).copied().map(c);
        }
    }
}
