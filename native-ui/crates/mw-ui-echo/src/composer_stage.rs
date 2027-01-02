//! 演出台 tab3「演出编辑」：AE 化合成工作台（左特效控件/图层属性 + 顶部工具条 + 中央预览 + 右效果和预设 + 底部图层时间轴）。

use super::composer_data::fx_groups;
use super::composer_model::{duration_sec, CompLocal, LayerFx, StageLayer};
use crate::stage_view::{self, StageOpts};
use crate::svgicon;
use crate::widgets::{self, BtnStyle};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;

pub const TOOL_DEFS: [(&str, &str, &str); 6] = [
    ("选择", "V", "mouse-pointer"),
    ("抓手", "H", "drag"),
    ("缩放", "Z", "zoom-in"),
    ("旋转", "W", "redo"),
    ("锚点", "Y", "crosshair"),
    ("文字", "G", "text"),
];

fn bold(ui: &Ui, clip: Rect, r: Rect, s: &str, size: f32, color: Color32, a: Align2) {
    widgets::draw_bold(ui, clip, r, s, size, color, a);
}

pub fn draw_edit(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, local: &mut CompLocal, rack: Rect) {
    let clip = ui.clip_rect();
    let left_w = 268.0f32.min((rack.width() * 0.25).max(210.0));
    let right_open = rack.width() >= 1060.0 && es.composer_right_open;
    let right_w = if right_open { 262.0 } else { 0.0 };
    let bottom_h = 188.0f32.min(rack.height() * 0.32).max(148.0);
    let mid_top = rack.top() + 34.0;
    let bottom_top = rack.bottom() - bottom_h;

    draw_toolbar_row(ui, st, t, local, rack, right_w);
    // 左栏 #cmControls
    let lc = Rect::from_min_max(Pos2::new(rack.left(), mid_top), Pos2::new(rack.left() + left_w, bottom_top));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(lc, 0.0, t.bg_raised);
        p.rect_stroke(lc.shrink(0.5), 0.0, Stroke::new(1.0, t.line1));
    }
    draw_inspector(ui, t, local, lc);

    // 右栏 #cmLibrary（窄屏自动收起）
    if right_open {
        let rc = Rect::from_min_max(Pos2::new(rack.right() - right_w, mid_top), Pos2::new(rack.right(), bottom_top));
        {
            let p = ui.painter().with_clip_rect(clip);
            p.rect_filled(rc, 0.0, t.bg_raised);
            p.rect_stroke(rc.shrink(0.5), 0.0, Stroke::new(1.0, t.line1));
        }
        draw_library(ui, t, es, local, st, rc);
    }

    // 中间预览
    let mid = Rect::from_min_max(Pos2::new(lc.right(), mid_top), Pos2::new(if right_open { rack.right() - right_w } else { rack.right() }, bottom_top));
    draw_preview(ui, st, t, es, local, mid);

    // 底部图层时间轴 .cm-bottom
    let br = Rect::from_min_max(Pos2::new(rack.left(), bottom_top), rack.max);
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(br, 0.0, Color32::from_rgb(0xf0, 0xf0, 0xf0));
        widgets::hline(ui, clip, br.top() + 0.5, br.left(), br.right(), t.line1);
    }
    draw_timeline(ui, st, t, local, br);
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mw-composer-graph-open"), local.graph_open));
    if local.graph_open && !local.layers.is_empty() {
        let sel = local.sel_layer.min(local.layers.len() - 1);
        let fps = 30.0_f64;
        let dur_frames = (duration_sec(&local.comp_dur) * fps as f32).max(30.0);
        // 同步当前静态属性到曲线初始 p 字段（仅在还没有关键帧时）
        {
            let l = &mut local.layers[sel];
            if l.curve_json.get("keys").and_then(|v| v.as_array()).map(|a| a.is_empty()).unwrap_or(true) {
                l.curve_json["p"] = serde_json::json!({"x": l.x, "y": l.y, "s": l.scale*100.0, "r": l.rot, "o": l.opacity});
            }
        }
        let panel_h = 270.0_f32.min((rack.height() - 60.0).max(160.0));
        let panel = Rect::from_min_max(Pos2::new(br.left() + 8.0, br.top() - panel_h - 4.0), Pos2::new(br.right() - 8.0, br.top() - 4.0));
        // 背板
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(panel, 4.0, Color32::from_rgb(0xf7, 0xf8, 0xfa));
        p.rect_stroke(panel.shrink(0.5), 4.0, egui::Stroke::new(1.0, t.accent_line));
        let close_r = Rect::from_min_size(Pos2::new(panel.right() - 30.0, panel.top() + 4.0), Vec2::splat(22.0));
        if widgets::button(ui, "graph-close", close_r, "×", BtnStyle::Ghost, t, true).clicked() { local.graph_open = false; }
        let mut host = ui.new_child(egui::UiBuilder::new().max_rect(panel.shrink(6.0)).layout(egui::Layout::top_down(egui::Align::Min)));
        host.set_clip_rect(panel.shrink(4.0));
        let l_json = &mut local.layers[sel].curve_json;
        let res = crate::ae_graph_editor::draw_graph_editor(
            &mut host, t, Some(l_json), dur_frames as f64, fps, (local.head_sec * fps as f32) as f64,
            Some((0.0, dur_frames as f64)), &mut local.graph_state,
        );
        if let Some(fr) = res.seek_to {
            local.head_sec = (fr as f32 / fps as f32).clamp(0.0, dur_frames as f32 / fps as f32);
            st.playhead_frame = fr as u32;
        }
        if res.changed { local.dirty = true; }
        // 顶层遮挡像素舞台
        mw_ui_core::stage_bridge::set_extra_occluded(true);
    }
}

fn draw_toolbar_row(ui: &mut Ui, st: &mut AppState, t: &Tokens, local: &mut CompLocal, rack: Rect, right_w: f32) {
    let clip = ui.clip_rect();
    let bar = Rect::from_min_size(rack.min, Vec2::new(rack.width(), 34.0));
    {
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(bar, 0.0, t.bg_app);
        widgets::hline(ui, clip, bar.bottom() - 0.5, bar.left(), bar.right(), t.line1);
    }
    // 菜单栏（文件 编辑 合成 图层 效果 动画 视图）仅装饰与快捷动作
    let menus = ["文件", "编辑", "合成", "图层", "效果", "动画", "视图"];
    for (i, m) in menus.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(bar.left() + 8.0 + i as f32 * 40.0, bar.top() + 4.0), Vec2::new(40.0, 26.0));
        let resp = ui.interact(r, ui.id().with(("cm-menu", i)), Sense::click());
        if resp.hovered() {
            ui.painter().with_clip_rect(clip).rect_filled(r, 2.0, t.hover);
        }
        widgets::draw_text(ui, clip, r, m, 12.0, t.fg1, Align2::CENTER_CENTER);
        if resp.clicked() {
            if i == 0 {
                local.comp_settings_open = true;
                local.comp_dur = format!("{:.2}", duration_sec(&"5.00".to_string()));
            } else if i == 4 {
                local.insp_tab = 0;
                st.toast(ToastLevel::Info, "从右侧「效果和预设」点击效果即可加入当前图层");
            } else {
                st.toast(ToastLevel::Info, &format!("{m}：可用 Ctrl+K 打开合成设置，快捷键 V/H/Z/W/Y/G 切换工具"));
            }
        }
    }
    widgets::vline(ui, clip, bar.left() + 326.0, bar.top() + 6.0, bar.bottom() - 6.0, t.line1);

    // 工具按钮 6 个（V/H/Z/W/Y/G）
    for (i, (name, key, icon)) in TOOL_DEFS.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(bar.left() + 336.0 + i as f32 * 29.0, bar.top() + 5.0), Vec2::new(26.0, 24.0));
        let on = local.tool == i;
        let resp = ui.interact(r, ui.id().with(("cm-tool", i)), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        if on {
            p.rect_filled(r, 1.0, Color32::from_rgb(0x15, 0x8c, 0xba));
        } else if resp.hovered() {
            p.rect_filled(r, 1.0, t.hover);
        }
        let fg = if on { t.fg_on_accent } else { t.fg2 };
        svgicon::draw(&p, Rect::from_center_size(r.center(), Vec2::splat(15.0)), icon, fg, 1.7);
        let resp = resp.on_hover_text(format!("{name}工具 ({key})"));
        if resp.clicked() {
            local.tool = i;
        }
    }
    let meta_x = bar.left() + 516.0;
    let dur = duration_sec(&format!("{}", local_dur_fallback(local)));
    let fps = local.comp_fps.parse::<f32>().unwrap_or(30.0);
    let link_txt = if local.link_line > 0 { format!(" · 关联第 {} 行", local.link_line) } else { String::new() };
    let meta = format!("{}×{} · {:.0}fps · {:.2}s · {} 层{}", local.comp_w, local.comp_h, fps, dur, local.layers.len(), link_txt);
    widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(meta_x, bar.top() + 7.0), Vec2::new(340.0, 20.0)), &meta, 11.0, t.fg2, Align2::LEFT_CENTER);

    // 右侧叠加开关 + 右栏开关
    let right_limit = if right_w > 0.0 { bar.right() - right_w - 8.0 } else { bar.right() - 8.0 };
    let mut rx = right_limit - 60.0;
    let focus_r = Rect::from_min_size(Pos2::new(rx, bar.top() + 5.0), Vec2::new(60.0, 24.0));
    if widgets::button(ui, "cm-focus", focus_r, "放大预览", BtnStyle::Chip, t, true).clicked() {
        st.focus_preview = !st.focus_preview;
    }
    rx -= 43.0;
    let path_r = Rect::from_min_size(Pos2::new(rx, bar.top() + 5.0), Vec2::new(38.0, 24.0));
    if widgets::button(ui, "cm-path", path_r, "路径", if local.path_on { BtnStyle::Tab(true) } else { BtnStyle::Chip }, t, true).clicked() {
        local.path_on = !local.path_on;
    }
    rx -= 54.0;
    let chk_r = Rect::from_min_size(Pos2::new(rx, bar.top() + 5.0), Vec2::new(49.0, 24.0));
    if widgets::button(ui, "cm-chk", chk_r, "透明格", if local.checker { BtnStyle::Tab(true) } else { BtnStyle::Chip }, t, true).clicked() {
        local.checker = !local.checker;
    }
    rx -= 54.0;
    let safe_r = Rect::from_min_size(Pos2::new(rx, bar.top() + 5.0), Vec2::new(49.0, 24.0));
    if widgets::button(ui, "cm-safe", safe_r, "安全区", if local.safe { BtnStyle::Tab(true) } else { BtnStyle::Chip }, t, true).clicked() {
        local.safe = !local.safe;
    }
}

fn local_dur_fallback(local: &CompLocal) -> String {
    local.comp_dur.clone()
}

fn slider_row(ui: &mut Ui, t: &Tokens, r: Rect, id: &str, label: &str, val: &mut f32, min: f32, max: f32, unit: &str, anim: &mut bool, keys: &mut Vec<f32>, head: f32) {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(r, 1.0, t.bg_raised);
    p.rect_stroke(r.shrink(0.5), 1.0, Stroke::new(1.0, t.line1));
    widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 7.0, r.top()), Pos2::new(r.left() + 56.0, r.bottom())), label, 12.0, t.fg2, Align2::LEFT_CENTER);
    // 秒表开关（AE 风格）
    let sw_r = Rect::from_min_size(Pos2::new(r.left() + 3.0, r.center().y - 7.0), Vec2::splat(14.0));
    let _ = sw_r;
    let anim_r = Rect::from_min_size(Pos2::new(r.right() - 52.0, r.center().y - 8.0), Vec2::splat(16.0));
    let sw_resp = ui.interact(anim_r, ui.id().with(("anim", id)), Sense::click());
    svgicon::draw(&p, anim_r, "stopwatch", if *anim { t.accent_ink } else { t.fg3 }, 1.6);
    let sw_resp = sw_resp.on_hover_text("秒表：开启/关闭关键帧动画");
    if sw_resp.clicked() {
        *anim = !*anim;
        if *anim && keys.iter().all(|&k| (k - head).abs() > 0.01) {
            keys.push(head);
        }
    }
    let key_r = Rect::from_min_size(Pos2::new(r.right() - 28.0, r.center().y - 8.0), Vec2::splat(16.0));
    let key_resp = ui.interact(key_r, ui.id().with(("key", id)), Sense::click());
    let here = keys.iter().any(|&k| (k - head).abs() < 0.02);
    svgicon::draw(&p, key_r, if here { "keyframe" } else { "keyframe-hollow" }, if here { t.solid } else { t.fg2 }, 1.6);
    let key_resp = key_resp.on_hover_text("在当前帧添加/移除关键帧标记");
    if key_resp.clicked() {
        if here {
            keys.retain(|&k| (k - head).abs() >= 0.02);
        } else {
            keys.push(head);
            keys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            *anim = true;
        }
    }
    // 可拖动数值条（中间区域）
    let drag_r = Rect::from_min_max(Pos2::new(r.left() + 58.0, r.top() + 2.0), Pos2::new(r.right() - 60.0, r.bottom() - 2.0));
    let dresp = ui.interact(drag_r, ui.id().with(("slider", id)), Sense::click_and_drag());
    if dresp.dragged() {
        if let Some(pos) = dresp.interact_pointer_pos() {
            let t01 = ((pos.x - drag_r.left()) / drag_r.width()).clamp(0.0, 1.0);
            *val = min + (max - min) * t01;
        }
    }
    let fillw = (( *val - min) / (max - min).max(0.001)).clamp(0.0, 1.0) * drag_r.width();
    p.rect_filled(Rect::from_min_size(drag_r.min, Vec2::new(fillw, drag_r.height())), 1.0, Color32::from_rgba_unmultiplied(21, 140, 186, 42));
    p.rect_stroke(drag_r.shrink(0.5), 1.0, Stroke::new(1.0, if dresp.hovered() { t.accent } else { t.line1 }));
    let txt = format!("{:.1}{}", *val, unit);
    widgets::draw_text(ui, clip, drag_r, &txt, 12.0, t.fg1, Align2::CENTER_CENTER);
}

fn sync_prop_to_curve(curve: &mut serde_json::Value, prop_key: &str, head_sec: f32, val: f32, active: bool, keys_sec: &[f32]) {
    use crate::ae_graph_editor::{keys_of_target, apply_curves_to_layer, KeyTarget, Keyframe};
    let target = KeyTarget::prop(prop_key);
    let mut ks = keys_of_target(curve, &target);
    let tf = (head_sec * 30.0) as f64;
    let v = if prop_key == "s" { val as f64 * 100.0 } else { val as f64 };
    if active {
        if ks.is_empty() {
            // 播种起始关键帧（当前值在 0 帧）
            for k in keys_sec {
                ks.push(Keyframe { t: (*k * 30.0) as f64, v, e: "平滑".to_string(), slope_in: None, slope_out: None, is_track: true });
            }
            if !ks.iter().any(|k| (k.t - tf).abs() < 0.5) {
                ks.push(Keyframe { t: tf, v, e: "平滑".to_string(), slope_in: None, slope_out: None, is_track: true });
            } else if let Some(ex) = ks.iter_mut().find(|k| (k.t - tf).abs() < 0.5) {
                ex.v = v;
            }
        } else {
            if !ks.iter().any(|k| (k.t - tf).abs() < 0.5) {
                ks.push(Keyframe { t: tf, v, e: "平滑".to_string(), slope_in: None, slope_out: None, is_track: true });
            } else if let Some(ex) = ks.iter_mut().find(|k| (k.t - tf).abs() < 0.5) {
                ex.v = v;
            }
        }
        apply_curves_to_layer(curve, &target, &ks);
    } else if !ks.is_empty() {
        // 关闭秒表不删除已有曲线，只停止插值开关（图层静态值由 curve 存在性决定）
    }
}

fn draw_inspector(ui: &mut Ui, t: &Tokens, local: &mut CompLocal, lc: Rect) {
    let clip = ui.clip_rect();
    let tabs = Rect::from_min_size(lc.min, Vec2::new(lc.width(), 28.0));
    ui.painter().with_clip_rect(clip).rect_filled(tabs, 0.0, Color32::from_rgb(0xe3, 0xe3, 0xe3));
    let tw = lc.width() / 2.0;
    for (i, label) in ["特效控件", "图层属性"].iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(tabs.left() + 4.0 + i as f32 * tw, tabs.top()), Vec2::new(tw - 4.0, 27.0));
        let on = local.insp_tab == i;
        let resp = ui.interact(r, ui.id().with(("cm-insp-tab", i)), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        if on {
            p.rect_filled(r, 0.0, t.bg_raised);
            p.rect_filled(Rect::from_min_size(Pos2::new(r.left(), r.bottom() - 2.0), Vec2::new(r.width(), 2.0)), 0.0, t.solid);
        }
        bold(ui, clip, r, label, 11.0, if on { t.accent_ink } else { t.fg2 }, Align2::CENTER_CENTER);
        if resp.clicked() {
            local.insp_tab = i;
        }
    }
    let body = Rect::from_min_max(Pos2::new(lc.left(), tabs.bottom()), lc.max).shrink(8.0);
    if local.layers.is_empty() {
        widgets::draw_wrapped(ui, clip, body.min, body.width(), "先在时间轴选择图层。", 12.0, t.fg2, 20.0);
        return;
    }
    local.sel_layer = local.sel_layer.min(local.layers.len() - 1);
    let idx = local.sel_layer;
    let head = local.head_sec;
    let layer = &mut local.layers[idx];
    let p = ui.painter().with_clip_rect(clip);

    // 图层名 + 眼睛 + 锁
    let name_r = Rect::from_min_size(body.min, Vec2::new(body.width(), 22.0));
    svgicon::draw(&p, Rect::from_min_size(name_r.min, Vec2::splat(14.0)), if layer.kind == "效果" { "sparkle" } else { "film" }, t.accent_ink, 1.6);
    widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(name_r.left() + 20.0, name_r.top()), Pos2::new(name_r.right() - 42.0, name_r.bottom())), &layer.name, 12.0, t.fg1, Align2::LEFT_CENTER);
    let eye_r = Rect::from_min_size(Pos2::new(name_r.right() - 38.0, name_r.top() + 3.0), Vec2::splat(16.0));
    if ui.interact(eye_r, ui.id().with(("insp-eye", idx)), Sense::click()).clicked() {
        layer.visible = !layer.visible;
    }
    svgicon::draw(&p, eye_r, if layer.visible { "eye" } else { "eye-off" }, t.fg2, 1.5);
    let lock_r = Rect::from_min_size(Pos2::new(name_r.right() - 19.0, name_r.top() + 3.0), Vec2::splat(16.0));
    if ui.interact(lock_r, ui.id().with(("insp-lock", idx)), Sense::click()).clicked() {
        layer.lock = !layer.lock;
    }
    svgicon::draw(&p, lock_r, if layer.lock { "lock" } else { "unlock" }, t.fg2, 1.5);

    // 始终显示变换滑块（任务要求真实作用于预览），图层属性页额外显示素材与类型
    let mut y = name_r.bottom() + 8.0;
    if local.insp_tab == 1 {
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(56.0, 20.0)), "类型", 12.0, t.fg2, Align2::LEFT_CENTER);
        let kind_opts = ["场景", "角色", "常驻立绘", "文字", "效果"];
        for (k, ko) in kind_opts.iter().enumerate() {
            let kr = Rect::from_min_size(Pos2::new(body.left() + 48.0 + (k % 3) as f32 * 64.0, y + (k / 3) as f32 * 26.0), Vec2::new(60.0, 23.0));
            if widgets::button(ui, ("insp-kind", k), kr, ko, BtnStyle::Tab(*ko == layer.kind.as_str()), t, true).clicked() {
                layer.kind = ko.to_string();
            }
        }
        y += 54.0;
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(56.0, 24.0)), "素材", 12.0, t.fg2, Align2::LEFT_CENTER);
        // 用独立按钮逐个放
        for (sidx, s) in ["bg_street", "bg_hall", "bg_study", "bai-normal", "hei-normal"].iter().enumerate() {
            let sr = Rect::from_min_size(Pos2::new(body.left() + 56.0 + (sidx % 3) as f32 * 64.0, y + (sidx / 3) as f32 * 28.0), Vec2::new(62.0, 24.0));
            if widgets::button(ui, ("insp-src2", sidx), sr, s, BtnStyle::Tab(layer.src == *s), t, true).clicked() {
                layer.src = s.to_string();
                local.dirty = true;
            }
        }
        y += 64.0;
    }
    // 变换滑块（位置 X/Y、缩放、旋转、不透明度），真实作用于右侧预览
    bold(ui, clip, Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(160.0, 18.0)), "变换（拖动数值条实时预览）", 11.0, t.fg2, Align2::LEFT_CENTER);
    y += 22.0;
    let sw = body.width();
    let r1 = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(sw, 24.0)); y += 27.0;
    let r2 = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(sw, 24.0)); y += 27.0;
    let r3 = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(sw, 24.0)); y += 27.0;
    let r4 = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(sw, 24.0)); y += 27.0;
    let r5 = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(sw, 24.0)); y += 28.0;
    let mut p_anim = layer.props_anim;
    let mut pk = layer.prop_keys.clone();
    slider_row(ui, t, r1, "px", "位置 X", &mut layer.x, -480.0, 480.0, " px", &mut p_anim[0], &mut pk[0], head);
    if p_anim[0] { sync_prop_to_curve(&mut layer.curve_json, "x", head, layer.x, true, &pk[0]); }
    slider_row(ui, t, r2, "py", "位置 Y", &mut layer.y, -270.0, 270.0, " px", &mut p_anim[1], &mut pk[1], head);
    if p_anim[1] { sync_prop_to_curve(&mut layer.curve_json, "y", head, layer.y, true, &pk[1]); }
    slider_row(ui, t, r3, "sc", "缩放", &mut layer.scale, 0.2, 3.0, "x", &mut p_anim[2], &mut pk[2], head);
    if p_anim[2] { sync_prop_to_curve(&mut layer.curve_json, "s", head, layer.scale, true, &pk[2]); }
    slider_row(ui, t, r4, "rot", "旋转", &mut layer.rot, -180.0, 180.0, "°", &mut p_anim[3], &mut pk[3], head);
    if p_anim[3] { sync_prop_to_curve(&mut layer.curve_json, "r", head, layer.rot, true, &pk[3]); }
    let mut dummy_anim = false;
    let mut dummy_keys = Vec::new();
    slider_row(ui, t, r5, "op", "不透明度", &mut layer.opacity, 0.0, 100.0, "%", &mut dummy_anim, &mut dummy_keys, head);
    layer.props_anim = p_anim;
    layer.prop_keys = pk;

    // 特效控件列表
    if y + 24.0 < lc.bottom() - 8.0 {
        let hh = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(body.width(), 20.0));
        bold(ui, clip, Rect::from_min_size(hh.min, Vec2::new(140.0, 20.0)), &format!("特效控件 ({})", layer.effects.len()), 12.0, t.fg1, Align2::LEFT_CENTER);
        y += 24.0;
        for ei in 0..layer.effects.len().min(3) {
            if y + 22.0 > lc.bottom() - 6.0 {
                break;
            }
            let er = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(body.width(), 21.0));
            ui.painter().with_clip_rect(clip).rect_filled(er, 1.0, t.bg_sunken);
            widgets::draw_text_fit(ui, clip, er.shrink2(Vec2::new(6.0, 0.0)), &layer.effects[ei].name, 11.0, t.accent_ink, Align2::LEFT_CENTER);
            y += 24.0;
        }
    }
}

fn draw_library(ui: &mut Ui, t: &Tokens, es: &mut crate::uistate::EchoUi, local: &mut CompLocal, st: &mut AppState, rc: Rect) {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    // 页签：效果和预设 | 素材箱 | 容器
    let tabs = Rect::from_min_size(rc.min, Vec2::new(rc.width(), 28.0));
    p.rect_filled(tabs, 0.0, Color32::from_rgb(0xe3, 0xe3, 0xe3));
    for (i, lbl) in ["效果和预设", "素材箱", "容器"].iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(tabs.left() + 4.0 + i as f32 * 86.0, tabs.top()), Vec2::new(82.0, 27.0));
        let on = local.lib_tab == i;
        let resp = ui.interact(r, ui.id().with(("cm-lib-tab", i)), Sense::click());
        let pl = ui.painter().with_clip_rect(clip);
        if on {
            pl.rect_filled(r, 0.0, t.bg_raised);
            pl.rect_filled(Rect::from_min_size(Pos2::new(r.left(), r.bottom() - 2.0), Vec2::new(r.width(), 2.0)), 0.0, t.solid);
        }
        bold(ui, clip, r, lbl, 11.0, if on { t.accent_ink } else { t.fg2 }, Align2::CENTER_CENTER);
        if resp.clicked() {
            local.lib_tab = i;
        }
    }
    // 关闭右栏按钮（窄屏可收起，宽屏也允许手动收起）
    let close_r = Rect::from_min_size(Pos2::new(rc.right() - 24.0, rc.top() + 4.0), Vec2::splat(20.0));
    if ui.interact(close_r, ui.id().with("lib-close"), Sense::click()).clicked() {
        es.composer_right_open = false;
    }

    if local.lib_tab == 1 {
        draw_media_bin(ui, t, local, st, Rect::from_min_max(Pos2::new(rc.left(), tabs.bottom()), rc.max));
        return;
    }
    if local.lib_tab == 2 {
        draw_slot_tree(ui, t, es, local, st, Rect::from_min_max(Pos2::new(rc.left(), tabs.bottom()), rc.max));
        return;
    }

    // 搜索框
    let sr = Rect::from_min_size(Pos2::new(rc.left() + 7.0, tabs.bottom() + 6.0), Vec2::new(rc.width() - 14.0, 24.0));
    widgets::text_input(ui, t, sr, "cm-lib-q", &mut local.lib_search, "搜索效果…");
    let list_area = Rect::from_min_max(Pos2::new(rc.left(), sr.bottom() + 4.0), rc.max).shrink2(Vec2::new(4.0, 0.0));
    let groups = fx_groups();
    let q = local.lib_search.trim().to_lowercase();
    let mut scroll = ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::new("cm-lib-scroll")).unwrap_or(0.0));
    let scroll_resp = ui.interact(list_area, ui.id().with("cm-lib-scroll-area"), Sense::drag());
    if scroll_resp.hovered() {
        scroll -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    let content_h: f32 = 40.0;
    let max_scroll = (estimate_lib_h(&groups, &q) - list_area.height()).max(0.0);
    scroll = scroll.clamp(0.0, max_scroll);
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cm-lib-scroll"), scroll));
    let _ = content_h;
    let p = ui.painter().with_clip_rect(clip.intersect(list_area));
    let mut y = list_area.top() - scroll;
    for (gi, (title, items)) in groups.iter().enumerate() {
        let filtered: Vec<_> = items.iter().filter(|(n, _, _, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
        if !q.is_empty() && filtered.is_empty() {
            continue;
        }
        let open = if !q.is_empty() { true } else { !local.fold[gi] };
        let hr = Rect::from_min_size(Pos2::new(list_area.left(), y), Vec2::new(list_area.width(), 22.0));
        if hr.bottom() > list_area.top() && hr.top() < list_area.bottom() {
            let hresp = ui.interact(hr, ui.id().with(("cm-fx-fold", gi)), Sense::click());
            p.rect_filled(hr, 0.0, if hresp.hovered() { t.hover } else { Color32::from_rgb(0xf7, 0xf7, 0xf7) });
            p.line_segment([hr.left_bottom(), hr.right_bottom()], Stroke::new(1.0, t.line1));
            let hc = clip.intersect(list_area);
            svgicon::draw(&p, Rect::from_min_size(Pos2::new(hr.left() + 6.0, hr.center().y - 6.0), Vec2::splat(12.0)), if open { "chevron-down" } else { "chevron-right" }, t.fg2, 1.6);
            let htext = format!("{}    {}", title, if q.is_empty() { items.len() } else { filtered.len() });
            widgets::draw_text(ui, hc, Rect::from_min_max(Pos2::new(hr.left() + 22.0, hr.top()), Pos2::new(hr.right() - 4.0, hr.bottom())), &htext, 11.0, t.fg1, Align2::LEFT_CENTER);
            if hresp.clicked() {
                local.fold[gi] = !local.fold[gi];
            }
        }
        y += 22.0;
        if open {
            for (ni, (nm, payload, badge, kind)) in filtered.iter().enumerate() {
                let rr = Rect::from_min_size(Pos2::new(list_area.left() + 6.0, y), Vec2::new(list_area.width() - 10.0, 23.0));
                if rr.bottom() > list_area.top() && rr.top() < list_area.bottom() {
                    let add_w = 42.0;
                    let main_r = Rect::from_min_max(rr.min, Pos2::new(rr.right() - add_w, rr.bottom()));
                    let mresp = ui.interact(main_r, ui.id().with(("cm-fx-item", gi, ni)), Sense::click());
                    let p2 = ui.painter().with_clip_rect(clip.intersect(list_area));
                    if mresp.hovered() {
                        p2.rect_filled(main_r, 0.0, t.accent_soft);
                    }
                    widgets::draw_text(ui, clip.intersect(list_area), Rect::from_min_size(main_r.min, Vec2::new(20.0, rr.height())), badge, 9.0, t.accent_ink, Align2::CENTER_CENTER);
                    widgets::draw_text_fit(ui, clip.intersect(list_area), Rect::from_min_max(Pos2::new(main_r.left() + 22.0, rr.top()), main_r.max), nm, 11.0, t.fg1, Align2::LEFT_CENTER);
                    let ar = Rect::from_min_max(Pos2::new(rr.right() - add_w, rr.top() + 2.0), Pos2::new(rr.right() - 2.0, rr.bottom() - 2.0));
                    let aresp = widgets::button(ui, ("cm-fx-add", gi, ni), ar, "+ 添加", BtnStyle::Chip, t, true);
                    if mresp.clicked() || aresp.clicked() {
                        add_fx_to_current(local, nm, payload, *kind, st);
                    }
                }
                y += 23.0;
            }
        }
    }
}

fn estimate_lib_h(groups: &[(&'static str, Vec<(&'static str, String, &'static str, u32)> )], q: &str) -> f32 {
    let mut h = 0.0;
    for (_, items) in groups {
        let n = if q.is_empty() { items.len() } else { items.iter().filter(|(nm, _, _, _)| nm.to_lowercase().contains(q)).count() };
        if !q.is_empty() && n == 0 {
            continue;
        }
        h += 22.0 + 23.0 * (n.min(14) as f32);
    }
    h
}

/// 把效果添加到当前图层（若是 `<compose>` 负载则解析出预设名加入当前图层的特效栈）。
pub fn add_fx_to_current(local: &mut CompLocal, name: &str, payload: &str, kind: u32, st: &mut AppState) {
    if local.layers.is_empty() {
        local.layers.push(StageLayer::scene_container());
        local.sel_layer = 0;
    }
    local.sel_layer = local.sel_layer.min(local.layers.len() - 1);
    let head = local.head_sec;
    if kind == 1 {
        // 水平/垂直翻转直接改变当前图层旋转或镜像标记
        let l = &mut local.layers[local.sel_layer];
        if payload.contains("flipY") {
            l.rot = (l.rot + 180.0) % 360.0;
        } else {
            l.scale = -l.scale.abs();
            if l.scale.abs() < 0.01 { l.scale = -1.0; }
        }
        local.dirty = true;
        st.toast(ToastLevel::Success, &format!("已对「{}」应用 {}", l.name, name));
        return;
    }
    let fx_id = extract_fx_id(payload).unwrap_or_else(|| name.to_string());
    let layer = &mut local.layers[local.sel_layer];
    if !layer.effects.iter().any(|e| e.fx_id == fx_id) {
        layer.effects.push(LayerFx {
            name: name.to_string(),
            fx_id: fx_id.clone(),
            anim: false,
            keys: vec![head],
            params: vec![("强度".into(), 1.0)],
        });
    }
    if fx_id == "fx.flash" || fx_id == "fx.shake" || fx_id.starts_with("fx.") || fx_id.starts_with("color.") {
        // 轻微视觉反馈：白闪/震动在预览中体现为偏移/抖动
        if fx_id == "fx.shake" {
            layer.x += 6.0;
        }
    }
    let max_end = duration_sec(&local.comp_dur);
    layer.end = layer.end.max((head + 2.0).min(max_end));
    local.dirty = true;
    st.toast(ToastLevel::Success, &format!("已把「{}」添加到图层「{}」", name, layer.name));
}

fn extract_fx_id(payload: &str) -> Option<String> {
    if payload.starts_with('<') {
        if let Some(k) = payload.find("\"预设\":\"") {
            let rest = &payload[k + 7..];
            if let Some(e) = rest.find('"') {
                return Some(rest[..e].to_string());
            }
        }
        return None;
    }
    if payload.contains('.') {
        Some(payload.to_string())
    } else {
        None
    }
}

fn draw_media_bin(ui: &mut Ui, t: &Tokens, local: &mut CompLocal, st: &mut AppState, area: Rect) {
    let clip = ui.clip_rect();
    let items = [
        ("背景 · 雪夜街道", "场景", "bg_street"),
        ("背景 · 宅邸大厅", "场景", "bg_hall"),
        ("立绘 · 小白", "角色", "bai-normal"),
        ("立绘 · 小黑", "角色", "hei-normal"),
        ("文字 · 标题字幕", "文字", "字幕"),
    ];
    widgets::draw_text(ui, clip, Rect::from_min_size(area.min, Vec2::new(area.width(), 22.0)), "工程素材（点击加入时间轴新图层）", 11.0, t.fg2, Align2::LEFT_CENTER);
    for (i, (label, kind, src)) in items.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(area.left(), area.top() + 28.0 + i as f32 * 34.0), Vec2::new(area.width() - 10.0, 30.0));
        if widgets::button(ui, ("cm-bin-item", i), r, label, BtnStyle::Secondary, t, true).clicked() {
            add_layer_from_bin(local, kind, src, label, st);
        }
    }
}

pub fn add_layer_from_bin(local: &mut CompLocal, kind: &str, src: &str, label: &str, st: &mut AppState) {
    let dur = duration_sec(&local.comp_dur);
    let mut l = StageLayer {
        id: local.next_layer_id,
        name: format!("{}{}", label, local.layers.len() + 1),
        kind: kind.to_string(),
        src: src.to_string(),
        fx: String::new(),
        visible: true,
        lock: false,
        x: if kind == "角色" { (local.layers.len() as f32 % 2.0 - 0.5) * 360.0 } else { 0.0 },
        y: if kind == "文字" { -150.0 } else { 0.0 },
        scale: if kind == "角色" { 1.0 } else { 1.0 },
        rot: 0.0,
        opacity: 100.0,
        start: local.head_sec.min((dur - 0.5).max(0.0)),
        end: dur,
        props_anim: [false; 4],
        prop_keys: Default::default(),
        curve_json: serde_json::json!({"p": {"x": 0.0, "y": 0.0, "s": 100.0, "r": 0.0, "o": 100.0}}),
        effects: Vec::new(),
    };
    local.next_layer_id += 1;
    if kind == "文字" {
        l.src = label.to_string();
    }
    local.layers.push(l);
    local.sel_layer = local.layers.len() - 1;
    local.dirty = true;
    st.toast(ToastLevel::Success, &format!("已添加图层「{}」", label));
}

fn draw_slot_tree(ui: &mut Ui, t: &Tokens, es: &mut crate::uistate::EchoUi, local: &mut CompLocal, st: &mut AppState, area: Rect) {
    let clip = ui.clip_rect();
    bold(ui, clip, Rect::from_min_size(area.min, Vec2::new(area.width() - 24.0, 22.0)), &format!("上场容器 · {}", local.layers.iter().filter(|l| l.visible).count()), 12.0, t.fg1, Align2::LEFT_CENTER);
    for (i, l) in local.layers.iter().enumerate().take(14) {
        let r = Rect::from_min_size(Pos2::new(area.left(), area.top() + 28.0 + i as f32 * 28.0), Vec2::new(area.width() - 8.0, 25.0));
        if widgets::button(ui, ("cm-slot-btn", i), r, &format!("{} · {}", l.kind, l.name), BtnStyle::Tab(local.sel_layer == i), t, true).clicked() {
            local.sel_layer = i;
            local.insp_tab = 1;
        }
    }
    let go_r = Rect::from_min_size(Pos2::new(area.left(), area.bottom() - 38.0), Vec2::new(area.width() - 12.0, 30.0));
    if widgets::button(ui, "cm-goto-rack", go_r, "管理容器（编辑容器页）", BtnStyle::Primary, t, true).clicked() {
        es.composer_tab = 1;
    }
    let _ = st;
}


fn ensure_curve_seeded(layer: &mut StageLayer, prop_token: &str) {
    use crate::ae_graph_editor::{apply_curves_to_layer, keys_of_target, KeyTarget, Keyframe};
    let prop = prop_token.strip_prefix("p:").unwrap_or("x");
    let target = KeyTarget::prop(prop);
    let mut ks = keys_of_target(&layer.curve_json, &target);
    let cur_v = match prop {
        "x" => layer.x as f64, "y" => layer.y as f64, "s" => layer.scale as f64 * 100.0,
        "r" => layer.rot as f64, _ => layer.opacity as f64,
    };
    if ks.is_empty() {
        ks.push(Keyframe { t: 0.0, v: if prop == "x" { cur_v - 300.0 } else { cur_v }, e: "平滑".to_string(), slope_in: None, slope_out: None, is_track: true });
        ks.push(Keyframe { t: 60.0, v: cur_v + if prop == "x" { 300.0 } else { 0.0 }, e: "平滑".to_string(), slope_in: None, slope_out: None, is_track: true });
        apply_curves_to_layer(&mut layer.curve_json, &target, &ks);
    } else if ks.len() == 1 {
        let only = ks.pop().unwrap();
        if only.t >= 45.0 {
            let k0 = Keyframe { t: 0.0, v: cur_v - if prop == "x" { 300.0 } else { 0.0 }, e: only.e.clone(), slope_in: None, slope_out: None, is_track: true };
            ks.push(k0);
            ks.push(only);
        } else {
            let k1 = Keyframe { t: 60.0, v: if prop == "x" { only.v + 320.0 } else { only.v }, e: only.e.clone(), slope_in: None, slope_out: None, is_track: true };
            ks.push(only);
            ks.push(k1);
        }
        // 移除已有旧 track 槽，让 apply_curves_to_layer 重建并写入完整的新 keys 列表
        if let Some(at) = layer.curve_json.get_mut("extra").and_then(|e| e.get_mut("animTracks")).and_then(|v| v.as_object_mut()) {
            at.remove(prop);
        }
        if let Some(at) = layer.curve_json.get_mut("animTracks").and_then(|v| v.as_object_mut()) {
            at.remove(prop);
        }
        apply_curves_to_layer(&mut layer.curve_json, &target, &ks);
    }
}

fn interp_layer_pose(l: &StageLayer, t_frames: f32) -> (f32, f32, f32, f32, f32) {
    use crate::ae_graph_editor::{eval_curve, KeyTarget};
    let has_keys = l.curve_json.get("keys").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false)
        || l.curve_json.get("extra").and_then(|e| e.get("animTracks")).is_some();
    if !has_keys { return (l.x, l.y, l.scale * 100.0, l.rot, l.opacity); }
    (
        eval_curve(&l.curve_json, &KeyTarget::prop("x"), t_frames as f64) as f32,
        eval_curve(&l.curve_json, &KeyTarget::prop("y"), t_frames as f64) as f32,
        eval_curve(&l.curve_json, &KeyTarget::prop("s"), t_frames as f64) as f32,
        eval_curve(&l.curve_json, &KeyTarget::prop("r"), t_frames as f64) as f32,
        eval_curve(&l.curve_json, &KeyTarget::prop("o"), t_frames as f64) as f32,
    )
}

fn draw_preview(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, local: &mut CompLocal, mid: Rect) {
    let fps_dur = 30.0_f32;
    let clip = ui.clip_rect();
    let vp_h = (mid.height() - 36.0).max(80.0);
    let vp = Rect::from_min_size(mid.min, Vec2::new(mid.width(), vp_h));
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(vp, 0.0, Color32::from_rgb(0x23, 0x25, 0x28));

    // 16:9 画面框
    let margin = 10.0;
    let avail_w = (vp.width() - margin * 2.0).max(60.0);
    let avail_h = (vp.height() - margin * 2.0).max(40.0);
    let mut sw = avail_w.min(avail_h * 16.0 / 9.0);
    let mut sh = sw * 9.0 / 16.0;
    if sh > avail_h {
        sh = avail_h;
        sw = sh * 16.0 / 9.0;
    }
    let base_stage = Rect::from_center_size(Pos2::new(vp.center().x + local.pan[0], vp.center().y + local.pan[1]), Vec2::new(sw, sh));

    // 找底图图层（第一个可见的场景层）
    let base_idx = local.layers.iter().position(|l| l.kind == "场景" && l.visible);
    let base_rect = if let Some(bi) = base_idx {
        let bl = &local.layers[bi];
        let off = Vec2::new(bl.x * sw / 1920.0, bl.y * sh / 1080.0);
        Rect::from_center_size(base_stage.center() + off, base_stage.size() * bl.scale.max(0.05))
    } else {
        base_stage
    };
    let saved_clip = ui.clip_rect();
    ui.set_clip_rect(saved_clip.intersect(base_stage).intersect(vp));
    let is_snow_street = base_idx.map(|bi| local.layers[bi].src != "bg_hall" && local.layers[bi].src != "书房").unwrap_or(true);
    let has_pixel_stage = mw_ui_core::stage_bridge::enabled() && st.backend.kind() != "offline-demo" && st.doc_raw.is_some();
    if is_snow_street && !has_pixel_stage {
        composer_model_or_self_backdrop(ui, base_rect);
    } else {
        stage_view::draw_stage(ui, base_rect, st, StageOpts { grid: false, safe: false, coords: false, show_subtitle_fallback: false });
    }
    ui.set_clip_rect(saved_clip);

    // 叠加非底图可见图层（角色/文字/效果），应用位移、缩放、旋转与透明度
    for (i, l) in local.layers.iter().enumerate() {
        if !l.visible || Some(i) == base_idx || local.head_sec < l.start - 0.01 || local.head_sec > l.end + 0.01 {
            continue;
        }
        let (lx, ly, ls, lr, lo) = interp_layer_pose(l, local.head_sec * fps_dur);
        let cx = base_stage.center().x + lx * sw / 1920.0;
        let cy = base_stage.center().y + ly * sh / 1080.0;
        // 透明度叠加到 tint alpha
        let alpha = (lo / 100.0 * 255.0).clamp(0.0, 255.0) as u8;
        let lp = ui.painter().with_clip_rect(clip.intersect(base_stage));
        if l.kind == "角色" || l.kind == "常驻立绘" {
            let key = if l.src.starts_with("bai") || l.src.starts_with("hei") { l.src.clone() } else { "bai-normal".to_string() };
            let tex = es.assets.portrait(ui.ctx(), &key).cloned();
            let h = base_stage.height() * 0.86 * (ls / 100.0).abs().min(4.0);
            let w = h * 0.74;
            let dst = Rect::from_center_size(Pos2::new(cx, cy + base_stage.height() * 0.06), Vec2::new(w, h));
            if let Some(t) = tex {
                lp.image(t.id(), dst, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::from_rgba_unmultiplied(255, 255, 255, alpha));
            }
            if lr.abs() > 0.5 {
                widgets::draw_text(ui, clip.intersect(base_stage), Rect::from_center_size(Pos2::new(dst.center().x, dst.top() - 8.0), Vec2::new(70.0, 16.0)), &format!("↻ {:.0}°", lr), 10.0, Color32::from_rgb(0x6f, 0xd4, 0xff), Align2::CENTER_CENTER);
            }
        } else if l.kind == "文字" {
            let fs = (28.0_f32 * (ls / 100.0)).clamp(10.0, 96.0);
            let txt = if l.src.is_empty() { &l.name } else { &l.src };
            widgets::draw_bold(ui, clip.intersect(base_stage), Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(base_stage.width() * 0.9, fs * 1.4)), txt, fs, Color32::from_rgba_unmultiplied(255, 255, 255, alpha), Align2::CENTER_CENTER);
        } else if l.kind == "效果" {
            let tint = Color32::from_rgba_unmultiplied(21, 140, 186, ((100.0 - l.opacity.min(100.0)) * 0.4) as u8 + 18);
            lp.rect_filled(base_stage, 0.0, tint);
            for fx in &l.effects {
                if fx.fx_id.contains("flash") || fx.name.contains("闪") {
                    lp.rect_filled(base_stage, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, (alpha / 3) as u8));
                }
            }
        }
        let _ = cx;
        let _ = cy;
    }
    // 安全区与外框
    let p = ui.painter().with_clip_rect(clip);
    if local.safe {
        let sr = Rect::from_center_size(base_stage.center(), base_stage.size() * 0.9);
        p.rect_stroke(sr, 0.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 90)));
        let sr2 = Rect::from_center_size(base_stage.center(), base_stage.size() * 0.8);
        p.rect_stroke(sr2, 0.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 55)));
    }
    p.rect_stroke(base_stage, 0.0, Stroke::new(1.0, Color32::from_rgb(0x99, 0xa4, 0xae)));

    // 画布鼠标交互：按当前工具（选择移动图层 / 抓手平移 / 缩放改 scale / 旋转改 rot）
    let inter = ui.interact(base_stage, ui.id().with("cm-canvas-inter"), Sense::click_and_drag());
    if inter.clicked() {
        if let Some(pos) = inter.interact_pointer_pos() {
            // 命中最上层可见非底图层
            let mut hit = None;
            for (i, l) in local.layers.iter().enumerate().rev() {
                if !l.visible || local.head_sec < l.start || local.head_sec > l.end {
                    continue;
                }
                let c = Pos2::new(base_stage.center().x + l.x * sw / 1920.0, base_stage.center().y + l.y * sh / 1080.0);
                let hw = if l.kind == "场景" { base_stage.width() * 0.5 } else { 140.0 * l.scale.abs() };
                let hh = if l.kind == "场景" { base_stage.height() * 0.5 } else { 200.0 * l.scale.abs() };
                if (pos.x - c.x).abs() < hw && (pos.y - c.y).abs() < hh {
                    hit = Some(i);
                    break;
                }
            }
            if let Some(h) = hit {
                local.sel_layer = h;
            }
        }
    }
    if inter.dragged() && !local.layers.is_empty() {
        let d = inter.drag_delta();
        if local.tool == 1 {
            local.pan[0] += d.x;
            local.pan[1] += d.y;
        } else {
            local.sel_layer = local.sel_layer.min(local.layers.len() - 1);
            let l = &mut local.layers[local.sel_layer];
            if !l.lock {
                if local.tool == 2 {
                    l.scale = (l.scale + d.y * -0.004).clamp(0.2, 3.0);
                } else if local.tool == 3 {
                    l.rot = (l.rot + d.x * 0.5).rem_euclid(360.0);
                } else {
                    l.x += d.x * 1920.0 / sw;
                    l.y += d.y * 1080.0 / sh;
                    local.dirty = true;
                }
            }
        }
    }

    // 选中图层高亮框 + 锚点 + 四角手柄（仅当非场景或在场景上显示细框）
    if !local.layers.is_empty() {
        let li = local.sel_layer.min(local.layers.len() - 1);
        let l = &local.layers[li];
        if l.visible {
            let c = Pos2::new(base_stage.center().x + l.x * sw / 1920.0, base_stage.center().y + l.y * sh / 1080.0);
            let sel_sz = if l.kind == "场景" {
                base_stage.size() * l.scale.max(0.2)
            } else {
                Vec2::new(200.0 * l.scale.abs(), 300.0 * l.scale.abs()).min(base_stage.size())
            };
            let sr = Rect::from_center_size(c, sel_sz).intersect(base_stage);
            let sel_p = ui.painter().with_clip_rect(clip.intersect(base_stage));
            sel_p.rect_stroke(sr, 0.0, Stroke::new(1.0, Color32::from_rgb(0x15, 0x8c, 0xba)));
            if local.tool == 4 || local.tool == 0 {
                sel_p.circle_filled(c, 4.0, Color32::from_rgb(0x15, 0x8c, 0xba));
                sel_p.circle_stroke(c, 4.0, Stroke::new(1.0, Color32::WHITE));
            }
            for hp in [sr.left_top(), sr.right_top(), sr.left_bottom(), sr.right_bottom(), sr.center_top(), sr.center_bottom(), Pos2::new(sr.left(), sr.center().y), Pos2::new(sr.right(), sr.center().y)] {
                let hr = Rect::from_center_size(hp, Vec2::splat(6.0));
                sel_p.rect_filled(hr, 0.0, Color32::WHITE);
                sel_p.rect_stroke(hr, 0.0, Stroke::new(1.0, Color32::from_rgb(0x15, 0x8c, 0xba)));
            }
            if local.path_on && l.props_anim.iter().any(|&a| a) {
                // 运动路径示意线
                sel_p.line_segment([Pos2::new(c.x - 30.0, c.y), Pos2::new(c.x + 30.0, c.y)], Stroke::new(1.0, Color32::from_rgb(0x8a, 0xd8, 0xff)));
            }
        }
    }

    // 底部 36px 播放条 .cm-player
    let pr = Rect::from_min_max(Pos2::new(mid.left(), vp.bottom()), Pos2::new(mid.right(), vp.bottom() + 36.0));
    ui.painter().with_clip_rect(clip).rect_filled(pr, 0.0, Color32::from_rgb(0xf0, 0xf0, 0xf0));
    widgets::hline(ui, clip, pr.top() + 0.5, pr.left(), pr.right(), t.line1);
    let dur = duration_sec(&local.comp_dur);
    let clock = format!("{:.2}s / {:.2}s", local.head_sec.min(dur), dur);
    let clock_r = Rect::from_min_size(Pos2::new(pr.center().x - 165.0, pr.top() + 7.0), Vec2::new(132.0, 22.0));
    ui.painter().with_clip_rect(clip).rect_filled(clock_r, 1.0, t.bg_sunken);
    widgets::draw_text(ui, clip, clock_r, &clock, 12.0, t.accent_ink, Align2::CENTER_CENTER);
    let play_r = Rect::from_min_size(Pos2::new(pr.center().x + 2.0, pr.top() + 5.0), Vec2::new(34.0, 26.0));
    let pl_resp = ui.interact(play_r, ui.id().with("cm-play-btn"), Sense::click());
    ui.painter().with_clip_rect(clip).rect_filled(play_r, 1.0, t.solid);
    svgicon::draw(&ui.painter().with_clip_rect(clip), play_r.shrink(8.0), if st.playing { "pause" } else { "play" }, Color32::WHITE, 1.8);
    if pl_resp.clicked() {
        st.playing = !st.playing;
    }
    if st.playing {
        let now = ui.input(|i| i.time);
        if local.last_sec < 0.0 {
            local.last_sec = now;
        }
        let dt = (now - local.last_sec).max(0.0).min(0.2) as f32;
        local.head_sec = (local.head_sec + dt * 1.0).min(dur);
        local.last_sec = now;
        if local.head_sec >= dur {
            local.head_sec = 0.0;
            st.playing = false;
        }
        ui.ctx().request_repaint();
    } else {
        local.last_sec = -1.0;
    }
}

fn draw_timeline(ui: &mut Ui, st: &mut AppState, t: &Tokens, local: &mut CompLocal, br: Rect) {
    let clip = ui.clip_rect();
    // 35px 工具行
    let tools = Rect::from_min_size(br.min, Vec2::new(br.width(), 35.0));
    ui.painter().with_clip_rect(clip).rect_filled(tools, 0.0, Color32::from_rgb(0xe3, 0xe3, 0xe3));
    widgets::hline(ui, clip, tools.bottom() - 0.5, tools.left(), tools.right(), t.line1);
    bold(ui, clip, Rect::from_min_size(Pos2::new(tools.left() + 10.0, tools.top() + 9.0), Vec2::new(64.0, 16.0)), "图层时间轴", 11.0, t.fg1, Align2::LEFT_CENTER);
    if widgets::button(ui, "tl-add-layer", Rect::from_min_size(Pos2::new(tools.left() + 82.0, tools.top() + 5.0), Vec2::new(74.0, 25.0)), "+ 新图层", BtnStyle::Chip, t, true).clicked() {
        add_layer_from_bin(local, "角色", "bai-normal", "角色图层", st);
    }
    if widgets::button(ui, "tl-dup", Rect::from_min_size(Pos2::new(tools.left() + 162.0, tools.top() + 5.0), Vec2::new(58.0, 25.0)), "复制层", BtnStyle::Ghost, t, true).clicked() {
        if !local.layers.is_empty() {
            let mut l = local.layers[local.sel_layer.min(local.layers.len() - 1)].clone();
            l.id = local.next_layer_id;
            local.next_layer_id += 1;
            l.name = format!("{} 副本", l.name);
            local.layers.insert(local.sel_layer + 1, l);
            local.sel_layer += 1;
            local.dirty = true;
        }
    }
    if widgets::button(ui, "tl-del", Rect::from_min_size(Pos2::new(tools.left() + 226.0, tools.top() + 5.0), Vec2::new(52.0, 25.0)), "删除", BtnStyle::Ghost, t, local.layers.len() > 1).clicked() {
        if local.layers.len() > 1 {
            local.layers.remove(local.sel_layer.min(local.layers.len() - 1));
            local.sel_layer = local.sel_layer.min(local.layers.len() - 1);
            local.dirty = true;
        }
    }
    let fx_r = Rect::from_min_size(Pos2::new(tools.right() - 352.0, tools.top() + 5.0), Vec2::new(88.0, 25.0));
    if widgets::button(ui, "tl-fx-console-btn", fx_r, "FX 快捷特效", BtnStyle::Chip, t, true)
        .on_hover_text("呼出 FX Console 快捷特效面板（Ctrl+Space / Ctrl+Shift+Space）").clicked() {
        ui.ctx().data_mut(|d| {
            let mut fx: crate::fx_console::FxConsoleState = d.get_temp(egui::Id::new("mw-fx-console-state")).unwrap_or_default();
            fx.toggle();
            fx.refresh_visible();
            d.insert_temp(egui::Id::new("mw-fx-console-state"), fx);
        });
    }
    let graph_btn_r = Rect::from_min_size(Pos2::new(tools.right() - 258.0, tools.top() + 5.0), Vec2::new(88.0, 25.0));
    let prev_fq_w = (graph_btn_r.left() - tools.left() - 292.0).max(0.0);
    let _ = prev_fq_w;
    if widgets::button(ui, "tl-graph-toggle", graph_btn_r, if local.graph_open { "收起曲线图" } else { "曲线图" }, if local.graph_open { BtnStyle::Tab(true) } else { BtnStyle::Chip }, t, !local.layers.is_empty()).clicked() {
        local.graph_open = !local.graph_open;
        if local.graph_open && !local.layers.is_empty() {
            let sel = local.sel_layer.min(local.layers.len() - 1);
            ensure_curve_seeded(&mut local.layers[sel], local.graph_state.prop_token.as_str());
        }
    }
    let left_hdr_w = 378.0f32.min(br.width() * 0.42);
    let fq = Rect::from_min_size(Pos2::new(tools.right() - 166.0, tools.top() + 5.0), Vec2::new(158.0, 25.0));
    if fq.left() > tools.left() + 286.0 {
        widgets::text_input(ui, t, fq, "cm-tl-filter", &mut local.tl_filter, "筛选图层…");
    }
    let dur = duration_sec(&local.comp_dur);
    // 标尺与轨道区
    let area = Rect::from_min_max(Pos2::new(br.left(), tools.bottom()), br.max);
    let ruler = Rect::from_min_size(area.min, Vec2::new(area.width(), 26.0));
    ui.painter().with_clip_rect(clip).rect_filled(ruler, 0.0, Color32::from_rgb(0xe6, 0xe6, 0xe6));
    widgets::hline(ui, clip, ruler.bottom() - 0.5, ruler.left(), ruler.right(), t.line1);
    let tx0 = area.left() + left_hdr_w;
    let tw = (area.right() - tx0).max(50.0);
    // 左侧固定标题栏
    ui.painter().with_clip_rect(clip).rect_filled(Rect::from_min_max(area.min, Pos2::new(tx0, area.bottom())), 0.0, Color32::from_rgb(0xf0, 0xf0, 0xf0));
    widgets::vline(ui, clip, tx0, area.top(), area.bottom(), t.line1);
    let cols_lbl = ["显", "独", "锁", "#", "源名称"];
    let col_x = [12.0, 30.0, 48.0, 68.0, 86.0];
    for (s, ox) in cols_lbl.iter().zip(col_x.iter()) {
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(area.left() + ox, ruler.top()), Vec2::new(50.0, 25.0)), s, 11.0, t.fg2, Align2::LEFT_CENTER);
    }

    // 标尺刻度
    let secs = dur.ceil().max(1.0) as i32;
    let steps = (secs * 2).min(40);
    for k in 0..=steps {
        let tsec = k as f32 * 0.5;
        if tsec > dur + 0.01 {
            break;
        }
        let x = tx0 + (tsec / dur) * tw;
        ui.painter().with_clip_rect(clip).line_segment([Pos2::new(x, ruler.top() + 12.0), Pos2::new(x, ruler.bottom())], Stroke::new(1.0, t.line2));
        if k % 1 == 0 {
            let lbl = if dur >= 8.0 { format!("{:.0}.00s", tsec) } else { format!("{:.2}s", tsec) };
            widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x + 3.0, ruler.top() + 3.0), Vec2::new(50.0, 14.0)), &lbl, 10.0, t.fg2, Align2::LEFT_CENTER);
        }
    }

    // 图层行（高 24）
    let row_h = 24.0;
    let rows_area = Rect::from_min_max(Pos2::new(area.left(), ruler.bottom()), area.max);
    let fterm = local.tl_filter.trim().to_lowercase();
    let mut row_y = rows_area.top();
    for i in 0..local.layers.len() {
        let l = local.layers[i].clone();
        let l = &l;
        if !fterm.is_empty() && !l.name.to_lowercase().contains(&fterm) {
            continue;
        }
        if row_y + row_h > area.bottom() {
            break;
        }
        let rr = Rect::from_min_size(Pos2::new(area.left(), row_y), Vec2::new(area.width(), row_h));
        let sel = local.sel_layer == i;
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(rr, 0.0, if sel { Color32::from_rgb(0xde, 0xe8, 0xec) } else { t.bg_raised });
        widgets::hline(ui, clip, rr.bottom() - 0.5, rr.left(), rr.right(), Color32::from_rgb(0xe3, 0xe3, 0xe3));
        let row_resp = ui.interact(Rect::from_min_max(Pos2::new(area.left() + 74.0, rr.top()), Pos2::new(rr.right(), rr.bottom())), ui.id().with(("tl-row", i)), Sense::click());
        if row_resp.clicked() {
            local.sel_layer = i;
        }
        // 显隐 / 锁 / 序号 / 名称
        let eye_r = Rect::from_min_size(Pos2::new(rr.left() + 10.0, rr.center().y - 7.0), Vec2::splat(14.0));
        if ui.interact(eye_r, ui.id().with(("tl-eye", i)), Sense::click()).clicked() {
            local.layers[i].visible = !local.layers[i].visible;
        }
        svgicon::draw(&p, eye_r, if l.visible { "eye" } else { "eye-off" }, t.fg2, 1.5);
        let lock_r = Rect::from_min_size(Pos2::new(rr.left() + 46.0, rr.center().y - 7.0), Vec2::splat(14.0));
        if ui.interact(lock_r, ui.id().with(("tl-lock", i)), Sense::click()).clicked() {
            local.layers[i].lock = !local.layers[i].lock;
        }
        svgicon::draw(&p, lock_r, if l.lock { "lock" } else { "unlock" }, t.fg2, 1.5);
        let any_anim = l.props_anim.iter().any(|&a| a) || l.effects.iter().any(|e| e.anim);
        svgicon::draw(&p, Rect::from_min_size(Pos2::new(rr.left() + 30.0, rr.center().y - 6.0), Vec2::splat(12.0)), "stopwatch", if any_anim { t.solid } else { t.fg3 }, 1.4);
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(rr.left() + 66.0, rr.top()), Vec2::new(18.0, row_h)), &format!("{}", i + 1), 10.0, t.fg3, Align2::CENTER_CENTER);
        // 类型小图标
        let ic = match l.kind.as_str() { "场景" => "image", "角色" | "常驻立绘" => "user", "文字" => "text", _ => "sparkle" };
        svgicon::draw(&p, Rect::from_min_size(Pos2::new(rr.left() + 84.0, rr.center().y - 7.0), Vec2::splat(14.0)), ic, t.accent_ink, 1.5);
        widgets::draw_text_fit(ui, clip, Rect::from_min_max(Pos2::new(rr.left() + 103.0, rr.top()), Pos2::new(tx0 - 8.0, rr.bottom())), &l.name, 11.0, if sel { t.accent_ink } else { t.fg1 }, Align2::LEFT_CENTER);

        // 图层色条（bar）：点击跳转帧
        let bx0 = tx0 + (l.start.max(0.0) / dur).min(1.0) * tw;
        let bx1 = tx0 + (l.end.min(dur).max(l.start + 0.05) / dur).min(1.0) * tw;
        let bar_r = Rect::from_min_max(Pos2::new(bx0 + 1.0, rr.top() + 3.0), Pos2::new(bx1.max(bx0 + 6.0) - 1.0, rr.bottom() - 3.0));
        let bar_fill = match l.kind.as_str() {
            "场景" => Color32::from_rgb(0xa8, 0xd4, 0xbe),
            "角色" | "常驻立绘" => Color32::from_rgb(0x9f, 0xc4, 0xe0),
            "文字" => Color32::from_rgb(0xe2, 0xcb, 0x9a),
            _ => Color32::from_rgb(0xd3, 0xb2, 0xe0),
        };
        let bar_resp = ui.interact(bar_r, ui.id().with(("tl-bar", i)), Sense::click_and_drag());
        p.rect_filled(bar_r, 2.0, if sel { bar_fill } else { bar_fill.gamma_multiply(0.92) });
        p.rect_stroke(bar_r.shrink(0.5), 2.0, Stroke::new(1.0, if sel { t.solid } else { bar_fill.gamma_multiply(0.7) }));
        let p_clip = ui.painter().with_clip_rect(clip.intersect(bar_r));
        p_clip.rect_filled(Rect::from_min_size(bar_r.min, Vec2::new(10.0, bar_r.height())), 0.0, bar_fill);
        p_clip.rect_filled(Rect::from_min_max(Pos2::new(bar_r.right() - 10.0, bar_r.top()), bar_r.max), 0.0, bar_fill);
        widgets::draw_text_fit(ui, clip.intersect(bar_r.shrink(6.0)), bar_r.shrink2(Vec2::new(8.0, 0.0)), &l.name, 10.0, Color32::from_rgb(0x1b, 0x35, 0x40), Align2::LEFT_CENTER);
        if bar_resp.clicked() {
            local.sel_layer = i;
            if let Some(pos) = bar_resp.interact_pointer_pos() {
                local.head_sec = (((pos.x - tx0) / tw) * dur).clamp(0.0, dur);
            }
        }
        if bar_resp.dragged() {
            if let Some(pos) = bar_resp.interact_pointer_pos() {
                local.head_sec = (((pos.x - tx0) / tw) * dur).clamp(0.0, dur);
            }
        }
        // 关键帧菱形标记
        for (_, kfs) in l.props_anim.iter().zip(l.prop_keys.iter()).filter(|(a, _)| **a) {
            for &kt in kfs {
                if kt >= l.start - 0.01 && kt <= l.end + 0.01 {
                    let kx = tx0 + (kt / dur) * tw;
                    let ky = bar_r.center().y;
                    p.add(egui::Shape::convex_polygon(vec![Pos2::new(kx, ky - 4.0), Pos2::new(kx + 4.0, ky), Pos2::new(kx, ky + 4.0), Pos2::new(kx - 4.0, ky)], Color32::from_rgb(0xf5, 0xa6, 0x23), Stroke::new(0.8, Color32::WHITE)));
                }
            }
        }
        row_y += row_h;
    }

    // 播放头条 + 蓝色播放头（#158cba，2px，可拖动）
    let playhead_x = tx0 + (local.head_sec.clamp(0.0, dur) / dur) * tw;
    let ph_x = playhead_x.clamp(tx0, tx0 + tw);
    let play_col = Color32::from_rgb(0x15, 0x8c, 0xba);
    let head_zone = Rect::from_min_max(Pos2::new((ph_x - 8.0).max(tx0), ruler.top()), Pos2::new((ph_x + 8.0).min(tx0 + tw), area.bottom()));
    let ph_resp = ui.interact(head_zone, ui.id().with("cm-playhead"), Sense::click_and_drag());
    if ph_resp.dragged() || ph_resp.clicked() {
        if let Some(pos) = ph_resp.interact_pointer_pos() {
            local.head_sec = (((pos.x - tx0) / tw).clamp(0.0, 1.0)) * dur;
            st.playhead_frame = (local.head_sec * st.fps() as f32) as u32;
        }
    }
    let p = ui.painter().with_clip_rect(clip);
    p.line_segment([Pos2::new(ph_x, ruler.top() + 12.0), Pos2::new(ph_x, area.bottom())], Stroke::new(2.0, play_col));
    p.add(egui::Shape::convex_polygon(
        vec![Pos2::new(ph_x - 5.0, ruler.top() + 1.0), Pos2::new(ph_x + 5.0, ruler.top() + 1.0), Pos2::new(ph_x + 5.0, ruler.top() + 8.0), Pos2::new(ph_x, ruler.top() + 14.0), Pos2::new(ph_x - 5.0, ruler.top() + 8.0)],
        play_col,
        Stroke::NONE,
    ));
}

fn composer_model_or_self_backdrop(ui: &Ui, rect: Rect) {
    crate::composer::composer_model::draw_snow_backdrop(&ui.painter().with_clip_rect(rect), rect);
}

#[allow(dead_code)]
fn draw_snow_street_tex(ui: &Ui, rect: Rect) {
    static TEX: std::sync::OnceLock<std::sync::Mutex<Option<egui::TextureHandle>>> = std::sync::OnceLock::new();
    let cell = TEX.get_or_init(|| std::sync::Mutex::new(None));
    let mut g = cell.lock().ok();
    let tex = if let Some(m) = g.as_mut() {
        if m.is_none() {
            if let Ok(rgba) = image::load_from_memory(include_bytes!("stage_frame20.png")).map(|im| im.to_rgba8()) {
                let (w, h) = rgba.dimensions();
                let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
                **m = Some(ui.ctx().load_texture("sb-snow-street-bg", ci, egui::TextureOptions::LINEAR));
            }
        }
        m.clone()
    } else {
        None
    };
    if let Some(t) = tex {
        ui.painter().with_clip_rect(rect).image(t.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
    } else {
        ui.painter().with_clip_rect(rect).rect_filled(rect, 0.0, Color32::from_rgb(0x10, 0x1a, 0x28));
    }
}
