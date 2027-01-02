//! 普通模式 · 回声工坊复刻工作台（对齐 `#echoNormal`）。
//!
//! 结构与样式来源：
//! - 结构：`frontend/css/core/layout/echo-normal.css` + `frontend/css/core/layout/studios.css`（后者覆盖前者）
//! - 配色：`frontend/css/components/echo-normal.css` + `frontend/skins/echo/components.css`（skin 层最高优先）
//! - 内容：`frontend/js/echo-normal.js`（媒体库 7 类 / 角色配置 / 剧本文件 / 页签 / 卡片网格 / 刻度画布 / 属性面板 / 底部新增条）
//!
//! 布局（列宽按整窗 vw 计算）：
//! 左 clamp(204px, 20vw, 380px) ｜ 中 1fr ｜ 右 max(320px, 37vw)；右侧跨到底；底部新增条只在中间列。

#[path = "normal_edit.rs"]
pub mod normal_edit;
#[path = "normal_folders.rs"]
pub mod normal_folders;
#[path = "smart_folders.rs"]
pub mod smart_folders;

pub use normal_edit::ops::{append_char_row, append_episode_to_rgl, append_media_line, restore_missing_assets, scan_missing_assets};

use crate::model::{self, CharGroup, MediaItem};
use crate::uistate::EchoUi;
use crate::widgets::{self, BtnStyle, Icon};
use egui::{Align2, Color32, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, Modal, SettingsPage, ToastLevel};
use mw_ui_core::tokens::Tokens;

const FS1: f32 = 11.0;
const FS2: f32 = 12.0;
const FS3: f32 = 13.0;
const FS5: f32 = 18.0;
const ACTIONS_H: f32 = 49.0;
/// 卡片头高（ui-buttons.css `.en-card .head { height: 28px }`）
const HEAD_H: f32 = 28.0;

fn c(hex: u32) -> Color32 {
    Color32::from_rgb(((hex >> 16) & 0xff) as u8, ((hex >> 8) & 0xff) as u8, (hex & 0xff) as u8)
}
fn a(hex: u32, alpha: f32) -> Color32 {
    let b = c(hex);
    Color32::from_rgba_unmultiplied(b.r(), b.g(), b.b(), (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}
fn rail_hover() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 0x24)
}

/// 回声工坊普通工作台配色（`--ec-n-*`，亮/暗两套；来源 skins/echo/tokens.css:186 / :393）。
pub struct Pal {
    bg: Color32,
    grid_bg: Color32,
    surface: Color32,
    info: Color32,
    border: Color32,
    fg: Color32,
    fg2: Color32,
    fg3: Color32,
    muted: Color32,
    accent: Color32,
    accent_ink: Color32,
    solid: Color32,
    on_solid: Color32,
    success: Color32,
    headbar_bg: Color32,
    headbar_fg: Color32,
    hover: Color32,
    press: Color32,
    ink_black: Color32,
    head_bg: Color32,
    head_fg: Color32,
    ring: Color32,
    banner_white: Color32,
    dark: bool,
}

fn palette(t: &Tokens) -> Pal {
    let dark = t.bg_app.r() < 120 && t.bg_app.g() < 120 && t.bg_app.b() < 120;
    if dark {
        Pal {
            bg: c(0x333333),
            grid_bg: c(0x2b2a2d),
            surface: c(0x3e3d40),
            info: c(0x262626),
            border: c(0x686b70),
            fg: c(0xeeeeee),
            fg2: c(0xcccccc),
            fg3: c(0xaaaaaa),
            muted: c(0xaaaaaa),
            accent: c(0x9b66bd),
            accent_ink: c(0xd4a6f2),
            solid: c(0x8352a4),
            on_solid: c(0xffffff),
            success: c(0x252426),
            headbar_bg: c(0x8352a4),
            headbar_fg: c(0xffffff),
            hover: c(0x2b4155),
            press: c(0x355068),
            ink_black: c(0xeeeeee),
            head_bg: c(0x51b858),
            head_fg: c(0x0f2611),
            ring: c(0x4b3c55),
            banner_white: c(0x333333),
            dark: true,
        }
    } else {
        Pal {
            bg: c(0xf0f0f0),
            grid_bg: c(0xe9e9e9),
            surface: c(0xffffff),
            info: c(0xe6e6e6),
            border: c(0xced4da),
            fg: c(0x3b3b3b),
            fg2: c(0x555555),
            fg3: c(0x606060),
            muted: c(0x606060),
            accent: c(0x158cba),
            accent_ink: c(0x0e5f80),
            solid: c(0x1078a1),
            on_solid: c(0xffffff),
            success: c(0x555555),
            headbar_bg: c(0xff851b),
            headbar_fg: c(0x1e1406),
            hover: c(0xe5e5e5),
            press: c(0xd8d8d8),
            ink_black: c(0x111111),
            head_bg: c(0x51b858),
            head_fg: c(0x0f2611),
            ring: c(0x8bb8e7),
            banner_white: c(0xffffff),
            dark: false,
        }
    }
}

// ============================ 文本工具 ============================

fn text(ui: &Ui, clip: Rect, area: Rect, s: &str, size: f32, color: Color32, align: Align2) {
    widgets::draw_text(ui, clip, area, s, size, color, align);
}
fn bold(ui: &Ui, clip: Rect, area: Rect, s: &str, size: f32, color: Color32, align: Align2) {
    widgets::draw_bold(ui, clip, area, s, size, color, align);
}
fn bold_fit(ui: &Ui, clip: Rect, area: Rect, s: &str, size: f32, color: Color32) {
    widgets::draw_bold_fit(ui, clip, area, s, size, color, Align2::LEFT_CENTER);
}
fn tw(ui: &Ui, s: &str, size: f32) -> f32 {
    widgets::text_width(ui, s, size)
}
fn boxed(p: &egui::Painter, r: Rect, fill: Color32, border: Color32) {
    p.rect_filled(r, 0.0, fill);
    if border.a() > 0 {
        p.rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.0, border));
    }
}
/// 滚轮滚动（指针在 rect 内才响应）。
fn scroll_y(ui: &Ui, rect: Rect, offset: f32, content_h: f32) -> f32 {
    let mut o = offset;
    if ui.rect_contains_pointer(rect) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy != 0.0 {
            o -= dy;
        }
    }
    let max = (content_h - rect.height()).max(0.0);
    o.clamp(0.0, max)
}

// ============================ 主入口 ============================

pub fn draw(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi) {
    let area = ui.max_rect();
    let clip = ui.clip_rect();
    let pal = palette(t);
    normal_folders::sync_history(st);
    sync_wb(st, es);
    normal_folders::post_sync(es);

    let win_w = area.width() + t.rail_w;
    let win_h = area.height() + t.top_h + t.status_h;

    let left_w = (win_w * 0.20).clamp(204.0, 380.0);
    let right_w = (win_w * 0.37).max(320.0);
    let left = Rect::from_min_max(area.min, Pos2::new(area.left() + left_w, area.bottom()));
    let right = Rect::from_min_max(Pos2::new(area.right() - right_w, area.top()), area.max);
    let center = Rect::from_min_max(Pos2::new(left.right(), area.top()), Pos2::new(right.left(), area.bottom()));

    let active = es.wb_active.clone();
    let is_script = active.starts_with("script-");
    let center_rect = if is_script {
        Rect::from_min_max(Pos2::new(left.right(), area.top()), area.max)
    } else {
        center
    };

    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(area, 0.0, pal.bg);

    static NORMAL_INIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !NORMAL_INIT.swap(true, std::sync::atomic::Ordering::Relaxed) {
        if let Ok(nt) = std::env::var("MW_NORMAL_TAB") {
            if nt == "script" {
                let tab = "script-当前剧本".to_string();
                if !es.wb_tabs.iter().any(|t| t == &tab) {
                    es.wb_tabs.push(tab.clone());
                }
                es.wb_active = tab;
            } else if nt == "table" {
                open_char_table_tab(es);
            } else if let Some(cn) = nt.strip_prefix("char:") {
                let tab = format!("char-{cn}");
                if !es.wb_tabs.iter().any(|t| t == &tab) {
                    es.wb_tabs.push(tab.clone());
                }
                es.wb_active = tab;
            } else if let Some(kind) = nt.strip_prefix("create:") {
                create_new_media(st, es, kind);
            }
        }
    }
    draw_left(ui, st, es, &pal, left, win_h);
    if is_script {
        draw_script_page(ui, st, es, &pal, t, center_rect, &active);
    } else if active == "char-table" {
        draw_center(ui, st, es, &pal, t, center_rect, &active);
    } else {
        draw_center(ui, st, es, &pal, t, center_rect, &active);
        draw_actions(ui, st, es, &pal, center_rect, &active);
        draw_right(ui, st, es, &pal, t, right, &active);
    }

    // 浮层面板（找回素材 / 模板 / 互动 / 音效魔术 / 智能导入）
    let mut loc = normal_edit::load_local(ui);
    let pnl = loc.panel.clone();
    let full = ui.max_rect();
    if pnl == "relocate" {
        normal_edit::draw_relocate_modal(ui, st, t, full, &mut loc);
    } else if !pnl.is_empty() {
        normal_edit::draw_script_tool_panel(ui, st, t, full, &mut loc);
    }
    normal_edit::save_local(ui, loc);
    // 普通模式浮层（媒体文件夹右键菜单 / 重命名与确认弹窗 / 角色立绘选择器 / 智能整理弹窗）
    normal_folders::draw_overlays(ui, st, t, es, full, &pal);
}

// ============================ 数据同步 ============================

fn sync_wb(st: &AppState, es: &mut EchoUi) {
    let doc = st.doc_raw.clone().unwrap_or(serde_json::Value::Null);
    let media_src = doc["media"].as_str().unwrap_or("").to_string();
    if es.wb_media_src != media_src {
        es.wb_media_src = media_src.clone();
        es.wb_media = model::parse_media(&media_src);
    }
    let chars_src = doc["chars"].as_str().unwrap_or("").to_string();
    if es.wb_chars_src != chars_src {
        es.wb_chars_src = chars_src.clone();
        es.wb_chars = model::parse_chars(&chars_src);
    }
    let mut key = String::new();
    if let Some(arr) = st.summary.get("characters").and_then(|v| v.as_array()) {
        for ch in arr {
            key.push_str(ch["name"].as_str().unwrap_or(""));
            key.push('=');
            key.push_str(ch["color"].as_str().unwrap_or(""));
            key.push(';');
        }
    }
    if es.wb_colors_src != key {
        es.wb_colors_src = key;
        es.wb_colors.clear();
        if let Some(arr) = st.summary.get("characters").and_then(|v| v.as_array()) {
            for ch in arr {
                let name = ch["name"].as_str().unwrap_or("").to_string();
                if let Some(col) = ch["color"].as_str().and_then(model::parse_hex) {
                    es.wb_colors.insert(name, (col.r() as u32) << 16 | (col.g() as u32) << 8 | col.b() as u32);
                }
            }
        }
        for g in es.wb_chars.iter_mut() {
            g.color = es.wb_colors.get(&g.name).copied().map(c);
        }
    }
    if es.wb_project != st.project_name {
        es.wb_project = st.project_name.clone();
        normal_folders::reset_all();
        es.wb_tabs.clear();
        es.wb_active.clear();
        es.wb_sel.clear();
        es.wb_q.clear();
        es.wb_filter.clear();
        es.wb_filter_open = false;
        es.wb_color_open = false;
        es.wb_renaming = false;
        es.wb_pick_pos = false;
        es.wb_left_scroll = 0.0;
        es.wb_grid_scroll = 0.0;
        es.wb_props_scroll = 0.0;
    }
    if es.wb_active == "char-table" && !es.wb_tabs.iter().any(|t| t == "char-table") {
        es.wb_tabs.push("char-table".to_string());
    }
    if st.project_name.is_some() && !es.wb_tabs.iter().any(|t| t == &es.wb_active) {
        let id = if es.wb_tabs.is_empty() { "media-Pos".to_string() } else { es.wb_tabs[0].clone() };
        if !es.wb_tabs.iter().any(|t| t == &id) {
            es.wb_tabs.push(id.clone());
        }
        es.wb_active = id.clone();
        es.wb_sel = first_media_for(es, &id);
    }
}

fn first_media_for(es: &EchoUi, tab: &str) -> String {
    if let Some(key) = tab.strip_prefix("media-") {
        if let Some(ed) = model::editor(key) {
            if let Some(m) = es.wb_media.iter().find(|m| ed.types.contains(&m.kind.as_str())) {
                return m.name.clone();
            }
        }
    }
    String::new()
}

fn active_editor(active: &str) -> Option<&'static str> {
    if let Some(k) = active.strip_prefix("media-") {
        if model::editor(k).is_some() {
            return model::editor(k).map(|e| e.key);
        }
    }
    None
}

fn filtered_media(es: &EchoUi, editor_key: &str) -> Vec<MediaItem> {
    let Some(ed) = model::editor(editor_key) else { return Vec::new() };
    if ed.types.is_empty() {
        return Vec::new();
    }
    let q = es.wb_q.trim().to_lowercase();
    es.wb_media
        .iter()
        .filter(|m| ed.types.contains(&m.kind.as_str()))
        .filter(|m| q.is_empty() || m.name.to_lowercase().contains(&q))
        .filter(|m| es.wb_filter.is_empty() || m.kind == es.wb_filter)
        .cloned()
        .collect()
}

// ============================ 左栏 ============================

fn draw_left(ui: &mut Ui, st: &mut AppState, es: &mut EchoUi, pal: &Pal, rect: Rect, win_h: f32) {
    let clip = rect;
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(rect, 0.0, pal.bg);
    p.line_segment([Pos2::new(rect.right() - 0.5, rect.top()), Pos2::new(rect.right() - 0.5, rect.bottom())], Stroke::new(1.0, pal.border));

    // ---- 项目横幅（16vh 夹 96..172）----
    let banner_h = (win_h * 0.16).clamp(96.0, 172.0);
    let banner = Rect::from_min_size(rect.min, Vec2::new(rect.width(), banner_h));
    draw_banner_backdrop(ui, pal, banner);
    let name = st.project_name.clone().unwrap_or_else(|| "未命名工程".into());
    let name_area = Rect::from_min_max(
        Pos2::new(banner.left() + 14.0, banner.bottom() - 26.0 - 27.0),
        Pos2::new(banner.right() - 14.0, banner.bottom() - 26.0),
    );
    bold_fit(ui, clip, name_area, &name, FS5, pal.ink_black);
    let p = ui.painter().with_clip_rect(clip);
    p.line_segment([Pos2::new(banner.left(), banner.bottom() - 0.5), Pos2::new(banner.right(), banner.bottom() - 0.5)], Stroke::new(1.0, pal.border));

    // ---- 左侧工具条（7 个按钮，蓝底白图标）----
    let tools = Rect::from_min_size(Pos2::new(rect.left(), banner.bottom()), Vec2::new(rect.width(), 30.0));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(tools, 0.0, pal.solid);
    }
    let items: [(&str, Option<&str>, Icon, &str); 7] = [
        ("save", Some("save"), Icon::Save, "保存工程"),
        ("setting", Some("setting"), Icon::Settings, "项目设置"),
        ("import", Some("import"), Icon::Download, "导入工程文件"),
        ("export", Some("export"), Icon::Export, "导出工程文件"),
        ("exportScripts", None, Icon::Download, "导出媒体库…"),
        ("relocate", None, Icon::Folder, "找回素材（素材重定位）"),
        ("close", Some("close"), Icon::Close, "关闭工程，返回首页"),
    ];
    let bw = (tools.width() - 12.0 - 6.0 * 2.0) / 7.0;
    for (i, (act, mask, fallback, tip)) in items.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(tools.left() + 6.0 + i as f32 * (bw + 2.0), tools.top() + 3.0), Vec2::new(bw, 24.0));
        let resp = ui.interact(r, ui.id().with(("wb-tool", i)), Sense::click()).on_hover_text(*tip);
        if resp.hovered() {
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(r, 0.0, rail_hover());
        }
        let ir = Rect::from_center_size(r.center(), Vec2::splat(16.0));
        let drawn = match mask {
            Some(n) => draw_mask(ui, &mut es.assets, n, ir, pal.on_solid, clip),
            None => false,
        };
        if !drawn {
            let p = ui.painter().with_clip_rect(clip);
            widgets::draw_icon(&p, ir.shrink(1.0), *fallback, pal.on_solid);
        }
        if resp.clicked() {
            match *act {
                "save" => st.save_project(),
                "setting" => st.modal = Some(Modal::Settings(SettingsPage::Theme)),
                "import" => {
                    st.toast(ToastLevel::Info, "导入工程文件：请回到首页用「打开工程」选择 .rgpj / .emprojects");
                }
                "export" => st.modal = Some(Modal::Export),
                "exportScripts" => {
                    export_media_library_to_clipboard(ui, st);
                }
                "relocate" => {
                    let mut loc = normal_edit::load_local(ui);
                    loc.panel = if loc.panel == "relocate" { String::new() } else { "relocate".into() };
                    normal_edit::save_local(ui, loc);
                }
                "close" => st.go_home(),
                _ => {}
            }
        }
    }
    let p = ui.painter().with_clip_rect(clip);
    p.line_segment([Pos2::new(tools.left(), tools.bottom() - 0.5), Pos2::new(tools.right(), tools.bottom() - 0.5)], Stroke::new(1.0, pal.border));

    // ---- 分区 1：媒体库 ----
    let (mut y, _) = draw_sec_head(ui, es, pal, rect, tools.bottom(), "media", "媒体库", &[], clip);
    if !es.wb_fold[0] {
        let mut ry = y + 4.0;
        for ed in model::EDITORS.iter() {
            let n = es.wb_media.iter().filter(|m| ed.types.contains(&m.kind.as_str())).count();
            let row = Rect::from_min_size(Pos2::new(rect.left() + 5.0, ry), Vec2::new(rect.width() - 10.0, 24.0));
            let on = es.wb_active == format!("media-{}", ed.key);
            let resp = ui.interact(row, ui.id().with(("wb-type", ed.key)), Sense::click());
            if ry + 24.0 < rect.bottom() {
                let p = ui.painter().with_clip_rect(clip);
                if on {
                    p.rect_filled(row, 0.0, pal.hover);
                    p.rect_filled(Rect::from_min_size(row.min, Vec2::new(3.0, row.height())), 0.0, pal.accent);
                } else if resp.hovered() {
                    p.rect_filled(row, 0.0, pal.hover);
                }
                crate::svgicon::draw(&p, Rect::from_min_size(Pos2::new(row.left() + 8.0, row.center().y - 6.0), Vec2::splat(12.0)), editor_svg_icon(ed.key), pal.muted, 1.85);
                if ed.key != "Video" {
                    text(ui, clip, Rect::from_min_max(Pos2::new(row.right() - 30.0, row.top()), Pos2::new(row.right() - 8.0, row.bottom())), &n.to_string(), FS1, if on { pal.fg } else { pal.fg3 }, Align2::RIGHT_CENTER);
                }
                let label_r = Rect::from_min_max(Pos2::new(row.left() + 27.0, row.top()), Pos2::new(row.right() - 34.0, row.bottom()));
                widgets::draw_text_fit(ui, clip, label_r, &format!("{} ({})", ed.zh, ed.key), FS2, pal.fg, Align2::LEFT_CENTER);
            }
            if resp.clicked() {
                let id = format!("media-{}", ed.key);
                if !es.wb_tabs.iter().any(|t| t == &id) {
                    es.wb_tabs.push(id.clone());
                }
                es.wb_active = id.clone();
                es.wb_sel = first_media_for(es, &id);
                es.wb_filter.clear();
                es.wb_filter_open = false;
                es.wb_color_open = false;
                es.wb_grid_scroll = 0.0;
                es.wb_props_scroll = 0.0;
                es.wb_renaming = false;
                es.wb_pick_pos = false;
            }
            ry += 24.0;
        }
        let sec_bottom = (ry + 6.0).min(rect.bottom());
        let p = ui.painter().with_clip_rect(clip);
        p.line_segment([Pos2::new(rect.left(), sec_bottom - 0.5), Pos2::new(rect.right(), sec_bottom - 0.5)], Stroke::new(1.0, pal.border));
        y = sec_bottom;
    }

    // ---- 分区 2：角色配置 ----
    let heads: [(&str, &str); 2] = [("allDiffs", "总表"), ("newChar", "新增+")];
    let (ny_chars, act_chars) = draw_sec_head(ui, es, pal, rect, y, "chars", "角色配置", &heads, clip);
    y = ny_chars;
    if let Some(a) = act_chars {
        match a.as_str() {
            "allDiffs" => {
                open_char_table_tab(es);
            }
            "newChar" => {
                let cur_tsv = st.doc_raw.as_ref().and_then(|d| d["chars"].as_str()).unwrap_or("");
                let (next, new_name) = append_char_row(cur_tsv, None);
                normal_edit::apply_chars_write(st, es, &next);
                let id = format!("char-{new_name}");
                if !es.wb_tabs.iter().any(|t| t == &id) {
                    es.wb_tabs.push(id.clone());
                }
                es.wb_active = id;
                es.wb_sel.clear();
                st.toast(ToastLevel::Success, &format!("已新增角色「{new_name}」（默认差分 default）"));
            }
            _ => {}
        }
    }
    if !es.wb_fold[1] {
        let chars = es.wb_chars.clone();
        let mut ry = y + 3.0;
        for g in chars.iter() {
            let row = Rect::from_min_size(Pos2::new(rect.left() + 4.0, ry), Vec2::new(rect.width() - 8.0, 23.0));
            let on = es.wb_active == format!("char-{}", g.name);
            let resp = ui.interact(row, ui.id().with(("wb-char", g.name.as_str())), Sense::click());
            if ry + 23.0 < rect.bottom() {
                let p = ui.painter().with_clip_rect(clip);
                if on {
                    p.rect_filled(row, 0.0, pal.hover);
                    p.rect_filled(Rect::from_min_size(row.min, Vec2::new(3.0, row.height())), 0.0, pal.accent);
                } else if resp.hovered() {
                    p.rect_filled(row, 0.0, pal.hover);
                }
                p.circle_filled(Pos2::new(row.left() + 10.5, row.center().y), 3.5, g.color.unwrap_or(c(0x919191)));
                if g.diffs.len() > 1 {
                    text(ui, clip, Rect::from_min_max(Pos2::new(row.right() - 30.0, row.top()), Pos2::new(row.right() - 7.0, row.bottom())), &g.diffs.len().to_string(), FS1, pal.fg3, Align2::RIGHT_CENTER);
                }
                widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(row.left() + 21.0, row.top()), Pos2::new(row.right() - 30.0, row.bottom())), &g.name, FS2, pal.fg, Align2::LEFT_CENTER);
            }
            if resp.clicked() {
                let id = format!("char-{}", g.name);
                if !es.wb_tabs.iter().any(|t| t == &id) {
                    es.wb_tabs.push(id.clone());
                }
                es.wb_active = id;
                es.wb_sel.clear();
                es.wb_grid_scroll = 0.0;
                es.wb_renaming = false;
                es.wb_pick_pos = false;
            }
            ry += 23.0;
        }
        let sec_bottom = (ry + 4.0).min(rect.bottom());
        let p = ui.painter().with_clip_rect(clip);
        p.line_segment([Pos2::new(rect.left(), sec_bottom - 0.5), Pos2::new(rect.right(), sec_bottom - 0.5)], Stroke::new(1.0, pal.border));
        y = sec_bottom;
    }

    // ---- 分区 3：剧本文件 ----
    let heads2: [(&str, &str); 1] = [("newEp", "新增+")];
    let (ny_eps, act_eps) = draw_sec_head(ui, es, pal, rect, y, "eps", "剧本文件", &heads2, clip);
    y = ny_eps;
    if act_eps.as_deref() == Some("newEp") {
        create_new_script_episode(st, es, None);
    }
    if !es.wb_fold[2] && y < rect.bottom() {
        let row = Rect::from_min_size(Pos2::new(rect.left() + 4.0, y + 3.0), Vec2::new(rect.width() - 8.0, 23.0));
        let on = es.wb_active.starts_with("script-");
        let resp = ui.interact(row, ui.id().with("wb-ep-0"), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        if on {
            p.rect_filled(row, 0.0, pal.hover);
            p.rect_filled(Rect::from_min_size(row.min, Vec2::new(3.0, row.height())), 0.0, pal.accent);
        } else if resp.hovered() {
            p.rect_filled(row, 0.0, pal.hover);
        }
        crate::svgicon::draw(&p, Rect::from_min_size(Pos2::new(row.left() + 7.0, row.center().y - 6.0), Vec2::splat(12.0)), "book", pal.muted, 1.85);
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(row.left() + 25.0, row.top()), Pos2::new(row.right() - 8.0, row.bottom())), "当前剧本", FS2, pal.fg, Align2::LEFT_CENTER);
        if resp.clicked() {
            let id = "script-当前剧本".to_string();
            if !es.wb_tabs.iter().any(|t| t == &id) {
                es.wb_tabs.push(id.clone());
            }
            es.wb_active = id;
            es.wb_sel.clear();
            es.wb_renaming = false;
            es.wb_pick_pos = false;
        }
    }
}

// ============================ 索引/图标工具 ============================

fn editor_icon(key: &str) -> Icon {
    match key {
        "Pos" => Icon::Crosshair,
        "Text" => Icon::Book,
        "Bubble" => Icon::Sparkle,
        "Animation" => Icon::User,
        "Background" => Icon::Image,
        "Audio" => Icon::Music,
        "Video" => Icon::Film,
        _ => Icon::Layers,
    }
}

/// Web TYPE_META / EDITORS 同源的 `<symbol id="i-*">` 图标名（113 个 svgicon 全集内）。
fn editor_svg_icon(key: &str) -> &'static str {
    match key {
        "Pos" => "pin",
        "Text" => "text",
        "Bubble" => "bubble",
        "Animation" => "user",
        "Background" => "image",
        "Audio" => "volume",
        "Video" => "film",
        _ => "layers",
    }
}

/// 位置卡片缩略图：绘制背景底图（若有）或细网格底，按 1920×1080 舞台坐标映射 pos 红点。
fn draw_pos_marker_thumb(ui: &Ui, _es: &mut EchoUi, body: Rect, _ctx: &egui::Context, tex: Option<&egui::TextureHandle>, pos: Option<(f32, f32)>) {
    let clip = body.shrink(3.0);
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(clip, 2.0, c(0xf6f7f9));
    if let Some(t) = tex {
        let sz = t.size_vec2();
        if sz.x > 0.0 && sz.y > 0.0 {
            let sc = (clip.width() / sz.x).min(clip.height() / sz.y);
            let dr = Rect::from_center_size(clip.center(), sz * sc);
            p.image(t.id(), dr, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
    } else {
        for k in 1..4 {
            let fx = clip.left() + clip.width() * k as f32 / 4.0;
            let fy = clip.top() + clip.height() * k as f32 / 4.0;
            p.line_segment([Pos2::new(fx, clip.top()), Pos2::new(fx, clip.bottom())], Stroke::new(1.0, c(0xe2e6ea)));
            p.line_segment([Pos2::new(clip.left(), fy), Pos2::new(clip.right(), fy)], Stroke::new(1.0, c(0xe2e6ea)));
        }
    }
    p.rect_stroke(clip.shrink(0.5), 2.0, Stroke::new(1.0, c(0xced4da)));
    if let Some((px, py)) = pos {
        let mx = (px / 1920.0).clamp(0.0, 1.0);
        let my = (py / 1080.0).clamp(0.0, 1.0);
        let dot = Pos2::new(clip.left() + clip.width() * mx, clip.top() + clip.height() * my);
        p.circle_filled(dot, 5.5, Color32::from_rgba_unmultiplied(0xd4, 0x52, 0x9c, 60));
        p.circle_filled(dot, 3.2, c(0xd4529c));
        p.circle_stroke(dot, 3.2, Stroke::new(1.0, Color32::WHITE));
    } else {
        draw_pin(&p, Rect::from_center_size(clip.center(), Vec2::splat(26.0)), c(0x919191));
    }
}

/// 查找并绘制蒙版图标（assets/echo/icons/*.png）；素材缺失时返回 false 由调用方退回矢量图标。
fn draw_mask(ui: &Ui, assets: &mut crate::assets::Assets, name: &str, rect: Rect, tint: Color32, clip: Rect) -> bool {
    let ctx = ui.ctx().clone();
    let Some(tex) = assets.mask(&ctx, name) else { return false };
    let id = tex.id();
    let p = ui.painter().with_clip_rect(clip);
    p.image(id, rect, Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)), tint);
    true
}

fn draw_banner_backdrop(ui: &Ui, pal: &Pal, banner: Rect) {
    let clip = banner;
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(banner, 0.0, pal.banner_white);
    // repeating-radial-gradient(circle at 81% 18%, white 0 24px, ring 25px 49px)
    let center = Pos2::new(banner.left() + banner.width() * 0.81, banner.top() + banner.height() * 0.18);
    let far = [banner.left_top(), banner.right_top(), banner.left_bottom(), banner.right_bottom()]
        .iter()
        .map(|q| ((q.x - center.x).powi(2) + (q.y - center.y).powi(2)).sqrt())
        .fold(0.0f32, f32::max);
    let k_max = (far / 49.0).ceil() as i32 + 1;
    for k in (0..=k_max).rev() {
        let outer = k as f32 * 49.0 + 49.0;
        p.circle_filled(center, outer, pal.ring);
        let inner = k as f32 * 49.0 + 24.0;
        if inner > 0.0 {
            p.circle_filled(center, inner, pal.banner_white);
        }
    }
    // 横幅底部强调小条（::after）
    let bar = Rect::from_min_size(Pos2::new(banner.left() + 10.0, banner.bottom() - 22.0), Vec2::new(3.0, 14.0));
    p.rect_filled(bar, 0.0, pal.accent);
}

#[allow(clippy::too_many_arguments)]
fn draw_sec_head(ui: &mut Ui, es: &mut EchoUi, pal: &Pal, rect: Rect, y: f32, id: &str, title: &str, adds: &[(&str, &str)], clip: Rect) -> (f32, Option<String>) {
    let h = if adds.is_empty() { 28.0 } else { 30.0 };
    let area = Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(rect.width(), h));
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(area, 0.0, pal.headbar_bg);
    let idx = match id {
        "media" => 0,
        "chars" => 1,
        _ => 2,
    };
    let folded = es.wb_fold[idx];
    let centered = adds.len() < 2;
    let chev_x = if centered { area.center().x - tw(ui, title, FS2) / 2.0 - 9.0 } else { area.left() + 14.0 };
    {
        let p = ui.painter().with_clip_rect(clip);
        crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(chev_x, area.center().y), Vec2::splat(11.0)), if folded { "chevron-right" } else { "chevron-down" }, pal.headbar_fg, 1.85);
    }
    if centered {
        bold(ui, clip, Rect::from_min_size(area.min, Vec2::new(area.width(), h)), title, FS2, pal.headbar_fg, Align2::CENTER_CENTER);
    } else {
        bold(ui, clip, Rect::from_min_max(Pos2::new(area.left() + 22.0, area.top()), Pos2::new(area.right() - 8.0, area.bottom())), title, FS2, pal.headbar_fg, Align2::LEFT_CENTER);
    }
    let mut add_rects: Vec<(Rect, &str, &str)> = Vec::new();
    let mut clicked_act: Option<String> = None;
    if adds.len() == 1 {
        let (act, label) = adds[0];
        let w = tw(ui, label, FS1) + 14.0;
        add_rects.push((Rect::from_min_size(Pos2::new(area.right() - 6.0 - w, area.center().y - 10.0), Vec2::new(w, 20.0)), act, label));
    } else if adds.len() == 2 {
        let w0 = tw(ui, adds[0].1, FS1) + 14.0;
        let w1 = tw(ui, adds[1].1, FS1) + 14.0;
        let r0 = Rect::from_min_size(Pos2::new(area.right() - 8.0 - w1 - 5.0 - w0, area.center().y - 10.0), Vec2::new(w0, 20.0));
        let r1 = Rect::from_min_size(Pos2::new(area.right() - 8.0 - w1, area.center().y - 10.0), Vec2::new(w1, 20.0));
        add_rects.push((r0, adds[0].0, adds[0].1));
        add_rects.push((r1, adds[1].0, adds[1].1));
    }
    for (r, act, label) in add_rects.iter() {
        let resp = ui.interact(*r, ui.id().with(("wb-add", id, *act)), Sense::click());
        if resp.hovered() {
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(*r, 0.0, a(0x000000, 0.10));
        }
        bold(ui, clip, *r, label, FS1, pal.headbar_fg, Align2::CENTER_CENTER);
        if resp.clicked() {
            clicked_act = Some((*act).to_string());
        }
    }
    let fold_w = if centered { area.width() } else { area.width() - 110.0 };
    let head_resp = ui.interact(Rect::from_min_size(area.min, Vec2::new(fold_w, h)), ui.id().with(("wb-fold", id)), Sense::click());
    if head_resp.clicked() {
        es.wb_fold[idx] = !es.wb_fold[idx];
    }
    let p = ui.painter().with_clip_rect(clip);
    p.line_segment([Pos2::new(area.left(), area.bottom() - 0.5), Pos2::new(area.right(), area.bottom() - 0.5)], Stroke::new(1.0, pal.border));
    (area.bottom(), clicked_act)
}

// ============================ 中栏 ============================

fn draw_center(ui: &mut Ui, st: &mut AppState, es: &mut EchoUi, pal: &Pal, t: &Tokens, rect: Rect, active: &str) {
    let clip = rect;
    let tabbar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 31.0));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(tabbar, 0.0, pal.success);
    }
    let mut x = tabbar.left() + 6.0;
    let tabs = es.wb_tabs.clone();
    let mut close_req: Option<String> = None;
    for (i, id) in tabs.iter().enumerate() {
        let title = tab_title(id);
        let icon = tab_icon(id);
        let w = (9.0 + 12.0 + 5.0 + tw(ui, &title, FS2) + 5.0 + 15.0 + 6.0).min(190.0);
        let tab_r = Rect::from_min_size(Pos2::new(x, tabbar.top() + 2.0), Vec2::new(w, 27.0));
        let on = id == active;
        let resp = ui.interact(tab_r, ui.id().with(("wb-tab", i)), Sense::click());
        {
            let p = ui.painter().with_clip_rect(clip);
            if on {
                p.rect_filled(tab_r, 0.0, pal.surface);
                p.rect_filled(Rect::from_min_size(tab_r.min, Vec2::new(tab_r.width(), 2.0)), 0.0, pal.accent);
            } else if resp.hovered() {
                p.rect_filled(tab_r, 0.0, rail_hover());
            }
            let ico_r = Rect::from_min_size(Pos2::new(tab_r.left() + 9.0, tab_r.center().y - 6.0), Vec2::splat(12.0));
            widgets::draw_icon(&p, ico_r, icon, if on { pal.accent } else { pal.on_solid });
            widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(ico_r.right() + 5.0, tab_r.top()), Pos2::new(tab_r.right() - 21.0, tab_r.bottom())), &title, FS2, if on { pal.fg } else { pal.on_solid }, Align2::LEFT_CENTER);
        }
        let xr = Rect::from_center_size(Pos2::new(tab_r.right() - 13.5, tab_r.center().y), Vec2::splat(15.0));
        let xresp = ui.interact(xr, ui.id().with(("wb-tab-x", i)), Sense::click());
        {
            let p = ui.painter().with_clip_rect(clip);
            if xresp.hovered() {
                p.rect_filled(xr, 0.0, if on { pal.hover } else { rail_hover() });
            }
            widgets::draw_icon(&p, Rect::from_center_size(xr.center(), Vec2::splat(9.0)), Icon::Close, if xresp.hovered() { pal.fg } else if on { pal.fg3 } else { pal.on_solid });
        }
        if xresp.clicked() {
            close_req = Some(id.clone());
        } else if resp.clicked() {
            es.wb_active = id.clone();
            es.wb_sel = first_media_for(es, id);
            es.wb_filter.clear();
            es.wb_filter_open = false;
            es.wb_color_open = false;
            es.wb_grid_scroll = 0.0;
            es.wb_props_scroll = 0.0;
            es.wb_renaming = false;
            es.wb_pick_pos = false;
        }
        x += w + 2.0;
    }
    let new_r = Rect::from_min_size(Pos2::new(x, tabbar.top() + 3.5), Vec2::splat(24.0));
    let nresp = ui.interact(new_r, ui.id().with("wb-tab-new"), Sense::click()).on_hover_text("新开媒体页签");
    {
        let p = ui.painter().with_clip_rect(clip);
        if nresp.hovered() {
            p.rect_filled(new_r, 0.0, rail_hover());
        }
        widgets::draw_icon(&p, Rect::from_center_size(new_r.center(), Vec2::splat(12.0)), Icon::Plus, pal.on_solid);
    }
    if nresp.clicked() {
        if !es.wb_tabs.iter().any(|t| t == "media-Pos") {
            es.wb_tabs.push("media-Pos".into());
        }
        es.wb_active = "media-Pos".into();
        es.wb_sel = first_media_for(es, "media-Pos");
        es.wb_filter.clear();
        es.wb_filter_open = false;
        es.wb_renaming = false;
    }
    if let Some(cid) = close_req {
        if let Some(pos) = es.wb_tabs.iter().position(|t| t == &cid) {
            es.wb_tabs.remove(pos);
            if es.wb_active == cid {
                if es.wb_tabs.is_empty() {
                    es.wb_tabs.push("media-Pos".into());
                }
                let ni = pos.min(es.wb_tabs.len() - 1);
                es.wb_active = es.wb_tabs[ni].clone();
                es.wb_sel = first_media_for(es, &es.wb_active.clone());
                es.wb_grid_scroll = 0.0;
                es.wb_renaming = false;
            }
        }
    }

    if active == "char-table" {
        normal_edit::draw_char_table_view(ui, st, t, es, Rect::from_min_max(Pos2::new(rect.left(), tabbar.bottom()), rect.max), pal.grid_bg, pal.surface, pal.border);
        return;
    }
    if let Some(cname) = active.strip_prefix("char-") {
        draw_char_page(ui, st, es, pal, Rect::from_min_max(Pos2::new(rect.left(), tabbar.bottom()), Pos2::new(rect.right(), rect.bottom())), cname);
        return;
    }
    let Some(ed_key) = active_editor(active) else {
        return;
    };

    // ---- 工具条：搜索框 + 搜索按钮 + 筛选下拉 + 计数 ----
    let toolbar = Rect::from_min_size(Pos2::new(rect.left(), tabbar.bottom()), Vec2::new(rect.width(), 39.0));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(toolbar, 0.0, pal.surface);
        p.line_segment([Pos2::new(toolbar.left(), toolbar.bottom() - 0.5), Pos2::new(toolbar.right(), toolbar.bottom() - 0.5)], Stroke::new(1.0, pal.border));
    }
    let placeholder = format!("搜索{}名…", model::editor(ed_key).map(|e| e.zh).unwrap_or("素材"));
    let mut ox = toolbar.left() + 10.0;
    let avail = toolbar.width() - 20.0;
    let search_w = 268.0f32.min(avail);
    let btn_w = (tw(ui, "搜索", FS1) + 32.0).max(54.0);
    let input_w = (search_w - 5.0 - btn_w).max(56.0);
    let input_r = Rect::from_min_size(Pos2::new(ox, toolbar.center().y - 15.0), Vec2::new(input_w, 30.0));
    let _qresp = widgets::text_input(ui, t, input_r, "wb-search", &mut es.wb_q, &placeholder);
    let btn_r = Rect::from_min_size(Pos2::new(input_r.right() + 5.0, toolbar.center().y - 15.0), Vec2::new(btn_w, 30.0));
    let bresp = ui.interact(btn_r, ui.id().with("wb-search-btn"), Sense::click());
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(btn_r, 0.0, if bresp.is_pointer_button_down_on() { c(0x0d688c) } else if bresp.hovered() { c(0x0f6f96) } else { pal.solid });
        bold(ui, clip, btn_r, "搜索", FS1, pal.on_solid, Align2::CENTER_CENTER);
    }
    ox = btn_r.right() + 8.0;
    let mut next_x = ox;
    let opts = model::filter_options(ed_key);
    if !opts.is_empty() {
        let cur_label = if es.wb_filter.is_empty() {
            "全部".to_string()
        } else {
            opts.iter().find(|(v, _)| *v == es.wb_filter).map(|(_, l)| l.to_string()).unwrap_or_else(|| "全部".into())
        };
        let fw = tw(ui, &cur_label, FS1) + 28.0;
        let fr = Rect::from_min_size(Pos2::new(ox, toolbar.center().y - 12.0), Vec2::new(fw, 24.0));
        next_x = fr.right() + 6.0;
        let fresp = ui.interact(fr, ui.id().with("wb-filter"), Sense::click());
        {
            let p = ui.painter().with_clip_rect(clip);
            boxed(&p, fr, pal.surface, pal.border);
            widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(fr.left() + 6.0, fr.top()), Pos2::new(fr.right() - 18.0, fr.bottom())), &cur_label, FS1, pal.fg2, Align2::LEFT_CENTER);
            let p = ui.painter().with_clip_rect(clip);
            widgets::draw_icon(&p, Rect::from_center_size(Pos2::new(fr.right() - 11.0, fr.center().y), Vec2::splat(10.0)), Icon::ChevronDown, pal.fg2);
        }
        if fresp.clicked() {
            es.wb_filter_open = !es.wb_filter_open;
            es.wb_color_open = false;
        }
        if es.wb_filter_open {
            let anchor = Rect::from_min_size(Pos2::new(fr.left(), fr.bottom() + 1.0), Vec2::new(fr.width().max(96.0), 0.0));
            let mut items: Vec<(String, &str)> = vec![(String::new(), "全部")];
            items.extend(opts.iter().map(|(v, l)| (v.to_string(), *l)));
            let sel = dropdown(ui, "wb-filter-pop", anchor, &items, &es.wb_filter);
            let clicked_outside = ui.input(|i| i.pointer.any_click()) && !ui.rect_contains_pointer(Rect::from_min_max(fr.min, Pos2::new(fr.right(), fr.bottom() + 220.0)));
            if let Some(v) = sel {
                es.wb_filter = v;
                es.wb_filter_open = false;
                es.wb_sel = first_media_for(es, active);
            } else if clicked_outside {
                es.wb_filter_open = false;
            }
        }
    }
    // 工具栏右侧：智能整理按钮（Video 等空类型分类不显示）
    let mut count_left = ox;
    let can_smart = ed_key != "Video" && model::editor(ed_key).map(|e| !e.types.is_empty()).unwrap_or(false);
    if can_smart {
        let sw = 13.0 + 4.0 + tw(ui, "智能整理", FS1) + 16.0;
        if next_x + sw < toolbar.right() - 96.0 {
            let sr = Rect::from_min_size(Pos2::new(next_x, toolbar.center().y - 12.0), Vec2::new(sw, 24.0));
            let sresp = ui
                .interact(sr, ui.id().with("wb-smart"), Sense::click())
                .on_hover_text("根据名称算法自动匹配并整理未分组素材到文件夹");
            let p = ui.painter().with_clip_rect(clip);
            if sresp.hovered() {
                p.rect_filled(sr, 2.0, pal.accent);
                p.rect_stroke(sr.shrink(0.5), 2.0, Stroke::new(1.0, pal.accent));
            } else {
                p.rect_filled(sr, 2.0, normal_folders::accent_soft(pal));
                p.rect_stroke(sr.shrink(0.5), 2.0, Stroke::new(1.0, normal_folders::accent_line(pal)));
            }
            let fg = if sresp.hovered() { pal.on_solid } else { pal.accent_ink };
            crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(sr.left() + 11.0, sr.center().y), Vec2::splat(13.0)), "sparkle", fg, 1.85);
            bold(ui, clip, Rect::from_min_max(Pos2::new(sr.left() + 20.0, sr.top()), Pos2::new(sr.right() - 4.0, sr.bottom())), "智能整理", FS1, fg, Align2::LEFT_CENTER);
            if sresp.clicked() {
                smart_folders::open(st, es, ed_key);
            }
            count_left = sr.right() + 8.0;
        }
    }

    let all_items = filtered_media(es, ed_key);
    let list_len = all_items.len();
    let searching = !es.wb_q.trim().is_empty() || !es.wb_filter.is_empty();
    let mut fui = normal_folders::load_ui(ui);
    let view = normal_folders::build_view(&es.wb_media_src, &es.wb_media, &mut fui, ed_key, all_items, searching);
    let count_text = if let Some(f) = &view.folder {
        f.items.len().to_string()
    } else if !view.folders.is_empty() {
        format!("{} 文件夹 · {}", view.folders.len(), list_len)
    } else {
        list_len.to_string()
    };
    text(ui, clip, Rect::from_min_max(Pos2::new(count_left, toolbar.top()), Pos2::new(toolbar.right() - 10.0, toolbar.bottom())), &count_text, FS1, pal.fg3, Align2::RIGHT_CENTER);

    // ---- 文件夹面包屑（进入文件夹时）----
    let mut grid_top = toolbar.bottom();
    if let Some(folder) = &view.folder {
        let crumb_h = 36.0;
        let crumb_rect = Rect::from_min_size(Pos2::new(rect.left(), grid_top), Vec2::new(rect.width(), crumb_h));
        normal_folders::draw_crumb(ui, es, pal, &mut fui, ed_key, folder, crumb_rect);
        grid_top += crumb_h;
    }

    // ---- 卡片网格（3 列等宽，gap 6，padding 6，底色 #e9e9e9）----
    let grid_area = Rect::from_min_max(Pos2::new(rect.left(), grid_top), Pos2::new(rect.right(), rect.bottom() - ACTIONS_H));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(grid_area, 0.0, pal.grid_bg);
    }
    let card_w = (grid_area.width() - 24.0) / 3.0;
    let body_h = card_w * 0.89;
    let card_h = HEAD_H + body_h + 2.0;
    let total = view.folders.len() + view.items.len();
    let rows = (total as f32 / 3.0).ceil() as usize;
    let content_h = 12.0 + rows as f32 * (card_h + 6.0) - if rows > 0 { 6.0 } else { 0.0 };
    es.wb_grid_scroll = scroll_y(ui, grid_area, es.wb_grid_scroll, content_h + ACTIONS_H);
    let scroll = es.wb_grid_scroll;
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let mut entry_rects: Vec<Rect> = Vec::new();
    let mut folder_rects: Vec<(String, Rect)> = Vec::new();
    let mut drag_stopped: Option<Vec<String>> = None;
    for i in 0..total {
        let col = (i % 3) as f32;
        let row = (i / 3) as f32;
        let cr = Rect::from_min_size(
            Pos2::new(grid_area.left() + 6.0 + col * (card_w + 6.0), grid_area.top() + 6.0 + row * (card_h + 6.0) - scroll),
            Vec2::new(card_w, card_h),
        );
        if cr.bottom() < grid_area.top() - 2.0 || cr.top() > grid_area.bottom() + 2.0 {
            continue;
        }
        if i < view.folders.len() {
            let f = view.folders[i].clone();
            folder_rects.push((f.id.clone(), cr));
            let drop_over = fui.drag.is_some() && pointer.map(|p| cr.contains(p)).unwrap_or(false);
            normal_folders::draw_folder_card(ui, st, es, pal, grid_area, cr, ed_key, &f, &mut fui, drop_over);
        } else {
            let m = &view.items[i - view.folders.len()];
            let sel = es.wb_sel == m.name;
            let badge = if view.searching { view.owner.get(&m.name).map(|s| s.as_str()) } else { None };
            let resp = ui.interact(cr, ui.id().with(("wb-card", i, m.name.as_str())), Sense::click_and_drag());
            draw_card(ui, st, es, pal, grid_area, cr, m, sel, resp.hovered(), body_h, badge);
            if resp.drag_started() {
                let names = if fui.multi.len() > 1 && fui.multi.iter().any(|n| n == &m.name) {
                    fui.multi.clone()
                } else {
                    vec![m.name.clone()]
                };
                fui.drag = Some(normal_folders::DragState { names });
            }
            if resp.drag_stopped() {
                if let Some(d) = fui.drag.as_ref() {
                    drag_stopped = Some(d.names.clone());
                }
            }
            if resp.secondary_clicked() {
                let pos = ui.input(|i| i.pointer.latest_pos()).unwrap_or_else(|| cr.center());
                let picked = if fui.multi.len() > 1 && fui.multi.iter().any(|n| n == &m.name) {
                    fui.multi.clone()
                } else {
                    vec![m.name.clone()]
                };
                es.wb_sel = m.name.clone();
                fui.sel_folder = None;
                es.wb_renaming = false;
                es.wb_pick_pos = false;
                es.wb_color_open = false;
                fui.menu = Some(normal_folders::open_card_menu(pos, ed_key, &m.name, picked, &es.wb_media_src, &es.wb_media));
            }
            if resp.clicked() {
                let mods = ui.input(|i| i.modifiers);
                es.wb_sel = m.name.clone();
                es.wb_renaming = false;
                es.wb_pick_pos = false;
                es.wb_color_open = false;
                fui.sel_folder = None;
                if mods.ctrl || mods.command {
                    if let Some(pos) = fui.multi.iter().position(|n| n == &m.name) {
                        fui.multi.remove(pos);
                    } else {
                        fui.multi.push(m.name.clone());
                    }
                    if fui.multi.is_empty() {
                        fui.multi.push(m.name.clone());
                    }
                } else if mods.shift && !fui.multi.is_empty() {
                    let names: Vec<&str> = view.items.iter().map(|x| x.name.as_str()).collect();
                    let anchor = fui.multi.last().cloned().unwrap_or_default();
                    let a = names.iter().position(|n| *n == anchor);
                    let b = names.iter().position(|n| *n == m.name);
                    if let (Some(a), Some(b)) = (a, b) {
                        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                        fui.multi = names[lo..=hi].iter().map(|s| s.to_string()).collect();
                    } else {
                        fui.multi = vec![m.name.clone()];
                    }
                } else {
                    fui.multi = vec![m.name.clone()];
                }
            }
        }
        entry_rects.push(cr);
    }
    // 拖拽松手命中文件夹条目 → 移入
    if let Some(names) = drag_stopped {
        if !names.is_empty() {
            if let Some(pos) = ui.input(|i| i.pointer.latest_pos()).or(pointer) {
                if let Some((fid, _)) = folder_rects.iter().find(|(_, r)| r.contains(pos)) {
                    normal_folders::run_action(
                        st,
                        es,
                        &mut fui,
                        normal_folders::Action::MoveTo { type_key: ed_key.to_string(), names, folder_id: fid.clone() },
                    );
                }
            }
        }
        fui.drag = None;
    }
    let overlay_busy = fui.menu.is_some()
        || fui.prompt.is_some()
        || fui.confirm.is_some()
        || fui.picker.is_some()
        || fui.anim_drop.is_some()
        || smart_folders::is_open();
    // 空白处右键菜单
    if !overlay_busy && fui.menu.is_none() && ui.input(|i| i.pointer.secondary_clicked()) {
        if let Some(pos) = ui.input(|i| i.pointer.latest_pos()) {
            if grid_area.contains(pos) && !entry_rects.iter().any(|r| r.contains(pos)) {
                let cur_folder = normal_folders::current_folder(&es.wb_media_src, &es.wb_media, ed_key, &fui.open);
                fui.menu = Some(normal_folders::open_blank_menu(pos, ed_key, cur_folder.as_ref()));
            }
        }
    }
    // 空态
    if total == 0 {
        let (title, hint): (String, String) = if view.folder.is_some() {
            ("文件夹是空的".into(), "右键其他立绘选择「移到文件夹」或直接拖入这个文件夹。".into())
        } else if searching {
            (
                "没有匹配的素材".into(),
                if !es.wb_q.trim().is_empty() {
                    format!("关键词「{}」没有命中结果，清空筛选可查看全部分类。", es.wb_q.trim())
                } else {
                    "当前类型筛选下没有素材，清空筛选可查看全部。".into()
                },
            )
        } else {
            ("这个分类下没有材料".into(), "可以在左侧切换分类，或导入新的素材。".into())
        };
        let cx = grid_area.center().x;
        let cy = grid_area.top() + 86.0;
        let ic = if view.folder.is_some() { "folder" } else if searching { "search" } else { "library-big" };
        {
            let p = ui.painter().with_clip_rect(clip);
            crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(cx, cy - 28.0), Vec2::splat(34.0)), ic, pal.fg3, 1.85);
        }
        bold(ui, clip, Rect::from_min_size(Pos2::new(grid_area.left() + 20.0, cy + 4.0), Vec2::new(grid_area.width() - 40.0, 24.0)), &title, FS3, pal.fg2, Align2::CENTER_CENTER);
        text(ui, clip, Rect::from_min_size(Pos2::new(grid_area.left() + 20.0, cy + 28.0), Vec2::new(grid_area.width() - 40.0, 22.0)), &hint, FS2, pal.fg3, Align2::CENTER_CENTER);
        if searching {
            let bw = (tw(ui, "清空筛选", FS1) + 28.0).max(80.0);
            let br = Rect::from_center_size(Pos2::new(cx, cy + 68.0), Vec2::new(bw, 26.0));
            if widgets::button_ex(ui, "wb-empty-clear", br, "清空筛选", BtnStyle::Secondary, t, true, Some(11.0)).clicked() {
                es.wb_q.clear();
                es.wb_filter.clear();
                es.wb_filter_open = false;
                fui.multi.clear();
                es.wb_sel = first_media_for(es, active);
            }
        }
    }
    // 键盘：F2 改名（文件夹/素材）、Delete 删除（确认守护）
    if !overlay_busy && !ui.ctx().wants_keyboard_input() {
        if ui.input(|i| i.key_pressed(Key::F2)) {
            if let Some(fid) = fui.sel_folder.clone() {
                if let Some(f) = normal_folders::find_folder(&es.wb_media_src, ed_key, &fid, &es.wb_media) {
                    fui.prompt = Some(normal_folders::rename_folder_prompt(ed_key, &f));
                }
            } else if !es.wb_sel.is_empty() {
                es.wb_renaming = true;
                es.wb_rename_buf = es.wb_sel.clone();
            }
        }
        if ui.input(|i| i.key_pressed(Key::Delete)) {
            if let Some(fid) = fui.sel_folder.clone() {
                if let Some(f) = normal_folders::find_folder(&es.wb_media_src, ed_key, &fid, &es.wb_media) {
                    fui.confirm = Some(normal_folders::delete_folder_confirm(ed_key, &f));
                }
            } else {
                let mut targets = if fui.multi.len() > 1 {
                    fui.multi.clone()
                } else if !es.wb_sel.is_empty() {
                    vec![es.wb_sel.clone()]
                } else {
                    Vec::new()
                };
                targets.retain(|n| es.wb_media.iter().any(|m| &m.name == n));
                if !targets.is_empty() {
                    fui.confirm = Some(normal_folders::delete_media_confirm(ed_key, &targets));
                }
            }
        }
    }
    normal_folders::save_ui(ui, fui);
}

fn tab_title(id: &str) -> String {
    if id == "char-table" {
        return "角色总表".to_string();
    }
    if let Some(k) = id.strip_prefix("media-") {
        return format!("媒体-{}", model::editor(k).map(|e| e.zh).unwrap_or(k));
    }
    if let Some(n) = id.strip_prefix("char-") {
        return format!("角色-{n}");
    }
    if let Some(ep) = id.strip_prefix("script-") {
        return format!("剧本-{ep}");
    }
    id.to_string()
}

fn tab_svg_icon(id: &str) -> &'static str {
    if id == "char-table" { return "layers"; }
    if let Some(k) = id.strip_prefix("media-") { return editor_svg_icon(k); }
    if id.starts_with("char-") { return "user"; }
    "book"
}

#[allow(dead_code)]
fn tab_icon(id: &str) -> Icon {
    if id == "char-table" {
        return Icon::Layers;
    }
    if let Some(k) = id.strip_prefix("media-") {
        return editor_icon(k);
    }
    if id.starts_with("char-") {
        return Icon::User;
    }
    Icon::Book
}

/// 一张素材卡片：22px 头（圆点 / 标题 / 类型徽章）+ 1.05 宽高比预览体。
#[allow(clippy::too_many_arguments)]
fn draw_card(ui: &Ui, st: &AppState, es: &mut EchoUi, pal: &Pal, clip: Rect, r: Rect, m: &MediaItem, sel: bool, hovered: bool, body_h: f32, folder_badge: Option<&str>) {
    let label = m.arg("label_color").and_then(|k| model::LABEL_COLORS.iter().find(|(key, _, _, _)| *key == k));
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(r, 0.0, pal.surface);
    p.rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.0, if sel || hovered { pal.accent } else { pal.border }));
    let head = Rect::from_min_size(r.min + Vec2::new(1.0, 1.0), Vec2::new(r.width() - 2.0, HEAD_H));
    let (bg, fg) = if let Some((_, _, _, hex)) = label {
        (c(*hex), ink_on(c(*hex)))
    } else if sel {
        (pal.solid, pal.on_solid)
    } else {
        (pal.info, pal.fg)
    };
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(head, 0.0, bg);
    let badge = model::card_kind_label(&m.kind);
    let badge_w = if badge.is_empty() { 0.0 } else { tw(ui, badge, FS1) + 8.0 };
    let badge_r = Rect::from_min_size(Pos2::new(head.right() - 7.0 - badge_w, head.center().y - 8.0), Vec2::new(badge_w, 16.0));
    if label.is_none() {
        p.circle_filled(Pos2::new(head.left() + 11.0, head.center().y), 4.0, model::type_color(&m.kind));
    }
    let title_l = head.left() + if label.is_some() { 7.0 } else { 19.0 };
    let title_right = if badge.is_empty() { head.right() - 6.0 } else { (badge_r.left() - 6.0).max(title_l + 10.0) };
    bold_fit(ui, clip, Rect::from_min_max(Pos2::new(title_l, head.top()), Pos2::new(title_right, head.bottom())), &m.name, FS2, fg);
    if !badge.is_empty() {
        let p = ui.painter().with_clip_rect(clip);
        let bc = Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), (255.0 * 0.88) as u8);
        p.rect_stroke(badge_r, 2.0, Stroke::new(1.0, bc));
        text(ui, clip, badge_r, badge, FS1, bc, Align2::CENTER_CENTER);
    }
    let body = Rect::from_min_max(Pos2::new(r.left() + 1.0, head.bottom()), Pos2::new(r.right() - 1.0, (head.bottom() + body_h).min(r.bottom() - 1.0)));
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(body, 0.0, pal.surface);
    if sel {
        // 选中：左侧 3px 青蓝竖条（Web 用 inset box-shadow，盖在底色之上）
        p.rect_filled(Rect::from_min_size(r.min + Vec2::new(1.0, 1.0), Vec2::new(3.0, r.height() - 2.0)), 0.0, pal.accent);
    }
    let center = body.center();
    match m.kind.as_str() {
        "Bubble" | "Balloon" | "DynamicBubble" | "ChatWindow" => {
            let p = ui.painter().with_clip_rect(clip);
            widgets::draw_icon(&p, Rect::from_center_size(Pos2::new(center.x, center.y - 10.0), Vec2::splat(22.0)), Icon::Sparkle, pal.fg3);
            let meta = format!("{} · 测试气泡", model::card_kind_label(&m.kind));
            widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(body.left() + 8.0, center.y + 8.0), Pos2::new(body.right() - 8.0, center.y + 26.0)), &meta, FS1, pal.fg3, Align2::CENTER_CENTER);
        }
        "BGM" | "Audio" => {
            let p = ui.painter().with_clip_rect(clip);
            widgets::draw_icon(&p, Rect::from_center_size(Pos2::new(center.x - 28.0, center.y), Vec2::splat(26.0)), Icon::Music, pal.fg3);
            text(ui, clip, Rect::from_min_size(Pos2::new(center.x - 10.0, center.y - 12.0), Vec2::new(80.0, 24.0)), &m.kind, FS2, pal.fg3, Align2::LEFT_CENTER);
        }
        "BezierCurve" => {
            let p = ui.painter().with_clip_rect(clip);
            let r2 = Rect::from_center_size(center, Vec2::new(body.width() * 0.72, body.height() * 0.56));
            let pts = [
                Pos2::new(r2.left(), r2.bottom()),
                Pos2::new(r2.left() + r2.width() * 0.28, r2.top() - 6.0),
                Pos2::new(r2.left() + r2.width() * 0.7, r2.top() - 6.0),
                Pos2::new(r2.right(), r2.bottom() - r2.height() * 0.2),
            ];
            let mut prev = pts[0];
            for i in 1..=24 {
                let tt = i as f32 / 24.0;
                let q = bezier(&pts, tt);
                p.line_segment([prev, q], Stroke::new(2.0, if pal.dark { c(0xad6cd9) } else { c(0x5555cc) }));
                prev = q;
            }
        }
        "PosGrid" => {
            let p = ui.painter().with_clip_rect(clip);
            let r2 = Rect::from_center_size(center, Vec2::splat(body.height() * 0.62));
            for i in 0..=4 {
                let f = i as f32 / 4.0;
                p.line_segment([Pos2::new(r2.left() + r2.width() * f, r2.top()), Pos2::new(r2.left() + r2.width() * f, r2.bottom())], Stroke::new(1.0, pal.border));
                p.line_segment([Pos2::new(r2.left(), r2.top() + r2.height() * f), Pos2::new(r2.right(), r2.top() + r2.height() * f)], Stroke::new(1.0, pal.border));
            }
        }
        "Pos" | "FreePos" => {
            // 位置卡片：在背景底图上标出 pos 点位（没有底图则用网格底）
            let ctx = ui.ctx().clone();
            let bkey = m.arg("bg").or_else(|| m.arg("background")).unwrap_or("");
            let tex = if bkey.is_empty() { None } else { normal_edit::media_image_texture(&ctx, &st.backend.base_url(), bkey) };
            draw_pos_marker_thumb(ui, es, body, &ctx, tex.as_ref(), m.pos());
            if let Some((px, py)) = m.pos() {
                let p = ui.painter().with_clip_rect(clip);
                widgets::draw_text(ui, body, Rect::from_min_max(Pos2::new(body.left(), body.bottom() - 20.0), Pos2::new(body.right(), body.bottom() - 3.0)),
                    &format!("({}, {})", px as i32, py as i32), FS1, pal.fg2, Align2::CENTER_CENTER);
            }
        }
        "Animation" | "Sprite" | "GroupedAnimation" | "BuiltInAnimation" => {
            let key = normal_edit::resolve_card_portrait_key(st, es, m);
            let ctx = ui.ctx().clone();
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(body.shrink(3.0), 2.0, if pal.dark { c(0x262b33) } else { c(0xf3f5f7) });
            let mut drawn = false;
            if !key.is_empty() {
                let tex = if !key.ends_with(".png") || !key.contains('/') && !key.contains('\\') && !key.contains(':') {
                    if let Some(t) = es.assets.portrait(&ctx, &key) { Some(t.clone()) } else { normal_edit::media_image_texture(&ctx, &st.backend.base_url(), &key) }
                } else {
                    normal_edit::media_image_texture(&ctx, &st.backend.base_url(), &key)
                };
                if let Some(tex) = tex {
                    let size = tex.size_vec2();
                    if size.x > 0.0 && size.y > 0.0 {
                        let avail = body.shrink(6.0).size();
                        let sc = (avail.x / size.x).min(avail.y / size.y);
                        let dr = Rect::from_center_size(body.center(), size * sc);
                        p.image(tex.id(), dr, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                        drawn = true;
                    }
                }
            }
            if !drawn {
                let _ = normal_edit::portrait_texture(&ctx, es, &key);
                let p = ui.painter().with_clip_rect(clip);
                crate::svgicon::draw(&p, Rect::from_center_size(center, Vec2::splat(30.0)), "user", c(0x919191), 1.85);
            }
        }
        "Background" => {
            let fp = m.arg("filepath").or_else(|| m.arg("image")).unwrap_or("").trim().trim_matches(['\'', '"']);
            let key = if fp.is_empty() { m.name.clone() } else { fp.to_string() };
            let ctx = ui.ctx().clone();
            let tex = normal_edit::media_image_texture(&ctx, &st.backend.base_url(), &key);
            if let Some(tex) = tex {
                let p = ui.painter().with_clip_rect(clip);
                let size = tex.size_vec2();
                if size.x > 0.0 && size.y > 0.0 {
                    let avail = body.size();
                    let sc = (avail.x / size.x).min(avail.y / size.y);
                    let dr = Rect::from_center_size(body.center(), size * sc);
                    p.image(tex.id(), dr, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    p.rect_stroke(dr.shrink(0.5), 0.0, Stroke::new(1.0, pal.border));
                }
            }
            let p = ui.painter().with_clip_rect(clip);
            crate::svgicon::draw(&p, Rect::from_center_size(center, Vec2::splat(30.0)), "image", c(0x919191), 1.85);
        }
        _ => {
            let p = ui.painter().with_clip_rect(clip);
            let name = match m.kind.as_str() {
                "Text" | "RichText" | "StrokeText" | "HPLabel" => "text",
                _ => "crosshair",
            };
            crate::svgicon::draw(&p, Rect::from_center_size(center, Vec2::splat(28.0)), name, c(0x919191), 1.85);
        }
    }
    // 搜索穿透时的「所在文件夹」角标（对齐 `.en-card-folder`）
    if let Some(folder_name) = folder_badge {
        normal_folders::draw_card_folder_badge(ui, pal, clip, body, folder_name);
    }
}

/// 图钉线稿（对应 Web sprite 的 `#i-pin`：帽沿 + 收腰 + 喇叭底 + 针）。
fn draw_pin(p: &egui::Painter, r: Rect, color: Color32) {
    let (x, y, s) = (r.left(), r.top(), r.width());
    let pts: Vec<Pos2> = [
        (0.30, 0.10),
        (0.70, 0.10),
        (0.70, 0.24),
        (0.58, 0.34),
        (0.58, 0.54),
        (0.76, 0.70),
        (0.24, 0.70),
        (0.42, 0.54),
        (0.42, 0.34),
        (0.30, 0.24),
    ]
    .iter()
    .map(|(a, b)| Pos2::new(x + a * s, y + b * s))
    .collect();
    p.add(egui::Shape::closed_line(pts, Stroke::new(1.55, color)));
    p.line_segment([Pos2::new(x + 0.5 * s, y + 0.70 * s), Pos2::new(x + 0.5 * s, y + 0.93 * s)], Stroke::new(1.55, color));
}

fn ink_on(bg: Color32) -> Color32 {
    let lum = 0.299 * bg.r() as f32 + 0.587 * bg.g() as f32 + 0.114 * bg.b() as f32;
    if lum > 150.0 {
        c(0x111111)
    } else {
        c(0xffffff)
    }
}

fn bezier(p: &[Pos2; 4], t: f32) -> Pos2 {
    let u = 1.0 - t;
    let x = u * u * u * p[0].x + 3.0 * u * u * t * p[1].x + 3.0 * u * t * t * p[2].x + t * t * t * p[3].x;
    let y = u * u * u * p[0].y + 3.0 * u * u * t * p[1].y + 3.0 * u * t * t * p[2].y + t * t * t * p[3].y;
    Pos2::new(x, y)
}

fn draw_char_page(ui: &mut Ui, st: &AppState, es: &mut EchoUi, pal: &Pal, area: Rect, cname: &str) {
    let clip = area;
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(area, 0.0, pal.grid_bg);
    let ch: Option<CharGroup> = es.wb_chars.iter().find(|g| g.name == cname).cloned();
    let Some(g) = ch else { return };
    let card_w = (area.width() - 24.0) / 3.0;
    let body_h = card_w * 0.89;
    let card_h = HEAD_H + body_h + 2.0;
    let rows = (g.diffs.len() as f32 / 3.0).ceil() as usize;
    let content_h = 12.0 + rows as f32 * (card_h + 6.0);
    es.wb_grid_scroll = scroll_y(ui, area, es.wb_grid_scroll, content_h);
    let scroll = es.wb_grid_scroll;
    for (i, diff) in g.diffs.iter().enumerate() {
        let col = (i % 3) as f32;
        let row = (i / 3) as f32;
        let r = Rect::from_min_size(Pos2::new(area.left() + 6.0 + col * (card_w + 6.0), area.top() + 6.0 + row * (card_h + 6.0) - scroll), Vec2::new(card_w, card_h));
        if r.bottom() < area.top() || r.top() > area.bottom() {
            continue;
        }
        let sel = es.wb_sel == format!("{}:{}", cname, diff);
        let resp = ui.interact(r, ui.id().with(("wb-diff", i)), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(r, 0.0, pal.surface);
        p.rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.0, if sel { pal.accent } else { pal.border }));
        if sel {
            p.rect_filled(Rect::from_min_size(r.min + Vec2::new(1.0, 1.0), Vec2::new(3.0, r.height() - 2.0)), 0.0, pal.accent);
        }
        let head = Rect::from_min_size(r.min + Vec2::new(1.0, 1.0), Vec2::new(r.width() - 2.0, HEAD_H));
        p.rect_filled(head, 0.0, pal.head_bg);
        bold(ui, clip, Rect::from_min_max(Pos2::new(head.left() + 7.0, head.top()), Pos2::new(head.right() - 7.0, head.bottom())), diff, FS2, pal.head_fg, Align2::LEFT_CENTER);
        let body = Rect::from_min_max(Pos2::new(r.left() + 1.0, head.bottom()), Pos2::new(r.right() - 1.0, r.bottom() - 1.0));
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(body, 0.0, pal.surface);
        let doc_val = st.doc_raw.clone().unwrap_or(serde_json::Value::Null);
        let pkey = normal_edit::resolve_portrait_key(&doc_val, &es.wb_media_src, cname, diff);
        normal_edit::draw_portrait_in_rect(ui, es, body, clip, &pkey, c(0x919191));
        if resp.clicked() {
            es.wb_sel = format!("{cname}:{diff}");
        }
    }
}

// ============================ 底栏（新增素材）============================

fn draw_actions(ui: &mut Ui, st: &mut AppState, es: &mut EchoUi, pal: &Pal, center: Rect, active: &str) {
    let bar = Rect::from_min_max(Pos2::new(center.left(), center.bottom() - ACTIONS_H), center.max);
    let clip = ui.clip_rect();
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(bar, 0.0, pal.solid);
    }
    let Some(ed_key) = active_editor(active) else { return };
    let btns = model::new_buttons(ed_key);
    if btns.is_empty() {
        return;
    }
    let pad = 6.0;
    let gap = 4.0;
    let n = btns.len() as f32;
    let bw = (bar.width() - pad * 2.0 - gap * (n - 1.0)) / n;
    for (i, (kind, label)) in btns.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(bar.left() + pad + i as f32 * (bw + gap), bar.top() + 2.0), Vec2::new(bw, 44.0));
        let resp = ui.interact(r, ui.id().with(("wb-new", i)), Sense::click());
        if resp.hovered() {
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(r, 0.0, rail_hover());
        }
        let group = match *kind {
            "Pos" | "FreePos" | "PosGrid" | "BezierCurve" => "Pos",
            "Text" | "RichText" | "StrokeText" | "HPLabel" => "Text",
            "Bubble" | "Balloon" | "DynamicBubble" | "ChatWindow" => "Bubble",
            "Animation" | "Sprite" | "Spine" | "Live2D" | "GroupedAnimation" | "BuiltInAnimation" => "Animation",
            "Background" => "Background",
            _ => "Audio",
        };
        let icon = editor_icon(group);
        let twd = tw(ui, label, FS3);
        let total = 18.0 + 7.0 + twd;
        let start = r.center().x - total / 2.0;
        {
            let p = ui.painter().with_clip_rect(clip);
            let _ = icon;
            crate::svgicon::draw(&p, Rect::from_center_size(Pos2::new(start + 9.0, r.center().y), Vec2::splat(18.0)), editor_svg_icon(group), pal.on_solid, 1.85);
        }
        bold(ui, clip, Rect::from_min_max(Pos2::new(start + 25.0, r.top()), Pos2::new(r.right(), r.bottom())), label, FS3, pal.on_solid, Align2::LEFT_CENTER);
        if resp.clicked() {
            create_new_media(st, es, kind);
        }
    }
    let _ = es;
}

// ============================ 右栏：画布 + 属性 ============================

fn draw_right(ui: &mut Ui, st: &mut AppState, es: &mut EchoUi, pal: &Pal, t: &Tokens, rect: Rect, active: &str) {
    let clip = rect;
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(rect, 0.0, pal.surface);
    p.line_segment([Pos2::new(rect.left() + 0.5, rect.top()), Pos2::new(rect.left() + 0.5, rect.bottom())], Stroke::new(1.0, pal.border));

    if let Some(cname) = active.strip_prefix("char-") {
        let mut loc = normal_edit::load_local(ui);
        normal_edit::draw_char_props_right(ui, st, t, es, pal.surface, rect, cname, &mut loc);
        normal_edit::save_local(ui, loc);
        return;
    }

    // 画布：clamp(242px, 24vw, 46vh)
    let win_w = rect.width() / 0.37;
    let win_h = rect.height() + 64.0;
    let canvas_h = (win_w * 0.24).clamp(242.0, (win_h * 0.46).max(242.0));
    let canvas = Rect::from_min_size(rect.min, Vec2::new(rect.width(), canvas_h));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(canvas, 0.0, pal.surface);
        p.line_segment([Pos2::new(canvas.left(), canvas.bottom() - 0.5), Pos2::new(canvas.right(), canvas.bottom() - 0.5)], Stroke::new(1.0, pal.border));
    }
    let vp_w = canvas.width() - 12.0;
    let row3_h = 26.0;
    let vp_h = canvas_h - 1.0 - row3_h;
    let vp = Rect::from_min_size(canvas.min, Vec2::new(vp_w, vp_h));

    let media = selected_media(es, active);
    let stage_w = 1920.0f32;
    let stage_h = 1080.0f32;
    let scale = ((vp.width() / stage_w).min(vp.height() / stage_h)).max(0.01);
    let scale_r = (scale * 1000.0).round() / 1000.0;
    let iw = stage_w * scale_r;
    let ih = stage_h * scale_r;
    let ix = vp.left() + (vp.width() - iw) / 2.0;
    let iy = vp.top() + (vp.height() - ih) / 2.0;
    let inner = Rect::from_min_size(Pos2::new(ix, iy), Vec2::new(iw, ih));

    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(vp, 0.0, pal.surface);
    }
    // 坐标纸：assets/echo/canvas.png（1920×1920 棋盘 + 刻度数字；只取左上 1920×1080）
    let ctx = ui.ctx().clone();
    let drew = if let Some(tex) = es.assets.canvas(&ctx) {
        let id = tex.id();
        {
            let p = ui.painter().with_clip_rect(vp);
            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 0.5625));
            p.image(id, inner, uv, if pal.dark { Color32::from_rgb(0xdd, 0xdd, 0xdd) } else { Color32::WHITE });
        }
        true
    } else {
        false
    };
    if !drew {
        // 回退：程序化棋盘（100px 格）
        let p = ui.painter().with_clip_rect(vp);
        let cell = 100.0 * scale_r;
        let cols = (iw / cell).ceil() as i32;
        let rows = (ih / cell).ceil() as i32;
        for ry in 0..rows {
            for cx in 0..cols {
                let dark_cell = (cx + ry) % 2 == 1;
                let cr = Rect::from_min_size(Pos2::new(ix + cx as f32 * cell, iy + ry as f32 * cell), Vec2::new(cell, cell)).intersect(inner);
                if cr.width() > 0.5 && cr.height() > 0.5 {
                    p.rect_filled(cr, 0.0, if dark_cell { c(0xe6e6e6) } else { c(0xffffff) });
                }
            }
        }
    }
    // 刻度数字（Web 的 .cv-ruler-x / .cv-ruler-y：每 100 舞台像素一个 11px 刻度，居中压在网格线上）
    {
        let mut i = 0;
        loop {
            let x = ix + i as f32 * 100.0 * scale_r;
            if x > vp.right() - 6.0 {
                break;
            }
            text(ui, vp, Rect::from_center_size(Pos2::new(x, vp.top() + 11.0), Vec2::new(18.0, 14.0)), &i.to_string(), FS1, pal.fg3, Align2::CENTER_CENTER);
            i += 1;
        }
        let mut j = 1;
        loop {
            let y = iy + j as f32 * 100.0 * scale_r;
            if y > vp.bottom() - 4.0 {
                break;
            }
            text(ui, vp, Rect::from_min_max(Pos2::new(vp.left() + 6.0, y - 7.0), Pos2::new(vp.left() + 30.0, y + 7.0)), &j.to_string(), FS1, pal.fg3, Align2::LEFT_CENTER);
            j += 1;
        }
    }
    // 左上原点十字（对照 Web cv-cross）
    {
        let p = ui.painter().with_clip_rect(vp);
        let cx = Pos2::new(ix, iy);
        let s = 5.0;
        let col = c(0x666666);
        p.line_segment([Pos2::new(cx.x - s, cx.y), Pos2::new(cx.x + s, cx.y)], Stroke::new(1.0, col));
        p.line_segment([Pos2::new(cx.x, cx.y - s), Pos2::new(cx.x, cx.y + s)], Stroke::new(1.0, col));
    }
    {
        let p = ui.painter().with_clip_rect(vp);
        p.rect_stroke(vp.shrink(0.5), 0.0, Stroke::new(1.0, c(0xbfc6cd)));
    }
    if es.wb_pick_pos {
        let p = ui.painter().with_clip_rect(vp);
        p.rect_stroke(vp.shrink(1.0), 0.0, Stroke::new(2.0, pal.accent));
    }

    let has_obj = media.is_some();
    let hint = if es.wb_pick_pos && has_obj {
        "在画布上点一下设置位置（Esc 取消） · Tab 全屏"
    } else if has_obj {
        "拖彩色点调位置 · Ctrl+Alt+E 固定预览 · Tab 全屏"
    } else {
        "1920×1080 舞台"
    };
    let row3 = Rect::from_min_size(Pos2::new(canvas.left(), vp.bottom()), Vec2::new(canvas.width(), row3_h));
    text(ui, clip, Rect::from_min_max(Pos2::new(row3.left() + 8.0, row3.top()), Pos2::new(row3.right() - 140.0, row3.bottom())), hint, FS1, pal.fg3, Align2::LEFT_CENTER);
    let zoom = if has_obj { "1920×1080 · 100%" } else { "1920×1080" };
    text(ui, clip, Rect::from_min_max(Pos2::new(row3.right() - 200.0, row3.top()), Pos2::new(row3.right(), row3.bottom())), zoom, FS1, pal.fg3, Align2::RIGHT_CENTER);

    // 画布点选位置 → 写回媒体 pos
    if es.wb_pick_pos {
        let click = ui.interact(vp, ui.id().with("wb-cv-pick"), Sense::click());
        if click.clicked() {
            if let (Some(pos), Some(m)) = (click.interact_pointer_pos(), media.clone()) {
                let x = ((pos.x - ix) / scale_r).round().clamp(0.0, stage_w) as i32;
                let y = ((pos.y - iy) / scale_r).round().clamp(0.0, stage_h) as i32;
                let updated = patch_media_arg(&es.wb_media_src, &m.name, "pos", &format!("({x},{y})"));
                apply_media_edit(st, es, &updated, &m.name, "设置位置");
                st.toast(ToastLevel::Success, &format!("「{}」位置已设为 ({x}, {y})", m.name));
            }
            es.wb_pick_pos = false;
        }
    }

    // ---- 属性面板 ----
    let props_area = Rect::from_min_max(Pos2::new(rect.left(), canvas.bottom() + 1.0), rect.max);
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(props_area, 0.0, pal.surface);
    }
    let content_h = props_content_height(media.as_ref());
    es.wb_props_scroll = scroll_y(ui, props_area, es.wb_props_scroll, content_h + 28.0);
    let mut y = props_area.top() + 2.0 - es.wb_props_scroll;
    let clip_props = props_area;

    let Some(m) = media else {
        text(ui, clip_props, Rect::from_min_max(Pos2::new(props_area.left() + 12.0, props_area.top() + 24.0), Pos2::new(props_area.right() - 12.0, props_area.top() + 48.0)), "选一个素材后在此编辑属性", FS2, pal.fg3, Align2::LEFT_CENTER);
        return;
    };

    // 分组 1：基本信息
    y = draw_group_head(ui, pal, clip_props, props_area, y, "基本信息");
    let type_help = format!("{}（{}）的媒体定义", model::card_kind_label(&m.kind), m.kind);
    let (ny, clicked) = draw_row(ui, pal, clip_props, props_area, y, "类型", &format!("'{}'", m.kind), Some("帮助"), "type");
    y = ny;
    if clicked {
        st.toast(ToastLevel::Info, &type_help);
    }
    if es.wb_renaming {
        let (ny, done) = draw_rename_row(ui, t, es, pal, clip_props, props_area, y, &m.name);
        y = ny;
        if let Some(new_name) = done {
            if !new_name.is_empty() && new_name != m.name && !es.wb_media.iter().any(|x| x.name == new_name) {
                let renamed = replace_media_name(&es.wb_media_src, &m.name, &new_name);
                // 立绘改名时自动同步虚拟文件夹成员引用（对齐 renameFolderMember）
                let updated = normal_folders::rename_member(&renamed, &m.name, &new_name).unwrap_or(renamed);
                apply_media_edit(st, es, &updated, &new_name, "重命名素材");
                normal_folders::on_media_renamed(&m.name, &new_name);
                st.toast(ToastLevel::Success, &format!("媒体已改名：{} → {}", m.name, new_name));
                es.wb_renaming = false;
            } else if new_name == m.name || new_name.is_empty() || !es.wb_media.iter().any(|x| x.name == new_name) {
                es.wb_renaming = false;
            }
        }
    } else {
        let (ny, clicked) = draw_row(ui, pal, clip_props, props_area, y, "媒体名", &m.name, Some("输入"), "name");
        y = ny;
        if clicked {
            es.wb_renaming = true;
            es.wb_rename_buf = m.name.clone();
        }
    }
    // 未设置 label_color 时按 Web 默认选中「薰衣草粉（Lavender）」
    let cur_label = m
        .arg("label_color")
        .and_then(|k| model::LABEL_COLORS.iter().find(|(key, _, _, _)| *key == k))
        .or_else(|| model::LABEL_COLORS.iter().find(|(key, _, _, _)| *key == "Lavender"));
    y = draw_label_color_row(ui, st, es, pal, clip_props, props_area, y, cur_label.map(|(_, zh, _, hex)| (*zh, c(*hex))), &m.name);

    // 分组 2：按类型
    match m.kind.as_str() {
        "Pos" | "FreePos" | "PosGrid" | "BezierCurve" => {
            y = draw_group_head(ui, pal, clip_props, props_area, y, "坐标");
            let val = match m.pos() {
                Some((x, y2)) => format!("({}, {})", x as i32, y2 as i32),
                None => "（未设置）".to_string(),
            };
            let (ny, clicked) = draw_row(ui, pal, clip_props, props_area, y, "位置", &val, Some("选择"), "pos");
            y = ny;
            if clicked {
                es.wb_pick_pos = true;
                st.toast(ToastLevel::Info, "位置选择：在右侧画布上点一下取点（Esc 取消）");
            }
        }
        "Bubble" | "Balloon" | "DynamicBubble" | "ChatWindow" => {
            y = draw_group_head(ui, pal, clip_props, props_area, y, "气泡");
            for (k, label) in [("pos", "位置"), ("size", "尺寸"), ("font_size", "字号"), ("line_limit", "行字数"), ("shape", "形状"), ("tail", "尾巴")] {
                let (ny, _) = draw_row(ui, pal, clip_props, props_area, y, label, m.arg(k).unwrap_or("（未设置）"), None, k);
                y = ny;
            }
            y = draw_group_head(ui, pal, clip_props, props_area, y, "外观");
            for (k, label) in [("fill", "填充"), ("text_color", "文字色"), ("name_plate", "名牌")] {
                let (ny, _) = draw_row(ui, pal, clip_props, props_area, y, label, m.arg(k).unwrap_or("（未设置）"), None, k);
                y = ny;
            }
        }
        "Text" | "RichText" | "StrokeText" | "HPLabel" => {
            y = draw_group_head(ui, pal, clip_props, props_area, y, "文字");
            for (k, label) in [("text", "内容"), ("font_size", "字号"), ("color", "颜色")] {
                let (ny, _) = draw_row(ui, pal, clip_props, props_area, y, label, m.arg(k).unwrap_or("（未设置）"), None, k);
                y = ny;
            }
        }
        "Animation" | "Sprite" | "GroupedAnimation" | "BuiltInAnimation" => {
            y = draw_group_head(ui, pal, clip_props, props_area, y, "立绘");
            let (ny, _) = draw_row(ui, pal, clip_props, props_area, y, "文件", m.arg("filepath").unwrap_or("（未设置）"), Some("浏览"), "file");
            y = ny;
            for (k, label) in [("pos", "位置"), ("scale", "缩放"), ("height", "高度"), ("anchor", "锚点")] {
                let (ny, _) = draw_row(ui, pal, clip_props, props_area, y, label, m.arg(k).unwrap_or("（未设置）"), None, k);
                y = ny;
            }
        }
        "Background" => {
            y = draw_group_head(ui, pal, clip_props, props_area, y, "背景");
            let (ny, _) = draw_row(ui, pal, clip_props, props_area, y, "文件", m.arg("filepath").unwrap_or("（未设置）"), Some("浏览"), "file");
            y = ny;
            for (k, label) in [("pos", "位置"), ("label", "标签")] {
                let (ny, _) = draw_row(ui, pal, clip_props, props_area, y, label, m.arg(k).unwrap_or("（未设置）"), None, k);
                y = ny;
            }
        }
        "Audio" | "BGM" => {
            y = draw_group_head(ui, pal, clip_props, props_area, y, "音频");
            let (ny, _) = draw_row(ui, pal, clip_props, props_area, y, "文件", m.arg("filepath").unwrap_or("（未设置）"), Some("浏览"), "file");
            y = ny;
            let (ny, _) = draw_row(ui, pal, clip_props, props_area, y, "音量", m.arg("volume").unwrap_or("（未设置）"), None, "volume");
            y = ny;
        }
        _ => {}
    }
    let _ = y;
}

fn selected_media(es: &EchoUi, active: &str) -> Option<MediaItem> {
    let ed_key = active_editor(active)?;
    let ed = model::editor(ed_key)?;
    if es.wb_sel.is_empty() {
        return None;
    }
    es.wb_media.iter().find(|m| m.name == es.wb_sel && ed.types.contains(&m.kind.as_str())).cloned()
}

fn props_content_height(m: Option<&MediaItem>) -> f32 {
    let Some(m) = m else { return 40.0 };
    let rows = match m.kind.as_str() {
        "Pos" | "FreePos" | "PosGrid" | "BezierCurve" => 1,
        "Bubble" | "Balloon" | "DynamicBubble" | "ChatWindow" => 9,
        "Text" | "RichText" | "StrokeText" | "HPLabel" => 3,
        "Animation" | "Sprite" | "GroupedAnimation" | "BuiltInAnimation" => 5,
        "Background" => 3,
        "Audio" | "BGM" => 2,
        _ => 0,
    };
    2.0 + 10.0 + 42.0 + 30.0 + 3.0 * 30.0 + if rows > 0 { 10.0 + 42.0 + rows as f32 * 30.0 } else { 0.0 } + 30.0
}

fn draw_group_head(ui: &Ui, pal: &Pal, clip: Rect, area: Rect, y: f32, title: &str) -> f32 {
    let y0 = y + 10.0;
    let icon_r = Rect::from_min_size(Pos2::new(area.left() + 12.0, y0 + 4.0 + 8.0), Vec2::splat(10.0));
    {
        let p = ui.painter().with_clip_rect(clip);
        widgets::draw_icon(&p, icon_r, Icon::ChevronDown, pal.accent);
    }
    bold(ui, clip, Rect::from_min_max(Pos2::new(area.left() + 27.0, y0 + 4.0), Pos2::new(area.right() - 12.0, y0 + 4.0 + 24.0)), title, FS2, pal.accent_ink, Align2::LEFT_CENTER);
    let line_y = y0 + 4.0 + 24.0 + 5.0;
    {
        let p = ui.painter().with_clip_rect(clip);
        p.line_segment([Pos2::new(area.left() + 12.0, line_y), Pos2::new(area.right() - 12.0, line_y)], Stroke::new(1.5, pal.accent));
    }
    line_y + 7.0
}

/// 属性行：label（98px）+ 值框 + 右侧小按钮。返回 (下一行 y, 小按钮是否本帧被点)。
#[allow(clippy::too_many_arguments)]
fn draw_row(ui: &Ui, pal: &Pal, clip: Rect, area: Rect, y: f32, label: &str, val: &str, btn: Option<&str>, id_key: &str) -> (f32, bool) {
    let left = area.left() + 12.0;
    let right = area.right() - 12.0;
    let h = 24.0;
    let label_w = 98.0;
    let btn_w = btn.map(|b| (tw(ui, b, FS1) + 20.0).max(50.0)).unwrap_or(0.0);
    let gap_after_val = if btn.is_some() { 6.0 } else { 0.0 };
    let val_r = Rect::from_min_size(Pos2::new(left + label_w + 6.0, y), Vec2::new((right - left - label_w - 6.0 - btn_w - gap_after_val).max(40.0), h));
    {
        let p = ui.painter().with_clip_rect(clip);
        boxed(&p, val_r, pal.surface, pal.border);
    }
    widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(left, y), Pos2::new(left + label_w, y + h)), label, FS2, pal.fg2, Align2::LEFT_CENTER);
    widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(val_r.left() + 7.0, y), Pos2::new(val_r.right() - 7.0, y + h)), val, FS1, pal.fg, Align2::LEFT_CENTER);
    let mut clicked = false;
    if let Some(b) = btn {
        let br = Rect::from_min_size(Pos2::new(right - btn_w, y), Vec2::new(btn_w, h));
        let resp = ui.interact(br, ui.id().with(("wb-row-btn", label, id_key)), Sense::click());
        {
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(br, 0.0, if resp.hovered() { pal.press } else { pal.solid });
        }
        bold(ui, clip, br, b, FS1, pal.on_solid, Align2::CENTER_CENTER);
        if resp.clicked() {
            clicked = true;
        }
    }
    (y + h + 6.0, clicked)
}

/// 媒体名内联编辑行；返回 (下一行 y, Some(新名) 当用户确认)。
#[allow(clippy::too_many_arguments)]
fn draw_rename_row(ui: &mut Ui, t: &Tokens, es: &mut EchoUi, pal: &Pal, clip: Rect, area: Rect, y: f32, old: &str) -> (f32, Option<String>) {
    let left = area.left() + 12.0;
    let right = area.right() - 12.0;
    let h = 24.0;
    let label_w = 98.0;
    let btn_w = 50.0;
    let val_r = Rect::from_min_size(Pos2::new(left + label_w + 6.0, y), Vec2::new((right - left - label_w - 6.0 - btn_w - 6.0).max(40.0), h));
    widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(left, y), Pos2::new(left + label_w, y + h)), "媒体名", FS2, pal.fg2, Align2::LEFT_CENTER);
    let resp = widgets::text_input(ui, t, val_r, "wb-rename", &mut es.wb_rename_buf, "输入新媒体名");
    let br = Rect::from_min_size(Pos2::new(right - btn_w, y), Vec2::new(btn_w, h));
    let ok = ui.interact(br, ui.id().with(("wb-rename-ok", old)), Sense::click());
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(br, 0.0, if ok.hovered() { pal.press } else { pal.solid });
    }
    bold(ui, clip, br, "确定", FS1, pal.on_solid, Align2::CENTER_CENTER);
    let entered = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut out = None;
    if ok.clicked() || entered {
        out = Some(es.wb_rename_buf.trim().to_string());
    }
    (y + h + 6.0, out)
}

fn replace_media_name(text: &str, old: &str, new: &str) -> String {
    let mut out = Vec::new();
    for line in text.split('\n') {
        let trimmed = line.trim_start();
        if let Some(eq) = trimmed.find('=') {
            if trimmed[..eq].trim() == old {
                let indent = &line[..line.len() - trimmed.len()];
                let eq_pos = line.find('=').unwrap();
                out.push(format!("{indent}{new} ={}", &line[eq_pos + 1..]));
                continue;
            }
        }
        out.push(line.to_string());
    }
    out.join("\n")
}

/// 在 media 文本里为某条媒体写入/更新参数（存在则替换，不存在则追加到参数表末尾）。
fn patch_media_arg(text: &str, name: &str, key: &str, value: &str) -> String {
    let mut out = Vec::new();
    for line in text.split('\n') {
        let trimmed = line.trim_start();
        if let Some(eq) = trimmed.find('=') {
            if trimmed[..eq].trim() == name {
                if let (Some(open), Some(close)) = (line.find('('), line.rfind(')')) {
                    let inner = &line[open + 1..close];
                    let mut parts: Vec<String> = Vec::new();
                    for p in split_args(inner) {
                        let p = p.trim();
                        if p.is_empty() || p.starts_with(&format!("{key}=")) {
                            continue;
                        }
                        parts.push(p.to_string());
                    }
                    parts.push(format!("{key}='{value}'"));
                    out.push(format!("{}({})", &line[..open], parts.join(",")));
                    continue;
                }
            }
        }
        out.push(line.to_string());
    }
    out.join("\n")
}

/// 顶层逗号切分（不切括号/引号内部）。
fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote = false;
    for ch in s.chars() {
        match ch {
            '\'' => {
                quote = !quote;
                cur.push(ch);
            }
            '(' | '[' if !quote => {
                depth += 1;
                cur.push(ch);
            }
            ')' | ']' if !quote => {
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 && !quote => out.push(std::mem::take(&mut cur)),
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// 写回媒体文本：更新文档缓存 + 解析缓存 + 标脏 + 触发编译（与 Web 一样即时生效）；
/// 走 `normal_folders::apply_doc_edit` 统一压入 History，可 Ctrl+Z 撤销。
fn apply_media_edit(st: &mut AppState, es: &mut EchoUi, new_media: &str, new_sel: &str, label: &str) {
    normal_folders::apply_doc_edit(st, es, Some(new_media), None, None, label);
    es.wb_sel = new_sel.to_string();
}

#[allow(clippy::too_many_arguments)]
fn draw_label_color_row(ui: &mut Ui, st: &mut AppState, es: &mut EchoUi, pal: &Pal, clip: Rect, area: Rect, y: f32, cur: Option<(&str, Color32)>, name: &str) -> f32 {
    let left = area.left() + 12.0;
    let right = area.right() - 12.0;
    let h = 24.0;
    let label_w = 98.0;
    widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(left, y), Pos2::new(left + label_w, y + h)), "标色", FS2, pal.fg2, Align2::LEFT_CENTER);
    let dot_c = cur.map(|(_, col)| col).unwrap_or(c(0xe384e3));
    let dr = Rect::from_center_size(Pos2::new(left + label_w + 6.0 + 6.0, y + h / 2.0), Vec2::splat(12.0));
    let sr = Rect::from_min_size(Pos2::new(dr.right() + 6.0, y), Vec2::new((right - dr.right() - 6.0).max(60.0), h));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(dr, 0.0, dot_c);
        boxed(&p, sr, pal.surface, pal.border);
    }
    let label = cur.map(|(zh, _)| zh).unwrap_or("（默认）");
    widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(sr.left() + 7.0, y), Pos2::new(sr.right() - 22.0, y + h)), label, FS1, pal.fg, Align2::LEFT_CENTER);
    {
        let p = ui.painter().with_clip_rect(clip);
        widgets::draw_icon(&p, Rect::from_center_size(Pos2::new(sr.right() - 11.0, sr.center().y), Vec2::splat(10.0)), Icon::ChevronDown, pal.fg2);
    }
    let resp = ui.interact(sr, ui.id().with(("wb-label-sel", name)), Sense::click());
    if resp.clicked() {
        es.wb_color_open = !es.wb_color_open;
        es.wb_filter_open = false;
    }
    if es.wb_color_open {
        let items: Vec<(String, &str)> = model::LABEL_COLORS.iter().map(|(k, zh, _, _)| (k.to_string(), *zh)).collect();
        let cur_key = es
            .wb_media
            .iter()
            .find(|m| m.name == es.wb_sel)
            .and_then(|m| m.arg("label_color").map(|s| s.to_string()))
            .unwrap_or_default();
        let anchor = Rect::from_min_size(Pos2::new(sr.left(), sr.bottom() + 1.0), Vec2::new(sr.width().max(150.0), 0.0));
        let sel = dropdown(ui, "wb-label-pop", anchor, &items, &cur_key);
        let clicked_outside = ui.input(|i| i.pointer.any_click()) && !ui.rect_contains_pointer(Rect::from_min_max(sr.min, Pos2::new(sr.right(), sr.bottom() + 16.0 * 26.0 + 12.0)));
        if let Some(v) = sel {
            es.wb_color_open = false;
            if let Some(m) = es.wb_media.iter().find(|m| m.name == name).cloned() {
                let updated = patch_media_arg(&es.wb_media_src, &m.name, "label_color", &v);
                apply_media_edit(st, es, &updated, &m.name, "设置标色");
            }
        } else if clicked_outside {
            es.wb_color_open = false;
        }
    }
    y + h + 6.0
}

/// 通用下拉浮层（固定像素布局，浅色菜单）；返回被点选的 value。
fn dropdown(ui: &mut Ui, id: &str, anchor: Rect, items: &[(String, &str)], current: &str) -> Option<String> {
    let ctx = ui.ctx().clone();
    let mut chosen: Option<String> = None;
    let item_h = 26.0;
    let h = items.len() as f32 * item_h + 8.0;
    let pos = Pos2::new(anchor.left(), anchor.top());
    egui::Area::new(egui::Id::new(id))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(&ctx, |ui| {
            let w = anchor.width().max(150.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, 0.0, Color32::from_rgb(0xff, 0xff, 0xff));
            p.rect_stroke(rect.shrink(0.5), 0.0, Stroke::new(1.0, Color32::from_rgb(0xbf, 0xc6, 0xcd)));
            for (i, (val, label)) in items.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(rect.left() + 1.0, rect.top() + 4.0 + i as f32 * item_h), Vec2::new(rect.width() - 2.0, item_h));
                let resp = ui.interact(r, ui.id().with(("dd", id, i)), Sense::click());
                if resp.hovered() {
                    let p = ui.painter();
                    p.rect_filled(r, 0.0, Color32::from_rgb(0xe2, 0xf2, 0xf8));
                }
                widgets::draw_text_fit(ui, rect, Rect::from_min_max(Pos2::new(r.left() + 9.0, r.top()), Pos2::new(r.right() - 6.0, r.bottom())), label, FS1, if val == current { Color32::from_rgb(0x0e, 0x5f, 0x80) } else { Color32::from_rgb(0x3b, 0x3b, 0x3b) }, Align2::LEFT_CENTER);
                if resp.clicked() {
                    chosen = Some(val.clone());
                }
            }
        });
    chosen
}

// ============================ 剧本行操作（右键菜单 / 命令复用）============================

/// 打开剧本行右键菜单（与 Web 剧本卡片右键同一组命令）。
pub fn open_line_menu(st: &mut AppState, es: &mut EchoUi, pos: Pos2, line: usize) {
    use mw_ui_core::state::{CtxCommand, CtxItem, CtxMenuState};
    st.selection_line = line.min(st.line_count().saturating_sub(1));
    es.ctx_opened_at = st.now;
    let item = |label: &str, command: CtxCommand, enabled: bool| CtxItem { label: label.to_string(), command, enabled };
    st.ctx_menu = Some(CtxMenuState {
        pos: [pos.x, pos.y],
        target: format!("line:{}", st.selection_line + 1),
        items: vec![
            item("在下方插入一行", CtxCommand::InsertLine, true),
            item("添加演出效果", CtxCommand::AddFx, true),
            item("本句查找", CtxCommand::FindInScript, true),
            item("启用 / 停用本行", CtxCommand::ToggleLineEnabled, true),
            item("复制本行", CtxCommand::CopyLine, true),
            item("删除本行", CtxCommand::DeleteLine, st.line_count() > 1),
            item("打开设置", CtxCommand::OpenSettings, true),
        ],
    });
}

/// 在当前选中行之后插入一行。
pub fn insert_after_selection(st: &mut AppState, text: &str) {
    let mut lines: Vec<String> = st.rgl.lines().map(|s| s.to_string()).collect();
    let idx = (st.selection_line + 1).min(lines.len());
    lines.insert(idx, text.to_string());
    st.set_script(lines.join("\n"), "插入行", true);
    st.selection_line = idx;
}

/// 删除当前选中行。
pub fn delete_selected_line(st: &mut AppState) {
    let mut lines: Vec<String> = st.rgl.lines().map(|s| s.to_string()).collect();
    if lines.is_empty() {
        return;
    }
    let idx = st.selection_line.min(lines.len() - 1);
    lines.remove(idx);
    st.set_script(lines.join("\n"), "删除行", true);
    if st.selection_line >= lines.len() {
        st.selection_line = lines.len().saturating_sub(1);
    }
}

// ============================ 页签：剧本（只读代码视图）============================

fn draw_script_page(ui: &mut Ui, st: &mut AppState, es: &mut EchoUi, pal: &Pal, t: &Tokens, rect: Rect, active: &str) {
    let clip = rect;
    let ep = active.strip_prefix("script-").unwrap_or("当前剧本").to_string();
    let tabbar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 31.0));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(tabbar, 0.0, pal.success);
    }
    let mut x = tabbar.left() + 6.0;
    let tabs = es.wb_tabs.clone();
    let mut close_req: Option<String> = None;
    for (i, id) in tabs.iter().enumerate() {
        let title = tab_title(id);
        let w = (9.0 + 12.0 + 5.0 + tw(ui, &title, FS2) + 5.0 + 15.0 + 6.0).min(190.0);
        let tab_r = Rect::from_min_size(Pos2::new(x, tabbar.top() + 2.0), Vec2::new(w, 27.0));
        let on = id == active;
        let resp = ui.interact(tab_r, ui.id().with(("wb-stab", i)), Sense::click());
        {
            let p = ui.painter().with_clip_rect(clip);
            if on {
                p.rect_filled(tab_r, 0.0, pal.surface);
                p.rect_filled(Rect::from_min_size(tab_r.min, Vec2::new(tab_r.width(), 2.0)), 0.0, pal.accent);
            } else if resp.hovered() {
                p.rect_filled(tab_r, 0.0, rail_hover());
            }
            let ico_r = Rect::from_min_size(Pos2::new(tab_r.left() + 9.0, tab_r.center().y - 6.0), Vec2::splat(12.0));
            crate::svgicon::draw(&p, ico_r, tab_svg_icon(id), if on { pal.accent } else { pal.on_solid }, 1.85);
            widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(ico_r.right() + 5.0, tab_r.top()), Pos2::new(tab_r.right() - 21.0, tab_r.bottom())), &title, FS2, if on { pal.fg } else { pal.on_solid }, Align2::LEFT_CENTER);
        }
        let xr = Rect::from_center_size(Pos2::new(tab_r.right() - 13.5, tab_r.center().y), Vec2::splat(15.0));
        let xresp = ui.interact(xr, ui.id().with(("wb-stab-x", i)), Sense::click());
        {
            let p = ui.painter().with_clip_rect(clip);
            if xresp.hovered() {
                p.rect_filled(xr, 0.0, if on { pal.hover } else { rail_hover() });
            }
            widgets::draw_icon(&p, Rect::from_center_size(xr.center(), Vec2::splat(9.0)), Icon::Close, if xresp.hovered() { pal.fg } else { pal.fg3 });
        }
        if xresp.clicked() {
            close_req = Some(id.clone());
        } else if resp.clicked() {
            es.wb_active = id.clone();
            es.wb_sel = first_media_for(es, id);
        }
        x += w + 2.0;
    }
    // 「+」新建剧本按钮
    let plus_r = Rect::from_min_size(Pos2::new(x + 4.0, tabbar.top() + 3.5), Vec2::splat(24.0));
    let presp = ui.interact(plus_r, ui.id().with("wb-stab-plus"), Sense::click()).on_hover_text("新增剧本（#s）");
    {
        let p = ui.painter().with_clip_rect(clip);
        if presp.hovered() {
            p.rect_filled(plus_r, 0.0, rail_hover());
        }
        widgets::draw_icon(&p, Rect::from_center_size(plus_r.center(), Vec2::splat(12.0)), Icon::Plus, pal.on_solid);
    }
    if presp.clicked() {
        create_new_script_episode(st, es, None);
    }
    if let Some(cid) = close_req {
        if let Some(pos) = es.wb_tabs.iter().position(|t| t == &cid) {
            es.wb_tabs.remove(pos);
            if es.wb_active == cid {
                if es.wb_tabs.is_empty() {
                    es.wb_tabs.push("media-Pos".into());
                }
                let ni = pos.min(es.wb_tabs.len() - 1);
                es.wb_active = es.wb_tabs[ni].clone();
                es.wb_sel = first_media_for(es, &es.wb_active.clone());
            }
        }
    }
    let body = Rect::from_min_max(Pos2::new(rect.left(), tabbar.bottom()), rect.max);
    let rail_w = 38.0f32;
    let rail = Rect::from_min_max(Pos2::new(body.right() - rail_w, body.top()), body.max);
    let code_outer = Rect::from_min_max(body.min, Pos2::new(rail.left(), body.bottom()));
    let mut loc = normal_edit::load_local(ui);
    if loc.rgl_edit.is_empty() && loc.rgl_edit_dirty_at.is_none() {
        loc.rgl_edit = st.rgl.clone();
    }
    if loc.rgl_edit_dirty_at.is_none() && loc.rgl_edit != st.rgl && !ui.memory(|m| m.has_focus(egui::Id::new("wb-rgl-dark-editor"))) {
        loc.rgl_edit = st.rgl.clone();
    }
    let bar = Rect::from_min_size(code_outer.min, Vec2::new(code_outer.width(), 30.0));
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(bar, 0.0, c(0x1c1c1c));
    p.line_segment([Pos2::new(bar.left(), bar.bottom() - 0.5), Pos2::new(bar.right(), bar.bottom() - 0.5)], Stroke::new(1.0, c(0x3e3d40)));
    let edit_btn = Rect::from_min_size(Pos2::new(bar.right() - 238.0, bar.top() + 4.0), Vec2::new(66.0, 22.0));
    if widgets::button_ex(ui, "script-edit-toggle", edit_btn, if loc.script_edit { "编辑中" } else { "只读" }, BtnStyle::Tab(loc.script_edit), t, true, Some(11.0)).on_hover_text("切换 可编辑 / 只读 浏览").clicked() {
        loc.script_edit = !loc.script_edit;
        loc.rgl_edit = st.rgl.clone();
        loc.rgl_edit_dirty_at = None;
    }
    let save_btn = Rect::from_min_size(Pos2::new(bar.right() - 166.0, bar.top() + 4.0), Vec2::new(76.0, 22.0));
    let has_unsaved_edit = loc.rgl_edit != st.rgl;
    if widgets::button_ex(ui, "script-apply-btn", save_btn, if has_unsaved_edit { "应用修改" } else { "已同步" }, BtnStyle::Primary, t, has_unsaved_edit, Some(11.0)).on_hover_text("立即应用并编译（快捷键 Ctrl+Enter）").clicked() && has_unsaved_edit {
        st.set_script(loc.rgl_edit.clone(), "编辑剧本", true);
        st.compile_now();
        loc.rgl_edit_dirty_at = None;
        st.toast(ToastLevel::Success, "剧本修改已应用并重新编译");
    }
    let new_ep_btn = Rect::from_min_size(Pos2::new(bar.right() - 84.0, bar.top() + 4.0), Vec2::new(74.0, 22.0));
    if widgets::button_ex(ui, "script-new-ep-btn", new_ep_btn, "新增剧本", BtnStyle::Secondary, t, true, Some(11.0)).on_hover_text("在剧本末尾新增 #s 新剧本段落并跳转").clicked() {
        create_new_script_episode(st, es, None);
    }
    text(ui, clip, Rect::from_min_max(Pos2::new(bar.left() + 12.0, bar.top()), Pos2::new(bar.right() - 246.0, bar.bottom())), &format!("剧本 · {ep}（{}）", if loc.script_edit { "可编辑，0.6s 防抖自动提交 / Ctrl+Enter 立即提交" } else { "只读浏览" }), FS1, c(0xcccccc), Align2::LEFT_CENTER);
    let list_area = Rect::from_min_max(Pos2::new(code_outer.left(), bar.bottom()), code_outer.max);
    let diag_lines: Vec<usize> = st.diagnostics.iter().filter(|d| d.severity == "error").map(|d| d.line as usize).collect();
    let (changed, _so) = normal_edit::draw_dark_code_editor(ui, list_area, &mut loc.rgl_edit, !loc.script_edit, st.selection_line, &diag_lines, if loc.find_open { &loc.find_q } else { "" });
    if changed {
        loc.rgl_edit_dirty_at = Some(st.now);
    }
    let ctrl_enter = ui.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Enter, modifiers, pressed: true, .. } if modifiers.ctrl)));
    if ctrl_enter && loc.rgl_edit != st.rgl {
        st.set_script(loc.rgl_edit.clone(), "编辑剧本", true);
        st.compile_now();
        loc.rgl_edit_dirty_at = None;
        st.toast(ToastLevel::Success, "剧本已提交并重新编译");
    } else if let Some(at) = loc.rgl_edit_dirty_at {
        let elapsed = (ui.input(|i| i.time) - at).max(0.0);
        let elapsed_st = if st.now > 0.0 { (st.now - at).max(0.0) } else { elapsed };
        if elapsed >= 0.6 || elapsed_st >= 0.6 {
            if loc.rgl_edit != st.rgl {
                st.set_script(loc.rgl_edit.clone(), "编辑剧本（自动）", true);
            }
            loc.rgl_edit_dirty_at = None;
        }
    }
    if st.show_search && !loc.find_open {
        loc.find_open = true;
    }
    normal_edit::draw_find_bar(ui, st, t, &mut loc, list_area);
    if let Some(act) = normal_edit::draw_rail(ui, rail, st) {
        if act == "find" {
            st.show_search = true;
        }
        normal_edit::run_rail_action(act, st, &mut loc);
        if matches!(act, "save" | "undo" | "redo" | "asteriskAdd" | "asteriskDel") {
            loc.rgl_edit = st.rgl.clone();
            loc.rgl_edit_dirty_at = None;
        }
    }
    normal_edit::save_local(ui, loc);
}

// ============================ 新增/导出/找回（真实写回 doc） ============================

/// 底栏新建素材写回 `doc.media`（Spine / Live2D 走导入说明，其余 14 类直接生成官方模板定义）。
pub fn create_new_media(st: &mut AppState, es: &mut EchoUi, kind: &str) -> Option<String> {
    if kind == "Spine" || kind == "Live2D" {
        st.toast(ToastLevel::Info, &format!("新建 {kind} 立绘：请准备好 .json/.atlas/.skel 或 .model3.json 文件，放入 assets 后在媒体定义中填写 filepath（也可用底栏「立绘」直接新建普通立绘）"));
        return None;
    }
    // 若当前页是立绘组但类型属于立绘，切到包含该类型的编辑器页（当前页默认包含）
    let cur_media = st.doc_raw.as_ref().and_then(|d| d["media"].as_str()).unwrap_or("").to_string();
    let (next_media, new_name) = append_media_line(&cur_media, kind);
    apply_media_edit(st, es, &next_media, &new_name, "新建素材");
    es.wb_filter.clear();
    es.wb_q.clear();
    // 如果当前页签类型不包含新类型（如从位置页建），切到对应媒体页
    let belongs_current = active_editor(&es.wb_active).and_then(model::editor).map(|ed| ed.types.contains(&kind)).unwrap_or(false);
    if !belongs_current {
        let target_key = model::EDITORS.iter().find(|ed| ed.types.contains(&kind)).map(|ed| ed.key).unwrap_or("Animation");
        let tab_id = format!("media-{target_key}");
        if !es.wb_tabs.iter().any(|t| t == &tab_id) {
            es.wb_tabs.push(tab_id.clone());
        }
        es.wb_active = tab_id;
    }
    es.wb_grid_scroll = f32::MAX / 2.0; // 滚到底部让新卡片立即可见
    let zh = model::card_kind_label(kind);
    st.toast(ToastLevel::Success, &format!("已新建{}「{new_name}」（{kind}）并选中", if zh.is_empty() { "素材" } else { zh }));
    Some(new_name)
}

pub fn open_char_table_tab(es: &mut EchoUi) {
    if !es.wb_tabs.iter().any(|t| t == "char-table") {
        es.wb_tabs.push("char-table".to_string());
    }
    es.wb_active = "char-table".to_string();
    es.wb_sel.clear();
    es.wb_q.clear();
    es.wb_filter.clear();
    es.wb_grid_scroll = 0.0;
}

/// 新建剧本段落（`#s 新剧本 N`）并切到剧本页编辑。
pub fn create_new_script_episode(st: &mut AppState, es: &mut EchoUi, wanted: Option<&str>) -> String {
    let (next_rgl, name) = append_episode_to_rgl(&st.rgl, wanted);
    st.set_script(next_rgl, "新增剧本", true);
    st.compile_now();
    let tab = format!("script-{name}");
    if !es.wb_tabs.iter().any(|t| t == &tab) {
        es.wb_tabs.push(tab.clone());
    }
    es.wb_active = tab;
    es.wb_sel.clear();
    es.wb_renaming = false;
    es.wb_pick_pos = false;
    st.toast(ToastLevel::Success, &format!("已新增剧本「{name}」，已切换到剧本编辑页"));
    name
}

/// 导出媒体库到剪贴板（包含 media 定义与角色表 TSV，方便直接备份/粘贴）。
pub fn export_media_library_to_clipboard(ui: &Ui, st: &mut AppState) {
    let media = st.doc_raw.as_ref().and_then(|d| d["media"].as_str()).unwrap_or("");
    let chars = st.doc_raw.as_ref().and_then(|d| d["chars"].as_str()).unwrap_or("");
    if media.trim().is_empty() {
        st.toast(ToastLevel::Warn, "媒体库当前为空，没有可导出的媒体定义");
        return;
    }
    let text = format!("# ==== 媒体库定义 (media) ====\n{}\n# ==== 角色表 (chars) ====\n{}\n", media.trim(), chars.trim());
    let count = model::parse_media(media).len();
    ui.ctx().copy_text(text);
    st.toast(ToastLevel::Success, &format!("媒体库已复制到剪贴板（{count} 条媒体定义 + 角色表）"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_text_rename_and_arg_patch_roundtrip() {
        let src = "左位 = FreePos(120,760)\n右位 = FreePos(1050,760)";
        let renamed = replace_media_name(src, "左位", "左中位");
        assert!(renamed.contains("左中位 = FreePos(120,760)"));
        assert!(renamed.contains("右位 = FreePos(1050,760)"));
        let patched = patch_media_arg(&renamed, "左中位", "label_color", "Rose");
        assert!(patched.contains("左中位 = FreePos(120,760,label_color='Rose')"), "{patched}");
        eprintln!("DBG patched1={:?}", patched);
        let patched2 = patch_media_arg(&patched, "左中位", "label_color", "Blue");
        assert!(patched2.contains("label_color='Blue'") && !patched2.contains("Rose"), "{patched2}");
        let patched3 = patch_media_arg(&patched2, "左中位", "pos", "(12,34)");
        assert!(patched3.contains("pos='(12,34)'"), "{patched3}");
        let items = model::parse_media(&patched3);
        eprintln!("DBG items={:?}", items.iter().map(|m| (m.name.clone(), m.kind.clone(), m.args.clone())).collect::<Vec<_>>());
        let left = items.iter().find(|m| m.name == "左中位").unwrap();
        assert_eq!(left.pos(), Some((12.0, 34.0)));
        assert_eq!(left.arg("label_color"), Some("Blue"));
    }

    #[test]
    fn palette_switches_on_dark_tokens() {
        let light = palette(&mw_ui_core::echo_tokens::echo_light());
        assert!(!light.dark);
        assert_eq!(light.surface, Color32::from_rgb(0xff, 0xff, 0xff));
        assert_eq!(light.headbar_bg, Color32::from_rgb(0xff, 0x85, 0x1b));
        let dark = palette(&mw_ui_core::echo_tokens::echo_dark());
        assert!(dark.dark);
        assert_eq!(dark.headbar_bg, Color32::from_rgb(0x83, 0x52, 0xa4));
    }
}
