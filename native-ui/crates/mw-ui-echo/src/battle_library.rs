//! 战斗卡片库视图 + 右侧卡片详情/编辑抽屉（复刻 Web `battle-cards.js` / `battle-panels.js`）。

use super::battle_model::{self, BtLocal, CastEntry, LibData, SkillEntry, PORTRAIT_CHOICES};
use crate::svgicon;
use crate::widgets::{self, BtnStyle};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;

pub const ICO_NEW: &str = "M14 2H5v20h14V7zm0 0v5h5M8 14h8m-4-4v8";
pub const ICO_CARDS: &str = "M4 6h13v15H4zM7 3h13v15M7 18a3.5 3.5 0 0 1 7 0M13 11a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0Z";
pub const ICO_ALLY: &str = "M12 2 3 6v5q0 6 9 11 9-5 9-11V6zM8 12l3 3 5-6";
pub const ICO_ENEMY: &str = "M4 4v17M4 5q4-3 8 0t8 0v10q-4 3-8 0t-8 0";
pub const ICO_SKILL: &str = "m14 2-10 12h7l-1 8 10-12h-7z";

pub fn draw_bt_icon(p: &egui::Painter, r: Rect, d: &str, col: Color32) {
    svgicon::draw_path(p, r, d, col, 1.65, false);
}

pub fn skill_art_path(style: &str) -> String {
    let raw = match style {
        "slash" => "M9 53Q18 30 52 9Q28 29 9 53Z",
        "heal" => "M26 15H38V26H49V38H38V49H26V38H15V26H26Z",
        _ => "M32 22L35 29L42 32L35 35L32 42L29 35L22 32L29 29Z",
    };
    scale_64_24(raw)
}

fn scale_64_24(d: &str) -> String {
    let mut out = String::new();
    let mut num = String::new();
    let flush = |out: &mut String, num: &mut String| {
        if !num.is_empty() {
            if let Ok(v) = num.parse::<f32>() {
                out.push_str(&format!("{:.3}", v * 24.0 / 64.0));
            }
            num.clear();
        }
    };
    for ch in d.chars() {
        if ch.is_ascii_digit() || ch == '.' || ch == '-' {
            num.push(ch);
        } else {
            flush(&mut out, &mut num);
            out.push(ch);
        }
    }
    flush(&mut out, &mut num);
    out
}

#[derive(Clone, Default)]
pub struct DrawerState {
    pub open: bool,
    pub is_new: bool,
    pub tab: usize, // 0 cast / 1 skill
    pub idx: usize,
    pub confirm_delete: bool,
    pub name: String,
    pub hp: String,
    pub team_ally: bool,
    pub src: String,
    pub skill_ids: Vec<i64>,
    pub style: String,
    pub amount: String,
}

impl DrawerState {
    pub fn from_cast(i: usize, c: &CastEntry, is_new: bool) -> Self {
        Self {
            open: true,
            is_new,
            tab: 0,
            idx: i,
            confirm_delete: false,
            name: c.name.clone(),
            hp: c.hp.to_string(),
            team_ally: c.is_ally(),
            src: c.src.clone(),
            skill_ids: c.skill_ids.clone(),
            style: "pulse".into(),
            amount: "25".into(),
        }
    }

    pub fn from_skill(i: usize, s: &SkillEntry) -> Self {
        Self {
            open: true,
            is_new: false,
            tab: 1,
            idx: i,
            confirm_delete: false,
            name: s.name.clone(),
            hp: "100".into(),
            team_ally: true,
            src: "bai-normal".into(),
            skill_ids: Vec::new(),
            style: s.style.clone(),
            amount: s.amount.to_string(),
        }
    }

    pub fn apply(&self, lib: &mut LibData) -> bool {
        if self.tab == 0 {
            if self.idx >= lib.cast.len() {
                return false;
            }
            let hp = self.hp.trim().parse::<i64>().unwrap_or(100).clamp(1, 999999);
            let name = self.name.trim();
            lib.cast[self.idx].name = if name.is_empty() { "未命名角色" } else { name }.to_string();
            lib.cast[self.idx].hp = hp;
            lib.cast[self.idx].team = if self.team_ally { "ally".into() } else { "enemy".into() };
            lib.cast[self.idx].src = self.src.clone();
            lib.cast[self.idx].skill_ids = self.skill_ids.clone();
        } else {
            if self.idx >= lib.skills.len() {
                return false;
            }
            let name = self.name.trim();
            lib.skills[self.idx].name = if name.is_empty() { "未命名技能" } else { name }.to_string();
            lib.skills[self.idx].style = self.style.clone();
            lib.skills[self.idx].amount = self.amount.trim().parse::<i64>().unwrap_or(25);
        }
        true
    }
}

pub const CARD_W: f32 = 193.0;
pub const CARD_H: f32 = 240.0;
pub const CARD_GAP: f32 = 8.0;

pub fn card_rect(grid: Rect, head: f32, idx: usize) -> Rect {
    let cols = (((grid.width() - 6.0 + CARD_GAP) / (CARD_W + CARD_GAP)).floor() as usize).max(1);
    let col = idx % cols;
    let row = idx / cols;
    Rect::from_min_size(Pos2::new(grid.left() + 2.0 + col as f32 * (CARD_W + CARD_GAP), head + row as f32 * (CARD_H + CARD_GAP)), Vec2::new(CARD_W, CARD_H))
}

pub fn draw_cast_card(ui: &mut Ui, ctx: &egui::Context, t: &Tokens, es: &mut crate::uistate::EchoUi, r: Rect, c: &CastEntry, selected: bool, _i: usize) -> bool {
    let clip = ui.clip_rect();
    let resp = ui.interact(r, ui.id().with(("bt-cast", c.id, &c.name)), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter().with_clip_rect(clip);
    let accent_sel = hovered || selected;
    p.rect_filled(r, 2.0, if selected { t.accent_soft } else { t.bg_raised });
    p.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, if accent_sel { t.accent } else { t.line1 }));
    let inner = r.shrink(1.0);

    let title_r = Rect::from_min_size(inner.min, Vec2::new(inner.width(), 32.0));
    p.rect_filled(title_r, 0.0, if selected { t.accent_soft } else { t.bg_app });
    widgets::draw_bold_fit(ui, clip, title_r.shrink2(Vec2::new(9.0, 0.0)), &c.name, 13.0, t.fg1, Align2::LEFT_CENTER);
    widgets::hline(ui, clip, title_r.bottom() - 0.5, title_r.left(), title_r.right(), t.line1);

    // 封面 176 白底立绘
    let cover_r = Rect::from_min_size(Pos2::new(inner.left(), title_r.bottom()), Vec2::new(inner.width(), 176.0));
    p.rect_filled(cover_r, 0.0, if selected { t.accent_soft } else { Color32::WHITE });
    let img_box = cover_r.shrink2(Vec2::new(6.0, 9.0));
    let mut drew = false;
    if let Some(tex) = es.assets.portrait(ctx, &c.src) {
        let sz = tex.size_vec2();
        let scale = (img_box.width() / sz.x).min(img_box.height() / sz.y);
        let dst = Rect::from_center_size(img_box.center(), Vec2::new(sz.x * scale, sz.y * scale));
        let cp = ui.painter().with_clip_rect(clip.intersect(img_box));
        cp.image(tex.id(), dst, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        drew = true;
    }
    if !drew {
        let initial: String = c.name.chars().next().map(|ch| ch.to_string()).unwrap_or_default();
        widgets::draw_text(ui, clip, img_box, &initial, 52.0, if c.is_ally() { t.accent_ink } else { t.warn_ink }, Align2::CENTER_CENTER);
    }
    // 阵营徽章（Web .bt-faction：right 5 top 5，padding 2px 5px，14 图标 + 4 + 文案）
    {
        let ally = c.is_ally();
        let label = if ally { "我方" } else { "敌方" };
        let lw = widgets::text_width(ui, label, 12.0);
        let w = (5.0 + 14.0 + 4.0 + lw + 5.0 + 2.0).max(54.0);
        let br = Rect::from_min_size(Pos2::new(cover_r.right() - 5.0 - w, cover_r.top() + 5.0), Vec2::new(w, 23.0));
        let fg = if ally { Color32::from_rgb(0x0e, 0x5f, 0x80) } else { Color32::from_rgb(0x8f, 0x47, 0x00) };
        p.rect_filled(br, 1.0, Color32::WHITE);
        p.rect_stroke(br.shrink(0.5), 1.0, Stroke::new(1.0, t.line1));
        draw_bt_icon(&p, Rect::from_min_size(Pos2::new(br.left() + 5.0, br.center().y - 7.0), Vec2::splat(14.0)), if ally { ICO_ALLY } else { ICO_ENEMY }, fg);
        widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(br.left() + 23.0, br.top()), Pos2::new(br.right() - 4.0, br.bottom())), label, 12.0, fg, Align2::LEFT_CENTER);
    }

    // 底栏 30：HP 100 · 3 个技能（单空格分隔与 Web `HP ${a.hp}　·　` 视觉一致，用全角空格）
    {
        let foot = Rect::from_min_size(Pos2::new(inner.left(), cover_r.bottom()), Vec2::new(inner.width(), 30.0));
        p.rect_filled(foot, 0.0, t.bg_raised);
        widgets::hline(ui, clip, foot.top() + 0.5, foot.left(), foot.right(), t.line1);
        let text = format!("HP {}　·　{} 个技能", c.hp, c.skill_ids.len());
        widgets::draw_text(ui, clip, foot.shrink2(Vec2::new(9.0, 0.0)), &text, 12.0, t.fg2, Align2::LEFT_CENTER);
    }
    resp.clicked()
}

pub fn draw_skill_card(ui: &mut Ui, t: &Tokens, r: Rect, s: &SkillEntry, selected: bool, _i: usize) -> bool {
    let clip = ui.clip_rect();
    let resp = ui.interact(r, ui.id().with(("bt-skill", s.id)), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(r, 2.0, if selected { t.accent_soft } else { t.bg_raised });
    p.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, if hovered || selected { t.accent } else { t.line1 }));
    let inner = r.shrink(1.0);
    let title_r = Rect::from_min_size(inner.min, Vec2::new(inner.width(), 32.0));
    p.rect_filled(title_r, 0.0, if selected { t.accent_soft } else { t.bg_app });
    widgets::draw_bold_fit(ui, clip, title_r.shrink2(Vec2::new(9.0, 0.0)), &s.name, 13.0, t.fg1, Align2::LEFT_CENTER);
    widgets::hline(ui, clip, title_r.bottom() - 0.5, title_r.left(), title_r.right(), t.line1);

    let cover_r = Rect::from_min_size(Pos2::new(inner.left(), title_r.bottom()), Vec2::new(inner.width(), 176.0));
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(cover_r, 0.0, if selected { t.accent_soft } else { t.bg_raised });
    // 右上角流派标签
    let st_lbl = battle_model::style_label(&s.style);
    let tag_w = widgets::text_width(ui, st_lbl, 11.0) + 12.0;
    let tr = Rect::from_min_size(Pos2::new(cover_r.right() - tag_w - 6.0, cover_r.top() + 6.0), Vec2::new(tag_w, 20.0));
    let tag_bg = match s.style.as_str() {
        "slash" => Color32::from_rgb(0xff, 0xec, 0xe0),
        "heal" => Color32::from_rgb(0xe6, 0xf6, 0xea),
        _ => Color32::from_rgb(0xe8, 0xf2, 0xfa),
    };
    p.rect_filled(tr, 2.0, tag_bg);
    widgets::draw_text(ui, clip, tr, st_lbl, 11.0, t.fg1, Align2::CENTER_CENTER);
    // 技能样式大图标 + 伤害/治疗数值
    let side = 78.0;
    let ico = Rect::from_center_size(Pos2::new(cover_r.center().x, cover_r.center().y - 14.0), Vec2::splat(side));
    let p = ui.painter().with_clip_rect(clip);
    svgicon::draw_path(&p, ico, &skill_art_path(&s.style), t.accent_ink, 2.0 * 64.0 / 24.0 * 0.55, false);
    let val_lbl = if s.style == "heal" { format!("治疗 {}", s.amount) } else { format!("伤害 {}", s.amount) };
    widgets::draw_bold(ui, clip, Rect::from_center_size(Pos2::new(cover_r.center().x, cover_r.bottom() - 28.0), Vec2::new(160.0, 20.0)), &val_lbl, 13.0, t.accent_ink, Align2::CENTER_CENTER);

    let foot = Rect::from_min_size(Pos2::new(inner.left(), cover_r.bottom()), Vec2::new(inner.width(), 30.0));
    p.rect_filled(foot, 0.0, t.bg_raised);
    widgets::hline(ui, clip, foot.top() + 0.5, foot.left(), foot.right(), t.line1);
    widgets::draw_text(ui, clip, foot.shrink2(Vec2::new(9.0, 0.0)), st_lbl, 12.0, t.fg2, Align2::LEFT_CENTER);
    resp.clicked()
}

pub fn draw_add_card(ui: &mut Ui, t: &Tokens, r: Rect, label: &str, id: &str) -> bool {
    let clip = ui.clip_rect();
    let resp = ui.interact(r, ui.id().with(id), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(r, 2.0, if hovered { t.accent_soft } else { t.bg_app });
    dashed_rect(&p, r.shrink(0.5), if hovered { t.accent } else { t.line2 }, 1.0);
    let c = r.center();
    // 用矢量 plus 图标代替全角＋，避免字体缺字变方框
    svgicon::draw(&p, Rect::from_center_size(Pos2::new(c.x, c.y - 16.0), Vec2::splat(26.0)), "plus", t.accent_ink, 2.0);
    widgets::draw_text(ui, clip, Rect::from_center_size(Pos2::new(c.x, c.y + 22.0), Vec2::new(r.width() - 12.0, 20.0)), label, 13.0, t.accent_ink, Align2::CENTER_CENTER);
    resp.clicked()
}

pub fn dashed_rect(p: &egui::Painter, r: Rect, color: Color32, w: f32) {
    let st = Stroke::new(w, color);
    let (dash, gap) = (4.0, 3.0);
    let mut x = r.left();
    while x < r.right() {
        p.line_segment([Pos2::new(x, r.top()), Pos2::new((x + dash).min(r.right()), r.top())], st);
        p.line_segment([Pos2::new(x, r.bottom()), Pos2::new((x + dash).min(r.bottom()), r.bottom())], st);
        x += dash + gap;
    }
    let mut y = r.top();
    while y < r.bottom() {
        p.line_segment([Pos2::new(r.left(), y), Pos2::new(r.left(), (y + dash).min(r.bottom()))], st);
        p.line_segment([Pos2::new(r.right(), y), Pos2::new(r.right(), (y + dash).min(r.bottom()))], st);
        y += dash + gap;
    }
}

pub fn draw_drawer(ui: &mut Ui, ctx: &egui::Context, st: &mut AppState, t: &Tokens, es: &mut crate::uistate::EchoUi, local: &mut BtLocal, ds: &mut DrawerState, r: Rect) {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(r, 0.0, t.bg_app);
    widgets::vline(ui, clip, r.left(), r.top(), r.bottom(), t.line1);
    let x = r.left() + 14.0;
    let w = r.width() - 28.0;
    let mut y = r.top() + 12.0;

    // 顶部标题行：编辑角色卡 / 编辑技能卡 + 移除 + 收起 + 保存
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w - 200.0, 26.0)), if ds.tab == 0 { if ds.is_new { "新增角色卡" } else { "编辑角色卡" } } else { "编辑技能卡" }, 14.0, t.fg1, Align2::LEFT_CENTER);
    let save_r = Rect::from_min_size(Pos2::new(r.right() - 84.0, y), Vec2::new(70.0, 28.0));
    if widgets::button(ui, "bt-dr-save", save_r, "保存", BtnStyle::Primary, t, true).clicked() {
        let mut lib = battle_model::lib_from_doc(st);
        let changed = ds.apply(&mut lib);
        if changed {
            battle_model::commit_lib(st, local, &lib);
            ds.is_new = false;
            st.toast(ToastLevel::Success, "卡片已保存到工程数据库（随工程保存）");
        } else {
            st.toast(ToastLevel::Info, "卡片内容无变化");
        }
    }
    let close_r = Rect::from_min_size(Pos2::new(r.right() - 156.0, y), Vec2::new(66.0, 28.0));
    if widgets::button(ui, "bt-dr-close", close_r, "收起", BtnStyle::Secondary, t, true).clicked() {
        ds.open = false;
        es.bt_drawer = false;
    }
    y += 38.0;
    widgets::hline(ui, clip, y, x, x + w, t.line1);
    y += 12.0;

    if ds.tab == 0 {
        // 立绘大图 + 名称/HP/阵营
        let img_w = (w * 0.36).max(120.0);
        let pic = Rect::from_min_size(Pos2::new(x, y), Vec2::new(img_w, img_w * 1.2));
        p.rect_filled(pic, 2.0, Color32::WHITE);
        p.rect_stroke(pic.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
        let mut drew = false;
        if let Some(tex) = es.assets.portrait(ctx, &ds.src) {
            let sz = tex.size_vec2();
            let sc = ((pic.width() - 10.0) / sz.x).min((pic.height() - 10.0) / sz.y);
            let dst = Rect::from_center_size(pic.center(), Vec2::new(sz.x * sc, sz.y * sc));
            p.image(tex.id(), dst, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            drew = true;
        }
        if !drew {
            widgets::draw_text(ui, clip, pic, "立绘", 22.0, t.fg2, Align2::CENTER_CENTER);
        }
        let sx = pic.right() + 12.0;
        let sw = (x + w - sx).max(80.0);
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(sx, y), Vec2::new(sw, 16.0)), "角色名称", 12.0, t.fg2, Align2::LEFT_CENTER);
        widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(sx, y + 20.0), Vec2::new(sw, 30.0)), "bt-f-name", &mut ds.name, "输入角色名称");
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(sx, y + 58.0), Vec2::new(sw, 16.0)), "初始 HP", 12.0, t.fg2, Align2::LEFT_CENTER);
        widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(sx, y + 78.0), Vec2::new(sw, 30.0)), "bt-f-hp", &mut ds.hp, "100");
        y = pic.bottom() + 12.0;

        // 阵营切换
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(48.0, 28.0)), "阵营", 12.0, t.fg2, Align2::LEFT_CENTER);
        if widgets::button(ui, "bt-team-ally", Rect::from_min_size(Pos2::new(x + 50.0, y), Vec2::new(86.0, 28.0)), "我方", BtnStyle::Tab(ds.team_ally), t, true).clicked() {
            ds.team_ally = true;
        }
        if widgets::button(ui, "bt-team-enemy", Rect::from_min_size(Pos2::new(x + 142.0, y), Vec2::new(86.0, 28.0)), "敌方", BtnStyle::Tab(!ds.team_ally), t, true).clicked() {
            ds.team_ally = false;
        }
        y += 38.0;
        // 立绘选择网格（12 张可选立绘按钮）
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 18.0)), "选择立绘（点击缩略切换）", 12.0, t.fg2, Align2::LEFT_CENTER);
        y += 22.0;
        for (pi, (pkey, plabel)) in PORTRAIT_CHOICES.iter().enumerate() {
            let bw = (w - 18.0) / 4.0;
            let pr = Rect::from_min_size(Pos2::new(x + (pi % 4) as f32 * (bw + 6.0), y + (pi / 4) as f32 * 30.0), Vec2::new(bw, 26.0));
            let short_lbl = plabel.split('·').nth(1).map(str::trim).unwrap_or(plabel);
            let shown = if pi % 6 < 3 { format!("{} {}", if pi < 6 { "白" } else { "黑" }, short_lbl) } else { format!("{} {}", if pi < 6 { "白" } else { "黑" }, short_lbl) };
            if widgets::button(ui, ("bt-pick-src", pi), pr, &shown, BtnStyle::Tab(ds.src == *pkey), t, true).clicked() {
                ds.src = pkey.to_string();
            }
        }
        y += 98.0;

        // 技能勾选
        let cur_skills: Vec<(i64, String)> = battle_model::lib_from_doc(st).skills.iter().map(|s| (s.id, s.name.clone())).collect();
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w - 120.0, 22.0)), "持有技能（勾选分配）", 12.0, t.fg1, Align2::LEFT_CENTER);
        if widgets::button(ui, "bt-add-skill-for-owner", Rect::from_min_size(Pos2::new(r.right() - 128.0, y - 3.0), Vec2::new(114.0, 26.0)), "+ 新增技能卡", BtnStyle::Secondary, t, true).clicked() {
            let mut lib = battle_model::lib_from_doc(st);
            let owner_id = lib.cast.get(ds.idx).map(|c| c.id).unwrap_or(1);
            battle_model::add_skill_card(&mut lib, Some(owner_id));
            battle_model::commit_lib(st, local, &lib);
        }
        y += 26.0;
        for (si, (sid, sname)) in cur_skills.iter().enumerate() {
            if y + 30.0 > r.bottom() - 54.0 {
                break;
            }
            let has = ds.skill_ids.contains(sid);
            let cr = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 28.0));
            if widgets::checkbox(ui, t, cr, ("bt-skill-chk", si), has, sname).clicked() {
                if has {
                    ds.skill_ids.retain(|k| k != sid);
                } else {
                    ds.skill_ids.push(*sid);
                }
            }
            y += 30.0;
        }
    } else {
        // 技能卡编辑表单
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 18.0)), "技能名称", 12.0, t.fg2, Align2::LEFT_CENTER);
        widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(x, y + 20.0), Vec2::new(w, 30.0)), "bt-sk-name", &mut ds.name, "技能名称");
        y += 60.0;
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 18.0)), "流派样式", 12.0, t.fg2, Align2::LEFT_CENTER);
        for (i, (lbl, st_key)) in [("脉冲", "pulse"), ("斩击", "slash"), ("治疗", "heal")].iter().enumerate() {
            if widgets::button(ui, ("bt-sk-style", i), Rect::from_min_size(Pos2::new(x + i as f32 * 82.0, y + 22.0), Vec2::new(76.0, 28.0)), lbl, BtnStyle::Tab(ds.style == *st_key), t, true).clicked() {
                ds.style = st_key.to_string();
            }
        }
        y += 62.0;
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 18.0)), if ds.style == "heal" { "治疗数值" } else { "伤害数值" }, 12.0, t.fg2, Align2::LEFT_CENTER);
        widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(x, y + 20.0), Vec2::new(140.0, 30.0)), "bt-sk-amt", &mut ds.amount, "25");
        y += 64.0;
        // 分配给角色（写回 cast.skillIds）
        widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 20.0)), "分配给角色", 12.0, t.fg1, Align2::LEFT_CENTER);
        y += 24.0;
        let lib_now = battle_model::lib_from_doc(st);
        if let Some(sk) = lib_now.skills.get(ds.idx) {
            let sk_id = sk.id;
            for (ci, c) in lib_now.cast.iter().enumerate() {
                if y + 28.0 > r.bottom() - 52.0 { break; }
                let has = c.skill_ids.contains(&sk_id);
                if widgets::checkbox(ui, t, Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 26.0)), ("bt-give", ci), has, &c.name).clicked() {
                    let mut lib = battle_model::lib_from_doc(st);
                    if let Some(cc) = lib.cast.get_mut(ci) {
                        if has { cc.skill_ids.retain(|k| *k != sk_id); } else { cc.skill_ids.push(sk_id); }
                        battle_model::commit_lib(st, local, &lib);
                    }
                }
                y += 28.0;
            }
        }
    }
    // 抽屉底部操作：编辑模式下提供 复制卡片 / 删除卡片（带二次确认）
    let br = Rect::from_min_max(Pos2::new(r.left(), r.bottom() - 44.0), r.max);
    widgets::hline(ui, clip, br.top() + 0.5, br.left(), br.right(), t.line1);
    if !ds.is_new {
        if ds.tab == 0 {
            if widgets::button(ui, "bt-dup-card", Rect::from_min_size(Pos2::new(br.left() + 14.0, br.top() + 7.0), Vec2::new(96.0, 30.0)), "复制卡片", BtnStyle::Secondary, t, true).clicked() {
                let mut lib = battle_model::lib_from_doc(st);
                if let Some(ni) = battle_model::duplicate_cast_card(&mut lib, ds.idx) {
                    battle_model::commit_lib(st, local, &lib);
                    if let Some(c) = lib.cast.get(ni).cloned() {
                        *ds = DrawerState::from_cast(ni, &c, false);
                    }
                    st.toast(ToastLevel::Success, "已复制角色卡");
                }
            }
        }
        let del_r = Rect::from_min_size(Pos2::new(br.left() + 120.0, br.top() + 7.0), Vec2::new(if ds.confirm_delete { 110.0 } else { 96.0 }, 30.0));
        let lbl = if ds.confirm_delete { "确认删除？" } else if ds.tab == 0 { "删除角色卡" } else { "删除技能卡" };
        if widgets::button(ui, "bt-del-card", del_r, lbl, BtnStyle::Danger, t, true).clicked() {
            if ds.confirm_delete {
                let mut lib = battle_model::lib_from_doc(st);
                let ok = if ds.tab == 0 { battle_model::remove_cast_card(&mut lib, ds.idx) } else { battle_model::remove_skill_card(&mut lib, ds.idx) };
                if ok {
                    battle_model::commit_lib(st, local, &lib);
                    ds.open = false;
                    es.bt_drawer = false;
                    st.toast(ToastLevel::Success, "已移除卡片");
                } else {
                    st.toast(ToastLevel::Warn, "至少需要保留 1 张卡片，无法移除");
                }
                ds.confirm_delete = false;
            } else {
                ds.confirm_delete = true;
            }
        }
    }
}
