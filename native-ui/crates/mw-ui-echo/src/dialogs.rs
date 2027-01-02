//! 全局弹窗（eggui::Area 覆盖层）：设置七分页 / 导出 / 问题清单 / 历史 / 快捷键总表 / 命令面板 / 打开工程 / 确认守护。
//! 层级按令牌：scrim=Modal(200)，窗口=Dialog(1000)，命令面板=Cmdk(450)。

use crate::changelog_data;
use crate::commands::{self, CmdAction};
use crate::uistate::EchoUi;
use crate::widgets::{self, BtnStyle, Icon};
use egui::{Align2, Color32, Id, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{
    AppCommand, AppState, ConfirmKind, ExportFormat, ExportPreset, Modal, SettingsPage, ToastLevel,
};
use mw_ui_core::tokens::{Skin, Tokens};
use mw_ui_core::{FrontendId, SchemePref};

#[path = "export_ext.rs"]
mod export_ext;
#[path = "settings_voice.rs"]
pub mod settings_voice;

/// 统一的模态窗口外壳：标题栏 + 关闭按钮，返回是否请求关闭。
/// v3：macOS 使用实底 Sheet（白/深灰实色 + r-5 圆角），studio 使用 Adobe 灰阶浮层，echo 保持平直桌面边框。
fn modal_window(
    ctx: &egui::Context,
    t: &Tokens,
    id: &str,
    title: &str,
    w: f32,
    h: f32,
    add: impl FnOnce(&mut Ui, Rect) -> bool,
) -> bool {
    let screen = ctx.screen_rect();
    let w = w.min(screen.width() - 24.0).max(220.0);
    let h = h.min(screen.height() - 24.0).max(160.0);
    let pos = Pos2::new(screen.center().x - w / 2.0, screen.center().y - h / 2.0);
    let mut close = false;
    egui::Area::new(Id::new((id, "win")))
        .order(mw_ui_core::layer::Layer::Dialog.order())
        .fixed_pos(pos)
        .interactable(true)
        .show(ctx, |ui| {
            let o = ui.max_rect().min;
            let win = Rect::from_min_size(o, Vec2::new(w, h));
            ui.allocate_rect(win, Sense::hover());
            let p = ui.painter().clone();
            let radius = t.r(4);
            let round = egui::Rounding::same(radius);
            // v3：macOS 为 Sheet 实底；studio 灰阶浮层；echo 平直桌面边框
            let fill = if t.skin.is_macos() || t.skin.is_studio() { t.bg_raised } else { t.bg_raised };
            p.rect_filled(win, round, fill);
            p.rect_stroke(win.shrink(0.5), round, Stroke::new(1.0, if t.skin.is_echo() { t.line2 } else { t.line1 }));
            let bar_h = 38.0;
            let title_bar = Rect::from_min_size(o, Vec2::new(w, bar_h));
            let bar_bg = if t.skin.is_macos() || t.skin.is_studio() { t.bg_raised } else { t.bg_sunken };
            p.rect_filled(title_bar, round, bar_bg);
            p.rect_filled(Rect::from_min_size(Pos2::new(o.x, o.y + 20.0), Vec2::new(w, bar_h - 20.0)), 0.0, bar_bg);
            p.line_segment([Pos2::new(o.x, o.y + bar_h - 0.5), Pos2::new(o.x + w, o.y + bar_h - 0.5)], Stroke::new(1.0, t.line1));
            if t.skin.is_echo() {
                widgets::draw_bold(ui, win, Rect::from_min_size(o + Vec2::new(16.0, 0.0), Vec2::new(w - 60.0, bar_h)), title, 14.0, t.fg1, Align2::LEFT_CENTER);
            } else if t.skin.is_macos() {
                widgets::draw_bold(ui, win, Rect::from_min_size(o + Vec2::new(18.0, 0.0), Vec2::new(w - 64.0, bar_h)), title, 15.0, t.fg1, Align2::LEFT_CENTER);
            } else {
                widgets::draw_bold(ui, win, Rect::from_min_size(o + Vec2::new(18.0, 0.0), Vec2::new(w - 64.0, bar_h)), title, 15.0, t.fg1, Align2::LEFT_CENTER);
            }
            let cb = Rect::from_min_size(o + Vec2::new(w - 34.0, (bar_h - 24.0) * 0.5), Vec2::splat(24.0));
            let resp = ui.interact(cb, Id::new((id, "close")), Sense::click());
            if resp.hovered() {
                p.rect_filled(cb, egui::Rounding::same(t.r(2)), t.hover);
            }
            widgets::draw_icon(&p.with_clip_rect(cb), Rect::from_center_size(cb.center(), Vec2::splat(12.0)), Icon::Close, if resp.hovered() { t.fg1 } else { t.fg2 });
            if resp.on_hover_text("关闭 Esc").clicked() {
                close = true;
            }
            let content = Rect::from_min_max(Pos2::new(o.x + 1.0, o.y + bar_h), Pos2::new(o.x + w - 1.0, o.y + h - 1.0));
            if add(ui, content) {
                close = true;
            }
        });
    close
}

pub fn draw_modal(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, t: &Tokens) {
    if !matches!(st.modal, Some(Modal::Settings(_))) {
        ctx.data_mut(|d| d.insert_temp(Id::new("mw-settings-was-open"), false));
    }
    let Some(modal) = st.modal.clone() else { return };
    let screen = ctx.screen_rect();
    // 遮罩（拦截底层点击）
    egui::Area::new(Id::new("mw-modal-scrim"))
        .order(mw_ui_core::layer::Layer::Modal.order())
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            let o = ui.max_rect().min;
            let full = Rect::from_min_size(o, screen.size());
            ui.allocate_rect(full, Sense::hover());
            ui.painter().rect_filled(full, 0.0, t.scrim);
            let _ = ui.interact(full, Id::new("mw-scrim-hit"), Sense::click());
        });

    let close = match modal {
        Modal::Settings(page) => settings_modal(ctx, st, es, t, page),
        Modal::Export => export_modal(ctx, st, es, t),
        Modal::Problems => problems_modal(ctx, st, t),
        Modal::History => history_modal(ctx, st, t),
        Modal::Shortcuts => shortcuts_modal(ctx, t),
        Modal::CommandPalette => {
            command_palette(ctx, st, es, t);
            false
        }
        Modal::OpenProject => open_project_modal(ctx, st, es, t),
        Modal::Confirm(kind) => confirm_modal(ctx, st, t, &kind),
        Modal::Backups => { crate::extras::draw_backups(ctx, st, t); false }
        Modal::AiAssistant => { crate::extras::draw_ai(ctx, st, t); false }
        Modal::Workshop => { crate::extras::draw_workshop(ctx, st, t); false }
    };
    if close {
        st.modal = None;
    }
}

// ============================ 设置（固定外框 + 八页含语音接口）============================

fn settings_page_id(p: SettingsPage) -> &'static str {
    match p {
        SettingsPage::Theme => "theme",
        SettingsPage::Editor => "editor",
        SettingsPage::Playback => "playback",
        SettingsPage::Export => "export",
        SettingsPage::Guide => "guide",
        SettingsPage::Shortcuts => "shortcuts",
        SettingsPage::About => "about",
    }
}

fn settings_modal(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, t: &Tokens, page: SettingsPage) -> bool {
    let screen = ctx.screen_rect();
    // Web v3：`.modal.settings-modal { width: min(920px, 94vw); height: min(84vh, 680px) }`
    // 固定外框尺寸，切换分页不跳动；右侧内容区内部滚动。
    let w = (screen.width() * 0.94).min(920.0).max(420.0);
    let h = (screen.height() * 0.84).min(680.0).max(420.0);
    let open_flag = Id::new("mw-settings-was-open");
    let was_open = ctx.data(|d| d.get_temp::<bool>(open_flag)).unwrap_or(false);
    if !was_open {
        ctx.data_mut(|d| d.insert_temp(Id::new("mw-settings-cur-page"), settings_page_id(page).to_string()));
    }
    ctx.data_mut(|d| d.insert_temp(open_flag, true));
    let closed = modal_window(ctx, t, "mw-settings", "设置", w, h, |ui, content| {
        let mut close = false;
        let mut cur: String = ui.ctx().data(|d| d.get_temp::<String>(Id::new("mw-settings-cur-page"))).unwrap_or_else(|| settings_page_id(page).to_string());

        // 左侧导航（Web：分组「常用 / 进阶」，固定宽度；macOS Finder 侧栏 / studio PR 面板灰）
        let nav_w = if t.skin.is_studio() { 158.0 } else { 172.0 };
        let nav = Rect::from_min_size(Pos2::new(content.left(), content.top()), Vec2::new(nav_w, content.height()));
        let body = Rect::from_min_max(Pos2::new(nav.right(), content.top()), content.max);
        {
            let p = ui.painter().with_clip_rect(content);
            p.rect_filled(nav, 0.0, if t.skin.is_echo() { t.bg_surface } else { t.sidebar_bg });
            p.line_segment([Pos2::new(nav.right() - 0.5, nav.top()), Pos2::new(nav.right() - 0.5, nav.bottom())], Stroke::new(1.0, t.line1));
        }
        let items: [(&str, &str); 8] = [
            ("theme", "主题与界面"),
            ("editor", "剧本编辑"),
            ("playback", "播放与舞台"),
            ("export", "导出与出片"),
            ("guide", "引导与文档"),
            ("voice", "语音接口"),
            ("shortcuts", "快捷键"),
            ("about", "关于与诊断"),
        ];
        let item_h = if t.skin.is_studio() { 28.0 } else { 32.0 };
        let item_gap = if t.skin.is_studio() { 2.0 } else { 3.0 };
        let mut ny = nav.top() + 10.0;
        for (i, (id, label)) in items.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(nav.left() + 6.0, ny), Vec2::new(nav.width() - 12.0, item_h));
            let resp = ui.interact(r, Id::new(("settings-nav", *id)), Sense::click());
            let pt = ui.painter().with_clip_rect(content);
            let active = cur == *id;
            let rad = t.r(2);
            if active {
                if t.skin.is_macos() {
                    let bg = if t.dark { Color32::from_rgba_unmultiplied(255, 255, 255, 26) } else { Color32::from_rgba_unmultiplied(0, 0, 0, 20) };
                    pt.rect_filled(r, rad, bg);
                } else {
                    pt.rect_filled(r, rad, t.accent_soft);
                    if t.skin.is_studio() {
                        pt.rect_filled(Rect::from_min_size(r.min, Vec2::new(2.0, r.height())), 0.0, t.accent);
                    } else {
                        pt.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 0.0, t.accent);
                    }
                }
            } else if resp.hovered() {
                pt.rect_filled(r, rad, t.hover);
            }
            let fg = if active {
                if t.skin.is_macos() { t.fg1 } else { t.accent_ink }
            } else {
                t.fg2
            };
            let tx = r.left() + if t.skin.is_macos() { 12.0 } else { 13.0 };
            if active {
                widgets::draw_bold(ui, content, Rect::from_min_max(Pos2::new(tx, r.top()), Pos2::new(r.right() - 4.0, r.bottom())), label, t.f(2), fg, Align2::LEFT_CENTER);
            } else {
                widgets::draw_text(ui, content, Rect::from_min_max(Pos2::new(tx, r.top()), Pos2::new(r.right() - 4.0, r.bottom())), label, t.f(2), fg, Align2::LEFT_CENTER);
            }
            if resp.clicked() {
                cur = id.to_string();
                ui.ctx().data_mut(|d| d.insert_temp(Id::new("mw-settings-cur-page"), cur.clone()));
                match *id {
                    "theme" => st.settings_page = SettingsPage::Theme,
                    "editor" => st.settings_page = SettingsPage::Editor,
                    "playback" => st.settings_page = SettingsPage::Playback,
                    "export" => st.settings_page = SettingsPage::Export,
                    "guide" => st.settings_page = SettingsPage::Guide,
                    "shortcuts" => st.settings_page = SettingsPage::Shortcuts,
                    "about" => st.settings_page = SettingsPage::About,
                    _ => {}
                }
            }
            ny += item_h + item_gap;
            let _ = i;
        }
        // 底部提示（原生端）
        widgets::draw_wrapped(ui, content, Pos2::new(nav.left() + 12.0, nav.bottom() - 66.0), nav.width() - 24.0, "改动即时生效。界面偏好保存在本机 native-ui.json（语音密钥另存同目录 native-ui.voice.json），不改工程文件。", t.f(1), t.fg_disabled, 16.0);

        // 底部固定按钮带
        let footer_top = body.bottom() - 48.0;
        {
            let pt = ui.painter().with_clip_rect(content);
            let band = Rect::from_min_max(Pos2::new(body.left(), footer_top), body.max);
            pt.rect_filled(band, 0.0, if t.skin.is_studio() { t.sidebar_bg } else { t.bg_raised });
            pt.line_segment([Pos2::new(body.left(), footer_top + 0.5), Pos2::new(body.right(), footer_top + 0.5)], Stroke::new(1.0, t.line1));
        }
        let footer_y = footer_top + 10.0;
        let done = Rect::from_min_size(Pos2::new(body.right() - 108.0, footer_y), Vec2::new(88.0, 28.0));
        if widgets::button(ui, "settings-done", done, "完成", BtnStyle::Primary, t, true).clicked() {
            close = true;
        }
        let reset = Rect::from_min_size(Pos2::new(done.left() - 112.0, footer_y), Vec2::new(102.0, 28.0));
        if widgets::button(ui, "settings-defaults", reset, "恢复默认主题", BtnStyle::Ghost, t, true).clicked() {
            st.prefs.skin = Skin::Echo;
            st.prefs.scheme = SchemePref::Auto;
            st.prefs.frontend_choice = FrontendId::Echo;
            st.outbox.push(AppCommand::SaveConfig);
            st.outbox.push(AppCommand::SwitchFrontend(FrontendId::Echo));
            st.toast(ToastLevel::Info, "已恢复默认：echo 皮肤 · 跟随系统 · echo 原生界面");
        }
        widgets::draw_text(ui, content, Rect::from_min_size(Pos2::new(body.left() + 20.0, footer_y), Vec2::new(200.0, 28.0)), "改动即时生效", t.f(1), t.fg3, Align2::LEFT_CENTER);

        // 右侧内容区（内部滚动）
        let view = Rect::from_min_max(Pos2::new(body.left() + 1.0, body.top()), Pos2::new(body.right(), footer_top - 0.5));
        let scroll_id = Id::new(("mw-settings-scroll", cur.clone()));
        let mut scroll: f32 = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);
        if ui.rect_contains_pointer(view) {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.01 {
                scroll = (scroll - dy).max(0.0);
            }
        }
        // 切换分页时回到顶部
        let last_page_id = Id::new("mw-settings-last-page");
        let last_page: String = ui.ctx().data(|d| d.get_temp::<String>(last_page_id)).unwrap_or_default();
        if last_page != cur {
            scroll = 0.0;
            ui.ctx().data_mut(|d| d.insert_temp(last_page_id, cur.clone()));
        }
        let inner = Rect::from_min_max(
            Pos2::new(view.left() + 20.0, view.top() + 14.0 - scroll),
            Pos2::new(view.right() - 20.0, view.bottom() + scroll + 6000.0),
        );
        let mut page_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(view)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        page_ui.set_clip_rect(view);
        page_ui.set_min_size(view.size());
        let used = match cur.as_str() {
            "editor" => editor_page(&mut page_ui, st, t, inner),
            "playback" => playback_page(&mut page_ui, st, t, inner),
            "export" => export_settings_page(&mut page_ui, st, t, inner),
            "guide" => guide_page(&mut page_ui, st, t, inner),
            "voice" => settings_voice::draw_page(&mut page_ui, st, t, inner),
            "shortcuts" => shortcuts_page(&mut page_ui, st, t, inner),
            "about" => about_page(&mut page_ui, st, t, inner),
            _ => theme_page(&mut page_ui, st, t, inner),
        };
        let content_h = used + 14.0;
        let max_scroll = (content_h - view.height()).max(0.0);
        scroll = scroll.clamp(0.0, max_scroll);
        ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll));
        // 右侧滚动条
        if max_scroll > 0.5 {
            let p = ui.painter().with_clip_rect(content);
            let track = Rect::from_min_max(Pos2::new(view.right() - 7.0, view.top() + 4.0), Pos2::new(view.right() - 3.0, view.bottom() - 4.0));
            p.rect_filled(track, 2.0, mw_ui_core::tokens::alpha(t.fg3, 18.0));
            let th = (view.height() / content_h * view.height()).max(28.0).min(track.height());
            let ty = track.top() + (scroll / max_scroll) * (track.height() - th);
            p.rect_filled(Rect::from_min_size(Pos2::new(track.left(), ty), Vec2::new(track.width(), th)), 2.0, mw_ui_core::tokens::alpha(t.fg3, 110.0));
        }
        // 滚动后把内容裁到可视区（page_ui 的 clip 已限定 view）
        let _ = es;
        close
    });
    if !closed {
        // 仍打开
    } else {
        ctx.data_mut(|d| d.insert_temp(open_flag, false));
    }
    closed
}

fn section_title(ui: &Ui, t: &Tokens, clip: Rect, x: f32, y: &mut f32, title: &str, desc: &str) {
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x, *y), Vec2::new(clip.width(), 22.0)), title, t.f(3), t.fg1, Align2::LEFT_CENTER);
    *y += 24.0;
    if !desc.is_empty() {
        let h = widgets::draw_wrapped(ui, clip, Pos2::new(x, *y), clip.width(), desc, t.f(1), t.fg3, 17.0);
        *y += h + 6.0;
    } else {
        *y += 4.0;
    }
}

/// v3 分段控件：macOS 圆角矩形滑槽 + 白色滑块（NSSegmentedControl）；studio 平面灰槽 + 深一档激活块；echo 平直实心。
fn v3_segmented(ui: &mut Ui, t: &Tokens, clip: Rect, r: Rect, id: &str, opts: &[(&str, bool)], size: f32) -> Option<usize> {
    let p = ui.painter().with_clip_rect(clip);
    let track_rad = if t.skin.is_macos() { 7.0 } else if t.skin.is_studio() { 3.0 } else { t.r(1) };
    p.rect_filled(r, track_rad, if t.skin.is_macos() { t.seg_bg } else { t.bg_sunken });
    p.rect_stroke(r.shrink(0.5), track_rad, Stroke::new(1.0, if t.skin.is_macos() { mw_ui_core::tokens::alpha(t.line1, 60.0) } else { t.line1 }));
    let pad = 2.0;
    let gap = if t.skin.is_macos() { 1.0 } else { 2.0 };
    let n = opts.len().max(1) as f32;
    let tw = (r.width() - pad * 2.0 - gap * (n - 1.0)) / n;
    let mut out = None;
    for (i, (label, on)) in opts.iter().enumerate() {
        let tr = Rect::from_min_size(Pos2::new(r.left() + pad + i as f32 * (tw + gap), r.top() + pad), Vec2::new(tw, r.height() - pad * 2.0));
        let resp = ui.interact(tr, ui.id().with((id, i)), Sense::click());
        let rad = if t.skin.is_macos() { 5.0 } else if t.skin.is_studio() { t.r(1) } else { t.r(0) };
        if *on {
            let bg = if t.skin.is_macos() { t.seg_thumb } else if t.skin.is_studio() { t.seg_thumb } else { t.solid };
            p.rect_filled(tr, rad, bg);
            if t.skin.is_macos() {
                p.rect_stroke(tr.shrink(0.5), rad, Stroke::new(0.5, mw_ui_core::tokens::alpha(Color32::BLACK, 14.0)));
            }
        } else if resp.hovered() {
            p.rect_filled(tr, rad, t.hover);
        }
        if resp.has_focus() {
            p.rect_stroke(tr.expand(1.0), rad + 1.0, Stroke::new(2.0, t.focus));
        }
        let fg = if *on { t.seg_active_fg } else { t.fg2 };
        if *on {
            widgets::draw_bold(ui, clip, tr, label, size, fg, Align2::CENTER_CENTER);
        } else {
            widgets::draw_text(ui, clip, tr, label, size, fg, Align2::CENTER_CENTER);
        }
        if resp.clicked() {
            out = Some(i);
        }
    }
    out
}

fn theme_page(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect) -> f32 {
    let clip = ui.clip_rect();
    let x0 = rect.left();
    let cw = rect.width();
    let mut y = rect.top();

    section_title(ui, t, clip, x0, &mut y, "皮肤（主题）", "默认 echo · 回声工坊主题。macOS 与剪辑台已按 tokens/CSS v3 重做原生质感；切换皮肤只改界面外观，不动工程与剧本。");
    // 三张皮肤卡（配色预览 + 名称 + 一行说明）
    let gap = 10.0;
    let card_w = (cw - gap * 2.0) / 3.0;
    let card_h = 122.0;
    for (i, skin) in Skin::ALL.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(x0 + i as f32 * (card_w + gap), y), Vec2::new(card_w, card_h));
        let resp = ui.interact(r, Id::new(("skin-card", i)), Sense::click());
        let (swatch, accent_hex, app, surface, ink) = match skin {
            Skin::Echo => (egui::Color32::from_rgb(0x15, 0x8c, 0xba), "#158cba", egui::Color32::from_rgb(0xf0, 0xf0, 0xf0), egui::Color32::from_rgb(0xff, 0xff, 0xff), egui::Color32::from_rgb(0x3b, 0x3b, 0x3b)),
            Skin::Macos => (egui::Color32::from_rgb(0x00, 0x6e, 0xe6), "#006ee6 / #0071e3", egui::Color32::from_rgb(0xec, 0xec, 0xee), egui::Color32::from_rgb(0xff, 0xff, 0xff), egui::Color32::from_rgb(0x1d, 0x1d, 0x1f)),
            Skin::Studio => (egui::Color32::from_rgb(0x3b, 0x63, 0xfb), "#3b63fb / #4069fd", egui::Color32::from_rgb(0xd4, 0xd4, 0xd4), egui::Color32::from_rgb(0xf6, 0xf6, 0xf6), egui::Color32::from_rgb(0x1f, 0x1f, 0x1f)),
        };
        check_card(ui, t, clip, r, resp.hovered(), st.prefs.skin == *skin, skin.label(), skin_desc(*skin), accent_hex, swatch, app, surface, ink);
        if *skin == Skin::Echo {
            let badge = Rect::from_min_size(Pos2::new(r.right() - 46.0, r.top() + 8.0), Vec2::new(38.0, 18.0));
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(badge, t.r(1), t.accent_soft);
            widgets::draw_text(ui, clip, badge, "默认", t.f(0), t.accent_ink, Align2::CENTER_CENTER);
        }
        if resp.clicked() {
            if st.prefs.skin != *skin {
                st.prefs.skin = *skin;
                st.outbox.push(AppCommand::SaveConfig);
                let note = match skin {
                    Skin::Echo => "echo 主题：1:1 复刻回声工坊视觉".to_string(),
                    Skin::Macos => "macOS 主题（v3）：AppKit 推式白钮、圆角分段、绿开关与实底 Sheet 已启用".to_string(),
                    Skin::Studio => "剪辑台主题（v3）：Adobe Spectrum 色阶、38px 顶栏与深石墨图标轨已启用".to_string(),
                };
                st.toast(ToastLevel::Info, &note);
            }
        }
    }
    y += card_h + 8.0;
    widgets::draw_wrapped(ui, clip, Pos2::new(x0, y), cw, "换皮肤只改界面外观，不动工程和剧本，选择会自动记住。", t.f(1), t.fg3, 17.0);
    y += 24.0;

    section_title(ui, t, clip, x0, &mut y, "亮暗模式", "auto 跟随系统亮暗（Windows 读 AppsUseLightTheme）；首帧前确定主题，避免闪烁。");
    {
        let seg_r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(252.0, 26.0));
        if let Some(i) = v3_segmented(ui, t, clip, seg_r, "scheme-seg", &[("亮色", st.prefs.scheme == SchemePref::Light), ("暗色", st.prefs.scheme == SchemePref::Dark), ("跟随系统", st.prefs.scheme == SchemePref::Auto)], t.f(2)) {
            let next = [SchemePref::Light, SchemePref::Dark, SchemePref::Auto][i];
            if st.prefs.scheme != next {
                st.prefs.scheme = next;
                st.outbox.push(AppCommand::SaveConfig);
                st.toast(ToastLevel::Info, &format!("亮暗模式：{}", next.label()));
            }
        }
        y += 36.0;
    }
    y += 10.0;

    section_title(ui, t, clip, x0, &mut y, "界面方案（前端）", "默认 echo 原生界面；egui 保底界面可在此手动启用。echo 出现异常/渲染失败/兼容性问题/不可恢复错误时会自动切到 egui 保底，保证程序仍可用。");
    let fw = (cw - gap) / 2.0;
    let fh = 78.0;
    for (i, fe) in [FrontendId::Echo, FrontendId::Egui].iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(x0 + i as f32 * (fw + gap), y), Vec2::new(fw, fh));
        let resp = ui.interact(r, Id::new(("fe-card", i)), Sense::click());
        let active = st.active_frontend == *fe;
        let selected = st.prefs.frontend_choice == *fe || active;
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(r, egui::Rounding::same(t.r(2) + 1.0), if selected { t.accent_soft } else if resp.hovered() { t.hover } else { t.bg_surface });
        p.rect_stroke(r.shrink(0.5), egui::Rounding::same(t.r(2) + 1.0), Stroke::new(if selected { 1.5 } else { 1.0 }, if selected { t.accent } else { t.line1 }));
        let title = fe.label();
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 12.0, r.top() + 6.0), Pos2::new(r.right() - 70.0, r.top() + 28.0)), title, t.f(3), if selected { t.accent_ink } else { t.fg1 }, Align2::LEFT_CENTER);
        let desc = match fe {
            FrontendId::Echo => "按现有前端 1:1 复刻：首页 2×2、五模式、v3 三皮肤、Toast/命令面板/右键菜单",
            FrontendId::Egui => "标准控件安全界面：打开/编辑/编译/保存/导出 + 主题与前端切换，最小依赖、最稳",
        };
        widgets::draw_wrapped(ui, clip, Pos2::new(r.left() + 12.0, r.top() + 32.0), r.width() - 24.0, desc, t.f(1), t.fg2, 16.0);
        if active {
            let badge = Rect::from_min_size(Pos2::new(r.right() - 62.0, r.top() + 8.0), Vec2::new(52.0, 20.0));
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(badge, 10.0, t.accent);
            widgets::draw_text(ui, clip, badge, "运行中", t.f(0), t.fg_on_accent, Align2::CENTER_CENTER);
        }
        if resp.clicked() {
            if st.prefs.frontend_choice != *fe || st.active_frontend != *fe {
                st.prefs.frontend_choice = *fe;
                st.outbox.push(AppCommand::SwitchFrontend(*fe));
                st.outbox.push(AppCommand::SaveConfig);
                st.toast(ToastLevel::Info, &format!("界面方案：{}", fe.label()));
            }
        }
    }
    y += fh + 10.0;

    // 降级状态框
    let status_h = 64.0;
    let r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, status_h));
    let p = ui.painter().with_clip_rect(clip);
    if st.auto_degraded {
        p.rect_filled(r, 2.0, t.warn_soft);
        p.rect_stroke(r.shrink(0.5), egui::Rounding::same(2.0), Stroke::new(1.0, t.warn));
        let txt = format!("当前运行：egui 保底界面（自动降级）。原因：{}", st.degrade_reason.clone().unwrap_or_else(|| "未知".into()));
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 10.0, r.top() + 4.0), Pos2::new(r.right() - 100.0, r.top() + 26.0)), &txt, t.f(2), t.warn_ink, Align2::LEFT_CENTER);
        let sub = format!("冷却剩余 {:.0}s 后可自动重试 echo（连续失败会退避，最多 300s）· 累计自动降级 {} 次", st.degrade_cooldown.max(0.0), st.degrade_count);
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 10.0, r.top() + 28.0), Pos2::new(r.right() - 100.0, r.bottom() - 4.0)), &sub, t.f(1), t.fg2, Align2::LEFT_CENTER);
        let retry = Rect::from_min_size(Pos2::new(r.right() - 92.0, r.center().y - 12.0), Vec2::new(82.0, 24.0));
        if widgets::button_ex(ui, "degrade-retry", retry, "重试 echo", BtnStyle::Primary, t, true, Some(t.f(1))).clicked() {
            st.outbox.push(AppCommand::RetryEcho);
            st.toast(ToastLevel::Info, "正在重试 echo 前端…");
        }
    } else {
        p.rect_filled(r, 2.0, t.ok_soft);
        p.rect_stroke(r.shrink(0.5), egui::Rounding::same(2.0), Stroke::new(1.0, t.ok));
        let who = if st.active_frontend == FrontendId::Echo { "echo 原生界面" } else { "egui 保底界面（手动启用）" };
        let txt = format!("当前运行：{who} · 运行正常；自动降级待命（异常/渲染失败/兼容性问题/不可恢复错误时自动切到 egui）");
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 10.0, r.top() + 4.0), Pos2::new(r.right() - 10.0, r.top() + 28.0)), &txt, t.f(2), t.ok_ink, Align2::LEFT_CENTER);
        let sub = format!("累计自动降级 {} 次 · 手动/自动切换都写入 native-ui.json（界面偏好，不改工程）", st.degrade_count);
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 10.0, r.top() + 30.0), Pos2::new(r.right() - 10.0, r.bottom() - 4.0)), &sub, t.f(1), t.fg3, Align2::LEFT_CENTER);
    }
    y += status_h;
    (y - rect.top()).max(1.0) + 16.0
}

fn skin_desc(skin: Skin) -> &'static str {
    match skin {
        Skin::Echo => "回声工坊（RplGen Studio）源码风格：浅灰容器、白底输入、#158CBA 主色、小圆角、纯平无阴影、深灰左栏。",
        Skin::Macos => "macOS AppKit 原生质感（v3）：浅灰画布、白色面板、系统蓝 #0071E3、推式白按钮、圆角分段、绿开关。",
        Skin::Studio => "剪辑台 Adobe Spectrum（v3）：亮 #3B63FB / 暗 #4069FD、38px 顶栏工作区标签、深石墨图标轨、2px 圆角。",
    }
}

#[allow(clippy::too_many_arguments)]
fn check_card(ui: &mut Ui, t: &Tokens, clip: Rect, r: Rect, hovered: bool, selected: bool, title: &str, desc: &str, hex: &str, swatch: egui::Color32, app: egui::Color32, surface: egui::Color32, ink: egui::Color32) {
    let p = ui.painter().with_clip_rect(clip);
    let rad = if t.skin.is_echo() { 2.0 } else { t.r(3) };
    p.rect_filled(r, rad, if selected { t.accent_soft } else if hovered { t.hover } else { t.bg_surface });
    p.rect_stroke(r.shrink(0.5), rad, Stroke::new(if selected { 1.5 } else { 1.0 }, if selected { t.accent } else { t.line1 }));
    if selected && !t.skin.is_echo() {
        p.rect_stroke(r.shrink(1.2), (rad - 1.0).max(0.0), Stroke::new(1.0, t.accent2));
    }
    // 迷你界面预览（app 画布 + 顶栏 + 深色侧栏 + 内容卡 + 主按钮 + 两行文字）
    let pv = Rect::from_min_size(Pos2::new(r.left() + 10.0, r.top() + 10.0), Vec2::new(64.0, 44.0));
    p.rect_filled(pv, if t.skin.is_echo() { 0.0 } else { 4.0 }, app);
    p.rect_stroke(pv.shrink(0.5), if t.skin.is_echo() { 0.0 } else { 4.0 }, Stroke::new(1.0, t.line1));
    let side = Rect::from_min_size(Pos2::new(pv.left() + 2.0, pv.top() + 2.0), Vec2::new(9.0, pv.height() - 4.0));
    p.rect_filled(side, 1.0, if title.contains("macOS") { egui::Color32::from_rgb(0xea, 0xea, 0xee) } else if title.contains("剪辑台") { egui::Color32::from_rgb(0x1b, 0x1b, 0x1b) } else { egui::Color32::from_rgb(0x55, 0x55, 0x55) });
    let card = Rect::from_min_size(Pos2::new(pv.left() + 14.0, pv.top() + 10.0), Vec2::new(46.0, 30.0));
    p.rect_filled(card, if t.skin.is_echo() { 0.0 } else { 3.0 }, surface);
    p.rect_stroke(card.shrink(0.5), if t.skin.is_echo() { 0.0 } else { 3.0 }, Stroke::new(1.0, t.line1));
    let btn = Rect::from_min_size(Pos2::new(card.left() + 6.0, card.bottom() - 9.0), Vec2::new(18.0, 5.0));
    p.rect_filled(btn, if t.skin.is_echo() { 0.0 } else { 2.0 }, swatch);
    p.line_segment([Pos2::new(card.left() + 6.0, card.top() + 6.0), Pos2::new(card.left() + 36.0, card.top() + 6.0)], Stroke::new(1.5, ink));
    p.line_segment([Pos2::new(card.left() + 6.0, card.top() + 11.0), Pos2::new(card.left() + 28.0, card.top() + 11.0)], Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 120)));
    // 名称 + 说明
    widgets::draw_bold_fit(ui, clip, Rect::from_min_size(Pos2::new(r.left() + 82.0, r.top() + 10.0), Vec2::new(r.width() - 92.0, 22.0)), title, t.f(3), if selected { t.accent_ink } else { t.fg1 }, Align2::LEFT_CENTER);
    widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(r.left() + 82.0, r.top() + 32.0), Vec2::new(r.width() - 92.0, 16.0)), hex, t.f(0), t.fg3, Align2::LEFT_CENTER);
    // 说明两行（在预览下方）
    widgets::draw_wrapped(ui, clip, Pos2::new(r.left() + 10.0, r.top() + 58.0), r.width() - 20.0, desc, t.f(1), t.fg2, 15.0);
}

fn editor_page(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect) -> f32 {
    let clip = ui.clip_rect();
    let x0 = rect.left();
    let mut y = rect.top();
    section_title(ui, t, clip, x0, &mut y, "剧本编辑", "编辑走事务：输入 → 历史快照（≤60 条）→ 标脏 → 防抖 350ms 编译；自动保存防抖 1600ms。");
    for (i, (label, key)) in [("自动保存（1.6s 防抖，仅在有工程、已修改、未保存时触发）", "autosave"), ("减少动效（关闭过渡动画）", "motion"), ("中文指令显示", "lang")].iter().enumerate() {
        let val = match *key {
            "autosave" => st.autosave,
            "motion" => st.reduce_motion,
            _ => st.language_zh,
        };
        let r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(rect.width(), 26.0));
        if widgets::checkbox(ui, t, r, ("editor-chk", i), val, label).clicked() {
            match *key {
                "autosave" => {
                    st.autosave = !st.autosave;
                    st.outbox.push(AppCommand::SaveConfig);
                }
                "motion" => {
                    st.reduce_motion = !st.reduce_motion;
                    st.outbox.push(AppCommand::SaveConfig);
                }
                _ => {
                    st.language_zh = !st.language_zh;
                    mw_ui_core::showzh::set_enabled(st.language_zh);
                    st.outbox.push(AppCommand::SaveConfig);
                }
            }
        }
        y += 32.0;
    }
    y += 8.0;
    let note = format!("编辑器字体：思源黑体（Source Han Sans CN）{:.0}px；等宽回退 Consolas。\n当前工程行数：{} · 编译状态：{} · 诊断 {} 条\n写入语法：统一 time=(s,e) / duration=N，禁止 hold=（基线硬边界）。", t.f(3), st.rgl.lines().count(), st.compile_state.label(), st.diagnostics.len());
    let h = widgets::draw_wrapped(ui, clip, Pos2::new(x0, y), rect.width(), &note, t.f(2), t.fg2, 21.0);
    y += h;
    (y - rect.top()).max(1.0) + 16.0
}

fn playback_page(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect) -> f32 {
    let clip = ui.clip_rect();
    let x0 = rect.left();
    let mut y = rect.top();
    section_title(ui, t, clip, x0, &mut y, "播放与舞台", "原生端舞台为简化合成器（16:9 + 背景/立绘占位/气泡/字幕）；高级特效与音频播放由完整版提供。");
    for (i, (label, key)) in [("剧本跟随播放（卡片跟随当前播放句滚动）", "follow"), ("循环播放", "loop"), ("构图网格（专业模式 G）", "grid"), ("坐标与安全区", "coords")].iter().enumerate() {
        let val = match *key {
            "follow" => st.follow_play,
            "loop" => st.loop_play,
            "grid" => st.grid_view,
            _ => st.coords_visible,
        };
        let r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(rect.width(), 26.0));
        if widgets::checkbox(ui, t, r, ("play-chk", i), val, label).clicked() {
            match *key {
                "follow" => st.follow_play = !st.follow_play,
                "loop" => st.loop_play = !st.loop_play,
                "grid" => st.grid_view = !st.grid_view,
                _ => st.coords_visible = !st.coords_visible,
            }
        }
        y += 32.0;
    }
    y += 8.0;
    let note = format!("播放倍速：{:.1}×（当前）· 时间轴缩放：{:.0} px/s · 舞台逻辑坐标 1920×1080，16:9 letterbox。\n音频：原生端不播放声音（静音），完整版可听；画面时间以 30fps 帧时钟驱动。", st.speed, st.zoom_px_per_sec);
    let h = widgets::draw_wrapped(ui, clip, Pos2::new(x0, y), rect.width(), &note, t.f(2), t.fg2, 21.0);
    y += h;
    (y - rect.top()).max(1.0) + 16.0
}

fn export_settings_page(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect) -> f32 {
    let clip = ui.clip_rect();
    let x0 = rect.left();
    let mut y = rect.top();
    section_title(ui, t, clip, x0, &mut y, "导出与出片", "5 格式卡 + 3 快捷预设 + 内置 FFmpeg 6.0（R71 起）；整集出片走服务端 /api/movie。");
    let note = "编码器文案：\n  极速 H.264（推荐 · 自动 GPU）\n  高级编码（H.265 / 无损管道）\n透明导出：无 MOV 选项；matte 输出 H.264/yuv420p 黑底白剪影 MP4。\n批量多集导出：默认仅勾当前集；每集子目录 项目名-剧本名-YYYYMMDD-HHMMSS。\nPR XML：可合并字幕 SRT，8 轨勾选。";
    let h = widgets::draw_wrapped(ui, clip, Pos2::new(x0, y), rect.width(), note, t.f(2), t.fg2, 21.0);
    y += h + 12.0;
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(rect.width(), 20.0)), "默认导出格式", t.f(2), t.fg1, Align2::LEFT_CENTER);
    y += 26.0;
    let _ = st;
    for (i, f) in ExportFormat::ALL.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(x0, y + i as f32 * 26.0), Vec2::new(rect.width(), 24.0));
        widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(r.left(), r.top()), Pos2::new(r.right() - 8.0, r.bottom())), &format!("{}（{}）— {}", f.title(), f.id(), f.desc()), t.f(1), t.fg2, Align2::LEFT_CENTER);
    }
    y += ExportFormat::ALL.len() as f32 * 26.0;
    (y - rect.top()).max(1.0) + 16.0
}

fn guide_page(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect) -> f32 {
    let clip = ui.clip_rect();
    let x0 = rect.left();
    let mut y = rect.top();
    section_title(ui, t, clip, x0, &mut y, "引导与文档", "整窗 #guideView：两栏目录可折叠（偏好存 native-ui.json）；≤1180 右栏变抽屉，≤850 左栏变抽屉，≤720 顶栏压缩且首页单列。");
    for (i, (label, key)) in [("显示左侧完整目录（>850px 停靠；窄屏为抽屉）", "left"), ("显示右侧词条/课程栏（>1180px 停靠；窄屏为抽屉）", "right")].iter().enumerate() {
        let val = if *key == "left" { st.guide.left_open } else { st.guide.right_open };
        let r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(rect.width(), 26.0));
        if widgets::checkbox(ui, t, r, ("guide-chk", i), val, label).clicked() {
            if *key == "left" {
                st.guide.left_open = !st.guide.left_open;
            } else {
                st.guide.right_open = !st.guide.right_open;
            }
            st.outbox.push(AppCommand::SaveConfig);
        }
        y += 32.0;
    }
    y += 8.0;
    let h = widgets::draw_wrapped(ui, clip, Pos2::new(x0, y), rect.width(), "原生端内置离线精选 5 条（认识回声工坊：M / 快捷键速查 / 工程与保存 / 主题与界面方案 / 完整手册在哪里）；\n完整版引导与文档：81 篇文档 / 28 词条 / 19 课 / 57 个 UI 案例。\n入口统一称「引导与文档」（旧称「引导模式」）；工作区左栏「?」可随时查阅手册并保留原模式/选中/滚动。", t.f(2), t.fg2, 21.0);
    y += h;
    (y - rect.top()).max(1.0) + 16.0
}

fn shortcuts_page(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect) -> f32 {
    let clip = ui.clip_rect();
    let x0 = rect.left();
    let mut y = rect.top();
    section_title(ui, t, clip, x0, &mut y, "快捷键", "全局搜索唯一入口 Ctrl+Shift+P；Ctrl+K 只在专业时间轴 / 演出台生效；单键快捷键带模式+焦点守卫。");
    let preview: Vec<_> = mw_ui_core::shortcut::SHORTCUTS.iter().take(12).collect();
    for s in preview {
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(130.0, 22.0)), s.keys, t.f(1), t.accent_ink, Align2::LEFT_CENTER);
        widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(x0 + 136.0, y), Vec2::new(rect.width() - 136.0, 22.0)), s.label, t.f(2), t.fg1, Align2::LEFT_CENTER);
        y += 23.0;
    }
    y += 8.0;
    let r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(150.0, 28.0));
    if widgets::button(ui, "settings-open-shortcuts", r, "打开快捷键总表", BtnStyle::Secondary, t, true).clicked() {
        st.modal = Some(Modal::Shortcuts);
    }
    y += 28.0;
    (y - rect.top()).max(1.0) + 16.0
}

fn about_page(ui: &mut Ui, st: &mut AppState, t: &Tokens, rect: Rect) -> f32 {
    let clip = ui.clip_rect();
    let x0 = rect.left();
    let cw = rect.width();
    let mut y = rect.top();
    // 产品 hero（与 Web 设置 → 关于一致：回声工坊：M + 跑团 Replay 工作台 · 版本）
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 32.0)), changelog_data::PRODUCT, 22.0, t.fg1, Align2::LEFT_CENTER);
    y += 34.0;
    let hero_sub = format!("跑团 Replay 工作台 · {} · Rust 内核 · 五种工作模式 · 兼容回声工坊 .rgl / .rgpj", changelog_data::LATEST_VERSION);
    let h = widgets::draw_wrapped(ui, clip, Pos2::new(x0, y), cw, &hero_sub, t.f(2), t.fg2, 20.0);
    y += h + 12.0;
    section_title(ui, t, clip, x0, &mut y, "关于与诊断", "回声工坊：M 原生界面独立于完整 Web 工作台：只通过 moworkshop-server 的 HTTP JSON 契约读写，不链接内核、不改工程格式。");
    let info = format!("产品版本：{} · 原生界面版本：v{} · 运行前端：{} · 首选前端：{}\n后端类型：{} · 地址：{}", changelog_data::LATEST_VERSION, mw_ui_core::VERSION, st.active_frontend.short(), st.prefs.frontend_choice.short(), st.connection.kind, st.connection.server_url);
    let h = widgets::draw_wrapped(ui, clip, Pos2::new(x0, y), cw, &info, t.f(2), t.fg1, 20.0);
    y += h + 12.0;
    // 服务地址输入 + 重连
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(80.0, 24.0)), "服务地址", t.f(1), t.fg3, Align2::LEFT_CENTER);
    let input_r = Rect::from_min_size(Pos2::new(x0 + 66.0, y + 1.0), Vec2::new((cw - 190.0).max(140.0), 24.0));
    widgets::text_input(ui, t, input_r, "server-url", &mut st.prefs.server_url, "http://127.0.0.1:8787");
    let btn_r = Rect::from_min_size(Pos2::new(input_r.right() + 8.0, y + 1.0), Vec2::new(82.0, 24.0));
    if widgets::button(ui, "server-reconnect", btn_r, "保存并重连", BtnStyle::Primary, t, true).clicked() {
        let url = st.prefs.server_url.clone();
        st.outbox.push(AppCommand::Reconnect(url));
        st.outbox.push(AppCommand::SaveConfig);
    }
    y += 32.0;
    if let Some(err) = &st.connection.last_error {
        let h = widgets::draw_wrapped(ui, clip, Pos2::new(x0, y), cw, &format!("最近连接信息：{err}"), t.f(1), t.fg3, 16.0);
        y += h + 4.0;
    }
    // 自动降级自检按钮（不影响工程数据）
    if widgets::button(ui, "test-degrade-echo", Rect::from_min_size(Pos2::new(x0, y), Vec2::new(196.0, 25.0)), "测试自动降级到 egui", BtnStyle::Secondary, t, true).clicked() {
        st.modal = None;
        st.debug_force_echo_error = Some("用户手动触发自检：模拟 echo 不可恢复错误".into());
    }
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0 + 206.0, y), Vec2::new((cw - 210.0).max(80.0), 25.0)), "模拟 echo 故障 → 自动切 egui；egui 内可一键重试 echo。", t.f(1), t.fg3, Align2::LEFT_CENTER);
    y += 32.0;
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 20.0)), "能力矩阵（原生端 vs 完整版）", t.f(2), t.fg1, Align2::LEFT_CENTER);
    y += 24.0;
    for cap in mw_ui_core::CAPABILITIES.iter() {
        let (icon, color) = if cap.native_supported { (Icon::Check, t.ok_ink) } else { (Icon::Close, t.warn_ink) };
        let p = ui.painter().with_clip_rect(clip);
        widgets::draw_icon(&p, Rect::from_min_size(Pos2::new(x0, y + 3.0), Vec2::splat(12.0)), icon, color);
        let text = format!("{}：{}", cap.id, cap.note);
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(x0 + 18.0, y), Pos2::new(x0 + cw, y + 18.0)), &text, t.f(1), if cap.native_supported { t.fg2 } else { t.warn_ink }, Align2::LEFT_CENTER);
        y += 19.0;
    }
    (y - rect.top()).max(1.0) + 16.0
}

// ============================ 导出弹窗 ============================

fn export_modal(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, t: &Tokens) -> bool {
    modal_window(ctx, t, "mw-export", "导出", 820.0, 740.0, |ui, content| {
        let clip = content;
        let x0 = content.left() + 20.0;
        let cw = content.width() - 40.0;
        let mut y = content.top() + 10.0;
        let _ = es;
        let mut loc: export_ext::ExportLocal = widgets::load_state(ui, "export_ext_local", export_ext::ExportLocal::default);
        export_ext::tick_movie(st, &mut loc);

        // 3 快捷预设
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 18.0)), "快捷预设", t.f(1), t.fg2, Align2::LEFT_CENTER);
        y += 20.0;
        let mut px = x0;
        for p in ExportPreset::ALL {
            let w = widgets::text_width(ui, p.label(), t.f(2)) + 28.0;
            let r = Rect::from_min_size(Pos2::new(px, y), Vec2::new(w, 26.0));
            px += w + 8.0;
            let active = st.export_preset == Some(p);
            if widgets::button_ex(ui, ("preset", p.label()), r, p.label(), if active { BtnStyle::Primary } else { BtnStyle::Secondary }, t, true, Some(t.f(2))).clicked() {
                st.export_preset = Some(p);
                st.export_format = p.format();
            }
        }
        y += 34.0;

        // 5 格式卡（3 + 2）
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 18.0)), "导出格式（5 种）", t.f(1), t.fg2, Align2::LEFT_CENTER);
        y += 20.0;
        let gap = 8.0;
        let cols = 3;
        let cw_card = (cw - gap * (cols - 1) as f32) / cols as f32;
        let card_h = 62.0;
        for (i, f) in ExportFormat::ALL.iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            let r = Rect::from_min_size(Pos2::new(x0 + col as f32 * (cw_card + gap), y + row as f32 * (card_h + gap)), Vec2::new(cw_card, card_h));
            let selected = st.export_format == *f;
            let resp = ui.interact(r, Id::new(("exp-card", i)), Sense::click());
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(r, egui::Rounding::same(t.r(2) + 1.0), if selected { t.accent_soft } else if resp.hovered() { t.hover } else { t.bg_surface });
            p.rect_stroke(r.shrink(0.5), egui::Rounding::same(t.r(2) + 1.0), Stroke::new(if selected { 1.5 } else { 1.0 }, if selected { t.accent } else { t.line1 }));
            widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 10.0, r.top() + 5.0), Pos2::new(r.right() - 62.0, r.top() + 27.0)), f.title(), t.f(2), if selected { t.accent_ink } else { t.fg1 }, Align2::LEFT_CENTER);
            let idr = Rect::from_min_size(Pos2::new(r.right() - 56.0, r.top() + 9.0), Vec2::new(46.0, 15.0));
            p.rect_filled(idr, 2.0, t.bg_sunken);
            widgets::draw_text(ui, clip, idr, f.id(), t.f(0), t.fg2, Align2::CENTER_CENTER);
            widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 10.0, r.top() + 30.0), Pos2::new(r.right() - 8.0, r.top() + 54.0)), f.desc(), t.f(1), t.fg3, Align2::LEFT_CENTER);
            if resp.clicked() {
                st.export_format = *f;
                st.export_preset = None;
            }
        }
        y += card_h * 2.0 + gap + 10.0;

        // 导出路径（留空默认工程目录）+ 是否由服务端落盘
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(96.0, 24.0)), "导出路径（可选）", t.f(1), t.fg2, Align2::LEFT_CENTER);
        let path_r = Rect::from_min_size(Pos2::new(x0 + 100.0, y), Vec2::new(cw - 100.0 - 176.0, 24.0));
        widgets::text_input(ui, t, path_r, "export-path", &mut st.export_path, "绝对目录路径，留空默认工程目录");
        if widgets::checkbox(ui, t, Rect::from_min_size(Pos2::new(x0 + cw - 170.0, y), Vec2::new(170.0, 24.0)), "exp-save-out", loc.save_out, "导出后直接保存到路径").clicked() {
            loc.save_out = !loc.save_out;
        }
        y += 30.0;

        y = export_ext::draw_sections(ui, st, t, &mut loc, x0, y, cw) + 6.0;

        // 结果 / 错误
        let res_h = 44.0_f32.min((content.bottom() - 48.0 - y).max(24.0));
        let res_r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, res_h));
        let p = ui.painter().with_clip_rect(clip);
        if let Some(e) = &st.export_error {
            p.rect_filled(res_r, 2.0, t.danger_soft);
            p.rect_stroke(res_r.shrink(0.5), egui::Rounding::same(2.0), Stroke::new(1.0, t.danger));
            widgets::draw_wrapped(ui, clip, Pos2::new(res_r.left() + 10.0, res_r.top() + 5.0), res_r.width() - 20.0, &format!("上次导出失败：{e}"), t.f(1), t.danger_ink, 16.0);
        } else if let Some(res) = &st.export_last {
            p.rect_filled(res_r, 2.0, t.ok_soft);
            p.rect_stroke(res_r.shrink(0.5), egui::Rounding::same(2.0), Stroke::new(1.0, t.ok));
            let txt = format!("上次导出：{} · {} 字节", if res.filename.is_empty() { "未命名输出" } else { &res.filename }, res.bytes);
            widgets::draw_text_fit(ui, clip, Rect::from_min_max(res_r.min + Vec2::new(10.0, 3.0), Pos2::new(res_r.right() - 10.0, res_r.bottom() - 2.0)), &txt, t.f(1), t.ok_ink, Align2::LEFT_CENTER);
        } else {
            p.rect_filled(res_r, 2.0, t.bg_sunken);
            widgets::draw_text_fit(ui, clip, Rect::from_min_max(res_r.min + Vec2::new(10.0, 3.0), Pos2::new(res_r.right() - 10.0, res_r.bottom() - 2.0)), "导出前先编译当前 doc；PR XML 支持 8 轨勾选 + SRT，出片走服务端 /api/movie。", t.f(1), t.fg3, Align2::LEFT_CENTER);
        }

        // 底部按钮
        let fy = content.bottom() - 40.0;
        let cancel = Rect::from_min_size(Pos2::new(content.right() - 190.0, fy), Vec2::new(78.0, 28.0));
        let go = Rect::from_min_size(Pos2::new(content.right() - 104.0, fy), Vec2::new(86.0, 28.0));
        let mut close = false;
        if widgets::button(ui, "export-cancel", cancel, "关闭", BtnStyle::Ghost, t, true).clicked() {
            close = true;
        }
        if widgets::button(ui, "export-go", go, "开始导出", BtnStyle::Primary, t, st.has_project()).clicked() {
            export_ext::run_other_export(st, &mut loc);
        }
        widgets::save_state(ui, "export_ext_local", loc);
        close
    })
}

// ============================ 问题清单 ============================

fn problems_modal(ctx: &egui::Context, st: &mut AppState, t: &Tokens) -> bool {
    modal_window(ctx, t, "mw-problems", "问题清单", 660.0, 500.0, |ui, content| {
        let clip = content;
        let x0 = content.left() + 18.0;
        let cw = content.width() - 36.0;
        let mut y = content.top() + 14.0;
        let mut close = false;
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 22.0)), &format!("编译状态：{} · 共 {} 条诊断", st.compile_state.label(), st.diagnostics.len()), t.f(2), t.fg1, Align2::LEFT_CENTER);
        y += 30.0;
        if st.diagnostics.is_empty() {
            widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y + 30.0), Vec2::new(cw, 24.0)), "没有发现问题 ✓", t.f(3), t.ok_ink, Align2::LEFT_CENTER);
            widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y + 62.0), Vec2::new(cw, 20.0)), "编译通过；诊断来自服务端 /api/compile 的 diagnostics 字段。", t.f(1), t.fg3, Align2::LEFT_CENTER);
        } else {
            let max_rows = ((content.bottom() - 54.0 - y) / 30.0).floor() as usize;
            for (i, d) in st.diagnostics.iter().take(max_rows).enumerate() {
                let r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 28.0));
                let p = ui.painter().with_clip_rect(clip);
                p.rect_filled(r, 2.0, if i % 2 == 0 { t.bg_surface } else { t.bg_raised });
                let (bg, fg, label) = if d.severity == "error" { (t.danger_soft, t.danger_ink, "错误") } else { (t.warn_soft, t.warn_ink, "警告") };
                widgets::chip_label(ui, clip, Pos2::new(r.left() + 8.0, r.center().y), label, t.f(0), bg, fg);
                if d.line > 0 {
                    let lr = Rect::from_min_size(Pos2::new(r.left() + 48.0, r.top()), Vec2::new(56.0, 28.0));
                    if widgets::button_ex(ui, ("prob-line", i), lr, &format!("第{}行", d.line), BtnStyle::Link, t, st.has_project(), Some(t.f(1))).clicked() {
                        if st.has_project() {
                            st.selection_line = (d.line - 1).min(st.line_count() - 1);
                            st.modal = None;
                        }
                    }
                }
                widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 110.0, r.top()), Pos2::new(r.right() - 8.0, r.bottom())), &d.message, t.f(2), t.fg1, Align2::LEFT_CENTER);
                y += 30.0;
            }
            if st.diagnostics.len() > max_rows {
                widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 18.0)), &format!("… 其余 {} 条见完整版问题清单", st.diagnostics.len() - max_rows), t.f(1), t.fg3, Align2::LEFT_CENTER);
            }
        }
        let fy = content.bottom() - 42.0;
        let recompile = Rect::from_min_size(Pos2::new(x0, fy), Vec2::new(92.0, 28.0));
        if widgets::button(ui, "prob-recompile", recompile, "重新编译", BtnStyle::Secondary, t, st.has_project()).clicked() {
            st.compile_now();
        }
        let close_btn = Rect::from_min_size(Pos2::new(content.right() - 100.0, fy), Vec2::new(82.0, 28.0));
        if widgets::button(ui, "prob-close", close_btn, "关闭", BtnStyle::Primary, t, true).clicked() {
            close = true;
        }
        close
    })
}

// ============================ 历史记录 ============================

fn history_modal(ctx: &egui::Context, st: &mut AppState, t: &Tokens) -> bool {
    modal_window(ctx, t, "mw-history", "历史记录", 620.0, 460.0, |ui, content| {
        let clip = content;
        let x0 = content.left() + 18.0;
        let cw = content.width() - 36.0;
        let mut y = content.top() + 14.0;
        let mut close = false;
        let seg = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(196.0, 26.0));
        if let Some(i) = widgets::segmented(ui, t, seg, "hist-seg", &[("本次会话", true), ("自动恢复点", false)], t.f(2)) {
            if i == 1 {
                st.modal = Some(Modal::Backups);
            }
        }
        y += 38.0;
        let info = format!("撤销栈：{} 条（上限 {} 条）· 重做栈：{} 条\n当前工程：{} · {} · 修改历史按文档快照压栈，切换工程清空，切换模式不清空。", st.history.undo_len(), mw_ui_core::state::UNDO_LIMIT, st.history.redo_len(), st.project_name.clone().unwrap_or_else(|| "（未打开）".into()), if st.dirty { "有未保存修改" } else { "无未保存修改" });
        let h = widgets::draw_wrapped(ui, clip, Pos2::new(x0, y), cw, &info, t.f(2), t.fg2, 21.0);
        y += h + 16.0;
        let undo_r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(84.0, 28.0));
        let redo_r = Rect::from_min_size(Pos2::new(x0 + 92.0, y), Vec2::new(84.0, 28.0));
        if widgets::button(ui, "hist-undo", undo_r, "撤销", BtnStyle::Secondary, t, st.history.can_undo()).clicked() {
            st.undo();
        }
        if widgets::button(ui, "hist-redo", redo_r, "重做", BtnStyle::Secondary, t, st.history.can_redo()).clicked() {
            st.redo();
        }
        y += 48.0;
        widgets::draw_wrapped(ui, clip, Pos2::new(x0, y), cw, "点击上方「自动恢复点」打开磁盘恢复点管理（读取服务端真实备份列表，可恢复为独立副本，不覆盖当前工程）。", t.f(1), t.fg3, 17.0);
        let close_btn = Rect::from_min_size(Pos2::new(content.right() - 100.0, content.bottom() - 42.0), Vec2::new(82.0, 28.0));
        if widgets::button(ui, "hist-close", close_btn, "关闭", BtnStyle::Primary, t, true).clicked() {
            close = true;
        }
        close
    })
}

// ============================ 快捷键总表 ============================

fn shortcuts_modal(ctx: &egui::Context, t: &Tokens) -> bool {
    modal_window(ctx, t, "mw-shortcuts", "快捷键总表", 780.0, 620.0, |ui, content| {
        let clip = content;
        let x0 = content.left() + 18.0;
        let cw = content.width() - 36.0;
        let mut y = content.top() + 12.0;
        let mut close = false;
        let all = mw_ui_core::shortcut::SHORTCUTS;
        let half = (all.len() + 1) / 2;
        let col_w = (cw - 16.0) / 2.0;
        let max_rows = half.max(1);
        let view_h = (content.bottom() - 48.0 - y).max(40.0);
        let visible_rows = (view_h / 23.0).floor().max(1.0) as usize;
        let max_scroll = max_rows.saturating_sub(visible_rows) as f32;
        let scroll_id = egui::Id::new("mw-shortcuts-scroll");
        let mut scroll: f32 = ui.ctx().data(|dt| dt.get_temp(scroll_id)).unwrap_or(0.0);
        let wheel = ui.input(|i| i.raw_scroll_delta.y);
        if wheel.abs() > 0.1 {
            scroll = (scroll - wheel / 23.0).clamp(0.0, max_scroll);
            ui.ctx().data_mut(|dt| dt.insert_temp(scroll_id, scroll));
        }
        for (c, slice) in [&all[..half], &all[half..]].iter().enumerate() {
            let cx = x0 + c as f32 * (col_w + 16.0);
            let mut cy = y - scroll * 23.0;
            let skip_rows = scroll as usize;
            for s in slice.iter().skip(skip_rows) {
                if cy + 22.0 > content.bottom() - 44.0 {
                    break;
                }
                let key_w = (widgets::text_width(ui, s.keys, t.f(1)) + 14.0).min(col_w * 0.48);
                let p = ui.painter().with_clip_rect(clip);
                let kr = Rect::from_min_size(Pos2::new(cx, cy + 2.0), Vec2::new(key_w, 18.0));
                p.rect_filled(kr, 2.0, t.bg_sunken);
                p.rect_stroke(kr.shrink(0.5), egui::Rounding::same(2.0), Stroke::new(1.0, t.line1));
                widgets::draw_text_fit(ui, clip, kr, s.keys, t.f(0), t.fg1, Align2::CENTER_CENTER);
                widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(cx + key_w + 8.0, cy), Pos2::new(cx + col_w, cy + 22.0)), s.label, t.f(1), t.fg2, Align2::LEFT_CENTER);
                cy += 23.0;
            }
            let _ = cy;
        }
        y += 22.0;
        let _ = y;
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(x0, content.bottom() - 38.0), Pos2::new(content.right() - 110.0, content.bottom() - 12.0)), "?（非输入态）或 F1 按一次打开本表；输入框内与 IME 组词期间不触发单键快捷键。", t.f(1), t.fg3, Align2::LEFT_CENTER);
        let close_btn = Rect::from_min_size(Pos2::new(content.right() - 100.0, content.bottom() - 42.0), Vec2::new(82.0, 28.0));
        if widgets::button(ui, "shortcuts-close", close_btn, "关闭", BtnStyle::Primary, t, true).clicked() {
            close = true;
        }
        close
    })
}

// ============================ 命令面板（Ctrl+Shift+P）============================

fn command_palette(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, t: &Tokens) {
    let screen = ctx.screen_rect();
    let w = 580.0_f32.min(screen.width() - 24.0);
    let items = commands::filtered(&st.cmd_query);
    let max_rows = 10usize;
    let rows = items.len().min(max_rows);
    let list_h = rows as f32 * 30.0;
    let h = 48.0 + list_h + 30.0;
    let pos = Pos2::new(screen.center().x - w / 2.0, (screen.top() + 96.0).min(screen.bottom() - h - 12.0).max(screen.top() + 12.0));

    // 键盘：上下选择 / Enter 执行 / Esc 关闭
    let (up, down, enter, esc) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
    if esc && es.cmd_query_buf.is_empty() {
        st.modal = None;
        return;
    }
    if up && !items.is_empty() {
        es.cmd_sel = if es.cmd_sel == 0 { items.len().min(max_rows) - 1 } else { es.cmd_sel - 1 };
    }
    if down && !items.is_empty() {
        es.cmd_sel = (es.cmd_sel + 1) % items.len().min(max_rows);
    }
    if es.cmd_sel >= rows.max(1) {
        es.cmd_sel = 0;
    }
    let mut exec: Option<CmdAction> = None;
    if enter && !items.is_empty() {
        if let Some(it) = items.get(es.cmd_sel.min(items.len().saturating_sub(1))) {
            exec = Some(it.action.clone());
        }
    }

    egui::Area::new(Id::new("mw-cmdk"))
        .order(mw_ui_core::layer::Layer::Cmdk.order())
        .fixed_pos(pos)
        .interactable(true)
        .show(ctx, |ui| {
            let o = ui.max_rect().min;
            let win = Rect::from_min_size(o, Vec2::new(w, h));
            ui.allocate_rect(win, Sense::hover());
            let p = ui.painter().clone();
            let radius = t.r(2) + 3.0;
            p.rect_filled(win, egui::Rounding::same(radius), t.bg_raised);
            p.rect_stroke(win.shrink(0.5), egui::Rounding::same(radius), Stroke::new(1.0, t.line2));
            // 搜索输入
            let input_r = Rect::from_min_size(o + Vec2::new(10.0, 8.0), Vec2::new(w - 20.0, 32.0));
            let resp = widgets::text_input(ui, t, input_r, "cmdk-input", &mut st.cmd_query, "输入命令或搜索（如：导出 / 主题 / egui / 设置）");
            if !resp.has_focus() && ctx.memory(|m| m.focused()).is_none() {
                resp.request_focus();
            }
            if resp.changed() {
                es.cmd_sel = 0;
            }
            let _ = &mut es.cmd_query_buf;
            p.line_segment([o + Vec2::new(0.0, 46.5), o + Vec2::new(w, 46.5)], Stroke::new(1.0, t.line1));

            // 结果列表
            if items.is_empty() {
                widgets::draw_text(ui, win, Rect::from_min_size(o + Vec2::new(0.0, 48.0), Vec2::new(w, list_h.max(40.0))), "没有匹配的命令", t.f(2), t.fg3, Align2::CENTER_CENTER);
            }
            for (i, it) in items.iter().take(max_rows).enumerate() {
                let r = Rect::from_min_size(o + Vec2::new(8.0, 52.0 + i as f32 * 30.0), Vec2::new(w - 16.0, 28.0));
                let click = ui.interact(r, Id::new(("cmdk-item", i, &it.id)), Sense::click());
                let sel = i == es.cmd_sel || click.hovered();
                if sel {
                    p.rect_filled(r, egui::Rounding::same(t.r(1)), t.accent_soft);
                    p.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 0.0, t.accent);
                }
                widgets::draw_text(ui, win, Rect::from_min_max(Pos2::new(r.left() + 12.0, r.top()), Pos2::new(r.left() + 54.0, r.bottom())), it.group, t.f(1), if sel { t.accent_ink } else { t.fg3 }, Align2::LEFT_CENTER);
                widgets::draw_text_fit(ui, win, Rect::from_min_max(Pos2::new(r.left() + 58.0, r.top()), Pos2::new(r.right() - 72.0, r.bottom())), it.title, t.f(2), if sel { t.accent_ink } else { t.fg1 }, Align2::LEFT_CENTER);
                if !it.keys.is_empty() {
                    widgets::draw_text(ui, win, Rect::from_min_max(Pos2::new(r.right() - 70.0, r.top()), Pos2::new(r.right() - 8.0, r.bottom())), it.keys, t.f(1), t.fg3, Align2::RIGHT_CENTER);
                }
                if click.clicked() {
                    exec = Some(it.action.clone());
                }
            }
            // 底部提示
            widgets::draw_text_fit(ui, win, Rect::from_min_max(o + Vec2::new(12.0, h - 26.0), o + Vec2::new(w - 12.0, h - 6.0)), "↑↓ 选择 · Enter 执行 · Esc 关闭 · 全局搜索唯一入口 Ctrl+Shift+P（Ctrl+K 仅专业时间轴/演出台）", t.f(0), t.fg_disabled, Align2::LEFT_CENTER);
        });

    if let Some(action) = exec {
        st.modal = None;
        st.cmd_query.clear();
        es.cmd_sel = 0;
        if matches!(action, CmdAction::Guide) {
            crate::extras::open_guide_preserving(ctx, st);
        } else {
            commands::execute(action, st);
        }
    }
}

// ============================ 打开工程 ============================

fn open_project_modal(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, t: &Tokens) -> bool {
    modal_window(ctx, t, "mw-open", "打开工程", 580.0, 470.0, |ui, content| {
        let clip = content;
        let x0 = content.left() + 18.0;
        let cw = content.width() - 36.0;
        let mut y = content.top() + 12.0;
        let mut close = false;

        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 20.0)), "本地工程（来自服务端 /api/projects）", t.f(2), t.fg2, Align2::LEFT_CENTER);
        y += 26.0;
        let list_h = (content.bottom() - y - 112.0).max(80.0);
        let list_r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, list_h));
        {
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(list_r, 2.0, t.bg_surface);
            p.rect_stroke(list_r.shrink(0.5), egui::Rounding::same(2.0), Stroke::new(1.0, t.line1));
        }
        if st.projects.is_empty() {
            widgets::draw_text(ui, clip, list_r, "暂无可打开的工程", t.f(2), t.fg3, Align2::CENTER_CENTER);
        } else {
            let projects = st.projects.clone();
            let mut open: Option<String> = None;
            let row_h = 34.0;
            let max_rows = ((list_h - 28.0) / row_h).floor().max(1.0) as usize;
            let scroll_id = egui::Id::new("open-proj-scroll");
            let max_scroll = projects.len().saturating_sub(max_rows) as f32;
            let mut scroll_off: f32 = ui.ctx().data(|d| d.get_temp(scroll_id)).unwrap_or(0.0_f32).clamp(0.0, max_scroll);
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            if ui.rect_contains_pointer(list_r) && wheel.abs() > 0.1 {
                scroll_off = (scroll_off - wheel / row_h).clamp(0.0, max_scroll);
                ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll_off));
            }
            for (row_i, prj) in projects.iter().skip(scroll_off as usize).take(max_rows).enumerate() {
                let i = scroll_off as usize + row_i;
                let r = Rect::from_min_size(Pos2::new(list_r.left() + 6.0, list_r.top() + 4.0 + i as f32 * row_h), Vec2::new(list_r.width() - 12.0, row_h - 2.0));
                let resp = ui.interact(r, Id::new(("open-row", i, &prj.name)), Sense::click());
                let p = ui.painter().with_clip_rect(clip);
                if resp.hovered() {
                    p.rect_filled(r, 2.0, t.hover);
                }
                widgets::draw_icon(&p, Rect::from_min_size(Pos2::new(r.left() + 8.0, r.center().y - 7.0), Vec2::splat(14.0)), if prj.format == "rgpj" { Icon::Music } else { Icon::Folder }, t.fg2);
                widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 28.0, r.top()), Pos2::new(r.right() - 160.0, r.bottom())), &prj.name, t.f(2), t.fg1, Align2::LEFT_CENTER);
                let fmt = match prj.format.as_str() { "rgpj" => "回声 rgpj", "legacy" => "旧版文件夹", _ => "emprojects" };
                widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(r.right() - 158.0, r.top()), Pos2::new(r.right() - 88.0, r.bottom())), fmt, t.f(1), t.fg2, Align2::LEFT_CENTER);
                widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(r.right() - 86.0, r.top()), Pos2::new(r.right() - 4.0, r.bottom())), &prj.updated, t.f(0), t.fg3, Align2::RIGHT_CENTER);
                if resp.on_hover_text("点击打开").clicked() {
                    open = Some(prj.name.clone());
                }
            }
            if let Some(name) = open {
                st.open_project(&name);
                close = true;
            }
            if true {
                widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(list_r.left() + 10.0, list_r.bottom() - 20.0), Pos2::new(list_r.right() - 6.0, list_r.bottom() - 2.0)), &format!("共 {} 个工程 · 滚轮滚动列表查看更多", projects.len()), t.f(0), t.fg_disabled, Align2::RIGHT_CENTER);
            }
        }
        y += list_h + 12.0;

        // 打开外部 .rgpj
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 20.0)), "打开回声 .rgpj（只读导入；保存只写 projects/，写回原文件需二次确认并备份）", t.f(1), t.fg2, Align2::LEFT_CENTER);
        y += 24.0;
        let input_r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw - 178.0, 26.0));
        widgets::text_input(ui, t, input_r, "rgpj-path", &mut es.open_path, "例如：E:\\工程\\剧本.rgpj");
        let go_r = Rect::from_min_size(Pos2::new(input_r.right() + 6.0, y), Vec2::new(84.0, 26.0));
        if widgets::button(ui, "rgpj-open", go_r, "打开 .rgpj", BtnStyle::Primary, t, !es.open_path.trim().is_empty()).clicked() {
            let path = es.open_path.clone();
            st.open_rgpj(&path);
            if st.view == mw_ui_core::state::View::Workspace {
                close = true;
            }
        }
        let ref_r = Rect::from_min_size(Pos2::new(go_r.right() + 6.0, y), Vec2::new(78.0, 26.0));
        if widgets::button(ui, "open-refresh", ref_r, "刷新列表", BtnStyle::Secondary, t, true).clicked() {
            st.refresh_projects();
        }

        let cancel = Rect::from_min_size(Pos2::new(content.right() - 100.0, content.bottom() - 42.0), Vec2::new(82.0, 28.0));
        if widgets::button(ui, "open-cancel", cancel, "关闭", BtnStyle::Ghost, t, true).clicked() {
            close = true;
        }
        close
    })
}

// ============================ 确认守护 ============================

fn confirm_modal(ctx: &egui::Context, st: &mut AppState, t: &Tokens, kind: &ConfirmKind) -> bool {
    let (title, msg, ok_label, danger) = match kind {
        ConfirmKind::DeleteProject(name) => (
            "删除工程",
            format!("确定删除单文件工程「{name}」吗？\n只会删除选中的 .emprojects；不会删除目录、素材或外部 .rgpj。\n此操作不可撤销。"),
            "确认删除",
            true,
        ),
        ConfirmKind::OverwriteProject(name) => (
            "覆盖工程",
            format!("确定覆盖工程「{name}」吗？\n被覆盖的旧版本可在「历史记录 → 自动恢复点」中恢复为副本；覆盖本身不可撤销。"),
            "确认覆盖",
            true,
        ),
        ConfirmKind::DiscardChanges => (
            "新建工程",
            "开始新工程将离开当前编辑。\n当前未保存的修改会被丢弃（原生端不会替你自动保存到原工程）。".to_string(),
            "继续新建",
            false,
        ),
    };
    let kind2 = kind.clone();
    modal_window(ctx, t, "mw-confirm", title, 440.0, 230.0, |ui, content| {
        let clip = content;
        let x0 = content.left() + 20.0;
        let cw = content.width() - 40.0;
        let h = widgets::draw_wrapped(ui, clip, Pos2::new(x0, content.top() + 18.0), cw, &msg, t.f(2), t.fg1, 22.0);
        let _ = h;
        let fy = content.bottom() - 44.0;
        let cancel = Rect::from_min_size(Pos2::new(content.right() - 204.0, fy), Vec2::new(86.0, 28.0));
        let ok = Rect::from_min_size(Pos2::new(content.right() - 108.0, fy), Vec2::new(92.0, 28.0));
        let mut close = false;
        if widgets::button(ui, "confirm-cancel", cancel, "取消", BtnStyle::Ghost, t, true).clicked() {
            close = true;
        }
        if widgets::button(ui, "confirm-ok", ok, ok_label, if danger { BtnStyle::Danger } else { BtnStyle::Primary }, t, true).clicked() {
            close = true;
            match kind2 {
                ConfirmKind::DeleteProject(name) => st.delete_project(&name),
                ConfirmKind::OverwriteProject(name) => st.open_project(&name),
                ConfirmKind::DiscardChanges => st.new_blank_project(),
            }
        }
        close
    })
}
