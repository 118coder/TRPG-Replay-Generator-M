//! 演出台 tab1「编辑容器」：三栏 rack（左分类与快速添加 / 中容器卡网格 / 右容器属性）。

use super::composer_model::{duration_sec, CompLocal, StageLayer};
use super::composer_stage::add_layer_from_bin;
use crate::stage_view::{self, StageOpts};
use crate::svgicon;
use crate::widgets::{self, BtnStyle};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;

const CAT_DEFS: [(&str, &str); 8] = [
    ("全部容器", "boxes"),
    ("场景容器", "image"),
    ("角色容器", "user"),
    ("常驻立绘容器", "pin"),
    ("视频容器", "film"),
    ("文字容器", "text"),
    ("音效容器", "music"),
    ("系统容器", "sliders-horizontal"),
];

const QUICK_ADD: [(&str, &str, &str); 7] = [
    ("场景容器", "场景", "bg_hall"),
    ("角色容器", "角色", "bai-normal"),
    ("常驻立绘容器", "常驻立绘", "bai-normal"),
    ("视频容器", "视频", "@builtin/impact.webm"),
    ("文字容器", "文字", "演出字幕"),
    ("音效容器", "音效", "tone:铃音"),
    ("系统容器", "系统", "interactive"),
];

fn match_cat(kind: &str, cat: usize) -> bool {
    match cat {
        0 => true,
        1 => kind == "场景",
        2 => kind == "角色",
        3 => kind == "常驻立绘",
        4 => kind == "视频",
        5 => kind == "文字",
        6 => kind == "音效",
        _ => kind == "系统",
    }
}

pub fn draw_rack(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, local: &mut CompLocal, rack: Rect) {
    // 保证 on_stage 与图层数同步
    local.on_stage.resize(local.layers.len(), true);
    for (i, l) in local.layers.iter().enumerate() {
        local.on_stage[i] = l.visible;
    }
    if local.rack_sel >= local.layers.len() {
        local.rack_sel = local.layers.len().saturating_sub(1);
    }

    let side_w = 236.0f32.min(rack.width() * 0.24);
    let det_w = 350.0f32.min(rack.width() * 0.32);
    let clip = ui.clip_rect();
    let side = Rect::from_min_max(rack.min, Pos2::new(rack.left() + side_w, rack.bottom()));
    let det = Rect::from_min_max(Pos2::new(rack.right() - det_w, rack.top()), rack.max);
    let mid = Rect::from_min_max(Pos2::new(side.right(), rack.top()), Pos2::new(det.left(), rack.bottom()));
    for r in [side, mid, det] {
        ui.painter().with_clip_rect(clip).rect_filled(r, 0.0, t.bg_app);
        ui.painter().with_clip_rect(clip).rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.0, t.line1));
    }
    draw_side(ui, st, t, local, side);
    draw_center(ui, st, t, es, local, mid);
    draw_detail(ui, t, local, det);
}

fn draw_side(ui: &mut Ui, st: &mut AppState, t: &Tokens, local: &mut CompLocal, side: Rect) {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    let x = side.left() + 14.0;
    let w = side.width() - 28.0;
    // 标题
    let top = side.top() + 16.0;
    svgicon::draw(&p, Rect::from_min_size(Pos2::new(x, top + 4.0), Vec2::splat(20.0)), "boxes", t.fg1, 1.7);
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x + 28.0, top), Vec2::new(w - 28.0, 28.0)), "容器设置", 16.0, t.fg1, Align2::LEFT_CENTER);
    // 计数条
    let total = local.layers.len();
    let on_n = local.layers.iter().filter(|l| l.visible).count();
    let br = Rect::from_min_size(Pos2::new(x, top + 36.0), Vec2::new(w, 44.0));
    p.rect_filled(br, 2.0, t.accent_soft);
    widgets::draw_text(ui, clip, br.shrink2(Vec2::new(10.0, 0.0)), &format!("{} 已上场 / {} 个舞台容器", on_n, total), 12.0, t.accent_ink, Align2::LEFT_CENTER);

    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x, top + 92.0), Vec2::new(w, 18.0)), "按类型浏览", 12.0, t.fg2, Align2::LEFT_CENTER);
    for (i, (label, ic)) in CAT_DEFS.iter().enumerate() {
        let cnt = local.layers.iter().filter(|l| match_cat(&l.kind, i)).count();
        let r = Rect::from_min_size(Pos2::new(x, top + 116.0 + i as f32 * 29.0), Vec2::new(w, 27.0));
        let on = local.rack_cat == i;
        let resp = ui.interact(r, ui.id().with(("rack-cat", i)), Sense::click());
        if on {
            p.rect_filled(r, 2.0, t.accent_soft);
        } else if resp.hovered() {
            p.rect_filled(r, 2.0, t.hover);
        }
        svgicon::draw(&p, Rect::from_min_size(Pos2::new(r.left() + 6.0, r.center().y - 7.0), Vec2::splat(14.0)), ic, if on { t.accent_ink } else { t.fg2 }, 1.6);
        widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 26.0, r.top()), Pos2::new(r.right() - 28.0, r.bottom())), label, 12.0, if on { t.accent_ink } else { t.fg1 }, Align2::LEFT_CENTER);
        widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(r.right() - 28.0, r.top()), Pos2::new(r.right() - 6.0, r.bottom())), &cnt.to_string(), 11.0, t.fg2, Align2::RIGHT_CENTER);
        if resp.clicked() {
            local.rack_cat = i;
        }
    }
    let qa_y = top + 360.0;
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x, qa_y), Vec2::new(w, 18.0)), "快速添加", 12.0, t.fg2, Align2::LEFT_CENTER);
    for (i, (label, kind, src)) in QUICK_ADD.iter().enumerate() {
        let bw = (w - 6.0) / 2.0;
        let r = Rect::from_min_size(Pos2::new(x + (i % 2) as f32 * (bw + 6.0), qa_y + 24.0 + (i / 2) as f32 * 30.0), Vec2::new(bw, 26.0));
        let short = label.trim_end_matches("容器");
        if widgets::button(ui, ("rack-qa", i), r, &format!("+ {}容器", short), BtnStyle::Secondary, t, true).clicked() {
            add_layer_from_bin(local, kind, src, label, st);
            local.rack_cat = 0;
            local.rack_sel = local.layers.len() - 1;
        }
    }
}

fn draw_center(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, local: &mut CompLocal, mid: Rect) {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    let x = mid.left() + 18.0;
    let w = mid.width() - 36.0;
    // 搜索栏
    let sr = Rect::from_min_size(Pos2::new(x, mid.top() + 16.0), Vec2::new(w, 30.0));
    widgets::text_input(ui, t, sr, "rack-query", &mut local.rack_query, "搜索容器名、类型、角色、素材路径…");
    // 筛选 pills
    let pills = ["全部", "已上场", "候场"];
    for (i, lbl) in pills.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(x + i as f32 * 70.0, sr.bottom() + 10.0), Vec2::new(64.0, 26.0));
        let on = local.rack_filter == *lbl;
        if widgets::button(ui, ("rack-pill", i), r, lbl, if on { BtnStyle::Tab(true) } else { BtnStyle::Chip }, t, true).clicked() {
            local.rack_filter = lbl.to_string();
        }
    }
    // 计数与排序行
    let shown: Vec<usize> = local.layers.iter().enumerate().filter(|(i, l)| {
        let cat_ok = match_cat(&l.kind, local.rack_cat);
        let flt = match local.rack_filter.as_str() {
            "已上场" => local.on_stage.get(*i).copied().unwrap_or(true),
            "候场" => !local.on_stage.get(*i).copied().unwrap_or(false),
            _ => true,
        };
        let q = local.rack_query.trim();
        let q_ok = q.is_empty() || l.name.contains(q) || l.kind.contains(q) || l.src.contains(q);
        cat_ok && flt && q_ok
    }).map(|(i, _)| i).collect();
    let info_y = sr.bottom() + 46.0;
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, info_y), Vec2::new(w, 20.0)), &format!("当前 {} 个 / 共 {} 个 · 点击选中，双击进入时间轴", shown.len(), local.layers.len()), 12.0, t.fg1, Align2::LEFT_CENTER);
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, info_y + 22.0), Vec2::new(w, 18.0)), "实体容器  ·  勾选「加入演出」上场，取消勾选保留关键帧", 11.0, t.fg2, Align2::LEFT_CENTER);

    // 卡片网格
    let grid_top = info_y + 48.0;
    let cw = 192.0f32;
    let ch = 246.0f32;
    let gap = 16.0;
    let cols = (((w + gap) / (cw + gap)).floor() as usize).max(1);
    for (vi, li) in shown.iter().copied().enumerate() {
        let col = vi % cols;
        let row = vi / cols;
        let r = Rect::from_min_size(Pos2::new(x + col as f32 * (cw + gap), grid_top + row as f32 * (ch + gap)), Vec2::new(cw, ch));
        if r.top() > mid.bottom() - 50.0 {
            break;
        }
        let l = local.layers[li].clone();
        let on_stage = local.on_stage.get(li).copied().unwrap_or(true);
        let sel = local.rack_sel == li;
        let resp = ui.interact(r, ui.id().with(("rack-card", li)), Sense::click());
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(r, 2.0, if sel { t.accent_soft } else { t.bg_raised });
        p.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { t.accent } else { t.line1 }));
        // 预览缩略图 16:9（高 ~110）
        let thumb = Rect::from_min_size(Pos2::new(r.left() + 1.0, r.top() + 1.0), Vec2::new(r.width() - 2.0, (r.width() - 2.0) * 9.0 / 16.0));
        draw_container_thumb(ui, st, t, es, &l, thumb);
        // 已上场徽标
        if on_stage {
            let br = Rect::from_min_size(Pos2::new(thumb.left() + 6.0, thumb.top() + 6.0), Vec2::new(54.0, 20.0));
            p.rect_filled(br, 1.0, Color32::from_rgb(0xee, 0xfa, 0xf2));
            p.rect_stroke(br.shrink(0.5), 1.0, Stroke::new(1.0, Color32::from_rgb(0x3c, 0x9a, 0x56)));
            widgets::draw_text(ui, clip, br, "▪ 已上场", 10.0, Color32::from_rgb(0x1e, 0x6b, 0x33), Align2::CENTER_CENTER);
        } else {
            let br = Rect::from_min_size(Pos2::new(thumb.left() + 6.0, thumb.top() + 6.0), Vec2::new(44.0, 20.0));
            p.rect_filled(br, 1.0, Color32::from_rgba_unmultiplied(40, 40, 40, 180));
            widgets::draw_text(ui, clip, br, "候场", 10.0, Color32::WHITE, Align2::CENTER_CENTER);
        }
        let tag_r = Rect::from_min_size(Pos2::new(thumb.left() + 6.0, thumb.bottom() - 24.0), Vec2::new(48.0, 20.0));
        p.rect_filled(tag_r, 0.0, Color32::from_rgba_unmultiplied(20, 24, 30, 170));
        widgets::draw_text(ui, clip, tag_r, &l.kind, 11.0, Color32::WHITE, Align2::CENTER_CENTER);
        // 卡名
        let name_y = thumb.bottom() + 12.0;
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(r.left() + 8.0, name_y), Vec2::new(r.width() - 16.0, 22.0)), &l.name, 13.0, t.fg1, Align2::CENTER_CENTER);
        widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(r.left() + 8.0, name_y + 26.0), Vec2::new(r.width() - 16.0, 18.0)), &l.src, 11.0, t.fg2, Align2::CENTER_CENTER);
        let stat = format!("上场   关键帧 {}", l.prop_keys.iter().map(|v| v.len()).sum::<usize>().max(1));
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(r.left() + 12.0, name_y + 52.0), Vec2::new(r.width() - 24.0, 16.0)), &stat, 11.0, t.fg2, Align2::LEFT_CENTER);
        if resp.clicked() {
            if local.rack_sel == li {
                es.composer_tab = 3;
                local.sel_layer = li;
            } else {
                local.rack_sel = li;
            }
        }
    }

    // 底部 59px footer
    let foot = Rect::from_min_max(Pos2::new(mid.left(), mid.bottom() - 59.0), mid.max);
    ui.painter().with_clip_rect(clip).rect_filled(foot, 0.0, t.bg_app);
    widgets::hline(ui, clip, foot.top() + 0.5, foot.left(), foot.right(), t.line1);
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(foot.left() + 20.0, foot.top() + 20.0), Vec2::new(foot.width() - 190.0, 20.0)), "✓ 勾选=加入演出；取消勾选只候场，保留关键帧", 12.0, t.accent_ink, Align2::LEFT_CENTER);
    let go_r = Rect::from_min_size(Pos2::new(foot.right() - 162.0, foot.top() + 13.0), Vec2::new(142.0, 34.0));
    if widgets::button(ui, "rack-goto-edit", go_r, "› 编辑时间轴", BtnStyle::Primary, t, true).clicked() {
        es.composer_tab = 3;
        local.sel_layer = local.rack_sel.min(local.layers.len().saturating_sub(1));
    }
}

fn draw_container_thumb(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, l: &StageLayer, thumb: Rect) {
    let clip = ui.clip_rect();
    let saved = ui.clip_rect();
    ui.set_clip_rect(clip.intersect(thumb));
    stage_view::draw_stage(ui, thumb, st, StageOpts { grid: false, safe: false, coords: false, show_subtitle_fallback: false });
    ui.set_clip_rect(saved);
    match l.kind.as_str() {
        "角色" | "常驻立绘" => {
            let key = if l.src.starts_with("hei") { "hei-normal" } else { "bai-normal" };
            if let Some(tex) = es.assets.portrait(ui.ctx(), key) {
                let h = thumb.height() * 0.94;
                let w = h * 0.74;
                let dst = Rect::from_center_size(Pos2::new(thumb.center().x, thumb.bottom() - h * 0.48), Vec2::new(w, h));
                ui.painter().with_clip_rect(clip.intersect(thumb)).image(tex.id(), dst, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            }
        }
        "文字" => {
            widgets::draw_bold(ui, clip.intersect(thumb), thumb, &l.src, 16.0, Color32::WHITE, Align2::CENTER_CENTER);
        }
        "效果" | "系统" => {
            ui.painter().with_clip_rect(clip.intersect(thumb)).rect_filled(thumb, 0.0, Color32::from_rgba_unmultiplied(21, 140, 186, 60));
        }
        _ => {}
    }
    ui.painter().with_clip_rect(clip).rect_stroke(thumb, 0.0, Stroke::new(1.0, t.line1));
}

fn draw_detail(ui: &mut Ui, t: &Tokens, local: &mut CompLocal, det: Rect) {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    let x = det.left() + 16.0;
    let w = det.width() - 32.0;
    let mut y = det.top() + 16.0;
    if local.layers.is_empty() {
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 22.0)), "没有选中的容器", 13.0, t.fg2, Align2::LEFT_CENTER);
        return;
    }
    local.rack_sel = local.rack_sel.min(local.layers.len() - 1);
    let li = local.rack_sel;
    let on_stage = local.on_stage.get(li).copied().unwrap_or(true);
    bold_line(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w - 60.0, 24.0)), "容器属性", 14.0, t.fg1);
    widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(x + 76.0, y), Pos2::new(x + w - 40.0, y + 24.0)), &format!("{} · {}", if on_stage { "上场" } else { "候场" }, local.layers[li].kind), 12.0, t.fg2, Align2::LEFT_CENTER);
    y += 34.0;

    // 舞台即时预览框（画棋盘格 + 当前素材立绘/背景示意）
    let pv = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, w * 0.56));
    p.rect_filled(pv, 1.0, Color32::from_rgb(0x13, 0x1e, 0x2b));
    p.rect_stroke(pv.shrink(0.5), 1.0, Stroke::new(1.0, t.line2));
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x + 4.0, y - 18.0), Vec2::new(120.0, 16.0)), "舞台即时预览", 11.0, t.fg2, Align2::LEFT_CENTER);
    let st_info = format!("第 {:.2} 秒", local.head_sec);
    widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(x + w - 90.0, y - 18.0), Pos2::new(x + w, y - 2.0)), &st_info, 11.0, t.fg2, Align2::RIGHT_CENTER);
    // 预览里画立绘缩略（用 layer 参数位移缩放预览）
    let cur = local.layers[li].clone();
    // 临时把图层属性映射到一个屏幕 16:9 框，画示意角色位置
    if cur.kind == "角色" || cur.kind == "常驻立绘" {
        let px = pv.center().x + cur.x * pv.width() / 1920.0;
        let py = pv.center().y + cur.y * pv.height() / 1080.0;
        let h = (pv.height() * 0.9 * cur.scale.abs()).min(pv.height() * 2.0);
        let cr = Rect::from_center_size(Pos2::new(px, py), Vec2::new(h * 0.65, h));
        p.rect_filled(cr.intersect(pv), 4.0, Color32::from_rgba_unmultiplied(226, 242, 248, 200));
        p.rect_stroke(cr.intersect(pv), 4.0, Stroke::new(1.0, t.accent));
        widgets::draw_text(ui, clip, cr.intersect(pv), &cur.name, 12.0, t.accent_ink, Align2::CENTER_CENTER);
    } else {
        widgets::draw_text(ui, clip, pv, &cur.src, 14.0, Color32::from_rgb(0xdd, 0xe8, 0xf0), Align2::CENTER_CENTER);
    }
    y = pv.bottom() + 12.0;

    // 容器名称输入
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 18.0)), "容器名称", 12.0, t.fg2, Align2::LEFT_CENTER);
    y += 22.0;
    let name_r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 30.0));
    // 用本地缓冲存名称，避免每帧 String 借用冲突
    let buf_id = ui.id().with(("rack-name-buf", li));
    let mut nbuf: String = ui.ctx().data(|d| d.get_temp::<String>(buf_id)).unwrap_or_else(|| cur.name.clone());
    let resp = widgets::text_input(ui, t, name_r, ("rack-name", li), &mut nbuf, "容器名称");
    if resp.changed() {
        local.layers[li].name = nbuf.clone();
        local.dirty = true;
    }
    ui.ctx().data_mut(|d| d.insert_temp(buf_id, nbuf));
    y += 42.0;

    // 素材选择按钮组
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 18.0)), "素材载体（点击替换）", 12.0, t.fg2, Align2::LEFT_CENTER);
    y += 22.0;
    let srcs: [&str; 6] = if cur.kind == "角色" || cur.kind == "常驻立绘" {
        ["bai-normal", "hei-normal", "bai-happy", "hei-angry", "bai-think", "hei-cold"]
    } else {
        ["bg_street", "bg_hall", "bg_study", "bg_window", "bg_void", "书房"]
    };
    for (i, s) in srcs.iter().enumerate() {
        let bw = (w - 12.0) / 3.0;
        let r = Rect::from_min_size(Pos2::new(x + (i % 3) as f32 * (bw + 6.0), y + (i / 3) as f32 * 28.0), Vec2::new(bw, 24.0));
        if widgets::button(ui, ("rack-src-btn", li, i), r, s, BtnStyle::Tab(cur.src == *s), t, true).clicked() {
            local.layers[li].src = s.to_string();
            local.dirty = true;
        }
    }
    y += 64.0;

    // 加入演出 checkbox
    let chk_r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 34.0));
    if widgets::checkbox(ui, t, chk_r, ("rack-on-stage", li), on_stage, "加入演出").clicked() {
        if let Some(slot) = local.on_stage.get_mut(li) {
            *slot = !*slot;
            local.layers[li].visible = *slot;
            local.dirty = true;
        }
    }
    y += 42.0;

    // 快捷属性：位置 X/Y、缩放、旋转（可直接输入数值）
    let pr = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, det.bottom() - y - 16.0));
    if pr.height() > 90.0 {
        draw_quick_props(ui, t, local, li, pr);
    }
}

fn draw_quick_props(ui: &mut Ui, t: &Tokens, local: &mut CompLocal, li: usize, pr: Rect) {
    let clip = ui.clip_rect();
    ui.painter().with_clip_rect(clip).rect_filled(pr, 1.0, t.bg_app);
    ui.painter().with_clip_rect(clip).rect_stroke(pr.shrink(0.5), 1.0, Stroke::new(1.0, t.line1));
    let x = pr.left() + 10.0;
    let w = pr.width() - 20.0;
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x, pr.top() + 6.0), Vec2::new(w, 20.0)), "快捷属性  改动会记录为关键帧", 11.0, t.fg2, Align2::LEFT_CENTER);
    let fields: [(&str, u8, f32, f32, &str); 4] = [
        ("位置 X px", 0, -960.0, 960.0, "x"),
        ("位置 Y px", 1, -540.0, 540.0, "y"),
        ("缩放 %", 2, 10.0, 300.0, "scale"),
        ("旋转 °", 3, -180.0, 180.0, "rot"),
    ];
    for (i, (lbl, _, mn, mx, tag)) in fields.iter().enumerate() {
        let col = i % 2;
        let row = i / 2;
        let bx = x + col as f32 * (w * 0.5);
        let by = pr.top() + 32.0 + row as f32 * 56.0;
        if by + 50.0 > pr.bottom() {
            break;
        }
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(bx, by), Vec2::new(w * 0.46, 16.0)), lbl, 11.0, t.fg2, Align2::LEFT_CENTER);
        let ir = Rect::from_min_size(Pos2::new(bx, by + 19.0), Vec2::new(w * 0.45, 28.0));
        let cur_v = match tag {
            &"x" => local.layers[li].x,
            &"y" => local.layers[li].y,
            &"scale" => local.layers[li].scale * 100.0,
            _ => local.layers[li].rot,
        };
        let id = ui.id().with(("rack-pbuf", li, i));
        let mut buf: String = ui.ctx().data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| format!("{:.0}", cur_v));
        // 外部滑块改过时同步
        if !ui.ctx().memory(|m| m.has_focus(egui::Id::new(("mw-input", &("rack-pv", li, i))))) {
            let fmt = format!("{:.0}", cur_v);
            if buf.parse::<f32>().map(|v| (v - cur_v).abs() > 0.6).unwrap_or(true) {
                buf = fmt;
            }
        }
        let resp = widgets::text_input(ui, t, ir, ("rack-pv", li, i), &mut buf, "");
        if resp.changed() {
            if let Ok(v) = buf.trim().parse::<f32>() {
                let v = v.clamp(*mn, *mx);
                let prop = ["x", "y", "s", "r"][i.min(3)];
                let track_val = if i == 2 { v as f64 } else { v as f64 };
                match i {
                    0 => local.layers[li].x = v,
                    1 => local.layers[li].y = v,
                    2 => local.layers[li].scale = (v / 100.0).max(0.05),
                    _ => local.layers[li].rot = v,
                }
                let recording = local.rec.is_some();
                let layer = &mut local.layers[li];
                if recording || crate::composer::composer_keyframes::track_has(layer, prop) {
                    // 录制中 / 已有逐属性轨道：按当前帧写入关键帧（与属性面板秒表同步）。
                    crate::composer::composer_keyframes::rec_key(layer, prop, track_val, local.head_sec, crate::composer::composer_keyframes::FPS);
                    crate::composer::composer_keyframes::sync_legacy_prop(layer, prop);
                } else {
                    layer.prop_keys[i].push(local.head_sec);
                    layer.props_anim[i] = true;
                }
                local.dirty = true;
            }
        }
        ui.ctx().data_mut(|d| d.insert_temp(id, buf));
    }
}

fn bold_line(ui: &Ui, clip: Rect, r: Rect, s: &str, size: f32, color: Color32) {
    widgets::draw_bold(ui, clip, r, s, size, color, Align2::LEFT_CENTER);
}

#[allow(dead_code)]
fn _unused_dur(local: &CompLocal) -> f32 { duration_sec(&local.comp_dur) }
