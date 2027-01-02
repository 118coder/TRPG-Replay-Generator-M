//! 演出台（复刻 Web `#composer` / `js/features/composer/stage-hub.js` / `css/components/composer.css`）：
//! 顶部 44px 头（4 页签 + 名称输入 + 草稿态 + 时长 + 新建与工具下拉 / 保存模板 / 应用到剧本）。
//! Hub 首页 + 编辑容器（tab1）+ 模板总览（tab2，60 内置 + 我的模板）+ 演出编辑（tab3，AE 合成工作台）。

use crate::svgicon;
use crate::uistate::EchoUi;
use crate::widgets::{self, BtnStyle, Icon};
use egui::{Align2, Color32, Key, Modifiers, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;

#[path = "composer_data.rs"]
pub mod composer_data;
#[path = "composer_keyframes.rs"]
pub mod composer_keyframes;
#[path = "composer_color.rs"]
pub mod composer_color;
#[path = "composer_model.rs"]
pub mod composer_model;
#[path = "composer_rack.rs"]
pub mod composer_rack;
#[path = "composer_stage.rs"]
pub mod composer_stage;
#[path = "composer_tpls.rs"]
pub mod composer_tpls;

pub use composer_model::compose_persist;
use composer_model::{insert_rgl_lines, CompLocal};

const TABS: [&str; 4] = ["演出台首页", "编辑容器", "模板总览", "演出编辑"];
const HEAD_H: f32 = 44.0;

pub fn draw(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi) {
    let area = ui.max_rect();
    let clip = ui.clip_rect();
    ui.painter().with_clip_rect(clip).rect_filled(area, 0.0, t.bg_app);

    let mut local: CompLocal = widgets::load_state(ui, "composer_local", CompLocal::default);
    drain_compose_loads(ui, st, es, &mut local);
    handle_shortcuts(ui, st, es, &mut local);
    if es.stage_title_buf.is_empty() {
        es.stage_title_buf = "未命名演出".to_string();
    }
    if es.stage_duration_buf.is_empty() {
        es.stage_duration_buf = "5.00".to_string();
    }
    composer_model::sync_duration(&mut local, &mut es.stage_duration_buf, &es.stage_title_buf);
    // 打开 / 切换工程 / 切到 compose 行时自动从剧本 <compose> 行还原图层与曲线
    auto_load_compose_for_selection(ui, st, es, &mut local);
    if es.composer_tab == 3 {
        local.link_line = composer_model::linked_line_of(st);
    }

    if let Some(d) = ui.ctx().data_mut(|d| d.remove_temp::<String>(egui::Id::new("cm-applied-dur"))) {
        es.stage_duration_buf = d.clone();
        local.comp_dur = d;
    }
    draw_head(ui, st, t, es, &mut local, area);
    let rack_top = if es.composer_tab == 3 { area.top() + HEAD_H } else { area.top() + HEAD_H };
    let rack = Rect::from_min_max(Pos2::new(area.left(), rack_top), area.max);
    ui.painter().with_clip_rect(clip).rect_filled(rack, 0.0, t.line1);

    match es.composer_tab {
        0 => hub(ui, st, t, es, &mut local, rack),
        1 => composer_rack::draw_rack(ui, st, t, es, &mut local, rack),
        2 => composer_tpls::draw_templates(ui, st, t, es, &mut local, rack),
        _ => composer_stage::draw_edit(ui, st, t, es, &mut local, rack),
    }

    // 打开模板进入编辑（从模板卡「打开编辑」传来）
    let open_payload = ui.ctx().data_mut(|d| {
        let line = d.remove_temp::<String>(egui::Id::new("cm-tpl-open-line-str"));
        let name = d.remove_temp::<String>(egui::Id::new("cm-tpl-open-name-str"));
        line.zip(name)
    });
    if let Some((line, name)) = open_payload {
        open_line_into_draft(&mut local, es, &line, &name);
        es.composer_tab = 3;
    }

    // 下拉菜单与弹窗
    if local.more_open {
        draw_more_menu(ui, st, t, es, &mut local, area);
    }
    if local.new_comp_open {
        draw_new_comp_modal(ui, st, t, es, &mut local);
    }
    if local.comp_settings_open {
        draw_comp_settings_modal(ui, st, t, &mut local);
    }
    widgets::save_state(ui, "composer_local", local.clone());
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mw-echo-composer-mirror"), local));
}

fn handle_shortcuts(ui: &mut Ui, st: &mut AppState, es: &mut EchoUi, local: &mut CompLocal) {
    // 通过 i.raw.events 读取未删减事件（全局 handle_keys 先于本模块消费 Ctrl+K 并弹占位 toast）
    let events = ui.ctx().input(|i| i.raw.events.clone());
    let in_input = ui.ctx().wants_keyboard_input();
    for ev in events {
        if let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = ev {
            // 录制中按 Esc 优先收尾并精简（即使输入框聚焦，对齐 Web composer-keys.js）。
            if key == Key::Escape && local.rec.is_some() {
                composer_keyframes::end_rec(local, st);
            }
            if modifiers.ctrl && key == Key::Enter && es.composer_tab == 3 {
                apply_draft_to_script(st, local, es);
            } else if modifiers.command && key == Key::K {
                local.comp_settings_open = !local.comp_settings_open;
                local.more_open = false;
                local.comp_dur = es.stage_duration_buf.clone();
                if local.comp_settings_open {
                    st.toast(ToastLevel::Info, "已打开合成设置（Ctrl+K）");
                }
            } else if !in_input && modifiers == Modifiers::NONE {
                let m = match key {
                    Key::V => Some(0),
                    Key::H => Some(1),
                    Key::Z => Some(2),
                    Key::W => Some(3),
                    Key::Y => Some(4),
                    Key::G => Some(5),
                    _ => None,
                };
                if let Some(mi) = m {
                    if es.composer_tab == 3 || key == Key::V {
                        local.tool = mi;
                        if es.composer_tab == 3 {
                            es.composer_tab = 3;
                        }
                    }
                }
                if key == Key::Escape {
                    local.more_open = false;
                    local.new_comp_open = false;
                    local.comp_settings_open = false;
                }
            }
        }
    }
}

fn draw_head(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut CompLocal, area: Rect) {
    let clip = ui.clip_rect();
    let head = Rect::from_min_size(area.min, Vec2::new(area.width(), HEAD_H));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(head, 0.0, t.bg_app);
        widgets::hline(ui, clip, head.bottom() - 0.5, head.left(), head.right(), t.line1);
    }
    let hcy = head.center().y;
    let mut x = head.left() + 12.0;
    for (i, label) in TABS.iter().enumerate() {
        let tw = widgets::text_width(ui, label, 13.0);
        let w = tw + 20.0;
        let r = Rect::from_min_size(Pos2::new(x, hcy - 15.0), Vec2::new(w, 30.0));
        x += w + 2.0;
        let active = es.composer_tab == i;
        let resp = ui.interact(r, ui.id().with(("stage-tab", i)), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        if active {
            p.rect_filled(r, 2.0, t.accent_soft);
            widgets::draw_bold(ui, clip, r, label, 13.0, t.accent_ink, Align2::CENTER_CENTER);
        } else {
            if resp.hovered() {
                p.rect_filled(r, 2.0, t.hover);
            }
            widgets::draw_text(ui, clip, r, label, 13.0, t.fg2, Align2::CENTER_CENTER);
        }
        if resp.clicked() {
            if local.rec.is_some() {
                composer_keyframes::end_rec(local, st);
            }
            es.composer_tab = i;
            local.more_open = false;
        }
    }
    // 名称输入（Web 坐标 x=383 => 页面局部 x=333）
    {
        if es.stage_title_rev != st.text_revision && es.stage_title_buf.is_empty() {
            es.stage_title_buf = "未命名演出".to_string();
            es.stage_title_rev = st.text_revision;
        }
        let r = Rect::from_min_size(Pos2::new(head.left() + 333.0, hcy - 14.0), Vec2::new(237.0, 28.0));
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(r, 0.0, t.bg_sunken);
        p.rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.0, t.line1));
        let inner = r.shrink2(Vec2::new(8.0, 3.0));
        let resp = widgets::hosted(ui, inner, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut es.stage_title_buf)
                    .id(egui::Id::new("stage-title"))
                    .frame(false)
                    .font(widgets::font(13.0))
                    .text_color(t.fg1)
                    .margin(egui::Margin::symmetric(0.0, 1.0))
                    .desired_width(inner.width()),
            )
        });
        if resp.changed() {
            local.dirty = true;
        }
    }
    // 草稿态 / 有修改
    {
        let p = ui.painter().with_clip_rect(clip);
        p.circle_filled(Pos2::new(head.left() + 588.0, hcy), 3.0, if local.dirty { t.accent_ink } else { t.fg2 });
        let lbl = if local.dirty { "有修改" } else { "草稿" };
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(head.left() + 596.0, hcy - 9.0), Vec2::new(50.0, 18.0)), lbl, 12.0, t.fg2, Align2::LEFT_CENTER);
    }
    // 时钟 + 时长输入 + 秒
    {
        let p = ui.painter().with_clip_rect(clip);
        let cx = head.left() + 630.0;
        svgicon::draw(&p, Rect::from_min_size(Pos2::new(cx, hcy - 8.0), Vec2::splat(16.0)), "clock", t.fg2, 1.6);
        let r = Rect::from_min_size(Pos2::new(head.left() + 652.0, hcy - 13.5), Vec2::new(70.0, 27.0));
        p.rect_filled(r, 0.0, t.bg_raised);
        p.rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.0, t.line1));
        let inner = r.shrink2(Vec2::new(8.0, 3.0));
        let resp = widgets::hosted(ui, inner, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut es.stage_duration_buf)
                    .id(egui::Id::new("stage-duration"))
                    .frame(false)
                    .font(widgets::font(13.0))
                    .text_color(t.fg1)
                    .margin(egui::Margin::symmetric(0.0, 1.0))
                    .desired_width(inner.width()),
            )
        });
        if resp.changed() {
            local.comp_dur = es.stage_duration_buf.clone();
        }
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(head.left() + 730.0, hcy - 9.0), Vec2::new(20.0, 18.0)), "秒", 13.0, t.fg1, Align2::LEFT_CENTER);
    }
    // 右侧三个按钮：新建与工具 ▾ / [save图标]保存模板 / [send图标]应用到剧本
    draw_head_actions(ui, st, t, es, local, head, hcy);
}

fn draw_head_actions(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut CompLocal, head: Rect, hcy: f32) {
    let clip = ui.clip_rect();
    let right = head.right() - 12.0;
    let apply_r = Rect::from_min_size(Pos2::new(right - 105.0, hcy - 14.5), Vec2::new(105.0, 29.0));
    let save_r = Rect::from_min_size(Pos2::new(apply_r.left() - 8.0 - 92.0, hcy - 14.5), Vec2::new(92.0, 29.0));
    let more_r = Rect::from_min_size(Pos2::new(save_r.left() - 8.0 - 97.0, hcy - 14.5), Vec2::new(97.0, 29.0));

    let r_more = ui.interact(more_r, ui.id().with("stage-more"), Sense::click());
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(more_r, 0.0, if r_more.hovered() || local.more_open { t.hover } else { t.bg_sunken });
    widgets::draw_text(ui, clip, Rect::from_min_max(more_r.min, Pos2::new(more_r.right() - 22.0, more_r.bottom())), "新建与工具", 13.0, t.fg1, Align2::CENTER_CENTER);
    svgicon::draw(&p, Rect::from_center_size(Pos2::new(more_r.right() - 15.0, more_r.center().y + 1.0), Vec2::splat(11.0)), "chevron-down", t.fg2, 1.6);
    if r_more.clicked() {
        local.more_open = !local.more_open;
    }

    let r_save = ui.interact(save_r, ui.id().with("stage-save"), Sense::click());
    p.rect_filled(save_r, 0.0, if r_save.hovered() { t.hover } else { t.bg_sunken });
    svgicon::draw(&p, Rect::from_center_size(Pos2::new(save_r.left() + 17.0, save_r.center().y), Vec2::splat(14.0)), "save", t.fg2, 1.6);
    widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(save_r.left() + 26.0, save_r.top()), Pos2::new(save_r.right() - 4.0, save_r.bottom())), "保存模板", 13.0, t.fg1, Align2::CENTER_CENTER);
    if r_save.clicked() {
        if local.rec.is_some() {
            composer_keyframes::end_rec(local, st);
        }
        composer_tpls::save_current_template(st, local, es);
        local.more_open = false;
    }

    let r_apply = ui.interact(apply_r, ui.id().with("stage-apply"), Sense::click());
    p.rect_filled(apply_r, 0.0, if r_apply.hovered() { t.solid_hover } else { t.solid });
    svgicon::draw(&p, Rect::from_center_size(Pos2::new(apply_r.left() + 20.0, apply_r.center().y), Vec2::splat(14.0)), "send", t.fg_on_accent, 1.6);
    widgets::draw_bold(ui, clip, Rect::from_min_max(Pos2::new(apply_r.left() + 31.0, apply_r.top()), Pos2::new(apply_r.right() - 6.0, apply_r.bottom())), "应用到剧本", 13.0, t.fg_on_accent, Align2::CENTER_CENTER);
    if r_apply.clicked() {
        if local.rec.is_some() {
            composer_keyframes::end_rec(local, st);
        }
        local.more_open = false;
        apply_draft_to_script(st, local, es);
    }
}

pub fn apply_draft_to_script(st: &mut AppState, local: &mut CompLocal, es: &EchoUi) {
    let dur = composer_model::duration_sec(&es.stage_duration_buf);
    let name = if es.stage_title_buf.trim().is_empty() { "未命名演出" } else { es.stage_title_buf.trim() };
    let line = compose_persist::encode_compose_line(&local.layers, name, dur);
    let after = st.selection_line;
    if insert_rgl_lines(st, &line, after, "应用演出到剧本") {
        local.link_line = after + 1;
        st.select_line(after);
        local.saved_snapshot = format!("{}|{:.2}", es.stage_title_buf, dur);
        local.dirty = false;
        st.compile_now();
        let errs = st.diagnostics.iter().filter(|d| d.severity == "error").count();
        if errs == 0 {
            st.toast(ToastLevel::Success, &format!("已把「{}」写进剧本第 {} 行之后（编译通过）", name, local.link_line));
        } else {
            st.toast(ToastLevel::Warn, &format!("已写进剧本，但编译有 {} 个错误", errs));
        }
    } else {
        st.toast(ToastLevel::Warn, "当前没有打开的工程，无法应用到剧本");
    }
}

fn drain_compose_loads(ui: &Ui, _st: &mut AppState, es: &mut EchoUi, local: &mut CompLocal) -> bool {
    if let Some((layers, name, dur, link_line)) = compose_persist::take_pending_compose_load() {
        local.layers = layers;
        local.sel_layer = 0;
        local.head_sec = 0.0;
        local.next_layer_id = local.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        local.on_stage = vec![true; local.layers.len()];
        local.link_line = link_line;
        local.dirty = false;
        es.stage_title_buf = name.clone();
        es.stage_duration_buf = format!("{:.2}", dur);
        local.comp_dur = format!("{:.2}", dur);
        local.saved_snapshot = format!("{}|{:.2}", name, dur);
        let sig = format!("{:.3}:{:.3}:{}", es.stage_duration_buf, 0.0, link_line);
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cm-compose-autoload-sig"), sig));
        return true;
    }
    false
}

fn auto_load_compose_for_selection(ui: &Ui, st: &mut AppState, es: &mut EchoUi, local: &mut CompLocal) {
    let total = st.rgl.lines().count();
    if total == 0 { return; }
    let sel = st.selection_line.min(total - 1);
    let raw = st.rgl.lines().nth(sel).unwrap_or("").trim_start().to_string();
    let line_is_compose = raw.starts_with("<compose>:");
    let prev_tab = ui.ctx().data_mut(|d| d.get_temp::<usize>(egui::Id::new("cm-prev-tab"))).unwrap_or(es.composer_tab);
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cm-prev-tab"), es.composer_tab));
    let entered_stage = prev_tab != 3 && es.composer_tab == 3;
    if line_is_compose && (entered_stage || es.composer_tab == 3 || st.text_revision != local_saved_rev(ui, st.text_revision)) {
        let sig = format!("{}:{}", st.text_revision, sel);
        let last_sig = ui.ctx().data_mut(|d| d.get_temp::<String>(egui::Id::new("cm-compose-autoload-sig")));
        if last_sig.as_deref() != Some(sig.as_str()) {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cm-compose-autoload-sig"), sig.clone()));
            if compose_persist::load_compose_at_line(st, sel + 1) {
                let _ = drain_compose_loads(ui, st, es, local);
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cm-compose-autoload-sig"), sig));
            }
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cm-saved-text-rev"), st.text_revision));
}

fn local_saved_rev(ui: &Ui, cur: u64) -> u64 {
    ui.ctx().data_mut(|d| d.get_temp::<u64>(egui::Id::new("cm-saved-text-rev")).unwrap_or(cur))
}

fn hub(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut CompLocal, rack: Rect) {
    let clip = ui.clip_rect();
    let hub_w = 1052.0f32.min(rack.width() - 44.0);
    let hub = Rect::from_min_size(Pos2::new(rack.center().x - hub_w / 2.0, rack.top()), Vec2::new(hub_w, 473.0));
    ui.painter().with_clip_rect(clip).rect_filled(hub, 0.0, t.bg_app);
    let ix = hub.left() + 20.0;
    let iw = hub.width() - 40.0;
    let mut y = hub.top() + 44.0;

    // Hero：绿色四角星 sparkle #1d7021（Web 实测 heroSvg 为深绿图标）
    {
        let p = ui.painter().with_clip_rect(clip);
        svgicon::draw(&p, Rect::from_min_size(Pos2::new(ix, y + 3.0), Vec2::splat(20.0)), "sparkle", Color32::from_rgb(0x1d, 0x70, 0x21), 1.8);
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(ix + 28.0, y), Vec2::new(200.0, 25.0)), "演出台", 20.0, t.fg1, Align2::LEFT_CENTER);
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(ix, y + 30.0), Vec2::new(iw, 17.0)), "先安排角色和场景，再到时间轴上编排动作。应用后才会写进剧本。", 12.0, t.fg2, Align2::LEFT_CENTER);
        y += 65.0;
    }
    // 继续编辑横条 72 高（蓝色方块内 film 场记板图标）
    {
        let r = Rect::from_min_size(Pos2::new(ix, y), Vec2::new(iw, 72.0));
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(r, 2.0, t.accent_soft);
        p.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, t.accent_line));
        let ico = Rect::from_min_size(Pos2::new(r.left() + 19.0, r.top() + 17.0), Vec2::splat(38.0));
        p.rect_filled(ico, 2.0, t.solid);
        svgicon::draw(&p, Rect::from_center_size(ico.center(), Vec2::splat(20.0)), "film", t.fg_on_accent, 1.7);
        let tx = ico.right() + 14.0;
        let title = format!("继续编辑「{}」", es.stage_title_buf);
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(tx, r.top() + 18.0), Vec2::new(260.0, 19.0)), &title, 13.0, t.fg1, Align2::LEFT_CENTER);
        let tw = widgets::text_width(ui, &title, 13.0);
        let badge = Rect::from_min_size(Pos2::new(tx + tw + 8.0, r.top() + 18.0), Vec2::new(36.0, 19.0));
        p.rect_filled(badge, 9.5, t.bg_app);
        p.rect_stroke(badge.shrink(0.5), 9.5, Stroke::new(1.0, t.line1));
        widgets::draw_text(ui, clip, badge, if local.dirty { "有修改" } else { "草稿" }, 10.0, t.fg2, Align2::CENTER_CENTER);
        let dur = composer_model::duration_sec(&es.stage_duration_buf);
        let sub = format!("{:.2} 秒 · {} 个图层 · 停在第 {:.0} 帧", dur, local.layers.len(), local.head_sec * st.fps() as f32);
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(tx, r.top() + 39.0), Vec2::new(320.0, 16.0)), &sub, 11.0, t.fg2, Align2::LEFT_CENTER);
        let br = Rect::from_min_size(Pos2::new(r.right() - 18.0 - 102.0, r.top() + 20.0), Vec2::new(102.0, 32.0));
        let resp = ui.interact(br, ui.id().with("stage-continue"), Sense::click());
        p.rect_filled(br, 0.0, if resp.hovered() { t.solid_hover } else { t.solid });
        svgicon::draw(&p, Rect::from_min_size(Pos2::new(br.left() + 14.0, br.center().y - 7.0), Vec2::splat(14.0)), "play", t.fg_on_accent, 1.7);
        widgets::draw_bold(ui, clip, Rect::from_min_max(Pos2::new(br.left() + 34.0, br.top()), Pos2::new(br.right() - 8.0, br.bottom())), "继续编辑", 13.0, t.fg_on_accent, Align2::LEFT_CENTER);
        if resp.clicked() {
            es.composer_tab = 3;
        }
        y += 90.0;
    }
    // 3 张入口卡（328×173，间距 14）
    {
        let cw = (iw - 28.0) / 3.0;
        let total_tpl = 60 + local.mine.len();
        let mine_stat = format!("60 个模板 · 我的 {} 个", local.mine.len());
        let on_n = local.layers.iter().filter(|l| l.visible).count();
        let container_stat = format!("{} 个容器 · {} 个已上场", local.layers.len(), on_n);
        let cards = [
            ("new", "新建演出项目", "从空白时间轴开始。设置名称和时长，画幅跟随当前工程。", "", "plus"),
            ("container", "编辑容器", "安排谁上场，替换立绘、背景、文字和视频。", container_stat.as_str(), "boxes"),
            ("tpl", "模板总览", "从现有动作开始，或找回这份剧本中用过的演出。", mine_stat.as_str(), "layers"),
        ];
        let _ = total_tpl;
        for (i, (id, title, desc, stat, icon_name)) in cards.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(ix + i as f32 * (cw + 14.0), y), Vec2::new(cw, 173.0));
            let resp = ui.interact(r, ui.id().with(("stage-card", *id)), Sense::click());
            let primary = i == 0;
            let p = ui.painter().with_clip_rect(clip);
            let edge = if primary { t.accent_line } else if resp.hovered() { t.line2 } else { t.line1 };
            p.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, edge));
            if resp.hovered() {
                p.rect_filled(r.shrink(1.0), 2.0, t.hover);
            }
            let cx = r.left() + 21.0;
            let ico = Rect::from_min_size(Pos2::new(cx, r.top() + 21.0), Vec2::splat(40.0));
            if primary {
                p.rect_filled(ico, 2.0, t.solid);
                svgicon::draw(&p, Rect::from_center_size(ico.center(), Vec2::splat(20.0)), "plus", t.fg_on_accent, 2.0);
            } else {
                p.rect_filled(ico, 2.0, t.bg_sunken);
                svgicon::draw(&p, Rect::from_center_size(ico.center(), Vec2::splat(20.0)), icon_name, t.accent_ink, 1.7);
            }
            widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(cx, r.top() + 71.0), Vec2::new(cw - 42.0, 23.0)), title, 16.0, t.fg1, Align2::LEFT_CENTER);
            let single_line = *id != "new";
            let desc_h = if single_line {
                widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(cx, r.top() + 105.0), Vec2::new(cw - 40.0, 21.0)), desc, 12.5, t.fg2, Align2::LEFT_CENTER);
                21.0
            } else {
                widgets::draw_wrapped(ui, clip, Pos2::new(cx, r.top() + 105.0), cw - 42.0, desc, 13.0, t.fg2, 21.5)
            };
            if !stat.is_empty() {
                let sy = r.top() + 136.0 + if desc_h > 30.0 { 22.0 } else { 0.0 };
                widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(cx, sy), Vec2::new(cw - 42.0, 16.0)), stat, 11.0, t.accent_ink, Align2::LEFT_CENTER);
            }
            if resp.clicked() {
                match *id {
                    "new" => {
                        local.new_comp_open = true;
                    }
                    "container" => es.composer_tab = 1,
                    _ => es.composer_tab = 2,
                }
            }
        }
        y += 191.0;
    }
    // 快速开始 55 高
    {
        let r = Rect::from_min_size(Pos2::new(ix, y), Vec2::new(iw, 55.0));
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(r, 2.0, t.bg_app);
        p.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(r.left() + 17.0, r.center().y - 8.0), Vec2::new(50.0, 16.0)), "快速开始", 11.0, t.fg2, Align2::LEFT_CENTER);
        let mut bx = r.left() + 69.0;
        for (label, w, id, title_tpl) in [
            ("5 秒空白", 71.0, "blank5", ""),
            ("双人立绘互动", 98.0, "duo", "双人立绘互动"),
            ("震屏与闪光", 86.0, "fx", "震屏与闪光"),
            ("战斗剧本", 74.0, "battle", "战斗剧本"),
        ] {
            let br = Rect::from_min_size(Pos2::new(bx, r.center().y - 14.5), Vec2::new(w, 29.0));
            bx += w + 8.0;
            let resp = ui.interact(br, ui.id().with(("stage-quick", id)), Sense::click());
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(br, 0.0, if resp.hovered() { t.hover } else { t.bg_app });
            p.rect_stroke(br.shrink(0.5), 0.0, Stroke::new(1.0, if resp.hovered() { t.line2 } else { t.line1 }));
            widgets::draw_text(ui, clip, br, label, 12.0, t.fg1, Align2::CENTER_CENTER);
            if resp.clicked() {
                if id == "battle" {
                    st.switch_mode(mw_ui_core::state::Mode::Battle);
                } else {
                    start_preset_draft(local, es, title_tpl, id);
                    st.toast(ToastLevel::Success, &format!("已按「{}」新建演出草稿", label));
                }
            }
        }
    }
}

fn start_preset_draft(local: &mut CompLocal, es: &mut EchoUi, title_tpl: &str, id: &str) {
    local.layers = vec![composer_model::StageLayer::scene_container()];
    local.sel_layer = 0;
    local.head_sec = 0.0;
    es.stage_duration_buf = "5.00".into();
    es.stage_title_buf = if title_tpl.is_empty() { "未命名演出".into() } else { title_tpl.to_string() };
    if id == "duo" {
        es.stage_title_buf = "双人立绘互动".into();
        let mut a = composer_model::StageLayer { id: 2, name: "小白".into(), kind: "角色".into(), src: "bai-normal".into(), x: -260.0, ..composer_model::StageLayer::scene_container() };
        a.scale = 1.0;
        let b = composer_model::StageLayer { id: 3, name: "小黑".into(), kind: "角色".into(), src: "hei-normal".into(), x: 260.0, ..composer_model::StageLayer::scene_container() };
        local.layers.push(a);
        local.layers.push(b);
        local.sel_layer = 1;
    } else if id == "fx" {
        es.stage_title_buf = "震屏与闪光".into();
        let mut fx_l = composer_model::StageLayer { id: 2, name: "震屏".into(), kind: "效果".into(), src: "fx.shake".into(), fx: "fx.shake".into(), ..composer_model::StageLayer::scene_container() };
        fx_l.end = 1.5;
        let mut fl = composer_model::StageLayer { id: 3, name: "白闪".into(), kind: "效果".into(), src: "fx.flash".into(), fx: "fx.flash".into(), ..composer_model::StageLayer::scene_container() };
        fl.end = 0.8;
        local.layers.push(fx_l);
        local.layers.push(fl);
    }
    local.dirty = true;
    local.saved_snapshot = String::new();
    es.composer_tab = 3;
}

fn draw_more_menu(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut CompLocal, area: Rect) {
    let right = area.right() - 12.0 - 105.0 - 8.0 - 92.0 - 8.0 - 97.0;
    let panel = Rect::from_min_size(Pos2::new(right, area.top() + HEAD_H + 2.0), Vec2::new(232.0, 232.0));
    let p = ui.painter().with_clip_rect(ui.clip_rect());
    p.rect_filled(panel.expand(2.0), 3.0, Color32::from_rgba_unmultiplied(0, 0, 0, 30));
    p.rect_filled(panel, 2.0, t.bg_raised);
    p.rect_stroke(panel.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
    let items = [
        ("new", "新建空白 5 秒容器", "plus"),
        ("duo", "双人立绘互动", "duet"),
        ("fx", "震屏与闪光", "sparkle"),
        ("battle", "战斗剧本", "film"),
        ("line", "从当前行进入演出编辑", "pencil-line"),
        ("settings", "合成设置 (Ctrl+K)", "sliders-horizontal"),
    ];
    for (i, (id, label, ic)) in items.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(panel.left() + 5.0, panel.top() + 5.0 + i as f32 * 37.0), Vec2::new(panel.width() - 10.0, 34.0));
        let resp = ui.interact(r, ui.id().with(("stage-more-item", i)), Sense::click());
        if resp.hovered() {
            ui.painter().with_clip_rect(ui.clip_rect()).rect_filled(r, 2.0, t.accent_soft);
        }
        let p = ui.painter().with_clip_rect(ui.clip_rect());
        svgicon::draw(&p, Rect::from_min_size(Pos2::new(r.left() + 10.0, r.center().y - 8.0), Vec2::splat(16.0)), ic, t.accent_ink, 1.6);
        widgets::draw_text(ui, ui.clip_rect(), Rect::from_min_max(Pos2::new(r.left() + 34.0, r.top()), Pos2::new(r.right() - 8.0, r.bottom())), label, 13.0, t.fg1, Align2::LEFT_CENTER);
        if resp.clicked() {
            local.more_open = false;
            match *id {
                "new" => start_preset_draft(local, es, "", "blank5"),
                "duo" => start_preset_draft(local, es, "双人立绘互动", "duo"),
                "fx" => start_preset_draft(local, es, "震屏与闪光", "fx"),
                "battle" => st.switch_mode(mw_ui_core::state::Mode::Battle),
                "line" => {
                    let ln = if st.selection_line > 0 { st.selection_line } else { 1 };
                    let raw = st.rgl.lines().nth(ln - 1).unwrap_or("").to_string();
                    if raw.trim_start().starts_with("<compose>:") {
                        open_line_into_draft(local, es, &raw, &extract_compose_name(&raw));
                    }
                    local.link_line = ln;
                    es.composer_tab = 3;
                    st.toast(ToastLevel::Info, &format!("已进入第 {} 行关联的演出编辑", ln));
                }
                _ => {
                    local.comp_settings_open = true;
                    local.comp_dur = es.stage_duration_buf.clone();
                }
            }
        }
    }
    // 点击菜单外部关闭
    if ui.input(|i| i.pointer.any_pressed()) {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            let more_btn = Rect::from_min_size(Pos2::new(right, area.top()), Vec2::new(97.0, HEAD_H));
            if !panel.contains(pos) && !more_btn.contains(pos) {
                local.more_open = false;
            }
        }
    }
}

fn extract_compose_name(line: &str) -> String {
    line.split("name=").nth(1).and_then(|s| s.split(',').next()).map(str::trim).filter(|s| !s.is_empty()).unwrap_or("未命名演出").to_string()
}

fn open_line_into_draft(local: &mut CompLocal, es: &mut EchoUi, line: &str, name: &str) {
    if compose_persist::apply_compose_line_to_local(local, line) {
        es.stage_title_buf = parse_compose_parts_name(line).unwrap_or_else(|| name.to_string());
        if let Some((_, dur)) = compose_persist::decode_compose_line(line) {
            es.stage_duration_buf = format!("{:.2}", dur);
            local.comp_dur = es.stage_duration_buf.clone();
        }
        local.saved_snapshot = format!("{}|{}", es.stage_title_buf, es.stage_duration_buf);
        return;
    }
    es.stage_title_buf = name.to_string();
}

fn parse_compose_parts_name(line: &str) -> Option<String> {
    compose_persist::parse_compose_parts(line).map(|p| p.0)
}

fn modal_shell(ui: &mut Ui, t: &Tokens, title: &str, sub: &str, w: f32, h: f32, id: &str) -> Rect {
    let _ = id;
    let screen = ui.ctx().screen_rect();
    let p = ui.painter().with_clip_rect(screen);
    p.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 90));
    let r = Rect::from_center_size(screen.center(), Vec2::new(w, h));
    ui.allocate_ui_at_rect(r, |sub_ui| {
        sub_ui.set_clip_rect(screen);
        sub_ui.painter().rect_filled(r, 4.0, t.bg_app);
        sub_ui.painter().rect_stroke(r.shrink(0.5), 4.0, Stroke::new(1.0, t.line1));
        widgets::draw_bold(sub_ui, screen, Rect::from_min_size(Pos2::new(r.left() + 20.0, r.top() + 14.0), Vec2::new(r.width() - 40.0, 28.0)), title, 16.0, t.fg1, Align2::LEFT_CENTER);
        widgets::draw_text(sub_ui, screen, Rect::from_min_size(Pos2::new(r.left() + 20.0, r.top() + 44.0), Vec2::new(r.width() - 40.0, 20.0)), sub, 12.0, t.fg2, Align2::LEFT_CENTER);
    });
    r
}

fn draw_comp_settings_modal(ui: &mut Ui, st: &mut AppState, t: &Tokens, local: &mut CompLocal) {
    let r = modal_shell(ui, t, "合成设置", "调整画幅宽高、帧率与演出时长（修改后立即更新草稿时长）", 430.0, 300.0, "cm-comp-set");
    let screen = ui.ctx().screen_rect();
    let mut clicked_close = false;
    ui.allocate_ui_at_rect(Rect::from_min_size(Pos2::new(r.left() + 20.0, r.top() + 76.0), Vec2::new(r.width() - 40.0, r.height() - 90.0)), |ui| {
        ui.set_clip_rect(screen);
        let w = ui.available_width();
        let row = |ui: &mut Ui, lbl: &str, val: &mut String, id: &str| {
            widgets::draw_text(ui, ui.clip_rect(), Rect::from_min_size(ui.cursor().min, Vec2::new(100.0, 28.0)), lbl, 13.0, t.fg2, Align2::LEFT_CENTER);
            let rr = Rect::from_min_size(Pos2::new(ui.cursor().min.x + 104.0, ui.cursor().min.y), Vec2::new(w - 104.0, 28.0));
            widgets::text_input(ui, t, rr, id, val, "");
            ui.add_space(36.0);
        };
        row(ui, "宽度 (px)", &mut local.comp_w, "cs-w");
        row(ui, "高度 (px)", &mut local.comp_h, "cs-h");
        row(ui, "帧率 (fps)", &mut local.comp_fps, "cs-fps");
        row(ui, "时长（秒）", &mut local.comp_dur, "cs-dur");
        ui.add_space(8.0);
        let ok_r = Rect::from_min_size(Pos2::new(ui.cursor().min.x + w - 176.0, ui.cursor().min.y), Vec2::new(80.0, 32.0));
        let cancel_r = Rect::from_min_size(Pos2::new(ui.cursor().min.x + w - 88.0, ui.cursor().min.y), Vec2::new(88.0, 32.0));
        if widgets::button(ui, "cs-ok", ok_r, "确定", BtnStyle::Primary, t, true).clicked() {
            let d = composer_model::duration_sec(&local.comp_dur);
            local.comp_dur = format!("{:.2}", d);
            clicked_close = true;
            // 存到临时共享：主 draw 每帧把 local.comp_dur 与 es.stage_duration_buf 对齐由外部完成
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cm-applied-dur"), local.comp_dur.clone()));
            st.toast(ToastLevel::Success, &format!("合成设置已更新：{}×{} · {}fps · {:.2} 秒", local.comp_w, local.comp_h, local.comp_fps, d));
        }
        if widgets::button(ui, "cs-cancel", cancel_r, "取消", BtnStyle::Secondary, t, true).clicked() {
            clicked_close = true;
        }
    });
    if clicked_close || ui.ctx().input(|i| i.key_pressed(Key::Escape)) {
        local.comp_settings_open = false;
    }
}

fn draw_new_comp_modal(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi, local: &mut CompLocal) {
    let r = modal_shell(ui, t, "新建演出项目", "画幅与帧率自动跟随当前工程，创建后直接进入时间轴。", 460.0, 280.0, "cm-newcomp");
    let screen = ui.ctx().screen_rect();
    let mut close = false;
    ui.allocate_ui_at_rect(Rect::from_min_size(Pos2::new(r.left() + 22.0, r.top() + 78.0), Vec2::new(r.width() - 44.0, r.height() - 90.0)), |ui| {
        ui.set_clip_rect(screen);
        let w = ui.available_width();
        widgets::draw_text(ui, screen, Rect::from_min_size(ui.cursor().min, Vec2::new(90.0, 28.0)), "演出名称", 13.0, t.fg2, Align2::LEFT_CENTER);
        let nr = Rect::from_min_size(Pos2::new(ui.cursor().min.x + 90.0, ui.cursor().min.y), Vec2::new(w - 90.0, 28.0));
        widgets::text_input(ui, t, nr, "nc-name", &mut es.stage_title_buf, "例如：开场震屏、双人对峙");
        ui.add_space(38.0);
        widgets::draw_text(ui, screen, Rect::from_min_size(ui.cursor().min, Vec2::new(90.0, 28.0)), "时长（秒）", 13.0, t.fg2, Align2::LEFT_CENTER);
        let dr = Rect::from_min_size(Pos2::new(ui.cursor().min.x + 90.0, ui.cursor().min.y), Vec2::new(120.0, 28.0));
        widgets::text_input(ui, t, dr, "nc-dur", &mut local.comp_dur, "");
        for (i, lbl) in ["3s", "5s", "10s"].iter().enumerate() {
            let br = Rect::from_min_size(Pos2::new(dr.right() + 8.0 + i as f32 * 44.0, dr.top()), Vec2::new(38.0, 28.0));
            if widgets::button(ui, ("nc-preset-d", i), br, lbl, BtnStyle::Chip, t, true).clicked() {
                local.comp_dur = format!("{:.2}", lbl.trim_end_matches('s').parse::<f32>().unwrap_or(5.0));
            }
        }
        ui.add_space(42.0);
        let meta = format!("画幅与帧率：跟随本工程（{} × {} · {} fps）", local.comp_w, local.comp_h, local.comp_fps);
        widgets::draw_text(ui, screen, Rect::from_min_size(ui.cursor().min, Vec2::new(w, 20.0)), &meta, 12.0, t.fg2, Align2::LEFT_CENTER);
        ui.add_space(24.0);
        let ok_r = Rect::from_min_size(Pos2::new(ui.cursor().min.x + w - 168.0, ui.cursor().min.y), Vec2::new(168.0, 32.0));
        let cancel_r = Rect::from_min_size(Pos2::new(ui.cursor().min.x + w - 264.0, ui.cursor().min.y), Vec2::new(86.0, 32.0));
        if widgets::button(ui, "nc-create", ok_r, "创建并进入时间轴", BtnStyle::Primary, t, true).clicked() {
            let d = composer_model::duration_sec(&local.comp_dur);
            es.stage_duration_buf = format!("{:.2}", d);
            if es.stage_title_buf.trim().is_empty() {
                es.stage_title_buf = "未命名演出".into();
            }
            start_preset_draft(local, es, &es.stage_title_buf.clone(), "blank5");
            es.stage_duration_buf = format!("{:.2}", d);
            close = true;
            st.toast(ToastLevel::Success, &format!("已创建「{}」", es.stage_title_buf));
        }
        if widgets::button(ui, "nc-cancel", cancel_r, "取消", BtnStyle::Secondary, t, true).clicked() {
            close = true;
        }
    });
    if close || ui.ctx().input(|i| i.key_pressed(Key::Escape)) {
        local.new_comp_open = false;
    }
}
