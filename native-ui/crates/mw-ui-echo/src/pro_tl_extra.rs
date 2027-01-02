//! 专业时间轴扩展：自由编排换轨、模板库、多人互动、语音工作室与播放头切开。
//! 由 `pro_timeline.rs` 顶部 `#[path = "pro_tl_extra.rs"] mod pro_tl_extra;` 引入。

use super::{sub, Pal};
use crate::widgets;
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::cardmodel::{self, Parsed};
use mw_ui_core::state::{AppState, ToastLevel, VoiceState};
use mw_ui_core::tokens::Tokens;
use serde_json::{json, Value};

pub const KEY_TL_EXTRA: &str = "pro_tl_extra_local";
const KEY_TPL_OPEN: &str = "mw-tl-tpl-open";
const KEY_MULTI_OPEN: &str = "mw-tl-multi-open";
const KEY_VOICE_OPEN: &str = "mw-tl-voice-open";
const KEY_SEQ_OPEN: &str = "mw-tl-seq-open";
const KEY_QJ_OPEN: &str = "mw-tl-qj-open";

#[derive(Clone, Debug, Default)]
pub struct ExtraLocal {
    pub muted_tracks: Vec<i32>,
    pub tpl_cat: usize,
    pub multi_mode: u8, // 0=双人 turn, 1=三人 turn3, 2=主角 host
    pub multi_major_left: bool,
    pub multi_weaken: u8, // 0=dim 1=blur 2=opacity 3=none
    pub multi_host: String,
    pub multi_write_lines: bool,
    pub voice_status_text: String,
    pub voice_busy: bool,
}

pub fn load_extra(ui: &Ui) -> ExtraLocal {
    widgets::load_state(ui, KEY_TL_EXTRA, ExtraLocal::default)
}
pub fn save_extra(ui: &Ui, loc: ExtraLocal) {
    widgets::save_state(ui, KEY_TL_EXTRA, loc);
}

/// 在句尾安全追加配音声音标记（不重复追加同一个 tag），返回新行。
pub fn append_voice_tag(raw: &str, tag: &str) -> String {
    let t = raw.trim_end();
    let tag_trim = tag.trim();
    if tag_trim.is_empty() || t.contains(tag_trim) {
        return t.to_string();
    }
    format!("{t}{tag_trim}")
}

/// 手动占位配音标记：{文件名;*2.5}（内核 audio.rs 的 asterisk 分支会产生 voice=true 的 cue）。
pub fn manual_voice_tag(line_no: usize, secs: f32) -> String {
    format!("{{配音_第{}句;*{:.2}}}", line_no.max(1), secs.max(0.5))
}

/// 从多人互动参与角色里选前 N 个说话人（去掉 `.差分` 后缀用于方括号默认写法之外的纯名）。
/// 生成一段真实可编译的多人互动 RGL 行（语法对齐 Web show-hub.js 与 system-panels.js）。
pub fn build_interactive_lines(
    mode: u8,
    major_left: bool,
    weaken: u8,
    host: &str,
    speakers: &[String],
    write_dialogues: bool,
) -> Vec<String> {
    let kind = match mode {
        1 => "turn3",
        2 => "host",
        _ => "turn",
    };
    let seat_n = if mode == 1 { 3 } else { 2 };
    let major = if major_left { "left" } else { "right" };
    let weak = match weaken {
        1 => "blur",
        2 => "opacity",
        3 => "none",
        _ => "dim",
    };
    let mut settings = format!("major={major},layout={},weaken={weak},rate=65,dur=15", if mode == 1 { "arc" } else { "linear" });
    if mode == 2 {
        let h = if host.trim().is_empty() { speakers.first().map(String::as_str).unwrap_or("主角") } else { host.trim() };
        let clean: String = h.chars().filter(|ch| !matches!(ch, ',' | '，' | '[' | ']' | '\n' | '\r' | '=')).collect();
        if !clean.is_empty() {
            settings.push_str(&format!(",host={clean}"));
        }
    }
    let mut out = vec!["<interactive:settings>:double".to_string(), format!("<interactive:{kind}:settings>:{settings}")];
    if write_dialogues {
        let pool = if speakers.is_empty() { vec!["主角".to_string(), "配角".to_string()] } else { speakers.to_vec() };
        for i in 0..seat_n.min(pool.len()) {
            let me = &pool[i % pool.len()];
            let mut names = vec![me.clone()];
            for other in pool.iter() {
                if other != me && names.len() < seat_n {
                    names.push(other.clone());
                }
            }
            out.push(format!("[{}]:（互动台词 {}）", names.join(","), i + 1));
        }
    }
    out.push(format!("<interactive:{kind}>:off"));
    out
}

/// 纯函数：把一行对白 RGL 按字符比例 `offset_ratio`（0..1）拆成 `(前半行, 后半行)`。
/// 保留前缀 `[说话人.差分]:` 与方法标签 `<...>`；句尾音效/富文本修饰符完整留在后半句末尾，不会被切断 `{}` 或 `<>`。
pub fn split_dialogue_line(raw: &str, offset_ratio: f32) -> Option<(String, String)> {
    let t = raw.trim_end_matches('\r');
    let trimmed = t.trim_start();
    if !trimmed.starts_with('[') {
        return None;
    }
    let close_b = t.find(']')?;
    let mut body_start = close_b + 1;
    let after_bracket = &t[body_start..];
    if after_bracket.starts_with('<') {
        body_start += after_bracket.find('>')? + 1;
    }
    if !t[body_start..].starts_with(':') {
        return None;
    }
    body_start += 1;
    let prefix = &t[..body_start];
    let body = &t[body_start..];
    if body.trim().is_empty() {
        return None;
    }
    // 只在顶层安全位置（不在 {} 音效或 <> 标签内部）按字符切分。
    let mut safe_byte_idx: Vec<usize> = Vec::new();
    let mut depth_sound = 0usize;
    let mut depth_tag = 0usize;
    for (i, ch) in body.char_indices() {
        if ch == '{' { depth_sound += 1; }
        if ch == '}' { depth_sound = depth_sound.saturating_sub(1); }
        if ch == '<' { depth_tag += 1; }
        if ch == '>' { depth_tag = depth_tag.saturating_sub(1); }
        if depth_sound == 0 && depth_tag == 0 {
            safe_byte_idx.push(i);
        }
    }
    let char_total = body.chars().count().max(1);
    let target_char = ((offset_ratio.clamp(0.08, 0.92) * char_total as f32).round() as usize).clamp(1, char_total.saturating_sub(1));
    let cut_at = safe_byte_idx
        .into_iter()
        .min_by_key(|&i| (body[..i].chars().count() as i64 - target_char as i64).abs())
        .unwrap_or(0);
    if cut_at == 0 || cut_at >= body.len() {
        return None;
    }
    let left_txt = body[..cut_at].trim_end();
    let right_txt = body[cut_at..].trim_start();
    if left_txt.is_empty() || right_txt.is_empty() {
        return None;
    }
    Some((format!("{prefix}{left_txt}"), format!("{prefix}{right_txt}")))
}

/// 把 RGL 第 `line` 行（1-based）替换为 `left`，并在其后插入 `right`；保持结尾换行风格。
pub fn replace_and_insert_line(rgl: &str, line: usize, left: &str, right: &str) -> Option<String> {
    if line == 0 {
        return None;
    }
    let mut rows: Vec<String> = rgl.split('\n').map(str::to_string).collect();
    if line > rows.len() {
        return None;
    }
    rows[line - 1] = left.to_string();
    rows.insert(line, right.to_string());
    Some(rows.join("\n"))
}

/// 修改 `<at>` 指令里的 `track=` 参数；`track=None` 表示移除轨道指定（恢复自动分轨）。
/// 若指令除 track 外没有其他参数且 track=None，返回空字符串表示可删除该 `<at>` 行。
pub fn set_at_track_directive(raw: &str, track: Option<i32>) -> String {
    let body = raw.trim().strip_prefix("<at>:").unwrap_or("").to_string();
    let mut parts: Vec<String> = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for ch in body.chars() {
        match ch {
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(cur.trim().to_string());
                cur.clear();
                continue;
            }
            _ => {}
        }
        cur.push(ch);
    }
    if !cur.trim().is_empty() {
        parts.push(cur.trim().to_string());
    }
    parts.retain(|p| !p.starts_with("track="));
    if let Some(t) = track {
        parts.push(format!("track={}", t.max(0)));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("<at>:{}", parts.join(","))
    }
}

/// 纯逻辑：给定 RGL 文本与目标句行号（1-based），计算换轨后的新 RGL 与新目标行号（1-based）。
/// 若紧邻上方（跳过空行/注释）已有 `<at>` 行则就地改它的 `track=`，否则插入新 `<at>` 行。
pub fn move_line_to_track(rgl: &str, line_1based: usize, new_track: i32) -> Option<(String, usize)> {
    if line_1based == 0 || new_track < 0 {
        return None;
    }
    let mut rows: Vec<String> = rgl.split('\n').map(str::to_string).collect();
    if line_1based > rows.len() {
        return None;
    }
    let mut idx = line_1based - 1; // target 0-based index
    while idx > 0 {
        let prev = rows[idx - 1].trim();
        if prev.is_empty() || prev.starts_with('#') {
            idx -= 1;
            continue;
        }
        break;
    }
    let prev_idx = idx - 1;
    let mut new_target_line = line_1based;
    if prev_idx < rows.len() && rows[prev_idx].trim_start().starts_with("<at>:") {
        let updated = set_at_track_directive(&rows[prev_idx], Some(new_track));
        if updated.is_empty() {
            rows.remove(prev_idx);
            new_target_line -= 1;
        } else {
            rows[prev_idx] = updated;
        }
    } else {
        let directive = set_at_track_directive("<at>:", Some(new_track));
        rows.insert(line_1based - 1, directive);
        new_target_line += 1;
    }
    Some((rows.join("\n"), new_target_line))
}

/// 在插入行后把 `overrides.lines` 中大于 `after_line` 的行号键整体后移一位，避免插行后旧覆盖错位。
pub fn shift_line_overrides_after(ov: &mut Value, after_line: usize) {
    let Some(obj) = ov.get_mut("lines").and_then(|l| l.as_object_mut()) else { return };
    let mut keys_to_move: Vec<usize> = obj.keys().filter_map(|k| k.parse::<usize>().ok().filter(|&n| n > after_line)).collect();
    keys_to_move.sort_unstable_by(|a, b| b.cmp(a));
    let mut moved: Vec<(String, Value)> = Vec::new();
    for k in keys_to_move {
        let key = k.to_string();
        if let Some(val) = obj.remove(&key) {
            moved.push(((k + 1).to_string(), val));
        }
    }
    for (k, v) in moved {
        obj.insert(k, v);
    }
}

/// 在 `after_1based` 行下方插入多行 RGL（`after_1based == 0` 插到最前）并立即编译。
pub fn insert_lines_below(st: &mut AppState, after_1based: usize, lines: &[String], label: &str) -> bool {
    if lines.is_empty() || st.doc_raw.is_none() {
        if st.doc_raw.is_none() { st.toast(ToastLevel::Warn, "请先打开工程再写入剧本"); }
        return false;
    }
    let mut rows: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
    let pos = after_1based.min(rows.len());
    for (i, l) in lines.iter().enumerate() {
        rows.insert(pos + i, l.clone());
    }
    let before_rgl = st.rgl.clone();
    let before_ov = st.doc_raw.as_ref().and_then(|d| d.get("overrides").cloned());
    st.history.record_with_overrides(&before_rgl, before_ov, label);
    let new_rgl = rows.join("\n");
    st.rgl = new_rgl.clone();
    if let Some(doc) = st.doc_raw.as_mut() {
        doc["rgl"] = Value::String(new_rgl);
        if let Some(ov) = doc.get_mut("overrides").filter(|o| o.is_object()) {
            shift_line_overrides_after(ov, after_1based);
        }
    }
    st.mark_dirty();
    st.compile_now();
    true
}

fn draw_modal_shell(ui: &mut Ui, t: &Tokens, id: &str, title: &str, w: f32, h: f32, draw_fn: impl FnOnce(&mut Ui, Rect)) {
    let ctx = ui.ctx().clone();
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close_panel(&ctx, id);
        return;
    }
    let screen = ctx.screen_rect();
    let w = w.min(screen.width() - 40.0).max(300.0);
    let h = h.min(screen.height() - 40.0).max(220.0);
    let pos = Pos2::new(screen.center().x - w * 0.5, screen.center().y - h * 0.5);
    egui::Area::new(egui::Id::new((id, "pro-tl-extra-win")))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .interactable(true)
        .show(&ctx, |ui| {
            let o = ui.max_rect().min;
            let win = Rect::from_min_size(o, Vec2::new(w, h));
            ui.painter().rect_filled(win, 3.0, t.bg_raised);
            ui.painter().rect_stroke(win.shrink(0.5), 3.0, Stroke::new(1.0, t.line1));
            let bar = Rect::from_min_size(o, Vec2::new(w, 38.0));
            ui.painter().rect_filled(bar, 3.0, t.bg_sunken);
            widgets::draw_bold(ui, win, Rect::from_min_max(o + Vec2::new(14.0, 0.0), Pos2::new(bar.right() - 40.0, bar.bottom())), title, 13.5, t.fg1, Align2::LEFT_CENTER);
            let cb = Rect::from_min_size(o + Vec2::new(w - 32.0, 8.0), Vec2::splat(22.0));
            if widgets::button(ui, format!("{id}-close"), cb, "×", crate::widgets::BtnStyle::Ghost, t, true).clicked() {
                close_panel(&ctx, id);
            }
            draw_fn(ui, Rect::from_min_max(Pos2::new(o.x + 14.0, bar.bottom() + 10.0), Pos2::new(win.right() - 14.0, win.bottom() - 12.0)));
        });
}

fn open_panel(ctx: &egui::Context, key: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(key), true));
}
fn close_panel(ctx: &egui::Context, key: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(key), false));
}
pub fn close_any_open(ctx: &egui::Context) -> bool {
    // 卡片快捷菜单 / 右键菜单 / 悬浮预览（Pro 与 AVG 共用）优先级最高
    if crate::pro::pro_quick::handle_escape(ctx) {
        return true;
    }
    if crate::pro::pro_stage::close_sub_screen(ctx) {
        return true;
    }
    for key in [KEY_TPL_OPEN, KEY_MULTI_OPEN, KEY_VOICE_OPEN, KEY_SEQ_OPEN, KEY_QJ_OPEN] {
        if is_panel_open(ctx, key) {
            close_panel(ctx, key);
            return true;
        }
    }
    false
}

fn is_panel_open(ctx: &egui::Context, key: &str) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::new(key))).unwrap_or(false)
}

pub fn open_template_panel(ui: &Ui) { open_panel(ui.ctx(), KEY_TPL_OPEN); }
pub fn open_multi_panel(ui: &Ui) { open_panel(ui.ctx(), KEY_MULTI_OPEN); }
pub fn open_voice_panel(ui: &Ui) {
    open_panel(ui.ctx(), KEY_VOICE_OPEN);
}
pub fn open_voice_panel_ctx(ctx: &egui::Context, line: Option<usize>) {
    if let Some(l) = line {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-voice-open-line"), l));
    }
    open_panel(ctx, KEY_VOICE_OPEN);
    ctx.request_repaint();
}
pub fn open_sequence_panel(ui: &Ui) { open_panel(ui.ctx(), KEY_SEQ_OPEN); }
pub fn open_sequence_panel_ctx(ctx: &egui::Context) { open_panel(ctx, KEY_SEQ_OPEN); ctx.request_repaint(); }
pub fn open_qj_panel(ui: &Ui) { open_panel(ui.ctx(), KEY_QJ_OPEN); }

/// 在 pro_timeline 的 draw_timeline 末尾调用（层级置顶，不受轨道区域裁剪影响）。
pub fn draw_panels(ui: &mut Ui, st: &mut AppState, t: &Tokens, _es: &mut crate::uistate::EchoUi, pal: &Pal, local: &mut super::ProLocal) {
    let ctx = ui.ctx().clone();
    let _ = ctx;
    let _ = pal;
    if is_panel_open(&ctx, KEY_TPL_OPEN) { draw_template_modal(ui, st, t, pal, local); }
    if is_panel_open(&ctx, KEY_MULTI_OPEN) { draw_multi_modal(ui, st, t, pal, local); }
    if is_panel_open(&ctx, KEY_VOICE_OPEN) { draw_voice_modal(ui, st, t, pal, local); }
    if is_panel_open(&ctx, KEY_SEQ_OPEN) { draw_sequence_modal(ui, st, t, pal, local); }
    if is_panel_open(&ctx, KEY_QJ_OPEN) { draw_qj_modal(ui, st, t, pal, local); }
}

/// 把 `overrides.lines` 中 `start_from_line`（含）之后、已设置 editStart 的行顺延 `delta_frames` 帧。
pub fn push_overrides_after_shift(ov: &mut Value, start_from_line: usize, delta_frames: i64) {
    let Some(obj) = ov.get_mut("lines").and_then(|l| l.as_object_mut()) else { return };
    let keys: Vec<String> = obj.keys().cloned().collect();
    for k in keys {
        if let Ok(n) = k.parse::<usize>() {
            if n >= start_from_line {
                if let Some(es) = obj.get(&k).and_then(|e| e.get("editStart")).and_then(|v| v.as_i64()) {
                    let next = (es + delta_frames).max(0) as u64;
                    obj[&k]["editStart"] = json!(next);
                }
            }
        }
    }
}

/// 换轨写回：修改 `<at>:track=N` 并同步到新行号、编译并选中该句。
pub fn commit_track_move(st: &mut AppState, line_1based: usize, new_track: i32) -> usize {
    let mut out_line = line_1based;
    if let Some((new_rgl, new_line)) = move_line_to_track(&st.rgl, line_1based, new_track) {
        out_line = new_line;
        let before_ov = st.doc_raw.as_ref().and_then(|d| d.get("overrides").cloned());
        st.set_script(new_rgl, "自由编排换轨", true);
        if new_line != line_1based {
            if let Some(mut ov) = before_ov {
                shift_line_overrides_after(&mut ov, line_1based - 1);
                if let Some(doc) = st.doc_raw.as_mut() {
                    doc["overrides"] = ov;
                }
            }
        }
        st.compile_now();
        st.select_line(new_line - 1);
        st.toast(ToastLevel::Success, &format!("已把原第 {} 句换到轨道 {}（<at>:track={}，Ctrl+Z 可撤销）", line_1based, new_track, new_track));
    }
    out_line
}

/// 在播放头处切开当前片段（Ctrl+K 或工具轨按钮共用）：返回新后半句的 1-based 行号。
pub fn split_at_playhead(st: &mut AppState) -> Option<usize> {
    let pf = st.playhead_frame;
    let found = st.timeline.stmts.iter().find(|s| s.frames > 0 && pf > s.start && pf < s.start + s.frames)
        .map(|s| (s.line, s.start, s.frames));
    let Some((line, start, total_f)) = found else {
        st.toast(ToastLevel::Warn, "播放头不在可切开的片段内部（请把红色播放头移到某句片段中间）");
        return None;
    };
    let raw = st.line_text(line).to_string();
    let ratio = ((pf - start) as f32 / total_f.max(1) as f32).clamp(0.05, 0.95);
    let Some((left, right)) = split_dialogue_line(&raw, ratio) else {
        st.toast(ToastLevel::Warn, &format!("第 {} 行不是可按文字切开的对白句，已跳过", line));
        return None;
    };
    let Some(new_rgl) = replace_and_insert_line(&st.rgl, line, &left, &right) else { return None };
    let left_frames = ((total_f as f32 * ratio).round() as u32).clamp(1, total_f.saturating_sub(1).max(1));
    let right_frames = total_f.saturating_sub(left_frames).max(1);
    let before_rgl = st.rgl.clone();
    let before_ov = st.doc_raw.as_ref().and_then(|d| d.get("overrides").cloned());
    st.history.record_with_overrides(&before_rgl, before_ov, "播放头切开片段");
    st.rgl = new_rgl.clone();
    if let Some(doc) = st.doc_raw.as_mut() {
        doc["rgl"] = Value::String(new_rgl);
        if !doc.get("overrides").map(|o| o.is_object()).unwrap_or(false) {
            doc["overrides"] = json!({ "lines": {} });
        }
        let ov = &mut doc["overrides"];
        shift_line_overrides_after(ov, line);
        ov["lines"][line.to_string()]["duration"] = json!(left_frames);
        ov["lines"][(line + 1).to_string()]["duration"] = json!(right_frames);
    }
    st.mark_dirty();
    st.compile_now();
    st.selection_line = line; // 选中新插入的后半句（0-based = line）
    st.toast(ToastLevel::Success, &format!("已在播放头切开第 {} 句：前 {} 帧 + 后 {} 帧（已选中后半句，Ctrl+Z 撤销）", line, left_frames, right_frames));
    Some(line + 1)
}

/// 获取当前连接服务端的效果 id 集合（缓存于 ctx.data，首次打开模板面板时拉取 `/api/perf/catalog`）。
fn server_effect_ids(ui: &Ui, st: &mut AppState) -> Option<std::collections::HashSet<String>> {
    let id_key = egui::Id::new("mw-tl-server-fx-ids");
    let tried_key = egui::Id::new("mw-tl-server-fx-tried");
    if let Some(set) = ui.ctx().data(|d| d.get_temp::<Option<std::collections::HashSet<String>>>(id_key)) {
        return set;
    }
    let tried = ui.ctx().data(|d| d.get_temp::<bool>(tried_key)).unwrap_or(false);
    if !tried {
        ui.ctx().data_mut(|d| d.insert_temp(tried_key, true));
        if let Ok(v) = st.backend.get_json_raw("/api/perf/catalog") {
            let ids: std::collections::HashSet<String> = v.get("effects").and_then(|e| e.as_array())
                .map(|arr| arr.iter().filter_map(|e| e.get("id").and_then(|x| x.as_str()).map(str::to_string)).collect())
                .unwrap_or_default();
            if !ids.is_empty() {
                ui.ctx().data_mut(|d| d.insert_temp(id_key, Some(ids.clone())));
                return Some(ids);
            }
        }
    }
    None
}

/// 过滤当前服务端效果目录不存在的 `<fx:xxx>` 模板（避免写入后 E_SHOW）。
fn template_is_supported(line: &str, server_ids: &Option<std::collections::HashSet<String>>) -> bool {
    let t = line.trim();
    if let Some(rest) = t.strip_prefix("<fx:") {
        let id = rest.split('>').next().unwrap_or("").trim();
        if let Some(set) = server_ids {
            return set.contains(id);
        }
        return mw_ui_core::showzh::find_def(id).is_some();
    }
    true
}

fn tpl_matches_filter(line: &str, filter_idx: usize) -> bool {
    match filter_idx {
        1 => !line.starts_with('<'),
        2 => line.starts_with("<fx:") || line.starts_with("<compose>"),
        3 => line.starts_with("<background"),
        _ => true,
    }
}

fn draw_template_modal(ui: &mut Ui, st: &mut AppState, t: &Tokens, _pal: &Pal, local: &mut super::ProLocal) {
    let server_ids = server_effect_ids(ui, st);
    let mut loc = load_extra(ui);
    let open_now = is_panel_open(ui.ctx(), KEY_TPL_OPEN);
    let mut close_req = false;
    draw_modal_shell(ui, t, KEY_TPL_OPEN, "演出模板库 · 点击模板插入到当前行下方", 700.0, 520.0, |ui, body| {
        let cats = ["全部 (60)", "内置合成模板", "互动规则", "画面滤镜与氛围", "镜头效果"];
        let cw = (body.width() - 8.0) / cats.len() as f32;
        for (i, label) in cats.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(body.left() + i as f32 * cw, body.top()), Vec2::new(cw - 4.0, 24.0));
            if widgets::button(ui, format!("tpl-cat-{i}"), r, label, crate::widgets::BtnStyle::Tab(loc.tpl_cat == i), t, true).clicked() {
                loc.tpl_cat = i;
            }
        }
        let fy = body.top() + 30.0;
        widgets::draw_text(ui, body, Rect::from_min_size(Pos2::new(body.left(), fy), Vec2::new(body.width(), 20.0)),
            &format!("顶部「{}」筛选当前已生效；选中片段行：第 {} 行（可在下方插入位置输入行号，0 表示插到开头）", ["全部轨道", "台词轨道", "演出轨道", "场景轨道"][local.tl_filter_idx % 4], local.sel_clip_line.max(st.selection_line + 1)),
            11.5, t.fg2, Align2::LEFT_CENTER);
        let mut all: Vec<&crate::composer::composer_data::TplDef> = Vec::new();
        let cdata = &crate::composer::composer_data::BUILTIN_TEMPLATES;
        let sdata = &crate::composer::composer_data::SYS_TEMPLATES;
        match loc.tpl_cat {
            1 => all.extend(cdata.iter()),
            2 => all.extend(sdata.iter().filter(|d| d.group == "互动" || d.group == "声音")),
            3 => all.extend(sdata.iter().filter(|d| d.group == "画面滤镜" || d.group == "氛围")),
            4 => all.extend(sdata.iter().filter(|d| d.group == "镜头")),
            _ => { all.extend(cdata.iter()); all.extend(sdata.iter()); }
        }
        let total_before = all.len();
        all.retain(|d| template_is_supported(d.line, &server_ids));
        let unsupported_n = total_before - all.len();
        let hint = if unsupported_n > 0 { format!("（已按当前内核效果库隐藏 {} 个不兼容滤镜模板）", unsupported_n) } else { String::new() };
        widgets::draw_text(ui, body, Rect::from_min_size(Pos2::new(body.left(), body.bottom() - 20.0), Vec2::new(body.width(), 18.0)), &format!("点击任意模板卡片立即插入并编译。{}", hint), 10.5, t.fg3, Align2::LEFT_CENTER);
        let list_top = fy + 24.0;
        let list_h = body.bottom() - list_top - 4.0;
        let clip_r = Rect::from_min_max(Pos2::new(body.left(), list_top), Pos2::new(body.right(), list_top + list_h));
        let row_h = 56.0;
        let content_h = all.len() as f32 * (row_h + 4.0) + 8.0;
        let scroll_id = egui::Id::new("mw-tpl-lib-scroll");
        let mut sy: f32 = ui.ctx().data(|d| d.get_temp(scroll_id)).unwrap_or(0.0);
        let hover = ui.input(|i| i.pointer.hover_pos()).map(|p| clip_r.contains(p)).unwrap_or(false);
        if hover {
            sy -= ui.input(|i| i.smooth_scroll_delta.y);
        }
        sy = sy.clamp(0.0, (content_h - list_h).max(0.0));
        ui.ctx().data_mut(|d| d.insert_temp(scroll_id, sy));
        ui.painter().with_clip_rect(clip_r).rect_filled(clip_r, 2.0, t.bg_sunken);
        for (i, def) in all.iter().enumerate() {
            let y = list_top + 4.0 + i as f32 * (row_h + 4.0) - sy;
            let card = Rect::from_min_size(Pos2::new(clip_r.left() + 4.0, y), Vec2::new(clip_r.width() - 12.0, row_h));
            if card.bottom() < clip_r.top() || card.top() > clip_r.bottom() { continue; }
            let hit = ui.interact(card, ui.id().with(("tpl-card", i)), Sense::click());
            let p = ui.painter().with_clip_rect(clip_r);
            p.rect_filled(card, 2.0, if hit.hovered() { t.accent_soft } else { t.bg_raised });
            p.rect_stroke(card.shrink(0.5), 2.0, Stroke::new(1.0, if hit.hovered() { t.accent } else { t.line1 }));
            widgets::draw_bold(ui, clip_r, sub(card, 8.0, 4.0, card.width() - 110.0, 20.0), &format!("{}  [{}]", def.name, def.group), 12.0, t.fg1, Align2::LEFT_CENTER);
            widgets::draw_text_fit(ui, clip_r, sub(card, 8.0, 25.0, card.width() - 110.0, 18.0), def.desc, 11.0, t.fg3, Align2::LEFT_CENTER);
            widgets::draw_text(ui, clip_r, sub(card, card.width() - 100.0, 4.0, 90.0, 20.0), &format!("{} 图层 · {:.1}s", def.layers, def.dur), 10.5, t.accent_ink, Align2::RIGHT_CENTER);
            if hit.clicked() {
                let base_line = local.sel_clip_line.max(st.selection_line + 1).min(st.line_count());
                if insert_lines_below(st, base_line, &[def.line.to_string()], &format!("插入演出模板 {}", def.name)) {
                    local.sel_clip_line = base_line + 1;
                    st.select_line(base_line); // 选中刚插入的模板行（0-based = base_line）
                    st.toast(ToastLevel::Success, &format!("已插入模板「{}」到第 {} 行下方", def.name, base_line));
                    close_req = true;
                }
            }
        }
    });
    let _ = (open_now, &mut loc);
    save_extra(ui, loc);
    if close_req { close_panel(ui.ctx(), KEY_TPL_OPEN); }
}

fn draw_multi_modal(ui: &mut Ui, st: &mut AppState, t: &Tokens, _pal: &Pal, local: &mut super::ProLocal) {
    let mut loc = load_extra(ui);
    let mut close_req = false;
    draw_modal_shell(ui, t, KEY_MULTI_OPEN, "多人互动 · 座位与发言切换规则", 600.0, 440.0, |ui, body| {
        widgets::draw_text(ui, body, sub(body, 0.0, 0.0, body.width(), 22.0), "选择互动模式（插入后会开启双席制并在互动段结束后退出互动）：", 12.0, t.fg1, Align2::LEFT_CENTER);
        let modes = [("双人交替 (turn)", 0u8), ("三人交替 (turn3)", 1u8), ("主角模式 (host)", 2u8)];
        for (i, (label, m)) in modes.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(body.left() + i as f32 * 140.0, body.top() + 28.0), Vec2::new(134.0, 26.0));
            if widgets::button(ui, format!("iv-mode-{i}"), r, *label, crate::widgets::BtnStyle::Tab(loc.multi_mode == *m), t, true).clicked() {
                loc.multi_mode = *m;
            }
        }
        let mut y = body.top() + 64.0;
        // 首位/主角侧
        widgets::draw_text(ui, body, sub(body, 0.0, y - body.top(), 110.0, 26.0), if loc.multi_mode == 2 { "主角常驻侧" } else { "首位站位侧" }, 12.0, t.fg2, Align2::LEFT_CENTER);
        for (j, (lbl, left_side)) in [("左 (left)", true), ("右 (right)", false)].iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(body.left() + 116.0 + j as f32 * 80.0, y), Vec2::new(74.0, 26.0));
            if widgets::button(ui, format!("iv-major-{j}"), r, *lbl, crate::widgets::BtnStyle::Tab(loc.multi_major_left == *left_side), t, true).clicked() {
                loc.multi_major_left = *left_side;
            }
        }
        y += 34.0;
        widgets::draw_text(ui, body, sub(body, 0.0, y - body.top(), 110.0, 26.0), "未发言时", 12.0, t.fg2, Align2::LEFT_CENTER);
        for (j, (lbl, idx)) in [("变暗", 0u8), ("模糊", 1), ("半透明", 2), ("保持原样", 3)].iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(body.left() + 116.0 + j as f32 * 74.0, y), Vec2::new(68.0, 26.0));
            if widgets::button(ui, format!("iv-weak-{j}"), r, *lbl, crate::widgets::BtnStyle::Tab(loc.multi_weaken == *idx), t, true).clicked() {
                loc.multi_weaken = *idx;
            }
        }
        y += 34.0;
        let chars = collect_known_char_names(st);
        if loc.multi_mode == 2 {
            if loc.multi_host.is_empty() {
                loc.multi_host = chars.first().cloned().unwrap_or_else(|| "主角".to_string());
            }
            widgets::draw_text(ui, body, sub(body, 0.0, y - body.top(), 110.0, 26.0), "主角角色 host", 12.0, t.fg2, Align2::LEFT_CENTER);
            for (j, name) in chars.iter().take(4).enumerate() {
                let r = Rect::from_min_size(Pos2::new(body.left() + 116.0 + j as f32 * 108.0, y), Vec2::new(102.0, 26.0));
                if widgets::button(ui, format!("iv-host-{j}"), r, name.as_str(), crate::widgets::BtnStyle::Tab(loc.multi_host == *name), t, true).clicked() {
                    loc.multi_host = name.clone();
                }
            }
            y += 34.0;
        }
        if widgets::button(ui, "iv-write-dlg", Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(240.0, 26.0)),
            if loc.multi_write_lines { "✓ 同时生成示例发言行（可改）" } else { "  仅插入设置指令（不生成台词行）" },
            crate::widgets::BtnStyle::Secondary, t, true).clicked() {
            loc.multi_write_lines = !loc.multi_write_lines;
        }
        y += 32.0;
        // 预览要生成的指令
        let speakers: Vec<String> = chars.iter().take(3).cloned().collect();
        let preview_lines = build_interactive_lines(loc.multi_mode, loc.multi_major_left, loc.multi_weaken, &loc.multi_host, &speakers, loc.multi_write_lines);
        let pv = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(body.width(), 96.0));
        ui.painter().rect_filled(pv, 2.0, t.bg_sunken);
        ui.painter().rect_stroke(pv.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
        for (k, line) in preview_lines.iter().take(5).enumerate() {
            widgets::draw_text_fit(ui, pv, sub(pv, 8.0, 4.0 + k as f32 * 18.0, pv.width() - 16.0, 17.0), line, 11.0, t.fg2, Align2::LEFT_CENTER);
        }
        let foot_y = body.bottom() - 30.0;
        let after_line = local.sel_clip_line.max(st.selection_line + 1).min(st.line_count());
        if widgets::button(ui, "iv-insert", Rect::from_min_size(Pos2::new(body.right() - 180.0, foot_y), Vec2::new(180.0, 28.0)),
            &format!("插入互动段（第 {} 行后）", after_line), crate::widgets::BtnStyle::Primary, t, true).clicked() {
            let mut spk = collect_speakers_near(st, after_line);
            if spk.is_empty() { spk = speakers; }
            let lines = build_interactive_lines(loc.multi_mode, loc.multi_major_left, loc.multi_weaken, &loc.multi_host, &spk, loc.multi_write_lines);
            if insert_lines_below(st, after_line, &lines, "插入多人互动段") {
                let first_dlg = lines.iter().position(|l| l.starts_with('[')).unwrap_or(1);
                let target_1based = after_line + first_dlg + 1;
                st.select_line(target_1based.saturating_sub(1));
                local.sel_clip_line = target_1based;
                st.toast(ToastLevel::Success, &format!("已插入 {} 行多人互动指令（内核语法，已编译）", lines.len()));
                close_req = true;
            }
        }
    });
    save_extra(ui, loc);
    if close_req { close_panel(ui.ctx(), KEY_MULTI_OPEN); }
}

fn collect_known_char_names(st: &AppState) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(tsv) = st.doc_raw.as_ref().and_then(|d| d.get("chars")).and_then(|c| c.as_str()) {
        for (i, row) in tsv.lines().enumerate() {
            if i == 0 || row.trim().is_empty() { continue; }
            if let Some(name) = row.split('\t').next().map(str::trim).filter(|s| !s.is_empty()) {
                if !out.iter().any(|x| x == name) { out.push(name.to_string()); }
            }
        }
    }
    if out.is_empty() {
        out.extend(collect_speakers_near(st, st.selection_line + 1));
    }
    out
}

fn collect_speakers_near(st: &AppState, anchor_line: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let lines: Vec<&str> = st.rgl.lines().collect();
    let start = anchor_line.saturating_sub(8).min(lines.len());
    let end = (anchor_line + 8).min(lines.len());
    for row in &lines[start..end] {
        if let Parsed::Dialog { speakers, .. } = cardmodel::parse_line(row) {
            for sp in speakers {
                if !out.contains(&sp.name) { out.push(sp.name); }
            }
        }
    }
    out
}

fn voice_state_label(st: &AppState, raw_status: &str) -> (String, Color32) {
    if !raw_status.is_empty() {
        return (format!("服务端状态：{raw_status}"), Color32::from_rgb(0x22, 0x66, 0x88));
    }
    match &st.voice {
        VoiceState::Online { count } => (format!("本机语音引擎在线 · 检测到 {} 个系统音源", count), Color32::from_rgb(0x1a, 0x7a, 0x4a)),
        VoiceState::Offline { reason } => (format!("本机语音引擎离线：{}", reason), Color32::from_rgb(0xb0, 0x45, 0x1e)),
        VoiceState::Unavailable { reason } => (format!("语音状态不可用：{}", reason), Color32::from_rgb(0x88, 0x55, 0x11)),
        VoiceState::Checking => ("正在检测本机语音引擎…".to_string(), Color32::from_rgb(0x66, 0x66, 0x66)),
    }
}

/// 从 MCP tools/call 响应中解析 structuredContent 或 content[0].text。
pub fn mcp_result_payload(resp: &Value) -> Option<Value> {
    let result = resp.get("result")?;
    if result.get("isError").and_then(|v| v.as_bool()).unwrap_or(false) {
        return None;
    }
    if let Some(sc) = result.get("structuredContent") {
        if sc.is_object() { return Some(sc.clone()); }
    }
    result.get("content").and_then(|c| c.get(0)).and_then(|t| t.get("text"))
        .and_then(|s| s.as_str()).and_then(|txt| serde_json::from_str::<Value>(txt).ok())
}

fn draw_voice_modal(ui: &mut Ui, st: &mut AppState, t: &Tokens, _pal: &Pal, _local: &mut super::ProLocal) {
    let mut loc = load_extra(ui);
    let ctx = ui.ctx().clone();
    let status_raw: String = ctx.data(|d| d.get_temp(egui::Id::new("mw-tl-voice-status-raw"))).unwrap_or_default();
    let selected_1based = st.selection_line + 1;
    draw_modal_shell(ui, t, KEY_VOICE_OPEN, "语音工作室 · 本机配音与台词声音标记", 680.0, 500.0, |ui, body| {
        let (label, col) = voice_state_label(st, &status_raw);
        let head = Rect::from_min_size(Pos2::new(body.left(), body.top()), Vec2::new(body.width() - 220.0, 26.0));
        widgets::draw_text_fit(ui, body, head, &label, 12.0, col, Align2::LEFT_CENTER);
        if widgets::button(ui, "vs-refresh", Rect::from_min_size(Pos2::new(body.right() - 212.0, body.top()), Vec2::new(100.0, 26.0)), "重新检测", crate::widgets::BtnStyle::Secondary, t, true).clicked() {
            let v = st.backend.get_json_raw("/api/voice/status");
            let txt = match v {
                Ok(val) => {
                    let state = val.get("state").and_then(|s| s.as_str()).unwrap_or("");
                    let reason = val.get("reason").and_then(|s| s.as_str()).unwrap_or("");
                    if !state.is_empty() { format!("{state}{}", if reason.is_empty() { String::new() } else { format!(" · {reason}") }) } else { "已返回状态".to_string() }
                }
                Err(e) => format!("服务端 /api/voice/status 未响应（{}）· 回退本地状态", e.message()),
            };
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-tl-voice-status-raw"), txt));
            st.refresh_voice();
        }

        let sel_y = body.top() + 34.0;
        let sel_raw = st.line_text(selected_1based).to_string();
        widgets::draw_text_fit(ui, body, Rect::from_min_size(Pos2::new(body.left(), sel_y), Vec2::new(body.width(), 20.0)),
            &format!("当前选中台词（第 {} 行）：{}", selected_1based, if sel_raw.trim().is_empty() { "（非对白行）".into() } else { sel_raw.clone() }), 11.5, t.fg1, Align2::LEFT_CENTER);

        let btn_y = sel_y + 26.0;
        if widgets::button(ui, "vs-gen", Rect::from_min_size(Pos2::new(body.left(), btn_y), Vec2::new(310.0, 28.0)),
            if loc.voice_busy { "正在生成配音…" } else { "为选中台词生成配音并写入声音标记" }, crate::widgets::BtnStyle::Primary, t, !loc.voice_busy).clicked() && !loc.voice_busy {
            let mut doc = st.doc_raw.clone().unwrap_or(json!({}));
            doc["rgl"] = json!(st.rgl);
            let req = json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": { "name": "moworkshop_synthesize", "arguments": { "doc": doc, "line": selected_1based, "apply": false, "generate": true } }
            });
            match st.backend.post_json_raw("/api/mcp", &req) {
                Ok(resp) => {
                    let payload = mcp_result_payload(&resp);
                    let replacement = payload.as_ref().and_then(|p| p["replacement"].as_str()).map(str::to_string).unwrap_or_default();
                    let generated = payload.as_ref().and_then(|p| p["generated"].as_bool()).unwrap_or(false);
                    if generated && !replacement.trim().is_empty() && replacement != sel_raw.trim() {
                        let mut rows: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
                        if selected_1based >= 1 && selected_1based <= rows.len() {
                            rows[selected_1based - 1] = replacement;
                            st.set_script(rows.join("\n"), "为台词生成配音", true);
                            st.compile_now();
                            st.toast(ToastLevel::Success, &format!("第 {} 句配音已生成并写入声音标记", selected_1based));
                        }
                    } else {
                        let tag = manual_voice_tag(selected_1based, 2.5);
                        let new_row = append_voice_tag(&sel_raw, &tag);
                        let mut rows: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
                        if selected_1based >= 1 && selected_1based <= rows.len() {
                            rows[selected_1based - 1] = new_row;
                            st.set_script(rows.join("\n"), "插入台词配音标记", true);
                            st.compile_now();
                            st.toast(ToastLevel::Warn, &format!("语音引擎未返回音频，已改为写入占位配音标记 {tag}"));
                        }
                    }
                }
                Err(e) => {
                    st.toast(ToastLevel::Error, &format!("配音接口调用失败：{}", e.message()));
                }
            }
            loc.voice_busy = false;
        }
        if widgets::button(ui, "vs-tag", Rect::from_min_size(Pos2::new(body.left() + 320.0, btn_y), Vec2::new(250.0, 28.0)), "仅插入手动配音标记 {名称;*2.5}", crate::widgets::BtnStyle::Secondary, t, true).clicked() {
            let tag = manual_voice_tag(selected_1based, 2.5);
            let new_row = append_voice_tag(&sel_raw, &tag);
            let mut rows: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
            if selected_1based >= 1 && selected_1based <= rows.len() && !sel_raw.starts_with('<') && !sel_raw.starts_with('#') {
                rows[selected_1based - 1] = new_row;
                st.set_script(rows.join("\n"), "插入配音声音标记", true);
                st.compile_now();
                st.toast(ToastLevel::Success, &format!("已给第 {} 行追加 {tag}", selected_1based));
            } else {
                st.toast(ToastLevel::Warn, "请选中一行对白文本后再插入配音标记");
            }
        }

        let ly = btn_y + 36.0;
        widgets::draw_bold(ui, body, Rect::from_min_size(Pos2::new(body.left(), ly), Vec2::new(body.width(), 20.0)), "时间轴配音与声音事件（来自 st.timeline.audio）", 12.0, t.fg1, Align2::LEFT_CENTER);
        let list = Rect::from_min_max(Pos2::new(body.left(), ly + 24.0), body.right_bottom());
        ui.painter().rect_filled(list, 2.0, t.bg_sunken);
        let cues: Vec<(String, usize, u32)> = st.timeline.audio.iter().filter(|a| a.voice || a.kind == "voice").map(|a| (a.name.clone(), a.line, a.frame)).collect();
        if cues.is_empty() {
            widgets::draw_text(ui, list, Rect::from_min_size(list.min + Vec2::new(10.0, 10.0), Vec2::new(list.width() - 20.0, 24.0)), "当前编译结果还没有 voice 音频事件。选中对白后点上方「生成配音」即可写入。", 11.5, t.fg3, Align2::LEFT_CENTER);
        } else {
            let clip = list.intersect(ui.clip_rect());
            for (i, (cue_name, cue_line, cue_frame)) in cues.iter().take(60).enumerate() {
                let row = Rect::from_min_size(Pos2::new(list.left() + 2.0, list.top() + 3.0 + i as f32 * 24.0), Vec2::new(list.width() - 4.0, 23.0));
                if row.top() > list.bottom() { break; }
                let trk = st.stmt_of_line(*cue_line).map(|s| s.track).unwrap_or(0);
                let muted = loc.muted_tracks.contains(&trk);
                if i % 2 == 0 { ui.painter().with_clip_rect(clip).rect_filled(row, 0.0, t.bg_raised); }
                let tag = if muted { " [轨道静音]" } else { "" };
                widgets::draw_text_fit(ui, clip, sub(row, 8.0, 0.0, row.width() - 180.0, row.height()), &format!("第 {} 行 · {}{}", cue_line, cue_name, tag), 11.5, if muted { t.fg3 } else { t.fg1 }, Align2::LEFT_CENTER);
                if widgets::button(ui, format!("vs-aud-{i}"), Rect::from_min_size(Pos2::new(row.right() - 126.0, row.top() + 2.0), Vec2::new(56.0, 19.0)), "试听", crate::widgets::BtnStyle::Secondary, t, true).clicked() {
                    mw_ui_core::stage_bridge::enqueue_audio(mw_ui_core::stage_bridge::AudioCmd::Play { key: format!("preview:{cue_name}:{i}"), path: cue_name.clone(), volume: 1.0 });
                }
                if widgets::button(ui, format!("vs-jump-{i}"), Rect::from_min_size(Pos2::new(row.right() - 64.0, row.top() + 2.0), Vec2::new(58.0, 19.0)), "跳转", crate::widgets::BtnStyle::Ghost, t, true).clicked() {
                    st.select_line(cue_line.saturating_sub(1));
                    st.playhead_frame = *cue_frame;
                }
            }
        }
    });
    save_extra(ui, loc);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_dialogue_keeps_speaker_prefix_and_diff() {
        let (l, r) = split_dialogue_line("[小白.笑]:今晚的雪下得很大，我们进屋再说话吧。", 0.5).unwrap();
        assert!(l.starts_with("[小白.笑]:"), "left: {l}");
        assert!(r.starts_with("[小白.笑]:"), "right: {r}");
        assert!(l.chars().count() > 5 && r.chars().count() > 5);
    }

    #[test]
    fn split_dialogue_keeps_method_and_sound_intact() {
        let (l, r) = split_dialogue_line("[小白]<wave>:这句话中间不要被音效打断{音效_门}后半句继续讲下去", 0.45).unwrap();
        assert!(l.starts_with("[小白]<wave>:"));
        assert!(r.starts_with("[小白]<wave>:"));
        assert!(r.contains("{音效_门}") || l.contains("{音效_门}"));
        assert_eq!(l.matches('{').count(), l.matches('}').count());
        assert_eq!(r.matches('{').count(), r.matches('}').count());
    }

    #[test]
    fn split_dialogue_rejects_non_dialog() {
        assert!(split_dialogue_line("<background>:street", 0.5).is_none());
        assert!(split_dialogue_line("# 注释", 0.5).is_none());
        assert!(split_dialogue_line("[小白]没有冒号的对白", 0.5).is_none());
    }

    #[test]
    fn replace_and_insert_line_preserves_trailing_newline() {
        let out = replace_and_insert_line("a\nb\nc\n", 2, "b1", "b2").unwrap();
        assert_eq!(out, "a\nb1\nb2\nc\n");
        let out2 = replace_and_insert_line("a\nb\nc", 3, "c1", "c2").unwrap();
        assert_eq!(out2, "a\nb\nc1\nc2");
    }

    #[test]
    fn at_track_directive_insert_and_update() {
        assert_eq!(set_at_track_directive("<at>:", Some(2)), "<at>:track=2");
        assert_eq!(set_at_track_directive("<at>:time=(10,40),track=1", Some(3)), "<at>:time=(10,40),track=3");
        assert_eq!(set_at_track_directive("<at>:track=1", None), "");
        let (rgl, new_line) = move_line_to_track("[A]:一\n[A]:二\n[A]:三", 2, 2).unwrap();
        assert_eq!(rgl, "[A]:一\n<at>:track=2\n[A]:二\n[A]:三");
        assert_eq!(new_line, 3);
        let (rgl2, new_line2) = move_line_to_track(&rgl, 3, 1).unwrap();
        assert_eq!(rgl2, "[A]:一\n<at>:track=1\n[A]:二\n[A]:三");
        assert_eq!(new_line2, 3);
    }

    #[test]
    fn shift_line_overrides_keeps_row_alignment() {
        let mut ov = serde_json::json!({"lines": {"1": {"duration": 10}, "3": {"duration": 20}}});
        shift_line_overrides_after(&mut ov, 2);
        assert_eq!(ov["lines"]["4"]["duration"], serde_json::json!(20));
        assert_eq!(ov["lines"]["3"], serde_json::Value::Null);
        assert_eq!(ov["lines"]["1"]["duration"], serde_json::json!(10));
    }

    #[test]
    fn interactive_lines_are_valid_syntax() {
        for mode in [0u8, 1, 2] {
            let spk = vec!["小白".to_string(), "小黑".to_string(), "小青".to_string()];
            let lines = build_interactive_lines(mode, true, 1, "小白", &spk, true);
            assert_eq!(lines.first().map(String::as_str), Some("<interactive:settings>:double"));
            assert!(lines[1].starts_with("<interactive:"));
            assert!(lines.last().unwrap().ends_with(":off"));
            assert!(lines[1].contains("host=小白") == (mode == 2));
        }
    }

    #[test]
    fn voice_tags_and_mcp_parsing() {
        let tag = manual_voice_tag(12, 2.5);
        assert_eq!(tag, "{配音_第12句;*2.50}");
        let row = append_voice_tag("[小白]:你好。", &tag);
        assert!(row.ends_with(&tag));
        assert_eq!(append_voice_tag(&row, &tag), row);
        let resp = serde_json::json!({"result": {"structuredContent": {"generated": true, "replacement": "[A]:x{y}"}}});
        let p = mcp_result_payload(&resp).unwrap();
        assert_eq!(p["generated"], serde_json::json!(true));
        let bad = serde_json::json!({"result": {"isError": true}});
        assert!(mcp_result_payload(&bad).is_none());
    }
}


// ============================ 总剪辑台（# mw-sequence: / # mw-global:） ============================
#[derive(Clone, Debug)]
pub struct SeqModalLocal {
    pub sel_line: usize,
    pub loaded_for: usize,
    pub name: String,
    pub track: String,
    pub mode: u8, // 0 natural / 1 fit / 2 markers
    pub start: String,
    pub frames: String,
    pub fps: String,
    pub markers: String,
    pub g_kind: u8, // 0 music / 1 video / 2 subtitle / 3 marker
    pub g_value: String,
    pub g_start: String,
    pub g_frames: String,
    pub msg: String,
}
impl Default for SeqModalLocal {
    fn default() -> Self {
        Self {
            sel_line: 0, loaded_for: 0,
            name: String::new(), track: "0".into(), mode: 0, start: String::new(), frames: String::new(), fps: "30".into(), markers: String::new(),
            g_kind: 0, g_value: String::new(), g_start: String::new(), g_frames: "90".into(), msg: String::new(),
        }
    }
}

const SEQ_LOCAL_KEY: &str = "pro_seq_modal_local";
const GLOBAL_KINDS: [&str; 4] = ["全局音乐", "全局视频", "全局字幕", "剧情标记"];
const SEQ_MODES: [&str; 3] = ["自然速度", "整体适配", "标记对齐"];

fn now_stamp() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

/// 扫描 `# mw-sequence:` 序列头（返回 1-based 行号与 JSON 值）。
fn seq_headers(st: &AppState) -> Vec<(usize, Value)> {
    let mut out = Vec::new();
    for (i, raw) in st.rgl.split('\n').enumerate() {
        let t = raw.trim_start();
        let body = t.strip_prefix("# mw-sequence:").or_else(|| t.strip_prefix("#mw-sequence:"));
        if let Some(b) = body {
            if let Ok(v) = serde_json::from_str::<Value>(b.trim()) {
                out.push((i + 1, v));
            } else {
                out.push((i + 1, json!({ "name": "（无法解析的序列头）", "mode": "natural" })));
            }
        }
    }
    out
}

/// 扫描 `# mw-global:` 作品轨道行（返回 1-based 行号与 JSON 值）。
fn global_headers(st: &AppState) -> Vec<(usize, Value)> {
    let mut out = Vec::new();
    for (i, raw) in st.rgl.split('\n').enumerate() {
        let t = raw.trim_start();
        let body = t.strip_prefix("# mw-global:").or_else(|| t.strip_prefix("#mw-global:"));
        if let Some(b) = body {
            let v = serde_json::from_str::<Value>(b.trim()).unwrap_or_else(|_| json!({ "kind": "subtitle", "value": b.trim() }));
            out.push((i + 1, v));
        }
    }
    out
}

fn seq_form_load(loc: &mut SeqModalLocal, line: usize, v: &Value) {
    loc.sel_line = line;
    loc.loaded_for = line;
    loc.name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
    loc.track = v.get("track").and_then(|x| x.as_u64()).unwrap_or(0).to_string();
    loc.mode = match v.get("mode").and_then(|x| x.as_str()) {
        Some("fit") => 1,
        Some("markers") => 2,
        _ => 0,
    };
    loc.start = v.get("start").and_then(|x| x.as_u64()).map(|n| n.to_string()).unwrap_or_default();
    loc.frames = v.get("frames").and_then(|x| x.as_u64()).map(|n| n.to_string()).unwrap_or_default();
    loc.fps = v.get("fps").and_then(|x| x.as_u64()).unwrap_or(30).to_string();
    let mk = v.get("markers").and_then(|x| x.as_array()).map(|arr| {
        arr.iter().filter_map(|m| {
            let a = m.as_array()?;
            if a.len() < 3 { return None; }
            Some(format!("{},{},{}", a[0].as_str().unwrap_or(""), a[1].as_u64().unwrap_or(0), a[2].as_u64().unwrap_or(0)))
        }).collect::<Vec<_>>().join("\n")
    }).unwrap_or_default();
    loc.markers = mk;
}

fn draw_sequence_modal(ui: &mut Ui, st: &mut AppState, t: &Tokens, _pal: &Pal, local: &mut super::ProLocal) {
    let mut loc: SeqModalLocal = widgets::load_state(ui, SEQ_LOCAL_KEY, SeqModalLocal::default);
    let mut close_panel_req = false;
    draw_modal_shell(ui, t, KEY_SEQ_OPEN, "总剪辑台 · 序列与作品轨道（# mw-sequence: / # mw-global:）", 780.0, 560.0, |ui, body| {
        let seqs = seq_headers(st);
        let globals = global_headers(st);
        widgets::draw_text_fit(ui, body, sub(body, 0.0, 0.0, body.width(), 20.0),
            "起点留空自动接在前一段之后；指定起点与不同轨道可并行播放。修改会写入剧本注释并立即编译，Ctrl+Z 可撤销。", 11.0, t.fg3, Align2::LEFT_CENTER);
        let mut y = body.top() + 24.0;

        // ---------- 作品轨道 ----------
        widgets::draw_bold(ui, body, sub(body, 0.0, y - body.top(), 160.0, 20.0), &format!("作品轨道（{}）", globals.len()), 12.0, t.fg1, Align2::LEFT_CENTER);
        y += 22.0;
        let mut del_global: Option<usize> = None;
        let mut jump_global: Option<usize> = None;
        {
            let mut shown = 0usize;
            for (ln, v) in globals.iter() {
                if shown >= 3 {
                    widgets::draw_text(ui, body, sub(body, 8.0, y - body.top(), body.width() - 16.0, 18.0), &format!("… 另有 {} 条作品轨道（可删除上方条目后查看）", globals.len() - shown), 10.5, t.fg3, Align2::LEFT_CENTER);
                    y += 20.0;
                    break;
                }
                shown += 1;
                let kind = v.get("kind").and_then(|x| x.as_str()).unwrap_or("subtitle");
                let kind_zh = match kind { "music" => "全局音乐", "video" => "全局视频", "subtitle" => "全局字幕", "marker" => "剧情标记", _ => "作品轨道" };
                let val = v.get("value").and_then(|x| x.as_str()).unwrap_or("");
                let start = v.get("start").and_then(|x| x.as_u64()).unwrap_or(0);
                let frames = v.get("frames").and_then(|x| x.as_u64()).unwrap_or(0);
                let row = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(body.width(), 24.0));
                ui.painter().with_clip_rect(body).rect_filled(row, 2.0, t.bg_sunken);
                let short: String = val.chars().rev().take(28).collect::<Vec<_>>().into_iter().rev().collect();
                widgets::draw_text_fit(ui, body, sub(row, 8.0, 0.0, row.width() - 140.0, 24.0),
                    &format!("{} · 第 {} 行 · {}–{} 帧 · {}", kind_zh, ln, start, start + frames, short), 11.5, t.fg1, Align2::LEFT_CENTER);
                if widgets::button(ui, format!("sq-g-jump-{ln}"), sub(row, row.width() - 132.0, 2.0, 58.0, 20.0), "定位", crate::widgets::BtnStyle::Secondary, t, true).clicked() {
                    jump_global = Some(*ln);
                }
                if widgets::button(ui, format!("sq-g-del-{ln}"), sub(row, row.width() - 68.0, 2.0, 62.0, 20.0), "删除", crate::widgets::BtnStyle::Ghost, t, true).clicked() {
                    del_global = Some(*ln);
                }
                y += 27.0;
            }
            if globals.is_empty() {
                widgets::draw_text(ui, body, sub(body, 8.0, y - body.top(), body.width() - 16.0, 18.0), "暂无作品轨道：添加音乐、视频、字幕或剧情标记。", 11.0, t.fg3, Align2::LEFT_CENTER);
                y += 22.0;
            }
        }
        // 添加作品轨道表单
        {
            let row = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(body.width(), 26.0));
            for (i, label) in GLOBAL_KINDS.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(row.left() + i as f32 * 68.0, row.top()), Vec2::new(64.0, 24.0));
                if widgets::button(ui, format!("sq-gk-{i}"), r, label, crate::widgets::BtnStyle::Tab(loc.g_kind == i as u8), t, true).clicked() {
                    loc.g_kind = i as u8;
                }
            }
            let vx = row.left() + 4.0 * 70.0;
            let val_w = (row.right() - vx - 168.0).max(80.0);
            widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(vx, row.top()), Vec2::new(val_w, 24.0)), "sq-g-val", &mut loc.g_value, "素材路径 / 字幕正文 / 标记名");
            widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(row.right() - 164.0, row.top()), Vec2::new(48.0, 24.0)), "sq-g-start", &mut loc.g_start, "起始帧");
            widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(row.right() - 112.0, row.top()), Vec2::new(48.0, 24.0)), "sq-g-frames", &mut loc.g_frames, "长度");
            if widgets::button(ui, "sq-g-add", Rect::from_min_size(Pos2::new(row.right() - 60.0, row.top()), Vec2::new(60.0, 24.0)), "添加", crate::widgets::BtnStyle::Primary, t, true).clicked() {
                let val = loc.g_value.trim().to_string();
                if val.is_empty() {
                    loc.msg = "请填写作品轨道内容".into();
                } else {
                    let kind = ["music", "video", "subtitle", "marker"][loc.g_kind as usize];
                    let start: u64 = loc.g_start.trim().parse().unwrap_or(0);
                    let mut frames: u64 = loc.g_frames.trim().parse().unwrap_or(90).max(1);
                    if kind == "marker" { frames = 1; }
                    let id = format!("g{}", now_stamp());
                    let mut entry = json!({ "id": id, "kind": kind, "value": val, "start": start, "frames": frames, "trim": 0, "volume": 80, "fadeIn": 0, "fadeOut": 0 });
                    if matches!(kind, "subtitle" | "marker") {
                        entry["trim"] = json!(0); entry["volume"] = json!(0); entry["fadeIn"] = json!(0); entry["fadeOut"] = json!(0);
                    }
                    let line = format!("# mw-global:{}", entry);
                    let mut rows: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
                    rows.push(line);
                    st.set_script(rows.join("\n"), "添加作品轨道", true);
                    st.compile_now();
                    loc.msg = format!("已添加{}（第 {} 行）", GLOBAL_KINDS[loc.g_kind as usize], st.line_count());
                    loc.g_value.clear();
                }
            }
            y += 32.0;
        }
        if let Some(ln) = del_global {
            let mut rows: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
            if ln >= 1 && ln <= rows.len() {
                rows.remove(ln - 1);
                st.set_script(rows.join("\n"), "删除作品轨道", true);
                st.compile_now();
                loc.msg = format!("已删除第 {} 行作品轨道（Ctrl+Z 可撤销）", ln);
            }
        }
        if let Some(ln) = jump_global {
            st.selection_line = ln.saturating_sub(1).min(st.line_count().saturating_sub(1));
            if let Some(s) = st.stmt_of_line(ln) {
                st.playhead_frame = s.start;
            }
            loc.msg = format!("已定位到第 {} 行作品轨道", ln);
        }

        // ---------- 序列列表 ----------
        widgets::draw_bold(ui, body, sub(body, 0.0, y - body.top(), 180.0, 20.0), &format!("序列（{}）", seqs.len()), 12.0, t.fg1, Align2::LEFT_CENTER);
        y += 22.0;
        let mut enter_seq: Option<usize> = None;
        let mut pick_seq: Option<(usize, Value)> = None;
        for (k, (ln, v)) in seqs.iter().enumerate().take(4) {
            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("未命名序列");
            let mode = v.get("mode").and_then(|x| x.as_str()).unwrap_or("natural");
            let mode_zh = match mode { "fit" => "整体适配", "markers" => "标记对齐", _ => "自然速度" };
            let track = v.get("track").and_then(|x| x.as_u64()).unwrap_or(0);
            let start = v.get("start").and_then(|x| x.as_u64());
            let frames = v.get("frames").and_then(|x| x.as_u64());
            let row = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(body.width(), 25.0));
            let hover = ui.interact(row, ui.id().with(("sq-row", k, *ln)), Sense::click());
            ui.painter().with_clip_rect(body).rect_filled(row, 2.0, if loc.sel_line == *ln { t.accent_soft } else if hover.hovered() { t.hover } else { t.bg_sunken });
            let range = match (start, frames) { (Some(s), Some(f)) => format!("{}-{} 帧", s, s + f), _ => "自动接续".into() };
            widgets::draw_text_fit(ui, body, sub(row, 8.0, 0.0, row.width() - 152.0, 25.0),
                &format!("第 {} 行 · {} · 轨道 {} · {} · {}", ln, name, track, range, mode_zh), 11.5, t.fg1, Align2::LEFT_CENTER);
            if widgets::button(ui, format!("sq-enter-{ln}"), sub(row, row.width() - 146.0, 2.0, 70.0, 21.0), "进入细调", crate::widgets::BtnStyle::Secondary, t, true).clicked() {
                enter_seq = Some(*ln);
            }
            if widgets::button(ui, format!("sq-edit-{ln}"), sub(row, row.width() - 72.0, 2.0, 66.0, 21.0), if loc.sel_line == *ln { "编辑中" } else { "编辑" }, crate::widgets::BtnStyle::Tab(loc.sel_line == *ln), t, true).clicked() {
                pick_seq = Some((*ln, v.clone()));
            }
            y += 28.0;
        }
        if seqs.len() > 4 {
            widgets::draw_text(ui, body, sub(body, 8.0, y - body.top(), body.width() - 16.0, 16.0), &format!("… 另有 {} 条序列", seqs.len() - 4), 10.5, t.fg3, Align2::LEFT_CENTER);
            y += 18.0;
        }
        if seqs.is_empty() {
            widgets::draw_text(ui, body, sub(body, 8.0, y - body.top(), body.width() - 16.0, 18.0), "暂无序列：可点下方「从所选行新建序列」或「在所选行插入序列头」。", 11.0, t.fg3, Align2::LEFT_CENTER);
            y += 22.0;
        }
        if let Some((ln, v)) = pick_seq {
            seq_form_load(&mut loc, ln, &v);
        }
        if let Some(ln) = enter_seq {
            st.selection_line = ln.saturating_sub(1).min(st.line_count().saturating_sub(1));
            if let Some(s) = st.stmt_of_line(ln) {
                st.playhead_frame = s.start;
            }
            local.sel_clip_line = ln;
            loc.msg = format!("已进入第 {} 行序列细调（选中该序列头）", ln);
            close_panel_req = true;
        }

        // ---------- 序列表单 ----------
        let fy = y + 2.0;
        let form_title = if loc.sel_line > 0 { format!("编辑序列头（第 {} 行）", loc.sel_line) } else { "新建序列头".to_string() };
        widgets::draw_bold(ui, body, sub(body, 0.0, fy - body.top(), 220.0, 20.0), &form_title, 12.0, t.fg1, Align2::LEFT_CENTER);
        if widgets::button(ui, "sq-new-from-sel", sub(body, body.width() - 260.0, fy - body.top(), 130.0, 22.0), "从所选行新建序列", crate::widgets::BtnStyle::Secondary, t, true).clicked() {
            let sel = st.selection_line + 1;
            let at_idx = (sel.saturating_sub(1)).min(st.line_count());
            let id = format!("seq{}", now_stamp());
            let head = format!("# mw-sequence:{}", json!({ "id": id, "name": format!("剧本 {}", seqs.len() + 1), "mode": "natural", "fps": st.fps().round() as u32, "track": 0 }));
            let mut rows: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
            rows.insert(at_idx, head);
            st.set_script(rows.join("\n"), "新建序列", true);
            st.compile_now();
            loc.msg = format!("已从第 {} 行新建序列头（第 {} 行）", sel.max(1), at_idx + 1);
            loc.sel_line = at_idx + 1;
            loc.loaded_for = 0;
            st.selection_line = at_idx;
        }
        if widgets::button(ui, "sq-clear-form", sub(body, body.width() - 126.0, fy - body.top(), 126.0, 22.0), "改为新建表单", crate::widgets::BtnStyle::Ghost, t, true).clicked() {
            loc.sel_line = 0;
            loc.loaded_for = 0;
            loc.name = format!("剧本 {}", seqs.len() + 1);
            loc.track = "0".into();
            loc.mode = 0;
            loc.start.clear();
            loc.frames.clear();
            loc.fps = format!("{}", st.fps().round() as i32);
            loc.markers.clear();
        }
        let mut fy2 = fy + 26.0;
        let fw = (body.width() - 24.0) / 3.0;
        widgets::draw_text(ui, body, sub(body, 0.0, fy2 - body.top(), 86.0, 24.0), "序列名称", 11.5, t.fg2, Align2::LEFT_CENTER);
        widgets::text_input(ui, t, sub(body, 80.0, fy2 - body.top(), fw - 86.0, 24.0), "sq-f-name", &mut loc.name, "名称");
        widgets::draw_text(ui, body, sub(body, fw, fy2 - body.top(), 46.0, 24.0), "轨道", 11.5, t.fg2, Align2::LEFT_CENTER);
        widgets::text_input(ui, t, sub(body, fw + 42.0, fy2 - body.top(), 62.0, 24.0), "sq-f-track", &mut loc.track, "0");
        widgets::draw_text(ui, body, sub(body, fw * 2.0, fy2 - body.top(), 58.0, 24.0), "原帧率", 11.5, t.fg2, Align2::LEFT_CENTER);
        widgets::text_input(ui, t, sub(body, fw * 2.0 + 54.0, fy2 - body.top(), 62.0, 24.0), "sq-f-fps", &mut loc.fps, "30");
        fy2 += 30.0;
        widgets::draw_text(ui, body, sub(body, 0.0, fy2 - body.top(), 86.0, 24.0), "作品起点", 11.5, t.fg2, Align2::LEFT_CENTER);
        widgets::text_input(ui, t, sub(body, 80.0, fy2 - body.top(), fw - 86.0, 24.0), "sq-f-start", &mut loc.start, "留空顺序接入");
        widgets::draw_text(ui, body, sub(body, fw, fy2 - body.top(), 66.0, 24.0), "目标长度", 11.5, t.fg2, Align2::LEFT_CENTER);
        widgets::text_input(ui, t, sub(body, fw + 62.0, fy2 - body.top(), fw - 120.0, 24.0), "sq-f-frames", &mut loc.frames, "帧（自然速度可空）");
        for (i, label) in SEQ_MODES.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(body.right() - 194.0 + i as f32 * 64.0, fy2), Vec2::new(60.0, 24.0));
            if widgets::button(ui, format!("sq-f-mode-{i}"), r, label, crate::widgets::BtnStyle::Tab(loc.mode == i as u8), t, true).clicked() {
                loc.mode = i as u8;
            }
        }
        fy2 += 30.0;
        widgets::draw_text(ui, body, sub(body, 0.0, fy2 - body.top(), 86.0, 24.0), "标记(可选)", 11.5, t.fg2, Align2::LEFT_CENTER);
        widgets::text_input(ui, t, sub(body, 80.0, fy2 - body.top(), body.width() - 340.0, 24.0), "sq-f-markers", &mut loc.markers, "登场,20,30（每行一个 名称,原帧,目标帧）");
        if widgets::button(ui, "sq-f-apply", sub(body, body.right() - 250.0, fy2, 112.0, 26.0), if loc.sel_line > 0 { "确认修改" } else { "插入序列头" }, crate::widgets::BtnStyle::Primary, t, true).clicked() {
            let name = loc.name.trim().to_string();
            if name.is_empty() {
                loc.msg = "请填写序列名称".into();
            } else {
                let mode = ["natural", "fit", "markers"][loc.mode as usize];
                let track: u32 = loc.track.trim().parse().unwrap_or(0).min(64);
                let fps: u32 = loc.fps.trim().parse().unwrap_or(30).clamp(1, 240);
                let frames_v: Option<u64> = if loc.frames.trim().is_empty() { None } else { loc.frames.trim().parse::<u64>().ok() };
                if mode != "natural" && frames_v.map(|n| n == 0).unwrap_or(true) {
                    loc.msg = "整体适配 / 标记对齐需要填写大于 0 的目标长度（帧）".into();
                } else {
                    let mut markers = Vec::new();
                    if mode == "markers" {
                        for raw in loc.markers.lines().map(|l| l.trim()).filter(|l| !l.is_empty()) {
                            let parts: Vec<&str> = raw.split(|c| c == ',' || c == '，').map(|x| x.trim()).collect();
                            if parts.len() == 3 {
                                if let (Ok(x), Ok(y)) = (parts[1].parse::<u64>(), parts[2].parse::<u64>()) {
                                    markers.push(json!([parts[0], x, y]));
                                }
                            }
                        }
                    }
                    let old_headers = seq_headers(st);
                    let old_id = if loc.sel_line > 0 {
                        old_headers.iter().find(|(ln, _)| *ln == loc.sel_line).and_then(|(_, v)| v.get("id").and_then(|x| x.as_str()).map(|s| s.to_string()))
                    } else { None };
                    let id = old_id.unwrap_or_else(|| format!("seq{}", now_stamp()));
                    let mut obj = serde_json::Map::new();
                    obj.insert("id".into(), json!(id));
                    obj.insert("name".into(), json!(name));
                    obj.insert("mode".into(), json!(mode));
                    obj.insert("fps".into(), json!(fps));
                    obj.insert("track".into(), json!(track));
                    if let Ok(s) = loc.start.trim().parse::<u64>() { obj.insert("start".into(), json!(s)); }
                    if let Some(f) = frames_v { obj.insert("frames".into(), json!(f)); }
                    if !markers.is_empty() { obj.insert("markers".into(), Value::Array(markers)); }
                    let head = format!("# mw-sequence:{}", Value::Object(obj));
                    let mut rows: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
                    let mut new_line = loc.sel_line;
                    if loc.sel_line > 0 && loc.sel_line <= rows.len() {
                        rows[loc.sel_line - 1] = head;
                    } else {
                        let at = (st.selection_line).min(rows.len());
                        rows.insert(at, head);
                        new_line = at + 1;
                    }
                    st.set_script(rows.join("\n"), if loc.sel_line > 0 { "修改序列设置" } else { "插入序列头" }, true);
                    st.compile_now();
                    loc.sel_line = new_line;
                    loc.msg = format!("已写入序列「{}」（第 {} 行）", name, new_line);
                    st.selection_line = new_line.saturating_sub(1);
                }
            }
        }
        if loc.sel_line > 0 && widgets::button(ui, "sq-f-remove", sub(body, body.right() - 132.0, fy2, 132.0, 26.0), "仅移除序列头", crate::widgets::BtnStyle::Secondary, t, true).clicked() {
            let mut rows: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
            if loc.sel_line >= 1 && loc.sel_line <= rows.len() {
                let ln = loc.sel_line;
                rows.remove(ln - 1);
                st.set_script(rows.join("\n"), "移除序列头", true);
                st.compile_now();
                loc.msg = format!("已移除第 {} 行序列头（保留正文，Ctrl+Z 可撤销）", ln);
                loc.sel_line = 0;
                loc.loaded_for = 0;
            }
        }
        fy2 += 32.0;
        let status = if loc.msg.is_empty() { "确认前会写入剧本注释并重新编译；离线演示编译器不会计算序列排程，连接服务端后即可生效。" } else { loc.msg.as_str() };
        widgets::draw_text_fit(ui, body, sub(body, 0.0, fy2 - body.top(), body.width(), 18.0), status, 10.5, t.fg3, Align2::LEFT_CENTER);
    });
    widgets::save_state(ui, SEQ_LOCAL_KEY, loc);
    if close_panel_req {
        close_panel(ui.ctx(), KEY_SEQ_OPEN);
    }
}

// ============================ 定位轨道（快速跳转） ============================
fn lane_of_stmt(st: &AppState, s: &mw_ui_core::backend::StmtInfo) -> i32 {
    let raw = st.line_text(s.line);
    if s.track <= 0 {
        if (raw.starts_with("<fx:") && !raw.contains("time=")) || raw.starts_with("<compose>") {
            return 1;
        }
        0
    } else if s.track == 1 { 1 } else if s.track == 2 { 2 } else if s.track == 3 { 3 } else { 4 }
}

fn draw_qj_modal(ui: &mut Ui, st: &mut AppState, t: &Tokens, _pal: &Pal, local: &mut super::ProLocal) {
    let mut close_req = false;
    draw_modal_shell(ui, t, KEY_QJ_OPEN, "定位轨道 · 点击跳转到该轨道的第一个片段", 440.0, 340.0, |ui, body| {
        let names = ["主轨 · 剧本组", "轨道 1", "轨道 2", "检定与血量", "特殊层"];
        let mut counts = [0usize; 5];
        let mut firsts: [Option<(usize, u32)>; 5] = [None; 5];
        for s in &st.timeline.stmts {
            if s.frames == 0 && !s.fixed { continue; }
            let lane = lane_of_stmt(st, s).clamp(0, 4) as usize;
            counts[lane] += 1;
            if firsts[lane].is_none() { firsts[lane] = Some((s.line, s.start)); }
        }
        let mut y = body.top();
        widgets::draw_text_fit(ui, body, sub(body, 0.0, y - body.top(), body.width(), 22.0), "快捷键：Alt+G 打开本面板；点击后选中该轨道第一句并定位播放头。", 11.0, t.fg3, Align2::LEFT_CENTER);
        y += 28.0;
        for i in 0..5 {
            let r = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(body.width(), 38.0));
            let resp = ui.interact(r, ui.id().with(("qj-track", i)), Sense::click());
            ui.painter().with_clip_rect(body).rect_filled(r, 2.0, if resp.hovered() { t.accent_soft } else { t.bg_sunken });
            ui.painter().with_clip_rect(body).rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
            let hidden = i > 0 && local.hidden_tracks.contains(&(i as i32));
            widgets::draw_bold(ui, body, sub(r, 10.0, 0.0, 220.0, 38.0), &format!("{}  ·  {} 个片段{}", names[i], counts[i], if hidden { "（已隐藏）" } else { "" }), 12.0, t.fg1, Align2::LEFT_CENTER);
            let status = match firsts[i] { Some((ln, fr)) => format!("第 {} 行 · {} 帧", ln, fr), None => "暂无片段".into() };
            widgets::draw_text(ui, body, sub(r, 0.0, 0.0, r.width() - 10.0, 38.0), &status, 11.0, t.fg3, Align2::RIGHT_CENTER);
            if resp.clicked() {
                if hidden {
                    local.hidden_tracks.retain(|x| *x != i as i32);
                }
                if let Some((ln, fr)) = firsts[i] {
                    st.selection_line = ln.saturating_sub(1).min(st.line_count().saturating_sub(1));
                    st.playhead_frame = fr;
                    local.sel_clip_line = ln;
                    st.toast(ToastLevel::Info, &format!("已定位到{}：第 {} 行", names[i], ln));
                } else {
                    st.toast(ToastLevel::Info, &format!("{}暂无片段", names[i]));
                }
                local.tl_layer_idx = i.min(3);
                close_req = true;
            }
            y += 42.0;
        }
        if widgets::button(ui, "qj-show-all", Rect::from_min_size(Pos2::new(body.left(), body.bottom() - 28.0), Vec2::new(140.0, 26.0)), "显示全部隐藏轨道", crate::widgets::BtnStyle::Secondary, t, !local.hidden_tracks.is_empty()).clicked() {
            local.hidden_tracks.clear();
            st.toast(ToastLevel::Info, "已显示全部轨道");
        }
    });
    if close_req {
        close_panel(ui.ctx(), KEY_QJ_OPEN);
    }
}
