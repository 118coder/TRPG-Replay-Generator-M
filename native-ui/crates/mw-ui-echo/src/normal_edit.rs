//! 普通模式增量交互模块（由 `normal.rs` 通过 `#[path = "normal_edit.rs"] mod normal_edit;` 引入）：
//! - 剧本页深色可编辑代码区（语法高亮 layouter + 行号 + 0.6s 防抖提交 + Ctrl+Enter 立即提交 + 编辑开关）
//! - 右侧 13 项工具条（`rgl-editor.js` 的 `railGroups` 完全同源顺序）+ 对应真实动作与功能浮层
//! - 查找替换条、角色总表视图、找回素材面板、角色右侧属性面板（排序/复制/粘贴/新增差分）
//! - 差分立绘纹理多路径兜底加载（不依赖 cwd）

use crate::model;
use crate::uistate::EchoUi;
use crate::widgets::{self, BtnStyle};
use egui::{Align2, Color32, FontFamily, Key, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Ui, Vec2};
use mw_ui_core::state::{AppState, ExportFormat, Modal, ToastLevel};
use mw_ui_core::tokens::Tokens;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

#[path = "normal_ops.rs"]
pub mod ops;

#[derive(Clone, PartialEq)]
pub struct NormalLocal {
    pub script_edit: bool,
    pub rgl_edit: String,
    pub rgl_edit_dirty_at: Option<f64>,
    pub find_open: bool,
    pub find_q: String,
    pub replace_q: String,
    pub find_idx: usize,
    /// 当前打开的浮层面板："" | "templates" | "dialogue" | "magic" | "import" | "relocate"
    pub panel: String,
    pub panel_input: String,
    pub asset_clip: String, // 差分复制/粘贴剪贴板（TSV 行）
    pub char_sel_sub: String,
    pub char_sort_buf: String,
    pub new_char_popup: bool,
    pub new_char_name: String,
}

impl Default for NormalLocal {
    fn default() -> Self {
        Self {
            script_edit: true,
            rgl_edit: String::new(),
            rgl_edit_dirty_at: None,
            find_open: false,
            find_q: String::new(),
            replace_q: String::new(),
            find_idx: 0,
            panel: String::new(),
            panel_input: String::new(),
            asset_clip: String::new(),
            char_sel_sub: String::new(),
            char_sort_buf: String::new(),
            new_char_popup: false,
            new_char_name: String::new(),
        }
    }
}

const NL_KEY: &str = "normal_local_ext_v1";

pub fn load_local(ui: &Ui) -> NormalLocal {
    widgets::load_state(ui, NL_KEY, NormalLocal::default)
}

pub fn save_local(ui: &Ui, loc: NormalLocal) {
    widgets::save_state(ui, NL_KEY, loc);
}

// ============================ 深色代码语法高亮 ============================

/// 绘制深色可编辑代码区 + 左侧行号栏（自管滚动，行号与源码逐行对齐）。
/// 返回 `(是否修改, 当前滚动偏移)`。
pub fn draw_dark_code_editor(ui: &mut Ui, rect: Rect, text: &mut String, read_only: bool, sel_line: usize, diag_lines: &[usize], search_q: &str) -> (bool, f32) {
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, 0.0, Color32::from_rgb(0x22, 0x22, 0x22));
    let gutter_w = 50.0_f32;
    let code_rect = Rect::from_min_max(Pos2::new(rect.left() + gutter_w, rect.top()), rect.max);
    let fid = egui::FontId::new(13.0, FontFamily::Monospace);
    let lh = ui.fonts(|f| f.row_height(&fid)).max(18.0);
    let nlines = text.split('\n').count();
    let content_h = nlines as f32 * lh + 12.0;
    let st_id = egui::Id::new("wb-rgl-scroll-off");
    let mut scroll_off: f32 = ui.ctx().data(|d| d.get_temp(st_id)).unwrap_or(0.0);
    if ui.rect_contains_pointer(rect) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.01 {
            scroll_off -= dy;
        }
        if ui.input(|i| i.key_pressed(Key::PageDown)) {
            scroll_off += rect.height() * 0.8;
        }
        if ui.input(|i| i.key_pressed(Key::PageUp)) {
            scroll_off -= rect.height() * 0.8;
        }
    }
    let max_off = (content_h - code_rect.height()).max(0.0);
    scroll_off = scroll_off.clamp(0.0, max_off);
    ui.ctx().data_mut(|d| d.insert_temp(st_id, scroll_off));

    let inner_h = (content_h + code_rect.height()).max(code_rect.height());
    let inner_rect = Rect::from_min_size(Pos2::new(code_rect.left() + 8.0, code_rect.top() - scroll_off), Vec2::new((code_rect.width() - 24.0).max(80.0), inner_h));
    let mut changed = false;
    let mut layouter = |ui: &Ui, s: &str, _w: f32| -> std::sync::Arc<egui::Galley> {
        ui.painter().layout_job(highlight_job_unwrapped(s, lh))
    };
    ui.allocate_ui_at_rect(inner_rect, |ui| {
        ui.set_clip_rect(code_rect);
        ui.visuals_mut().override_text_color = Some(Color32::from_rgb(0xee, 0xee, 0xee));
        ui.visuals_mut().selection.bg_fill = Color32::from_rgb(0x2b, 0x5b, 0x84);
        let vis = ui.visuals_mut();
        vis.widgets.noninteractive.bg_stroke = Stroke::NONE;
        vis.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
        vis.widgets.inactive.bg_stroke = Stroke::NONE;
        vis.widgets.inactive.bg_fill = Color32::TRANSPARENT;
        vis.widgets.hovered.bg_stroke = Stroke::NONE;
        vis.widgets.hovered.bg_fill = Color32::TRANSPARENT;
        vis.widgets.active.bg_stroke = Stroke::NONE;
        vis.widgets.active.bg_fill = Color32::TRANSPARENT;
        let out = ui.add(
            egui::TextEdit::multiline(text)
                .id(egui::Id::new("wb-rgl-dark-editor"))
                .frame(false)
                .font(fid.clone())
                .desired_width(inner_rect.width())
                .desired_rows(nlines.max(1))
                .layouter(&mut layouter)
                .margin(egui::Margin::ZERO)
                .clip_text(false)
                .interactive(!read_only),
        );
        changed = out.changed();
    });
    // 选中行背景条
    let sel_y = code_rect.top() - scroll_off + sel_line as f32 * lh;
    if sel_y + lh > code_rect.top() && sel_y < code_rect.bottom() {
        ui.painter().with_clip_rect(code_rect).rect_filled(Rect::from_min_max(Pos2::new(code_rect.left(), sel_y), Pos2::new(code_rect.right(), sel_y + lh)), 0.0, Color32::from_rgba_unmultiplied(0x4a, 0x6a, 0x8a, 45));
    }
    // 行号栏
    let gp = ui.painter().with_clip_rect(rect);
    gp.rect_filled(Rect::from_min_size(rect.min, Vec2::new(gutter_w, rect.height())), 0.0, Color32::from_rgb(0x26, 0x26, 0x26));
    gp.line_segment([Pos2::new(code_rect.left() - 0.5, rect.top()), Pos2::new(code_rect.left() - 0.5, rect.bottom())], Stroke::new(1.0, Color32::from_rgb(0x3e, 0x3d, 0x40)));
    let q = search_q.trim().to_lowercase();
    for (i, ltxt) in text.split('\n').enumerate() {
        let yy = code_rect.top() - scroll_off + i as f32 * lh;
        if yy + lh < rect.top() || yy > rect.bottom() {
            continue;
        }
        let is_sel = i == sel_line;
        if is_sel {
            gp.rect_filled(Rect::from_min_max(Pos2::new(rect.left(), yy), Pos2::new(gutter_w, yy + lh)), 0.0, Color32::from_rgb(0x33, 0x3d, 0x4a));
        }
        if diag_lines.contains(&(i + 1)) {
            gp.circle_filled(Pos2::new(rect.left() + 9.0, yy + lh * 0.5), 3.5, Color32::from_rgb(0xe0, 0x4b, 0x4b));
        }
        if !q.is_empty() && ltxt.to_lowercase().contains(&q) {
            gp.rect_filled(Rect::from_min_size(Pos2::new(rect.left() + 3.0, yy + 1.0), Vec2::new(gutter_w - 5.0, lh - 2.0)), 2.0, Color32::from_rgba_unmultiplied(0xe0, 0xa0, 0x30, 70));
        }
        widgets::draw_text(ui, rect, Rect::from_min_max(Pos2::new(rect.left(), yy), Pos2::new(rect.left() + gutter_w - 8.0, yy + lh)), &(i + 1).to_string(), 11.5, if is_sel { Color32::WHITE } else { Color32::from_rgb(0x9a, 0x9a, 0x9a) }, Align2::RIGHT_CENTER);
    }
    if max_off > 0.5 {
        let tr = Rect::from_min_max(Pos2::new(rect.right() - 8.0, rect.top()), Pos2::new(rect.right() - 3.0, rect.bottom()));
        gp.rect_filled(tr, 2.0, Color32::from_rgb(0x33, 0x33, 0x33));
        let th = (rect.height() / content_h * rect.height()).max(24.0);
        let ty = rect.top() + (scroll_off / max_off.max(1.0)) * (rect.height() - th);
        gp.rect_filled(Rect::from_min_size(Pos2::new(tr.left(), ty), Vec2::new(tr.width(), th)), 2.0, Color32::from_rgb(0x66, 0x66, 0x66));
    }
    (changed, scroll_off)
}

fn highlight_job_unwrapped(text: &str, lh: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    job.wrap.break_anywhere = false;
    let fid = egui::FontId::new(13.0, FontFamily::Monospace);
    let fmt_base = egui::TextFormat { font_id: fid.clone(), color: Color32::from_rgb(0xee, 0xee, 0xee), line_height: Some(lh), ..Default::default() };
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            job.append("\n", 0.0, fmt_base.clone());
        }
        let t = line.trim_start();
        let col = if t.starts_with('#') {
            Color32::from_rgb(0x9e, 0x9e, 0x9e)
        } else if t.starts_with('<') || t.starts_with('@') {
            Color32::from_rgb(0xc1, 0x88, 0xe9)
        } else if t.starts_with('[') {
            Color32::from_rgb(0x9c, 0xdc, 0xfe)
        } else {
            Color32::from_rgb(0xee, 0xee, 0xee)
        };
        if t.starts_with('[') {
            if let Some(rb) = line.find(']') {
                let rb_end = (rb + 1 + if line.as_bytes().get(rb + 1) == Some(&b':') { 1 } else { 0 }).min(line.len());
                job.append(&line[..rb_end], 0.0, egui::TextFormat { color: col, ..fmt_base.clone() });
                job.append(&line[rb_end..], 0.0, fmt_base.clone());
                continue;
            }
        }
        job.append(line, 0.0, egui::TextFormat { color: col, ..fmt_base.clone() });
    }
    job
}

// ============================ 13 项右侧工具条（与 rgl-editor.js railGroups 完全一致）============================

pub const RAIL_ITEMS: [(&str, &str, &str); 13] = [
    ("save", "save", "保存工程 (Ctrl+S)"),
    ("undo", "undo", "撤销 (Ctrl+Z)"),
    ("redo", "redo", "重做 (Ctrl+Y / Ctrl+Shift+Z)"),
    ("find", "search", "查找与替换 (Ctrl+F)"),
    ("templates", "sparkle", "演出组合模板"),
    ("dialogue", "duet", "多人互动编排"),
    ("preview", "play", "播放预览 / 停止"),
    ("magic", "sliders-horizontal", "音效魔术与节奏音"),
    ("exportpr", "cut-list", "导出 PR 工程（XML）"),
    ("exportvideo", "film", "导出视频"),
    ("asteriskAdd", "star-add", "添加语音合成星标 {*}"),
    ("asteriskDel", "star-remove", "移除语音合成星标"),
    ("intelImport", "import", "智能导入剧本"),
];

/// 把星标 {*} 加到有说话人的对白行尾（幂等：已有 {*} 不加）。
pub fn add_asterisk_to_rgl(rgl: &str) -> (String, usize) {
    let mut n = 0usize;
    let out: Vec<String> = rgl.split('\n').map(|line| {
        let t = line.trim_start();
        if t.starts_with('[') && line.contains(']') && !line.contains("{*}") {
            let after = line.split_once(']').map(|(_, r)| r.trim_start()).unwrap_or("");
            if after.starts_with(':') || after.starts_with('：') {
                let body = after.trim_start_matches([':', '：']).trim();
                if !body.is_empty() {
                    n += 1;
                    return format!("{line}{{*}}");
                }
            }
        }
        line.to_string()
    }).collect();
    (out.join("\n"), n)
}

/// 移除全部语音合成星标，返回 `(新文本, 移除数)`。
pub fn remove_asterisk_from_rgl(rgl: &str) -> (String, usize) {
    let mut n = 0usize;
    let mut out = String::new();
    let mut rest = rgl;
    while let Some(pos) = rest.find("{*") {
        if let Some(close) = rest[pos..].find('}') {
            let end = pos + close + 1;
            out.push_str(&rest[..pos]);
            n += 1;
            rest = &rest[end..];
        } else {
            break;
        }
    }
    out.push_str(rest);
    (out, n)
}

/// 执行工具条动作（同时供测试调用）。
pub fn run_rail_action(act: &str, st: &mut AppState, loc: &mut NormalLocal) {
    match act {
        "save" => {
            loc.rgl_edit_dirty_at = None;
            if loc.rgl_edit != st.rgl && st.has_project() {
                st.set_script(loc.rgl_edit.clone(), "编辑剧本", true);
            }
            st.save_project();
        }
        "undo" => {
            st.undo();
            loc.rgl_edit = st.rgl.clone();
            loc.rgl_edit_dirty_at = None;
        }
        "redo" => {
            st.redo();
            loc.rgl_edit = st.rgl.clone();
            loc.rgl_edit_dirty_at = None;
        }
        "find" => {
            st.show_search = true;
            loc.find_open = true;
        }
        "templates" => {
            loc.panel = if loc.panel == "templates" { String::new() } else { "templates".into() };
            loc.panel_input = "<background>:bg_street\n<BGM>:音乐_雪夜\n[小白]:这是模板插入的台词。".into();
        }
        "dialogue" => {
            loc.panel = if loc.panel == "dialogue" { String::new() } else { "dialogue".into() };
            loc.panel_input = "[小白,小黑]:我去看一眼。".into();
        }
        "preview" => {
            st.playing = !st.playing;
            if st.playing {
                st.toast(ToastLevel::Info, "已开始播放预览（右侧舞台/状态栏查看播放状态）");
            } else {
                st.toast(ToastLevel::Info, "已暂停预览");
            }
        }
        "magic" => {
            loc.panel = if loc.panel == "magic" { String::new() } else { "magic".into() };
            loc.panel_input = "[小白]:有人敲门。{音效_门;*2}{音效_翻页;8}".into();
        }
        "exportpr" => {
            st.export_format = ExportFormat::Xml;
            st.modal = Some(Modal::Export);
        }
        "exportvideo" => {
            st.export_format = ExportFormat::Video;
            st.modal = Some(Modal::Export);
        }
        "asteriskAdd" => {
            let base = if loc.rgl_edit.is_empty() { &st.rgl } else { &loc.rgl_edit };
            let (next, n) = add_asterisk_to_rgl(base);
            loc.rgl_edit = next.clone();
            loc.rgl_edit_dirty_at = None;
            st.set_script(next, "添加语音合成星标", true);
            st.toast(if n > 0 { ToastLevel::Success } else { ToastLevel::Info }, &format!("已添加语音合成星标 {n} 个"));
        }
        "asteriskDel" => {
            let base = if loc.rgl_edit.is_empty() { &st.rgl } else { &loc.rgl_edit };
            let (next, n) = remove_asterisk_from_rgl(base);
            loc.rgl_edit = next.clone();
            loc.rgl_edit_dirty_at = None;
            st.set_script(next, "移除语音合成星标", true);
            st.toast(if n > 0 { ToastLevel::Success } else { ToastLevel::Info }, &format!("已移除星标 {n} 个"));
        }
        "intelImport" => {
            loc.panel = if loc.panel == "import" { String::new() } else { "import".into() };
        }
        _ => {}
    }
}

/// 绘制右侧 38px 竖直工具条（含分组分隔线、preview 高亮），返回点击的 action。
pub fn draw_rail(ui: &mut Ui, rail: Rect, st: &AppState) -> Option<&'static str> {
    let p = ui.painter().with_clip_rect(rail);
    p.rect_filled(rail, 0.0, Color32::from_rgb(0x2c, 0x2c, 0x2e));
    p.line_segment([Pos2::new(rail.left() + 0.5, rail.top()), Pos2::new(rail.left() + 0.5, rail.bottom())], Stroke::new(1.0, Color32::from_rgb(0x4a, 0x4a, 0x4e)));
    // 分组边界：3（find 后）, 7（magic 后）, 9（exportvideo 后）
    let sep_after = [3usize, 7, 9];
    let mut y = rail.top() + 8.0;
    let mut out = None;
    for (i, (act, icon_name, tip)) in RAIL_ITEMS.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(rail.left() + 4.0, y), Vec2::new(rail.width() - 8.0, 30.0));
        let resp = ui.interact(r, ui.id().with(("wb-rail", act)), Sense::click()).on_hover_text(*tip);
        let active_play = *act == "preview" && st.playing;
        if resp.hovered() || active_play {
            let bg = if active_play { Color32::from_rgba_unmultiplied(0x4c, 0xb4, 0xe8, 50) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 32) };
            ui.painter().with_clip_rect(rail).rect_filled(r, 3.0, bg);
        }
        let icon_col = if active_play { Color32::from_rgb(0x6c, 0xd4, 0xff) } else { Color32::from_rgb(0xdd, 0xdd, 0xdd) };
        crate::svgicon::draw(&ui.painter().with_clip_rect(rail), Rect::from_center_size(r.center(), Vec2::splat(18.0)), icon_name, icon_col, 1.85);
        if resp.clicked() {
            out = Some(*act);
        }
        y += 34.0;
        if sep_after.contains(&(i + 1)) {
            ui.painter().with_clip_rect(rail).line_segment([Pos2::new(rail.left() + 7.0, y - 1.0), Pos2::new(rail.right() - 7.0, y - 1.0)], Stroke::new(1.0, Color32::from_rgb(0x4a, 0x4a, 0x4e)));
            y += 7.0;
        }
    }
    let _ = st;
    out
}

/// 绘制查找/替换浮条（悬浮在代码区顶部右侧），并执行查找跳转/替换写回。
pub fn draw_find_bar(ui: &mut Ui, st: &mut AppState, t: &Tokens, loc: &mut NormalLocal, body_rect: Rect) {
    if !loc.find_open {
        return;
    }
    let w = 500.0_f32.min(body_rect.width() - 80.0).max(280.0);
    let r = Rect::from_min_size(Pos2::new(body_rect.right() - w - 16.0, body_rect.top() + 40.0), Vec2::new(w, 76.0));
    let p = ui.painter();
    p.rect_filled(r, 4.0, Color32::from_rgb(0x2d, 0x2d, 0x32));
    p.rect_stroke(r, egui::Rounding::same(4.0), Stroke::new(1.0, Color32::from_rgb(0x5a, 0x5a, 0x64)));
    widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(r.left() + 10.0, r.top() + 8.0), Vec2::new(180.0, 26.0)), "wb-find-q", &mut loc.find_q, "查找…");
    let matches: Vec<usize> = loc.rgl_edit.split('\n').enumerate().filter(|(_, l)| !loc.find_q.is_empty() && l.to_lowercase().contains(&loc.find_q.to_lowercase())).map(|(i, _)| i).collect();
    widgets::draw_text(ui, r, Rect::from_min_size(Pos2::new(r.left() + 198.0, r.top() + 8.0), Vec2::new(86.0, 26.0)), &format!("{}/{} 处", if matches.is_empty() { 0 } else { loc.find_idx.min(matches.len() - 1) + 1 }, matches.len()), 11.0, Color32::from_rgb(0xcc, 0xcc, 0xcc), Align2::LEFT_CENTER);
    let next_r = Rect::from_min_size(Pos2::new(r.left() + 288.0, r.top() + 8.0), Vec2::new(62.0, 26.0));
    if widgets::button_ex(ui, "wb-find-next", next_r, "下一个", BtnStyle::Secondary, t, !matches.is_empty(), Some(11.0)).clicked() {
        loc.find_idx = (loc.find_idx + 1) % matches.len().max(1);
        if let Some(&ln) = matches.get(loc.find_idx) {
            st.select_line(ln);
        }
    }
    let close_r = Rect::from_min_size(Pos2::new(r.right() - 38.0, r.top() + 8.0), Vec2::new(30.0, 26.0));
    if widgets::button_ex(ui, "wb-find-close", close_r, "×", BtnStyle::Ghost, t, true, Some(13.0)).clicked() {
        loc.find_open = false;
        st.show_search = false;
    }
    widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(r.left() + 10.0, r.top() + 42.0), Vec2::new(180.0, 26.0)), "wb-rep-q", &mut loc.replace_q, "替换为…");
    let rep_all = Rect::from_min_size(Pos2::new(r.left() + 198.0, r.top() + 42.0), Vec2::new(96.0, 26.0));
    if widgets::button_ex(ui, "wb-rep-all", rep_all, "全部替换", BtnStyle::Primary, t, !loc.find_q.is_empty(), Some(11.0)).clicked() && !loc.find_q.is_empty() {
        let next = loc.rgl_edit.replace(&loc.find_q, &loc.replace_q);
        let cnt = loc.rgl_edit.matches(&loc.find_q).count();
        loc.rgl_edit = next.clone();
        loc.rgl_edit_dirty_at = None;
        st.set_script(next, "查找替换", true);
        st.toast(ToastLevel::Success, &format!("已替换 {cnt} 处"));
    }
}

/// 居中浮层面板（找回素材 / 演出模板 / 智能导入 等共用外框）。返回 (关闭, 确认, 矩形内部区域)。
pub fn modal_frame(ui: &mut Ui, t: &Tokens, full: Rect, title: &str, id_key: &str, w: f32, h: f32) -> (bool, bool, Rect, Rect) {
    let p = ui.painter();
    p.rect_filled(full, 0.0, t.scrim);
    let br = Rect::from_center_size(full.center(), Vec2::new(w.min(full.width() - 32.0), h.min(full.height() - 32.0)));
    p.rect_filled(br, 3.0, t.bg_raised);
    p.rect_stroke(br.shrink(0.5), egui::Rounding::same(3.0), Stroke::new(1.0, t.line1));
    let head = Rect::from_min_max(br.min, Pos2::new(br.right(), br.top() + 40.0));
    widgets::draw_bold(ui, br, Rect::from_min_max(Pos2::new(br.left() + 16.0, head.top()), Pos2::new(br.right() - 40.0, head.bottom())), title, 14.5, t.fg1, Align2::LEFT_CENTER);
    let close = Rect::from_min_size(Pos2::new(br.right() - 34.0, br.top() + 9.0), Vec2::splat(22.0));
    let close_hit = widgets::button_ex(ui, ("nmodal-close", id_key), close, "×", BtnStyle::Icon, t, true, Some(14.0)).clicked();
    let body = Rect::from_min_max(Pos2::new(br.left() + 16.0, head.bottom() + 10.0), Pos2::new(br.right() - 16.0, br.bottom() - 52.0));
    let foot = Rect::from_min_max(Pos2::new(br.left() + 16.0, br.bottom() - 46.0), Pos2::new(br.right() - 16.0, br.bottom() - 10.0));
    (close_hit, false, body, foot)
}

pub fn draw_relocate_modal(ui: &mut Ui, st: &mut AppState, t: &Tokens, full: Rect, loc: &mut NormalLocal) {
    let media_txt = st.doc_raw.as_ref().and_then(|d| d["media"].as_str()).unwrap_or("");
    let missing = ops::scan_missing_assets(&st.rgl, media_txt);
    let (close, _, body, foot) = modal_frame(ui, t, full, "找回素材 · 素材重定位", "relocate", 640.0, 480.0);
    if close {
        loc.panel.clear();
        return;
    }
    widgets::draw_wrapped(ui, body, body.min, body.width(), "扫描当前剧本引用但未在媒体库定义的立绘、背景、音乐与音效。点击「补入定义」会把模板行追加到 doc.media，随后可在右侧面板改文件路径。", 12.0, t.fg2, 18.0);
    let list = Rect::from_min_max(Pos2::new(body.left(), body.top() + 48.0), body.max);
    if missing.is_empty() {
        widgets::draw_text(ui, body, Rect::from_min_size(Pos2::new(list.left(), list.top() + 12.0), Vec2::new(list.width(), 26.0)), "没有发现缺失的素材引用 ✓（所有 <立绘>/<背景>/<BGM>/音效 均已在媒体库定义）", 12.5, t.ok_ink, Align2::LEFT_CENTER);
    } else {
        for (i, m) in missing.iter().take(20).enumerate() {
            let r = Rect::from_min_size(Pos2::new(list.left(), list.top() + i as f32 * 30.0), Vec2::new(list.width(), 26.0));
            if r.bottom() > list.bottom() {
                break;
            }
            widgets::draw_text(ui, body, r.shrink2(Vec2::new(6.0, 0.0)), &format!("[{}]  {}  →  {}", m.kind, m.name, m.suggested_path), 11.5, t.fg1, Align2::LEFT_CENTER);
        }
    }
    let cancel_r = Rect::from_min_size(Pos2::new(foot.right() - 230.0, foot.top() + 4.0), Vec2::new(100.0, 28.0));
    if widgets::button_ex(ui, "reloc-cancel", cancel_r, "关闭", BtnStyle::Secondary, t, true, Some(12.0)).clicked() {
        loc.panel.clear();
    }
    let ok_r = Rect::from_min_size(Pos2::new(foot.right() - 120.0, foot.top() + 4.0), Vec2::new(120.0, 28.0));
    if widgets::button_ex(ui, "reloc-apply", ok_r, &format!("补入全部（{} 项）", missing.len()), BtnStyle::Primary, t, !missing.is_empty(), Some(12.0)).clicked() && !missing.is_empty() {
        let (next, count) = ops::restore_missing_assets(&st.rgl, media_txt, None);
        if let Some(d) = st.doc_raw.as_mut() {
            d["media"] = serde_json::Value::String(next);
        }
        st.mark_dirty();
        st.compile_now();
        st.toast(ToastLevel::Success, &format!("已找回并补入 {count} 项素材定义到媒体库"));
        loc.panel.clear();
    }
}

/// 演出模板 / 互动编排 / 音效魔术 / 智能导入 浮层：真实编辑并插入到当前剧本行。
pub fn draw_script_tool_panel(ui: &mut Ui, st: &mut AppState, t: &Tokens, full: Rect, loc: &mut NormalLocal) {
    let pnl = loc.panel.clone();
    if pnl.is_empty() || pnl == "relocate" {
        return;
    }
    let (title, confirm_label, hint) = match pnl.as_str() {
        "templates" => ("演出组合模板", "插入当前句后", "可编辑模板内容；内置多套常用组合供一键填入。"),
        "dialogue" => ("多人互动编排", "插入互动句", "多人同框对白用英文逗号分隔角色名，第一个角色说话、其余同框。"),
        "magic" => ("音效魔术与节奏音", "写入音效标记", "在句尾插入 {音效名;延迟} 或 {*音效名} 节奏音标记。"),
        "import" => ("智能导入剧本", "导入到当前剧本", "粘贴外部剧本/对白文本，将追加到当前剧本末尾（自动把纯文本行包成旁白）。"),
        _ => ("工具", "确定", ""),
    };
    let (close, _, body, foot) = modal_frame(ui, t, full, title, &pnl, 620.0, 420.0);
    if close {
        loc.panel.clear();
        return;
    }
    widgets::draw_text(ui, body, Rect::from_min_size(body.min, Vec2::new(body.width(), 22.0)), hint, 12.0, t.fg2, Align2::LEFT_CENTER);
    if pnl == "templates" {
        let presets: [(&str, &str); 4] = [
            ("雪夜氛围", "<background><cross=24>:bg_street\n<fx:weather.snow>:amount=(0.35,0.35)\n<BGM>:音乐_雪夜"),
            ("镜头推近", "<fx:camera.push>:time=(0,45),amount=(1.18,1.18)\n<fx:fx.vignette>:amount=(0.45,0.45)"),
            ("骰子检定", "<dice>:(侦查,100,45,50)"),
            ("震动强调", "<fx:fx.flash>:time=(0,45),amount=(0.55,0.55)\n<wait>:6"),
        ];
        for (i, (nm, code)) in presets.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(body.left() + i as f32 * (body.width() / 4.0), body.top() + 32.0), Vec2::new(body.width() / 4.0 - 8.0, 26.0));
            if widgets::button_ex(ui, ("tpl-preset", i), r, *nm, BtnStyle::Secondary, t, true, Some(11.5)).clicked() {
                loc.panel_input = code.to_string();
            }
        }
    } else if pnl == "dialogue" {
        for (i, nm) in ["[小白,小黑]：", "[小白]：", "[小黑]：", "[旁白]："].iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(body.left() + i as f32 * (body.width() / 4.0), body.top() + 32.0), Vec2::new(body.width() / 4.0 - 8.0, 26.0));
            if widgets::button_ex(ui, ("duo-preset", i), r, *nm, BtnStyle::Secondary, t, true, Some(11.5)).clicked() {
                loc.panel_input.push_str(nm.trim_end_matches('：'));
                loc.panel_input.push(':');
            }
        }
    }
    let ta_top = body.top() + 68.0;
    let ta_rect = Rect::from_min_max(Pos2::new(body.left(), ta_top), body.max);
    ui.painter().rect_filled(ta_rect, 2.0, t.bg_sunken);
    widgets::text_area(ui, t, ta_rect.shrink(4.0), ("nmodal-input", pnl.as_str()), &mut loc.panel_input, 13.0);

    let cancel_r = Rect::from_min_size(Pos2::new(foot.right() - 230.0, foot.top() + 4.0), Vec2::new(100.0, 28.0));
    if widgets::button_ex(ui, ("nmodal-cancel", pnl.as_str()), cancel_r, "取消", BtnStyle::Secondary, t, true, Some(12.0)).clicked() {
        loc.panel.clear();
    }
    let ok_r = Rect::from_min_size(Pos2::new(foot.right() - 120.0, foot.top() + 4.0), Vec2::new(120.0, 28.0));
    if widgets::button_ex(ui, ("nmodal-ok", pnl.as_str()), ok_r, confirm_label, BtnStyle::Primary, t, !loc.panel_input.trim().is_empty(), Some(12.0)).clicked() {
        let text = loc.panel_input.clone();
        if pnl == "import" {
            let parsed = crate::home::home_dialog::parse_dialogue_script(&text);
            let rgl_to_add = if parsed.rgl.trim().is_empty() { text.clone() } else { parsed.rgl };
            let merged = format!("{}\n{}", st.rgl.trim_end(), rgl_to_add);
            st.set_script(merged, "智能导入剧本", true);
            loc.rgl_edit = st.rgl.clone();
        } else {
            // 在当前选中行之后插入（insert_after_selection 会记录撤销栈）
            crate::normal::insert_after_selection(st, &text);
            loc.rgl_edit = st.rgl.clone();
        }
        st.toast(ToastLevel::Success, &format!("{title}：已写入剧本"));
        loc.panel.clear();
    }
}

// ============================ 角色差分立绘预览与总表 ============================

fn portrait_candidates(key: &str) -> Vec<PathBuf> {
    let file = format!("{key}.png");
    let mut v = Vec::new();
    if let Ok(d) = std::env::var("MW_ASSETS_DIR") {
        let dp = PathBuf::from(d);
        v.push(dp.join("portraits").join(&file));
        v.push(dp.join("echo").join("..").join("portraits").join(&file));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(mut dir) = exe.parent().map(|p| p.to_path_buf()) {
            for _ in 0..7 {
                v.push(dir.join("frontend/assets/portraits").join(&file));
                if !dir.pop() {
                    break;
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        v.push(cwd.join("frontend/assets/portraits").join(&file));
        v.push(cwd.join("../frontend/assets/portraits").join(&file));
    }
    v.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../frontend/assets/portraits").join(&file));
    v
}

pub fn portrait_texture(ctx: &egui::Context, es: &mut EchoUi, key: &str) -> Option<TextureHandle> {
    // 优先走 assets（已自带缓存与尺寸），没有再走独立目录缓存
    if let Some(t) = es.assets.portrait(ctx, key) {
        return Some(t.clone());
    }
    static CACHE: OnceLock<Mutex<HashMap<String, Option<TextureHandle>>>> = OnceLock::new();
    let lock = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut m) = lock.lock() {
        if let Some(v) = m.get(key) {
            return v.clone();
        }
        let mut tex = None;
        for p in portrait_candidates(key) {
            if p.is_file() {
                if let Ok(img) = image::open(&p).map(|i| i.to_rgba8()) {
                    let (w, h) = img.dimensions();
                    let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
                    tex = Some(ctx.load_texture(format!("char-portrait-{key}"), ci, TextureOptions::LINEAR));
                    break;
                }
            }
        }
        m.insert(key.to_string(), tex.clone());
        return tex;
    }
    None
}

/// 从 `doc.portraits` 与角色 TSV Animation 列解析某差分的立绘纹理 key（例如 `bai-normal`）。
pub fn resolve_portrait_key(doc: &serde_json::Value, media_text: &str, cname: &str, diff: &str) -> String {
    // 1) doc.portraits[cname][diff]（如 bai-normal 或 bai）
    if let Some(map) = doc.get("portraits").and_then(|p| p.get(cname)).and_then(|m| m.as_object()) {
        let v = map.get(diff).and_then(|x| x.as_str()).or_else(|| map.get("default").and_then(|x| x.as_str()));
        if let Some(s) = v.filter(|s| !s.is_empty()) {
            let base = s.split('/').next_back().unwrap_or(s);
            if !base.contains(':') && !base.ends_with(".png") {
                if doc.get("portraits").and_then(|p| p.get(cname)).and_then(|m| m.get(diff)).and_then(|x| x.as_str()).map(|x| x.contains('-')).unwrap_or(false) || s.contains('-') {
                    return s.to_string();
                }
            }
            // 形如 bai 的 filepath 基础名 → 映射到默认表情名（default→normal, 生气→angry…）
            return normalize_portrait_base(base, diff);
        }
    }
    // 2) chars TSV Animation 列（如 bai）→ media 找 filepath 或直接用该列值
    let mut anim_col = String::new();
    if let Some(tsv) = doc.get("chars").and_then(|c| c.as_str()) {
        for (i, line) in tsv.lines().enumerate() {
            if i == 0 || line.trim().is_empty() {
                continue;
            }
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.first().copied().unwrap_or("").trim() == cname {
                let sub = cols.get(1).copied().unwrap_or("").trim();
                if (sub.is_empty() && diff == "default") || sub == diff {
                    anim_col = cols.get(2).copied().unwrap_or("").trim().to_string();
                    break;
                }
            }
        }
    }
    if !anim_col.is_empty() && anim_col != "NA" {
        if let Some(hit) = model::parse_media(media_text).into_iter().find(|m| m.name == anim_col) {
            if let Some(fp) = hit.arg("filepath") {
                return normalize_portrait_base(fp, diff);
            }
        }
        return normalize_portrait_base(&anim_col, diff);
    }
    String::new()
}

fn normalize_portrait_base(base: &str, diff: &str) -> String {
    let b = base.trim().trim_end_matches(".png");
    if b.ends_with("-normal") || b.ends_with("-angry") || b.ends_with("-happy") || b.ends_with("-think") || b.ends_with("-scared") || b.ends_with("-cold") || b.ends_with("-relieved") {
        return b.to_string();
    }
    let suffix = match diff {
        "default" | "" => "normal",
        "生气" => "angry",
        "开心" => "happy",
        "思考" => "think",
        "害怕" => "scared",
        "冷淡" => "cold",
        "释然" => "relieved",
        _ => return b.to_string(),
    };
    format!("{b}-{suffix}")
}

/// 在差分卡片 body 内绘制立绘缩略图（等比 contain），没有图片时画兜底人像图标。
pub fn draw_portrait_in_rect(ui: &Ui, es: &mut EchoUi, body: Rect, clip: Rect, key: &str, fallback_col: Color32) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().with_clip_rect(clip);
    // 舞台色浅底方便看立绘轮廓
    p.rect_filled(body.shrink(4.0), 2.0, Color32::from_rgb(0xf3, 0xf5, 0xf7));
    if !key.is_empty() {
        if let Some(tex) = portrait_texture(&ctx, es, key) {
            let size = tex.size_vec2();
            if size.x > 0.0 && size.y > 0.0 {
                let avail = body.shrink(8.0).size();
                let sc = (avail.x / size.x).min(avail.y / size.y);
                let dr = Rect::from_center_size(body.center(), size * sc);
                p.image(tex.id(), dr, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                return;
            }
        }
    }
    crate::widgets::draw_icon(&p, Rect::from_center_size(body.center(), Vec2::splat(30.0)), crate::widgets::Icon::User, fallback_col);
}

/// 角色右侧属性面板（在 draw_right 的 char- 分支里调用）：排序、复制、粘贴、新增差分。

fn pal_btn(ui: &mut Ui, id: impl std::hash::Hash, r: Rect, label: &str, primary: bool, enabled: bool) -> bool {
    let hov = ui.rect_contains_pointer(r);
    let bg = if primary {
        if enabled { Color32::from_rgb(0x10, 0x78, 0xa1) } else { Color32::from_rgb(0xd5, 0xd5, 0xd5) }
    } else if hov && enabled {
        Color32::from_rgb(0xe0, 0xef, 0xf7)
    } else {
        Color32::from_rgb(0xf4, 0xf6, 0xf8)
    };
    ui.painter().rect_filled(r, 2.0, bg);
    ui.painter().rect_stroke(r.shrink(0.5), egui::Rounding::same(2.0), Stroke::new(1.0, Color32::from_rgb(0xbf, 0xc6, 0xcd)));
    let fg = if !enabled { Color32::from_rgb(0x99, 0x99, 0x99) } else if primary { Color32::WHITE } else { Color32::from_rgb(0x24, 0x2b, 0x32) };
    widgets::draw_text(ui, r, r, label, 12.0, fg, Align2::CENTER_CENTER);
    let resp = ui.interact(r, ui.id().with(("pal-btn", &id)), if enabled { Sense::click() } else { Sense::hover() });
    resp.clicked() && enabled
}

pub fn draw_char_props_right(ui: &mut Ui, st: &mut AppState, _t: &Tokens, es: &mut EchoUi, pal_surface: Color32, rect: Rect, cname: &str, loc: &mut NormalLocal) {
    let t = &mw_ui_core::echo_tokens::echo_light();
    let clip = rect;
    ui.painter().with_clip_rect(clip).rect_filled(rect, 0.0, pal_surface);
    let x0 = rect.left() + 14.0;
    let x1 = rect.right() - 14.0;
    let mut y = rect.top() + 16.0;
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(x1 - x0, 26.0)), &format!("角色 · {cname}"), 14.0, t.fg1, Align2::LEFT_CENTER);;
    y += 34.0;

    let tsv_owned = st.doc_raw.as_ref().and_then(|d| d["chars"].as_str()).unwrap_or("").to_string();
    let tsv = tsv_owned.as_str();
    let cur_diffs: Vec<String> = model::parse_chars(tsv).into_iter().find(|g| g.name == cname).map(|g| g.diffs).unwrap_or_default();
    let sel_sub = es.wb_sel.strip_prefix(&format!("{cname}:")).map(|s| s.to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| cur_diffs.first().cloned().unwrap_or_else(|| "default".to_string()));
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(x1 - x0, 22.0)), &format!("当前差分：{sel_sub}（共 {} 个差分）", cur_diffs.len()), 12.0, t.fg2, Align2::LEFT_CENTER);
    y += 32.0;

    // 复制 / 粘贴
    let half = ((x1 - x0) - 8.0) / 2.0;
    let r_copy = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(half, 28.0));
    if pal_btn(ui, "char-diff-copy", r_copy, "复制差分", false, true) {
        let data = ops::copy_diff_rows(tsv, cname, &[sel_sub.clone()]);
        loc.asset_clip = data.clone();
        ui.ctx().copy_text(data);
        st.toast(ToastLevel::Success, &format!("已复制差分「{sel_sub}」（已写入剪贴板）"));
    }
    let r_paste = Rect::from_min_size(Pos2::new(r_copy.right() + 8.0, y), Vec2::new(half, 28.0));
    if pal_btn(ui, "char-diff-paste", r_paste, "粘贴为差分", false, true) {
        let src = if loc.asset_clip.trim().is_empty() { es.avg_clip.as_str() } else { loc.asset_clip.as_str() };
        if src.trim().is_empty() {
            st.toast(ToastLevel::Warn, "请先点「复制差分」复制一行差分配置再粘贴");
        } else {
            let (next, new_sub) = ops::paste_diff_rows(tsv, cname, src);
            if let Some(d) = st.doc_raw.as_mut() {
                d["chars"] = serde_json::Value::String(next.clone());
            }
            es.wb_chars_src = next;
            es.wb_chars = model::parse_chars(&es.wb_chars_src);
            st.mark_dirty();
            st.compile_now();
            es.wb_sel = format!("{cname}:{new_sub}");
            st.toast(ToastLevel::Success, &format!("已粘贴差分「{new_sub}」到「{cname}」"));
        }
    }
    y += 38.0;

    // 排序：上移 / 下移 当前差分
    let cur_idx = cur_diffs.iter().position(|d| d == &sel_sub).unwrap_or(0);
    let r_up = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(half, 28.0));
    if pal_btn(ui, "char-diff-up", r_up, "↑ 上移排序", false, cur_idx > 0) && cur_idx > 0 {
        let mut ord = cur_diffs.clone();
        ord.swap(cur_idx, cur_idx - 1);
        apply_chars_write(st, es, &ops::reorder_char_diffs(tsv, cname, &ord));
        st.toast(ToastLevel::Success, "差分顺序已上移一位");
    }
    let r_dn = Rect::from_min_size(Pos2::new(r_up.right() + 8.0, y), Vec2::new(half, 28.0));
    if pal_btn(ui, "char-diff-dn", r_dn, "↓ 下移排序", false, cur_idx + 1 < cur_diffs.len()) && cur_idx + 1 < cur_diffs.len() {
        let mut ord = cur_diffs.clone();
        ord.swap(cur_idx, cur_idx + 1);
        apply_chars_write(st, es, &ops::reorder_char_diffs(tsv, cname, &ord));
        st.toast(ToastLevel::Success, "差分顺序已下移一位");
    }
    y += 38.0;

    // 新增差分
    let r_add_d = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(x1 - x0, 28.0));
    if pal_btn(ui, "char-diff-add", r_add_d, "+ 新增差分（克隆当前差分）", true, true) {
        let base = if sel_sub == "default" { "新建差分" } else { &sel_sub };
        let (next, sub) = ops::add_char_diff_row(tsv, cname, base);
        apply_chars_write(st, es, &next);
        es.wb_sel = format!("{cname}:{sub}");
        st.toast(ToastLevel::Success, &format!("已新增差分「{sub}」"));
    }
    y += 44.0;
    ui.painter().with_clip_rect(clip).line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], Stroke::new(1.0, t.line1));
    y += 14.0;
    // 全部差分一览（点击切换选中）
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(x1 - x0, 22.0)), "差分列表（点击切换预览）", 12.0, t.fg2, Align2::LEFT_CENTER);
    y += 26.0;
    for d in &cur_diffs {
        if y + 26.0 > rect.bottom() - 8.0 {
            break;
        }
        let rr = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(x1 - x0, 25.0));
        let on = d == &sel_sub;
        if pal_btn(ui, ("char-sub-list", d.as_str()), rr, d, on, true) {
            es.wb_sel = format!("{cname}:{d}");
        }
        y += 29.0;
    }
}

pub fn apply_chars_write(st: &mut AppState, es: &mut EchoUi, next_tsv: &str) {
    if let Some(d) = st.doc_raw.as_mut() {
        d["chars"] = serde_json::Value::String(next_tsv.to_string());
    }
    es.wb_chars_src = next_tsv.to_string();
    es.wb_chars = model::parse_chars(next_tsv);
    st.mark_dirty();
    st.compile_now();
}

/// 角色总表视图（`wb_active == "char-table"`）：列出全部角色行 TSV 列与立绘缩略图，点击行可打开对应角色页。
pub fn draw_char_table_view(ui: &mut Ui, st: &AppState, t: &Tokens, es: &mut EchoUi, rect: Rect, pal_bg: Color32, pal_surface: Color32, pal_border: Color32) {
    let clip = rect;
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(rect, 0.0, pal_bg);
    // 顶部说明条
    let bar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 34.0));
    p.rect_filled(bar, 0.0, pal_surface);
    widgets::draw_text(ui, clip, bar.shrink2(Vec2::new(12.0, 0.0)), "角色总表 · 跨角色查看差分 / 立绘 / 气泡 / 语速（点击任意行打开该角色页）", 12.0, t.fg1, Align2::LEFT_CENTER);

    let tsv = st.doc_raw.as_ref().and_then(|d| d["chars"].as_str()).unwrap_or("");
    let lines: Vec<&str> = tsv.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() {
        widgets::draw_text(ui, clip, rect, "角色表为空（点击左栏「新增+」添加角色）", 13.0, t.fg3, Align2::CENTER_CENTER);
        return;
    }
    let cols_head: Vec<&str> = lines[0].split('\t').collect();
    let show_cols = ["角色", "差分", "立绘", "气泡", "语速", "显示名"];
    let col_x = [0.0, 0.18, 0.32, 0.48, 0.64, 0.74, 1.0];
    let cw = rect.width() - 20.0;
    let hx = rect.left() + 10.0;
    let hy = bar.bottom() + 8.0;
    let hh = Rect::from_min_size(Pos2::new(hx, hy), Vec2::new(cw, 28.0));
    p.rect_filled(hh, 0.0, Color32::from_rgb(0xef, 0xf2, 0xf5));
    for i in 0..show_cols.len() {
        let cx0 = hx + cw * col_x[i];
        let cx1 = hx + cw * col_x[i + 1];
        widgets::draw_bold(ui, clip, Rect::from_min_max(Pos2::new(cx0 + 6.0, hy), Pos2::new(cx1 - 4.0, hy + 28.0)), show_cols[i], 12.0, t.fg1, Align2::LEFT_CENTER);;
    }
    p.rect_stroke(hh, 0.0, Stroke::new(1.0, pal_border));
    let scroll_id = egui::Id::new("wb-char-table-scroll");
    let mut off: f32 = ui.ctx().data(|d| d.get_temp(scroll_id)).unwrap_or(0.0);
    let list = Rect::from_min_max(Pos2::new(hx, hy + 28.0), Pos2::new(hx + cw, rect.bottom() - 8.0));
    let row_h = 44.0;
    let total_h = (lines.len().saturating_sub(1)) as f32 * row_h;
    if ui.rect_contains_pointer(list) {
        off = (off - ui.input(|i| i.smooth_scroll_delta.y)).clamp(0.0, (total_h - list.height()).max(0.0));
    }
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, off));
    let mut to_open: Option<String> = None;
    for (i, raw) in lines.iter().skip(1).enumerate() {
        let ry = list.top() + i as f32 * row_h - off;
        if ry + row_h < list.top() || ry > list.bottom() {
            continue;
        }
        let cols: Vec<&str> = raw.split('\t').collect();
        let cname = cols.first().copied().unwrap_or("").to_string();
        let sub = cols.get(1).copied().unwrap_or("default").trim();
        let sub_disp = if sub.is_empty() { "default" } else { sub };
        let anim = cols.get(2).copied().unwrap_or("NA");
        let bub = cols.get(3).copied().unwrap_or("NA");
        let rate = cols.get(5).copied().unwrap_or("0");
        let head = cols.get(7).copied().unwrap_or(&cname);
        let r = Rect::from_min_size(Pos2::new(hx, ry), Vec2::new(cw, row_h - 1.0));
        let resp = ui.interact(r, ui.id().with(("char-tbl-row", i)), Sense::click());
        ui.painter().with_clip_rect(list).rect_filled(r, 0.0, if resp.hovered() { t.accent_soft } else { pal_surface });
        ui.painter().with_clip_rect(list).line_segment([Pos2::new(r.left(), r.bottom()), Pos2::new(r.right(), r.bottom())], Stroke::new(1.0, pal_border));
        let vals = [cname.as_str(), sub_disp, anim, bub, rate, head];
        for c in 0..show_cols.len() {
            let cx0 = hx + cw * col_x[c];
            let cx1 = hx + cw * col_x[c + 1];
            widgets::draw_text_fit(ui, list, Rect::from_min_max(Pos2::new(cx0 + 6.0, ry), Pos2::new(cx1 - 4.0, ry + row_h - 1.0)), vals[c], 11.5, t.fg1, Align2::LEFT_CENTER);
        }
        if resp.clicked() {
            to_open = Some(cname.clone());
        }
    }
    if let Some(cn) = to_open {
        let id = format!("char-{cn}");
        if !es.wb_tabs.iter().any(|t| t == &id) {
            es.wb_tabs.push(id.clone());
        }
        es.wb_active = id;
        es.wb_sel.clear();
    }
}

// ============================ 普通模式卡片真实缩略图加载 ============================

use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

fn img_tex_cache() -> &'static Mutex<HashMap<String, Option<TextureHandle>>> {
    static C: OnceLock<Mutex<HashMap<String, Option<TextureHandle>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}
fn img_ready_cache() -> &'static Mutex<HashMap<String, Option<egui::ColorImage>>> {
    static C: OnceLock<Mutex<HashMap<String, Option<egui::ColorImage>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}
fn img_started_set() -> &'static Mutex<HashSet<String>> {
    static C: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashSet::new()))
}

fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        let ok = matches!(*b, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/');
        if ok { out.push(*b as char); } else { out.push_str(&format!("%{:02X}", b)); }
    }
    out
}

/// 纯标准库手写 HTTP/1.0 GET（支持 http://host:port/path），按 Content-Length 或连接关闭读取响应体。
pub fn http_get_bytes(url: &str) -> Result<Vec<u8>, String> {
    let rest = url.strip_prefix("http://").ok_or_else(|| "仅支持 http:// 地址".to_string())?;
    let (host_port, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let addr = if host_port.contains(':') { host_port.to_string() } else { format!("{host_port}:80") };
    let mut stream = TcpStream::connect_timeout(
        &addr.to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("无法解析地址")?,
        Duration::from_millis(1500),
    ).map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(2500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));
    let req = format!("GET {path} HTTP/1.0\r\nHost: {host_port}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 16384];
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => { buf.extend_from_slice(&tmp[..n]); if buf.len() > 32 * 1024 * 1024 { break; } }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {
                if buf.windows(4).any(|w| w == b"\r\n\r\n") { break; }
                return Err(e.to_string());
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    let hdr_end = buf.windows(4).position(|w| w == b"\r\n\r\n").ok_or("HTTP 响应缺少头分隔")?;
    let headers = String::from_utf8_lossy(&buf[..hdr_end]).to_string();
    let status_ok = headers.lines().next().map(|l| l.contains("200")).unwrap_or(false);
    if !status_ok {
        return Err(headers.lines().next().unwrap_or("HTTP 非 200").to_string());
    }
    let mut body = buf[hdr_end + 4..].to_vec();
    for line in headers.lines().skip(1) {
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                if let Ok(len) = v.trim().parse::<usize>() {
                    body.truncate(len);
                }
            }
        }
    }
    Ok(body)
}

/// 从 `filepath` 或素材名找本地 PNG 候选路径。
fn local_png_candidates(key: &str) -> Vec<PathBuf> {
    let cleaned = key.trim().trim_matches(['\'', '"']);
    let mut v: Vec<PathBuf> = Vec::new();
    if cleaned.to_ascii_lowercase().ends_with(".png") && PathBuf::from(cleaned).is_file() {
        v.push(PathBuf::from(cleaned));
    }
    let stem = cleaned.replace(char::from(92), "/");
    let base = stem.split('/').next_back().unwrap_or(&stem);
    let base_clean = base.trim_end_matches(".png");
    for name in [format!("{base_clean}.png"), format!("{}.png", base_clean.to_ascii_lowercase())] {
        v.push(PathBuf::from("frontend/assets/portraits").join(&name));
        v.push(PathBuf::from("../frontend/assets/portraits").join(&name));
        v.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../frontend/assets/portraits").join(&name));
        if let Ok(dir) = std::env::var("MW_ASSETS_DIR") {
            v.push(PathBuf::from(dir).join("portraits").join(&name));
        }
    }
    v
}

fn decode_to_color_image(bytes: &[u8]) -> Option<egui::ColorImage> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw()))
}

/// 服务端 URL 候选列表：portraits 静态路径 + `/api/asset?path=`（工程内素材）。
fn http_image_urls(base_url: &str, key: &str) -> Vec<String> {
    let base = base_url.trim_end_matches('/');
    if !base.starts_with("http://") { return Vec::new(); }
    let clean = key.trim().trim_matches(['\'', '"']).replace(char::from(92), "/");
    let mut urls = Vec::new();
    if clean.starts_with("http://") {
        urls.push(clean);
        return urls;
    }
    let bn = clean.split('/').next_back().unwrap_or(&clean);
    if clean.starts_with("assets/") {
        urls.push(format!("{base}/{}", pct_encode(&clean)));
    } else if clean.contains('/') {
        urls.push(format!("{base}/assets/portraits/{}", pct_encode(bn)));
        urls.push(format!("{base}/api/asset?path={}", pct_encode(&clean)));
    } else {
        let with_ext = if bn.to_ascii_lowercase().ends_with(".png") { bn.to_string() } else { format!("{bn}.png") };
        urls.push(format!("{base}/assets/portraits/{}", pct_encode(&with_ext)));
    }
    urls
}

/// 获取媒体图片纹理（立绘、背景缩略图共用）：本地缓存 → 本地 PNG → 后台线程 HTTP 下载服务端图片。
pub fn media_image_texture(ctx: &egui::Context, base_url: &str, key: &str) -> Option<TextureHandle> {
    let key = key.trim().trim_matches(['\'', '"']);
    if key.is_empty() || matches!(key, "empty" | "black" | "white" | "NA") {
        return None;
    }
    if let Some(p) = local_png_candidates(key).into_iter().find(|p| p.is_file()) {
        if let Some(ci) = std::fs::read(&p).ok().and_then(|b| decode_to_color_image(&b)) {
            return Some(ctx.load_texture(format!("mw-norm-img-local-{key}"), ci, TextureOptions::LINEAR));
        }
    }
    {
        let mut cache = img_tex_cache().lock().ok()?;
        if let Some(v) = cache.get(key) { return v.clone(); }
        // 检查后台线程刚下载完成的图
        let mut ready_map = img_ready_cache().lock().ok()?;
        if let Some(entry) = ready_map.remove(key) {
            let tex = entry.map(|ci| ctx.load_texture(format!("mw-norm-img-http-{key}"), ci, TextureOptions::LINEAR));
            cache.insert(key.to_string(), tex.clone());
            return tex;
        }
    }
    // 尚未就绪：首次触发后台 HTTP 下载
    let urls = http_image_urls(base_url, key);
    if !urls.is_empty() {
        let mut started = img_started_set().lock().ok()?;
        if started.insert(key.to_string()) {
            let k = key.to_string();
            std::thread::spawn(move || {
                for u in &urls {
                    if let Ok(bytes) = http_get_bytes(u) {
                        if let Some(ci) = decode_to_color_image(&bytes) {
                            if let Ok(mut m) = img_ready_cache().lock() {
                                m.insert(k, Some(ci));
                            }
                            return;
                        }
                    }
                }
                if let Ok(mut m) = img_ready_cache().lock() { m.insert(k, None); }
            });
        }
    }
    None
}

/// 解析卡片立绘缩略图 key：`filepath` 优先直接作立绘/图片 key，否则按角色名匹配 `wb_chars` / `doc.portraits`。
pub fn resolve_card_portrait_key(st: &AppState, es: &EchoUi, m: &model::MediaItem) -> String {
    let fp = m.arg("filepath").or_else(|| m.arg("image")).unwrap_or("").trim().trim_matches(['\'', '"']);
    if !fp.is_empty() && fp != "NA" && fp != "None" && !fp.starts_with("char:") {
        return fp.to_string();
    }
    let doc_val = st.doc_raw.clone().unwrap_or(serde_json::Value::Null);
    // 角色名：素材名本身、或括号/cname 参数、或 wb_chars 中的角色名出现在参数里
    let cname_opt: Option<String> = es.wb_chars.iter().find(|g| m.name.contains(&g.name)).map(|g| g.name.clone())
        .or_else(|| m.arg("char").map(str::to_string))
        .or_else(|| doc_val.get("portraits").and_then(|p| p.as_object()).and_then(|map| {
            map.keys().find(|k| m.name.contains(k.as_str()) || m.name.to_ascii_lowercase().contains(&k.to_ascii_lowercase())).cloned()
        }));
    if let Some(cname) = cname_opt {
        let diff = m.arg("diff").or_else(|| m.arg("subtype")).unwrap_or("default");
        let pk = resolve_portrait_key(&doc_val, &es.wb_media_src, &cname, diff);
        if !pk.is_empty() { return pk; }
        return format!("{cname}-normal");
    }
    if !fp.is_empty() { return fp.to_string(); }
    String::new()
}

#[cfg(test)]
mod http_thumb_tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn http_get_bytes_parses_status_headers_and_body() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut buf = [0u8; 512];
            let n = sock.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            assert!(req.starts_with("GET /assets/portraits/test.png HTTP/1.0"));
            let body = b"\x89PNG\r\nfake-bytes";
            let hdr = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            sock.write_all(hdr.as_bytes()).unwrap();
            sock.write_all(body).unwrap();
        });
        let got = http_get_bytes(&format!("http://127.0.0.1:{port}/assets/portraits/test.png")).unwrap();
        assert_eq!(got, b"\x89PNG\r\nfake-bytes");
        handle.join().unwrap();
    }

    #[test]
    fn pct_encode_and_urls_handle_non_ascii() {
        assert_eq!(pct_encode("a b"), "a%20b");
        let urls = http_image_urls("http://127.0.0.1:8787", "街景.png");
        assert!(urls[0].starts_with("http://127.0.0.1:8787/assets/portraits/"));
        assert!(urls[0].contains("%"));
    }
}
