//! AVG 扩展：Alt+M 循环切换视图（对应 Web `cycleView`）、循环试播当前片段、真实数据调试控制台。
use super::avg_state::AvgLocal;
use crate::uistate::EchoUi;
use crate::widgets::{self, BtnStyle};
use egui::{Align2, Color32, Key, Modifiers, Pos2, Rect, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;

/// Web `VIEWS` = ['card' 卡片, 'text' 源码, 'json' JSON]（`actions.js cycleView`）。
pub const VIEW_IDS: [&str; 3] = ["card", "text", "json"];
pub const VIEW_NAMES: [&str; 3] = ["卡片", "源码", "JSON"];

#[derive(Clone, Debug)]
pub struct AvgExtLocal {
    pub view_idx: usize,
    pub last_viewseg: usize,
    pub loop_play: bool,
    pub was_playing: bool,
    pub debug_open: bool,
    pub logs: Vec<String>,
}

impl Default for AvgExtLocal {
    fn default() -> Self {
        Self {
            view_idx: 0, last_viewseg: 0, loop_play: false, was_playing: false,
            debug_open: false, logs: Vec::new(),
        }
    }
}

/// 对应 Web `cycleView(dir)`：`VIEWS[(i + dir + len) % len]`。
pub fn cycle_view_index(cur: usize, dir: i32) -> usize {
    (cur as i32 + dir).rem_euclid(VIEW_IDS.len() as i32) as usize
}

/// 判断是否是 Alt+M 快捷键（Alt 按下，无 Ctrl/Cmd/Shift，非自动重复）。
pub fn is_alt_m(key: Key, modifiers: Modifiers) -> bool {
    key == Key::M && modifiers.alt && !modifiers.ctrl && !modifiers.command && !modifiers.shift
}

/// 循环试播判定：开启循环且上一帧或当前在播放时，到达片段末尾（>= to-1）则回到段首继续播。
pub fn should_loop_wrap(loop_on: bool, was_playing: bool, now_playing: bool, playhead: u32, range: Option<(u32, u32)>) -> bool {
    if !loop_on || (!was_playing && !now_playing) {
        return false;
    }
    match range {
        Some((from, to)) if to > from + 1 => playhead >= to.saturating_sub(1),
        _ => false,
    }
}

pub fn brief_val(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Null => "—".into(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::String(s) => {
            if s.len() > 36 { format!("{}…", &s[..s.floor_char_boundary(33)]) } else { s.clone() }
        }
        serde_json::Value::Array(a) => format!("数组 [{}]", a.len()),
        serde_json::Value::Object(o) => format!("对象 {{{}}}", o.len()),
    }
}

/// AVG 卡片快捷键（对应 Web `avg-studio/keyboard.js`）：Delete/Backspace 删除选中卡、Ctrl+D 创建副本、Alt+↑/↓ 上下移动。
/// 由 `avg::draw` 每帧调用（不依赖右侧面板是否可见）；写入全部走文档事务可 Ctrl+Z 撤销。
pub fn handle_shortcut_events(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, blocked: bool) {
    if blocked || ctx.wants_keyboard_input() || st.modal.is_some() || crate::pro::pro_quick::is_open(ctx) {
        return;
    }
    let events = ctx.input(|i| i.raw.events.clone());
    let mut action: Option<(u8, i32)> = None; // 0=delete 1=dup 2=move(dir)
    for ev in events {
        if let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = ev {
            let ctrl = modifiers.ctrl || modifiers.command;
            if !ctrl && !modifiers.alt && !modifiers.shift && matches!(key, Key::Delete | Key::Backspace) {
                action = Some((0, 0));
            } else if ctrl && !modifiers.alt && !modifiers.shift && key == Key::D {
                action = Some((1, 0));
            } else if modifiers.alt && !ctrl && !modifiers.shift && key == Key::ArrowUp {
                action = Some((2, -1));
            } else if modifiers.alt && !ctrl && !modifiers.shift && key == Key::ArrowDown {
                action = Some((2, 1));
            }
        }
    }
    let Some((kind, arg)) = action else { return };
    let doc = crate::rgldoc::RglDoc::parse(&st.rgl);
    let fi = es.avg_fr.unwrap_or(0).min(doc.fragments.len().saturating_sub(1));
    let Some(f) = doc.fragments.get(fi) else { return };
    let blks = doc.fragment_blocks(f);
    if blks.is_empty() {
        return;
    }
    let bi = es.avg_blk.unwrap_or(0).min(blks.len() - 1);
    let line = blks[bi].line;
    match kind {
        0 => crate::pro::pro_quick::shortcut_delete(ctx, st, es, crate::pro::pro_quick::MODE_AVG, line),
        1 => crate::pro::pro_quick::shortcut_duplicate(ctx, st, es, crate::pro::pro_quick::MODE_AVG, line),
        _ => { crate::pro::pro_quick::shortcut_move(ctx, st, es, crate::pro::pro_quick::MODE_AVG, line, arg); }
    }
    ctx.request_repaint();
}

/// 处理原始输入事件与循环试播推进（在 `tick_preview` 之前或之后调用均可，循环在到达段尾时回绕）。
pub fn handle_input(ui: &Ui, st: &mut AppState, es: &mut EchoUi, local: &mut AvgLocal, ext: &mut AvgExtLocal, range: Option<(u32, u32)>) {
    let events = ui.ctx().input(|i| i.raw.events.clone());
    let in_text = ui.ctx().wants_keyboard_input();
    for ev in events {
        if let egui::Event::Key { key: Key::M, pressed: true, repeat: false, modifiers, .. } = ev {
            if is_alt_m(Key::M, modifiers) {
                if in_text {
                    // 文本输入框内让位给字符输入，不抢 Alt+M
                    continue;
                }
                ext.view_idx = cycle_view_index(ext.view_idx, 1);
                ext.last_viewseg = if ext.view_idx == 1 { 1 } else { 0 };
                es.avg_viewseg = ext.last_viewseg;
                // v0.2.1：切换视图不再清空卡片库滚动位置，尽量保持当前浏览位置
                st.toast(ToastLevel::Info, &format!("卡片视图：{} · 选中与预览保持不变（Alt+M 循环切换）", VIEW_NAMES[ext.view_idx]));
            }
        } else if let egui::Event::Key { key: Key::Escape, pressed: true, .. } = ev {
            if ext.debug_open {
                ext.debug_open = false;
            }
        }
    }
    // 用户点击工具条分段按钮时同步视图下标
    if es.avg_viewseg != ext.last_viewseg {
        ext.view_idx = if es.avg_viewseg == 1 { 1 } else { 0 };
        ext.last_viewseg = es.avg_viewseg;
    }

    // 循环试播：若开启循环但当前试播已开启却停了，保持段内循环
    if ext.loop_play && local.preview_playing && !st.playing {
        st.playing = true;
    }
    ext.was_playing = st.playing && (local.preview_playing || ext.loop_play);
}

/// 每帧推进循环试播：开启循环时，当前片段播到尾则自动跳回段首继续播放。
pub fn tick_loop_preview(st: &mut AppState, local: &mut AvgLocal, ext: &mut AvgExtLocal, range: Option<(u32, u32)>) {
    if !ext.loop_play {
        ext.was_playing = false;
        return;
    }
    let reached_end = range.map(|(f, t)| t > f + 1 && st.playhead_frame >= t.saturating_sub(1)).unwrap_or(false);
    if reached_end && (st.playing || local.preview_playing || ext.was_playing) {
        if let Some((from, _)) = range {
            st.playhead_frame = from;
            st.playing = true;
            local.preview_playing = true;
            local.preview_engaged = true;
            local.preview_range = range;
            ext.was_playing = true;
        }
    } else if st.playing {
        ext.was_playing = true;
    }
}

/// 切换片段循环试播开关；开启时立即从头试播当前片段并循环。
pub fn toggle_loop_play(st: &mut AppState, local: &mut AvgLocal, ext: &mut AvgExtLocal, range: Option<(u32, u32)>) {
    ext.loop_play = !ext.loop_play;
    if ext.loop_play {
        match range {
            Some((from, to)) if to > from => {
                st.playhead_frame = from.min(st.duration_frames().saturating_sub(1));
                st.playing = true;
                local.preview_playing = true;
                local.preview_engaged = true;
                local.preview_range = Some((from, to));
                ext.was_playing = true;
                st.toast(ToastLevel::Info, "循环试播已开启：到段尾自动回到段首（再按按钮关闭）");
            }
            _ => { st.toast(ToastLevel::Warn, "当前片段没有可循环试播的画面"); }
        }
    } else {
        st.playing = false;
        local.preview_playing = false;
        st.toast(ToastLevel::Info, "循环试播已关闭");
    }
}

/// 计算中栏卡片列表区域（与 `avg.rs` 布局公式一致），用于 JSON 视图覆盖绘制。
pub fn center_list_rect(area: Rect, rx0: f32) -> Rect {
    let avail_w = area.width();
    let left_w = if avail_w >= 237.0 + 749.0 + 360.0 { 237.0 } else { 237.0_f32.min(avail_w * 0.24) };
    let cx0 = area.left() + left_w;
    let cw = (rx0 - cx0).max(80.0);
    Rect::from_min_max(Pos2::new(cx0, area.top() + 68.0), Pos2::new(cx0 + cw, area.bottom()))
}

/// JSON 视图：展示当前片段 blocks 的真实结构化 JSON（与 Web `A.view === 'json'` 对应）。
pub fn draw_json_view(ui: &mut Ui, st: &AppState, t: &Tokens, rect: Rect, frag_title: &str, lines: &[usize]) {
    let clip = rect.intersect(ui.clip_rect());
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(rect, 0.0, t.bg_app);
    let rows: Vec<serde_json::Value> = lines.iter().map(|&ln| {
        let raw = st.line_text(ln);
        let cm = mw_ui_core::cardmodel::build_card(ln, raw, st.stmt_of_line(ln), st.segment_of_line(ln));
        serde_json::json!({
            "line": ln, "kind": cm.kind_label, "speaker": cm.speaker, "text": cm.text,
            "start": cm.start, "frames": cm.frames, "raw": raw,
        })
    }).collect();
    let text = serde_json::to_string_pretty(&serde_json::json!({ "fragment": frag_title, "count": rows.len(), "blocks": rows })).unwrap_or_default();
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 10.0), Vec2::new(rect.width() - 28.0, 22.0)), &format!("JSON 视图 · {frag_title}（{} 块，Alt+M 继续切换）", lines.len()), 12.0, t.fg2, Align2::LEFT_CENTER);
    let ta_r = Rect::from_min_max(Pos2::new(rect.left() + 12.0, rect.top() + 36.0), Pos2::new(rect.right() - 12.0, rect.bottom() - 10.0));
    let mut readonly = text;
    widgets::text_area(ui, t, ta_r, "avg-json-view", &mut readonly, 11.5);
}

/// 深色调试控制台：展示真实工程变量（doc.config）、资源统计、编译诊断与运行状态日志。
pub fn draw_debug_console(ui: &mut Ui, st: &AppState, t: &Tokens, rect: Rect, ext: &mut AvgExtLocal, frag_title: &str, line_count: usize) {
    let clip = rect;
    let p = ui.painter().with_clip_rect(clip);
    let bg = Color32::from_rgb(0x16, 0x1b, 0x22);
    p.rect_filled(rect, 3.0, bg);
    p.rect_stroke(rect.shrink(0.5), 3.0, egui::Stroke::new(1.0, Color32::from_rgb(0x30, 0x36, 0x3d)));
    let fg = Color32::from_rgb(0xe6, 0xed, 0xf3);
    let dim = Color32::from_rgb(0x8b, 0x94, 0x9e);
    let acc = Color32::from_rgb(0x58, 0xa6, 0xff);

    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(rect.left() + 8.0, rect.top() + 4.0), Vec2::new(rect.width() - 60.0, 22.0)), "调试控制台", 12.0, fg, Align2::LEFT_CENTER);
    let close_r = Rect::from_min_size(Pos2::new(rect.right() - 48.0, rect.top() + 5.0), Vec2::new(40.0, 20.0));
    if widgets::button(ui, "avg-dbg-close", close_r, "关闭", BtnStyle::Ghost, t, true).clicked() { ext.debug_open = false; }

    let doc = st.doc_raw.as_ref();
    let cfg = doc.and_then(|d| d.get("config")).cloned().unwrap_or(serde_json::Value::Null);
    let mut var_lines: Vec<String> = Vec::new();
    if let Some(obj) = cfg.as_object() {
        for (k, v) in obj.iter().take(10) { var_lines.push(format!("{k} = {}", brief_val(v))); }
    }
    let mut asset_exts: std::collections::BTreeMap<String, usize> = Default::default();
    if let Some(obj) = doc.and_then(|d| d.get("media")).and_then(|m| m.as_object()) {
        for (k, v) in obj {
            let s = v.as_str().unwrap_or("");
            let extn = std::path::Path::new(if s.is_empty() { k.as_str() } else { s }).extension().and_then(|e| e.to_str()).unwrap_or("media").to_lowercase();
            *asset_exts.entry(extn).or_insert(0) += 1;
        }
    }
    let asset_txt = if asset_exts.is_empty() { "（无媒体表资源）".into() } else {
        asset_exts.iter().take(6).map(|(e, n)| format!("{e}×{n}")).collect::<Vec<_>>().join("  ")
    };
    let err_cnt = st.diagnostics.iter().filter(|d| d.severity == "error").count();
    let warn_cnt = st.diagnostics.iter().filter(|d| d.severity != "error").count();
    let mut logs = ext.logs.clone();
    logs.push(format!("[state] 编译 {} · 诊断 {}错/{}警 · {} 帧 @ {}fps", st.compile_state.label(), err_cnt, warn_cnt, st.timeline.total_frames, st.fps() as u32));
    logs.push(format!("[segment] {frag_title} · 当前段 {line_count} 块 · 播放头第 {:.2}s", st.playhead_frame as f64 / st.fps().max(1.0)));
    if !st.connection.connected() { logs.push("[cap] 离线/未连接服务端：HTTP 查询不可用".into()); }

    let lines = [
        (format!("▸ 变量 ({})", cfg.as_object().map(|o| o.len()).unwrap_or(0)), acc),
        (if var_lines.is_empty() { "  （无自定义变量）".into() } else { format!("  {}", var_lines.join("\n  ")) }, fg),
        ("▸ 资源".into(), acc),
        (format!("  {asset_txt}"), fg),
        ("▸ 日志 / state · compile · project · cap".into(), acc),
        (logs.iter().rev().take(6).rev().map(|l| format!("  {l}")).collect::<Vec<_>>().join("\n"), dim),
    ];
    let mut ly = rect.top() + 30.0;
    for (txt, c) in lines {
        let h = txt.matches('\n').count() as f32 * 14.0 + 18.0;
        let lr = Rect::from_min_size(Pos2::new(rect.left() + 8.0, ly), Vec2::new(rect.width() - 16.0, h));
        widgets::draw_text(ui, clip, lr, &txt, 11.0, c, Align2::LEFT_TOP);
        ly += h + 2.0;
        if ly > rect.bottom() - 16.0 { break; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycle_view_wraps_forward_like_web_cycle_view() {
        assert_eq!(cycle_view_index(0, 1), 1);
        assert_eq!(cycle_view_index(1, 1), 2);
        assert_eq!(cycle_view_index(2, 1), 0);
        assert_eq!(cycle_view_index(0, -1), 2);
        assert_eq!(VIEW_NAMES[cycle_view_index(2, 1)], "卡片");
    }

    #[test]
    fn alt_m_requires_plain_alt_and_loop_wrap_checks_range() {
        assert!(is_alt_m(Key::M, Modifiers::ALT));
        assert!(!is_alt_m(Key::M, Modifiers::NONE));
        assert!(!is_alt_m(Key::M, Modifiers { alt: true, ctrl: true, ..Default::default() }));
        assert!(!is_alt_m(Key::N, Modifiers::ALT));
        assert!(should_loop_wrap(true, true, true, 99, Some((10, 100))));
        assert!(!should_loop_wrap(true, true, true, 50, Some((10, 100))));
        assert!(!should_loop_wrap(false, true, true, 99, Some((10, 100))));
    }

    #[test]
    fn brief_val_summarizes_real_values() {
        assert_eq!(brief_val(&serde_json::json!([1, 2, 3])), "数组 [3]");
        assert_eq!(brief_val(&serde_json::json!({"a":1})), "对象 {1}");
        assert_eq!(brief_val(&serde_json::json!("ok")), "ok");
    }
}
