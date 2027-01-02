//! 专业模式面板体：素材库（`#library`）、属性检查器（`#inspector`）、剧本坞（`#scriptDock`）。

use super::{c, ghost_btn, icon_btn_id, sub, Pal, ProLocal};
use crate::{model, normal, svgicon, widgets};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, TextureHandle, Ui, Vec2};
use mw_ui_core::cardmodel::{self, CardModel};
use mw_ui_core::showzh;
use mw_ui_core::state::{AppState, Modal, ToastLevel};
use mw_ui_core::tokens::Tokens;

pub(crate) fn outer_box(ui: &Ui, rect: Rect, pal: &Pal) {
    widgets::panel(ui, rect, pal.surface, 2.0, Some(pal.line));
}

fn sync_lib_tab(_st: &AppState, es: &mut crate::uistate::EchoUi, local: &mut ProLocal) {
    // 左栏 rail「素材库」在 shell.rs 中写入 es.lib_tab = 2（scene）。
    // 首次进入或外部改动时同步：es.lib_tab 0=layers 1=cast(初始) 2=scene 3=audio 4=video 5=style
    if !local.lib_synced {
        local.lib_tab = 1;
        es.lib_tab = 1;
        local.lib_synced = true;
    } else if es.lib_tab != local.lib_tab && !(es.lib_tab == 0 && local.lib_tab == 1 && es.frames < 3) {
        local.lib_tab = es.lib_tab.min(5);
    }
}

// ============================ 素材库 ============================
const LIB_TABS: [(&str, &str); 6] = [
    ("当前图层使用预览", "layers"),
    ("角色立绘", "user"),
    ("场景", "image"),
    ("音频素材", "music"),
    ("视频", "film"),
    ("特效箱子", "wand"),
];

pub fn draw_library(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, rect: Rect, pal: &Pal, local: &mut ProLocal) {
    sync_lib_tab(st, es, local);
    outer_box(ui, rect, pal);
    let clip = ui.clip_rect();
    let head = sub(rect, 0.0, 0.0, rect.width(), 32.0);
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(head, 0.0, pal.surface);
    widgets::hline(ui, clip, head.bottom() - 0.5, head.left(), head.right(), pal.line);
    svgicon::draw(&p, sub(head, 10.0, 9.0, 14.0, 14.0), "folder", pal.fg2, 1.85);
    widgets::draw_bold(ui, clip, sub(head, 28.0, 0.0, 90.0, 32.0), "素材库", 12.0, pal.fg1, Align2::LEFT_CENTER);
    if icon_btn_id(ui, "lib-import", sub(head, head.width() - 31.0, 4.0, 23.0, 23.0), "import", pal, false, "导入素材（登记本地素材到媒体表）") {
        let mut imp = load_import_state(ui.ctx());
        imp.open = true;
        save_import_state(ui.ctx(), imp);
    }

    // #libTabs：先画激活 tab，紧接着下方画 #libBody，再画剩余 tab
    let tabs_top = head.bottom() + 5.0;
    let active = local.lib_tab.min(5);
    let foot_top = rect.bottom() - 40.0;
    let mut y = tabs_top;
    let list_w = (rect.width() - 12.0).max(60.0);
    for i in 0..6 {
        let tb = Rect::from_min_size(Pos2::new(rect.left() + 6.0, y), Vec2::new(list_w, 28.0));
        let (label, icon) = LIB_TABS[i];
        let is_act = i == active;
        let resp = ui.interact(tb, ui.id().with(("lib-tab", i)), Sense::click());
        let bg = if is_act { pal.accent } else if resp.hovered() { pal.head } else { Color32::TRANSPARENT };
        let fg = if is_act { pal.white } else { pal.fg2 };
        ui.painter().with_clip_rect(clip).rect_filled(tb, 0.0, bg);
        svgicon::draw(&p, Rect::from_center_size(Pos2::new(tb.left() + 14.0, tb.center().y), Vec2::splat(13.0)), icon, fg, 1.85);
        if is_act {
            widgets::draw_bold(ui, clip, sub(tb, 28.0, 0.0, tb.width() - 32.0, tb.height()), label, 12.0, fg, Align2::LEFT_CENTER);
        } else {
            widgets::draw_text(ui, clip, sub(tb, 28.0, 0.0, tb.width() - 32.0, tb.height()), label, 12.0, fg, Align2::LEFT_CENTER);
        }
        if resp.clicked() {
            local.lib_tab = i;
            es.lib_tab = i;
            local.lib_body_scroll = 0.0;
        }
        y += 30.0;
        if i == active {
            let lib_h = (foot_top - 6.0 - y - (5usize.saturating_sub(active)) as f32 * 30.0).max(105.0);
            let lr = Rect::from_min_size(Pos2::new(rect.left() + 18.0, y), Vec2::new((rect.width() - 25.0).max(40.0), lib_h));
            draw_lib_body(ui, st, t, es, lr, pal, local);
            y += lib_h + 2.0;
        }
    }

    // #libFoot 40px
    let foot = sub(rect, 0.0, rect.height() - 40.0, rect.width(), 40.0);
    widgets::hline(ui, clip, foot.top() + 0.5, foot.left(), foot.right(), pal.line);
    widgets::draw_text(ui, clip, sub(foot, 10.0, 0.0, foot.width() - 80.0, 40.0), "内置示例工程", 11.0, pal.fg3, Align2::LEFT_CENTER);
    if ghost_btn(ui, "lib-open-proj", sub(foot, foot.width() - 73.0, 9.0, 62.0, 23.0), "打开工程", pal, "打开工程") {
        st.modal = Some(Modal::OpenProject);
    }
    draw_import_modal(ui.ctx(), st, t, es);
}

fn section_head(ui: &Ui, rect: Rect, pal: &Pal, title: &str, count: usize) {
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    p.rect_filled(rect, 0.0, pal.head);
    widgets::draw_bold(ui, ui.clip_rect(), sub(rect, 8.0, 0.0, rect.width() - 32.0, rect.height()), title, 11.0, pal.fg3, Align2::LEFT_CENTER);
    widgets::draw_text(ui, ui.clip_rect(), sub(rect, 0.0, 0.0, rect.width() - 8.0, rect.height()), &count.to_string(), 11.0, pal.fg3, Align2::RIGHT_CENTER);
}

fn draw_scroll_view(ui: &mut Ui, rect: Rect, content_h: f32, scroll: &mut f32) -> Rect {
    let clip = rect.intersect(ui.clip_rect());
    let max_s = (content_h - rect.height()).max(0.0);
    let resp = ui.interact(rect, ui.id().with(("lib-scroll", rect.left() as i32, rect.top() as i32)), Sense::hover());
    if resp.hovered() {
        *scroll = (*scroll - ui.input(|i| i.smooth_scroll_delta.y)).clamp(0.0, max_s);
    } else {
        *scroll = (*scroll).clamp(0.0, max_s);
    }
    if max_s > 1.0 {
        let bar_h = (rect.height() * rect.height() / content_h).max(20.0);
        let by = rect.top() + (rect.height() - bar_h) * (*scroll / max_s);
        ui.painter().with_clip_rect(clip).rect_filled(
            Rect::from_min_size(Pos2::new(rect.right() - 4.0, by), Vec2::new(3.0, bar_h)), 2.0, c(0xc4c4c4));
    }
    Rect::from_min_max(Pos2::new(rect.left(), rect.top() - *scroll), Pos2::new(rect.right(), rect.bottom() - *scroll + max_s))
}

fn draw_lib_body(ui: &mut Ui, st: &mut AppState, _t: &Tokens, es: &mut crate::uistate::EchoUi, rect: Rect, pal: &Pal, local: &mut ProLocal) {
    let clip = rect.intersect(ui.clip_rect());
    ui.painter().with_clip_rect(clip).rect_filled(rect, 0.0, pal.surface);
    let inner = sub(rect, 11.0, 4.0, (rect.width() - 25.0).max(40.0), rect.height() - 8.0);
    match local.lib_tab {
        1 => draw_cast_tab(ui, st, es, inner, clip, pal, local),
        2 => draw_media_tab(ui, es, inner, clip, pal, local, "scene", "背景与场景", &["Background"]),
        3 => draw_media_tab(ui, es, inner, clip, pal, local, "audio", "音频素材", &["Audio", "BGM"]),
        4 => draw_video_tab(ui, st, es, inner, clip, pal, local),
        5 => draw_fx_tab(ui, st, inner, clip, pal, local),
        _ => draw_layers_tab(ui, st, inner, clip, pal, local),
    }
}

fn draw_cast_tab(ui: &mut Ui, st: &mut AppState, es: &mut crate::uistate::EchoUi, inner: Rect, clip: Rect, pal: &Pal, local: &mut ProLocal) {
    let groups = es.wb_chars.clone();
    let head = sub(inner, 0.0, 0.0, inner.width(), 34.0);
    section_head(ui, head, pal, "角色总立绘", groups.len());
    let body_top = head.bottom() + 2.0;
    let view = Rect::from_min_max(Pos2::new(inner.left(), body_top), Pos2::new(inner.right() + 10.0, inner.bottom()));
    // 预计算总高度
    let mut total_h = 0.0;
    for g in &groups {
        let is_open = local.cast_open.contains(&g.name);
        total_h += if g.diffs.len() > 1 { 49.0 } else { 48.0 } + 5.0;
        if is_open {
            total_h += g.diffs.len() as f32 * 28.0 + 4.0;
        }
    }
    let mut saved_scroll = local.lib_body_scroll;
    let shifted = draw_scroll_view(ui, view, total_h + 8.0, &mut saved_scroll);
    local.lib_body_scroll = saved_scroll;
    let mut y = view.top() + (shifted.top() - view.top());
    for g in &groups {
        let ch = if g.diffs.len() > 1 { 49.0 } else { 48.0 };
        let cr = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), ch));
        let cr_vis = cr.intersect(clip);
        if cr_vis.height() > 0.5 {
            draw_cast_card(ui, st, es, cr, clip, g, pal, local);
        }
        y += ch + 5.0;
        if local.cast_open.contains(&g.name) {
            for (di, diff) in g.diffs.iter().enumerate() {
                let dr = Rect::from_min_size(Pos2::new(inner.left() + 22.0, y + di as f32 * 28.0), Vec2::new(inner.width() - 24.0, 25.0));
                if dr.intersects(clip) {
                    draw_diff_row(ui, es, dr, clip, &g.name, diff, pal);
                }
            }
            y += g.diffs.len() as f32 * 28.0 + 4.0;
        }
    }
}

fn char_portrait_src(st: &AppState, name: &str, diff: &str) -> Option<String> {
    if let Some(arr) = st.summary.get("characters").and_then(|v| v.as_array()) {
        for item in arr {
            if item.get("name").and_then(|v| v.as_str()) == Some(name) {
                if let Some(p) = item.get("portraits").and_then(|v| v.get(diff)).and_then(|v| v.as_str()) {
                    if !p.is_empty() { return Some(p.to_string()); }
                }
            }
        }
    }
    match name {
        "小白" => Some("bai-normal".into()),
        "小黑" => Some("hei-normal".into()),
        _ => None,
    }
}

fn load_portrait_tex(ctx: &egui::Context, es: &mut crate::uistate::EchoUi, key: &str) -> Option<TextureHandle> {
    if let Some(t) = es.assets.portrait(ctx, key) {
        return Some(t.clone());
    }
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<std::collections::HashMap<String, Option<TextureHandle>>>> = OnceLock::new();
    let m = CACHE.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    if let Ok(g) = m.lock() {
        if let Some(v) = g.get(key) { return v.clone(); }
    }
    let mut out = None;
    let dir = r"E:\网页小工具\摸工坊\frontend\assets\portraits";
    let path = std::path::Path::new(dir).join(format!("{}.png", key));
    if let Ok(rgba) = image::open(&path).map(|im| im.to_rgba8()) {
        let (w, h) = rgba.dimensions();
        let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
        out = Some(ctx.load_texture(format!("pro-port-{}", key), ci, egui::TextureOptions::LINEAR));
    }
    if let Ok(mut g) = m.lock() { g.insert(key.to_string(), out.clone()); }
    out
}

fn draw_portrait_tex(ui: &Ui, tex: Option<&TextureHandle>, box_rect: Rect, fallback: char, pal: &Pal) {
    let p = ui.painter().with_clip_rect(box_rect.intersect(ui.clip_rect()));
    p.rect_filled(box_rect, 2.0, pal.head);
    p.rect_stroke(box_rect.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
    if let Some(tex) = tex {
        let ts = tex.size_vec2();
        if ts.x > 0.0 && ts.y > 0.0 {
            let scale = (box_rect.width() / ts.x).min(box_rect.height() / ts.y) * 1.55;
            let w = ts.x * scale;
            let h = ts.y * scale;
            // 与 Web object-fit:cover; object-position:50% 12% 一致：取头部区域
            let visible_frac_h = box_rect.height() / h;
            let v0 = (0.12 - visible_frac_h * 0.12).clamp(0.0, (1.0 - visible_frac_h).max(0.0));
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, v0), egui::pos2(1.0, (v0 + visible_frac_h).min(1.0)));
            let _ = w;
            p.image(tex.id(), box_rect, uv, Color32::WHITE);
            return;
        }
    }
    widgets::draw_text(ui, ui.clip_rect(), box_rect, &fallback.to_string(), 18.0, pal.fg3, Align2::CENTER_CENTER);
}

fn draw_cast_card(ui: &mut Ui, st: &mut AppState, es: &mut crate::uistate::EchoUi, cr: Rect, clip: Rect, g: &model::CharGroup, pal: &Pal, local: &mut ProLocal) {
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(cr, 2.0, pal.surface);
    p.rect_stroke(cr.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
    let is_open = local.cast_open.contains(&g.name);
    let tog = sub(cr, 3.0, (cr.height() - 26.0) * 0.5, 22.0, 26.0);
    if ui.interact(tog, ui.id().with(("cast-tog", &g.name)), Sense::click()).clicked() {
        if is_open { local.cast_open.retain(|n| n != &g.name); } else { local.cast_open.push(g.name.clone()); }
    }
    let chev = if is_open { "chevron-down" } else { "chevron-right" };
    svgicon::draw(&p, Rect::from_center_size(tog.center(), Vec2::splat(13.0)), chev, pal.fg3, 1.85);
    let face = sub(cr, 31.0, (cr.height() - 38.0) * 0.5, 38.0, 38.0);
    let psrc = char_portrait_src(st, &g.name, "default");
    let tex = psrc.and_then(|k| load_portrait_tex(ui.ctx(), es, &k));
    draw_portrait_tex(ui, tex.as_ref(), face, g.name.chars().next().unwrap_or('角'), pal);

    let info_x = 75.0;
    let info_w = (cr.width() - info_x - 44.0).min(106.0).max(30.0);
    let dot_col = g.color.unwrap_or(pal.accent2);
    let name_y = cr.top() + 5.0;
    p.circle_filled(Pos2::new(cr.left() + info_x + 3.0, name_y + 8.0), 3.0, dot_col);
    widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(cr.left() + info_x + 11.0, name_y), Vec2::new(info_w - 11.0, 17.0)), &g.name, 12.0, pal.fg1, Align2::LEFT_CENTER);

    let meta_r = Rect::from_min_size(Pos2::new(cr.left() + info_x, name_y + 21.0), Vec2::new(info_w.max(52.0), 16.0));
    if g.diffs.len() > 1 {
        let mr = Rect::from_min_size(meta_r.min, Vec2::new(54.0_f32.min(info_w.max(54.0)), 17.0));
        p.rect_stroke(mr.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
        widgets::draw_text(ui, clip, mr, "普通立绘", 11.0, pal.fg2, Align2::CENTER_CENTER);
    } else {
        widgets::draw_text_fit(ui, clip, meta_r, "旁白 / 无立绘", 11.0, pal.fg3, Align2::LEFT_CENTER);
    }
    widgets::draw_text(ui, clip, sub(cr, cr.width() - 46.0, cr.height() * 0.5 - 8.0, 14.0, 16.0), &g.diffs.len().to_string(), 11.0, pal.fg3, Align2::CENTER_CENTER);
    if icon_btn_id(ui, &format!("add-spk-{}", g.name), sub(cr, cr.width() - 33.0, (cr.height() - 26.0) * 0.5, 26.0, 26.0), "plus", pal, false, "插入该角色台词") {
        normal::insert_after_selection(st, &format!("[{}]:", g.name));
    }
}

fn draw_diff_row(ui: &Ui, es: &mut crate::uistate::EchoUi, dr: Rect, clip: Rect, name: &str, diff: &str, pal: &Pal) {
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(dr, 2.0, pal.head);
    p.rect_stroke(dr.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
    let psrc = if diff == "default" { char_portrait_src_fallback(name, diff) } else { Some(diff_key_fallback(name, diff)) };
    let tex = psrc.and_then(|k| load_portrait_tex(ui.ctx(), es, &k));
    draw_portrait_tex(ui, tex.as_ref(), sub(dr, 3.0, 2.5, 20.0, 20.0), diff.chars().next().unwrap_or('差'), pal);
    let label = if diff == "default" { "普通".to_string() } else { diff.to_string() };
    widgets::draw_text_fit(ui, clip, sub(dr, 28.0, 0.0, dr.width() - 30.0, dr.height()), &label, 11.0, pal.fg1, Align2::LEFT_CENTER);
}

fn char_portrait_src_fallback(name: &str, _diff: &str) -> Option<String> {
    match name { "小白" => Some("bai-normal".into()), "小黑" => Some("hei-normal".into()), _ => None }
}

fn diff_key_fallback(name: &str, diff: &str) -> String {
    let p = match name { "小白" => "bai", "小黑" => "hei", _ => "" };
    let s = match diff { "生气" => "angry", "开心" => "happy", "思考" => "think", "害怕" => "scared", "释然" => "relieved", "冷淡" | "冷酷" => "cold", _ => "normal" };
    if p.is_empty() { format!("{diff}") } else { format!("{p}-{s}") }
}

fn draw_media_tab(ui: &mut Ui, es: &mut crate::uistate::EchoUi, inner: Rect, clip: Rect, pal: &Pal, local: &mut ProLocal, _key: &str, title: &str, kinds: &[&str]) {
    let items: Vec<model::MediaItem> = es.wb_media.iter().filter(|m| kinds.contains(&m.kind.as_str())).cloned().collect();
    section_head(ui, sub(inner, 0.0, 0.0, inner.width(), 34.0), pal, title, items.len());
    let view = Rect::from_min_max(Pos2::new(inner.left(), inner.top() + 36.0), Pos2::new(inner.right() + 10.0, inner.bottom()));
    let mut sc = local.lib_body_scroll;
    let shifted = draw_scroll_view(ui, view, items.len() as f32 * 53.0 + 8.0, &mut sc);
    local.lib_body_scroll = sc;
    let _ = shifted;
    let icon = if kinds.contains(&"Background") { "image" } else { "music" };
    if let Some(name) = draw_media_items_shifted(ui, &items, view, clip, pal, icon, -sc) {
        es.wb_sel = name;
    }
}


fn draw_media_items_shifted(ui: &mut Ui, items: &[model::MediaItem], view: Rect, clip: Rect, pal: &Pal, icon: &str, dy: f32) -> Option<String> {
    let mut out = None;
    for (i, m) in items.iter().enumerate() {
        let cr = Rect::from_min_size(Pos2::new(view.left(), view.top() + dy + i as f32 * 53.0), Vec2::new(view.width(), 48.0));
        if !cr.intersects(clip) { continue; }
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(cr, 2.0, pal.surface);
        p.rect_stroke(cr.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
        let ir = sub(cr, 8.0, 8.0, 32.0, 32.0);
        p.rect_filled(ir, 2.0, pal.head);
        svgicon::draw(&p, Rect::from_center_size(ir.center(), Vec2::splat(18.0)), icon, pal.fg2, 1.85);
        widgets::draw_text_fit(ui, clip, sub(cr, 46.0, 6.0, cr.width() - 52.0, 18.0), &m.name, 12.0, pal.fg1, Align2::LEFT_CENTER);
        widgets::draw_text_fit(ui, clip, sub(cr, 46.0, 25.0, cr.width() - 52.0, 16.0), model::card_kind_label(&m.kind), 11.0, pal.fg3, Align2::LEFT_CENTER);
        let resp = ui.interact(cr, ui.id().with(("lib-mi", &m.name, i)), Sense::click());
        if resp.clicked() { out = Some(m.name.clone()); }
    }
    out
}

fn draw_video_tab(ui: &mut Ui, st: &mut AppState, _es: &mut crate::uistate::EchoUi, inner: Rect, clip: Rect, pal: &Pal, local: &mut ProLocal) {
    section_head(ui, sub(inner, 0.0, 0.0, inner.width(), 34.0), pal, "视频素材", 0);
    let view = Rect::from_min_max(Pos2::new(inner.left(), inner.top() + 36.0), Pos2::new(inner.right(), inner.bottom()));
    widgets::draw_wrapped(ui, clip, Pos2::new(view.left(), view.top() + 8.0), view.width(), "当前工程暂无视频素材。\n剧本中使用 <video> 指令插入的视频片段会出现在这里。", 11.0, pal.fg3, 17.0);
    let _ = (st, local);
}

fn draw_fx_tab(ui: &mut Ui, st: &mut AppState, inner: Rect, clip: Rect, pal: &Pal, local: &mut ProLocal) {
    let groups = [
        ("镜头与震动", "camera", "fx.camera.shake"), ("光影与色调", "sparkle", "fx.color.flash"),
        ("粒子与天气", "weather", "fx.weather.snow"), ("文字与字幕", "text", "fx.text.typewriter"),
        ("转场与黑场", "film", "fx.trans.fade"), ("位移与缩放", "move", "fx.move.zoom"),
        ("滤镜与扭曲", "sliders-horizontal", "fx.filter.blur"), ("音效联动", "music", "fx.sound.hit"),
    ];
    section_head(ui, sub(inner, 0.0, 0.0, inner.width(), 34.0), pal, "特效箱子", groups.len());
    let view = Rect::from_min_max(Pos2::new(inner.left(), inner.top() + 36.0), Pos2::new(inner.right() + 8.0, inner.bottom()));
    let mut sc = local.lib_body_scroll;
    let _ = draw_scroll_view(ui, view, groups.len() as f32 * 34.0 + 8.0, &mut sc);
    local.lib_body_scroll = sc;
    for (i, (label, icon, act)) in groups.iter().enumerate() {
        let cr = Rect::from_min_size(Pos2::new(inner.left(), view.top() - sc + i as f32 * 34.0), Vec2::new(inner.width(), 30.0));
        if !cr.intersects(clip) { continue; }
        let p = ui.painter().with_clip_rect(clip);
        let resp = ui.interact(cr, ui.id().with(("fx-box", i)), Sense::click());
        p.rect_filled(cr, 2.0, if resp.hovered() { pal.accent_soft } else { pal.surface });
        p.rect_stroke(cr.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
        svgicon::draw(&p, sub(cr, 8.0, 8.0, 14.0, 14.0), icon, pal.fg2, 1.85);
        widgets::draw_text_fit(ui, clip, sub(cr, 28.0, 0.0, cr.width() - 34.0, cr.height()), label, 11.0, pal.fg1, Align2::LEFT_CENTER);
        if resp.clicked() {
            // 找真实 catalog 中的同组第一个效果插入
            let fallback = showzh::show_line(&format!("<fx:{act}>:time=(0,30),amount=(0.5,0.5)"));
            let raw = if fallback.starts_with('<') { format!("<fx:{act}>:time=(0,30),amount=(0.5,0.5)") } else { fallback };
            let line = if raw.starts_with("<fx:") { raw } else { "<fx:fx.flash>:time=(0,15),amount=(0.5,0.5)".to_string() };
            normal::insert_after_selection(st, &line);
        }
    }
}

fn draw_layers_tab(ui: &mut Ui, st: &mut AppState, inner: Rect, clip: Rect, pal: &Pal, local: &mut ProLocal) {
    let seg = st.seg_at(st.playhead_frame).or_else(|| st.segment_for_script_line(st.selection_line + 1)).cloned();
    let mut rows: Vec<(String, String, String)> = Vec::new();
    if let Some(s) = &seg {
        rows.push(("背景图层".into(), s.scene.get("background").and_then(|b| b.get("name").and_then(|n| n.as_str()).or_else(|| b.as_str())).unwrap_or("bg_street").to_string(), "image".into()));
        if let Some(spr) = s.scene.get("sprites").and_then(|v| v.as_array()) {
            for sp in spr {
                let nm = sp.get("name").and_then(|v| v.as_str()).unwrap_or("立绘");
                let sub_n = sp.get("subtype").and_then(|v| v.as_str()).unwrap_or("default");
                rows.push(("立绘图层".into(), format!("{nm} · {sub_n}"), "user".into()));
            }
        }
        if let Some(b) = s.scene.get("bubbles").and_then(|v| v.as_array()) {
            for (i, bb) in b.iter().enumerate() {
                let txt = bb.get("text").and_then(|v| v.as_str()).unwrap_or("");
                rows.push((format!("气泡 {}", i + 1), txt.chars().take(12).collect(), "bubble".into()));
            }
        }
        if s.scene.get("title").and_then(|v| v.as_str()).map(|t| !t.is_empty()).unwrap_or(false) {
            rows.push(("标题演出".into(), s.scene["title"].as_str().unwrap_or("").to_string(), "text".into()));
        }
    }
    if rows.is_empty() {
        let raw = st.line_text(st.selection_line + 1).to_string();
        rows.push(("当前选中行".into(), raw.chars().take(16).collect(), "layers".into()));
    }
    section_head(ui, sub(inner, 0.0, 0.0, inner.width(), 34.0), pal, "当前图层使用预览", rows.len());
    let view_top = inner.top() + 36.0;
    let mut sc = local.lib_body_scroll;
    let view = Rect::from_min_max(Pos2::new(inner.left(), view_top), Pos2::new(inner.right() + 8.0, inner.bottom()));
    let _ = draw_scroll_view(ui, view, rows.len() as f32 * 48.0 + 8.0, &mut sc);
    local.lib_body_scroll = sc;
    for (i, (kind, val, icon)) in rows.iter().enumerate() {
        let cr = Rect::from_min_size(Pos2::new(inner.left(), view_top - sc + i as f32 * 48.0), Vec2::new(inner.width(), 42.0));
        if !cr.intersects(clip) { continue; }
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(cr, 2.0, pal.surface);
        p.rect_stroke(cr.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
        svgicon::draw(&p, sub(cr, 8.0, 13.0, 16.0, 16.0), icon, pal.accent_ink, 1.85);
        widgets::draw_text(ui, clip, sub(cr, 30.0, 3.0, cr.width() - 36.0, 17.0), kind, 11.0, pal.fg3, Align2::LEFT_CENTER);
        widgets::draw_text_fit(ui, clip, sub(cr, 30.0, 20.0, cr.width() - 36.0, 18.0), val, 12.0, pal.fg1, Align2::LEFT_CENTER);
    }
}

// ============================ 属性检查器 ============================
pub fn draw_inspector(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, rect: Rect, pal: &Pal, local: &mut ProLocal) {
    let _ = es;
    outer_box(ui, rect, pal);
    let clip = rect.intersect(ui.clip_rect());
    let line1 = st.selection_line + 1;
    let raw = st.line_text(line1).to_string();
    let cm = cardmodel::build_card(line1, &raw, st.stmt_of_line(line1), st.segment_of_line(line1));

    let head = sub(rect, 0.0, 0.0, rect.width(), 32.0);
    let (cb, cf) = cm.kind.colors();
    let badge = sub(head, 12.0, 7.0, widgets::text_width(ui, cm.kind_label, 11.0) + 12.0, 19.0);
    ui.painter().with_clip_rect(clip).rect_filled(badge, 2.0, c(cb));
    widgets::draw_bold(ui, clip, badge, cm.kind_label, 11.0, c(cf), Align2::CENTER_CENTER);
    let title_txt = if cm.is_dialog { format!("{}｜{}", cm.speaker, cm.text) } else if raw.trim().starts_with("#s") { cm.title.clone() } else { st.project_name.clone().unwrap_or_else(|| "工程".into()) };
    widgets::draw_text_fit(ui, clip, sub(head, badge.right() - head.left() + 10.0, 6.0, (head.width() - (badge.right() - head.left()) - 48.0).max(30.0), 19.0), &title_txt, 12.0, pal.fg1, Align2::LEFT_CENTER);
    if icon_btn_id(ui, "insp-more", sub(head, head.width() - 29.0, 5.0, 23.0, 23.0), "more", pal, false, "更多操作") {
        let line1 = st.selection_line + 1;
        if line1 >= 1 && line1 <= st.line_count() {
            crate::pro::pro_quick::open_context_menu(ui.ctx(), crate::pro::pro_quick::MODE_PRO, line1, rect, Pos2::new(head.right() - 40.0, head.bottom()));
        }
    }

    // inspTabs 36px
    let tabs = [("内容", "text"), ("演出", "wand"), ("声音", "music"), ("更多", "sliders-horizontal")];
    let tab_w = ((rect.width() - 16.0) / 4.0).max(40.0);
    for (i, (label, icon)) in tabs.iter().enumerate() {
        let tr = Rect::from_min_size(Pos2::new(rect.left() + 8.0 + i as f32 * tab_w, head.bottom() + 6.0), Vec2::new(tab_w - 2.0, 23.0));
        let act = local.insp_tab == i;
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(tr, 2.0, if act { pal.accent } else if ui.interact(tr, ui.id().with(("insp-tab-h", i)), Sense::hover()).hovered() { pal.head } else { Color32::TRANSPARENT });
        let fg = if act { pal.white } else { pal.fg2 };
        svgicon::draw(&p, sub(tr, 9.0, 5.5, 12.0, 12.0), icon, fg, 1.85);
        widgets::draw_text(ui, clip, sub(tr, 24.0, 0.0, tr.width() - 26.0, 23.0), label, 12.0, fg, Align2::LEFT_CENTER);
        if ui.interact(tr, ui.id().with(("insp-tab", i)), Sense::click()).clicked() {
            local.insp_tab = i;
        }
    }

    if local.insp_line != line1 {
        local.insp_line = line1;
        local.insp_text = cm.text.clone();
        local.insp_dirty = false;
        // v0.2.1：换选台词行/点同一行不再把检查器滚动位置重置回顶部
    }

    let body = sub(rect, 0.0, 36.0, rect.width(), rect.height() - 36.0);
    let inner_w = (body.width() - 30.0).max(60.0);
    let mut sc = local.insp_scroll;
    let content_est = if local.insp_tab == 0 { 780.0 } else { 460.0 };
    let shifted = draw_scroll_view(ui, body, content_est, &mut sc);
    local.insp_scroll = sc;
    let dy = shifted.top() - body.top();
    let ix = body.left() + 10.0;
    let mut y = body.top() + dy + 8.0;
    match local.insp_tab {
        0 => y = draw_insp_content(ui, st, t, es, ix, y, inner_w, body, pal, local, &cm, line1),
        1 => y = draw_insp_perf(ui, st, ix, y, inner_w, body, pal, local, &cm, line1),
        2 => y = draw_insp_sound(ui, st, ix, y, inner_w, body, pal, &cm, line1),
        _ => y = draw_insp_more(ui, st, t, ix, y, inner_w, body, pal, local, &raw, line1),
    }
    let _ = y;
}

fn replace_line_raw(st: &mut AppState, line1: usize, new_raw: &str) {
    let mut lines: Vec<String> = st.rgl.split('\n').map(|s| s.to_string()).collect();
    if line1 >= 1 && line1 <= lines.len() {
        lines[line1 - 1] = new_raw.to_string();
        st.set_script(lines.join("\n"), "编辑台词", true);
    }
}

fn write_dialog_text(st: &mut AppState, line1: usize, new_text: &str) {
    let raw = st.line_text(line1).to_string();
    let trimmed = raw.trim_start();
    if let Some(end_b) = trimmed.find(']') {
        // 保留 `[说话人]`（含可选 method），替换 `:` 后正文并去掉音效段
        let mut head = &trimmed[..end_b + 1];
        let after = &trimmed[end_b + 1..];
        let mut method = String::new();
        if after.starts_with('<') {
            if let Some(gt) = after.find('>') {
                method = after[..gt + 1].to_string();
                head = &trimmed[..end_b + 1 + gt + 1];
            }
        }
        let _ = method;
        let clean_text = new_text.replace('\n', "^");
        replace_line_raw(st, line1, &format!("{}:{}", head, clean_text));
    }
}

fn draw_insp_content(ui: &mut Ui, st: &mut AppState, t: &Tokens, _es: &mut crate::uistate::EchoUi, ix: f32, mut y: f32, w: f32, body: Rect, pal: &Pal, local: &mut ProLocal, cm: &CardModel, line1: usize) -> f32 {
    let clip = body.intersect(ui.clip_rect());
    let p = ui.painter().with_clip_rect(clip);
    // quote-card
    let qc = Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 51.0));
    p.rect_filled(qc, 3.0, pal.head);
    p.rect_filled(sub(qc, 0.0, 0.0, 3.0, 51.0), 0.0, c(cm.kind.colors().0));
    widgets::draw_text(ui, clip, sub(qc, 11.0, 7.0, w - 18.0, 16.0), &cm.speaker, 11.0, pal.fg2, Align2::LEFT_CENTER);
    let start_t = cm.start.map(|s| cardmodel::fmt_time(s as f64, 30.0)).unwrap_or_else(|| "—".into());
    widgets::draw_text_fit(ui, clip, sub(qc, 11.0, 25.0, w - 18.0, 18.0), &format!("第 {} 行 · {}帧 · {}", line1, cm.frames, start_t), 11.0, pal.fg3, Align2::LEFT_CENTER);
    y += 59.0;

    // 台词区
    let chars = local.insp_text.chars().count();
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(ix, y), Vec2::new(80.0, 22.0)), "台词", 11.0, pal.fg2, Align2::LEFT_CENTER);
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 22.0)), &format!("{} 字", chars), 11.0, pal.fg3, Align2::RIGHT_CENTER);
    y += 28.0;
    let tools = [("B", "粗体"), ("I", "斜体"), ("U", "下划线"), ("S", "删除线")];
    for (i, (lbl, tip)) in tools.iter().enumerate() {
        let tr = Rect::from_min_size(Pos2::new(ix + i as f32 * 26.0, y), Vec2::new(24.0, 22.0));
        if ghost_btn(ui, &format!("fmt-g-{lbl}"), tr, lbl, pal, tip) {
            local.insp_text.push_str(match *lbl { "B" => "[b]", "I" => "[i]", "U" => "[u]", _ => "[s]" });
            write_dialog_text(st, line1, &local.insp_text);
        }
    }
    if ghost_btn(ui, "insp-color-a", Rect::from_min_size(Pos2::new(ix + 112.0, y), Vec2::new(24.0, 22.0)), "A", pal, "标色") {
        local.insp_text.push_str("[fg:#d98c9c]");
        write_dialog_text(st, line1, &local.insp_text);
    }
    if ghost_btn(ui, "insp-size-a", Rect::from_min_size(Pos2::new(ix + 141.0, y), Vec2::new(28.0, 22.0)), "A+", pal, "放大字号") {
        local.insp_text.push_str("[fs:32]");
        write_dialog_text(st, line1, &local.insp_text);
    }
    if ghost_btn(ui, "insp-mark-btn", Rect::from_min_size(Pos2::new(ix + w - 68.0, y), Vec2::new(68.0, 22.0)), "回声标记", pal, "插入回声标记") {
        local.insp_text.push_str(" <回声>");
        write_dialog_text(st, line1, &local.insp_text);
    }
    y += 28.0;
    let ta_r = Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 76.0));
    p.rect_filled(ta_r, 2.0, pal.white);
    p.rect_stroke(ta_r.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
    let resp = widgets::text_area(ui, t, ta_r, "pro-insp-ta", &mut local.insp_text, 13.0);
    let _ = resp;
    // 使用普通 AppState 主题 token：直接用 text_edit 更贴合
    y += 80.0;
    widgets::draw_wrapped(ui, clip, Pos2::new(ix, y), w, "可直接用 [b] [i] [fg:#色] [fs:字号]；Enter 换行会写成 ^，与回声工坊一致。", 11.0, pal.fg3, 15.0);
    y += 38.0;

    // 说话人
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 20.0)), "说话人", 11.0, pal.fg2, Align2::LEFT_CENTER);
    y += 26.0;
    let spks = ["旁白 / KP", "小白", "小黑", "老管家"];
    let cur_spk = if cm.speaker == "KP" || cm.speaker == "旁白" { 0 } else { spks.iter().position(|s| *s == cm.speaker).unwrap_or(0) };
    let mut next_spk = cur_spk;
    for (i, s) in spks.iter().enumerate() {
        let sx = ix + (i % 2) as f32 * (w * 0.5);
        let sy = y + (i / 2) as f32 * 30.0;
        let sr = Rect::from_min_size(Pos2::new(sx, sy), Vec2::new(w * 0.5 - 4.0, 25.0));
        let on = i == cur_spk;
        ui.painter().with_clip_rect(clip).rect_filled(sr, 2.0, if on { pal.accent_soft } else { pal.white });
        ui.painter().with_clip_rect(clip).rect_stroke(sr.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
        widgets::draw_text(ui, clip, sr, s, 11.0, if on { pal.accent_ink } else { pal.fg1 }, Align2::CENTER_CENTER);
        if ui.interact(sr, ui.id().with(("spk-pick", i, line1)), Sense::click()).clicked() { next_spk = i; }
    }
    if next_spk != cur_spk {
        let name = match next_spk { 0 => "KP", 1 => "小白", 2 => "小黑", _ => "老管家" };
        let raw = st.line_text(line1).to_string();
        let t = raw.trim_start();
        if let Some(eb) = t.find(']') {
            let after = t[eb + 1..].trim_start_matches(':').to_string();
            replace_line_raw(st, line1, &format!("[{}]:{}", name, after));
        }
    }
    y += 66.0;
    let half = (w - 6.0) * 0.5;
    if ghost_btn(ui, "insp-portrait", Rect::from_min_size(Pos2::new(ix, y), Vec2::new(half, 26.0)), "立绘", pal, "插入立绘指令") {
        normal::insert_after_selection(st, &format!("<animation>:{}", if cm.speaker == "小黑" { "小黑.生气" } else { "小白.普通" }));
    }
    if ghost_btn(ui, "insp-copy-line", Rect::from_min_size(Pos2::new(ix + half + 6.0, y), Vec2::new(half, 26.0)), "复制这句", pal, "复制这句台词") {
        ui.ctx().copy_text(st.line_text(line1).to_string());
        st.toast(ToastLevel::Success, "已复制当前台词");
    }
    y += 32.0;
    if ghost_btn(ui, "insp-face-mgr", Rect::from_min_size(Pos2::new(ix, y), Vec2::new(half, 26.0)), "表情管理", pal, "切换角色差分") {
        local.sub_idx = (local.sub_idx + 1) % 3;
        let sub_n = match local.sub_idx { 1 => "生气", 2 => "开心", _ => "" };
        let spk_name = if cm.speaker == "小黑" { "小黑" } else { "小白" };
        let prefix = if sub_n.is_empty() { spk_name.to_string() } else { format!("{}.{}", spk_name, sub_n) };
        let raw = st.line_text(line1).to_string();
        let t = raw.trim_start();
        if let Some(eb) = t.find(']') {
            let after = t[eb + 1..].trim_start_matches(':').to_string();
            replace_line_raw(st, line1, &format!("[{}]:{}", prefix, after));
        }
    }
    y += 38.0;

    // 角色站位 3×5 网格
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w - 70.0, 20.0)), "角色站位", 11.0, pal.fg2, Align2::LEFT_CENTER);
    if ghost_btn(ui, "pos-reset", Rect::from_min_size(Pos2::new(ix + w - 66.0, y - 2.0), Vec2::new(66.0, 22.0)), "恢复基准", pal, "恢复默认站位") {
        local.pos_choice = 7;
    }
    y += 26.0;
    let cell_w = ((w - 24.0 - 24.0) / 5.0).max(20.0);
    let names = ["远", "中", "近"];
    let cols = ["左", "中左", "中", "中右", "右"];
    for row in 0..3 {
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(ix, y + 4.0), Vec2::new(22.0, 20.0)), names[row], 11.0, pal.fg3, Align2::LEFT_CENTER);
        for col in 0..5 {
            let idx = row * 5 + col;
            let sr = Rect::from_min_size(Pos2::new(ix + 24.0 + col as f32 * (cell_w + 2.0), y), Vec2::new(cell_w, 26.0));
            let on = local.pos_choice == idx as u8;
            ui.painter().with_clip_rect(clip).rect_filled(sr, 2.0, if on { pal.accent_soft } else { pal.head });
            ui.painter().with_clip_rect(clip).rect_stroke(sr.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
            widgets::draw_text_fit(ui, clip, sr, cols[col], 11.0, if on { pal.accent_ink } else { pal.fg2 }, Align2::CENTER_CENTER);
            if ui.interact(sr, ui.id().with(("pos-cell", idx, line1)), Sense::click()).clicked() {
                local.pos_choice = idx as u8;
                st.toast(ToastLevel::Info, &format!("站位：{}·{}", names[row], cols[col]));
            }
        }
        y += 30.0;
    }
    y += 8.0;
    let third = (w - 12.0) / 3.0;
    if ghost_btn(ui, "insp-reset-adj", Rect::from_min_size(Pos2::new(ix, y), Vec2::new(third, 26.0)), "重置调整", pal, "撤销") {
        st.undo();
    }
    if ghost_btn(ui, "insp-copy2", Rect::from_min_size(Pos2::new(ix + third + 6.0, y), Vec2::new(third * 0.8, 26.0)), "复制", pal, "复制") {
        ui.ctx().copy_text(st.line_text(line1).to_string());
    }
    if ghost_btn(ui, "insp-del", Rect::from_min_size(Pos2::new(ix + third * 2.0 + 12.0, y), Vec2::new(third, 26.0)), "删除", pal, "删除当前行") {
        normal::delete_selected_line(st);
    }
    y + 40.0
}

fn draw_insp_perf(ui: &mut Ui, st: &mut AppState, ix: f32, mut y: f32, w: f32, body: Rect, pal: &Pal, local: &mut ProLocal, cm: &CardModel, line1: usize) -> f32 {
    let clip = body.intersect(ui.clip_rect());
    section_head(ui, Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 28.0)), pal, "演出与镜头", 3);
    y += 36.0;
    for (label, val) in [("卡片类型", cm.kind_label.to_string()), ("时间 / 时长", if cm.time_text.is_empty() { "—".into() } else { cm.time_text.clone() }), ("所属轨道", format!("Track {}", st.stmt_of_line(line1).map(|s| s.track).unwrap_or(0)))] {
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 18.0)), label, 11.0, pal.fg3, Align2::LEFT_CENTER);
        y += 20.0;
        widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 20.0)), &val, 12.0, pal.fg1, Align2::LEFT_CENTER);
        y += 28.0;
    }
    if ghost_btn(ui, "perf-add-fx", Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 26.0)), "加演出效果", pal, "在下方插入效果指令") {
        normal::insert_after_selection(st, "<fx:fx.flash>:time=(0,15),amount=(0.5,0.5)");
    }
    y += 34.0;
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 20.0)), "本行原文", 11.0, pal.fg2, Align2::LEFT_CENTER);
    y += 22.0;
    widgets::draw_wrapped(ui, clip, Pos2::new(ix, y), w, &cm.raw, 11.0, pal.fg3, 16.0);
    local.insp_jump.clear();
    y + 80.0
}

fn draw_insp_sound(ui: &mut Ui, st: &mut AppState, ix: f32, mut y: f32, w: f32, body: Rect, pal: &Pal, cm: &CardModel, _line1: usize) -> f32 {
    let clip = body.intersect(ui.clip_rect());
    section_head(ui, Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 28.0)), pal, "声音", cm.sounds.len());
    y += 36.0;
    if cm.sounds.is_empty() {
        widgets::draw_wrapped(ui, clip, Pos2::new(ix, y), w, "当前行没有内嵌音效。\n用 {音效名} 在台词中添加音效。", 11.0, pal.fg3, 17.0);
        y += 46.0;
    } else {
        for s in &cm.sounds {
            let sr = Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 26.0));
            ui.painter().with_clip_rect(clip).rect_filled(sr, 2.0, pal.head);
            svgicon::draw(ui.painter(), sub(sr, 8.0, 6.0, 14.0, 14.0), "music", pal.fg2, 1.85);
            widgets::draw_text_fit(ui, clip, sub(sr, 28.0, 0.0, w - 32.0, 26.0), s, 12.0, pal.fg1, Align2::LEFT_CENTER);
            y += 30.0;
        }
    }
    let bgm_count = st.timeline.audio.iter().filter(|a| a.kind == "bgm").count();
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 20.0)), &format!("全片 BGM 轨事件：{bgm_count} 个"), 11.0, pal.fg3, Align2::LEFT_CENTER);
    y + 30.0
}

fn draw_insp_more(ui: &mut Ui, st: &mut AppState, t: &Tokens, ix: f32, mut y: f32, w: f32, body: Rect, pal: &Pal, local: &mut ProLocal, raw: &str, line1: usize) -> f32 {
    let clip = body.intersect(ui.clip_rect());
    section_head(ui, Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 28.0)), pal, "更多操作", 4);
    y += 36.0;
    if ghost_btn(ui, "more-toggle-hide", Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 26.0)), "启用 / 停用本行", pal, "切换行注释") {
        let new_raw = if raw.trim_start().starts_with("//") { raw.trim_start().trim_start_matches('/').trim_start_matches('/').trim_start().to_string() } else { format!("//{}", raw) };
        replace_line_raw(st, line1, &new_raw);
    }
    y += 32.0;
    if ghost_btn(ui, "more-dup", Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 26.0)), "在下方复制一行", pal, "复制本行") {
        normal::insert_after_selection(st, raw);
    }
    y += 32.0;
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w, 20.0)), "跳转行", 11.0, pal.fg2, Align2::LEFT_CENTER);
    y += 22.0;
    let jr = Rect::from_min_size(Pos2::new(ix, y), Vec2::new(w - 60.0, 25.0));
    widgets::text_input(ui, t, jr, "insp-jump-input", &mut local.insp_jump, "行号");
    if ghost_btn(ui, "insp-jump-btn", Rect::from_min_size(Pos2::new(ix + w - 54.0, y), Vec2::new(54.0, 25.0)), "跳转", pal, "跳转") {
        if let Ok(n) = local.insp_jump.trim().parse::<usize>() {
            if n >= 1 && n <= st.line_count() { st.select_line(n - 1); }
        }
    }
    y + 36.0
}

// ============================ 剧本坞 ============================
pub fn draw_script_dock(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, rect: Rect, pal: &Pal, local: &mut ProLocal) {
    outer_box(ui, rect, pal);
    let clip = rect.intersect(ui.clip_rect());
    // .dock-head 高 33
    let dh = sub(rect, 0.0, 0.0, rect.width(), 33.0);
    for (i, (lbl, is_code)) in [("剧本", false), ("源码", true)].iter().enumerate() {
        let tr = sub(dh, 5.0 + i as f32 * 33.0, 3.0, 32.0, 26.0);
        let act = es.code_mode == *is_code;
        ui.painter().with_clip_rect(clip).rect_filled(tr, 0.0, if act { pal.accent } else if ui.interact(tr, ui.id().with(("dthov", i)), Sense::hover()).hovered() { pal.head } else { Color32::TRANSPARENT });
        widgets::draw_text(ui, clip, tr, lbl, 12.0, if act { pal.white } else { pal.fg2 }, Align2::CENTER_CENTER);
        if ui.interact(tr, ui.id().with(("dtab", i)), Sense::click()).clicked() {
            es.code_mode = *is_code;
            if es.code_mode {
                es.rgl_buf = st.rgl.clone();
                es.rgl_buf_rev = st.text_revision;
                local.src_dirty = false;
            }
        }
    }
    let flt_r = sub(dh, dh.width() - 29.0, 5.0, 24.0, 24.0);
    if icon_btn_id(ui, "dock-filter", flt_r, "warning", pal, local.script_only_issues, "只看问题行") {
        local.script_only_issues = !local.script_only_issues;
    }
    let find_r = sub(flt_r, -25.0, 0.0, 24.0, 24.0);
    if icon_btn_id(ui, "dock-find", find_r, "search", pal, local.script_search_open || !local.script_search.is_empty(), "查找") {
        local.script_search_open = !local.script_search_open;
        if !local.script_search_open { local.script_search.clear(); }
    }
    if dh.width() >= 380.0 {
        let fol_r = sub(find_r, -119.0, -1.0, 118.0, 26.0);
        draw_follow_btn(ui, st, fol_r, pal);
        let fx_r = sub(fol_r, -61.0, 0.0, 60.0, 26.0);
        if ghost_btn(ui, "dock-addfx", fx_r, "加效果", pal, "插入演出效果") {
            insert_below_playhead_or_sel(st, "<fx:fx.flash>:time=(0,15),amount=(0.5,0.5)");
        }
        let al_r = sub(fx_r, -61.0, 0.0, 60.0, 26.0);
        if ghost_btn(ui, "dock-addline", al_r, "加台词", pal, "在选中行下方插入新台词") {
            insert_below_playhead_or_sel(st, "[旁白]:新台词");
        }
    }

    let body = sub(rect, 0.0, 34.0, rect.width(), (rect.height() - 34.0).max(0.0));
    if es.code_mode {
        draw_source_editor(ui, st, t, es, body, pal, local);
    } else {
        let mut search_h = 0.0;
        if local.script_search_open || !local.script_search.is_empty() {
            let sr = sub(body, 8.0, 4.0, body.width() - 16.0, 25.0);
            widgets::text_input(ui, t, sr, "dock-search-input", &mut local.script_search, "搜索剧本内容 / 角色 / 指令…");
            search_h = 33.0;
        }
        draw_script_list(ui, st, t, es, body, pal, local, search_h);
    }
}

fn draw_follow_btn(ui: &Ui, st: &mut AppState, r_rect: Rect, pal: &Pal) {
    let on = st.follow_play;
    let p = ui.painter().with_clip_rect(ui.clip_rect());
    p.rect_filled(r_rect, r_rect.height() * 0.5, if on { c(0xffeedf) } else { pal.surface });
    p.rect_stroke(r_rect.shrink(0.5), r_rect.height() * 0.5, Stroke::new(1.0, if on { c(0xf4c896) } else { pal.outline }));
    let txt_area = sub(r_rect, 6.0, 0.0, r_rect.width() - 44.0, r_rect.height());
    widgets::draw_bold_fit(ui, ui.clip_rect(), txt_area, "剧本跟随播放", 11.0, c(0x8f4700), Align2::CENTER_CENTER);
    let pill = sub(r_rect, r_rect.width() - 31.0, 3.0, 23.0, 20.0);
    p.rect_filled(pill, pill.height() * 0.5, if on { c(0xff851b) } else { c(0xf0f0f0) });
    widgets::draw_text(ui, ui.clip_rect(), pill, if on { "开" } else { "关" }, 11.0, if on { c(0x1e1406) } else { pal.fg3 }, Align2::CENTER_CENTER);
    if ui.interact(r_rect, ui.id().with("pro-follow-btn"), Sense::click()).clicked() {
        st.follow_play = !st.follow_play;
    }
}

pub(crate) fn insert_below_selection(st: &mut AppState, text: &str) {
    let mut lines: Vec<String> = st.rgl.split('\n').map(|s| s.to_string()).collect();
    let idx = (st.selection_line + 1).min(lines.len());
    lines.insert(idx, text.to_string());
    st.set_script(lines.join("\n"), "插入剧本行", true);
    st.selection_line = idx;
}

fn insert_below_playhead_or_sel(st: &mut AppState, text: &str) {
    insert_below_selection(st, text);
}

fn draw_source_editor(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, rect: Rect, pal: &Pal, local: &mut ProLocal) {
    let clip = rect.intersect(ui.clip_rect());
    ui.painter().with_clip_rect(clip).rect_filled(rect, 0.0, pal.white);
    let er = sub(rect, 8.0, 8.0, rect.width() - 16.0, rect.height() - 16.0);
    let prev = es.rgl_buf.clone();
    widgets::text_area(ui, t, er, "pro-source-rgl", &mut es.rgl_buf, 13.0);
    if es.rgl_buf != prev {
        local.src_dirty = true;
        local.src_commit_at = ui.input(|i| i.time) + 0.5;
    }
    if local.src_dirty && (ui.input(|i| i.time) >= local.src_commit_at || (ui.input(|i| i.pointer.any_released()) && es.rgl_buf != st.rgl)) {
        let txt = es.rgl_buf.clone();
        st.set_script(txt, "源码编辑", true);
        es.rgl_buf_rev = st.text_revision;
        local.src_dirty = false;
    }
}


// ============================ 导入素材（登记本地素材到媒体表） ============================
#[derive(Clone, Debug, Default)]
struct ImportState {
    open: bool,
    name: String,
    path: String,
    kind: u8, // 0=背景 1=立绘 2=音频
}

fn load_import_state(ctx: &egui::Context) -> ImportState {
    ctx.data(|d| d.get_temp::<ImportState>(egui::Id::new("mw-pro-import-state"))).unwrap_or_default()
}
fn save_import_state(ctx: &egui::Context, s: ImportState) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-pro-import-state"), s));
}

fn draw_import_modal(ctx: &egui::Context, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi) {
    let mut imp = load_import_state(ctx);
    if !imp.open {
        return;
    }
    let screen = ctx.screen_rect();
    // 记录打开帧，避免同帧点击穿透立即关闭
    let pass = ctx.cumulative_pass_nr();
    let opened_pass = ctx
        .data(|d| d.get_temp::<u64>(egui::Id::new("mw-pro-import-pass")))
        .unwrap_or(pass);
    if ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-pro-import-was-open"))).unwrap_or(false) == false {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-pro-import-pass"), pass));
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-pro-import-was-open"), true));
    }
    let w = 400.0_f32.min(screen.width() - 32.0);
    let h = 248.0_f32;
    let pos = Pos2::new(screen.center().x - w * 0.5, screen.center().y - h * 0.5);
    let mut close = false;
    let mut confirm = false;
    // 遮罩
    let layer = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::new("mw-pro-import-dim")));
    layer.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 70));
    egui::Area::new(egui::Id::new("mw-pro-import-modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .interactable(true)
        .show(ctx, |ui| {
            let o = ui.max_rect().min;
            let win = Rect::from_min_size(o, Vec2::new(w, h));
            let p = ui.painter().clone();
            p.rect_filled(win, 3.0, t.bg_raised);
            p.rect_stroke(win.shrink(0.5), 3.0, Stroke::new(1.0, t.line2));
            let bar = Rect::from_min_size(o, Vec2::new(w, 36.0));
            p.rect_filled(bar, 3.0, t.bg_sunken);
            widgets::draw_bold(ui, win, Rect::from_min_max(Pos2::new(o.x + 12.0, o.y), Pos2::new(bar.right() - 36.0, bar.bottom())), "导入素材（登记到媒体表）", 13.0, t.fg1, Align2::LEFT_CENTER);
            let xr = Rect::from_min_size(Pos2::new(bar.right() - 28.0, bar.top() + 7.0), Vec2::splat(22.0));
            if widgets::button(ui, "imp-close", xr, "×", widgets::BtnStyle::Ghost, t, true).clicked() {
                close = true;
            }
            let mut y = bar.bottom() + 10.0;
            widgets::draw_text(ui, win, Rect::from_min_size(Pos2::new(o.x + 14.0, y), Vec2::new(80.0, 22.0)), "类型", 12.0, t.fg2, Align2::LEFT_CENTER);
            for (i, label) in ["背景", "立绘", "音频"].iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(o.x + 64.0 + i as f32 * 78.0, y), Vec2::new(72.0, 24.0));
                if widgets::button_ex(ui, ("imp-kind", i), r, label, widgets::BtnStyle::Tab(imp.kind == i as u8), t, true, Some(11.5)).clicked() {
                    imp.kind = i as u8;
                }
            }
            y += 34.0;
            widgets::draw_text(ui, win, Rect::from_min_size(Pos2::new(o.x + 14.0, y), Vec2::new(80.0, 22.0)), "素材名", 12.0, t.fg2, Align2::LEFT_CENTER);
            let nr = Rect::from_min_size(Pos2::new(o.x + 64.0, y), Vec2::new(w - 80.0, 26.0));
            widgets::text_input(ui, t, nr, "imp-name", &mut imp.name, "例如 bg_rain / 小白.新差分");
            y += 36.0;
            widgets::draw_text(ui, win, Rect::from_min_size(Pos2::new(o.x + 14.0, y), Vec2::new(80.0, 22.0)), "文件路径", 12.0, t.fg2, Align2::LEFT_CENTER);
            let pr = Rect::from_min_size(Pos2::new(o.x + 64.0, y), Vec2::new(w - 80.0, 26.0));
            widgets::text_input(ui, t, pr, "imp-path", &mut imp.path, "本机路径或工程资产路径（如 bg:street）");
            y += 32.0;
            widgets::draw_wrapped(ui, win, Pos2::new(o.x + 14.0, y), w - 28.0, "确认后写入工程媒体表（doc.media），原文件不会被复制或修改；随后可在素材库与剧本中直接引用。", 11.0, t.fg3, 15.0);
            let by = o.y + h - 34.0;
            let cancel_r = Rect::from_min_size(Pos2::new(o.x + w - 154.0, by), Vec2::new(64.0, 25.0));
            let ok_r = Rect::from_min_size(Pos2::new(o.x + w - 84.0, by), Vec2::new(70.0, 25.0));
            if widgets::button_ex(ui, "imp-cancel", cancel_r, "取消", widgets::BtnStyle::Secondary, t, true, Some(12.0)).clicked() {
                close = true;
            }
            if widgets::button_ex(ui, "imp-ok", ok_r, "确认导入", widgets::BtnStyle::Primary, t, true, Some(12.0)).clicked() {
                confirm = true;
            }
        });
    let pointer = ctx.input(|i| i.pointer.interact_pos());
    let pressed = ctx.input(|i| i.pointer.any_pressed());
    if pressed && ctx.cumulative_pass_nr() != opened_pass {
        let rect = Rect::from_min_size(pos, Vec2::new(w, h));
        if pointer.map(|pt| !rect.contains(pt)).unwrap_or(false) {
            close = true;
        }
    }
    if confirm {
        let name: String = imp.name.trim().chars().filter(|c| !matches!(c, '=' | '\n' | '\r')).collect();
        let path = imp.path.trim().to_string();
        if name.is_empty() || path.is_empty() {
            st.toast(ToastLevel::Warn, "请填写素材名与文件路径");
        } else {
            let line = match imp.kind {
                0 => format!("{} = Background(filepath='{}',pos=(0,0),label='{}')", name, path, name),
                1 => format!("{} = Animation(filepath='{}',pos=(438,1080),height=1010,scale=1.0,anchor='bottom')", name, path),
                _ => format!("{} = Audio(filepath='{}')", name, path),
            };
            let old_media = st.doc_raw.as_ref().and_then(|d| d.get("media")).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let mut new_media = old_media.clone();
            if !new_media.is_empty() && !new_media.ends_with('\n') {
                new_media.push('\n');
            }
            new_media.push_str(&line);
            if let Some(doc) = st.doc_raw.as_mut() {
                doc["media"] = serde_json::Value::String(new_media);
                st.mark_dirty();
                st.compile_now();
                es.wb_media_src.clear();
                st.toast(ToastLevel::Success, &format!("已登记素材「{}」到媒体表", name));
                close = true;
            } else {
                st.toast(ToastLevel::Warn, "请先打开工程后再导入素材");
            }
        }
    }
    if close {
        imp.open = false;
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-pro-import-was-open"), false));
    }
    save_import_state(ctx, imp);
}

// ---------- 卡片排版几何（精确还原 Web .cmd-line flex-wrap + span.sp 模型） ----------
struct CmdGeo {
    badge_w: f32,
    title_x: f32,
    arg_xy: Option<(f32, f32)>, // 相对 card 左上角
    arg_w: f32,
    meta_xy: (f32, f32),        // 相对 card 左上角
    meta_w: f32,
    card_h: f32,
}

fn meta_full_text(cm: &CardModel, line: usize) -> String {
    if cm.time_text.is_empty() { format!("#{}", line) } else { format!("{} #{}", cm.time_text, line) }
}

fn compute_cmd_geo(ui: &Ui, cm: &CardModel, line: usize, card_w: f32) -> CmdGeo {
    // 精确对应 Web .cmd-line：flex-wrap + 6px 列间距 + span.sp 弹性占位 + meta(margin-left:auto)
    // 换行判定按 flex base size（不预先 shrink）计算
    let main_w = (card_w - 70.0).max(100.0); // srow-main 在 card.left+51，宽 = card_w - 70
    let badge_w = (widgets::bold_width(ui, cm.kind_label, 11.0) + 12.0).max(30.0);
    let title_w = widgets::bold_width(ui, &cm.title, 13.0);
    let meta_txt = meta_full_text(cm, line);
    let meta_w = widgets::text_width(ui, &meta_txt, 11.0).max(10.0);
    let tag_w: f32 = cm.tags.iter().map(|t| widgets::text_width(ui, t, 11.0) + 14.0).sum();
    let meta_total = meta_w + tag_w;
    let after_title = badge_w + 6.0 + title_w;

    let arg_full = widgets::text_width(ui, &cm.arg, 11.0).max(1.0);
    let arg_basis = arg_full.min(main_w);
    // row0 放 badge+title（+arg 若基础宽放得下）
    let (arg_xy, arg_w, meta_y) = if cm.arg.is_empty() {
        (None, 0.0, if after_title + 6.0 + meta_total <= main_w { 15.0 } else { 36.0 })
    } else if after_title + 6.0 + arg_basis <= main_w {
        let aw = arg_full.min(main_w - after_title - 6.0);
        let my = if after_title + 6.0 + aw + 6.0 + meta_total <= main_w { 15.0 } else { 36.0 };
        (Some((after_title + 6.0, 15.0)), aw, my)
    } else {
        // arg 折到第二行（y=36）；该行放得下 meta 则同排右对齐，否则 meta 去第三行（y=55）
        let aw = arg_basis;
        let my = if aw + 6.0 + meta_total <= main_w { 36.0 } else { 55.0 };
        (Some((0.0, 36.0)), aw, my)
    };
    let meta_on_row0 = meta_y < 20.0;
    let card_h = match (arg_xy, meta_on_row0) {
        (None, true) => 52.0,
        (Some(_), true) => 52.0,
        (Some((_, y)), false) if y < 20.0 => 63.0,
        (Some(_), false) => 82.0,
        (None, false) => 63.0,
    };
    CmdGeo {
        badge_w, title_x: badge_w + 6.0, arg_xy, arg_w,
        meta_xy: ((main_w - meta_total).max(0.0), meta_y - 1.0), meta_w, card_h,
    }
}

fn move_line(st: &mut AppState, line1: usize, delta: i32) {
    let mut lines: Vec<String> = st.rgl.split('\n').map(|s| s.to_string()).collect();
    let from = line1 as i32 - 1;
    let to = from + delta;
    if from >= 0 && from < lines.len() as i32 && to >= 0 && to < lines.len() as i32 {
        lines.swap(from as usize, to as usize);
        st.set_script(lines.join("\n"), "移动剧本行", true);
        st.selection_line = to as usize;
    }
}

enum DockItem {
    Chapter { line: usize, idx: usize, title: String },
    Card { line: usize, cm: CardModel, geo: CmdGeo },
}

fn wrapped_lines(ui: &Ui, text: &str, size: f32, max_w: f32) -> usize {
    if text.is_empty() { return 1; }
    let job = egui::text::LayoutJob::simple(text.to_string(), widgets::font(size), Color32::WHITE, max_w.max(16.0));
    let h = ui.painter().layout_job(job).size().y;
    (h / 19.0).round().max(1.0) as usize
}

fn build_dock_items(ui: &Ui, st: &AppState, card_w: f32, local: &ProLocal) -> Vec<DockItem> {
    let mut out = Vec::new();
    let mut ch_idx = 0usize;
    for (i, raw) in st.rgl.split('\n').enumerate() {
        let line = i + 1;
        let trimmed = raw.trim();
        let is_ch = trimmed.starts_with("#s") && (trimmed.len() == 2 || trimmed.as_bytes()[2].is_ascii_whitespace());
        let has_diag = st.diagnostics.iter().any(|d| d.line == line);
        if is_ch {
            ch_idx += 1;
            if local.script_only_issues || (!local.script_search.is_empty() && !trimmed.to_lowercase().contains(&local.script_search.to_lowercase())) {
                continue;
            }
            let title = trimmed.trim_start_matches('#').trim_start_matches('s').trim().to_string();
            out.push(DockItem::Chapter { line, idx: ch_idx, title });
        } else {
            if !cardmodel::visible_in_pro_dock(raw, &local.script_search, local.script_only_issues, has_diag) {
                continue;
            }
            let cm = cardmodel::build_card(line, raw, st.stmt_of_line(line), st.segment_of_line(line));
            if cm.raw.trim().is_empty() { continue; }
            let geo = compute_cmd_geo(ui, &cm, line, card_w);
            out.push(DockItem::Card { line, cm, geo });
        }
    }
    out
}

fn item_h_gap(it: &DockItem) -> f32 {
    match it { DockItem::Chapter { .. } => 0.0, _ => 8.0 }
}
fn item_h_margin(it: &DockItem) -> f32 {
    match it { DockItem::Chapter { .. } => 39.0, DockItem::Card { .. } => item_h_card_approx(it) + 8.0 }
}
fn item_h_card_approx(it: &DockItem) -> f32 {
    if let DockItem::Card { cm, geo, .. } = it { if cm.is_dialog { 65.0 + if cm.sounds.is_empty() { 0.0 } else { 18.0 } } else { geo.card_h } } else { 39.0 }
}

fn item_h(it: &DockItem, ui: &Ui, _card_w: f32, cm_text_w: f32) -> f32 {
    match it {
        DockItem::Chapter { .. } => 39.0,
        DockItem::Card { cm, geo, .. } => {
            if cm.is_dialog {
                let lines = wrapped_lines(ui, &cm.text, 13.0, cm_text_w) as f32;
                let snd_h = if cm.sounds.is_empty() { 0.0 } else { 18.0 };
                65.0 + snd_h + (lines - 1.0).max(0.0) * 19.0
            } else {
                geo.card_h
            }
        }
    }
}

fn draw_script_list(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, rect: Rect, pal: &Pal, local: &mut ProLocal, top_pad: f32) {
    let clip = rect.intersect(ui.clip_rect());
    ui.painter().with_clip_rect(clip).rect_filled(rect, 0.0, pal.list_bg);
    let card_w = (rect.width() - 26.0).max(120.0); // pad 8 左右 + 右侧滚动区 ~10
    let items = build_dock_items(ui, st, card_w, local);
    let heights: Vec<f32> = items.iter().map(|it| item_h(it, ui, card_w, card_w - 38.0)).collect();
    let mut total_h = 24.0 + top_pad;
    for it in &items { total_h += item_h_margin(it); }

    // 跟随播放：仅播放中且选中行变化时自动滚动（与 Web 一致，非播放不抢滚动位置）
    if st.follow_play && st.playing && st.selection_line != local.last_follow_line {
        local.last_follow_line = st.selection_line;
        let mut acc = 8.0 + top_pad;
        for (it, h) in items.iter().zip(heights.iter()) {
            let ln = match it { DockItem::Chapter { line, .. } => *line, DockItem::Card { line, .. } => *line };
            if ln == st.selection_line + 1 {
                let target = acc - rect.height() * 0.35;
                local.script_scroll = target.max(0.0);
                break;
            }
            acc += *h + item_h_gap(it);
        }
    }

    // 定位/插入/移动后的「滚动到目标行」（对应 Web locateScriptLine / reveal）
    if let Some(target_line) = ui.ctx().data_mut(|d| d.remove_temp::<usize>(egui::Id::new("mw-pro-reveal-line"))) {
        let mut acc = 8.0 + top_pad;
        for (it, h) in items.iter().zip(heights.iter()) {
            let ln = match it { DockItem::Chapter { line, .. } => *line, DockItem::Card { line, .. } => *line };
            if ln == target_line {
                let target = (acc - rect.height() * 0.35).max(0.0);
                local.script_scroll = target;
                break;
            }
            acc += *h + item_h_gap(it);
        }
    }
    let max_s = (total_h - rect.height()).max(0.0);
    local.script_scroll = local.script_scroll.clamp(0.0, max_s);
    let scroll_rect = Rect::from_min_max(Pos2::new(rect.left(), rect.top() + top_pad), rect.max);
    if ui.interact(scroll_rect, ui.id().with("dock-list-scroll"), Sense::hover()).hovered() {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.01 {
            local.script_scroll = (local.script_scroll - dy).clamp(0.0, max_s);
            ui.ctx().request_repaint();
        }
    }

    let mut y = rect.top() + 8.0 + top_pad - local.script_scroll;
    let mut card_rects: Vec<(usize, Rect)> = Vec::new();
    for (it, h) in items.iter().zip(heights.iter()) {
        let r_it = Rect::from_min_size(Pos2::new(rect.left() + 8.0, y), Vec2::new(card_w, *h));
        if let DockItem::Card { line, .. } = it {
            card_rects.push((*line, r_it));
        }
        if r_it.bottom() > clip.top() && r_it.top() < clip.bottom() {
            match it {
                DockItem::Chapter { line, idx, title } => draw_chapter_row(ui, st, es, r_it, clip, *line, *idx, title, pal),
                DockItem::Card { line, cm, geo } => draw_card_row(ui, st, t, es, r_it, clip, *line, cm, geo, pal),
            }
        }
        y += *h + item_h_gap(it);
    }
    // 选中卡片按 Tab / lib.rs 虚拟键 → 在本帧按真实卡片矩形弹出共享快捷菜单
    if let Some(tab_line) = ui.ctx().data_mut(|d| d.remove_temp::<usize>(egui::Id::new("mw-pro-tab-open"))) {
        if let Some((ln, cr)) = card_rects.iter().find(|(l, _)| *l == tab_line).copied() {
            let ax = (cr.left() + 40.0).max(cr.right() - 190.0);
            crate::pro::pro_quick::open_quick_menu(ui.ctx(), crate::pro::pro_quick::MODE_PRO, ln, cr, Pos2::new(ax, cr.bottom() - 4.0));
        }
    }
    if max_s > 2.0 {
        let bh = (rect.height() * rect.height() / total_h).max(24.0);
        let by = rect.top() + top_pad + (rect.height() - top_pad - bh) * (local.script_scroll / max_s);
        ui.painter().with_clip_rect(clip).rect_filled(Rect::from_min_size(Pos2::new(rect.right() - 5.0, by), Vec2::new(3.0, bh)), 2.0, c(0xb8c0c8));
    }
}

fn draw_row_actions(ui: &mut Ui, st: &mut AppState, es: &mut crate::uistate::EchoUi, r_card: Rect, pal: &Pal, line1: usize) {
    let ar = sub(r_card, r_card.width() - 79.0, 4.0, 74.0, 28.0);
    let p = ui.painter().with_clip_rect(ui.clip_rect());
    p.rect_filled(ar, 2.0, pal.surface);
    p.rect_stroke(ar.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
    if icon_btn_id(ui, &format!("up-{line1}"), sub(ar, 3.0, 3.0, 22.0, 22.0), "arrow-up", pal, false, "上移") {
        move_line(st, line1, -1);
    }
    if icon_btn_id(ui, &format!("dn-{line1}"), sub(ar, 26.0, 3.0, 22.0, 22.0), "arrow-down", pal, false, "下移") {
        move_line(st, line1, 1);
    }
    if icon_btn_id(ui, &format!("more-{line1}"), sub(ar, 49.0, 3.0, 22.0, 22.0), "more", pal, false, "更多") {
        // 打开该行右键菜单：先选中该行（0-based）再弹与 AVG 共用的卡片菜单
        st.select_line(line1 - 1);
        let _ = es;
        crate::pro::pro_quick::open_context_menu(ui.ctx(), crate::pro::pro_quick::MODE_PRO, line1, r_card, Pos2::new(ar.left(), ar.bottom() + 2.0));
    }
}

fn draw_chapter_row(ui: &mut Ui, st: &mut AppState, es: &mut crate::uistate::EchoUi, r_row: Rect, clip: Rect, line: usize, idx: usize, title: &str, pal: &Pal) {
    let p = ui.painter().with_clip_rect(clip);
    let hover = ui.interact(r_row, ui.id().with(("ch-row", line)), Sense::click()).hovered();
    if hover { p.rect_filled(r_row, 2.0, pal.surface); }
    widgets::draw_text(ui, clip, sub(r_row, 0.0, 12.0, 26.0, 21.0), &line.to_string(), 11.0, pal.fg3, Align2::CENTER_CENTER);
    let ch_label = format!("SCENE {:02}", idx);
    let ch_w = widgets::text_width(ui, &ch_label, 11.0) + 8.0;
    widgets::draw_text(ui, clip, sub(r_row, 40.0, 15.0, ch_w, 16.0), &ch_label, 11.0, pal.accent2, Align2::LEFT_CENTER);
    widgets::draw_bold_fit(ui, clip, sub(r_row, 40.0 + ch_w + 4.0, 13.0, r_row.width() * 0.55, 19.0), title, 13.0, pal.fg2, Align2::LEFT_CENTER);
    let rule_x0 = r_row.left() + 229.0;
    let rule_x1 = r_row.right() - 8.0;
    if rule_x1 > rule_x0 {
        p.line_segment([Pos2::new(rule_x0, r_row.top() + 22.0), Pos2::new(rule_x1, r_row.top() + 22.0)], Stroke::new(1.0, pal.line));
    }
    let full = ui.interact(r_row, ui.id().with(("ch-click", line)), Sense::click());
    if full.clicked() { st.select_line(line - 1); }
    if full.secondary_clicked() {
        st.select_line(line - 1);
        let pp = full.interact_pointer_pos().unwrap_or_else(|| r_row.center());
        crate::pro::pro_quick::open_context_menu(ui.ctx(), crate::pro::pro_quick::MODE_PRO, line, r_row, pp);
    }
    if full.hovered() {
        draw_row_actions(ui, st, es, r_row, pal, line);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_card_row(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, r_card: Rect, clip: Rect, line: usize, cm: &CardModel, geo: &CmdGeo, pal: &Pal) {
    let selected = st.selection_line + 1 == line;
    let editing_this = crate::pro::pro_quick::inline_editing_for(ui.ctx(), crate::pro::pro_quick::MODE_PRO, line);
    let mut body_edit_rect: Option<Rect> = None;
    let bg = if selected { pal.sel_bg } else { pal.surface };
    let edge = if selected { pal.accent2 } else { pal.line };
    let (cb, cf) = cm.kind.colors();
    let accent_bar = c(cb);
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(r_card, 2.0, bg);
    p.rect_stroke(r_card.shrink(0.5), 2.0, Stroke::new(1.0, edge));
    // 左 3px 色条（左端 2px 圆角近似）
    p.rect_filled(sub(r_card, 0.0, 0.5, 3.0, r_card.height() - 1.0), 0.0, accent_bar);

    let badge_w = geo.badge_w;
    if cm.is_dialog {
        // 对白 / 旁白卡：无左头像，srow-main 在 card.left + 15（实测 369 - 354 = 15），宽 card_w - 34
        let main_x = r_card.left() + 15.0;
        let main_w = (r_card.width() - 34.0).max(60.0);
        let main_left = Pos2::new(main_x, r_card.top() + 12.0);
        let br = Rect::from_min_size(main_left, Vec2::new(badge_w, 18.0));
        p.rect_filled(br, 0.0, c(cb));
        widgets::draw_bold(ui, clip, br, cm.kind_label, 11.0, c(cf), Align2::CENTER_CENTER);
        let title_x = main_x + badge_w + 6.0;
        let tw = widgets::draw_bold_fit(ui, clip, Rect::from_min_size(Pos2::new(title_x, r_card.top() + 11.0), Vec2::new(main_w * 0.55, 19.0)), &cm.title, 13.0, pal.fg1, Align2::LEFT_CENTER);
        // 差分名
        let sub_s = if cm.subtype != "default" && !cm.subtype.is_empty() { cm.subtype.as_str() } else { cm.sub.as_str() };
        if !sub_s.is_empty() {
            let sx = tw.right() + 6.0;
            widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(sx, r_card.top() + 14.0), Vec2::new((main_x + main_w - meta_full_w(ui, cm, line) - sx - 12.0).max(0.0), 16.0)), sub_s, 11.0, pal.fg3, Align2::LEFT_CENTER);
        }
        draw_meta(ui, clip, Pos2::new(main_x + main_w - meta_full_w(ui, cm, line), r_card.top() + 14.0), cm, line, pal);

        let mut ty = r_card.top() + 34.0;
        if !cm.sounds.is_empty() {
            let mut sx = main_x;
            for snd in cm.sounds.iter().take(3) {
                let label_w = widgets::text_width(ui, snd, 11.0);
                let total_w = label_w + 42.0;
                let sr = Rect::from_min_size(Pos2::new(sx, ty), Vec2::new(total_w.min(main_w), 16.0));
                p.rect_filled(sr, 2.0, pal.head);
                p.rect_stroke(sr.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
                widgets::draw_text(ui, clip, sub(sr, 4.0, -1.0, sr.width() - 6.0, 16.0), &format!("♪ {} · 0.5s", snd), 11.0, pal.fg2, Align2::LEFT_CENTER);
                sx += total_w + 4.0;
                if sx > main_x + main_w - 40.0 { break; }
            }
            ty += 19.0;
        }
        // 正文（13px 自动换行）；双击正文或菜单「编辑台词」时由共享内联编辑器接管
        let body_r = Rect::from_min_max(Pos2::new(main_x, ty - 1.0), Pos2::new(r_card.right() - 8.0, r_card.bottom() - 3.0));
        body_edit_rect = Some(body_r);
        let editing_now = crate::pro::pro_quick::draw_inline_editor(ui, t, st, body_r, clip, crate::pro::pro_quick::MODE_PRO, line);
        if !editing_now {
            widgets::draw_wrapped(ui, clip, Pos2::new(main_x, ty - 1.0), main_w, &cm.text, 13.0, pal.fg1, 19.0);
        }
    } else {
        // 非对白卡：左 28×28 图标盒 + 右侧主区
        let icon_box = sub(r_card, 15.0, 13.0, 28.0, 28.0);
        p.rect_filled(icon_box, 2.0, pal.head);
        p.rect_stroke(icon_box.shrink(0.5), 2.0, Stroke::new(1.0, pal.line));
        svgicon::draw(&p, Rect::from_center_size(icon_box.center(), Vec2::splat(15.0)), &cm.icon, pal.fg2, 1.85);

        let main_x = r_card.left() + 51.0;
        let main_w = (r_card.width() - 70.0).max(60.0);
        let br = Rect::from_min_size(Pos2::new(main_x, r_card.top() + 14.0), Vec2::new(badge_w, 18.0));
        p.rect_filled(br, 0.0, c(cb));
        widgets::draw_bold(ui, clip, br, cm.kind_label, 11.0, c(cf), Align2::CENTER_CENTER);
        widgets::draw_bold_fit(ui, clip, Rect::from_min_size(Pos2::new(main_x + geo.title_x, r_card.top() + 13.0), Vec2::new(main_w - geo.title_x, 19.0)), &cm.title, 13.0, pal.fg1, Align2::LEFT_CENTER);

        if let Some((ax, ay)) = geo.arg_xy {
            widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(main_x + ax, r_card.top() + ay), Vec2::new(geo.arg_w.min(main_w - ax).max(20.0), 17.0)), &cm.arg, 11.0, pal.fg3, Align2::LEFT_CENTER);
        }
        // tags（若有）
        if !cm.tags.is_empty() {
            let mut tx = main_x + (if geo.arg_xy.map(|(_, y)| y < 20.0).unwrap_or(false) { geo.arg_w + geo.title_x + 12.0 } else { 0.0 });
            if tx < main_x + 4.0 { tx = main_x; }
            for tg in cm.tags.iter().take(1) {
                if tx + 40.0 < r_card.right() - 90.0 {
                    let tr = Rect::from_min_size(Pos2::new(tx, r_card.top() + 16.0), Vec2::new(widgets::text_width(ui, tg, 11.0) + 8.0, 15.0));
                    p.rect_filled(tr, 2.0, pal.head);
                    widgets::draw_text_fit(ui, clip, tr, tg, 11.0, pal.fg3, Align2::CENTER_CENTER);
                }
            }
        }
        draw_meta(ui, clip, Pos2::new(main_x + geo.meta_xy.0, r_card.top() + geo.meta_xy.1), cm, line, pal);
    }

    let resp = ui.interact(r_card, ui.id().with(("pro-card", line)), Sense::click());
    let hovered = resp.hovered();
    let _ = es;
    if !editing_this {
        if resp.clicked() {
            st.select_line(line - 1);
            ui.ctx().request_repaint();
        }
        if resp.secondary_clicked() {
            st.select_line(line - 1);
            let pp = resp.interact_pointer_pos().unwrap_or_else(|| r_card.center());
            crate::pro::pro_quick::open_context_menu(ui.ctx(), crate::pro::pro_quick::MODE_PRO, line, r_card, pp);
        }
        if resp.double_clicked() && !crate::pro::pro_quick::is_open(ui.ctx()) {
            // Web：双击正文区进入改台词；双击非正文区弹卡片快捷菜单
            let pt = resp.interact_pointer_pos().unwrap_or_else(|| r_card.center());
            let in_body = cm.is_dialog
                && body_edit_rect.map(|br| pt.x >= br.left() - 6.0 && pt.y >= br.top() - 4.0 && pt.y <= r_card.bottom() + 4.0).unwrap_or(false);
            st.select_line(line - 1);
            if in_body {
                crate::pro::pro_quick::start_inline_edit(ui.ctx(), st, crate::pro::pro_quick::MODE_PRO, line);
            } else {
                let ax = (r_card.left() + 40.0).max(r_card.right() - 190.0);
                crate::pro::pro_quick::open_quick_menu(ui.ctx(), crate::pro::pro_quick::MODE_PRO, line, r_card, Pos2::new(ax, r_card.bottom() - 4.0));
            }
        }
    }
    if hovered && !editing_this {
        draw_row_actions(ui, st, es, r_card, pal, line);
    }
    // 当前播放行底部进度条（.srow-progress）
    if selected {
        let seg = st.segment_for_script_line(line);
        if let Some(s) = seg {
            if st.playhead_frame >= s.start_frame && st.playhead_frame <= s.end_frame.max(s.start_frame + 1) {
                let f = ((st.playhead_frame - s.start_frame) as f32 / (s.frames.max(1) as f32)).clamp(0.0, 1.0);
                p.rect_filled(sub(r_card, 3.0, r_card.height() - 3.0, (r_card.width() - 4.0) * f, 3.0), 0.0, pal.accent2);
            }
        }
    }
}

fn meta_full_w(ui: &Ui, cm: &CardModel, line: usize) -> f32 {
    widgets::text_width(ui, &meta_full_text(cm, line), 11.0)
}

fn draw_meta(ui: &Ui, clip: Rect, pos: Pos2, cm: &CardModel, line: usize, pal: &Pal) {
    let time_w = widgets::text_width(ui, &cm.time_text, 11.0);
    if !cm.time_text.is_empty() {
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(pos.x, pos.y), Vec2::new(time_w + 4.0, 16.0)), &cm.time_text, 11.0, pal.fg3, Align2::LEFT_CENTER);
    }
    let lx = if cm.time_text.is_empty() { pos.x } else { pos.x + time_w + 5.0 };
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(lx, pos.y), Vec2::new(36.0, 16.0)), &format!("#{}", line), 11.0, pal.fg3, Align2::LEFT_CENTER);
}
