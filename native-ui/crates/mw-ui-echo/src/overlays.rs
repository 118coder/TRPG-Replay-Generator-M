//! 覆盖层：右下角 Toast（错误 5.2s / 警告 3.8s / 成功 2.6s，去重，最多 5，悬停暂停）与右键菜单（边缘翻转 + Esc 关闭）。

use crate::uistate::EchoUi;
use crate::widgets::{self, Icon};
use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, Vec2};
use mw_ui_core::state::{AppState, CtxCommand, ToastLevel};
use mw_ui_core::tokens::Tokens;

pub fn draw_toasts(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, t: &Tokens) {
    let items: Vec<_> = st.toasts.items().to_vec();
    let screen = ctx.screen_rect();
    let w = 328.0_f32.min((screen.width() - 24.0).max(160.0));
    let text_w = w - 46.0;
    let now = st.now;
    let mut y = screen.bottom() - t.status_h - 12.0;
    let mut hovered: Option<u64> = None;
    let mut dismiss: Option<u64> = None;

    for toast in items.iter().rev() {
        let color = level_color(toast.level, t);
        let galley = ctx.fonts(|f| f.layout(toast.text.clone(), FontId::proportional(t.f(2)), color, text_w));
        let body_h = galley.size().y.max(18.0);
        let h = (body_h + 22.0).max(40.0);
        let pos = Pos2::new(screen.right() - w - 12.0, y - h);
        if pos.y < 48.0 {
            break;
        }
        let toast_id = toast.id;
        let remaining = st.toasts.remaining(toast, now);
        let ttl = toast.ttl.max(0.001);
        let rect_screen = Rect::from_min_size(pos, Vec2::new(w, h));
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let is_hovered = pointer.map(|p| rect_screen.contains(p)).unwrap_or(false);
        if is_hovered {
            hovered = Some(toast_id);
        }
        let text_color = t.fg1;
        egui::Area::new(Id::new(("mw-toast", toast_id)))
            .order(mw_ui_core::layer::Layer::Toast.order())
            .fixed_pos(pos)
            .interactable(true)
            .show(ctx, |ui| {
                let o = ui.max_rect().min;
                let local = Rect::from_min_size(o, Vec2::new(w, h));
                // 本体 pointer-events: none：不 allocate_rect 抢占底层点击，悬停暂停由外层矩形几何判断
                let p = ui.painter().clone();
                let radius = t.r(2) + 2.0;
                // 背景
                if !ui.is_rect_visible(local) {
                    return;
                }
                p.rect_filled(local, egui::Rounding::same(radius), t.bg_raised);
                p.rect_filled(Rect::from_min_size(o + Vec2::new(0.0, 0.0), Vec2::new(4.0, h)), egui::Rounding::same(0.0), color);
                p.rect_stroke(local.shrink(0.5), egui::Rounding::same(radius), Stroke::new(1.0, if is_hovered { color } else { t.line2 }));
                // 级别圆点
                p.circle_filled(o + Vec2::new(20.0, 19.0), 4.0, color);
                // 文本
                p.galley(o + Vec2::new(32.0, 11.0), galley, text_color);
                // 关闭按钮（仅 × 与操作按钮可点；本体不拦截点击）
                let close_local = Rect::from_min_size(o + Vec2::new(w - 30.0, 8.0), Vec2::splat(22.0));
                let resp = ui.interact(close_local, Id::new(("mw-toast-close", toast_id)), Sense::click());
                if resp.hovered() {
                    p.rect_filled(close_local, egui::Rounding::same(3.0), t.hover);
                }
                widgets::draw_icon(&p.with_clip_rect(close_local), Rect::from_center_size(close_local.center(), Vec2::splat(12.0)), Icon::Close, if resp.hovered() { t.fg1 } else { t.fg2 });
                if resp.clicked() {
                    ui.memory_mut(|m| m.data.insert_temp(Id::new("mw-toast-dismiss"), toast_id));
                }
                // 剩余时间条
                let frac = (remaining / ttl).clamp(0.0, 1.0);
                p.rect_filled(Rect::from_min_size(o + Vec2::new(4.0, h - 2.5), Vec2::new(((w - 4.0) as f32) * frac as f32, 2.5)), 0.0, mw_ui_core::tokens::alpha(color, 70.0));
            });
        y -= h + 6.0;
    }
    let clicked_dismiss = ctx.memory(|m| m.data.get_temp::<u64>(Id::new("mw-toast-dismiss")));
    if let Some(id) = clicked_dismiss {
        dismiss = Some(id);
        ctx.memory_mut(|m| m.data.remove::<u64>(Id::new("mw-toast-dismiss")));
    }
    if es.toast_hover != hovered {
        st.toasts.set_hovered(hovered, now);
        es.toast_hover = hovered;
    }
    if let Some(id) = dismiss {
        st.toasts.dismiss(id);
    }
    if !items.is_empty() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

fn level_color(level: ToastLevel, t: &Tokens) -> Color32 {
    match level {
        ToastLevel::Error => t.danger_solid,
        ToastLevel::Warn => t.warn,
        ToastLevel::Success => t.ok,
        ToastLevel::Info => t.accent,
    }
}

/// 右键菜单：先按未缩放尺寸测量再钳到视口内（边缘翻转），Esc / 点击外部关闭。
pub fn draw_ctx_menu(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi, t: &Tokens) {
    let Some(menu) = st.ctx_menu.clone() else { return };
    let screen = ctx.screen_rect();
    let now = ctx.input(|i| i.time);
    if now - es.ctx_opened_at < 0.02 {
        ctx.request_repaint();
        return;
    }
    let menu_w = 196.0;
    let item_h = 28.0;
    let pad = 5.0;
    let menu_h = menu.items.len() as f32 * item_h + pad * 2.0;
    let pos = Pos2::new(
        menu.pos[0].min(screen.right() - menu_w - 6.0).max(screen.left() + 6.0),
        menu.pos[1].min(screen.bottom() - menu_h - 6.0).max(screen.top() + 6.0),
    );
    let mut chosen: Option<CtxCommand> = None;
    let mut close = false;
    egui::Area::new(Id::new("mw-ctx-menu"))
        .order(mw_ui_core::layer::Layer::Ctx.order())
        .fixed_pos(pos)
        .interactable(true)
        .show(ctx, |ui| {
            let o = ui.max_rect().min;
            let local = Rect::from_min_size(o, Vec2::new(menu_w, menu_h));
            ui.allocate_rect(local, Sense::hover());
            let p = ui.painter().clone();
            p.rect_filled(local, egui::Rounding::same(t.r(2) + 1.0), t.bg_raised);
            p.rect_stroke(local.shrink(0.5), egui::Rounding::same(t.r(2) + 1.0), Stroke::new(1.0, t.line2));
            for (i, item) in menu.items.iter().enumerate() {
                let r = Rect::from_min_size(o + Vec2::new(pad, pad + i as f32 * item_h), Vec2::new(menu_w - pad * 2.0, item_h - 2.0));
                let resp = ui.interact(r, Id::new(("mw-ctx-item", i)), if item.enabled { Sense::click() } else { Sense::hover() });
                if item.enabled && resp.hovered() {
                    p.rect_filled(r, egui::Rounding::same(t.r(1)), t.hover);
                }
                widgets::draw_text(ui, local, Rect::from_min_max(Pos2::new(r.left() + 10.0, r.top()), Pos2::new(r.right() - 6.0, r.bottom())), &item.label, t.f(2), if item.enabled { t.fg1 } else { t.fg_disabled }, Align2::LEFT_CENTER);
                if item.enabled && resp.clicked() {
                    chosen = Some(item.command.clone());
                }
            }
        });
    let any_click = ctx.input(|i| i.pointer.any_click());
    let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if let Some(cmd) = chosen {
        close = true;
        execute_ctx(st, es, ctx, cmd);
    } else if esc || any_click {
        close = true;
    }
    if close {
        st.ctx_menu = None;
    }
}

fn execute_ctx(st: &mut AppState, es: &mut EchoUi, ctx: &egui::Context, cmd: CtxCommand) {
    match cmd {
        CtxCommand::InsertLine => crate::normal::insert_after_selection(st, "[旁白]:新台词"),
        CtxCommand::AddFx => crate::normal::insert_after_selection(st, "<fx:fx.shake>:time=(0,24),amount=(16,16)"),
        CtxCommand::FindInScript => {
            st.show_search = true;
            es.code_mode = false;
        }
        CtxCommand::ToggleLineEnabled => {
            toggle_line_hidden(st);
        }
        CtxCommand::CopyLine => {
            let line = st.rgl.lines().nth(st.selection_line).unwrap_or("").to_string();
            ctx.copy_text(line.clone());
            st.toast(mw_ui_core::state::ToastLevel::Success, &format!("已复制第 {} 行到剪贴板", st.selection_line + 1));
        }
        CtxCommand::DeleteLine => crate::normal::delete_selected_line(st),
        CtxCommand::OpenSettings => {
            st.settings_page = mw_ui_core::state::SettingsPage::Theme;
            st.modal = Some(mw_ui_core::state::Modal::Settings(mw_ui_core::state::SettingsPage::Theme));
        }
        CtxCommand::Close => {}
    }
}

/// 切换当前选中行的 `hidden` 覆盖（写入 `doc.overrides.lines.<行号>.hidden`，保留其他字段，不静默改数据）。
fn toggle_line_hidden(st: &mut AppState) {
    let line1 = st.selection_line + 1;
    let Some(doc) = st.doc_raw.as_mut() else {
        st.toast(ToastLevel::Info, "请先打开工程后再修改行状态");
        return;
    };
    if !doc.get("overrides").map(|o| o.is_object()).unwrap_or(false) {
        doc["overrides"] = serde_json::json!({ "lines": {} });
    }
    if !doc["overrides"].get("lines").map(|o| o.is_object()).unwrap_or(false) {
        doc["overrides"]["lines"] = serde_json::json!({});
    }
    let key = line1.to_string();
    let cur = doc["overrides"]["lines"].get(&key).and_then(|v| v.get("hidden")).and_then(|h| h.as_bool()).unwrap_or(false);
    if doc["overrides"]["lines"].get(&key).is_none() {
        doc["overrides"]["lines"][&key] = serde_json::json!({});
    }
    doc["overrides"]["lines"][&key]["hidden"] = serde_json::Value::Bool(!cur);
    st.mark_dirty();
    st.compile_now();
    st.toast(ToastLevel::Info, &if cur { format!("已恢复第 {} 行", line1) } else { format!("已隐藏第 {} 行", line1) });
}
