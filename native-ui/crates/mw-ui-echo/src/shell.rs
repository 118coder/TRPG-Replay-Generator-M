//! 外壳：左侧图标栏（rail，echo 50px）、顶栏（topbar，40px）、底部状态栏（24px）。
//! 1:1 复刻 Web 现状（frontend/css/core/layout/shell.css + echo-ui.css + skins/echo）：
//! - 顶栏：工程芯片（绿点 + 名称，无图标）→ 模式分段（12px 图标 + 文案，逐项宽度）→ 中文指令；
//!   右侧：编译状态（5px 点点 + 11px 文案）→ 新建/保存/历史/撤销/重做（30×30 图标钮）→ 分隔线 →
//!   AI（蓝点 + AI）→ 布局（非战斗模式）→ 导出（主按钮）。
//! - 状态栏：就绪（绿点 + 文案）→ 行/句/时长 → 当前定位 → 右侧提示 → 内核版本 → 已保存。

use crate::widgets::{self, BtnStyle, Icon};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppCommand, AppState, CompileState, Modal, Mode, SettingsPage, ToastLevel, View};
use mw_ui_core::tokens::{alpha, Tokens};

#[path = "skin_effects.rs"]
pub mod skin_effects;

pub use skin_effects::{responsive_layout, ResponsiveLayout, WorkspacePane};

pub struct ShellRects {
    pub content: Rect,
    pub rail: Rect,
    pub topbar: Rect,
    pub status: Rect,
}

pub fn draw(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi) -> ShellRects {
    let full = ui.max_rect();
    let clip = full;
    let p = ui.painter().clone();
    let scheme = if t.fg1.r() > 150 { mw_ui_core::tokens::Scheme::Dark } else { mw_ui_core::tokens::Scheme::Light };
    let macos = skin_effects::is_macos(st, t);
    let studio = skin_effects::is_studio(st, t);
    let mut rl = skin_effects::responsive_layout(full.width());
    if rl.single_column || rl.library_drawer {
        rl.active_pane = skin_effects::active_drawer_pane(ui.ctx());
    }
    ui.ctx().data_mut(|d| {
        d.insert_temp(egui::Id::new("mw-responsive-layout"), rl);
        d.insert_temp(egui::Id::new("mw-responsive-single"), rl.single_column);
    });
    let local_t = if studio { skin_effects::studio_tokens(t) } else if macos { skin_effects::macos_tokens(t) } else { t.clone() };
    let t_ref = &local_t;

    let rail_w = if rl.touch_mode { rl.rail_w.min(t_ref.rail_w.max(44.0)) } else { t_ref.rail_w };
    let rail = Rect::from_min_size(full.min, Vec2::new(rail_w, full.height()));
    let right = Rect::from_min_max(Pos2::new(rail.right(), full.top()), full.max);
    let topbar = Rect::from_min_size(right.min, Vec2::new(right.width(), t_ref.top_h));
    let status = Rect::from_min_size(Pos2::new(right.left(), right.bottom() - t_ref.status_h), Vec2::new(right.width(), t_ref.status_h));
    let content = Rect::from_min_max(Pos2::new(right.left(), topbar.bottom()), Pos2::new(right.right(), status.top()));

    let p_clip = p.with_clip_rect(clip);
    if macos {
        let bg_style = skin_effects::GlassStyle::chrome(scheme, t_ref.line1);
        skin_effects::draw_vibrancy_panel(ui, full, bg_style, scheme);
        let mut rail_style = skin_effects::GlassStyle::statusbar(scheme, t_ref.line1);
        let a = t_ref.bg_rail.a().max(180);
        rail_style.tint = Color32::from_rgba_unmultiplied(t_ref.bg_rail.r(), t_ref.bg_rail.g(), t_ref.bg_rail.b(), a);
        skin_effects::draw_vibrancy_panel(ui, rail, rail_style, scheme);
        skin_effects::draw_vibrancy_panel(ui, topbar, bg_style, scheme);
        skin_effects::draw_vibrancy_panel(ui, status, skin_effects::GlassStyle::statusbar(scheme, t_ref.line1), scheme);
        widgets::hline(ui, clip, topbar.bottom() - 0.5, topbar.left(), topbar.right(), t_ref.line1);
        widgets::hline(ui, clip, status.top() + 0.5, status.left(), status.right(), t_ref.line1);
    } else {
        p_clip.rect_filled(full, 0.0, t_ref.bg_app);
        p_clip.rect_filled(rail, 0.0, t_ref.bg_rail);
        p_clip.rect_filled(topbar, 0.0, t_ref.topbar_bg);
        widgets::hline(ui, clip, topbar.bottom() - 0.5, topbar.left(), topbar.right(), t_ref.line1);
        p_clip.rect_filled(status, 0.0, t_ref.status_bg);
        widgets::hline(ui, clip, status.top() + 0.5, status.left(), status.right(), t_ref.line1);
    }
    if t_ref.rail_border.a() > 0 {
        widgets::vline(ui, clip, rail.right() - 0.5, rail.top(), rail.bottom(), t_ref.rail_border);
    } else if !studio {
        widgets::vline(ui, clip, rail.right() - 0.5, rail.top(), rail.bottom(), t_ref.line1);
    }

    draw_rail(ui, st, t_ref, es, rail);
    draw_topbar(ui, st, t_ref, topbar, rl, macos, studio);
    draw_status(ui, st, t_ref, status);
    draw_layout_popup(ui, st, t_ref, es);

    if st.view == View::Workspace && (rl.single_column || rl.library_drawer) {
        draw_narrow_switcher(ui, st, t_ref, content, rl, macos, studio);
    }

    ShellRects { content, rail, topbar, status }
}

// ============================ 左侧图标栏 ============================

fn draw_brand_logo(ui: &Ui, ctx: &egui::Context, es: &mut crate::uistate::EchoUi, rect: Rect) {
    if let Some(tex) = es.assets.brand(ctx) {
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
    } else {
        // 回退：程序化场记板小图标
        let p = ui.painter().with_clip_rect(rect);
        p.rect_filled(rect, 5.0, Color32::WHITE);
        p.rect_stroke(rect.shrink(0.8), 5.0, Stroke::new(2.0, Color32::from_rgb(0x18, 0x1a, 0x1f)));
        p.rect_filled(Rect::from_min_max(rect.left_top(), Pos2::new(rect.right(), rect.top() + rect.height() * 0.28)), 0.0, Color32::from_rgb(0x2d, 0x31, 0x38));
        crate::widgets::draw_bold(ui, rect, rect.shrink(2.0), "M", rect.height() * 0.55, Color32::from_rgb(0x2f, 0xbf, 0xde), Align2::CENTER_CENTER);
    }
}

fn draw_rail(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, rail: Rect) {
    let macos = skin_effects::is_macos(st, t);
    let studio = skin_effects::is_studio(st, t);
    let touch = skin_effects::active_responsive(ui.ctx()).touch_mode;
    let clip = ui.clip_rect();
    let ctx = ui.ctx().clone();
    // Web #echoRail：padding 6px 0 8px，无文字纯图标。macOS / 剪辑台 v3 采用更紧凑按钮（34 / 32）。
    let logo_rect = Rect::from_center_size(Pos2::new(rail.center().x, rail.top() + 6.0 + 19.0), Vec2::splat(28.0));
    draw_brand_logo(ui, &ctx, es, logo_rect);
    {
        let hit = Rect::from_min_size(Pos2::new(rail.left() + 6.0, rail.top() + 6.0), Vec2::splat(38.0));
        let resp = ui.interact(hit, ui.id().with("rail-logo"), Sense::click());
        if resp.clicked() {
            st.go_home();
        }
        let _ = resp.on_hover_text("回声工坊：M · 工程（返回首页）");
    }

    // 7 个主按钮：普通 / 剧本 / 导入 / 素材库 / 播放预览 / 创意工坊 / 使用手册（「?」，Web #guideBtn 位于创意工坊下方）
    enum RailIco {
        Mask(&'static str),
        Svg(&'static str),
        Icon(Icon),
    }
    struct Entry {
        ico: RailIco,
        tip: &'static str,
        active: bool,
    }
    let in_ws = st.view == View::Workspace && st.has_project();
    let entries = [
        Entry { ico: RailIco::Mask("project"), tip: "普通模式 · 工作台", active: in_ws && st.mode == Mode::Normal },
        Entry { ico: RailIco::Mask("script"), tip: "剧本编辑", active: false },
        Entry { ico: RailIco::Mask("import"), tip: "导入素材", active: false },
        Entry { ico: RailIco::Mask("open"), tip: "素材库", active: false },
        Entry { ico: RailIco::Mask("display"), tip: "播放预览", active: false },
        Entry { ico: RailIco::Mask("template"), tip: "创意工坊 · 预设模板包", active: false },
        Entry { ico: RailIco::Icon(Icon::Help), tip: "使用手册 · 随时查阅（不会丢失当前进度）", active: false },
    ];
    let (btn_sz, step, start_y) = if studio {
        (if touch { 36.0 } else { 32.0 }, if touch { 40.0 } else { 38.0 }, rail.top() + 54.0)
    } else if macos {
        (if touch { 38.0 } else { 34.0 }, if touch { 42.0 } else { 40.0 }, rail.top() + 56.0)
    } else {
        (if touch { 40.0 } else { 42.0 }, if touch { 44.0 } else { 46.0 }, rail.top() + 56.0)
    };
    let x = rail.center().x - btn_sz / 2.0;
    let mut y = start_y;
    let btn_rad = if studio { t.r(2) } else if macos { 8.0 } else { 0.0 };
    for (i, e) in entries.iter().enumerate() {
        let visual_r = Rect::from_min_size(Pos2::new(x, y), Vec2::splat(btn_sz));
        let hit_r = if touch { visual_r.expand2(Vec2::new((rail.width() - btn_sz) / 2.0, (step - btn_sz).max(0.0) / 2.0)).intersect(rail) } else { visual_r };
        let r = visual_r;
        let resp = ui.interact(hit_r, ui.id().with(("rail-main", i)), Sense::click());
        let hovered = resp.hovered();
        let bg = if e.active { t.rail_active_bg } else if hovered { t.rail_hover } else { Color32::TRANSPARENT };
        let p = ui.painter().with_clip_rect(clip);
        if bg.a() > 0 {
            p.rect_filled(visual_r, btn_rad, bg);
            if studio && e.active {
                // Studio：左侧 2px 蓝色指示条（inset 2px 0 accent-2）
                p.rect_filled(Rect::from_min_size(visual_r.left_top(), Vec2::new(2.0, visual_r.height())), 0.0, t.accent2);
            }
            if !studio && !macos && e.active {
                // Echo：左侧 4px 竖条（暗色用 accent）
                let bar = if t.dark { t.accent } else { t.fg_rail_active };
                p.rect_filled(Rect::from_min_size(visual_r.left_top(), Vec2::new(4.0, visual_r.height())), 0.0, bar);
            }
        }
        let col = if studio {
            if e.active || hovered { t.fg_rail_active } else { t.fg_rail }
        } else if macos {
            if e.active { t.accent2 } else if hovered { t.fg1 } else { t.fg_rail }
        } else if e.active || hovered {
            Color32::WHITE
        } else {
            t.fg_rail
        };
        let ico_sz = if studio { 18.0 } else if macos { 19.0 } else { 21.0 };
        let ico_r = Rect::from_center_size(r.center(), Vec2::splat(ico_sz));
        match e.ico {
            RailIco::Mask(name) => {
                if let Some(tex) = es.assets.mask(&ctx, name) {
                    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    p.image(tex.id(), ico_r, uv, col);
                }
            }
            RailIco::Svg(name) => crate::svgicon::draw(&p, ico_r, name, col, 1.85),
            RailIco::Icon(icon) => widgets::draw_icon(&p, ico_r, icon, col),
        }
        if resp.clicked() {
            match i {
                0 => {
                    if st.has_project() {
                        if st.view != View::Workspace || st.mode != Mode::Normal {
                            st.switch_mode(Mode::Normal);
                        }
                    } else {
                        st.toast(ToastLevel::Info, "请先打开或新建工程");
                    }
                }
                1 => {
                    // Web: 切到专业模式源码坞（或普通模式打开剧本页）
                    if st.has_project() {
                        if st.mode == Mode::Pro {
                            es.code_mode = true;
                        } else {
                            st.switch_mode(Mode::Normal);
                            if !es.wb_tabs.contains(&"script-当前剧本".to_string()) {
                                es.wb_tabs.push("script-当前剧本".to_string());
                            }
                            es.wb_active = "script-当前剧本".to_string();
                        }
                    } else {
                        st.toast(ToastLevel::Info, "请先打开或新建工程");
                    }
                }
                2 => {
                    // 导入素材：先检查服务端在线；在线则通过 /api/dialog/pick 打开系统文件选择框选文件
                    if st.connection.connected() {
                        match st.backend.post_json_raw("/api/dialog/pick", &serde_json::json!({
                            "kind": "files", "title": "选择要导入的素材（图片 / 音频 / 视频 / 立绘）",
                            "filter": "媒体与素材 (*.png;*.jpg;*.jpeg;*.webp;*.wav;*.mp3;*.ogg;*.mp4;*.mov)|*.png;*.jpg;*.jpeg;*.webp;*.wav;*.mp3;*.ogg;*.mp4;*.mov|所有文件 (*.*)|*.*"
                        })) {
                            Ok(v) => {
                                let files: Vec<String> = v.get("paths").or_else(|| v.get("files")).and_then(|p| p.as_array())
                                    .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                                    .or_else(|| v.get("path").and_then(|x| x.as_str()).map(|s| vec![s.to_string()]))
                                    .unwrap_or_default();
                                if files.is_empty() {
                                    st.toast(ToastLevel::Info, "未选择文件，已取消导入");
                                } else {
                                    st.open_import_picker(files);
                                }
                            }
                            Err(e) => {
                                st.toast(ToastLevel::Warn, &format!("系统文件选择不可用（{}）；可直接把文件复制到工程 media 目录后在剧本引用", e.message()));
                            }
                        }
                    } else {
                        st.toast(ToastLevel::Info, "导入素材需要先连接 moworkshop-server（当前为离线演示）");
                    }
                }
                3 => {
                    if st.has_project() {
                        if st.mode != Mode::Pro {
                            st.switch_mode(Mode::Pro);
                        }
                        // Web 默认切到 scene 页签（libTab: layers/cast/scene/audio/video/style → 下标 2）
                        es.lib_tab = 2;
                    } else {
                        st.toast(ToastLevel::Info, "请先打开或新建工程");
                    }
                }
                4 => {
                    if st.has_project() {
                        if st.mode == Mode::Normal {
                            st.switch_mode(Mode::Pro);
                        }
                        st.playing = !st.playing;
                    } else {
                        st.toast(ToastLevel::Info, "请先打开或新建工程");
                    }
                }
                5 => {
                    st.modal = Some(Modal::Workshop);
                }
                _ => {
                    // 左栏「?」使用手册：暂停播放、记录来源工作区状态；手册退出后恢复原模式/选中/播放头/滚动。
                    crate::extras::open_guide_preserving(ui.ctx(), st);
                }
            }
        }
        let _ = resp.on_hover_text(e.tip);
        y += step;
    }

    // 底部 3 个按钮：问题清单 / 设置 / AI 助手（距底 padding 8px，自下而上）
    let errs = st.diagnostics.iter().filter(|d| d.severity == "error").count() as i32;
    let bottoms: [(&str, &str, i32); 3] = [
        ("echo-ai", "AI 助手", -1),
        ("setting", "设置", -1),
        ("echo-warning", "问题清单", errs),
    ];
    let mut by = rail.bottom() - 8.0 - btn_sz;
    for (i, (ico_name, tip, badge)) in bottoms.iter().enumerate() {
        let visual_r = Rect::from_min_size(Pos2::new(x, by), Vec2::splat(btn_sz));
        let r = if touch { visual_r.expand2(Vec2::new((rail.width() - btn_sz) / 2.0, 2.0)).intersect(rail) } else { visual_r };
        let resp = ui.interact(r, ui.id().with(("rail-bottom", i)), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        if resp.hovered() {
            p.rect_filled(visual_r, btn_rad, t.rail_hover);
        }
        let col = if resp.hovered() {
            if macos { t.fg1 } else { t.fg_rail_active }
        } else {
            t.fg_rail
        };
        let ico_sz = if studio { 17.0 } else if macos { 18.0 } else { 19.0 };
        let ico_r = Rect::from_center_size(r.center(), Vec2::splat(ico_sz));
        if *ico_name == "setting" {
            if let Some(tex) = es.assets.mask(&ctx, "setting") {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                p.image(tex.id(), ico_r, uv, col);
            }
        } else {
            crate::svgicon::draw(&p, ico_r, ico_name, col, 1.85);
        }
        if *badge > 0 {
            let br = Rect::from_min_size(Pos2::new(r.right() - 16.0, r.top() + 2.0), Vec2::splat(14.0));
            p.rect_filled(br, 7.0, t.danger_solid);
            widgets::draw_bold(ui, clip, br, &badge.to_string(), 9.5, Color32::WHITE, Align2::CENTER_CENTER);
        }
        if resp.clicked() {
            match i {
                0 => { st.modal = Some(Modal::AiAssistant); }
                1 => {
                    let page = st.settings_page;
                    st.modal = Some(Modal::Settings(page));
                }
                _ => { st.modal = Some(Modal::Problems); }
            }
        }
        resp.on_hover_text(*tip);
        by -= step;
    }
}

// ============================ 顶栏 ============================

/// 12px/600 的“伪粗体”文本宽度（思源黑体只有 Regular，Web 用 600 字重；这里宽度按常规 + 微加粗修正）。
fn tw_med(ui: &Ui, s: &str, size: f32) -> f32 {
    widgets::text_width(ui, s, size)
}

fn draw_topbar(ui: &mut Ui, st: &mut AppState, t: &Tokens, topbar: Rect, rl: ResponsiveLayout, macos: bool, studio: bool) {
    let clip = ui.clip_rect();
    let cy = topbar.center().y;
    let icon_only_tabs = rl.compact_topbar || (studio && topbar.width() <= 1100.0);
    let export_w = if icon_only_tabs { 38.0 } else if studio { 70.0 } else { 69.0 };
    let export_h = if studio { 28.0 } else { 30.0 };
    let mut rx = topbar.right() - rl.topbar_padding;
    let export_r = Rect::from_min_size(Pos2::new(rx - export_w, cy - export_h / 2.0), Vec2::new(export_w, export_h));
    rx = export_r.left() - rl.topbar_gap;
    {
        let resp = widgets::button(ui, "top-export", export_r, "", BtnStyle::Primary, t, true);
        let p = ui.painter().with_clip_rect(clip);
        if icon_only_tabs {
            widgets::draw_icon(&p, Rect::from_center_size(export_r.center(), Vec2::splat(15.0)), Icon::Export, t.fg_on_accent);
        } else {
            let ico = Rect::from_min_size(Pos2::new(export_r.left() + 12.0, cy - 7.0), Vec2::splat(14.0));
            widgets::draw_icon(&p, ico, Icon::Export, t.fg_on_accent);
            widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(ico.right() + 5.0, export_r.top()), Pos2::new(export_r.right() - 6.0, export_r.bottom())), "导出", 12.0, t.fg_on_accent, Align2::LEFT_CENTER);
        }
        if resp.on_hover_text("导出 Ctrl+E").clicked() {
            st.modal = Some(Modal::Export);
        }
    }

    if st.mode != Mode::Battle || st.view != View::Workspace {
        let w = if icon_only_tabs { 36.0 } else { 68.0 };
        let r = Rect::from_min_size(Pos2::new(rx - w, cy - export_h / 2.0), Vec2::new(w, export_h));
        rx = r.left() - rl.topbar_gap;
        let resp = draw_ghost_btn(ui, "top-layout", r, t, &[]);
        let p = ui.painter().with_clip_rect(clip);
        let ix = if icon_only_tabs { r.center().x - 7.0 } else { r.left() + 10.0 };
        widgets::draw_icon(&p, Rect::from_min_size(Pos2::new(ix, cy - 7.0), Vec2::splat(14.0)), Icon::Layout, t.fg1);
        if !icon_only_tabs {
            widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 29.0, r.top()), Pos2::new(r.right() - 6.0, r.bottom())), "布局", 12.0, t.fg1, Align2::LEFT_CENTER);
        }
        if resp.on_hover_text("切换当前工作区布局视图（专业：剧本对照/时间轴/完全预览；普通：剧本/媒体；AVG：卡片/源码）").clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mw-shell-layout-menu"), !d.get_temp::<bool>(egui::Id::new("mw-shell-layout-menu")).unwrap_or(false)));
        }
    }

    // Web @media (max-width: 1000px) 隐藏 #aiBtn / #mcpBtn；紧凑触控模式缩小为图标入口，极窄时隐藏
    if topbar.width() > 700.0 {
        let w = if icon_only_tabs { 36.0 } else { 43.0 };
        let r = Rect::from_min_size(Pos2::new(rx - w, cy - export_h / 2.0), Vec2::new(w, export_h));
        rx = r.left() - rl.topbar_gap;
        let resp = draw_ghost_btn(ui, "top-mcp", r, t, &[]);
        let p = ui.painter().with_clip_rect(clip);
        if icon_only_tabs {
            widgets::draw_icon(&p, Rect::from_center_size(r.center(), Vec2::splat(15.0)), Icon::Sparkle, t.accent);
        } else {
            p.circle_filled(Pos2::new(r.left() + 12.5, cy), 2.5, t.accent);
            widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 19.0, r.top()), Pos2::new(r.right() - 4.0, r.bottom())), "AI", 12.0, t.fg1, Align2::LEFT_CENTER);
        }
        if resp.on_hover_text("AI 助手与 MCP 控制台").clicked() {
            st.modal = Some(Modal::AiAssistant);
        }
    }
    if !rl.hide_topbar_secondary {
        let sep_x = rx;
        widgets::vline(ui, clip, sep_x, cy - 9.0, cy + 9.0, t.line1);
        rx = sep_x - rl.topbar_gap * 1.5;
    }

    let icon_w = if rl.touch_mode { 32.0 } else if studio { 28.0 } else { 30.0 };
    let icon_h = if studio { 28.0 } else { 30.0 };
    let icon_gap = if rl.touch_mode { 3.0 } else if studio { 3.0 } else { 4.0 };
    let actions: [(Icon, &'static str, &'static str, bool); 5] = [
        (Icon::Redo, "redo", "重做 Ctrl+Shift+Z", st.history.can_redo()),
        (Icon::Undo, "undo", "撤销 Ctrl+Z", st.history.can_undo()),
        (Icon::Clock, "history", "历史记录", st.has_project()),
        (Icon::Save, "save", "保存 Ctrl+S", st.has_project()),
        (Icon::Plus, "new", "开始新工程或练习", true),
    ];
    for (icon, id, tip, enabled) in actions.iter() {
        if *id == "history" && (rl.hide_topbar_secondary || topbar.width() < 720.0) { continue; }
        if topbar.width() < 640.0 && (*id == "redo" || *id == "undo") { continue; }
        let r = Rect::from_min_size(Pos2::new(rx - icon_w, cy - icon_h / 2.0), Vec2::new(icon_w, icon_h));
        let hit_r = if rl.touch_mode { Rect::from_min_size(r.min - Vec2::new(0.0, 2.0), r.size() + Vec2::new(0.0, 4.0)) } else { r };
        rx = r.left() - icon_gap;
        let resp = draw_icon_btn(ui, ("top-act", *id), hit_r, t, *enabled);
        if rl.touch_mode {
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(r.shrink(1.0), if studio { 2.0 } else { 6.0 }, t.bg_sunken);
            if resp.hovered() { p.rect_filled(r.shrink(1.0), if studio { 2.0 } else { 6.0 }, t.hover); }
        }
        let p = ui.painter().with_clip_rect(clip);
        let c = if *enabled { t.fg2 } else { t.fg_disabled };
        widgets::draw_icon(&p, Rect::from_center_size(r.center(), Vec2::splat(16.0)), *icon, c);
        let resp = resp.on_hover_text(*tip);
        if resp.clicked() {
            match *id {
                "redo" => st.redo(),
                "undo" => st.undo(),
                "history" => st.modal = Some(Modal::History),
                "save" => st.save_project(),
                "new" => st.modal = Some(Modal::Confirm(mw_ui_core::state::ConfirmKind::DiscardChanges)),
                _ => {}
            }
        }
    }
    let actions_left = rx + icon_gap;

    let mut compile_left_bound = actions_left - 12.0;
    if !rl.status_compact && topbar.width() > 1280.0 || (topbar.width() > 1280.0 && st.compile_state == CompileState::Failed) {
        let label = compile_label(st);
        let tw = widgets::text_width(ui, &label, 11.0);
        let total = 5.0 + 6.0 + tw;
        let left = actions_left - 12.0 - total;
        compile_left_bound = left;
        let (dot, text_color) = match st.compile_state {
            CompileState::Ready => (t.ok, t.fg3),
            CompileState::Compiling => (t.accent, t.fg3),
            CompileState::Failed => (t.danger, t.danger_ink),
            CompileState::Idle => (t.fg_disabled, t.fg3),
        };
        let p = ui.painter().with_clip_rect(clip);
        p.circle_filled(Pos2::new(left + 2.5, cy), 2.5, dot);
        widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(left + 11.0, cy - 8.0), Pos2::new(left + total + 2.0, cy + 8.0)), &label, 11.0, text_color, Align2::LEFT_CENTER);
        if matches!(st.compile_state, CompileState::Failed) {
            let r = Rect::from_min_size(Pos2::new(left, cy - 8.0), Vec2::new(total, 16.0));
            if ui.interact(r, ui.id().with("compile-state"), Sense::click()).clicked() {
                st.modal = Some(Modal::Problems);
            }
        }
    }

    let mut cx = topbar.left() + rl.topbar_padding;
    {
        let name = st.project_name.clone().unwrap_or_else(|| "未打开工程".to_string());
        let tw = tw_med(ui, &name, 12.0);
        let max_chip = if rl.hide_topbar_secondary { 88.0 } else if topbar.width() < 1180.0 { 132.0 } else { 220.0 };
        let w = if rl.show_project_name { (tw + 34.0).clamp(56.0, max_chip) } else { 32.0 };
        let r = Rect::from_min_size(Pos2::new(cx, cy - 13.0), Vec2::new(w, 26.0));
        cx = r.right() + rl.topbar_gap * 1.6;
        let resp = ui.interact(r, ui.id().with("project-chip"), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        let rad = t.r(1);
        if macos || studio {
            // macOS / 剪辑台 v3：透明底无描边，hover 浅灰
            if resp.hovered() {
                p.rect_filled(r, rad, t.hover);
            }
        } else {
            p.rect_filled(r, rad, t.bg_raised);
            p.rect_stroke(r.shrink(0.5), rad, Stroke::new(1.0, if resp.hovered() { t.btn_edge_hover } else { t.line1 }));
        }
        let dot_col = if st.has_project() { t.ok } else { t.fg_disabled };
        p.circle_filled(Pos2::new(r.left() + if rl.show_project_name { 13.0 } else { r.width() / 2.0 }, cy), 3.0, dot_col);
        if rl.show_project_name {
            let name_fg = if macos || studio { t.fg1 } else { t.fg2 };
            if macos || studio {
                widgets::draw_bold_fit(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 24.0, r.top()), Pos2::new(r.right() - 9.0, r.bottom())), &name, if macos { 13.0 } else { 12.0 }, name_fg, Align2::LEFT_CENTER);
            } else {
                widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 24.0, r.top()), Pos2::new(r.right() - 9.0, r.bottom())), &name, 12.0, name_fg, Align2::LEFT_CENTER);
            }
        }
        if resp.on_hover_text(format!("工程：{name}（点击回首页）")).clicked() {
            st.go_home();
        }
    }

    if st.episodes.len() > 1 && !icon_only_tabs {
        let cur_ep = st.episode.clone().unwrap_or_else(|| "当前剧本".into());
        let label = format!("{} ▾", cur_ep);
        let w = (widgets::text_width(ui, &label, 12.0) + 26.0).min(160.0);
        let r = Rect::from_min_size(Pos2::new(cx - 4.0, cy - 14.0), Vec2::new(w, 28.0));
        cx = r.right() + 10.0;
        let resp = draw_ghost_btn(ui, "sw-episodes", r, t, &[]);
        let p = ui.painter().with_clip_rect(clip);
        crate::svgicon::draw(&p, Rect::from_min_size(Pos2::new(r.left() + 7.0, cy - 6.5), Vec2::splat(13.0)), "book-open-text", t.fg2, 1.85);
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 24.0, r.top()), Pos2::new(r.right() - 4.0, r.bottom())), &label, 12.0, t.fg1, Align2::LEFT_CENTER);
        if resp.on_hover_text("切换剧集 / 剧本").clicked() {
            let cur_idx = st.episodes.iter().position(|e| e == &cur_ep).unwrap_or(0);
            let next = st.episodes[(cur_idx + 1) % st.episodes.len()].clone();
            st.switch_episode(&next);
        }
    }

    let tabs: [(&str, &str); 5] = [("普通", "mode_normal"), ("专业", "mode_pro"), ("AVG", "mode_avg"), ("演出台", "mode_stage"), ("战斗剧本", "mode_battle")];
    let tab_icons: [Icon; 5] = [Icon::Book, Icon::Film, Icon::Layers, Icon::Keyframe, Icon::Crosshair];
    let mut ws = [0.0f32; 5];
    let pad_x = if icon_only_tabs { 6.0 } else if topbar.width() <= 1140.0 { 8.0 } else { 13.0 };
    let studio_tabs = studio && !icon_only_tabs;
    let mut total = if studio_tabs { 0.0 } else if macos { 4.0 + 4.0 } else { 6.0 + 2.0 * 4.0 };
    for (i, (label, _)) in tabs.iter().enumerate() {
        ws[i] = if icon_only_tabs { pad_x * 2.0 + 14.0 } else { pad_x * 2.0 + 12.0 + 6.0 + widgets::text_width(ui, label, 12.0) };
        total += ws[i] + 2.0;
    }
    {
        let seg = if studio_tabs {
            Rect::from_min_size(Pos2::new(cx, topbar.top()), Vec2::new(total, topbar.height()))
        } else if macos {
            Rect::from_min_size(Pos2::new(cx, cy - 14.0), Vec2::new(total, 28.0))
        } else {
            Rect::from_min_size(Pos2::new(cx, cy - 16.0), Vec2::new(total, 32.0))
        };
        let p = ui.painter().with_clip_rect(clip);
        if macos {
            // v3 NSSegmentedControl：圆角矩形滑槽 + 白色滑块（不是药丸）
            p.rect_filled(seg, 7.0, t.seg_bg);
            p.rect_stroke(seg.shrink(0.5), 7.0, Stroke::new(1.0, alpha(t.line1, 60.0)));
        } else if !studio_tabs {
            let seg_r = if studio { 3.0 } else { t.r(1) };
            p.rect_filled(seg, seg_r, t.bg_sunken);
            if studio {
                p.rect_stroke(seg.shrink(0.5), seg_r, Stroke::new(1.0, t.line1));
            }
        }
        let mut x = if macos { cx + 2.0 } else if studio_tabs { cx } else { cx + 3.0 };
        for (i, (label, _)) in tabs.iter().enumerate() {
            let (bh, by) = if studio_tabs {
                (topbar.height(), topbar.top())
            } else if macos {
                (24.0, cy - 12.0)
            } else {
                (26.0, cy - 13.0)
            };
            let r = Rect::from_min_size(Pos2::new(x, by), Vec2::new(ws[i], bh));
            x += ws[i] + if studio_tabs { 2.0 } else if macos { 1.0 } else { 2.0 };
            let active = st.view == View::Workspace && st.mode == Mode::ALL[i];
            let resp = ui.interact(r, ui.id().with(("mode-tab", i)), Sense::click());
            let p = ui.painter().with_clip_rect(clip);
            if studio_tabs {
                // Adobe 工作区标签：透明底 + 激活底部 2px 蓝线
                if active {
                    p.rect_filled(Rect::from_min_size(Pos2::new(r.left(), r.bottom() - 2.0), Vec2::new(r.width(), 2.0)), 0.0, t.accent);
                } else if resp.hovered() {
                    p.rect_filled(r, 0.0, t.hover);
                }
            } else if macos {
                if active {
                    let thumb = r.shrink2(Vec2::new(0.0, 0.0));
                    p.rect_filled(thumb, 5.0, t.seg_thumb);
                    p.rect_stroke(thumb.shrink(0.5), 5.0, Stroke::new(0.5, alpha(Color32::BLACK, 14.0)));
                } else if resp.hovered() {
                    p.rect_filled(r, 5.0, t.hover);
                }
            } else if active {
                p.rect_filled(r, if studio { t.r(1) } else { 0.0 }, if studio { t.seg_thumb } else { t.solid });
            } else if resp.hovered() {
                p.rect_filled(r, if studio { t.r(1) } else { 0.0 }, t.hover);
            }
            let fg = if macos {
                if active { t.seg_active_fg } else { t.fg2 }
            } else if studio_tabs {
                if active { t.fg1 } else { t.fg2 }
            } else if active {
                if studio { t.fg1 } else { t.fg_on_accent }
            } else {
                t.fg2
            };
            let icon_c = if macos && active {
                t.accent2
            } else if studio_tabs {
                if active { t.accent_ink } else { t.fg3 }
            } else if active && !studio {
                t.fg_on_accent
            } else {
                fg
            };
            if icon_only_tabs {
                widgets::draw_icon(&p, Rect::from_center_size(r.center(), Vec2::splat(14.0)), tab_icons[i], icon_c);
            } else {
                let tx = r.left() + pad_x;
                widgets::draw_icon(&p, Rect::from_min_size(Pos2::new(tx, cy - 6.0), Vec2::splat(12.0)), tab_icons[i], icon_c);
                let text_x = tx + 18.0;
                if active {
                    widgets::draw_bold(ui, clip, Rect::from_min_max(Pos2::new(text_x, r.top()), Pos2::new(r.right(), r.bottom())), label, 12.0, fg, Align2::LEFT_CENTER);
                } else {
                    widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(text_x, r.top()), Pos2::new(r.right(), r.bottom())), label, 12.0, fg, Align2::LEFT_CENTER);
                }
            }
            if resp.on_hover_text(Mode::ALL[i].tip()).clicked() {
                if st.has_project() { st.switch_mode(Mode::ALL[i]); } else { st.toast(ToastLevel::Info, "请先打开或新建工程"); }
            }
        }
        cx = seg.right() + rl.topbar_gap * 1.6;
    }

    if !rl.compact_topbar {
        let label = if st.language_zh { "中文指令" } else { "English" };
        let h = if studio { 24.0 } else { 28.0 };
        let w = widgets::text_width(ui, label, if studio { 11.0 } else { 12.0 }) + 20.0;
        let r = Rect::from_min_size(Pos2::new(cx, cy - h / 2.0), Vec2::new(w.max(if studio { 62.0 } else { 70.0 }), h));
        cx = r.right() + 8.0;
        let resp = ui.interact(r, ui.id().with("cmd-lang"), Sense::click());
        {
            let p = ui.painter().with_clip_rect(clip);
            let rad = t.r(1);
            if studio {
                p.rect_filled(r, rad, if resp.hovered() { t.btn_hover } else { t.btn });
            } else if macos {
                // 推式白按钮
                p.rect_filled(r, rad, if resp.is_pointer_button_down_on() { t.btn_press } else if resp.hovered() { t.btn_hover } else { t.btn });
                p.rect_stroke(r.shrink(0.5), rad, Stroke::new(1.0, t.btn_edge));
            } else {
                p.rect_stroke(r.shrink(0.5), rad, Stroke::new(1.0, if resp.hovered() { t.fg3 } else { t.line2 }));
                if resp.hovered() { p.rect_filled(r, rad, t.hover); }
            }
        }
        widgets::draw_text(ui, clip, r, label, if studio { 11.0 } else { 12.0 }, if macos || studio { t.fg2 } else { t.fg1 }, Align2::CENTER_CENTER);
        if resp.on_hover_text("中文指令写法开关（中文显示 / 英文标签）").clicked() {
            st.language_zh = !st.language_zh;
            mw_ui_core::showzh::set_enabled(st.language_zh);
            st.outbox.push(AppCommand::SaveConfig);
            st.toast(ToastLevel::Info, if st.language_zh { "中文指令：开" } else { "English 指令：开（显示原始指令）" });
        }
    }
    if compile_left_bound - 8.0 > cx + 8.0 {
        let resp = ui.interact(Rect::from_min_max(Pos2::new(cx + 8.0, topbar.top()), Pos2::new(compile_left_bound - 8.0, topbar.bottom())), ui.id().with("topbar-drag"), Sense::click_and_drag());
        if resp.drag_started() { ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag); }
        if resp.double_clicked() { st.outbox.push(AppCommand::ToggleMaximize); }
    }
}

/// 窄屏（<=1120px 抽屉 / <=900px 单栏）切换浮层：用 egui::Area Foreground 层绘制，避免被 lib.rs 的工作区底色覆盖。
fn draw_narrow_switcher(ui: &mut Ui, st: &AppState, t: &Tokens, content: Rect, rl: ResponsiveLayout, macos: bool, studio: bool) {
    let bar_h = if rl.touch_mode { 38.0 } else { 32.0 };
    let bar_w = 216.0_f32.min(content.width() - 16.0).max(120.0);
    let pos = Pos2::new(content.left() + (content.width() - bar_w) / 2.0, content.top() + 6.0);
    let scheme = if t.fg1.r() > 150 { mw_ui_core::tokens::Scheme::Dark } else { mw_ui_core::tokens::Scheme::Light };
    egui::Area::new(egui::Id::new("mw-narrow-pane-switcher"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ui.ctx(), |aui| {
            let r = Rect::from_min_size(aui.cursor().min, Vec2::new(bar_w, bar_h));
            aui.allocate_rect(r, Sense::hover());
            if macos {
                let mut style = skin_effects::GlassStyle::modal(scheme, t.line2);
                style.radius = bar_h / 2.0;
                skin_effects::draw_vibrancy_panel(aui, r, style, scheme);
            } else {
                let rad = if studio { t.r(2) } else if macos { t.r(3) } else { 8.0 };
                aui.painter().rect_filled(r, rad, t.bg_raised);
                aui.painter().rect_stroke(r.shrink(0.5), rad, Stroke::new(1.0, t.line2));
            }
            let mut active = skin_effects::active_drawer_pane(aui.ctx());
            if rl.single_column && active == WorkspacePane::Library { active = WorkspacePane::Stage; }
            let pane = skin_effects::draw_drawer_switcher(aui, r.shrink(3.0), active, bar_h - 6.0);
            let cur = pane.next();
            let hint = if pane == WorkspacePane::Library && !rl.library_drawer {
                format!("单栏视图 · 当前{}", pane.label())
            } else {
                format!("窄屏{} · 切换：{}", if rl.single_column { "单栏" } else { "抽屉" }, cur.label())
            };
            aui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mw-narrow-hint"), hint));
            let _ = st;
        });
}

fn draw_layout_popup(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi) {
    let open_id = egui::Id::new("mw-shell-layout-menu");
    let mut open: bool = ui.ctx().data(|d| d.get_temp(open_id)).unwrap_or(false);
    if !open || st.view != View::Workspace {
        return;
    }
    let pos = Pos2::new(ui.max_rect().right() - 220.0, top_offset(t));
    egui::Area::new(egui::Id::new("mw-shell-layout-popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ui.ctx(), |aui| {
            let bg = aui.painter().clone();
            egui::Frame::none().fill(t.bg_raised).stroke(Stroke::new(1.0, t.line1)).inner_margin(egui::Margin::same(6.0)).show(aui, |ui| {
                ui.set_width(196.0);
                ui.label(egui::RichText::new(format!("布局视图 · {}", st.mode.label())).strong().size(12.0).color(t.fg1));
                match st.mode {
                    Mode::Pro => {
                        if ui.button("剧本对照（素材库 + 剧本 + 监看 + 时间轴）").clicked() {
                            st.focus_preview = false;
                            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mw-pro-force-focus"), 0u8));
                            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mw-pro-quick-preset"), 0u8));
                            open = false;
                        }
                        if ui.button("时间轴模式（监看 + 全宽时间轴）").clicked() {
                            st.focus_preview = false;
                            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mw-pro-force-focus"), 2u8));
                            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mw-pro-quick-preset"), 2u8));
                            open = false;
                        }
                        if ui.button("完全预览（铺满画面 · Esc 退出）").clicked() {
                            st.focus_preview = true;
                            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mw-pro-force-focus"), 3u8));
                            open = false;
                        }
                        if ui.button(if es.inspector_open { "收起检查器侧栏" } else { "展开检查器侧栏" }).clicked() {
                            es.inspector_open = !es.inspector_open;
                        }
                    }
                    Mode::Normal => {
                        if ui.button("打开当前剧本页签").clicked() {
                            if !es.wb_tabs.contains(&"script-当前剧本".to_string()) {
                                es.wb_tabs.push("script-当前剧本".to_string());
                            }
                            es.wb_active = "script-当前剧本".to_string();
                            open = false;
                        }
                        if ui.button("回到媒体素材卡片（位置）").clicked() {
                            es.wb_active = "media-Pos".to_string();
                            open = false;
                        }
                    }
                    Mode::Avg => {
                        if ui.button("卡片视图").clicked() { es.avg_viewseg = 0; open = false; }
                        if ui.button("源码视图").clicked() { es.avg_viewseg = 1; open = false; }
                    }
                    Mode::Composer => {
                        for (i, label) in ["演出台首页", "编辑容器", "模板总览", "演出编辑"].iter().enumerate() {
                            if ui.button(*label).clicked() { es.composer_tab = i; open = false; }
                        }
                    }
                    Mode::Battle => {
                        ui.label("战斗剧本默认进入工程数据库；新建战斗剧本后进入布阵编辑。");
                    }
                }
                ui.separator();
                if ui.button("关闭菜单").clicked() {
                    open = false;
                }
            });
            let _ = bg;
        });
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        open = false;
    }
    ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
}

fn top_offset(t: &Tokens) -> f32 {
    t.top_h + 6.0
}

fn compile_label(st: &AppState) -> String {
    match st.compile_state {
        CompileState::Compiling => "编译中…".to_string(),
        CompileState::Failed => "编译失败".to_string(),
        CompileState::Idle => "编译待机".to_string(),
        CompileState::Ready => {
            let ms = if st.last_compile_ms > 0.0 { st.last_compile_ms.round() as i64 } else { 0 };
            if ms > 0 { format!("编译 {}ms", ms) } else { "编译就绪".to_string() }
        }
    }
}

/// ghost 描边按钮底：echo 用描边；macOS / 剪辑台 v3 顶栏按钮为透明无框（hover 浅灰）。
fn draw_ghost_btn(ui: &mut Ui, id: impl std::hash::Hash, r: Rect, t: &Tokens, icons: &[(&str, f32)]) -> egui::Response {
    let clip = ui.clip_rect();
    let resp = ui.interact(r, ui.id().with(id), Sense::click());
    let p = ui.painter().with_clip_rect(clip);
    let rad = if t.r(2) >= 6.0 && t.skin.is_macos() { t.r(2) } else { t.r(1) };
    if !t.skin.is_echo() {
        if resp.is_pointer_button_down_on() {
            p.rect_filled(r, rad, t.press);
        } else if resp.hovered() {
            p.rect_filled(r, rad, t.hover);
        }
        if let Some((name, sz)) = icons.first() {
            crate::svgicon::draw(&p, Rect::from_min_size(Pos2::new(r.left() + 8.0, r.center().y - sz / 2.0), Vec2::splat(*sz)), name, t.fg1, 1.65);
        }
        return resp;
    }
    let (bg, edge) = if resp.is_pointer_button_down_on() {
        (t.press, t.fg2)
    } else if resp.hovered() {
        (t.hover, t.fg2)
    } else {
        (Color32::TRANSPARENT, t.line1)
    };
    if bg.a() > 0 {
        p.rect_filled(r, rad, bg);
    }
    p.rect_stroke(r.shrink(0.5), rad, Stroke::new(1.0, edge));
    if let Some((name, sz)) = icons.first() {
        crate::svgicon::draw(&p, Rect::from_min_size(Pos2::new(r.left() + 8.0, r.center().y - sz / 2.0), Vec2::splat(*sz)), name, t.fg1, 1.65);
    }
    resp
}

fn draw_icon_btn(ui: &mut Ui, id: impl std::hash::Hash, r: Rect, t: &Tokens, enabled: bool) -> egui::Response {
    let clip = ui.clip_rect();
    let resp = ui.interact(r, ui.id().with(id), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter().with_clip_rect(clip);
    let rad = if t.skin.is_macos() { t.r(2) } else { t.r(1) };
    if !t.skin.is_echo() {
        // macOS / 剪辑台：透明无框图标钮，禁用不画底
        if enabled {
            if resp.is_pointer_button_down_on() {
                p.rect_filled(r, rad, t.press);
            } else if resp.hovered() {
                p.rect_filled(r, rad, t.hover);
            }
        }
        return resp;
    }
    let (bg, edge) = if !enabled {
        (t.bg_sunken, t.bg_sunken)
    } else if resp.is_pointer_button_down_on() {
        (t.press, t.fg2)
    } else if resp.hovered() {
        (t.hover, t.fg2)
    } else {
        (Color32::TRANSPARENT, t.line1)
    };
    if bg.a() > 0 {
        p.rect_filled(r, rad, bg);
    }
    p.rect_stroke(r.shrink(0.5), rad, Stroke::new(1.0, edge));
    resp
}

// ============================ 状态栏 ============================

fn status_hint(st: &AppState) -> &'static str {
    match (st.view, st.mode) {
        (View::Workspace, Mode::Pro) => "Space 播放 · Ctrl+Shift+P 搜索 · Ctrl+K 截切 · V/C 工具 · ? 快捷键",
        (View::Workspace, Mode::Avg) => "Space 播放 · Ctrl+F 搜索 · Ctrl+Enter 调试 · ? 快捷键",
        (View::Workspace, Mode::Composer) => "Space 播放 · [ ] 换锚点 · R 重播 · ? 快捷键",
        (View::Workspace, Mode::Battle) => "工程数据库 · Ctrl+S 随工程保存 · 新建时复制卡片",
        (View::Workspace, Mode::Normal) => "Space 播放 · Ctrl+Shift+P 搜索 · Ctrl+K 截切 · ? 快捷键",
        _ => "Ctrl+Shift+P 命令 · ? 快捷键",
    }
}

/// 当前定位文本：章节 · 第 N 行 · 原文（与 Web swOrigin 一致的口径）。
fn origin_label(st: &AppState) -> String {
    if st.view != View::Workspace {
        return String::new();
    }
    match st.mode {
        Mode::Battle => "开场 · 未选中".to_string(),
        Mode::Composer => "独立草稿 · 尚未写入此行".to_string(),
        _ => {
            let lines: Vec<&str> = st.rgl.lines().collect();
            if lines.is_empty() {
                return "尚未写入此行".to_string();
            }
            let seg_line = st.segments.get(st.selection_line).map(|s| s.line).unwrap_or(1);
            let idx = seg_line.saturating_sub(1).min(lines.len().saturating_sub(1));
            // 最近一个 #s 章节
            let mut chapter = String::new();
            for l in lines.iter().take(idx + 1).rev() {
                let t = l.trim();
                if let Some(rest) = t.strip_prefix("#s ") {
                    chapter = rest.trim().to_string();
                    break;
                }
            }
            let raw = lines[idx].trim();
            let body = if raw.len() > 40 {
                let mut s: String = raw.chars().take(40).collect();
                s.push('…');
                s
            } else {
                raw.to_string()
            };
            if chapter.is_empty() {
                format!("第 {} 行 · {}", idx + 1, body)
            } else {
                format!("{} · 第 {} 行 · {}", chapter, idx + 1, body)
            }
        }
    }
}

fn draw_status(ui: &mut Ui, st: &mut AppState, t: &Tokens, status: Rect) {
    let clip = ui.clip_rect();
    let cy = status.center().y;
    let fs = 11.0;

    // 左：就绪（绿点 5 + 5 + 文案 11 #606060）
    let mut x = status.left() + 12.0;
    {
        let p = ui.painter().with_clip_rect(clip);
        p.circle_filled(Pos2::new(x + 2.5, cy), 2.5, t.ok);
        x += 10.0;
        let label = "就绪";
        let tw = widgets::text_width(ui, label, fs);
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, cy - 8.0), Vec2::new(tw + 2.0, 16.0)), label, fs, t.fg3, Align2::LEFT_CENTER);
        x += tw + 10.0;
    }
    // 行 · 句 · 时长
    if st.has_project() {
        let dur = duration_label(st);
        let text = format!("{} 行 · {} 句 · {}", st.rgl.lines().count(), st.segments.len(), dur);
        let tw = widgets::text_width(ui, &text, fs);
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, cy - 8.0), Vec2::new(tw + 2.0, 16.0)), &text, fs, t.fg3, Align2::LEFT_CENTER);
        x += tw + 10.0;
    }
    // 当前定位（accent_ink 11/500，padding 1 4）
    {
        let label = origin_label(st);
        if !label.is_empty() {
            let max_w = match st.mode {
                Mode::Avg => 264.0,
                Mode::Pro => 451.0,
                Mode::Composer => 200.0,
                _ => 300.0,
            };
            let r = Rect::from_min_size(Pos2::new(x, cy - 9.5), Vec2::new(max_w, 19.0));
            let rr = widgets::draw_text_fit(ui, clip, r.shrink2(Vec2::new(4.0, 0.0)), &label, fs, t.accent_ink, Align2::LEFT_CENTER);
            x = rr.right() + 4.0;
            let _ = x;
        }
    }

    // 右：已保存 → 内核版本 → 提示
    let mut rx = status.right() - 12.0;
    let save_txt = if st.dirty { "未保存" } else { "已保存" };
    {
        let tw = widgets::text_width(ui, save_txt, fs);
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(rx - tw, cy - 8.0), Vec2::new(tw + 2.0, 16.0)), save_txt, fs, t.fg3, Align2::LEFT_CENTER);
        rx -= tw + 10.0;
    }
    {
        let ms = if st.last_compile_ms > 0.0 { st.last_compile_ms.round() as i64 } else { 0 };
        let label = format!("Rust 内核 {} · {}ms", crate::changelog_data::LATEST_VERSION, ms);
        let tw = widgets::text_width(ui, &label, fs);
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(rx - tw, cy - 8.0), Vec2::new(tw + 2.0, 16.0)), &label, fs, t.fg3, Align2::LEFT_CENTER);
        rx -= tw + 10.0;
    }
    {
        let hint = status_hint(st);
        let tw = widgets::text_width(ui, hint, fs);
        if rx - tw > x + 10.0 {
            widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(rx - tw, cy - 8.0), Vec2::new(tw + 2.0, 16.0)), hint, fs, t.fg3, Align2::LEFT_CENTER);
        }
    }
    let _ = SettingsPage::Theme;
}

fn duration_label(st: &AppState) -> String {
    let secs = st.summary.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0);
    let mm = (secs / 60.0).floor() as i64;
    let ss = secs - (mm as f64) * 60.0;
    format!("{:02}:{:05.2}", mm, ss)
}
