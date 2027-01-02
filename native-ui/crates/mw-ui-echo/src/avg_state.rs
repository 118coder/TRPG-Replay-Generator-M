//! AVG 页内模块私有状态（用 `widgets::load_state` / `save_state` 持久于 egui 内存，不改共享 `uistate.rs`）。
//! 同时放纯逻辑动作（片段切换、源码行提交、复制/粘贴/副本、试播开关），方便无头测试与页面复用。

use super::avg_insert;
use mw_ui_core::cardmodel::fmt_time;
use mw_ui_core::state::{AppState, ToastLevel};

#[derive(Clone, Debug, Default)]
pub struct SourceEdit {
    pub line: usize,
    pub rev: u64,
    pub buf: String,
    pub dirty: bool,
}

#[derive(Clone, Debug)]
pub struct AvgLocal {
    pub insert_open: bool,
    pub more_open: bool,
    pub trans_open: bool,
    pub card_menu: Option<usize>,
    pub menu_anchor: Option<usize>,
    pub preview_playing: bool,
    pub preview_engaged: bool,
    pub preview_range: Option<(u32, u32)>,
    pub follow_line: usize,
    pub last_sel_line: usize,
    pub src_edits: Vec<SourceEdit>,
    pub insp_buf_line: usize,
    pub insp_buf_rev: u64,
    pub insp_buf: String,
    pub insp_dirty: bool,
    pub insp_line_snapshot: String,
    pub collapsed_ch: Vec<usize>,
    pub pending_enter_insp: bool,
    /// 右侧检查器滚动位置（v0.2.1：切换检查对象/切模式再回来都保留，不重置回顶部）
    pub insp_scroll: f32,
    /// 「定位剧本位置」高亮的源码行（1-based，0=无）
    pub locate_line: usize,
}

impl Default for AvgLocal {
    fn default() -> Self {
        Self {
            insert_open: false,
            more_open: false,
            trans_open: false,
            card_menu: None,
            menu_anchor: None,
            preview_playing: false,
            preview_engaged: false,
            preview_range: None,
            follow_line: 0,
            last_sel_line: usize::MAX,
            src_edits: Vec::new(),
            insp_buf_line: 0,
            insp_buf_rev: u64::MAX,
            insp_buf: String::new(),
            insp_dirty: false,
            insp_line_snapshot: String::new(),
            collapsed_ch: Vec::new(),
            pending_enter_insp: false,
            insp_scroll: 0.0,
            locate_line: 0,
        }
    }
}

/// 选中片段（页签 + 页内卡片 + 滚动位置 + 该片段首块）。
pub fn select_fragment(es: &mut crate::uistate::EchoUi, st: &mut AppState, frag_idx: usize, start_line1: usize) {
    // 点击当前已打开片段时保留卡片库滚动位置（Web renderTabs same=true 保留 scrollTop）
    let same_frag = es.avg_fr == Some(frag_idx);
    es.avg_fr = Some(frag_idx);
    if !es.avg_tabs.contains(&frag_idx) {
        es.avg_tabs.push(frag_idx);
    }
    es.avg_blk = Some(0);
    if !same_frag {
        es.avg_scroll = 0.0;
    }
    if start_line1 > 0 {
        st.selection_line = start_line1 - 1;
        if let Some(st_info) = st.stmt_of_line(start_line1) {
            st.playhead_frame = st_info.start;
        }
    }
}

/// 源码视图：某行当前输入缓冲（不存在则按 showzh 显示值初始化）。
pub fn src_buf<'a>(local: &'a mut AvgLocal, line: usize, raw: &str, rev: u64) -> &'a mut String {
    let pos = local.src_edits.iter().position(|e| e.line == line);
    let idx = match pos {
        Some(i) if local.src_edits[i].rev == rev || local.src_edits[i].dirty => i,
        Some(i) => {
            local.src_edits[i] = SourceEdit { line, rev, buf: mw_ui_core::showzh::show_line(raw), dirty: false };
            i
        }
        None => {
            local.src_edits.push(SourceEdit { line, rev, buf: mw_ui_core::showzh::show_line(raw), dirty: false });
            local.src_edits.len() - 1
        }
    };
    &mut local.src_edits[idx].buf
}

pub fn src_dirty_or_raw(local: &AvgLocal, line: usize, raw: &str) -> String {
    local.src_edits.iter().find(|e| e.line == line).filter(|e| e.dirty).map(|e| e.buf.clone()).unwrap_or_else(|| mw_ui_core::showzh::show_line(raw))
}

/// 提交源码视图某一行（中文指令自动转英文后写回）。
pub fn commit_source_line(local: &mut AvgLocal, st: &mut AppState, line: usize) -> bool {
    let Some(e) = local.src_edits.iter_mut().find(|e| e.line == line) else { return false };
    if !e.dirty {
        return false;
    }
    e.dirty = false;
    let raw_back = super::avg_zh::read_line(e.buf.trim_end_matches('\r'));
    let changed = avg_insert::replace_line(st, line, &raw_back, "编辑源码");
    if changed {
        e.rev = st.text_revision;
        st.toast(ToastLevel::Success, &format!("已写回第 {} 行源码", line));
    }
    changed
}

pub fn commit_insp(local: &mut AvgLocal, st: &mut AppState, line: usize) -> bool {
    if !local.insp_dirty || line == 0 {
        return false;
    }
    let raw_back = super::avg_zh::read_line(local.insp_buf.trim_end_matches('\r'));
    let changed = avg_insert::replace_line(st, line, &raw_back, "编辑指令");
    local.insp_dirty = false;
    if changed {
        local.insp_buf_rev = st.text_revision;
        local.insp_line_snapshot = st.line_text(line).to_string();
        st.selection_line = line - 1;
    }
    changed
}

/// 试播当前本段范围（与 Web `activeSegmentRange` 同源：片段内 frames>0 的 segments 最小 start / 最大 end）。
pub fn fragment_range(st: &AppState, frag_start: usize, frag_end: usize) -> Option<(u32, u32)> {
    let mut from = u32::MAX;
    let mut to = 0u32;
    for s in &st.segments {
        if s.frames > 0 && s.line >= frag_start && s.line <= frag_end {
            from = from.min(s.start_frame);
            to = to.max(s.end_frame);
        }
    }
    if from <= to && to > 0 {
        Some((from, to))
    } else {
        None
    }
}

/// 预览条右侧总时长显示（`fmt_time(max(from, to-1), fps)`，与 Web `updatePreviewTime` 一致 → 开场 `00:03.30`）。
pub fn preview_end_clock(st: &AppState, range: Option<(u32, u32)>) -> String {
    let fps = st.fps();
    match range {
        Some((from, to)) if to > from => fmt_time((to - 1).max(from) as f64, fps),
        _ => fmt_time(0.0, fps),
    }
}

/// 切换试播开关（只播当前片段，到尾自动停）。
pub fn toggle_preview(local: &mut AvgLocal, st: &mut AppState, range: Option<(u32, u32)>) -> bool {
    if local.preview_playing && st.playing {
        local.preview_playing = false;
        st.playing = false;
        return false;
    }
    let Some((from, to)) = range else {
        st.toast(ToastLevel::Warn, "当前本段没有可播放的画面");
        return false;
    };
    if to <= from {
        st.toast(ToastLevel::Warn, "当前本段没有可播放的画面");
        return false;
    }
    st.playhead_frame = from.min(st.duration_frames().saturating_sub(1));
    st.playing = true;
    local.preview_playing = true;
    local.preview_engaged = true;
    local.preview_range = Some((from, to));
    true
}

/// 每帧推进试播：到片段末尾自动停止在该段最后一帧（对应 Web `tick` 回调里的停播逻辑）。
pub fn tick_preview(local: &mut AvgLocal, st: &mut AppState, range: Option<(u32, u32)>) {
    if !local.preview_playing {
        return;
    }
    if !st.playing {
        local.preview_playing = false;
        return;
    }
    if let Some((from, to)) = local.preview_range.or(range) {
        if st.playhead_frame >= to {
            st.playhead_frame = to.saturating_sub(1).max(from);
            st.playing = false;
            local.preview_playing = false;
        }
    }
}

pub fn copy_props(local: &mut AvgLocal, es: &mut crate::uistate::EchoUi, st: &mut AppState, line: usize) -> bool {
    let raw = st.line_text(line).to_string();
    if raw.is_empty() && line == 0 {
        return false;
    }
    es.avg_clip = raw.clone();
    local.insp_line_snapshot = raw;
    st.toast(ToastLevel::Success, &format!("已复制第 {} 行属性", line));
    true
}

pub fn paste_props(es: &mut crate::uistate::EchoUi, st: &mut AppState, line: usize) -> bool {
    if es.avg_clip.is_empty() {
        st.toast(ToastLevel::Warn, "剪贴板为空：先复制一个块的属性");
        return false;
    }
    if line == 0 {
        return false;
    }
    let clip = es.avg_clip.clone();
    let ok = avg_insert::replace_line(st, line, &clip, "粘贴属性");
    if ok {
        st.selection_line = line - 1;
        st.toast(ToastLevel::Success, &format!("已粘贴属性到第 {} 行", line));
    } else {
        st.toast(ToastLevel::Info, "当前行与剪贴板内容相同");
    }
    ok
}

/// 在当前行下方创建一行相同 `raw` 的副本，并选中副本行（返回副本 1-based 行号）。
pub fn duplicate_line(es: &mut crate::uistate::EchoUi, st: &mut AppState, line: usize, blocks_lines: &[usize]) -> Option<usize> {
    if line == 0 {
        return None;
    }
    let raw = st.line_text(line).to_string();
    let new_line = avg_insert::insert_after(st, line, &raw, "创建副本");
    st.selection_line = new_line - 1;
    // 在 blocks_lines 中查找插入位置后紧邻的块下标
    let blk_idx = blocks_lines.iter().position(|&l| l > line).unwrap_or(blocks_lines.len());
    es.avg_blk = Some(blk_idx);
    st.toast(ToastLevel::Success, &format!("已创建副本（第 {} 行）", new_line));
    Some(new_line)
}
