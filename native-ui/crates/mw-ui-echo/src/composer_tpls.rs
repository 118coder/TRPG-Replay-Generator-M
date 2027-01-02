//! 演出台 tab2「模板总览」：左分类栏 + 搜索 + 内置 60 个（11 内置示例 + 49 系统规则）+ 我的模板卡片网格。
//! 点击「应用到剧本」把模板对应的 RGL 指令插入当前行之后并 `st.set_script` 写回（自动进撤销栈与编译）。

use super::composer_data::{BUILTIN_TEMPLATES, SYS_GROUPS, SYS_TEMPLATES, TplDef};
use super::composer_model::{insert_rgl_lines, CompLocal};
use crate::stage_view::{self, StageOpts};
use crate::svgicon;
use crate::widgets::{self, BtnStyle};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;

#[derive(Clone)]
struct TplRow {
    key: String,
    name: String,
    group: String,
    desc: String,
    meta: String,
    line: String,
    mine: bool,
    mine_idx: usize,
    seed: u32,
}

fn collect_all(local: &CompLocal, st: &AppState) -> Vec<TplRow> {
    let mut v = Vec::new();
    for (i, t) in local.mine.iter().enumerate() {
        v.push(TplRow {
            key: format!("mine-{}", i),
            name: t.name.clone(),
            group: "我的模板".into(),
            desc: if t.desc.is_empty() { "自存演出草稿".into() } else { t.desc.clone() },
            meta: format!("{:.1}s", t.dur),
            line: t.line.clone(),
            mine: true,
            mine_idx: i,
            seed: i as u32,
        });
    }
    for (i, t) in BUILTIN_TEMPLATES.iter().enumerate() {
        v.push(from_def(t, format!("b-{}", i), i as u32 + 100));
    }
    for (i, t) in SYS_TEMPLATES.iter().enumerate() {
        v.push(from_def(t, format!("s-{}", i), i as u32 + 200));
    }
    let used = st.rgl.lines().filter(|l| l.trim_start().starts_with("<compose>:")).count();
    let _ = used;
    v
}

fn from_def(t: &TplDef, key: String, seed: u32) -> TplRow {
    let meta = if t.dur > 0.0 {
        format!("{} 层 · {:.1}s", t.layers, t.dur)
    } else {
        "系统规则 · 持续生效".into()
    };
    TplRow {
        key,
        name: t.name.into(),
        group: t.group.into(),
        desc: t.desc.into(),
        meta,
        line: t.line.into(),
        mine: false,
        mine_idx: 0,
        seed,
    }
}

pub fn draw_templates(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, local: &mut CompLocal, rack: Rect) {
    let clip = ui.clip_rect();
    let rail_w = 232.0;
    ui.painter().with_clip_rect(clip).rect_filled(rack, 0.0, t.bg_app);
    let rail = Rect::from_min_max(rack.min, Pos2::new(rack.left() + rail_w, rack.bottom()));
    let main = Rect::from_min_max(Pos2::new(rail.right(), rack.top()), rack.max);
    ui.painter().with_clip_rect(clip).rect_stroke(rail.shrink(0.5), 0.0, Stroke::new(1.0, t.line1));
    widgets::vline(ui, clip, rail.right(), rail.top(), rail.bottom(), t.line1);

    let all = collect_all(local, st);
    let pending_del = ui.ctx().data_mut(|d| d.remove_temp::<i64>(egui::Id::new("cm-tpl-pending-del")));
    if let Some(idx) = pending_del { if (idx as usize) < local.mine.len() { local.mine.remove(idx as usize); st.toast(ToastLevel::Info, "已删除我的模板"); } }
    let used_count = st.rgl.lines().filter(|l| l.trim_start().starts_with("<compose>:")).count();

    // 左栏搜索框
    let sr = Rect::from_min_size(Pos2::new(rail.left() + 12.0, rail.top() + 14.0), Vec2::new(rail.width() - 24.0, 30.0));
    widgets::text_input(ui, t, sr, "cm-tpl-q", &mut local.tpl_query, "搜索模板名称或说明…");

    // 分类项
    let nav: Vec<(usize, String, String, usize)> = vec![
        (0, "全部模板".into(), "grid".into(), all.len() + used_count),
        (1, "我的模板".into(), "sparkle".into(), local.mine.len()),
        (2, "内置示例".into(), "film".into(), BUILTIN_TEMPLATES.len()),
        (3, "系统规则".into(), "sliders-horizontal".into(), SYS_TEMPLATES.len()),
    ];
    let mut ny = sr.bottom() + 14.0;
    for (idx, label, ic, count) in &nav {
        let active = local.tpl_tab == *idx && local.tpl_sub == usize::MAX;
        if nav_btn(ui, t, rail, ny, label, ic, *count, active) {
            local.tpl_tab = *idx;
            local.tpl_sub = usize::MAX;
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cm-tpl-scroll"), 0.0f32));
        }
        ny += 32.0;
        if *idx == 3 {
            for (si, (_, gname, _)) in SYS_GROUPS.iter().enumerate() {
                let cnt = SYS_TEMPLATES.iter().filter(|x| x.group == *gname).count();
                let sr2 = Rect::from_min_size(Pos2::new(rail.left() + 28.0, ny), Vec2::new(rail.width() - 38.0, 26.0));
                let sub_on = local.tpl_tab == 3 && local.tpl_sub == si;
                let r2 = ui.interact(sr2, ui.id().with(("tpl-sub", si)), Sense::click());
                let p = ui.painter().with_clip_rect(clip);
                if sub_on || r2.hovered() {
                    p.rect_filled(sr2, 1.0, t.accent_soft);
                }
                widgets::draw_text(ui, clip, sr2.shrink2(Vec2::new(10.0, 0.0)), gname, 12.0, if sub_on { t.accent_ink } else { t.fg2 }, Align2::LEFT_CENTER);
                widgets::draw_text(ui, clip, sr2.shrink2(Vec2::new(12.0, 0.0)), &cnt.to_string(), 11.0, t.fg3, Align2::RIGHT_CENTER);
                if r2.clicked() {
                    local.tpl_tab = 3;
                    local.tpl_sub = si;
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cm-tpl-scroll"), 0.0f32));
                }
                ny += 27.0;
            }
        }
    }
    // 当前剧本已用
    let used_active = local.tpl_tab == 4;
    if nav_btn(ui, t, rail, ny + 2.0, "当前剧本已用", "book-open-text", used_count, used_active) {
        local.tpl_tab = 4;
        local.tpl_sub = usize::MAX;
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cm-tpl-scroll"), 0.0f32));
    }

    // 左栏底部操作
    let fy = rail.bottom() - 132.0;
    if widgets::button(ui, "tpl-foot-new", Rect::from_min_size(Pos2::new(rail.left() + 14.0, fy), Vec2::new(rail.width() - 28.0, 32.0)), "+ 新建演出项目", BtnStyle::Primary, t, true).clicked() {
        local.layers = vec![super::composer_model::StageLayer::scene_container()];
        local.sel_layer = 0;
        es.composer_tab = 3;
        st.toast(ToastLevel::Success, "已新建空白演出草稿（5 秒）");
    }
    if widgets::button(ui, "tpl-foot-save", Rect::from_min_size(Pos2::new(rail.left() + 14.0, fy + 40.0), Vec2::new(rail.width() - 28.0, 30.0)), "保存当前为模板", BtnStyle::Secondary, t, true).clicked() {
        save_current_template(st, local, es);
    }

    // 主区标题
    let hx = main.left() + 20.0;
    let hw = main.width() - 40.0;
    let head_title = match local.tpl_tab {
        1 => "我的模板".to_string(),
        2 => "内置示例".into(),
        3 => if local.tpl_sub != usize::MAX { format!("系统规则 · {}", SYS_GROUPS[local.tpl_sub].1) } else { "系统规则模板".into() },
        4 => "当前剧本已用".into(),
        _ => "全部模板".into(),
    };
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(hx, main.top() + 16.0), Vec2::new(240.0, 26.0)), &head_title, 16.0, t.fg1, Align2::LEFT_CENTER);
    // 标题计数徽标
    let tw = widgets::bold_width(ui, &head_title, 16.0);

    // 过滤列表
    let q = local.tpl_query.trim().to_lowercase();
    let shown: Vec<TplRow> = all.iter().filter(|r| {
        let tab_ok = match local.tpl_tab {
            1 => r.mine,
            2 => r.group == "内置示例",
            3 => {
                if local.tpl_sub != usize::MAX {
                    r.group == SYS_GROUPS[local.tpl_sub].1
                } else {
                    r.group != "内置示例" && r.group != "我的模板"
                }
            }
            4 => false,
            _ => true,
        };
        let q_ok = q.is_empty() || r.name.to_lowercase().contains(&q) || r.desc.to_lowercase().contains(&q) || r.group.to_lowercase().contains(&q);
        tab_ok && q_ok
    }).cloned().collect();
    let badge_r = Rect::from_min_size(Pos2::new(hx + tw + 10.0, main.top() + 19.0), Vec2::new(60.0, 20.0));
    ui.painter().with_clip_rect(clip).rect_filled(badge_r, 9.0, t.bg_sunken);
    widgets::draw_text(ui, clip, badge_r, &format!("{} 项", shown.len()), 11.0, t.fg2, Align2::CENTER_CENTER);
    widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(main.right() - 280.0, main.top() + 20.0), Pos2::new(main.right() - 20.0, main.top() + 38.0)), &format!("内置 {} 个 · 我的 {} 个", BUILTIN_TEMPLATES.len() + SYS_TEMPLATES.len(), local.mine.len()), 11.0, t.fg2, Align2::RIGHT_CENTER);

    // 主区滚动体
    let body = Rect::from_min_max(Pos2::new(main.left(), main.top() + 52.0), main.max).shrink2(Vec2::new(20.0, 8.0));
    let scroll_id = egui::Id::new("cm-tpl-scroll");
    let mut scroll: f32 = ui.ctx().data(|d| d.get_temp(scroll_id).unwrap_or(0.0));
    if ui.interact(body, ui.id().with("tpl-body"), Sense::hover()).hovered() {
        scroll -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    scroll = scroll.clamp(0.0, estimate_h(&shown, local.tpl_tab, used_count, body.width()).max(0.0));
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll));
    local.tpl_scroll = scroll;

    let p = ui.painter().with_clip_rect(clip);
    let mut y = body.top() - scroll;
    if local.tpl_tab == 4 {
        let mut found = 0;
        let rgl_lines: Vec<String> = st.rgl.lines().map(str::to_string).collect();
        for (li, line) in rgl_lines.iter().enumerate() {
            let line = line.as_str();
            if !line.trim_start().starts_with("<compose>:") {
                continue;
            }
            let lno = li + 1;
            if !q.is_empty() && !line.to_lowercase().contains(&q) {
                continue;
            }
            let rr = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(body.width(), 42.0));
            if rr.bottom() > body.top() && rr.top() < body.bottom() {
                ui.painter().with_clip_rect(clip).rect_filled(rr, 2.0, t.bg_raised);
                ui.painter().with_clip_rect(clip).rect_stroke(rr.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
                widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(rr.left() + 12.0, rr.top() + 11.0), Vec2::new(70.0, 20.0)), &format!("第 {} 行", lno), 12.0, t.accent_ink, Align2::LEFT_CENTER);
                let nm = line.split("name=").nth(1).and_then(|s| s.split(',').next()).unwrap_or("未命名演出");
                widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(rr.left() + 90.0, rr.top() + 10.0), Vec2::new(rr.width() - 220.0, 22.0)), nm, 13.0, t.fg1, Align2::LEFT_CENTER);
                if widgets::button(ui, ("tpl-open-line", lno), Rect::from_min_max(Pos2::new(rr.right() - 110.0, rr.top() + 7.0), Pos2::new(rr.right() - 12.0, rr.bottom() - 7.0)), "打开编辑", BtnStyle::Secondary, t, true).clicked() {
                    st.select_line(lno - 1);
                    local.link_line = lno;
                    es.composer_tab = 3;
                }
            }
            y += 50.0;
            found += 1;
        }
        if found == 0 {
            draw_empty(ui, t, body.shrink(12.0), "当前剧本还没有插入演出，可切到「全部模板」点击「应用到剧本」。");
        }
        return;
    }

    // 「还没有自存模板」提示横条（我的模板为空且未搜索时）
    if (local.tpl_tab == 0 || local.tpl_tab == 1) && local.mine.is_empty() && q.is_empty() {
        let strip = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(body.width(), 56.0));
        if strip.bottom() > body.top() && strip.top() < body.bottom() {
            dashed_box(ui, strip, t.line2);
            let p = ui.painter().with_clip_rect(clip);
            svgicon::draw(&p, Rect::from_min_size(Pos2::new(strip.left() + 18.0, strip.top() + 19.0), Vec2::splat(18.0)), "sparkle", t.accent_ink, 1.6);
            widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(strip.left() + 46.0, strip.top() + 9.0), Vec2::new(200.0, 20.0)), "还没有自存模板", 12.0, t.fg1, Align2::LEFT_CENTER);
            widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(strip.left() + 46.0, strip.top() + 30.0), Vec2::new(strip.width() - 240.0, 18.0)), "在时间轴调好动作后保存到这里，方便跨剧本一键套用与换角。", 11.0, t.fg2, Align2::LEFT_CENTER);
            if widgets::button(ui, "strip-save", Rect::from_min_max(Pos2::new(strip.right() - 196.0, strip.top() + 14.0), Pos2::new(strip.right() - 108.0, strip.top() + 42.0)), "保存当前", BtnStyle::Secondary, t, true).clicked() {
                save_current_template(st, local, es);
            }
            if widgets::button(ui, "strip-new", Rect::from_min_max(Pos2::new(strip.right() - 100.0, strip.top() + 14.0), Pos2::new(strip.right() - 14.0, strip.top() + 42.0)), "+ 新建演出", BtnStyle::Primary, t, true).clicked() {
                es.composer_tab = 3;
            }
        }
        y += 66.0;
    }

    // 分组标题 + 4 列卡片网格（与 Web 内置示例分组结构一致）
    let cols = 4usize;
    let cw = ((body.width() - 14.0 * (cols as f32 - 1.0)) / cols as f32).max(120.0);
    let mut group_order: Vec<String> = Vec::new();
    for r in &shown {
        if !group_order.contains(&r.group) {
            group_order.push(r.group.clone());
        }
    }
    for gname in group_order {
        let rows_g: Vec<&TplRow> = shown.iter().filter(|r| r.group == gname).collect();
        if rows_g.is_empty() {
            continue;
        }
        if y + 28.0 > body.top() && y < body.bottom() {
            let icon_name = if gname == "内置示例" { "film" } else if gname == "我的模板" { "sparkle" } else { "sliders-horizontal" };
            let p = ui.painter().with_clip_rect(clip);
            svgicon::draw(&p, Rect::from_min_size(Pos2::new(body.left(), y + 4.0), Vec2::splat(16.0)), icon_name, t.fg1, 1.6);
            let lbl = format!("{}   {} 个 · {}", gname, rows_g.len(), if gname == "内置示例" { "开箱即用，点击应用到剧本" } else if gname == "我的模板" { "自存草稿" } else { "规则模板" });
            widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(body.left() + 24.0, y + 2.0), Vec2::new(body.width() - 24.0, 22.0)), &lbl, 13.0, t.fg1, Align2::LEFT_CENTER);
        }
        y += 30.0;
        for (chunk_i, chunk) in rows_g.chunks(cols).enumerate() {
            let row_top = y + chunk_i as f32 * 232.0;
            for (ci, item) in chunk.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(body.left() + ci as f32 * (cw + 14.0), row_top), Vec2::new(cw, 222.0));
                if r.bottom() > body.top() && r.top() < body.bottom() {
                    draw_tpl_card(ui, st, t, es, item, r, body);
                }
            }
        }
        y += chunk_rows_ceil(rows_g.len(), cols) as f32 * 232.0 + 12.0;
    }
    if shown.is_empty() {
        draw_empty(ui, t, body.shrink(12.0), if q.is_empty() { "还没有自存模板。在时间轴调好动作后点击右上角「保存模板」即可出现在这里。" } else { "没有找到匹配关键词的模板，试试更换关键词或清空搜索。" });
    }
}

fn nav_btn(ui: &mut Ui, t: &Tokens, rail: Rect, y: f32, label: &str, ic: &str, count: usize, active: bool) -> bool {
    let r = Rect::from_min_size(Pos2::new(rail.left() + 10.0, y), Vec2::new(rail.width() - 20.0, 30.0));
    let resp = ui.interact(r, ui.id().with(("cm-tpl-nav", label)), Sense::click());
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    if active {
        p.rect_filled(r, 1.0, t.accent_soft);
    } else if resp.hovered() {
        p.rect_filled(r, 1.0, t.hover);
    }
    let fg = if active { t.accent_ink } else { t.fg1 };
    svgicon::draw(&p, Rect::from_min_size(Pos2::new(r.left() + 10.0, r.center().y - 7.0), Vec2::splat(14.0)), ic, if active { t.accent_ink } else { t.fg2 }, 1.6);
    widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(r.left() + 32.0, r.top()), Pos2::new(r.right() - 40.0, r.bottom())), label, 13.0, fg, Align2::LEFT_CENTER);
    widgets::draw_bold(ui, clip, Rect::from_min_max(Pos2::new(r.right() - 38.0, r.top()), Pos2::new(r.right() - 8.0, r.bottom())), &count.to_string(), 11.0, if active { t.accent_ink } else { t.fg2 }, Align2::RIGHT_CENTER);
    resp.clicked()
}

fn draw_tpl_card(ui: &mut Ui, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, item: &TplRow, r: Rect, body: Rect) {
    let clip = ui.clip_rect().intersect(body);
    let resp = ui.interact(r, ui.id().with(("cm-tpl-card", &item.key)), Sense::click());
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(r, 1.0, t.bg_raised);
    p.rect_stroke(r.shrink(0.5), 1.0, Stroke::new(1.0, if resp.hovered() { t.accent } else { t.line1 }));

    // 封面（高 ~115，16:9 比例）：舞台缩略或规则示意色块
    let cover = Rect::from_min_size(Pos2::new(r.left() + 1.0, r.top() + 1.0), Vec2::new(r.width() - 2.0, ((r.width() - 2.0) * 0.5).min(118.0)));
    let cclip = clip.intersect(cover);
    if item.group != "内置示例" || item.name.starts_with("互动") || item.group.contains("规则") || item.group == "我的模板" {
        let hue = (item.seed.wrapping_mul(37) % 60) as u8;
        let base_col = if item.group == "我的模板" {
            Color32::from_rgb(0x16, 0x35, 0x4a)
        } else {
            match item.group.as_str() {
                "互动" => Color32::from_rgb(0x14, 0x2f, 0x42),
                "声音" => Color32::from_rgb(0x1e, 0x2a, 0x46),
                "画面滤镜" => Color32::from_rgb(0x2a, 0x20, 0x3a + (hue % 20)),
                "氛围" => Color32::from_rgb(0x1c, 0x33, 0x2e),
                _ => Color32::from_rgb(0x22, 0x30, 0x40),
            }
        };
        p.rect_filled(cover, 0.0, base_col);
        draw_sys_wireframe(ui, cclip, item, cover);
    } else {
        // 使用雪夜街道纯背景 + 立绘缩略做干净封面（避免 frame0 字幕与首字水印重叠）
        draw_clean_cover(ui, es, cover, item.seed, cclip);
    }
    // 底部 meta 条（Web .cm-tpl-cv-meta 右下角）
    if !item.meta.is_empty() {
        let mw = widgets::text_width(ui, &item.meta, 10.0) + 12.0;
        let mr = Rect::from_min_size(Pos2::new(cover.right() - mw - 5.0, cover.bottom() - 23.0), Vec2::new(mw, 19.0));
        p.rect_filled(mr, 1.0, Color32::from_rgba_unmultiplied(10, 14, 20, 185));
        widgets::draw_text(ui, cclip, mr, &item.meta, 10.0, Color32::WHITE, Align2::CENTER_CENTER);
    }

    // meta：名称 + 描述（Web 中名称在 cover 下方）
    let my = cover.bottom() + 8.0;
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(r.left() + 10.0, my), Vec2::new(r.width() - 20.0, 20.0)), &item.name, 13.0, t.fg1, Align2::LEFT_CENTER);
    widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(r.left() + 10.0, my + 23.0), Vec2::new(r.width() - 20.0, 17.0)), &item.desc, 11.0, t.fg2, Align2::LEFT_CENTER);

    // 底部按钮行：应用到剧本 / 预览编辑（+ 我的模板删除）
    let by = r.bottom() - 38.0;
    widgets::hline(ui, clip, by - 4.0, r.left(), r.right(), t.line1);
    if item.mine {
        let bw = (r.width() - 34.0) / 3.0;
        let r1 = Rect::from_min_size(Pos2::new(r.left() + 8.0, by), Vec2::new(bw * 1.8, 28.0));
        if widgets::button(ui, ("cm-tpl-apply", &item.key), r1, "应用到剧本", BtnStyle::Tab(true), t, true).clicked() {
            apply_template_line(st, &item.line, &item.name);
        }
        let r2 = Rect::from_min_size(Pos2::new(r1.right() + 6.0, by), Vec2::new(bw * 1.2 - 6.0, 28.0));
        let p2 = ui.painter().with_clip_rect(clip);
        p2.rect_filled(r2, 1.0, t.bg_app);
        p2.rect_stroke(r2.shrink(0.5), 1.0, Stroke::new(1.0, t.line1));
        let del_resp = ui.interact(r2, ui.id().with(("cm-tpl-del", item.mine_idx)), Sense::click());
        if del_resp.hovered() {
            p2.rect_filled(r2, 1.0, t.hover);
        }
        svgicon::draw(&p2, Rect::from_center_size(r2.center(), Vec2::splat(14.0)), "trash", t.danger_solid, 1.7);
        if del_resp.clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cm-tpl-pending-del"), item.mine_idx as i64));
        }
    } else {
        let apply_r = Rect::from_min_size(Pos2::new(r.left() + 8.0, by), Vec2::new(r.width() * 0.5 - 10.0, 28.0));
        if widgets::button(ui, ("cm-tpl-apply", &item.key), apply_r, "应用到剧本", BtnStyle::Secondary, t, true).clicked() {
            apply_template_line(st, &item.line, &item.name);
        }
        let open_r = Rect::from_min_size(Pos2::new(apply_r.right() + 6.0, by), Vec2::new(r.width() * 0.5 - 14.0, 28.0));
        if widgets::button(ui, ("cm-tpl-open", &item.key), open_r, "打开编辑", BtnStyle::Ghost, t, true).clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cm-tpl-open-line-str"), item.line.clone()));
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cm-tpl-open-name-str"), item.name.clone()));
        }
    }
    if resp.clicked() && !item.mine {
        apply_template_line(st, &item.line, &item.name);
    }
}

fn draw_sys_wireframe(ui: &Ui, clip: Rect, item: &TplRow, r: Rect) {
    let p = ui.painter().with_clip_rect(clip);
    let stroke = Stroke::new(1.2, Color32::from_rgba_unmultiplied(120, 210, 240, 150));
    p.line_segment([Pos2::new(r.left() + 14.0, r.bottom() - 16.0), Pos2::new(r.right() - 14.0, r.bottom() - 16.0)], stroke);
    match item.group.as_str() {
        "互动" => {
            // 互动座位剪影（参考 rack-hall.js seatWire）
            let n = 2 + (item.seed as usize % 3);
            for i in 0..n {
                let t01 = i as f32 / (n.max(2) - 1) as f32;
                let x = r.left() + r.width() * (0.2 + t01 * 0.6);
                let cy = r.bottom() - 28.0 - if i == 0 { 8.0 } else { 0.0 };
                p.circle_filled(Pos2::new(x, cy - 10.0), 6.0, Color32::from_rgba_unmultiplied(160, 225, 245, 190));
                p.rect_filled(Rect::from_center_size(Pos2::new(x, cy + 4.0), Vec2::new(18.0, 18.0)), 5.0, Color32::from_rgba_unmultiplied(160, 225, 245, 170));
            }
        }
        "声音" => {
            for i in 0..14 {
                let h = 10.0 + ((i * 29 + item.seed as usize * 7) % 34) as f32;
                let x = r.left() + 20.0 + i as f32 * ((r.width() - 40.0) / 14.0);
                p.line_segment([Pos2::new(x, r.center().y - h * 0.5), Pos2::new(x, r.center().y + h * 0.5)], Stroke::new(2.5, Color32::from_rgba_unmultiplied(150, 190, 255, 180)));
            }
        }
        _ => {
            for i in 0..3 {
                let bw = r.width() * (0.4 + 0.15 * i as f32);
                let br = Rect::from_center_size(Pos2::new(r.center().x, r.top() + 24.0 + i as f32 * 20.0), Vec2::new(bw, 10.0));
                p.rect_filled(br, 2.0, Color32::from_rgba_unmultiplied(255, 255, 255, 40));
            }
        }
    }
}

fn apply_template_line(st: &mut AppState, line: &str, name: &str) {
    let after = if st.selection_line > 0 { st.selection_line } else { 0 };
    if insert_rgl_lines(st, line, after, &format!("插入模板「{}」", name)) {
        st.toast(ToastLevel::Success, &format!("已把「{}」应用到第 {} 行之后（写入剧本，可撤销）", name, after.max(1)));
    } else {
        st.toast(ToastLevel::Warn, "当前没有打开的工程，无法写入剧本");
    }
}

pub fn save_current_template(st: &mut AppState, local: &mut CompLocal, es: &mut crate::uistate::EchoUi) -> usize {
    let dur = super::composer_model::duration_sec(&es.stage_duration_buf);
    let name = if es.stage_title_buf.trim().is_empty() { "未命名演出" } else { es.stage_title_buf.trim() }.to_string();
    let line = build_draft_compose_line(local, &name, dur);
    let desc = format!("{} 层 · 自存演出", local.layers.len());
    // 同名更新，否则新增
    if let Some(pos) = local.mine.iter().position(|m| m.name == name) {
        local.mine[pos] = super::composer_model::MyTemplate { name: name.clone(), desc, dur, line };
    } else {
        local.mine.push(super::composer_model::MyTemplate { name: name.clone(), desc, dur, line });
    }
    local.saved_snapshot = format!("{}|{:.2}", es.stage_title_buf, dur);
    local.dirty = false;
    st.toast(ToastLevel::Success, "已保存到我的模板");
    local.mine.len()
}

/// 把当前草稿图层编码为内核兼容的中文键 `<compose>` 行（严格无逗号分隔符冲突：外层用标准 data= 形式）。
pub fn build_draft_compose_line(local: &CompLocal, name: &str, dur: f32) -> String {
    let frames = (dur * 30.0).round().max(1.0) as i32;
    let mut layers = Vec::new();
    for (i, l) in local.layers.iter().enumerate() {
        let a = (l.start * 30.0).round().max(0.0) as i32;
        let b = (l.end * 30.0).round().max(a as f32 + 1.0) as i32;
        let mut obj = serde_json::json!({
            "编号": i + 1,
            "名称": l.name,
            "类型": l.kind,
            "素材": l.src,
            "入点": a.min(frames - 1),
            "出点": b.min(frames).max(a + 1),
            "关键帧": [[a.min(frames - 1), (960.0_f32 + l.x).round() as i32, (540.0_f32 + l.y).round() as i32, (l.scale * 100.0).round() as i32, l.rot.round() as i32, l.opacity.round() as i32, "平滑"]],
        });
        if l.kind == "效果" && !l.fx.is_empty() {
            obj["预设"] = serde_json::Value::String(l.fx.clone());
        }
        layers.push(obj);
    }
    let data = serde_json::json!({
        "版本": 2,
        "schemaVersion": 2,
        "docId": format!("draft-{}", name.len()),
        "帧率": 30,
        "自由叠放": true,
        "图层": layers,
    });
    format!("<compose>:name={},time=(0,{}),data={}", name.replace(',', "·"), frames, data)
}

fn estimate_h(shown: &[TplRow], tab: usize, _used: usize, _w: f32) -> f32 {
    if shown.is_empty() {
        return 200.0;
    }
    let mut groups: Vec<&str> = Vec::new();
    for r in shown {
        if !groups.contains(&r.group.as_str()) {
            groups.push(r.group.as_str());
        }
    }
    let mut h: f32 = if tab == 1 { 20.0 } else { 66.0 };
    for g in groups {
        let n = shown.iter().filter(|r| r.group == g).count() as f32;
        h += 42.0 + (n / 4.0).ceil() * 232.0 + 12.0;
    }
    h
}

fn chunk_rows_ceil(n: usize, cols: usize) -> usize {
    (n + cols - 1) / cols
}

fn draw_empty(ui: &Ui, t: &Tokens, r: Rect, msg: &str) {
    let clip = ui.clip_rect();
    let er = Rect::from_min_size(Pos2::new(r.left(), r.top() + 12.0), Vec2::new(r.width(), 128.0));
    ui.painter().with_clip_rect(clip).rect_filled(er, 2.0, t.bg_app);
    ui.painter().with_clip_rect(clip).rect_stroke(er.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
    widgets::draw_bold(ui, clip, Rect::from_center_size(Pos2::new(er.center().x, er.top() + 38.0), Vec2::new(er.width() - 30.0, 22.0)), "提示", 13.0, t.fg1, Align2::CENTER_CENTER);
    widgets::draw_wrapped(ui, clip, Pos2::new(er.left() + 24.0, er.top() + 66.0), er.width() - 48.0, msg, 12.0, t.fg2, 20.0);
}

fn dashed_box(ui: &Ui, r: Rect, color: Color32) {
    let clip = ui.clip_rect();
    ui.painter().with_clip_rect(clip).rect_filled(r, 2.0, Color32::from_rgb(0xfb, 0xfb, 0xfb));
    let p = ui.painter().with_clip_rect(clip);
    let mut x = r.left();
    while x < r.right() {
        p.line_segment([Pos2::new(x, r.top()), Pos2::new((x + 5.0).min(r.right()), r.top())], Stroke::new(1.0, color));
        p.line_segment([Pos2::new(x, r.bottom()), Pos2::new((x + 5.0).min(r.right()), r.bottom())], Stroke::new(1.0, color));
        x += 9.0;
    }
    let mut y = r.top();
    while y < r.bottom() {
        p.line_segment([Pos2::new(r.left(), y), Pos2::new(r.left(), (y + 5.0).min(r.bottom()))], Stroke::new(1.0, color));
        p.line_segment([Pos2::new(r.right(), y), Pos2::new(r.right(), (y + 5.0).min(r.bottom()))], Stroke::new(1.0, color));
        y += 9.0;
    }
}

fn draw_clean_cover(ui: &Ui, es: &mut crate::uistate::EchoUi, cover: Rect, seed: u32, clip: Rect) {
    let ctx = ui.ctx().clone();
    crate::composer::composer_model::draw_snow_backdrop(&ui.painter().with_clip_rect(clip), cover);
    if !item_group_is_bg(seed) {
        let key = if seed % 2 == 0 { "bai-normal" } else { "hei-normal" };
        if let Some(pt) = es.assets.portrait(&ctx, key) {
            let h = cover.height() * 0.96;
            let w = h * 0.74;
            let cx = cover.left() + cover.width() * (0.32 + 0.36 * ((seed % 3) as f32 / 2.0));
            let dst = Rect::from_center_size(Pos2::new(cx, cover.bottom() - h * 0.44), Vec2::new(w, h));
            ui.painter().with_clip_rect(clip).image(pt.id(), dst, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
    }
}

fn item_group_is_bg(seed: u32) -> bool {
    seed % 5 == 3
}
