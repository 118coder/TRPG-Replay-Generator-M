//! 专业模式与 AVG 模式共享的卡片快捷菜单（Tab / 双击非正文区）、卡片右键菜单、卡片间距菜单、
//! 时间轴片段/标记右键菜单，以及内联改台词与「预览此句画面」悬浮预览。
//!
//! 对照 Web 真值：`frontend/js/shared/script-card.js` 的 `quickMenu` / `menuItems`、
//! `features/editor/script-list-events.js` 的 `openCardTabMenu` / `openRowMenu`、
//! `features/avg-studio/avg-menus.js` 的 `openCardTabMenuAvg` / `blockMenu` / `openGapMenu`、
//! `features/timeline/timeline-bind.js` 的片段与标记右键菜单。
//!
//! 所有写回都走 `AppState::set_script` / `patch_overrides_and_recompile`（带撤销历史）。

use super::ProLocal;
use crate::avg::avg_state::AvgLocal;
use crate::rgldoc::RglDoc;
use crate::svgicon;
use crate::uistate::EchoUi;
use crate::widgets;
use egui::{Align2, Color32, Id, Key, Modifiers, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::cardmodel::{self, Parsed};
use mw_ui_core::state::{AppState, Mode, ToastLevel};
use mw_ui_core::tokens::Tokens;

pub const MODE_PRO: u8 = 0;
pub const MODE_AVG: u8 = 1;

pub const KIND_QUICK: u8 = 0;
pub const KIND_CONTEXT: u8 = 1;
pub const KIND_GAP: u8 = 2;
pub const KIND_TL_CLIP: u8 = 3;
pub const KIND_TL_MARKER: u8 = 4;

const ITEM_H: f32 = 28.0;
const SEP_H: f32 = 7.0;
const PAD: f32 = 5.0;
const ICON_W: f32 = 18.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    None,
    EditText(usize),
    ReplaceSpeaker(usize, String, String),
    VoiceStudio(usize),
    PreviewLine(usize),
    InsertAbove(usize, String, String),
    InsertBelow(usize, String, String),
    AddFx(usize),
    Locate(usize),
    Duplicate(usize),
    Move(usize, i32),
    Delete(usize),
    StageEdit(usize),
    CopyProps(usize),
    PasteProps(usize),
    Shortcuts,
    TogglePerfGroup(usize),
    GapInsert(String, String),
    GapOpenInsert,
    TlLocate(usize),
    TlSplit(usize),
    TlSetTrack(usize, i32),
    TlNextTrack(usize),
    TlDelete(usize),
    TlVoice(usize),
    TlJumpMarker(u32),
    TlRemoveMarker(u32),
}

#[derive(Clone, Debug)]
pub struct MenuItem {
    pub label: String,
    pub icon: &'static str,
    pub kbd: &'static str,
    pub danger: bool,
    pub disabled: bool,
    pub sep: bool,
    pub children: Vec<MenuItem>,
    pub action: Action,
}

impl MenuItem {
    fn leaf(label: impl Into<String>, icon: &'static str, kbd: &'static str, action: Action) -> Self {
        Self { label: label.into(), icon, kbd, danger: false, disabled: false, sep: false, children: Vec::new(), action }
    }
    fn parent(label: impl Into<String>, icon: &'static str, children: Vec<MenuItem>) -> Self {
        Self { label: label.into(), icon, kbd: "", danger: false, disabled: false, sep: false, children, action: Action::None }
    }
    fn sep() -> Self {
        Self { label: String::new(), icon: "", kbd: "", danger: false, disabled: false, sep: true, children: Vec::new(), action: Action::None }
    }
    fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    fn disabled(mut self, d: bool) -> Self {
        self.disabled = d;
        self
    }
}

/// 共享菜单/预览/内联编辑状态（存于 egui temp，跨帧、跨模式切换保持）。
#[derive(Clone, Debug)]
pub struct MenuState {
    pub open: bool,
    pub mode: u8,
    pub kind: u8,
    pub line: usize,
    pub anchor: [f32; 2],
    pub card_rect: [f32; 4],
    pub focus: usize,
    pub sub_open: Option<usize>,
    pub sub_focus: usize,
    pub sub2_open: Option<usize>,
    pub sub2_focus: usize,
    pub opened_at: f64,
    pub opened_pass: u64,
    pub clip_track: i32,
    pub clip_start: u32,
    pub clip_frames: u32,
    pub mark_frame: u32,
    pub preview_open: bool,
    pub preview_mode: u8,
    pub preview_line: usize,
    pub preview_frame: u32,
    pub preview_rect: [f32; 4],
    pub preview_anchor: [f32; 2],
    pub preview_opened_pass: u64,
    pub esc_pass: u64,
}

impl Default for MenuState {
    fn default() -> Self {
        Self {
            open: false,
            mode: MODE_PRO,
            kind: KIND_QUICK,
            line: 0,
            anchor: [0.0, 0.0],
            card_rect: [0.0, 0.0, 0.0, 0.0],
            focus: 0,
            sub_open: None,
            sub_focus: 0,
            sub2_open: None,
            sub2_focus: 0,
            opened_at: -10.0,
            opened_pass: u64::MAX,
            clip_track: 0,
            clip_start: 0,
            clip_frames: 0,
            mark_frame: 0,
            preview_open: false,
            preview_mode: MODE_PRO,
            preview_line: 0,
            preview_frame: 0,
            preview_rect: [0.0, 0.0, 0.0, 0.0],
            preview_anchor: [0.0, 0.0],
            preview_opened_pass: u64::MAX,
            esc_pass: u64::MAX,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct InlineEdit {
    pub active: bool,
    pub mode: u8,
    pub line: usize,
    pub buf: String,
    pub focus_done: bool,
}

fn state_id() -> Id {
    Id::new("mw-shared-card-menu-state")
}
fn inline_id() -> Id {
    Id::new("mw-shared-inline-edit-state")
}
fn prev_keys_id() -> Id {
    Id::new("mw-shared-card-menu-prev-keys")
}

pub fn load_state(ctx: &egui::Context) -> MenuState {
    ctx.data(|d| d.get_temp::<MenuState>(state_id())).unwrap_or_default()
}
pub fn save_state(ctx: &egui::Context, s: MenuState) {
    ctx.data_mut(|d| d.insert_temp(state_id(), s));
}
pub fn load_inline(ctx: &egui::Context) -> InlineEdit {
    ctx.data(|d| d.get_temp::<InlineEdit>(inline_id())).unwrap_or_default()
}
pub fn save_inline(ctx: &egui::Context, e: InlineEdit) {
    ctx.data_mut(|d| d.insert_temp(inline_id(), e));
}
pub fn inline_editing_for(ctx: &egui::Context, mode: u8, line: usize) -> bool {
    let e = load_inline(ctx);
    e.active && e.mode == mode && e.line == line
}

/// 是否有共享菜单/预览打开（供 lib.rs 路由按键时优先拦截全局快捷键）。
pub fn is_open(ctx: &egui::Context) -> bool {
    let s = load_state(ctx);
    s.open || s.preview_open
}

/// 仅卡片菜单（不含悬浮预览）是否打开；用于 lib.rs 在菜单打开时拦截全局快捷键。
pub fn menu_open(ctx: &egui::Context) -> bool {
    load_state(ctx).open
}

/// 上一帧结束时「是否有键盘焦点」与「是否在专注预览」（用于 Tab 判定输入态，避开 egui 同帧自动焦点遍历的干扰）。
pub fn tab_prev_state(ctx: &egui::Context) -> (bool, bool) {
    ctx.data(|d| d.get_temp::<(bool, bool)>(Id::new("mw-card-tab-prev"))).unwrap_or((false, false))
}

pub fn save_tab_prev_state(ctx: &egui::Context, focus_preview: bool) {
    let kb = ctx.wants_keyboard_input();
    ctx.data_mut(|d| d.insert_temp(Id::new("mw-card-tab-prev"), (kb, focus_preview)));
}

/// 清除 egui 因 Tab 焦点遍历自动给外壳/面板控件加的焦点（否则下一帧会被误判为输入态）。
pub fn sink_tab_focus(ctx: &egui::Context) {
    if let Some(id) = ctx.memory(|m| m.focused()) {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
}

/// 本帧是否按下了纯 Tab 键（读取 raw.events，不受 lib.rs 是否已 consume 影响）。
pub fn raw_tab_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        i.raw.events.iter().any(|e| {
            matches!(e, egui::Event::Key { key: Key::Tab, pressed: true, modifiers, .. }
                if !modifiers.ctrl && !modifiers.command && !modifiers.alt && !modifiers.shift)
        })
    })
}

/// Esc 优先栈：关闭预览或多级菜单（lib.rs 的 `close_any_open` 会调用）。
pub fn handle_escape(ctx: &egui::Context) -> bool {
    let mut s = load_state(ctx);
    let mut handled = false;
    if s.preview_open {
        s.preview_open = false;
        handled = true;
    }
    if s.open {
        if s.sub2_open.is_some() {
            s.sub2_open = None;
            handled = true;
        } else if s.sub_open.is_some() {
            s.sub_open = None;
            s.sub2_open = None;
            handled = true;
        } else {
            s.open = false;
            handled = true;
        }
    }
    if handled {
        s.esc_pass = ctx.cumulative_pass_nr();
        save_state(ctx, s);
        ctx.request_repaint();
    }
    handled
}

fn sync_prev_keys(ctx: &egui::Context) {
    let cur: Vec<Key> = ctx.input(|i| i.keys_down.iter().copied().collect());
    ctx.data_mut(|d| d.insert_temp(prev_keys_id(), cur));
}

fn close_menu_state(s: &mut MenuState) {
    s.open = false;
    s.sub_open = None;
    s.sub2_open = None;
    s.focus = 0;
    s.sub_focus = 0;
    s.sub2_focus = 0;
}

pub fn open_quick_menu(ctx: &egui::Context, mode: u8, line: usize, card_rect: Rect, anchor: Pos2) {
    let mut s = load_state(ctx);
    s.open = true;
    s.mode = mode;
    s.kind = KIND_QUICK;
    s.line = line;
    s.anchor = [anchor.x, anchor.y];
    s.card_rect = [card_rect.left(), card_rect.top(), card_rect.right(), card_rect.bottom()];
    s.focus = 0;
    s.sub_open = None;
    s.sub2_open = None;
    s.opened_at = ctx.input(|i| i.time);
    s.opened_pass = ctx.cumulative_pass_nr();
    sync_prev_keys(ctx);
    save_state(ctx, s);
}

pub fn open_context_menu(ctx: &egui::Context, mode: u8, line: usize, card_rect: Rect, anchor: Pos2) {
    let mut s = load_state(ctx);
    s.open = true;
    s.mode = mode;
    s.kind = KIND_CONTEXT;
    s.line = line;
    s.anchor = [anchor.x, anchor.y];
    s.card_rect = [card_rect.left(), card_rect.top(), card_rect.right(), card_rect.bottom()];
    s.focus = 0;
    s.sub_open = None;
    s.sub2_open = None;
    s.opened_at = ctx.input(|i| i.time);
    s.opened_pass = ctx.cumulative_pass_nr();
    sync_prev_keys(ctx);
    save_state(ctx, s);
}

pub fn open_gap_menu(ctx: &egui::Context, after_line: usize, anchor: Pos2) {
    let mut s = load_state(ctx);
    s.open = true;
    s.mode = MODE_AVG;
    s.kind = KIND_GAP;
    s.line = after_line;
    s.anchor = [anchor.x, anchor.y];
    s.card_rect = [0.0; 4];
    s.focus = 0;
    s.sub_open = None;
    s.sub2_open = None;
    s.opened_at = ctx.input(|i| i.time);
    s.opened_pass = ctx.cumulative_pass_nr();
    sync_prev_keys(ctx);
    save_state(ctx, s);
}

pub fn open_tl_clip_menu(ctx: &egui::Context, line: usize, track: i32, start: u32, frames: u32, anchor: Pos2) {
    let mut s = load_state(ctx);
    s.open = true;
    s.mode = MODE_PRO;
    s.kind = KIND_TL_CLIP;
    s.line = line;
    s.clip_track = track;
    s.clip_start = start;
    s.clip_frames = frames;
    s.anchor = [anchor.x, anchor.y];
    s.card_rect = [0.0; 4];
    s.focus = 0;
    s.sub_open = None;
    s.sub2_open = None;
    s.opened_at = ctx.input(|i| i.time);
    s.opened_pass = ctx.cumulative_pass_nr();
    sync_prev_keys(ctx);
    save_state(ctx, s);
}

pub fn open_tl_marker_menu(ctx: &egui::Context, frame: u32, anchor: Pos2) {
    let mut s = load_state(ctx);
    s.open = true;
    s.mode = MODE_PRO;
    s.kind = KIND_TL_MARKER;
    s.line = 0;
    s.mark_frame = frame;
    s.anchor = [anchor.x, anchor.y];
    s.card_rect = [0.0; 4];
    s.focus = 0;
    s.sub_open = None;
    s.sub2_open = None;
    s.opened_at = ctx.input(|i| i.time);
    s.opened_pass = ctx.cumulative_pass_nr();
    sync_prev_keys(ctx);
    save_state(ctx, s);
}

// ============================ 角色 / 素材辅助 ============================

/// 角色与差分列表（顺序同 Web `uniqueCharNames` / `variantsOf`：来自 summary.characters）。
pub fn char_choices(st: &AppState) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    if let Some(arr) = st.summary.get("characters").and_then(|v| v.as_array()) {
        for c in arr {
            let name = c.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            let raw_sub = c.get("subtype").and_then(|v| v.as_str()).unwrap_or("default").trim();
            let sub = if raw_sub.is_empty() { "default" } else { raw_sub };
            if let Some(e) = out.iter_mut().find(|(n, _)| n == name) {
                if !e.1.iter().any(|x| x == sub) {
                    e.1.push(sub.to_string());
                }
            } else {
                out.push((name.to_string(), vec![sub.to_string()]));
            }
        }
    }
    if out.is_empty() {
        let chs = st.doc_raw.as_ref().and_then(|d| d.get("chars")).and_then(|v| v.as_str()).unwrap_or("");
        for g in crate::model::parse_chars(chs) {
            out.push((g.name, g.diffs));
        }
    }
    if out.is_empty() {
        out.push(("旁白".into(), vec!["default".into()]));
    }
    out
}

pub fn first_cast(st: &AppState) -> String {
    let choices = char_choices(st);
    for (name, _) in &choices {
        if name != "KP" && name != "旁白" {
            return name.clone();
        }
    }
    choices.first().map(|(n, _)| n.clone()).unwrap_or_else(|| "旁白".into())
}

pub fn default_speaker(st: &AppState, mode: u8) -> String {
    if mode == MODE_AVG {
        return first_cast(st);
    }
    char_choices(st).first().map(|(n, _)| n.clone()).unwrap_or_else(|| "旁白".into())
}

pub fn default_bg(st: &AppState) -> String {
    if let Some(v) = st.summary.get("mediaByType").and_then(|m| m.get("Background")).and_then(|b| b.as_array()) {
        if let Some(s) = v.first().and_then(|x| x.as_str()) {
            if !s.is_empty() {
                return s.to_string();
            }
        }
    }
    let media = st.doc_raw.as_ref().and_then(|d| d.get("media")).and_then(|v| v.as_str()).unwrap_or("");
    for line in media.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some((lhs, rhs)) = t.split_once('=') {
            if rhs.trim_start().starts_with("Background(") {
                let name = lhs.trim();
                if !name.is_empty() {
                    return name.to_string();
                }
            }
        }
    }
    "black".into()
}

/// 与 Web `replaceSpeakerInRaw` 一致：只替换 `[..]` 里第一个说话人 token，保留其余说话人、
/// 透明度 `(90)` 修饰以及冒号后的台词正文。
pub fn replace_speaker_in_raw(raw: &str, name: &str, subtype: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let text = raw;
    let t = text.trim_start();
    if !t.starts_with('[') {
        return None;
    }
    let end = t.find(']')?;
    let inner = &t[1..end];
    let rest = &t[end + 1..];
    // 非对白（没有冒号）不替换
    let mut after = rest;
    if after.starts_with('<') {
        match after.find('>') {
            Some(gt) => after = &after[gt + 1..],
            None => return None,
        }
    }
    if !after.starts_with(':') {
        return None;
    }
    let sub = subtype.trim();
    let token = if sub.is_empty() || sub == "default" { name.to_string() } else { format!("{}.{}", name, sub) };
    let items: Vec<String> = inner.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    let mut first_rep = token;
    if let Some(first) = items.first() {
        // 保留原有透明度修饰，例如 `小白(90)` / `小白.生气(90)`
        if let Some(open) = first.find('(') {
            if first.ends_with(')') {
                first_rep.push_str(&first[open..]);
            }
        }
    }
    let mut new_items = vec![first_rep];
    if items.len() > 1 {
        new_items.extend(items[1..].iter().cloned());
    }
    let leading: String = text[..text.len() - t.len()].to_string();
    Some(format!("{}[{}]{}", leading, new_items.join(","), rest))
}

/// 保留 `[说话人]` 与可选 `<方法>`，替换冒号后的台词正文（换行写成 `^`）。
pub fn dialog_prefix_end(raw: &str) -> Option<usize> {
    let t = raw.trim_start();
    if !t.starts_with('[') {
        return None;
    }
    let eb = t.find(']')?;
    let mut head_end = eb + 1;
    let after = &t[head_end..];
    if after.starts_with('<') {
        if let Some(gt) = after.find('>') {
            head_end += gt + 1;
        }
    }
    if !t[head_end..].starts_with(':') {
        return None;
    }
    Some(head_end + 1)
}

pub fn write_dialog_text(st: &mut AppState, line1: usize, new_text: &str) {
    let raw = st.line_text(line1).to_string();
    let t = raw.trim_start();
    let Some(head_end) = dialog_prefix_end(&raw) else { return };
    let prefix = &t[..head_end];
    let clean = new_text.replace('\r', "").replace('\n', "^");
    // 保留原句的句尾演出效果 <effect> 与声音标记 {音效;延迟}（与 Web setLineText 只改正文一致）
    let (sounds, effect) = match cardmodel::parse_line(&raw) {
        Parsed::Dialog { sounds, effect, .. } => (sounds, effect),
        _ => (Vec::new(), String::new()),
    };
    let mut next = format!("{}{}", prefix, clean);
    if !effect.is_empty() {
        next.push('<');
        next.push_str(&effect);
        next.push('>');
    }
    for snd in &sounds {
        next.push('{');
        next.push_str(snd);
        next.push('}');
    }
    if next == raw {
        return;
    }
    let mut lines: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
    if line1 >= 1 && line1 <= lines.len() {
        lines[line1 - 1] = next;
        st.set_script(lines.join("\n"), "编辑台词", true);
        st.compile_now();
    }
}

/// 内联改台词编辑器（Pro 剧本坞与 AVG 卡片共用）。返回 true 表示本帧该卡片正文由编辑器接管。
#[allow(clippy::too_many_arguments)]
pub fn draw_inline_editor(ui: &mut Ui, t: &Tokens, st: &mut AppState, rect: Rect, clip: Rect, mode: u8, line1: usize) -> bool {
    let ctx = ui.ctx().clone();
    let ed = load_inline(&ctx);
    if !ed.active || ed.mode != mode || ed.line != line1 {
        return false;
    }
    let visible = rect.intersect(clip);
    if visible.width() < 24.0 || visible.height() < 16.0 {
        return true;
    }
    {
        let p = ui.painter().with_clip_rect(visible);
        p.rect_filled(rect, 2.0, t.bg_raised);
        p.rect_stroke(rect.shrink(0.5), 2.0, Stroke::new(1.0, t.accent));
    }
    let inner = rect.shrink2(Vec2::new(4.0, 2.0));
    let edit_id = Id::new("mw-shared-inline-edit-ta");
    let focused = ui.memory(|m| m.has_focus(edit_id));
    let mut enter = false;
    let mut esc = false;
    if focused {
        enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        esc = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    }
    if esc {
        let mut e = load_inline(&ctx);
        e.active = false;
        save_inline(&ctx, e);
        ctx.request_repaint();
        return false;
    }
    if enter {
        let buf = load_inline(&ctx).buf;
        let mut e = load_inline(&ctx);
        e.active = false;
        save_inline(&ctx, e);
        write_dialog_text(st, line1, &buf);
        ctx.request_repaint();
        return false;
    }
    let mut buf = load_inline(&ctx).buf;
    let resp = {
        let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        sub.set_clip_rect(visible);
        sub.add(
            egui::TextEdit::multiline(&mut buf)
                .id(edit_id)
                .frame(false)
                .font(widgets::font(12.5))
                .text_color(t.fg1)
                .desired_width(inner.width())
                .margin(egui::Margin::symmetric(2.0, 1.0)),
        )
    };
    let mut e = load_inline(&ctx);
    if resp.changed() {
        e.buf = buf;
    }
    if !resp.has_focus() && !e.focus_done {
        ui.memory_mut(|m| m.request_focus(edit_id));
        e.focus_done = true;
    } else if resp.lost_focus() && e.focus_done && !enter && !esc {
        // 失焦保存（与 Web inlineEdit blur 行为一致）
        let b2 = e.buf.clone();
        e.active = false;
        save_inline(&ctx, e);
        write_dialog_text(st, line1, &b2);
        ctx.request_repaint();
        return false;
    }
    save_inline(&ctx, e);
    true
}

pub fn start_inline_edit(ctx: &egui::Context, st: &AppState, mode: u8, line1: usize) {
    let raw = st.line_text(line1).to_string();
    let cm = cardmodel::build_card(line1, &raw, st.stmt_of_line(line1), st.segment_of_line(line1));
    if !cm.is_dialog {
        return;
    }
    save_inline(ctx, InlineEdit { active: true, mode, line: line1, buf: cm.text.clone(), focus_done: false });
    ctx.request_repaint();
}

// ============================ 菜单条目 ============================

fn quick_items(st: &AppState, es: &EchoUi, state: &MenuState) -> Vec<MenuItem> {
    let line = state.line;
    if line == 0 {
        return Vec::new();
    }
    let raw = st.line_text(line).to_string();
    let cm = cardmodel::build_card(line, &raw, st.stmt_of_line(line), st.segment_of_line(line));
    let _ = es;
    let mut items: Vec<MenuItem> = Vec::new();
    if cm.is_dialog {
        items.push(MenuItem::leaf("编辑台词", "pencil-line", "Tab", Action::EditText(line)));
        let chars = char_choices(st);
        let children: Vec<MenuItem> = chars.into_iter().take(30).map(|(name, variants)| {
            let subs: Vec<MenuItem> = variants.into_iter().map(|sub| {
                let label = if sub == "default" { format!("{}（默认立绘）", name) } else { format!("{} · {}", name, sub) };
                MenuItem::leaf(label, "user", "", Action::ReplaceSpeaker(line, name.clone(), sub))
            }).collect();
            MenuItem::parent(name, "user", subs)
        }).collect();
        items.push(MenuItem::parent("换角色立绘", "user", children));
        items.push(MenuItem::leaf("录音与人声剪辑…", "volume", "", Action::VoiceStudio(line)));
    }
    items.push(MenuItem::leaf("预览此句画面", "eye", "", Action::PreviewLine(line)));
    let sp = default_speaker(st, state.mode);
    let bg = default_bg(st);
    items.push(MenuItem::parent("上方插入", "plus", vec![
        MenuItem::leaf("台词", "bubble", "", Action::InsertAbove(line, format!("[{}]:新台词", sp), "上方插入台词".into())),
        MenuItem::leaf("旁白", "text", "", Action::InsertAbove(line, "[旁白]:新旁白".into(), "上方插入旁白".into())),
        MenuItem::leaf("背景切换", "image", "", Action::InsertAbove(line, format!("<background>:{}", bg), "上方插入背景".into())),
        MenuItem::leaf("天气", "weather", "", Action::InsertAbove(line, "<fx:weather.rain>:amount=(1,1)".into(), "上方插入天气".into())),
        MenuItem::leaf("镜头", "camera", "", Action::InsertAbove(line, "<fx:camera.push>:time=(0,30),amount=(1.12,1.12)".into(), "上方插入镜头".into())),
        MenuItem::leaf("等待", "clock", "", Action::InsertAbove(line, "<wait>:30".into(), "上方插入等待".into())),
    ]));
    items.push(MenuItem::leaf("下方插入新台词", "bubble", "", Action::InsertBelow(line, format!("[{}]:新台词", sp), "下方插入台词".into())));
    items.push(MenuItem::leaf("给这行加效果", "wand", "", Action::AddFx(line)));
    items.push(MenuItem::sep());
    items.push(MenuItem::leaf("定位剧本位置", "crosshair", "", Action::Locate(line)));
    items.push(MenuItem::leaf("创建副本", "copy", "", Action::Duplicate(line)));
    items.push(MenuItem::leaf("上移", "arrow-up", "Alt+↑", Action::Move(line, -1)));
    items.push(MenuItem::leaf("下移", "arrow-down", "Alt+↓", Action::Move(line, 1)));
    items.push(MenuItem::sep());
    items.push(MenuItem::leaf("删除这行", "trash", "Del", Action::Delete(line)).danger());
    items
}

fn context_items(st: &AppState, es: &EchoUi, state: &MenuState) -> Vec<MenuItem> {
    let line = state.line;
    if line == 0 {
        return Vec::new();
    }
    let sp = default_speaker(st, state.mode);
    let bg = default_bg(st);
    let mut items: Vec<MenuItem> = Vec::new();
    items.push(MenuItem::leaf(format!("预览第 {} 行画面", line), "eye", "", Action::PreviewLine(line)));
    items.push(MenuItem::leaf("定位剧本位置", "crosshair", "", Action::Locate(line)));
    items.push(MenuItem::sep());
    items.push(MenuItem::leaf("在下方插入台词", "bubble", "", Action::InsertBelow(line, format!("[{}]:新台词", sp), "插入台词".into())));
    items.push(MenuItem::leaf("插入背景切换", "image", "", Action::InsertBelow(line, format!("<background>:{}", bg), "插入背景".into())));
    items.push(MenuItem::leaf("给这行加效果", "wand", "", Action::AddFx(line)));
    items.push(MenuItem::leaf("进入演出台编辑", "sliders-horizontal", "", Action::StageEdit(line)));
    items.push(MenuItem::sep());
    if state.mode == MODE_AVG {
        let (gs, ge) = perf_group_for(st, line);
        let wrapped = gs > 0 && line <= ge;
        let label = if wrapped { "解散演出段（保留内容）".to_string() } else { format!("第 {} 行包成演出段", line) };
        items.push(MenuItem::leaf(label, "layers", "", Action::TogglePerfGroup(line)));
        items.push(MenuItem::sep());
    }
    items.push(MenuItem::leaf("创建副本", "copy", if state.mode == MODE_AVG { "Ctrl+D" } else { "" }, Action::Duplicate(line)));
    items.push(MenuItem::leaf("上移", "arrow-up", "Alt+↑", Action::Move(line, -1)));
    items.push(MenuItem::leaf("下移", "arrow-down", "Alt+↓", Action::Move(line, 1)));
    items.push(MenuItem::sep());
    if state.mode == MODE_AVG {
        items.push(MenuItem::leaf("复制属性", "copy", "", Action::CopyProps(line)));
        items.push(MenuItem::leaf("粘贴属性", "layers", "", Action::PasteProps(line)).disabled(es.avg_clip.is_empty()));
        items.push(MenuItem::sep());
        items.push(MenuItem::leaf("快捷键清单", "help", "", Action::Shortcuts));
        items.push(MenuItem::sep());
    }
    items.push(MenuItem::leaf("删除这行", "trash", "", Action::Delete(line)).danger());
    items
}

fn gap_items(st: &AppState, _state: &MenuState) -> Vec<MenuItem> {
    let sp = default_speaker(st, MODE_AVG);
    let bg = default_bg(st);
    vec![
        MenuItem::leaf("在此处插入台词", "bubble", "", Action::GapInsert(format!("[{}]:新台词", sp), "插入台词".into())),
        MenuItem::leaf("插入背景切换", "image", "", Action::GapInsert(format!("<background>:{}", bg), "插入背景".into())),
        MenuItem::leaf("插入演出/指令…", "wand", "", Action::GapOpenInsert),
    ]
}

fn tl_clip_items(st: &AppState, state: &MenuState) -> Vec<MenuItem> {
    let line = state.line.max(1);
    let raw = st.line_text(line).to_string();
    let cm = cardmodel::build_card(line, &raw, st.stmt_of_line(line), st.segment_of_line(line));
    let mut items = vec![
        MenuItem::leaf("定位剧本位置", "crosshair", "", Action::TlLocate(line)),
        MenuItem::leaf("在播放头裁切（Ctrl+K）", "scissors", "", Action::TlSplit(line)),
    ];
    if state.clip_track > 0 {
        items.push(MenuItem::leaf("自动排轨（不指定轨道）", "arrow-up", "", Action::TlSetTrack(line, 0)));
    }
    items.push(MenuItem::leaf("换到下一条轨道", "arrow-down", "", Action::TlNextTrack(line)));
    items.push(MenuItem::sep());
    items.push(MenuItem::leaf("进入演出台编辑", "wand", "", Action::StageEdit(line)));
    items.push(MenuItem::leaf("复制这一句", "copy", "", Action::Duplicate(line)));
    items.push(MenuItem::leaf("在检查器里细调", "settings", "", Action::TlSetTrack(line, -999)));
    if cm.is_dialog {
        items.push(MenuItem::leaf("录音与人声剪辑…", "audio-lines", "", Action::TlVoice(line)));
    }
    items.push(MenuItem::sep());
    items.push(MenuItem::leaf("删除这一句", "trash", "Delete", Action::TlDelete(line)).danger());
    items
}

fn tl_marker_items(state: &MenuState) -> Vec<MenuItem> {
    vec![
        MenuItem::leaf("跳到这个标记", "crosshair", "", Action::TlJumpMarker(state.mark_frame)),
        MenuItem::leaf("删除标记", "trash", "", Action::TlRemoveMarker(state.mark_frame)).danger(),
    ]
}

fn build_items(st: &AppState, es: &EchoUi, state: &MenuState) -> Vec<MenuItem> {
    match state.kind {
        KIND_QUICK => quick_items(st, es, state),
        KIND_CONTEXT => context_items(st, es, state),
        KIND_GAP => gap_items(st, state),
        KIND_TL_CLIP => tl_clip_items(st, state),
        KIND_TL_MARKER => tl_marker_items(state),
        _ => Vec::new(),
    }
}

// ============================ 菜单绘制与交互 ============================

fn is_selectable(it: &MenuItem) -> bool {
    !it.sep && !it.disabled
}

fn first_selectable(items: &[MenuItem], from: usize, dir: i32) -> usize {
    let n = items.len();
    if n == 0 {
        return 0;
    }
    let mut idx = from as i32;
    for _ in 0..n {
        idx = (idx + dir).rem_euclid(n as i32);
        if let Some(it) = items.get(idx as usize) {
            if is_selectable(it) {
                return idx as usize;
            }
        }
    }
    from.min(n - 1)
}

fn ensure_focus(items: &[MenuItem], focus: usize) -> usize {
    if items.get(focus).map(is_selectable).unwrap_or(false) {
        focus
    } else if let Some(i) = items.iter().position(is_selectable) {
        i
    } else {
        0
    }
}

fn pane_metrics(ui: &Ui, items: &[MenuItem]) -> (f32, Vec<f32>) {
    let mut w: f32 = 160.0;
    let mut hs: Vec<f32> = Vec::with_capacity(items.len());
    for it in items {
        if it.sep {
            hs.push(SEP_H);
            continue;
        }
        let lw = widgets::text_width(ui, &it.label, 12.0);
        let kw = if it.kbd.is_empty() { 0.0 } else { widgets::text_width(ui, it.kbd, 10.5) + 10.0 };
        let aw = if it.children.is_empty() { 0.0 } else { 14.0 };
        let need = PAD * 2.0 + ICON_W + 6.0 + lw + if kw > 0.0 { 10.0 + kw } else { 0.0 } + aw + 6.0;
        if need > w {
            w = need;
        }
        hs.push(ITEM_H);
    }
    (w.ceil(), hs)
}

fn pane_height(hs: &[f32]) -> f32 {
    hs.iter().sum::<f32>() + PAD * 2.0
}

fn clamp_pos(screen: Rect, x: f32, y: f32, w: f32, h: f32) -> Pos2 {
    Pos2::new(
        x.min(screen.right() - w - 8.0).max(screen.left() + 8.0),
        y.min(screen.bottom() - h - 8.0).max(screen.top() + 8.0),
    )
}

fn item_rect(pane: Rect, hs: &[f32], idx: usize) -> Rect {
    let mut y = pane.top() + PAD;
    for (i, h) in hs.iter().enumerate() {
        if i == idx {
            return Rect::from_min_size(Pos2::new(pane.left() + PAD, y), Vec2::new((pane.width() - PAD * 2.0).max(20.0), (*h - 2.0).max(10.0)));
        }
        y += *h;
    }
    Rect::from_min_size(pane.min, Vec2::new(pane.width(), 10.0))
}

fn draw_pane(ui: &Ui, t: &Tokens, items: &[MenuItem], pane: Rect, hs: &[f32], hover_idx: Option<usize>, active_idx: Option<usize>, danger_fg: Color32, clip: Rect) {
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(pane, t.r(2) + 1.0, t.bg_raised);
    p.rect_stroke(pane.shrink(0.5), t.r(2) + 1.0, Stroke::new(1.0, t.line2));
    for (i, it) in items.iter().enumerate() {
        let r = item_rect(pane, hs, i);
        if it.sep {
            let y = r.center().y;
            p.line_segment([Pos2::new(r.left() + 6.0, y), Pos2::new(r.right() - 6.0, y)], Stroke::new(1.0, t.line1));
            continue;
        }
        let is_hover = hover_idx == Some(i);
        let is_active = active_idx == Some(i);
        if is_hover || is_active {
            let bg = if is_active { t.accent_soft } else { t.hover };
            p.rect_filled(r, t.r(1), bg);
        }
        let fg = if it.disabled {
            t.fg_disabled
        } else if it.danger {
            if is_hover || is_active { danger_fg } else { t.danger }
        } else if is_hover || is_active {
            t.accent_ink
        } else {
            t.fg1
        };
        let ir = Rect::from_center_size(Pos2::new(r.left() + 4.0 + ICON_W * 0.5, r.center().y), Vec2::splat(13.0));
        svgicon::draw(&p, ir, it.icon, fg, 1.75);
        let has_kbd = !it.kbd.is_empty();
        let has_sub = !it.children.is_empty();
        let label_r = Rect::from_min_max(
            Pos2::new(r.left() + 4.0 + ICON_W + 6.0, r.top()),
            Pos2::new(r.right() - 8.0 - (if has_sub { 14.0 } else { 0.0 }) - (if has_kbd { 58.0 } else { 0.0 }), r.bottom()),
        );
        widgets::draw_text_fit(ui, clip, label_r, &it.label, 12.0, fg, Align2::LEFT_CENTER);
        if has_kbd {
            let kw = widgets::text_width(ui, it.kbd, 10.5) + 10.0;
            let kr = Rect::from_min_size(Pos2::new(r.right() - 6.0 - kw, r.center().y - 8.5), Vec2::new(kw, 17.0));
            p.rect_filled(kr, 3.0, if is_hover || is_active { t.bg_raised } else { t.bg_sunken });
            widgets::draw_text(ui, clip, kr, it.kbd, 10.5, t.fg3, Align2::CENTER_CENTER);
        }
        if has_sub {
            let ar = Rect::from_center_size(Pos2::new(r.right() - 10.0, r.center().y), Vec2::splat(11.0));
            svgicon::draw(&p, ar, "chevron-right", fg, 1.85);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_menu(
    ctx: &egui::Context,
    st: &mut AppState,
    es: &mut EchoUi,
    t: &Tokens,
    mode: u8,
    mut pro_local: Option<&mut ProLocal>,
    mut avg_local: Option<&mut AvgLocal>,
) {
    let mut state = load_state(ctx);
    if state.open && state.mode != mode {
        close_menu_state(&mut state);
    }
    if state.preview_open && state.preview_mode != mode {
        state.preview_open = false;
    }
    if state.open || state.preview_open {
        save_state(ctx, state.clone());
    }

    // ---------- 「预览此句画面」悬浮预览 ----------
    if state.preview_open && state.preview_mode == mode {
        let screen = ctx.screen_rect();
        let w = 352.0_f32.min(screen.width() - 24.0);
        let h = 26.0 + w * 9.0 / 16.0;
        let ax = state.preview_anchor[0];
        let ay = state.preview_anchor[1];
        let pos = clamp_pos(screen, ax, ay, w, h);
        let rect = Rect::from_min_size(pos, Vec2::new(w, h));
        let now_pass = ctx.cumulative_pass_nr();
        let pointer = ctx.input(|i| i.pointer.interact_pos());
        let mut close = false;
        let frame = state.preview_frame;
        let line = state.preview_line;
        let old_pinned = st.preview_pinned;
        let prev_stage_frame = ctx.data(|d| d.get_temp::<u32>(Id::new("mw-stage-pinned-frame")));
        st.preview_pinned = true;
        ctx.data_mut(|d| d.insert_temp(Id::new("mw-stage-pinned-frame"), frame));
        egui::Area::new(Id::new("mw-line-preview-popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .interactable(true)
            .show(ctx, |ui| {
                let o = ui.max_rect().min;
                let local = Rect::from_min_size(o, Vec2::new(w, h));
                ui.allocate_rect(local, Sense::hover());
                let p = ui.painter().clone();
                p.rect_filled(local, t.r(2) + 1.0, t.bg_raised);
                p.rect_stroke(local.shrink(0.5), t.r(2) + 1.0, Stroke::new(1.0, t.line2));
                let bar = Rect::from_min_size(o, Vec2::new(w, 26.0));
                p.rect_filled(bar, t.r(2) + 1.0, t.bg_sunken);
                widgets::draw_bold(ui, local, Rect::from_min_max(o + Vec2::new(10.0, 0.0), Pos2::new(bar.right() - 34.0, bar.bottom())),
                    &format!("预览 · 第 {} 行", line), 12.0, t.fg1, Align2::LEFT_CENTER);
                let xr = Rect::from_min_size(Pos2::new(bar.right() - 28.0, bar.top() + 3.0), Vec2::splat(20.0));
                let xresp = ui.interact(xr, Id::new("mw-line-preview-close"), Sense::click());
                if xresp.hovered() { p.rect_filled(xr, 2.0, t.hover); }
                svgicon::draw(&p, Rect::from_center_size(xr.center(), Vec2::splat(11.0)), "close", t.fg2, 1.85);
                if xresp.clicked() { close = true; }
                let stage_rel = Rect::from_min_size(Pos2::new(o.x, o.y + 26.0), Vec2::new(w, h - 26.0));
                crate::stage_view::draw_stage(ui, stage_rel, st, crate::stage_view::StageOpts { grid: false, safe: false, coords: false, show_subtitle_fallback: true });
            });
        st.preview_pinned = old_pinned;
        match prev_stage_frame {
            Some(v) => ctx.data_mut(|d| d.insert_temp(Id::new("mw-stage-pinned-frame"), v)),
            None => ctx.data_mut(|d| d.remove::<u32>(Id::new("mw-stage-pinned-frame"))),
        }
        let outside = ctx.input(|i| i.pointer.any_pressed())
            && pointer.map(|pt| !rect.contains(pt)).unwrap_or(false)
            && now_pass != state.preview_opened_pass;
        if close || outside {
            state.preview_open = false;
        }
        let _ = ax;
        let _ = ay;
    }
    if state.open {
        // 先确保焦点落在可选条目
        let screen = ctx.screen_rect();
        let now = ctx.input(|i| i.time);
        let pass = ctx.cumulative_pass_nr();
        let mut pending_action: Option<Action> = None;
        let mut close = false;
        let mut new_state = state.clone();
        let prev_keys: Vec<Key> = ctx.data(|d| d.get_temp::<Vec<Key>>(prev_keys_id())).unwrap_or_default();
        let cur_keys: Vec<Key> = ctx.input(|i| i.keys_down.iter().copied().collect());
        let mods = ctx.input(|i| i.modifiers);
        let pressed = |k: Key| cur_keys.contains(&k) && !prev_keys.contains(&k);
        let pointer_pressed = ctx.input(|i| i.pointer.any_pressed());
        let pointer_pos = ctx.input(|i| i.pointer.interact_pos());
        let mut all_rects: Vec<Rect> = Vec::new();
        let danger_fg = Color32::from_rgb(0xb8, 0x2b, 0x2b);

        egui::Area::new(Id::new("mw-shared-card-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(true)
            .show(ctx, |ui| {
                let local_screen = screen;
                let items0 = build_items(st, es, &new_state);
                if items0.is_empty() {
                    close = true;
                    return;
                }
                // 顶层
                let (w0, hs0) = pane_metrics(ui, &items0);
                let h0 = pane_height(&hs0);
                let apos = clamp_pos(screen, new_state.anchor[0], new_state.anchor[1], w0, h0);
                let top = Rect::from_min_size(apos, Vec2::new(w0, h0));
                all_rects.push(top);
                new_state.focus = ensure_focus(&items0, new_state.focus);

                // 键盘（顶层 / 子级）
                if let Some(si) = new_state.sub_open {
                    let sub_items = items0.get(si).map(|it| it.children.clone()).unwrap_or_default();
                    let down_ev = (cur_keys.contains(&Key::ArrowDown) && !prev_keys.contains(&Key::ArrowDown))
                        || (pressed(Key::Tab) && !mods.shift);
                    let up_ev = (cur_keys.contains(&Key::ArrowUp) && !prev_keys.contains(&Key::ArrowUp))
                        || (cur_keys.contains(&Key::Tab) && !prev_keys.contains(&Key::Tab) && mods.shift);
                    if new_state.sub2_open.is_some() {
                        let v_items = sub_items.get(new_state.sub_focus).map(|it| it.children.clone()).unwrap_or_default();
                        if down_ev {
                            new_state.sub2_focus = first_selectable(&v_items, new_state.sub2_focus, 1);
                        } else if up_ev {
                            new_state.sub2_focus = first_selectable(&v_items, new_state.sub2_focus, -1);
                        }
                    } else if down_ev {
                        new_state.sub_focus = first_selectable(&sub_items, new_state.sub_focus, 1);
                    } else if up_ev {
                        new_state.sub_focus = first_selectable(&sub_items, new_state.sub_focus, -1);
                    }
                } else {
                    if pressed(Key::ArrowDown) || (pressed(Key::Tab) && !mods.shift) {
                        new_state.focus = first_selectable(&items0, new_state.focus, 1);
                    } else if pressed(Key::ArrowUp) || (pressed(Key::Tab) && mods.shift) {
                        new_state.focus = first_selectable(&items0, new_state.focus, -1);
                    }
                }

                // 顶层点击 / 悬停
                let mut top_hover: Option<usize> = None;
                for (i, it) in items0.iter().enumerate() {
                    if it.sep { continue; }
                    let r = item_rect(top, &hs0, i);
                    let resp = ui.interact(r, Id::new(("mw-qm-top", i, new_state.line, new_state.kind)), if it.disabled { Sense::hover() } else { Sense::click() });
                    if resp.hovered() && !it.disabled {
                        top_hover = Some(i);
                    }
                    if resp.clicked() {
                        if !it.children.is_empty() {
                            if new_state.sub_open == Some(i) {
                                new_state.sub_open = None;
                                new_state.sub2_open = None;
                            } else {
                                new_state.sub_open = Some(i);
                                new_state.sub_focus = 0;
                                new_state.sub2_open = None;
                            }
                        } else if !it.disabled {
                            pending_action = Some(it.action.clone());
                            close = true;
                        }
                    }
                }
                if let Some(hi) = top_hover {
                    if items0[hi].children.is_empty() {
                        new_state.sub_open = None;
                        new_state.sub2_open = None;
                        new_state.focus = hi;
                    } else if new_state.sub_open != Some(hi) {
                        new_state.sub_open = Some(hi);
                        new_state.sub_focus = 0;
                        new_state.sub2_open = None;
                        new_state.focus = hi;
                    }
                }

                // 绘制顶层
                draw_pane(ui, t, &items0, top, &hs0, top_hover, Some(new_state.focus), danger_fg, local_screen);

                // 子级（第二层）
                let mut sub_rect_screen: Option<(Rect, Vec<MenuItem>, Vec<f32>, Option<usize>)> = None;
                if let Some(si) = new_state.sub_open {
                    let sub_items = items0.get(si).map(|it| it.children.clone()).unwrap_or_default();
                    if !sub_items.is_empty() {
                        let (ws, hss) = pane_metrics(ui, &sub_items);
                        let hs_tot = pane_height(&hss);
                        let parent_item = item_rect(top, &hs0, si);
                        let mut sx = parent_item.right() - 2.0;
                        if sx + ws > screen.right() - 8.0 {
                            sx = (parent_item.left() - ws + 2.0).max(screen.left() + 8.0);
                        }
                        let sy = (parent_item.top() - 4.0).clamp(screen.top() + 8.0, (screen.bottom() - hs_tot - 8.0).max(screen.top() + 8.0));
                        let sub_screen = Rect::from_min_size(Pos2::new(sx, sy), Vec2::new(ws, hs_tot));
                        let sub = sub_screen;
                        all_rects.push(sub_screen);
                        new_state.sub_focus = ensure_focus(&sub_items, new_state.sub_focus);
                        let mut sub_hover: Option<usize> = None;
                        for (ci, cit) in sub_items.iter().enumerate() {
                            if cit.sep { continue; }
                            let r = item_rect(sub, &hss, ci);
                            let resp = ui.interact(r, Id::new(("mw-qm-sub", si, ci, new_state.line)), if cit.disabled { Sense::hover() } else { Sense::click() });
                            if resp.hovered() && !cit.disabled {
                                sub_hover = Some(ci);
                                new_state.sub2_open = if !cit.children.is_empty() { Some(ci) } else { None };
                            }
                            if resp.clicked() {
                                if !cit.children.is_empty() {
                                    new_state.sub2_open = Some(ci);
                                    new_state.sub2_focus = 0;
                                } else if !cit.disabled {
                                    pending_action = Some(cit.action.clone());
                                    close = true;
                                }
                            }
                        }
                        draw_pane(ui, t, &sub_items, sub, &hss, sub_hover, Some(new_state.sub_focus), danger_fg, local_screen);
                        sub_rect_screen = Some((sub_screen, sub_items, hss, sub_hover));
                    } else {
                        new_state.sub_open = None;
                    }
                }

                // 第三层（角色差分）
                if let Some((sub_screen, sub_items, hss, _)) = &sub_rect_screen {
                    if let Some(ci) = new_state.sub2_open {
                        let v_items = sub_items.get(ci).map(|it| it.children.clone()).unwrap_or_default();
                        if !v_items.is_empty() {
                            let (wv, hsv) = pane_metrics(ui, &v_items);
                            let hv = pane_height(&hsv);
                            let local_sub = *sub_screen;
                            let parent_item = item_rect(local_sub, hss, ci);
                            let mut vx = parent_item.right() - 2.0;
                            if vx + wv > screen.right() - 8.0 {
                                vx = (parent_item.left() - wv + 2.0).max(screen.left() + 8.0);
                            }
                            let vy = (parent_item.top() - 4.0).clamp(screen.top() + 8.0, (screen.bottom() - hv - 8.0).max(screen.top() + 8.0));
                            let v_screen = Rect::from_min_size(Pos2::new(vx, vy), Vec2::new(wv, hv));
                            let v_rect = v_screen;
                            all_rects.push(v_screen);
                            new_state.sub2_focus = ensure_focus(&v_items, new_state.sub2_focus);
                            let mut v_hover: Option<usize> = None;
                            for (vi, vit) in v_items.iter().enumerate() {
                                if vit.sep { continue; }
                                let r = item_rect(v_rect, &hsv, vi);
                                let resp = ui.interact(r, Id::new(("mw-qm-sub2", ci, vi, new_state.line)), if vit.disabled { Sense::hover() } else { Sense::click() });
                                if resp.hovered() && !vit.disabled {
                                    v_hover = Some(vi);
                                    new_state.sub2_focus = vi;
                                }
                                if resp.clicked() && !vit.disabled {
                                    pending_action = Some(vit.action.clone());
                                    close = true;
                                }
                            }
                            draw_pane(ui, t, &v_items, v_rect, &hsv, v_hover, Some(new_state.sub2_focus), danger_fg, local_screen);
                        } else {
                            new_state.sub2_open = None;
                        }
                    }
                }

                // 键盘激活 / 导航（放在绘制后，保证焦点与子菜单同步）
                if pressed(Key::Enter) {
                    if new_state.sub_open.is_some() && new_state.sub2_open.is_some() {
                        let v_items = new_state.sub_open.and_then(|si| items0.get(si)).and_then(|it| it.children.get(new_state.sub_focus)).map(|it| it.children.clone()).unwrap_or_default();
                        if let Some(vit) = v_items.get(ensure_focus(&v_items, new_state.sub2_focus)) {
                            if !vit.disabled {
                                pending_action = Some(vit.action.clone());
                                close = true;
                            }
                        }
                    } else if let Some(si) = new_state.sub_open {
                        let sub_items = items0.get(si).map(|it| it.children.clone()).unwrap_or_default();
                        if let Some(cit) = sub_items.get(ensure_focus(&sub_items, new_state.sub_focus)) {
                            if !cit.children.is_empty() {
                                new_state.sub2_open = Some(new_state.sub_focus);
                                new_state.sub2_focus = 0;
                            } else if !cit.disabled {
                                pending_action = Some(cit.action.clone());
                                close = true;
                            }
                        }
                    } else if let Some(it) = items0.get(ensure_focus(&items0, new_state.focus)) {
                        if !it.children.is_empty() {
                            new_state.sub_open = Some(new_state.focus);
                            new_state.sub_focus = 0;
                            new_state.sub2_open = None;
                        } else if !it.disabled {
                            pending_action = Some(it.action.clone());
                            close = true;
                        }
                    }
                }
                if pressed(Key::ArrowRight) {
                    if new_state.sub_open.is_none() {
                        if let Some(it) = items0.get(new_state.focus) {
                            if !it.children.is_empty() && !it.disabled {
                                new_state.sub_open = Some(new_state.focus);
                                new_state.sub_focus = 0;
                                new_state.sub2_open = None;
                            }
                        }
                    } else if new_state.sub2_open.is_none() {
                        let sub_items = new_state.sub_open.and_then(|si| items0.get(si)).map(|it| it.children.clone()).unwrap_or_default();
                        if let Some(cit) = sub_items.get(new_state.sub_focus) {
                            if !cit.children.is_empty() && !cit.disabled {
                                new_state.sub2_open = Some(new_state.sub_focus);
                                new_state.sub2_focus = 0;
                            }
                        }
                    }
                }
                if pressed(Key::ArrowLeft) {
                    if new_state.sub2_open.is_some() {
                        new_state.sub2_open = None;
                    } else if new_state.sub_open.is_some() {
                        new_state.sub_open = None;
                    }
                }
                if pressed(Key::Escape) && new_state.esc_pass != pass {
                    if new_state.sub2_open.is_some() {
                        new_state.sub2_open = None;
                    } else if new_state.sub_open.is_some() {
                        new_state.sub_open = None;
                    } else {
                        close = true;
                    }
                }

                // 点击外部关闭（跳过刚打开的同一帧）
                if pointer_pressed && pass != new_state.opened_pass {
                    let inside = pointer_pos.map(|pt| all_rects.iter().any(|r| r.contains(pt))).unwrap_or(false);
                    if !inside {
                        close = true;
                    }
                }
            });

        ctx.data_mut(|d| d.insert_temp(prev_keys_id(), cur_keys));
        if close {
            close_menu_state(&mut new_state);
        }
        if new_state.sub2_open.is_none() && new_state.sub_open.is_none() {
            new_state.sub_focus = 0;
            new_state.sub2_focus = 0;
        }
        if let Some(act) = pending_action {
            perform_action(ctx, st, es, &mut new_state, act, &mut pro_local, &mut avg_local);
            close_menu_state(&mut new_state);
        }
        save_state(ctx, new_state);
        let _ = (now, mods);
    }
}

// ============================ 动作执行 ============================

fn request_reveal(ctx: &egui::Context, mode: u8, line1: usize) {
    if mode == MODE_AVG {
        ctx.data_mut(|d| d.insert_temp(Id::new("mw-avg-reveal-line"), line1));
    } else {
        ctx.data_mut(|d| d.insert_temp(Id::new("mw-pro-reveal-line"), line1));
    }
}

fn sync_after_edit(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, mode: u8, line1: usize) {
    let total = st.line_count();
    let sel = if total == 0 { 0 } else { line1.saturating_sub(1).min(total - 1) };
    st.selection_line = sel;
    let doc = RglDoc::parse(&st.rgl);
    if mode == MODE_AVG {
        let mut hit = false;
        for (fi, f) in doc.fragments.iter().enumerate() {
            if line1 >= f.start && line1 <= f.end {
                es.avg_fr = Some(fi);
                if !es.avg_tabs.contains(&fi) {
                    es.avg_tabs.push(fi);
                }
                let blks = doc.fragment_blocks(f);
                if let Some(pos) = blks.iter().position(|b| b.line == line1) {
                    es.avg_blk = Some(pos);
                } else if !blks.is_empty() {
                    let pos = blks.iter().position(|b| b.line > line1).unwrap_or(blks.len() - 1);
                    es.avg_blk = Some(pos);
                }
                hit = true;
                break;
            }
        }
        if !hit {
            if let Some(b0) = doc.fragments.get(0) {
                let blks = doc.fragment_blocks(b0);
                es.avg_blk = Some(blks.len().saturating_sub(1));
            }
        }
    }
    request_reveal(ctx, mode, line1);
}

fn insert_lines_at(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, mode: u8, idx0: usize, text: &str, label: &str) -> usize {
    let mut lines: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
    if lines.len() == 1 && lines[0].is_empty() {
        lines.clear();
    }
    let at = idx0.min(lines.len());
    let rows: Vec<&str> = text.split('\n').collect();
    for (i, r) in rows.iter().enumerate() {
        lines.insert(at + i, (*r).to_string());
    }
    st.set_script(lines.join("\n"), label, true);
    st.compile_now();
    let new_line1 = at + 1;
    sync_after_edit(ctx, st, es, mode, new_line1);
    new_line1
}

fn replace_line_checked(st: &mut AppState, line1: usize, new_raw: &str, label: &str) -> bool {
    if line1 == 0 {
        return false;
    }
    let mut lines: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
    if line1 > lines.len() || lines[line1 - 1] == new_raw {
        return false;
    }
    lines[line1 - 1] = new_raw.to_string();
    st.set_script(lines.join("\n"), label, true);
    st.compile_now();
    true
}

fn duplicate_line_at(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, mode: u8, line1: usize) {
    let raw = st.line_text(line1).to_string();
    if raw.is_empty() && line1 > st.line_count() {
        return;
    }
    let nl = insert_lines_at(ctx, st, es, mode, line1, &raw, "创建副本");
    let _ = nl;
    st.toast(ToastLevel::Success, &format!("已创建副本（第 {} 行）", line1 + 1));
}

fn move_line_swap(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, mode: u8, line1: usize, dir: i32) -> bool {
    let mut lines: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
    let from = line1 as i64 - 1;
    let to = from + dir as i64;
    if from < 0 || from >= lines.len() as i64 || to < 0 || to >= lines.len() as i64 {
        st.toast(ToastLevel::Info, "已经到顶 / 到底了");
        return false;
    }
    lines.swap(from as usize, to as usize);
    st.set_script(lines.join("\n"), if mode == MODE_AVG { "移动卡片" } else { "移动剧本行" }, true);
    st.compile_now();
    let new_line = to as usize + 1;
    sync_after_edit(ctx, st, es, mode, new_line);
    true
}

fn delete_line_at(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, mode: u8, line1: usize) {
    let mut lines: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
    if line1 == 0 || line1 > lines.len() {
        return;
    }
    lines.remove(line1 - 1);
    if lines.is_empty() {
        lines.push(String::new());
    }
    st.set_script(lines.join("\n"), "删除卡片", true);
    st.compile_now();
    let next_line = line1.min(st.line_count().max(1));
    sync_after_edit(ctx, st, es, mode, next_line);
    st.toast(ToastLevel::Success, &format!("已删除第 {} 行（Ctrl+Z 可撤销）", line1));
}

/// 查找 `line` 所在的 `<perf>:start … <perf>:end` 演出段（返回 (start_line, end_line)，1-based；未找到为 (0,0)）。
fn perf_group_for(st: &AppState, line: usize) -> (usize, usize) {
    let lines: Vec<&str> = st.rgl.split('\n').collect();
    if line == 0 || line > lines.len() {
        return (0, 0);
    }
    let mut start = 0usize;
    for i in (0..line.min(lines.len())).rev() {
        let t = lines[i].trim();
        if t.starts_with("<perf>:end") {
            break;
        }
        if t.starts_with("<perf>:start") {
            start = i + 1;
            break;
        }
    }
    if start == 0 {
        return (0, 0);
    }
    let mut end = 0usize;
    for i in line..lines.len() {
        if lines[i].trim().starts_with("<perf>:end") {
            end = i + 1;
            break;
        }
    }
    if end == 0 {
        (0, 0)
    } else {
        (start, end)
    }
}

fn toggle_perf_group(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, mode: u8, line1: usize) {
    let (start, end) = perf_group_for(st, line1);
    let mut lines: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
    if start > 0 && end > 0 && end <= lines.len() {
        // 先删后面的 end，再删前面的 start
        lines.remove(end - 1);
        lines.remove(start - 1);
        st.set_script(lines.join("\n"), "解散演出段", true);
        st.compile_now();
        sync_after_edit(ctx, st, es, mode, line1.saturating_sub(2).max(1));
        st.toast(ToastLevel::Success, "已解散演出段（保留内容，Ctrl+Z 可撤销）");
    } else {
        let mut next = format!("<perf>:start,name=演出{}", line1);
        let mut after = "<perf>:end".to_string();
        if line1 >= 1 && line1 <= lines.len() {
            next = format!("<perf>:start,name=演出{}", lines[line1 - 1].trim().chars().take(8).collect::<String>());
        }
        let idx0 = line1.saturating_sub(1).min(lines.len());
        lines.insert(idx0, next);
        let end_idx = (idx0 + 2).min(lines.len());
        lines.insert(end_idx, std::mem::take(&mut after));
        st.set_script(lines.join("\n"), "包成演出段", true);
        st.compile_now();
        sync_after_edit(ctx, st, es, mode, line1 + 1);
        st.toast(ToastLevel::Success, &format!("已把第 {} 行包成演出段（Ctrl+Z 可撤销）", line1));
    }
}

fn open_fx_console_at(ctx: &egui::Context, st: &mut AppState, line: usize) {
    st.selection_line = line.saturating_sub(1).min(st.line_count().saturating_sub(1));
    let mut fx: crate::fx_console::FxConsoleState = ctx
        .data(|d| d.get_temp::<crate::fx_console::FxConsoleState>(Id::new("mw-fx-console-state")))
        .unwrap_or_default();
    fx.open();
    fx.refresh_visible();
    ctx.data_mut(|d| d.insert_temp(Id::new("mw-fx-console-state"), fx));
    ctx.request_repaint();
}

fn open_preview(ctx: &egui::Context, st: &AppState, mode: u8, line: usize, state: &mut MenuState) {
    let line = line.max(1).min(st.line_count().max(1));
    let frame = st
        .stmt_of_line(line)
        .map(|s| s.start)
        .or_else(|| st.segment_of_line(line).map(|s| s.start_frame))
        .unwrap_or(st.playhead_frame);
    let (ax, ay) = if state.card_rect[2] > state.card_rect[0] {
        (state.card_rect[0] + 14.0, state.card_rect[3] + 6.0)
    } else {
        (state.anchor[0] + 12.0, state.anchor[1] + 8.0)
    };
    state.preview_open = true;
    state.preview_mode = mode;
    state.preview_line = line;
    state.preview_frame = frame;
    state.preview_anchor = [ax, ay];
    state.preview_opened_pass = ctx.cumulative_pass_nr();
    ctx.request_repaint();
}

fn locate_line_action(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, mode: u8, line: usize, avg_local: &mut Option<&mut AvgLocal>) {
    let line = line.max(1).min(st.line_count().max(1));
    st.selection_line = line.saturating_sub(1);
    if let Some(s) = st.stmt_of_line(line) {
        st.playhead_frame = s.start;
    }
    let doc = RglDoc::parse(&st.rgl);
    if mode == MODE_AVG {
        for (fi, f) in doc.fragments.iter().enumerate() {
            if line >= f.start && line <= f.end {
                es.avg_fr = Some(fi);
                if !es.avg_tabs.contains(&fi) {
                    es.avg_tabs.push(fi);
                }
                let blks = doc.fragment_blocks(f);
                if let Some(pos) = blks.iter().position(|b| b.line == line) {
                    es.avg_blk = Some(pos);
                }
                break;
            }
        }
        es.avg_viewseg = 1; // 对应 Web locateSource：切到源码视图并高亮整句
        if let Some(al) = avg_local.as_deref_mut() {
            al.locate_line = line;
        }
        ctx.data_mut(|d| d.insert_temp(Id::new("mw-avg-reveal-line"), line));
        st.toast(ToastLevel::Info, &format!("已定位到第 {} 行源码", line));
    } else {
        es.code_mode = false;
        ctx.data_mut(|d| d.insert_temp(Id::new("mw-pro-reveal-line"), line));
        st.toast(ToastLevel::Info, &format!("已定位到第 {} 行剧本", line));
    }
    ctx.request_repaint();
}

fn stage_edit_action(st: &mut AppState, es: &mut EchoUi, line: usize) {
    let line = line.max(1).min(st.line_count().max(1));
    st.selection_line = line.saturating_sub(1);
    st.switch_mode(Mode::Composer);
    es.composer_tab = 3;
    st.selection_line = line.saturating_sub(1);
    if let Some(s) = st.stmt_of_line(line) {
        st.playhead_frame = s.start;
    }
    st.toast(ToastLevel::Info, &format!("已进入演出台编辑（第 {} 行）", line));
}

fn perform_action(
    ctx: &egui::Context,
    st: &mut AppState,
    es: &mut EchoUi,
    state: &mut MenuState,
    act: Action,
    pro_local: &mut Option<&mut ProLocal>,
    avg_local: &mut Option<&mut AvgLocal>,
) {
    let mode = state.mode;
    match act {
        Action::None => {}
        Action::EditText(line) => {
            let raw = st.line_text(line).to_string();
            let cm = cardmodel::build_card(line, &raw, st.stmt_of_line(line), st.segment_of_line(line));
            st.selection_line = line.saturating_sub(1);
            if cm.is_dialog {
                start_inline_edit(ctx, st, mode, line);
            } else {
                // 非台词卡：定位到检查器/源码，不强行改正文
                st.toast(ToastLevel::Info, "该卡片不是台词行：已选中，可在检查器中查看指令");
                request_reveal(ctx, mode, line);
            }
        }
        Action::ReplaceSpeaker(line, name, sub) => {
            let raw = st.line_text(line).to_string();
            if let Some(next) = replace_speaker_in_raw(&raw, &name, &sub) {
                if next != raw && replace_line_checked(st, line, &next, &format!("换立绘为「{}」", name)) {
                    st.selection_line = line.saturating_sub(1);
                    sync_after_edit(ctx, st, es, mode, line);
                    st.toast(ToastLevel::Success, &format!("已换角色立绘：{}", name));
                }
            }
        }
        Action::VoiceStudio(line) => {
            // 语音工作室面板在专业时间轴模块内绘制：AVG 里点它时切到专业模式并选中该句，面板即可见
            if mode == MODE_AVG {
                st.switch_mode(Mode::Pro);
                st.selection_line = line.saturating_sub(1);
                if let Some(s) = st.stmt_of_line(line) {
                    st.playhead_frame = s.start;
                }
                st.toast(ToastLevel::Info, &format!("已切到专业模式并打开语音工作室（第 {} 行）", line));
            } else {
                st.selection_line = line.saturating_sub(1);
            }
            crate::pro::pro_timeline::pro_tl_extra::open_voice_panel_ctx(ctx, Some(line));
        }
        Action::PreviewLine(line) => {
            open_preview(ctx, st, mode, line, state);
        }
        Action::InsertAbove(line, text, label) => {
            let idx0 = line.saturating_sub(1);
            let nl = insert_lines_at(ctx, st, es, mode, idx0, &text, &label);
            st.toast(ToastLevel::Success, &format!("{}（第 {} 行）", label, nl));
        }
        Action::InsertBelow(line, text, label) => {
            let nl = insert_lines_at(ctx, st, es, mode, line, &text, &label);
            st.toast(ToastLevel::Success, &format!("{}（第 {} 行）", label, nl));
        }
        Action::AddFx(line) => {
            open_fx_console_at(ctx, st, line);
        }
        Action::Locate(line) => {
            locate_line_action(ctx, st, es, mode, line, avg_local);
        }
        Action::Duplicate(line) => {
            duplicate_line_at(ctx, st, es, mode, line);
        }
        Action::Move(line, dir) => {
            move_line_swap(ctx, st, es, mode, line, dir);
        }
        Action::Delete(line) => {
            delete_line_at(ctx, st, es, mode, line);
        }
        Action::StageEdit(line) => {
            stage_edit_action(st, es, line);
        }
        Action::CopyProps(line) => {
            let raw = st.line_text(line).to_string();
            es.avg_clip = raw;
            st.toast(ToastLevel::Success, &format!("已复制第 {} 行属性", line));
        }
        Action::PasteProps(line) => {
            let clip = es.avg_clip.clone();
            if clip.is_empty() {
                st.toast(ToastLevel::Warn, "剪贴板为空：先复制一个块的属性");
            } else if replace_line_checked(st, line, &clip, "粘贴属性") {
                st.selection_line = line.saturating_sub(1);
                sync_after_edit(ctx, st, es, mode, line);
                st.toast(ToastLevel::Success, &format!("已粘贴属性到第 {} 行", line));
            } else {
                st.toast(ToastLevel::Info, "当前行与剪贴板内容相同");
            }
        }
        Action::Shortcuts => {
            st.modal = Some(mw_ui_core::state::Modal::Shortcuts);
        }
        Action::TogglePerfGroup(line) => {
            toggle_perf_group(ctx, st, es, mode, line);
        }
        Action::GapInsert(text, label) => {
            let after = state.line;
            let nl = insert_lines_at(ctx, st, es, MODE_AVG, after, &text, &label);
            st.toast(ToastLevel::Success, &format!("{}（第 {} 行）", label, nl));
        }
        Action::GapOpenInsert => {
            let anchor = state.line;
            if let Some(al) = avg_local.as_deref_mut() {
                al.insert_open = true;
                al.more_open = false;
                al.card_menu = None;
                al.menu_anchor = Some(anchor);
            } else {
                ctx.data_mut(|d| d.insert_temp(Id::new("mw-avg-open-insert-at"), anchor));
            }
        }
        Action::TlLocate(line) => {
            let line = line.max(1).min(st.line_count().max(1));
            st.selection_line = line.saturating_sub(1);
            st.playhead_frame = st.stmt_of_line(line).map(|s| s.start).unwrap_or(st.playhead_frame);
            es.code_mode = false;
            ctx.data_mut(|d| d.insert_temp(Id::new("mw-pro-reveal-line"), line));
            ctx.request_repaint();
        }
        Action::TlSplit(line) => {
            st.selection_line = line.saturating_sub(1);
            if let Some(pl) = pro_local.as_deref_mut() {
                if let Some(nl) = crate::pro::pro_timeline::pro_tl_extra::split_at_playhead(st) {
                    pl.sel_clip_line = nl;
                }
            } else {
                let _ = crate::pro::pro_timeline::pro_tl_extra::split_at_playhead(st);
            }
        }
        Action::TlSetTrack(line, track) => {
            if track == -999 {
                // 「在检查器里细调」：切左组到属性页
                st.selection_line = line.saturating_sub(1);
                if let Some(pl) = pro_local.as_deref_mut() {
                    pl.sel_clip_line = line;
                    pl.left_group_tab = 1;
                }
                es.inspector_open = true;
                ctx.data_mut(|d| d.insert_temp(Id::new("mw-pro-reveal-line"), line));
                ctx.request_repaint();
            } else {
                let nl = crate::pro::pro_timeline::pro_tl_extra::commit_track_move(st, line, track);
                if let Some(pl) = pro_local.as_deref_mut() {
                    pl.sel_clip_line = nl;
                }
            }
        }
        Action::TlNextTrack(line) => {
            let cur = state.clip_track.max(0);
            let nl = crate::pro::pro_timeline::pro_tl_extra::commit_track_move(st, line, cur + 1);
            if let Some(pl) = pro_local.as_deref_mut() {
                pl.sel_clip_line = nl;
            }
        }
        Action::TlDelete(line) => {
            delete_line_at(ctx, st, es, MODE_PRO, line);
            if let Some(pl) = pro_local.as_deref_mut() {
                pl.sel_clip_line = 0;
            }
        }
        Action::TlVoice(line) => {
            st.selection_line = line.saturating_sub(1);
            crate::pro::pro_timeline::pro_tl_extra::open_voice_panel_ctx(ctx, Some(line));
        }
        Action::TlJumpMarker(frame) => {
            st.playhead_frame = frame.min(st.duration_frames());
            ctx.request_repaint();
        }
        Action::TlRemoveMarker(frame) => {
            if let Some(pl) = pro_local.as_deref_mut() {
                pl.marks.retain(|m| *m != frame);
                st.toast(ToastLevel::Info, &format!("已删除第 {} 帧标记", frame));
            } else {
                ctx.data_mut(|d| d.insert_temp(Id::new("mw-pro-remove-mark"), frame));
            }
        }
    }
}

// ============================ 键盘快捷动作入口（AVG Delete / Ctrl+D / Alt+↑↓） ============================
pub fn shortcut_delete(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, mode: u8, line: usize) {
    let mut dummy = MenuState { mode, ..Default::default() };
    let mut none_pro: Option<&mut ProLocal> = None;
    let mut none_avg: Option<&mut AvgLocal> = None;
    perform_action(ctx, st, es, &mut dummy, Action::Delete(line), &mut none_pro, &mut none_avg);
}

pub fn shortcut_duplicate(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, mode: u8, line: usize) {
    let mut dummy = MenuState { mode, ..Default::default() };
    let mut none_pro: Option<&mut ProLocal> = None;
    let mut none_avg: Option<&mut AvgLocal> = None;
    perform_action(ctx, st, es, &mut dummy, Action::Duplicate(line), &mut none_pro, &mut none_avg);
}

pub fn shortcut_move(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, mode: u8, line: usize, dir: i32) {
    let mut dummy = MenuState { mode, ..Default::default() };
    let mut none_pro: Option<&mut ProLocal> = None;
    let mut none_avg: Option<&mut AvgLocal> = None;
    perform_action(ctx, st, es, &mut dummy, Action::Move(line, dir), &mut none_pro, &mut none_avg);
}

// ============================ 常用按钮动作的纯函数测试 ============================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_speaker_keeps_rest_and_alpha() {
        let raw = "[小白(90),小黑]:你好{音效;5}";
        let next = replace_speaker_in_raw(raw, "老管家", "生气").unwrap();
        assert_eq!(next, "[老管家.生气(90),小黑]:你好{音效;5}");
        let next2 = replace_speaker_in_raw(raw, "小白", "default").unwrap();
        assert_eq!(next2, "[小白(90),小黑]:你好{音效;5}");
        assert!(replace_speaker_in_raw("<background>:bg_hall", "小白", "default").is_none());
    }

    #[test]
    fn dialog_prefix_detects_method_and_text() {
        let raw = "[小白]<say>:你好";
        // 返回 UTF-8 字节下标（`[小白]` 8 + `<say>` 5 + `:` 1 = 14），供字符串切片直接使用
        assert_eq!(dialog_prefix_end(raw), Some(14));
        assert_eq!(replace_speaker_in_raw(raw, "小黑", "开心").unwrap(), "[小黑.开心]<say>:你好");
    }

    #[test]
    fn first_selectable_skips_sep_and_disabled() {
        let items = vec![
            MenuItem::sep(),
            MenuItem::leaf("a", "plus", "", Action::None).disabled(true),
            MenuItem::leaf("b", "plus", "", Action::None),
            MenuItem::sep(),
            MenuItem::leaf("c", "plus", "", Action::None),
        ];
        assert_eq!(first_selectable(&items, 0, 1), 2);
        assert_eq!(first_selectable(&items, 2, 1), 4);
        assert_eq!(first_selectable(&items, 4, 1), 2);
        assert_eq!(first_selectable(&items, 2, -1), 4);
    }
}
