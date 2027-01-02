//! AVG Block 卡片拖拽排序与角色站位网格写回（1:1 对齐 Web `char-stage.js` 的 PosState 与 `MW.moveLine` 语义）。
//! - 站位标记格式：`# mw-pos:<行号> dist=<far|mid|near|-> pos=<left|cleft|center|cright|right|-> [dx=.. dy=.. scale=..]`；
//! - 内核 `features/timeline/plan.rs` 原生识别 `# mw-pos:` 并应用立绘位移/缩放，与 Web 完全同源；
//! - 卡片拖拽排序为「插入式搬移」，并同步重映射 `overrides.lines` 行号键（与 Web `mutateScript relocate` 一致）。

use crate::widgets;
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;

pub const DIST_KEYS: [&str; 3] = ["far", "mid", "near"];
pub const DIST_LABELS: [&str; 3] = ["远", "中", "近"];
pub const POS_KEYS: [&str; 5] = ["left", "cleft", "center", "cright", "right"];
pub const POS_LABELS: [&str; 5] = ["左", "中左", "中", "中右", "右"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StationMark {
    /// 标记所在的注释行号（1-based）；0 表示尚无标记。
    pub mark_line: usize,
    pub dist: String,
    pub pos: String,
}

/// 解析 RGL 中第 target_line（1-based）行台词对应的 `# mw-pos:` 标记。
pub fn read_station_mark(rgl: &str, target_line: usize) -> StationMark {
    for (idx, raw) in rgl.split('\n').enumerate() {
        let t = raw.trim_start();
        let body = if let Some(b) = t.strip_prefix("# mw-pos:") { b }
            else if let Some(b) = t.strip_prefix("#mw-pos:") { b }
            else { continue };
        let mut it = body.split_whitespace();
        let first = it.next().unwrap_or("");
        let Ok(n) = first.parse::<usize>() else { continue };
        if n != target_line { continue; }
        let mut m = StationMark { mark_line: idx + 1, ..Default::default() };
        for tok in it {
            if let Some(d) = tok.strip_prefix("dist=") {
                if DIST_KEYS.contains(&d) { m.dist = d.to_string(); }
            } else if let Some(p) = tok.strip_prefix("pos=") {
                if POS_KEYS.contains(&p) { m.pos = p.to_string(); }
            }
        }
        return m;
    }
    StationMark::default()
}

/// 生成标记文本（与 Web `markText` 一致：只保留非空 dist/pos，非法或全空时返回空串）。
pub fn format_mark_text(line: usize, dist: &str, pos: &str) -> String {
    if !DIST_KEYS.contains(&dist) && !POS_KEYS.contains(&pos) {
        return String::new();
    }
    format!(
        "# mw-pos:{} dist={} pos={}",
        line,
        if DIST_KEYS.contains(&dist) { dist } else { "-" },
        if POS_KEYS.contains(&pos) { pos } else { "-" }
    )
}

/// 纯函数：切换第 line1（1-based）行的 dist/pos（点击已选中的同一格=取消该格，与 Web setBoth 一致）。
/// 返回修改后的完整 RGL。
pub fn toggle_station_in_rgl(rgl: &str, line1: usize, d_in: &str, p_in: &str) -> String {
    let mut cur = read_station_mark(rgl, line1);
    // 1:1 对齐 Web PosState.setBoth：dist 和 pos 同时非空传入；
    // same = (d_in == cur.dist) && (p_in == cur.pos) → 两者同时清空（再点同一格取消）；否则同时设为点击格的值。
    if d_in.is_empty() && p_in.is_empty() {
        cur.dist.clear(); cur.pos.clear();
    } else {
        let same = (d_in.is_empty() || d_in == cur.dist) && (p_in.is_empty() || p_in == cur.pos);
        if !d_in.is_empty() { cur.dist = if same { String::new() } else { d_in.to_string() }; }
        if !p_in.is_empty() { cur.pos = if same { String::new() } else { p_in.to_string() }; }
    }
    let new_text = format_mark_text(line1, &cur.dist, &cur.pos);
    let mut lines: Vec<String> = rgl.split('\n').map(str::to_string).collect();
    if cur.mark_line > 0 {
        if new_text.is_empty() {
            lines.remove(cur.mark_line - 1);
        } else {
            lines[cur.mark_line - 1] = new_text;
        }
    } else if !new_text.is_empty() {
        lines.push(new_text);
    }
    lines.join("\n")
}

/// 清除第 line1 行的站位标记（恢复媒体基准）。
pub fn clear_station_in_rgl(rgl: &str, line1: usize) -> String {
    let cur = read_station_mark(rgl, line1);
    if cur.mark_line == 0 { return rgl.to_string(); }
    let mut lines: Vec<String> = rgl.split('\n').map(str::to_string).collect();
    if cur.mark_line <= lines.len() { lines.remove(cur.mark_line - 1); }
    lines.join("\n")
}

/// 插入式搬移：把 1-based 行 `from_line` 移动到 `to_insert_idx`（0-based 插入下标，基于搬移前长度）。
/// 返回 (新 RGL, 被搬行的新 1-based 行号, 旧->新行号映射闭包输入用的映射表)。
pub fn move_line_insert_in_rgl(rgl: &str, from_line: usize, to_insert_idx: usize) -> Option<(String, usize)> {
    let mut lines: Vec<String> = rgl.split('\n').map(str::to_string).collect();
    if from_line == 0 || from_line > lines.len() { return None; }
    let removed = lines.remove(from_line - 1);
    let dest = to_insert_idx.min(lines.len());
    lines.insert(dest, removed);
    let new_line1 = dest + 1;
    Some((lines.join("\n"), new_line1))
}

/// 计算插入式搬移的旧行号 -> 新行号映射（供 overrides 行号键同步）。
pub fn moved_line_mapping(n_lines: usize, from_line: usize, to_insert_idx: usize) -> Vec<usize> {
    // old_to_new[old_idx0] = new_line1
    let mut out = vec![0usize; n_lines];
    if from_line == 0 || from_line > n_lines { return out; }
    let src = from_line - 1;
    let dest = to_insert_idx.min(n_lines - 1);
    for old in 0..n_lines {
        let new_i = if old == src { dest }
            else if old < src && old >= dest { old + 1 }
            else if old > src && old <= dest { old - 1 }
            else { old };
        out[old] = new_i + 1;
    }
    out
}

/// 对 AppState 执行一次可撤销的插入式搬移（同步 overrides 行号键并立即重新编译）。
pub fn move_card_to(st: &mut AppState, from_line: usize, to_insert_idx: usize) -> Option<usize> {
    let n = st.rgl.split('\n').count();
    let mapping = moved_line_mapping(n, from_line, to_insert_idx);
    let (new_rgl, new_line1) = move_line_insert_in_rgl(&st.rgl, from_line, to_insert_idx)?;
    if new_line1 == from_line { return None; }

    // 记录撤销快照（含 overrides）：复用 AppState 的 History 快照字段手动记录以保证 overrides 同步
    st.patch_overrides_and_recompile("拖动卡片排序", |_| {});
    // patch_overrides_and_recompile 已压入撤销快照，接着把 RGL 与 overrides 一起更新并重新编译
    st.rgl = new_rgl.clone();
    if let Some(doc) = st.doc_raw.as_mut() {
        doc["rgl"] = serde_json::json!(new_rgl);
        if let Some(lines_ov) = doc.get("overrides").and_then(|o| o.get("lines")).and_then(|l| l.as_object()).cloned() {
            let mut new_lines = serde_json::Map::new();
            for (k, v) in lines_ov {
                if let Ok(old_n) = k.parse::<usize>() {
                    if old_n >= 1 && old_n <= mapping.len() {
                        new_lines.insert(mapping[old_n - 1].to_string(), v);
                    } else {
                        new_lines.insert(k, v);
                    }
                }
            }
            doc["overrides"]["lines"] = serde_json::Value::Object(new_lines);
        }
    }
    st.mark_dirty();
    st.compile_now();
    st.select_line(new_line1 - 1);
    st.toast(ToastLevel::Info, &format!("已将第 {} 行移动到第 {} 行（可 Ctrl+Z 撤销）", from_line, new_line1));
    Some(new_line1)
}

#[derive(Clone, Debug, Default)]
pub struct CardDragState {
    pub from_line: usize,
    pub active: bool,
    pub insert_idx: usize,
    pub start_pos: Pos2,
}

fn drag_state_id() -> egui::Id { egui::Id::new("mw-avg-card-drag") }
pub fn load_drag(ctx: &egui::Context) -> CardDragState {
    ctx.data(|d| d.get_temp(drag_state_id())).unwrap_or_default()
}
pub fn save_drag(ctx: &egui::Context, s: CardDragState) {
    ctx.data_mut(|d| d.insert_temp(drag_state_id(), s));
}

/// 把当前鼠标位置映射为卡片插入下标（0..=n_cards），并绘制插入指示蓝线。
/// `card_rects` 为当前可见卡片（按顺序）的 `(line, rect)` 列表。
pub fn update_drag_and_indicator(
    ui: &Ui, list_clip: Rect, cards: &[(usize, Rect)], st: &mut AppState, es: &mut crate::uistate::EchoUi,
) {
    let ctx = ui.ctx().clone();
    let mut d = load_drag(&ctx);
    if !d.active { return; }

    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        save_drag(&ctx, CardDragState::default());
        return;
    }

    // 计算插入位置（仅对可见卡片，fallback 到 st.rgl 行号）
    let total_lines = st.rgl.split(char::from(10)).count();
    let mut target_line1 = total_lines + 1;
    if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
        let mut found = false;
        for (line, r) in cards {
            if pos.y < r.center().y {
                target_line1 = *line;
                found = true;
                break;
            }
        }
        if !found {
            if let Some((last_line, _)) = cards.last() {
                target_line1 = *last_line + 1;
            }
        }
    }
    // remove 后的 0-based 插入下标：若目标行在被搬行之后，搬走后它的原索引减 1
    let target_insert0 = if target_line1 > d.from_line {
        (target_line1 - 1).min(total_lines.saturating_sub(1))
    } else {
        target_line1.saturating_sub(1)
    };
    d.insert_idx = target_insert0;
    save_drag(&ctx, d.clone());

    // 绘制插入指示蓝线
    let p = ui.painter().with_clip_rect(list_clip);
    let line_y = if let Some((_, r)) = cards.iter().find(|(l, _)| *l == target_line1) {
        r.top() - 2.0
    } else if let Some((_, r)) = cards.last() {
        r.bottom() + 2.0
    } else {
        list_clip.top() + 4.0
    };
    p.line_segment([Pos2::new(list_clip.left() + 4.0, line_y), Pos2::new(list_clip.right() - 4.0, line_y)], Stroke::new(2.0, t_accent_fallback(ui)));
    p.circle_filled(Pos2::new(list_clip.left() + 4.0, line_y), 3.5, t_accent_fallback(ui));

    if ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary)) {
        if d.from_line != target_line1 && target_insert0 != d.from_line.saturating_sub(1) {
            if let Some(new_line) = move_card_to(st, d.from_line, target_insert0) {
                es.avg_blk = cards.iter().position(|(l, _)| *l == d.from_line).or(es.avg_blk);
                let _ = new_line;
            }
        }
        save_drag(&ctx, CardDragState::default());
    }
}

fn t_accent_fallback(ui: &Ui) -> Color32 {
    ui.visuals().selection.stroke.color
}

/// 绘制「角色站位」面板（与 Web `posSectionHTML` 的 3×5 远近/左右矩阵对齐，返回消耗的高度）。
pub fn draw_station_panel(ui: &mut Ui, t: &Tokens, st: &mut AppState, x: f32, y: f32, w: f32, line1: usize) -> f32 {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    let cur = read_station_mark(&st.rgl, line1);
    let summary = if cur.dist.is_empty() && cur.pos.is_empty() {
        "媒体基准".to_string()
    } else {
        let dn = DIST_KEYS.iter().position(|k| *k == cur.dist).map(|i| DIST_LABELS[i]).unwrap_or("");
        let pn = POS_KEYS.iter().position(|k| *k == cur.pos).map(|i| POS_LABELS[i]).unwrap_or("");
        format!("{}{}", dn, if pn.is_empty() { String::new() } else { format!(" · {}", pn) })
    };

    p.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 22.0)), 2.0, t.bg_sunken);
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x + 8.0, y), Vec2::new(100.0, 22.0)), "角色站位", 11.5, t.fg1, Align2::LEFT_CENTER);
    widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(x + 90.0, y), Pos2::new(x + w - 86.0, y + 22.0)), &summary, 11.0, t.fg3, Align2::RIGHT_CENTER);

    // 恢复基准按钮
    let reset_r = Rect::from_min_size(Pos2::new(x + w - 80.0, y + 2.0), Vec2::new(74.0, 18.0));
    if widgets::button(ui, format!("avg-pos-reset-{line1}"), reset_r, "恢复基准", crate::widgets::BtnStyle::Ghost, t, !cur.dist.is_empty() || !cur.pos.is_empty()).clicked() {
        let next = clear_station_in_rgl(&st.rgl, line1);
        st.set_script(next, "恢复第行站位基准", true);
        st.compile_now();
    }

    let cell_w = ((w - 36.0 - 4.0 * 4.0) / 5.0).max(28.0);
    let cell_h = 22.0;
    for (ri, (dk, dn)) in DIST_KEYS.iter().zip(DIST_LABELS.iter()).enumerate() {
        let ry = y + 28.0 + ri as f32 * (cell_h + 4.0);
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x + 2.0, ry), Vec2::new(24.0, cell_h)), dn, 11.0, t.fg3, Align2::CENTER_CENTER);
        for (ci, (pk, pn)) in POS_KEYS.iter().zip(POS_LABELS.iter()).enumerate() {
            let cx = x + 32.0 + ci as f32 * (cell_w + 4.0);
            let cr = Rect::from_min_size(Pos2::new(cx, ry), Vec2::new(cell_w, cell_h));
            let on = cur.dist == *dk && cur.pos == *pk;
            let id = ("avg-pos-cell", line1, ri, ci);
            let resp = ui.interact(cr, ui.id().with(id), Sense::click());
            let bg = if on { t.accent } else if resp.hovered() { t.accent_soft } else { t.bg_app };
            p.rect_filled(cr, 3.0, bg);
            p.rect_stroke(cr.shrink(0.5), 3.0, Stroke::new(1.0, if on { t.accent } else { t.line1 }));
            widgets::draw_text(ui, clip, cr, pn, 10.5, if on { t.fg_on_accent } else { t.fg1 }, Align2::CENTER_CENTER);
            let resp = resp.on_hover_text(format!("{} · {}（站位注释 mw-pos 行 {}）", dn, pn, line1));
            if resp.clicked() {
                let next = toggle_station_in_rgl(&st.rgl, line1, dk, pk);
                st.set_script(next, "设置角色站位", true);
                st.compile_now();
            }
        }
    }
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x + 4.0, y + 28.0 + 3.0 * 26.0), Vec2::new(w - 8.0, 18.0)),
        "再次点击已选格取消；导出以 # mw-pos 注释保留", 10.0, t.fg3, Align2::LEFT_CENTER);
    28.0 + 3.0 * 26.0 + 22.0
}
