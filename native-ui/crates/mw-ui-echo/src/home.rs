//! 首页 / 工程管理（echo 版，1:1 对照 Web `#projectHome`）：
//! 36px 白色顶条（左上「更新记录 vX」chip + 右侧窗口控制）→ 六角几何底纹（96×84 格子）→
//! 居中 680 宽纯白方正主卡（38px 内边距：logo 52 + 30px 标题 + 副标题 → 2×2 大砖 124 高 →
//! 「最近项目」+ 恢复点/清除历史 → 最近项目列表 40.8 行高）→ 底部 28px 状态带
//! （左：摸工坊 vX | 更新记录 →；右：本机语音合成状态蓝条）→ 贴边「更新记录」折叠拉手（展开为 300px 面板）。
//! 数据与 Web 同源：最近项目来自 `/api/projects`（含完整路径），更新记录来自 changelog.json，语音状态来自 `/api/voice/status`。

#[path = "home_dialog.rs"]
pub mod home_dialog;
#[path = "home_changelog.rs"]
pub mod home_changelog;

use crate::changelog_data::{self, ChEntry, ChVersion};
use crate::uistate::EchoUi;
use crate::widgets::{self, Icon};
use egui::{Align2, Color32, Context, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Ui, Vec2};
use mw_ui_core::state::{AppState, Modal, ToastLevel, VoiceState};
use mw_ui_core::tokens::{alpha, Tokens};

const TOP_H: f32 = 40.0;
const STATUS_H: f32 = 28.0;
const HEX_W: f32 = 96.0;
const HEX_H: f32 = 84.0;
const CLOUD_WARN_TEXT: &str = "本次尚未连接云端语音服务，请注意";

pub(crate) fn cl_cat_style_for_view(cat: &str, t: &Tokens) -> (&'static str, Color32, Color32) {
    cat_style(cat, t)
}

fn cat_style(cat: &str, t: &Tokens) -> (&'static str, Color32, Color32) {
    let (bg, fg) = home_changelog::cat_colors(cat, t);
    (home_changelog::cat_label(cat), bg, fg)
}

pub fn draw(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi) {
    let full = ui.max_rect();
    let clip = ui.clip_rect();

    static HOME_INIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !HOME_INIT.swap(true, std::sync::atomic::Ordering::Relaxed) {
        if std::env::var("MW_GUIDE_OPEN").map(|v| !v.trim().is_empty()).unwrap_or(false) {
            st.open_guide();
            return;
        }
        if let Ok(hv) = std::env::var("MW_HOME_VIEW") {
            if hv == "clview" {
                let mut cs: home_changelog::ClViewState = home_changelog::ClViewState::default();
                cs.open = true;
                widgets::save_state(ui, "home_cl_view", cs);
            } else if hv == "smart" {
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("home_smart_open"), true));
            }
        }
    }
    // 拖入工程文件打开（.rgpj / .emprojects / 包含工程文件的文件夹）
    handle_dropped_files(ui, st, t);

    // 更新记录整窗视图（cl-view）打开时覆盖整个首页工作区
    {
        let cs: home_changelog::ClViewState = widgets::load_state(ui, "home_cl_view", home_changelog::ClViewState::default);
        if cs.open {
            home_changelog::draw(ui, st, t, full);
            if let Some((vi, ei)) = ui.ctx().data_mut(|d| d.get_temp::<Option<(usize, usize)>>(egui::Id::new("cl_view_open_modal")).flatten()) {
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cl_view_open_modal"), Option::<(usize, usize)>::None));
                es.changelog_selected = Some((vi, ei));
            }
            if let Some((vi, ei)) = es.changelog_selected {
                if let Some(v) = changelog_data::VERSIONS.get(vi) {
                    if let Some(e) = v.entries.get(ei) {
                        draw_entry_modal(ui, t, es, full, clip, v, e);
                    } else {
                        es.changelog_selected = None;
                    }
                } else {
                    es.changelog_selected = None;
                }
            }
            return;
        }
    }
    let light = t.home_bg.r() > 128;
    let echo_skin = t.skin.is_echo();

    // ---------- 底纹区域（顶条以下、底部状态带以上）----------
    let home = Rect::from_min_max(Pos2::new(full.left(), full.top() + TOP_H), Pos2::new(full.right(), full.bottom() - STATUS_H));
    {
        let p = ui.painter().with_clip_rect(clip.intersect(home));
        p.rect_filled(home, 0.0, t.home_bg);
        if echo_skin {
            // echo：六角几何底纹（96×84 同源路径）
            draw_hex_pattern(&p, home, alpha(t.line1, if light { 200.0 } else { 88.0 }));
        } else {
            // macOS / 剪辑台 v3：radial-gradient 点阵画布（18px 网格）
            draw_dot_pattern(&p, home, t.line1);
        }
    }

    // ---------- 顶条：更新记录 chip + 拖动区 + 窗口控制 ----------
    draw_topbar(ui, st, t, es, full, light);

    // ---------- 主卡（宽 680，垂直居中于可用区）----------
    let pad_page = 24.0_f32;
    let avail = Rect::from_min_max(Pos2::new(full.left() + pad_page, home.top() + pad_page), Pos2::new(full.right() - pad_page, home.bottom() - pad_page));
    let sheet_w = full.width().clamp(0.0, 680.0 + pad_page * 2.0).min(680.0).min(avail.width().max(320.0));
    let pad = (0.03 * full.width()).clamp(18.0, 38.0);
    let inner_w = (sheet_w - pad * 2.0).max(200.0);

    let head_h = 60.0;
    let tile_h = (0.14 * full.height()).clamp(92.0, 124.0);
    let actions_h = tile_h * 2.0 + 12.0;
    let header_h = 22.0;
    let row_h = 40.6;
    let visible_n = if es.home_recent_cleared { 0 } else { st.projects.len() };
    let max_rows = (((0.35 * full.height()) / row_h).floor() as usize).max(1);
    let rows_n = visible_n.min(max_rows);
    let list_h = if rows_n == 0 { 88.0 } else { rows_n as f32 * row_h };
    let sheet_h = pad * 2.0 + head_h + 20.0 + actions_h + 22.0 + header_h + 8.0 + list_h;

    let top = (avail.top() + (avail.height() - sheet_h) * 0.5).max(home.top() + 4.0);
    let sheet = Rect::from_min_size(Pos2::new(full.center().x - sheet_w * 0.5, top), Vec2::new(sheet_w, sheet_h));
    let sheet_rad = if echo_skin { 0.0 } else { 14.0 };
    {
        let p = ui.painter().with_clip_rect(clip);
        if !echo_skin {
            // macOS / 剪辑台：圆角白卡 + 轻柔投影
            let sh = Rect::from_min_size(Pos2::new(sheet.left(), sheet.top() + 6.0), sheet.size());
            p.rect_filled(sh.expand(2.0), sheet_rad, alpha(Color32::BLACK, 22.0));
        }
        p.rect_filled(sheet, sheet_rad, t.home_sheet);
        p.rect_stroke(sheet, sheet_rad, Stroke::new(1.0, t.line1));
    }

    // ---------- 主卡内容 ----------
    let sheet_clip = clip.intersect(sheet.shrink(1.0));
    let x0 = sheet.left() + pad;
    let x1 = sheet.right() - pad;
    let mut y = sheet.top() + pad;

    // 标题区：logo 52 + h1（回声工坊：M）+ 副标题 12 + 右上角设置齿轮（#homeSettings）
    draw_logo(ui, sheet_clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::splat(52.0)), t);
    let gear_sz = 36.0;
    let gear_r = Rect::from_min_size(Pos2::new(x1 - gear_sz, y), Vec2::splat(gear_sz));
    let title_size = if echo_skin { 30.0 } else { 27.0 };
    draw_bold(
        ui,
        sheet_clip,
        Rect::from_min_max(Pos2::new(x0 + 52.0 + 14.0, y - 2.0), Pos2::new(x1 - gear_sz - 10.0, y + 38.0)),
        changelog_data::PRODUCT,
        title_size,
        t.home_fg,
    );
    widgets::draw_text_fit(
        ui,
        sheet_clip,
        Rect::from_min_max(Pos2::new(x0 + 52.0 + 14.0, y + 38.0), Pos2::new(x1, y + 58.0)),
        "纯视频制作工作台 · 兼容回声工坊 .rgpj（默认只读，不破坏原工程）",
        12.0,
        t.fg2,
        Align2::LEFT_CENTER,
    );
    {
        let gresp = ui.interact(gear_r, ui.id().with("home-settings"), Sense::click());
        let p = ui.painter().with_clip_rect(sheet_clip);
        let hov = gresp.hovered();
        let grad = if echo_skin { t.r(1) } else { t.r(2) };
        p.rect_filled(gear_r, grad, if hov { t.accent_soft } else { t.bg_sunken });
        p.rect_stroke(gear_r.shrink(0.5), grad, Stroke::new(1.0, if hov { t.accent_line } else { t.line1 }));
        if gresp.has_focus() {
            p.rect_stroke(gear_r.expand(2.0), grad + 2.0, Stroke::new(2.0, t.focus));
        }
        widgets::draw_icon(&p, Rect::from_center_size(gear_r.center(), Vec2::splat(20.0)), Icon::Settings, if hov { t.accent_ink } else { t.fg2 });
        if gresp.on_hover_text("设置").clicked() {
            st.modal = Some(Modal::Settings(st.settings_page));
        }
    }
    y += head_h + 20.0;

    // 2×2 大砖
    let gap = 12.0;
    let tile_w = (inner_w - gap) * 0.5;
    let entries: [(Icon, &str, &str, &str, bool); 4] = [
        (Icon::Folder, "打开工程", "回声 .rgpj / 本地 .emprojects", "open", true),
        (Icon::Sparkle, "从对话稿新建", "自动识别角色与分集", "smart", false),
        (Icon::PlayCircle, "引导与文档", "查手册、搜词条、跟着实战课", "guide", false),
        (Icon::Plus, "新建空白工程", "从零开始制作视频", "new", false),
    ];
    let mut nav_action: Option<&str> = None;
    for (i, (icon, title, desc, id, primary)) in entries.iter().enumerate() {
        let col = i % 2;
        let row = i / 2;
        let r = Rect::from_min_size(Pos2::new(x0 + col as f32 * (tile_w + gap), y + row as f32 * (tile_h + gap)), Vec2::new(tile_w, tile_h));
        let resp = ui.interact(r, ui.id().with(("home-tile", *id)), Sense::click());
        let hovered = resp.hovered();
        let pressed = resp.is_pointer_button_down_on();
        let p = ui.painter().with_clip_rect(sheet_clip);
        let tile_rad = if echo_skin { 0.0 } else { 8.0 };
        let base_bg = if *primary { t.accent_soft } else { t.home_tile };
        let bg = if hovered {
            if pressed {
                t.press
            } else if *primary {
                t.accent_soft
            } else if echo_skin {
                t.home_tile_hover
            } else {
                t.accent_soft
            }
        } else {
            base_bg
        };
        p.rect_filled(r, tile_rad, bg);
        let edge = if *primary {
            t.accent_line
        } else if hovered {
            if echo_skin { t.accent } else { t.accent_line }
        } else {
            Color32::TRANSPARENT
        };
        if edge.a() > 0 {
            p.rect_stroke(r.shrink(0.5), tile_rad, Stroke::new(1.0, edge));
        }
        if resp.has_focus() {
            p.rect_stroke(r.shrink(1.5), (tile_rad - 1.0).max(0.0), Stroke::new(2.0, t.focus));
        }
        let title_fg = if *primary { t.accent_ink } else if echo_skin { t.home_fg } else { t.fg1 };
        let icon_fg = if echo_skin { t.home_fg } else { t.accent_ink };
        let block_h = 28.0 + 6.0 + 21.0 + 4.0 + 17.0;
        let top0 = r.center().y - block_h * 0.5;
        let ico = Rect::from_min_size(Pos2::new(r.center().x - 14.0, top0), Vec2::splat(28.0));
        widgets::draw_icon(&p, ico, *icon, icon_fg);
        draw_bold_in(ui, sheet_clip, Rect::from_min_size(Pos2::new(r.left() + 8.0, top0 + 34.0), Vec2::new(r.width() - 16.0, 21.0)), title, 15.0, title_fg, Align2::CENTER_CENTER);
        widgets::draw_text_fit(ui, sheet_clip, Rect::from_min_size(Pos2::new(r.left() + 8.0, top0 + 59.0), Vec2::new(r.width() - 16.0, 17.0)), desc, 12.0, t.fg2, Align2::LEFT_CENTER);
        if resp.clicked() {
            nav_action = Some(*id);
        }
    }
    y += actions_h + 22.0;

    // 最近项目 header
    let hrect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(inner_w, header_h));
    draw_bold(ui, sheet_clip, hrect, "最近项目", 15.0, t.home_fg);
    {
        let bh = 22.0;
        let clear_w = widgets::text_width(ui, "清除历史", 11.0) + 16.0;
        let rec_w = widgets::text_width(ui, "恢复点", 11.0) + 16.0;
        let clear_r = Rect::from_min_size(Pos2::new(x1 - clear_w, hrect.center().y - bh * 0.5), Vec2::new(clear_w, bh));
        let rec_r = Rect::from_min_size(Pos2::new(clear_r.left() - 3.0 - rec_w, hrect.center().y - bh * 0.5), Vec2::new(rec_w, bh));
        for (rid, rr, label) in [("home-recovery", rec_r, "恢复点"), ("home-clear", clear_r, "清除历史")] {
            let enabled = rid != "home-clear" || rows_n > 0;
            let resp = ui.interact(rr, ui.id().with(rid), if enabled { Sense::click() } else { Sense::hover() });
            let p = ui.painter().with_clip_rect(sheet_clip);
            let hov = enabled && resp.hovered();
            if hov {
                p.rect_filled(rr, t.r(2), t.hover);
            }
            p.rect_stroke(rr.shrink(0.5), t.r(2), Stroke::new(1.0, if hov { t.accent_line } else { t.line1 }));
            widgets::draw_text(ui, sheet_clip, rr, label, 11.0, if !enabled { t.fg_disabled } else if hov { t.accent_ink } else { t.fg2 }, Align2::CENTER_CENTER);
            if resp.clicked() {
                if rid == "home-recovery" {
                    st.modal = Some(Modal::Backups);
                } else {
                    es.home_recent_cleared = true;
                    st.toast(ToastLevel::Info, "已清除最近项目显示（不会删除任何工程文件；重新进入首页恢复）");
                }
            }
        }
    }
    y += header_h + 8.0;

    // 最近项目列表
    let list_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(inner_w, list_h));
    if rows_n == 0 {
        widgets::draw_text(
            ui,
            sheet_clip,
            Rect::from_min_size(Pos2::new(list_rect.left(), list_rect.top() + 24.0), Vec2::new(list_rect.width(), 18.0)),
            "暂无最近项目。打开或新建项目后，会显示在这里。",
            12.0,
            t.fg2,
            Align2::LEFT_CENTER,
        );
    } else {
        let projects = st.projects.clone();
        let list_clip = sheet_clip.intersect(list_rect);
        let scroll_delta = ui.input(|i| i.raw_scroll_delta.y);
        if ui.rect_contains_pointer(list_rect) && scroll_delta.abs() > 0.01 {
            es.home_recent_scroll = (es.home_recent_scroll - scroll_delta).clamp(0.0, (visible_n as f32 * row_h - list_h).max(0.0));
        }
        es.home_recent_scroll = es.home_recent_scroll.clamp(0.0, (visible_n as f32 * row_h - list_h).max(0.0));
        let off = es.home_recent_scroll;
        let first = (off / row_h).floor() as usize;
        let last = ((off + list_h) / row_h).ceil() as usize;
        let mut clicked: Option<String> = None;
        let mut delete_req: Option<String> = None;
        for i in first..last.min(visible_n) {
            let prj = &projects[i];
            let ry = list_rect.top() + i as f32 * row_h - off;
            let r = Rect::from_min_size(Pos2::new(list_rect.left(), ry), Vec2::new(list_rect.width(), row_h));
            let resp = ui.interact(r, ui.id().with(("recent", i, &prj.name)), Sense::click());
            let hovered = resp.hovered();
            let p = ui.painter().with_clip_rect(list_clip);
            let row_bg = if hovered {
                if echo_skin { t.hover } else { t.accent_soft }
            } else {
                t.bg_surface
            };
            p.rect_filled(r, 0.0, row_bg);
            p.line_segment([Pos2::new(r.left(), r.top() + 0.5), Pos2::new(r.right(), r.top() + 0.5)], Stroke::new(1.0, if hovered { if echo_skin { t.accent } else { t.accent_line } } else { t.line1 }));
            if hovered && echo_skin {
                p.rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.0, t.accent));
            }
            let fg_name = if hovered { t.accent_ink } else { if echo_skin { t.home_fg } else { t.fg1 } };
            let fg_path = if hovered { t.accent_ink } else { t.fg2 };
            let max_name_w = list_rect.width() * 0.5 - 12.0;
            let name_w = widgets::text_width(ui, &prj.name, 13.0).min(max_name_w);
            let name_r = Rect::from_min_max(Pos2::new(r.left() + 12.0, r.top()), Pos2::new(r.left() + 12.0 + max_name_w, r.bottom()));
            draw_bold_fit(ui, list_clip, name_r, &prj.name, 13.0, fg_name);
            let path_txt = if prj.path.is_empty() { "本地项目".to_string() } else { prj.path.clone() };
            let path_l = r.left() + 12.0 + name_w + 16.0;
            widgets::draw_text_fit(ui, list_clip, Rect::from_min_max(Pos2::new(path_l, r.top()), Pos2::new(r.right() - 12.0, r.bottom())), &path_txt, 12.0, fg_path, Align2::RIGHT_CENTER);
            if resp.clicked() {
                clicked = Some(prj.name.clone());
            }
            if resp.secondary_clicked() {
                delete_req = Some(prj.name.clone());
            }
        }
        // 滚动条（内容超出时）
        let total_h = visible_n as f32 * row_h;
        if total_h > list_h + 0.5 {
            let track = Rect::from_min_max(Pos2::new(list_rect.right() - 6.0, list_rect.top()), Pos2::new(list_rect.right() - 2.0, list_rect.bottom()));
            let p = ui.painter().with_clip_rect(list_clip);
            p.rect_filled(track, 2.0, alpha(t.fg3, 18.0));
            let th = (list_h / total_h * list_h).max(24.0);
            let ty = list_rect.top() + (off / (total_h - list_h).max(0.001)) * (list_h - th);
            p.rect_filled(Rect::from_min_size(Pos2::new(track.left(), ty), Vec2::new(track.width(), th)), 2.0, alpha(t.fg3, 90.0));
        }
        if let Some(name) = delete_req {
            st.modal = Some(Modal::Confirm(mw_ui_core::state::ConfirmKind::DeleteProject(name)));
        }
        if let Some(name) = clicked {
            es.home_recent_cleared = false;
            es.home_recent_scroll = 0.0;
            st.open_project(&name);
        }
    }

    // ---------- 底部状态带（固定全宽 28px）----------
    draw_status_bar(ui, st, t, es, full, clip);

    // ---------- 左侧更新记录拉手 / 展开面板 ----------
    let rail_area = Rect::from_min_max(Pos2::new(full.left(), home.top()), Pos2::new(full.left() + 300.0, home.bottom()));
    if es.home_rail_open {
        draw_rail_panel(ui, t, es, rail_area, clip);
    } else if full.width() > 780.0 {
        draw_rail_tab(ui, t, es, home, clip);
    }

    // ---------- 导航动作 ----------
    if let Some(id) = nav_action {
        match id {
            "open" => {
                es.home_recent_cleared = false;
                st.modal = Some(Modal::OpenProject);
            }
            "smart" => {
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("home_smart_open"), true));
            }
            "guide" => {
                es.home_rail_open = false;
                st.open_guide();
            }
            "new" => {
                es.home_recent_cleared = false;
                st.new_blank_project();
            }
            _ => {}
        }
    }

    // ---------- 「从对话稿新建」模态浮层 ----------
    {
        let smart_open: bool = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("home_smart_open"))).unwrap_or(false);
        if smart_open {
            home_dialog::draw_smart_modal(ui, st, t, full, clip);
        }
    }

    // ---------- 更新记录文章弹窗（面板条目点击）----------
    if let Some((vi, ei)) = es.changelog_selected {
        if let Some(v) = changelog_data::VERSIONS.get(vi) {
            if let Some(e) = v.entries.get(ei) {
                draw_entry_modal(ui, t, es, full, clip, v, e);
            } else {
                es.changelog_selected = None;
            }
        } else {
            es.changelog_selected = None;
        }
    }
}

// ============================ 顶条 ============================

fn draw_topbar(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, full: Rect, _light: bool) {
    let clip = ui.clip_rect();
    let bar = Rect::from_min_size(full.min, Vec2::new(full.width(), TOP_H));
    if t.skin.is_macos() {
        crate::shell::skin_effects::draw_vibrancy(ui, bar, crate::shell::skin_effects::VibrancyKind::Chrome, t, true);
    } else {
        ui.painter().with_clip_rect(clip).rect_filled(bar, 0.0, t.topbar_bg);
    }
    widgets::hline(ui, clip, bar.bottom() - 0.5, bar.left(), bar.right(), t.line1);

    // 左上「更新记录 vX」chip（点击打开全屏更新记录视图，与 Web #homeUpdatesBtn 一致）
    let label = "更新记录";
    let ver = changelog_data::LATEST_VERSION;
    let tw = widgets::bold_width(ui, label, 12.0);
    let vw = widgets::text_width(ui, ver, 10.5) + 10.0;
    let chip_w = 9.0 + 14.0 + 5.0 + tw + 5.0 + vw + 8.0;
    let chip = Rect::from_min_size(Pos2::new(bar.left() + 12.0, bar.top() + (TOP_H - 28.0) * 0.5), Vec2::new(chip_w, 28.0));
    let resp = ui.interact(chip, ui.id().with("home-updates-chip"), Sense::click());
    {
        let p = ui.painter().with_clip_rect(clip);
        let hov = resp.hovered();
        p.rect_filled(chip, t.r(1), if hov { t.accent_soft } else { t.bg_surface });
        p.rect_stroke(chip.shrink(0.5), t.r(1), Stroke::new(1.0, if hov { t.accent_line } else { t.line2 }));
        if resp.has_focus() {
            p.rect_stroke(chip.expand(2.0), t.r(1) + 2.0, Stroke::new(2.0, t.focus));
        }
        let fg = if hov { t.accent_ink } else { t.fg1 };
        let ic = Rect::from_min_size(Pos2::new(chip.left() + 9.0, chip.center().y - 7.0), Vec2::splat(14.0));
        draw_doc_icon(&p, ic, fg);
        widgets::draw_bold(ui, clip, Rect::from_min_max(Pos2::new(ic.right() + 5.0, chip.top()), Pos2::new(ic.right() + 5.0 + tw + 2.0, chip.bottom())), label, 12.0, fg, Align2::LEFT_CENTER);
        let pill = Rect::from_min_size(Pos2::new(ic.right() + 5.0 + tw + 5.0, chip.center().y - 8.0), Vec2::new(vw, 16.0));
        p.rect_filled(pill, t.r(1), t.accent_soft);
        widgets::draw_text(ui, clip, pill, ver, 10.5, t.accent_ink, Align2::CENTER_CENTER);
    }
    if resp.on_hover_text("打开更新记录（全屏双栏视图）").clicked() {
        home_changelog::open_all_latest(ui);
    }

    // 右侧窗口控制
    let win_w = 36.0;
    let mut rx = bar.right();
    let close_r = Rect::from_min_size(Pos2::new(rx - win_w, bar.top()), Vec2::new(win_w, bar.height()));
    rx = close_r.left();
    let max_r = Rect::from_min_size(Pos2::new(rx - win_w, bar.top()), Vec2::new(win_w, bar.height()));
    rx = max_r.left();
    let min_r = Rect::from_min_size(Pos2::new(rx - win_w, bar.top()), Vec2::new(win_w, bar.height()));
    rx = min_r.left();
    {
        let resp = ui.interact(close_r, ui.id().with("home-win-close"), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        if resp.hovered() {
            p.rect_filled(close_r, 0.0, if t.skin.is_macos() { Color32::from_rgb(0xff, 0x5f, 0x57) } else { t.danger_solid });
        }
        let c = if resp.hovered() { t.fg_on_accent } else { t.fg2 };
        let ic = Rect::from_center_size(close_r.center(), Vec2::splat(12.0));
        p.line_segment([Pos2::new(ic.left(), ic.top()), Pos2::new(ic.right(), ic.bottom())], Stroke::new(1.3, c));
        p.line_segment([Pos2::new(ic.right(), ic.top()), Pos2::new(ic.left(), ic.bottom())], Stroke::new(1.3, c));
        if resp.clicked() {
            st.outbox.push(mw_ui_core::state::AppCommand::Quit);
        }

        let resp = ui.interact(max_r, ui.id().with("home-win-max"), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        if resp.hovered() {
            p.rect_filled(max_r, 0.0, t.hover);
        }
        let c = if resp.hovered() { t.fg1 } else { t.fg2 };
        let ic = Rect::from_center_size(max_r.center(), Vec2::splat(10.0));
        p.rect_stroke(ic, 0.0, Stroke::new(1.2, c));
        if resp.clicked() {
            st.outbox.push(mw_ui_core::state::AppCommand::ToggleMaximize);
        }

        let resp = ui.interact(min_r, ui.id().with("home-win-min"), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        if resp.hovered() {
            p.rect_filled(min_r, 0.0, t.hover);
        }
        let c = if resp.hovered() { t.fg1 } else { t.fg2 };
        p.line_segment([Pos2::new(min_r.center().x - 5.0, min_r.center().y), Pos2::new(min_r.center().x + 5.0, min_r.center().y)], Stroke::new(1.3, c));
        if resp.clicked() {
            st.outbox.push(mw_ui_core::state::AppCommand::Minimize);
        }
    }

    // 空白拖动区
    let drag = Rect::from_min_max(Pos2::new(chip.right() + 6.0, bar.top()), Pos2::new(rx.max(chip.right() + 7.0), bar.bottom()));
    let resp = ui.interact(drag, ui.id().with("home-topbar-drag"), Sense::click_and_drag());
    if resp.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if resp.double_clicked() {
        st.outbox.push(mw_ui_core::state::AppCommand::ToggleMaximize);
    }
}

// ============================ 底部状态带 ============================

fn draw_status_bar(ui: &mut Ui, st: &mut AppState, t: &Tokens, _es: &mut EchoUi, full: Rect, clip: Rect) {
    let bar = Rect::from_min_size(Pos2::new(full.left(), full.bottom() - STATUS_H), Vec2::new(full.width(), STATUS_H));
    {
        let p = ui.painter().with_clip_rect(clip);
        if t.skin.is_macos() {
            crate::shell::skin_effects::draw_vibrancy(ui, bar, crate::shell::skin_effects::VibrancyKind::Statusbar, t, true);
        } else {
            p.rect_filled(bar, 0.0, t.bg_surface);
        }
        p.line_segment([Pos2::new(bar.left(), bar.top() + 0.5), Pos2::new(bar.right(), bar.top() + 0.5)], Stroke::new(1.0, t.line1));
    }

    // 左：回声工坊：M vX | 更新记录 →（点击打开全屏更新记录）
    let brand = changelog_data::PRODUCT;
    let ver = changelog_data::LATEST_VERSION;
    let w_brand = widgets::text_width(ui, brand, 12.0);
    let w_ver = widgets::text_width(ui, ver, 12.0);
    let w_more = widgets::text_width(ui, "更新记录 →", 12.0);
    let left_w = 13.0 + w_brand + 7.0 + w_ver + 7.0 + 1.0 + 10.0 + w_more + 13.0;
    let left_r = Rect::from_min_size(bar.min, Vec2::new(left_w, STATUS_H));
    let resp_l = ui.interact(left_r, ui.id().with("home-update-strip"), Sense::click());
    {
        let p = ui.painter().with_clip_rect(clip);
        let hov = resp_l.hovered();
        if hov {
            p.rect_filled(left_r, 0.0, t.accent_soft);
        }
        if resp_l.has_focus() {
            p.rect_stroke(left_r.shrink(2.0), 0.0, Stroke::new(2.0, t.focus));
        }
        let c = if hov { t.accent_ink } else { t.fg2 };
        let mut x = left_r.left() + 13.0;
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, bar.top()), Vec2::new(w_brand + 2.0, STATUS_H)), brand, 12.0, c, Align2::LEFT_CENTER);
        x += w_brand + 7.0;
        draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x, bar.top()), Vec2::new(w_ver + 2.0, STATUS_H)), ver, 12.0, c);
        x += w_ver + 7.0;
        p.line_segment([Pos2::new(x + 0.5, bar.top() + 6.0), Pos2::new(x + 0.5, bar.bottom() - 6.0)], Stroke::new(1.0, t.line2));
        x += 11.0;
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, bar.top()), Vec2::new(w_more + 2.0, STATUS_H)), "更新记录 →", 12.0, t.accent_ink, Align2::LEFT_CENTER);
    }
    if resp_l.on_hover_text("查看更新记录").clicked() {
        home_changelog::open_all_latest(ui);
    }

    // 右：语音状态角标（按云端 Key 是否配置显示；点击仅重测，不弹窗）
    let ali_ready = crate::dialogs::settings_voice::aliyun_ready();
    let local_note = match &st.voice {
        VoiceState::Checking => "正在检测本机系统音源".to_string(),
        VoiceState::Online { count } => format!("本机系统语音可用（{count} 个系统音源）"),
        VoiceState::Offline { .. } => "本机系统语音未上线".to_string(),
        VoiceState::Unavailable { .. } => "本机语音检测失败".to_string(),
    };
    let (txt, online_style): (String, bool) = if ali_ready {
        if matches!(st.voice, VoiceState::Checking) {
            ("正在检测语音服务…".to_string(), true)
        } else {
            ("阿里云语音已连接".to_string(), true)
        }
    } else {
        (CLOUD_WARN_TEXT.to_string(), false)
    };
    let tw = widgets::text_width(ui, &txt, 12.0);
    let rw = 13.0 + 7.0 + 7.0 + tw + 13.0;
    let right_r = Rect::from_min_size(Pos2::new(bar.right() - rw, bar.top()), Vec2::new(rw, STATUS_H));
    let resp_r = ui.interact(right_r, ui.id().with("home-voice"), Sense::click());
    {
        let p = ui.painter().with_clip_rect(clip);
        let hov = resp_r.hovered();
        if online_style {
            p.rect_filled(right_r, 0.0, t.accent);
            p.circle_filled(Pos2::new(right_r.left() + 16.5, right_r.center().y), 3.5, t.fg_on_accent);
            widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(right_r.left() + 27.0, bar.top()), Vec2::new(tw + 4.0, STATUS_H)), &txt, 12.0, t.fg_on_accent, Align2::LEFT_CENTER);
        } else {
            // 未配齐云端 Key：红底白字红框（固定实心色，不随亮暗主题变浅）
            p.rect_filled(right_r, 0.0, if hov { t.danger_banner_hover } else { t.danger_banner_bg });
            p.rect_stroke(right_r.shrink(0.75), 0.0, Stroke::new(1.5, t.danger_banner_line));
            p.circle_filled(Pos2::new(right_r.left() + 16.5, right_r.center().y), 3.5, t.danger_banner_ink);
            widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(right_r.left() + 27.0, bar.top()), Vec2::new(tw + 4.0, STATUS_H)), &txt, 12.0, t.danger_banner_ink, Align2::LEFT_CENTER);
        }
        if resp_r.has_focus() {
            p.rect_stroke(right_r.shrink(2.0), 0.0, Stroke::new(2.0, t.focus));
        }
    }
    let tip = if ali_ready {
        format!("{local_note}；已填写完整阿里云密钥。点此重新检测（测试云端真实连接请到 设置 → 语音接口 点「测试连接并试听」）")
    } else {
        format!("未填写完整的阿里云云端密钥（{local_note}）。到 设置 → 语音接口 填好 3 个 Key 并测试连接即可使用云端语音 · 点击重新检测")
    };
    let resp_r = resp_r.on_hover_text(tip);
    if resp_r.clicked() {
        st.refresh_voice();
    }
}

// ============================ 左侧更新记录拉手 / 面板 ============================

fn draw_rail_tab(ui: &mut Ui, t: &Tokens, es: &mut EchoUi, home: Rect, clip: Rect) {
    let tab_w = 34.0;
    let tab_h = 124.0;
    let y = home.top() + (home.height() - tab_h) * 0.5;
    let r = Rect::from_min_size(Pos2::new(home.left(), y), Vec2::new(tab_w, tab_h));
    let resp = ui.interact(r, ui.id().with("home-rail-tab"), Sense::click());
    let hov = resp.hovered();
    let p = ui.painter().with_clip_rect(clip);
    let bg = if hov { t.accent_soft } else { t.bg_surface };
    let fg = if hov { t.accent_ink } else { t.fg2 };
    let edge = if hov { t.accent_line } else { t.line2 };
    let rad = if t.skin.is_echo() { t.r(3) } else { t.r(4) };
    // 右侧圆角、左侧贴边
    p.rect_filled(r, rad, bg);
    p.rect_filled(Rect::from_min_size(r.min, Vec2::new(4.0, r.height())), 0.0, bg);
    p.rect_stroke(r, rad, Stroke::new(1.0, edge));
    p.rect_filled(Rect::from_min_size(Pos2::new(r.left() - 2.0, r.top() + 1.0), Vec2::new(4.0, r.height() - 2.0)), 0.0, bg);
    if resp.has_focus() {
        p.rect_stroke(r.expand(2.0), rad + 2.0, Stroke::new(2.0, t.focus));
    }
    let ic = Rect::from_center_size(Pos2::new(r.center().x, r.top() + 12.0 + 7.0), Vec2::splat(14.0));
    draw_doc_icon(&p, ic, fg);
    let mut ty = ic.bottom() + 8.0;
    for ch in "更新记录".chars() {
        let s = ch.to_string();
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(r.left(), ty), Vec2::new(r.width(), 15.0)), &s, 12.0, fg, Align2::CENTER_CENTER);
        ty += 14.8;
    }
    let cy = ty + 4.0;
    let ax = r.center().x;
    for dx in [0.0, 4.5] {
        p.line_segment([Pos2::new(ax - 4.0 + dx, cy), Pos2::new(ax + 0.5 + dx, cy + 4.0)], Stroke::new(1.3, fg));
        p.line_segment([Pos2::new(ax + 0.5 + dx, cy + 4.0), Pos2::new(ax - 4.0 + dx, cy + 8.0)], Stroke::new(1.3, fg));
    }
    let resp = resp.on_hover_text("展开更新记录");
    if resp.clicked() {
        es.home_rail_open = true;
    }
}

fn draw_rail_panel(ui: &mut Ui, t: &Tokens, es: &mut EchoUi, area: Rect, clip: Rect) {
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(Rect::from_min_size(Pos2::new(area.right(), area.top() + 4.0), Vec2::new(6.0, area.height() - 8.0)), 0.0, alpha(Color32::BLACK, 16.0));
    p.rect_filled(area, 0.0, t.bg_surface);
    p.line_segment([Pos2::new(area.right() - 0.5, area.top()), Pos2::new(area.right() - 0.5, area.bottom())], Stroke::new(1.0, t.line1));

    let (cur_cat, cur_key, _) = home_changelog::current_selection(ui);
    let cur_cat = if home_changelog::CATS.iter().any(|(c, _)| *c == cur_cat) { cur_cat } else { "all".to_string() };
    let flat = home_changelog::flat_for_cat(&cur_cat);

    // 头部 40px
    let head_h = 40.0;
    let head = Rect::from_min_size(area.min, Vec2::new(area.width(), head_h));
    p.rect_filled(head, 0.0, t.bg_sunken);
    p.line_segment([Pos2::new(head.left(), head.bottom() - 0.5), Pos2::new(head.right(), head.bottom() - 0.5)], Stroke::new(1.0, t.line1));
    let ic = Rect::from_min_size(Pos2::new(head.left() + 12.0, head.center().y - 7.0), Vec2::splat(14.0));
    draw_doc_icon(&p, ic, t.fg1);
    let tw = widgets::bold_width(ui, "更新记录", 13.0);
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(ic.right() + 6.0, head.top()), Vec2::new(tw + 2.0, head.height())), "更新记录", 13.0, t.fg1, Align2::LEFT_CENTER);
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(ic.right() + 6.0 + tw + 6.0, head.top()), Vec2::new(70.0, head.height())), &format!("{} 篇", flat.len()), 11.0, t.fg3, Align2::LEFT_CENTER);
    // 收起按钮（«）
    let fold = Rect::from_min_size(Pos2::new(head.right() - 12.0 - 22.0, head.center().y - 11.0), Vec2::splat(22.0));
    let resp_fold = ui.interact(fold, ui.id().with("home-rail-fold"), Sense::click());
    {
        let pp = ui.painter().with_clip_rect(clip);
        if resp_fold.hovered() {
            pp.rect_filled(fold, t.r(1), t.hover);
        }
        let c = if resp_fold.hovered() { t.fg1 } else { t.fg3 };
        let cx = fold.center().x;
        let cy = fold.center().y;
        for dx in [-1.5, 3.0] {
            pp.line_segment([Pos2::new(cx + dx + 2.5, cy - 4.5), Pos2::new(cx + dx - 1.5, cy)], Stroke::new(1.3, c));
            pp.line_segment([Pos2::new(cx + dx - 1.5, cy), Pos2::new(cx + dx + 2.5, cy + 4.5)], Stroke::new(1.3, c));
        }
    }
    if resp_fold.clicked() {
        es.home_rail_open = false;
    }

    // 分类等宽网格（6 项：窄 3×2 / 宽 6 列，一次看全不横向滚动；左缘 12px 对齐）
    let inner_x = area.left() + 12.0;
    let inner_w = (area.width() - 24.0).max(120.0);
    let gap = 4.0;
    let cols = if inner_w >= 6.0 * 72.0 + 5.0 * gap {
        6
    } else if inner_w >= 3.0 * 72.0 + 2.0 * gap {
        3
    } else {
        2
    };
    let rows = (home_changelog::CATS.len() + cols - 1) / cols;
    let cw = (inner_w - gap * (cols - 1) as f32) / cols as f32;
    let mut cy = head.bottom() + 8.0;
    let mut cats_clicked: Option<&'static str> = None;
    for (i, (key, label)) in home_changelog::CATS.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let r = Rect::from_min_size(Pos2::new(inner_x + col as f32 * (cw + gap), cy + row as f32 * (28.0 + gap)), Vec2::new(cw, 28.0));
        // 裁剪到面板
        let r = r.intersect(Rect::from_min_max(Pos2::new(area.left(), head.bottom()), area.max));
        if r.width() < 10.0 {
            continue;
        }
        let resp = ui.interact(r, ui.id().with(("home-rail-cat", i)), Sense::click());
        let on = cur_cat == *key;
        let pp = ui.painter().with_clip_rect(clip);
        let bg = if on { t.accent_soft } else if resp.hovered() { t.bg_raised } else { t.bg_sunken };
        let edge = if on || resp.hovered() { t.accent_line } else { t.line1 };
        pp.rect_filled(r, t.r(1), bg);
        pp.rect_stroke(r.shrink(0.5), t.r(1), Stroke::new(1.0, edge));
        if resp.has_focus() {
            pp.rect_stroke(r.expand(1.0), t.r(1) + 1.0, Stroke::new(2.0, t.focus));
        }
        let fg = if on { t.accent_ink } else { t.fg2 };
        if on {
            widgets::draw_bold(ui, clip, r.shrink2(Vec2::new(3.0, 0.0)), label, 12.0, fg, Align2::CENTER_CENTER);
        } else {
            widgets::draw_text(ui, clip, r.shrink2(Vec2::new(3.0, 0.0)), label, 12.0, fg, Align2::CENTER_CENTER);
        }
        if resp.clicked() {
            cats_clicked = Some(*key);
        }
    }
    if let Some(k) = cats_clicked {
        home_changelog::set_rail_cat(ui, k);
        es.home_rail_scroll = 0.0;
    }
    let cats_bottom = cy + rows as f32 * 28.0 + (rows.saturating_sub(1)) as f32 * gap + 10.0;
    p.line_segment([Pos2::new(area.left(), cats_bottom - 0.5), Pos2::new(area.right(), cats_bottom - 0.5)], Stroke::new(1.0, t.line1));

    // 列表（按版本分组，与全屏左栏同规格）
    let footer_h = 40.0;
    let list_area = Rect::from_min_max(Pos2::new(area.left(), cats_bottom), Pos2::new(area.right(), area.bottom() - footer_h));
    let list_clip = clip.intersect(list_area);
    let groups = home_changelog::groups_for_cat(&cur_cat);
    let row_h = 28.0;
    let group_head_h = 26.0;
    let mut total_h = 6.0;
    for (_, es_idx) in &groups {
        total_h += group_head_h + es_idx.len() as f32 * row_h + 8.0;
    }
    total_h += 12.0;
    if ui.rect_contains_pointer(list_area) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.01 {
            es.home_rail_scroll = (es.home_rail_scroll - dy).max(0.0);
        }
    }
    let max_scroll = (total_h - list_area.height()).max(0.0);
    es.home_rail_scroll = es.home_rail_scroll.clamp(0.0, max_scroll);
    if groups.is_empty() {
        widgets::draw_text(ui, clip, list_area, "该分类下暂无更新记录", 12.5, t.fg3, Align2::CENTER_CENTER);
    } else {
        let mut y = list_area.top() + 6.0 - es.home_rail_scroll;
        let lp = ui.painter().with_clip_rect(list_clip);
        let mut clicked: Option<String> = None;
        for (gi, (vi, es_idx)) in groups.iter().enumerate() {
            let v = &changelog_data::VERSIONS[*vi];
            let gh = Rect::from_min_size(Pos2::new(list_area.left() + 12.0, y + 3.0), Vec2::new(list_area.width() - 22.0, group_head_h - 6.0));
            if y + group_head_h >= list_area.top() - 4.0 && y <= list_area.bottom() + 4.0 {
                let vw = widgets::bold_width(ui, v.version, 12.0);
                widgets::draw_bold(ui, list_clip, Rect::from_min_size(Pos2::new(gh.left() + 7.0, gh.top()), Vec2::new(vw + 4.0, gh.height())), v.version, 12.0, t.fg1, Align2::LEFT_CENTER);
                let mut x = gh.left() + 7.0 + vw + 6.0;
                if v.current {
                    let now_txt = "当前";
                    let nw = widgets::text_width(ui, now_txt, 10.5) + 12.0;
                    let pill = Rect::from_min_size(Pos2::new(x, gh.center().y - 8.0), Vec2::new(nw, 16.0));
                    lp.rect_filled(pill, t.r(1), t.ok_soft);
                    lp.rect_stroke(pill, t.r(1), Stroke::new(1.0, alpha(t.ok, 92.0)));
                    widgets::draw_text(ui, list_clip, pill, now_txt, 10.5, t.ok_ink, Align2::CENTER_CENTER);
                    x += nw;
                }
                let _ = x;
                widgets::draw_text(ui, list_clip, Rect::from_min_size(Pos2::new(gh.right() - 80.0, gh.top()), Vec2::new(80.0, gh.height())), v.date, 11.0, t.fg3, Align2::RIGHT_CENTER);
            }
            y += group_head_h;
            for ei in es_idx {
                let e = &v.entries[*ei];
                let key = home_changelog::key_for(*vi, *ei);
                let overview = home_changelog::is_overview(e);
                let row_x = if overview { list_area.left() + 12.0 } else { list_area.left() + 22.0 };
                let row_w = list_area.right() - 10.0 - row_x;
                let r = Rect::from_min_size(Pos2::new(row_x, y + 1.0), Vec2::new(row_w, row_h - 2.0));
                if r.bottom() > list_area.top() - 4.0 && r.top() < list_area.bottom() + 4.0 {
                    let resp = ui.interact(r, ui.id().with(("ch-item", *vi, *ei)), Sense::click());
                    let rp = ui.painter().with_clip_rect(list_clip);
                    let active = cur_key == key;
                    if active {
                        rp.rect_filled(r, t.r(1), t.accent_soft);
                        rp.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 0.0, t.accent);
                        rp.rect_stroke(r.shrink(0.5), t.r(1), Stroke::new(1.0, t.accent_line));
                    } else if overview {
                        rp.rect_filled(r, t.r(1), alpha(t.accent_soft, 45.0));
                    } else if resp.hovered() {
                        rp.rect_filled(r, t.r(1), t.hover);
                    }
                    if !overview && !active {
                        rp.rect_filled(Rect::from_min_size(Pos2::new(r.left() - 8.0, r.top() + 2.0), Vec2::new(2.0, r.height() - 4.0)), 1.0, t.line2);
                    }
                    if resp.has_focus() {
                        rp.rect_stroke(r.expand(1.0), t.r(1) + 1.0, Stroke::new(2.0, t.focus));
                    }
                    let (cbg, cfg) = home_changelog::cat_colors(e.category, t);
                    let ctxt = home_changelog::cat_label(e.category);
                    let cw2 = (widgets::text_width(ui, ctxt, 10.5) + 10.0).max(46.0);
                    let chip = Rect::from_min_size(Pos2::new(r.left() + 6.0, r.center().y - 9.0), Vec2::new(cw2, 18.0));
                    rp.rect_filled(chip, t.r(1), cbg);
                    if e.category == "summary" {
                        rp.rect_stroke(chip, t.r(1), Stroke::new(1.0, t.accent_line));
                    }
                    widgets::draw_text(ui, list_clip, chip, ctxt, 10.5, cfg, Align2::CENTER_CENTER);
                    let title = if e.short_title.is_empty() { v.title } else { e.short_title };
                    let tf = if active { t.accent_ink } else if overview { t.fg1 } else { t.fg2 };
                    let tr = Rect::from_min_max(Pos2::new(chip.right() + 6.0, r.top()), Pos2::new(r.right() - 4.0, r.bottom()));
                    if overview || active {
                        widgets::draw_bold_fit(ui, list_clip, tr, title, 12.0, tf, Align2::LEFT_CENTER);
                    } else {
                        widgets::draw_text_fit(ui, list_clip, tr, title, 12.0, tf, Align2::LEFT_CENTER);
                    }
                    if resp.clicked() {
                        clicked = Some(key);
                    }
                }
                y += row_h;
            }
            let ly = y + 4.0;
            if ly > list_area.top() && ly < list_area.bottom() && gi + 1 < groups.len() {
                lp.line_segment([Pos2::new(list_area.left() + 12.0, ly), Pos2::new(list_area.right() - 10.0, ly)], Stroke::new(1.0, t.line1));
            }
            y += 8.0;
        }
        // 滚动条
        if max_scroll > 0.5 {
            let track = Rect::from_min_max(Pos2::new(list_area.right() - 8.0, list_area.top() + 4.0), Pos2::new(list_area.right() - 4.0, list_area.bottom() - 4.0));
            lp.rect_filled(track, 2.0, alpha(t.fg3, 18.0));
            let th = (list_area.height() / total_h * track.height()).max(28.0);
            let ty = track.top() + (es.home_rail_scroll / max_scroll) * (track.height() - th);
            lp.rect_filled(Rect::from_min_size(Pos2::new(track.left(), ty), Vec2::new(track.width(), th)), 2.0, alpha(t.fg3, 90.0));
        }
        if let Some(k) = clicked {
            home_changelog::open_with(ui, &k, &cur_cat, es.home_rail_scroll);
        }
    }

    // 底栏「查看全部 N 个版本 →」
    let footer = Rect::from_min_max(Pos2::new(area.left(), area.bottom() - footer_h), area.max);
    {
        let fp = ui.painter().with_clip_rect(clip);
        fp.rect_filled(footer, 0.0, t.bg_sunken);
        fp.line_segment([Pos2::new(footer.left(), footer.top() + 0.5), Pos2::new(footer.right(), footer.top() + 0.5)], Stroke::new(1.0, t.line1));
    }
    let fresp = ui.interact(footer, ui.id().with("home-rail-all"), Sense::click());
    {
        let fp = ui.painter().with_clip_rect(clip);
        if fresp.hovered() {
            fp.rect_filled(footer.shrink(1.0), t.r(1), t.accent_soft);
        }
        if fresp.has_focus() {
            fp.rect_stroke(footer.shrink(2.0), 0.0, Stroke::new(2.0, t.focus));
        }
    }
    let all_txt = format!("查看全部 {} 个版本 →", changelog_data::VERSIONS.len());
    widgets::draw_bold(ui, clip, footer, &all_txt, 12.0, t.accent_ink, Align2::CENTER_CENTER);
    if fresp.clicked() {
        home_changelog::open_all_latest(ui);
    }
}

fn draw_entry_modal(ui: &mut Ui, t: &Tokens, es: &mut EchoUi, full: Rect, clip: Rect, v: &ChVersion, e: &ChEntry) {
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(full, 0.0, t.scrim);
    let w = 760.0_f32.min(full.width() - 48.0);
    let h = (full.height() - 80.0).max(300.0);
    let box_r = Rect::from_center_size(full.center(), Vec2::new(w, h));
    p.rect_filled(box_r, t.r(3), t.bg_raised);
    p.rect_stroke(box_r, t.r(3), Stroke::new(1.0, t.line1));

    // 点击遮罩关闭
    let bg_resp = ui.interact(full, ui.id().with("ch-modal-bg"), Sense::click());
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) || (bg_resp.clicked() && !box_r.contains(ui.input(|i| i.pointer.interact_pos()).unwrap_or(Pos2::new(-1.0e9, -1.0e9)))) {
        es.changelog_selected = None;
        return;
    }
    // 拦截盒内点击
    let _ = ui.interact(box_r, ui.id().with("ch-modal-box"), Sense::click());

    let pad = 24.0;
    let x0 = box_r.left() + pad;
    let x1 = box_r.right() - pad;
    let mut y = box_r.top() + 18.0;

    // 关闭按钮
    let close = Rect::from_min_size(Pos2::new(x1 - 24.0, y), Vec2::splat(24.0));
    let resp_close = ui.interact(close, ui.id().with("ch-modal-close"), Sense::click());
    {
        let p = ui.painter().with_clip_rect(clip);
        if resp_close.hovered() {
            p.rect_filled(close, t.r(2), t.hover);
        }
        let c = t.fg2;
        p.line_segment([Pos2::new(close.center().x - 5.0, close.center().y - 5.0), Pos2::new(close.center().x + 5.0, close.center().y + 5.0)], Stroke::new(1.4, c));
        p.line_segment([Pos2::new(close.center().x + 5.0, close.center().y - 5.0), Pos2::new(close.center().x - 5.0, close.center().y + 5.0)], Stroke::new(1.4, c));
    }
    if resp_close.clicked() {
        es.changelog_selected = None;
        return;
    }

    // 头部：版本 + 日期 + 分类 + 标题
    let (cat_txt, cat_bg, cat_fg) = cat_style(e.category, t);
    let vw = widgets::text_width(ui, v.version, 13.0);
    let chip = Rect::from_min_size(Pos2::new(x0, y + 1.0), Vec2::new(vw + 14.0, 20.0));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(chip, t.r(2), t.accent_soft);
        p.rect_stroke(chip, t.r(2), Stroke::new(1.0, t.accent_line));
        widgets::draw_text(ui, clip, chip, v.version, 13.0, t.accent_ink, Align2::CENTER_CENTER);
    }
    let mut hx = chip.right() + 8.0;
    let cw = widgets::text_width(ui, cat_txt, 11.0) + 12.0;
    let cchip = Rect::from_min_size(Pos2::new(hx, y + 2.0), Vec2::new(cw, 18.0));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(cchip, t.r(1), cat_bg);
        widgets::draw_text(ui, clip, cchip, cat_txt, 11.0, cat_fg, Align2::CENTER_CENTER);
    }
    hx += cw + 8.0;
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(hx, y), Vec2::new(120.0, 22.0)), v.date, 12.0, t.fg3, Align2::LEFT_CENTER);
    y += 32.0;

    // 标题（自动换行，最多 2 行）
    let title = format!("{} · {}", v.title, e.short_title);
    let used = widgets::draw_wrapped(ui, clip, Pos2::new(x0, y), x1 - x0 - 40.0, &title, 19.0, t.fg1, 28.0);
    y += used + 8.0;
    if !v.summary.is_empty() {
        let used = widgets::draw_wrapped(ui, clip, Pos2::new(x0, y), x1 - x0, v.summary, 13.0, t.fg2, 21.0);
        y += used + 12.0;
    }
    {
        let p = ui.painter().with_clip_rect(clip);
        p.line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], Stroke::new(1.0, t.line1));
    }
    y += 12.0;

    // 正文滚动区
    let body = Rect::from_min_max(Pos2::new(x0, y), Pos2::new(x1, box_r.bottom() - 16.0));
    let body_delta = ui.input(|i| i.raw_scroll_delta.y);
    if ui.rect_contains_pointer(body) && body_delta.abs() > 0.01 {
        es.changelog_scroll = (es.changelog_scroll - body_delta).max(0.0);
    }
    let body_clip = clip.intersect(body);
    // 先量总高
    let mut total = 0.0;
    for s in e.sections {
        total += 30.0;
        for it in s.items {
            if !it.sub.is_empty() {
                total += 24.0;
            }
            for b in it.bullets {
                total += wrapped_height(ui, b, 13.5, body.width() - 26.0).max(22.0) + 4.0;
            }
            total += 8.0;
        }
        total += 8.0;
    }
    es.changelog_scroll = es.changelog_scroll.clamp(0.0, (total - body.height()).max(0.0));
    let mut by = body.top() - es.changelog_scroll;
    let p = ui.painter().with_clip_rect(body_clip);
    let mut sec_no = 0usize;
    for s in e.sections {
        sec_no += 1;
        if by > body.bottom() {
            break;
        }
        // 小节标题：左侧 3px accent 竖条
        if by + 24.0 > body.top() {
            p.rect_filled(Rect::from_min_size(Pos2::new(body.left(), by + 2.0), Vec2::new(3.0, 18.0)), 0.0, t.accent);
            widgets::draw_text(ui, body_clip, Rect::from_min_size(Pos2::new(body.left() + 10.0, by), Vec2::new(body.width() - 10.0, 24.0)), &format!("{}. {}", sec_no, s.heading), 15.0, t.fg1, Align2::LEFT_CENTER);
        }
        by += 30.0;
        for it in s.items {
            if !it.sub.is_empty() {
                if by + 20.0 > body.top() && by < body.bottom() {
                    draw_bold(ui, body_clip, Rect::from_min_size(Pos2::new(body.left() + 10.0, by), Vec2::new(body.width() - 10.0, 22.0)), &it.sub, 13.5, t.fg1);
                }
                by += 24.0;
            }
            for b in it.bullets {
                let clean = strip_md(b);
                let hh = wrapped_height(ui, &clean, 13.5, body.width() - 26.0).max(22.0);
                if by + hh > body.top() && by < body.bottom() {
                    // 圆点
                    p.circle_filled(Pos2::new(body.left() + 16.0, by + 11.0), 2.0, t.fg3);
                    widgets::draw_wrapped(ui, body_clip, Pos2::new(body.left() + 26.0, by), body.width() - 26.0, &clean, 13.5, t.fg1, 22.0);
                }
                by += hh + 4.0;
            }
            by += 8.0;
        }
        by += 8.0;
    }
    // 底部滚动提示
    if total > body.height() {
        let hint = format!("滚动查看全部内容（{:.0}%）", (es.changelog_scroll / (total - body.height()).max(1.0) * 100.0).clamp(0.0, 100.0));
        widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(x0, box_r.bottom() - 15.0), Vec2::new(x1 - x0, 12.0)), &hint, 10.5, t.fg3, Align2::CENTER_CENTER);
    }
}

// ============================ 绘制工具 ============================

/// 文档线性图标（顶栏/拉手/面板头通用，14px 与 Web `#i-doc` 同源造型）。
fn draw_doc_icon(p: &egui::Painter, r: Rect, c: Color32) {
    p.rect_stroke(r.shrink2(Vec2::new(2.0, 1.0)), 1.5, Stroke::new(1.3, c));
    p.line_segment([Pos2::new(r.left() + 5.0, r.center().y), Pos2::new(r.right() - 4.0, r.center().y)], Stroke::new(1.1, c));
    p.line_segment([Pos2::new(r.left() + 5.0, r.center().y + 3.0), Pos2::new(r.right() - 6.0, r.center().y + 3.0)], Stroke::new(1.1, c));
}

/// macOS / 剪辑台首页点阵底纹：radial-gradient(var(--line-1) 1px, transparent 1px) / 18px。
fn draw_dot_pattern(p: &egui::Painter, area: Rect, color: Color32) {
    let step = 18.0_f32;
    let start_x = area.left() + 9.0;
    let start_y = area.top() + 9.0;
    let mut y = start_y;
    while y < area.bottom() + step {
        let mut x = start_x;
        while x < area.right() + step {
            if x >= area.left() - 2.0 && x <= area.right() + 2.0 && y >= area.top() - 2.0 && y <= area.bottom() + 2.0 {
                p.circle_filled(Pos2::new(x, y), 1.0, color);
            }
            x += step;
        }
        y += step;
    }
}

fn draw_hex_pattern(p: &egui::Painter, area: Rect, color: Color32) {
    let st = Stroke::new(2.0, color);
    let start_x = area.left() - HEX_W;
    let start_y = area.top() - HEX_H;
    let mut ty = start_y;
    while ty < area.bottom() {
        let mut tx = start_x;
        while tx < area.right() {
            let o = Vec2::new(tx, ty);
            // 六角外框 + 内框（左列中心 (24,27)，右列中心 (72,69.25)）
            poly(p, o, &[(24.0, 2.0), (46.0, 14.5), (46.0, 39.5), (24.0, 52.0), (2.0, 39.5), (2.0, 14.5)], st, true, area);
            poly(p, o, &[(24.0, 12.0), (38.0, 20.0), (38.0, 36.0), (24.0, 44.0), (10.0, 36.0), (10.0, 20.0)], st, true, area);
            poly(p, o, &[(72.0, 44.0), (94.0, 56.5), (94.0, 81.5), (72.0, 94.0), (50.0, 81.5), (50.0, 56.5)], st, true, area);
            poly(p, o, &[(72.0, 54.0), (86.0, 62.0), (86.0, 78.0), (72.0, 86.0), (58.0, 78.0), (58.0, 62.0)], st, true, area);
            poly(p, o, &[(72.0, -40.0), (94.0, -27.5), (94.0, -2.5), (72.0, 10.0), (50.0, -2.5), (50.0, -27.5)], st, true, area);
            // 底边截断线
            p.line_segment([Pos2::new(tx + 24.0, ty + 86.0), Pos2::new(tx + 46.0, ty + 98.5)], st);
            p.line_segment([Pos2::new(tx + 46.0, ty + 98.5), Pos2::new(tx + 46.0, ty + 106.0)], st);
            tx += HEX_W;
        }
        ty += HEX_H;
    }
}

/// 画多边形折线（仅当外接矩形与可见区相交才画，避免无谓顶点）。
fn poly(p: &egui::Painter, o: Vec2, pts: &[(f32, f32)], st: Stroke, closed: bool, area: Rect) {
    let min_x = pts.iter().map(|q| q.0).fold(f32::INFINITY, f32::min);
    let max_x = pts.iter().map(|q| q.0).fold(f32::NEG_INFINITY, f32::max);
    let min_y = pts.iter().map(|q| q.1).fold(f32::INFINITY, f32::min);
    let max_y = pts.iter().map(|q| q.1).fold(f32::NEG_INFINITY, f32::max);
    if o.x + max_x < area.left() || o.x + min_x > area.right() || o.y + max_y < area.top() || o.y + min_y > area.bottom() {
        return;
    }
    let mut v: Vec<Pos2> = pts.iter().map(|(x, y)| Pos2::new(o.x + x, o.y + y)).collect();
    if closed {
        v.push(v[0]);
    }
    p.add(egui::Shape::line(v, st));
}

/// 标题加粗（使用真粗体字族 mw-bold）。
fn draw_bold(ui: &Ui, clip: Rect, area: Rect, text: &str, size: f32, color: Color32) {
    draw_bold_in(ui, clip, area, text, size, color, Align2::LEFT_CENTER);
}

fn draw_bold_in(ui: &Ui, clip: Rect, area: Rect, text: &str, size: f32, color: Color32, align: Align2) {
    widgets::draw_bold(ui, clip, area, text, size, color, align);
}

fn draw_bold_fit(ui: &Ui, clip: Rect, area: Rect, text: &str, size: f32, color: Color32) {
    widgets::draw_bold_fit(ui, clip, area, text, size, color, Align2::LEFT_CENTER);
}

/// 估算自动换行文本高度（与 widgets::draw_wrapped 一致的按行累计规则）。
fn wrapped_height(ui: &Ui, text: &str, size: f32, max_w: f32) -> f32 {
    let fid = widgets::font(size);
    let mut total = 0.0;
    for para in text.split('\n') {
        let g = ui.painter().layout(para.to_owned(), fid.clone(), Color32::WHITE, max_w.max(16.0));
        total += g.size().y.max(size * 1.5);
    }
    total
}

/// 去掉更新记录正文里的轻量 Markdown 标记（**粗体**、`代码`），保留纯文本。
fn strip_md(s: &str) -> String {
    s.replace("**", "").replace('`', "")
}

/// 首页 logo：彩色场记板 M 图标近似（Web 端为 assets/moworkshop-echo-m.png）。
fn brand_tex_candidates() -> Vec<std::path::PathBuf> {
    let rel = "moworkshop-echo-m.png";
    let mut v: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(d) = std::env::var("MW_ASSETS_DIR") {
        let dp = std::path::PathBuf::from(d);
        v.push(dp.join(rel));
        v.push(dp.join("echo").join(rel));
        if let Some(parent) = dp.parent() {
            v.push(parent.join(rel));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(mut dir) = exe.parent().map(|p| p.to_path_buf()) {
            for _ in 0..6 {
                v.push(dir.join("frontend/assets").join(rel));
                v.push(dir.join("assets").join(rel));
                if !dir.pop() {
                    break;
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        v.push(cwd.join("frontend/assets").join(rel));
        v.push(cwd.join("assets").join(rel));
        v.push(cwd.join("../frontend/assets").join(rel));
    }
    v.push(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../frontend/assets").join(rel));
    v
}

fn brand_tex(ctx: &Context) -> Option<TextureHandle> {
    use std::sync::{Mutex, OnceLock};
    static BRAND: OnceLock<Mutex<Option<TextureHandle>>> = OnceLock::new();
    let lock = BRAND.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        if guard.is_none() {
            for p in brand_tex_candidates() {
                if p.is_file() {
                    if let Ok(img) = image::open(&p).map(|i| i.to_rgba8()) {
                        let (w, h) = img.dimensions();
                        let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
                        *guard = Some(ctx.load_texture("mw-home-brand-original", ci, TextureOptions::LINEAR));
                        break;
                    }
                }
            }
        }
        return guard.clone();
    }
    None
}

fn draw_logo(ui: &Ui, clip: Rect, r: Rect, t: &Tokens) {
    if let Some(tex) = brand_tex(ui.ctx()) {
        ui.painter().with_clip_rect(clip).image(tex.id(), r, Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)), Color32::WHITE);
        return;
    }
    let p = ui.painter().with_clip_rect(clip);
    // 外框（圆角深色底）
    p.rect_filled(r, 10.0, Color32::from_rgb(0x2f, 0x3d, 0x50));
    // 场记板斜条纹（顶部）
    let top = Rect::from_min_size(r.min + Vec2::new(3.0, 4.0), Vec2::new(r.width() - 6.0, 10.0));
    p.rect_filled(top, 2.0, Color32::from_rgb(0xf5, 0xf7, 0xfa));
    for i in 0..4 {
        let x = top.left() + 2.0 + i as f32 * ((top.width() - 4.0) / 4.0);
        let w = (top.width() - 4.0) / 8.0;
        let col = match i {
            0 => Color32::from_rgb(0x15, 0x8c, 0xba),
            1 => Color32::from_rgb(0xff, 0x85, 0x1b),
            2 => Color32::from_rgb(0x23, 0xa5, 0x5c),
            _ => Color32::from_rgb(0xe0, 0x4b, 0x4b),
        };
        p.add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(x, top.bottom()),
                Pos2::new(x + w, top.bottom()),
                Pos2::new(x + w + 3.0, top.top()),
                Pos2::new(x + 3.0, top.top()),
            ],
            col,
            Stroke::NONE,
        ));
    }
    // 白色 M
    let c = Color32::from_rgb(0xf5, 0xf7, 0xfa);
    let st = Stroke::new(3.4, c);
    let m = Rect::from_min_max(Pos2::new(r.left() + 12.0, top.bottom() + 6.0), Pos2::new(r.right() - 12.0, r.bottom() - 8.0));
    let pts = [
        Pos2::new(m.left(), m.bottom()),
        Pos2::new(m.left(), m.top()),
        Pos2::new(m.center().x, m.center().y + 3.0),
        Pos2::new(m.right(), m.top()),
        Pos2::new(m.right(), m.bottom()),
    ];
    for w in pts.windows(2) {
        p.line_segment([w[0], w[1]], st);
    }
    let _ = t;
}

// ============================ 拖入文件打开 ============================

/// 解析拖入路径（也供测试调用）。返回 true 表示识别并处理了工程文件。
pub fn open_dropped_path(st: &mut AppState, path_str: &str) -> bool {
    let p = std::path::PathBuf::from(path_str.trim().trim_matches('"'));
    if !p.exists() {
        st.toast(ToastLevel::Error, &format!("拖入的路径不存在：{}", p.display()));
        return false;
    }
    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    if p.is_dir() || ext == "emprojects" || ext == "rgpj" {
        if !st.connection.is_offline_demo() {
            // 服务端 /api/rgpj/open 同时支持 .emprojects / .rgpj / 含工程文件的目录
            st.open_rgpj(&p.to_string_lossy());
            // 若返回名是完整路径，修正显示名
            if let Some(pn) = st.project_name.clone() {
                if pn.contains('/') || pn.contains('\\') {
                    let nice = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or(pn);
                    st.project_name = Some(nice);
                }
            }
            return st.view == mw_ui_core::state::View::Workspace;
        }
        // 离线模式：本地解析 .emprojects（EMPROJ2/3 容器）或 .rgpj JSON，构造会话工程进入普通模式
        if let Some((name, doc)) = load_local_project_fallback(&p) {
            st.project_name = Some(name.clone());
            st.doc_raw = Some(doc);
            let rgl = st.doc_raw.as_ref().and_then(|d| d["rgl"].as_str()).unwrap_or("").to_string();
            st.set_script(rgl.clone(), "拖入文件打开", false);
            st.rgl = rgl;
            st.history.clear();
            st.dirty = false;
            st.mode = mw_ui_core::state::Mode::Normal;
            st.view = mw_ui_core::state::View::Workspace;
            st.modal = None;
            st.compile_now();
            st.toast(ToastLevel::Success, &format!("已打开工程「{name}」（离线本地读取）"));
            return true;
        }
        st.toast(ToastLevel::Error, &format!("无法识别拖入的工程文件：{}（在线连接服务可自动导入）", p.display()));
        return false;
    }
    st.toast(ToastLevel::Warn, "只支持拖入 .emprojects / .rgpj 工程文件或工程目录");
    false
}

fn load_local_project_fallback(p: &std::path::Path) -> Option<(String, serde_json::Value)> {
    if p.is_dir() {
        let mut found: Vec<std::path::PathBuf> = std::fs::read_dir(p).ok()?
            .flatten().map(|e| e.path())
            .filter(|x| {
                let e = x.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                x.is_file() && (e == "emprojects" || e == "rgpj")
            }).collect();
        found.sort();
        if found.len() != 1 {
            return None;
        }
        return load_local_project_fallback(&found[0]);
    }
    let raw = std::fs::read(p).ok()?;
    if raw.starts_with(b"{\n") || raw.first() == Some(&b'{') {
        // .rgpj 或纯 JSON bundle
        let v: serde_json::Value = serde_json::from_slice(&raw).ok()?;
        let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "拖入工程".into());
        if v.get("rgl").is_some() {
            let mut doc = v;
            let name = doc["meta"]["name"].as_str().unwrap_or(&stem).to_string();
            if doc.get("media").is_none() {
                doc["media"] = serde_json::Value::String(String::new());
            }
            if doc.get("chars").is_none() {
                doc["chars"] = serde_json::Value::String(String::new());
            }
            return Some((name, doc));
        }
        if let Some(docs) = v["docs"].as_array() {
            if let Some(first) = docs.first() {
                let mut d = first.clone();
                if d.get("meta").is_none() {
                    d["meta"] = serde_json::json!({ "name": stem });
                }
                let name = d["meta"]["name"].as_str().unwrap_or(&stem).to_string();
                return Some((name, d));
            }
        }
        return None;
    }
    // EMPROJ2/3 为 gzip/zlib 压缩二进制容器，离线无 HTTP 服务时不做有损猜测。
    let _ = raw;
    None
}

fn handle_dropped_files(ui: &mut Ui, st: &mut AppState, t: &Tokens) {
    let dropped = ui.input(|i| i.raw.dropped_files.clone());
    let hover_files = ui.input(|i| i.raw.hovered_files.len());
    if hover_files > 0 {
        let p = ui.painter().with_clip_rect(ui.max_rect());
        p.rect_filled(ui.max_rect(), 0.0, alpha(t.solid, 28.0));
        let r = Rect::from_center_size(ui.max_rect().center(), Vec2::new(380.0, 96.0));
        p.rect_filled(r, t.r(2), t.bg_raised);
        p.rect_stroke(r, egui::Rounding::same(6.0), Stroke::new(2.0, t.accent));
        widgets::draw_text(ui, ui.max_rect(), r, "松开鼠标打开工程（支持 .emprojects / .rgpj）", 14.0, t.fg1, Align2::CENTER_CENTER);
    }
    for f in dropped {
        if let Some(path) = f.path {
            open_dropped_path(st, &path.to_string_lossy());
            return;
        } else if !f.name.is_empty() {
            open_dropped_path(st, &f.name);
            return;
        }
    }
}

