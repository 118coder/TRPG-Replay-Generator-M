//! 「从对话稿新建」智能识别（纯解析函数可单测）+ 首页居中模态浮层。
//! 支持格式：
//! - `名字：台词` / `名字:台词`
//! - `[名字]:台词` / `[名字]：台词` / `【名字】：台词`
//! - `名字(差分)：台词` / `名字（差分）: 台词`
//! - `[12:30] 名字: 台词` / `2026-12-31 12:30:00 名字: 台词`（自动剥离时间戳）
//! - 未标注说话人的普通非空行 → 旁白 `[旁白]:台词`

use crate::widgets::{self, BtnStyle};
use egui::{Align2, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::{alpha, Tokens};

#[derive(Clone, Debug, PartialEq)]
pub struct DialogueLine {
    pub speaker: String,
    pub text: String,
    pub explicit: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DialogueParse {
    pub lines: Vec<DialogueLine>,
    pub speakers: Vec<String>,
    pub paragraphs: usize,
    pub explicit_lines: usize,
    pub narration_lines: usize,
    pub rgl: String,
}

fn strip_time_prefix(s: &str) -> &str {
    let mut t = s.trim_start();
    loop {
        // [HH:MM] 或 [YYYY-MM-DD HH:MM]
        if t.starts_with('[') {
            if let Some(rb) = t.find(']') {
                let inner = &t[1..rb];
                if inner.len() <= 24 && inner.chars().any(|c| c == ':' || c == '-') && inner.chars().all(|c| c.is_ascii_digit() || c == ':' || c == '-' || c == '/' || c.is_whitespace()) {
                    t = t[rb + 1..].trim_start();
                    continue;
                }
            }
        }
        // 日期时间前缀 2026-12-31 12:00:00
        let b = t.as_bytes();
        if b.len() >= 10 && b[0].is_ascii_digit() && b[4] == b'-' && b[7] == b'-' {
            let rest = &t[10..];
            let rest = rest.trim_start();
            if let Some(sp) = rest.find(char::is_whitespace) {
                let maybe_time = &rest[..sp];
                if maybe_time.len() >= 5 && maybe_time.contains(':') {
                    t = rest[sp..].trim_start();
                    continue;
                }
            }
        }
        break;
    }
    t
}

fn clean_speaker_name(raw: &str) -> String {
    let s = raw.trim().trim_matches('*').trim_matches('`').trim_matches('"').trim_matches('\'').trim();
    s.to_string()
}

/// 判断冒号前的片段是否像说话人名称（不是普通句子的前 half 截断）。
fn plausible_speaker(head: &str) -> bool {
    let h = head.trim();
    if h.is_empty() || h.chars().count() > 24 {
        return false;
    }
    // 若包含句末/分句标点（逗号、句号、问号、叹号、顿号、省略号）则视为普通句子
    if h.chars().any(|c| matches!(c, '。' | '，' | '、' | '！' | '？' | '!' | '?' | '；' | ';')) {
        return false;
    }
    // 避免把「http://...」或代码路径当角色
    if h.contains("http") || h.contains('/') || h.contains('\\') || h.contains('=') {
        return false;
    }
    true
}

fn try_parse_line(line: &str) -> DialogueLine {
    let s0 = strip_time_prefix(line);
    // 1) [名字]:台词 / 【名字】:台词 / [名字.差分]:台词
    for (open, close) in [('[', ']'), ('【', '】')] {
        if let Some(rest) = s0.strip_prefix(open) {
            if let Some(pos) = rest.find(close) {
                let inner = rest[..pos].trim();
                let after = rest[pos + close.len_utf8()..].trim_start();
                if let Some(body) = after.strip_prefix(':').or_else(|| after.strip_prefix('：')) {
                    if !inner.is_empty() {
                        let speaker = inner.split('.').next().unwrap_or(inner).trim().to_string();
                        return DialogueLine { speaker: speaker.clone(), text: body.trim().to_string(), explicit: true };
                    }
                }
            }
        }
    }
    // 2) 名字(差分)：台词 或 名字（差分）: 台词
    for (po, pc) in [('(', ')'), ('（', '）')] {
        if let Some(pos) = s0.find(po) {
            let head = &s0[..pos];
            let rest = &s0[pos + po.len_utf8()..];
            if let Some(cp) = rest.find(pc) {
                let after = rest[cp + pc.len_utf8()..].trim_start();
                if plausible_speaker(head) {
                    if let Some(body) = after.strip_prefix(':').or_else(|| after.strip_prefix('：')) {
                        let speaker = clean_speaker_name(head);
                        let diff = rest[..cp].trim();
                        let text = body.trim().to_string();
                        let sp_out = if !diff.is_empty() && !diff.contains(' ') && diff.chars().count() <= 10 {
                            format!("{speaker}.{diff}")
                        } else {
                            speaker.clone()
                        };
                        return DialogueLine { speaker: if sp_out.is_empty() { speaker } else { sp_out }, text, explicit: true };
                    }
                }
            }
        }
    }
    // 3) 名字：台词 / 名字: 台词
    for sep in ['：', ':'] {
        if let Some(pos) = s0.find(sep) {
            let head = s0[..pos].trim();
            if plausible_speaker(head) {
                let body = s0[pos + sep.len_utf8()..].trim();
                let speaker = clean_speaker_name(head);
                // 英文冒号紧跟时间（如 12:30）排除：名字全数字且含数字冒号时不算
                if speaker.chars().all(|c| c.is_ascii_digit()) && sep == ':' {
                    break;
                }
                return DialogueLine { speaker: speaker.clone(), text: body.to_string(), explicit: true };
            }
        }
    }
    DialogueLine { speaker: "旁白".to_string(), text: s0.trim().to_string(), explicit: false }
}

fn is_divider(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| matches!(c, '-' | '—' | '=' | '_' | '*' | '~' | '─' | '━'))
}

/// 智能识别对话稿并生成 RGL 文本（纯函数，供 UI 与单元测试共用）。
pub fn parse_dialogue_script(input: &str) -> DialogueParse {
    let mut out = DialogueParse::default();
    let mut prev_blank = true;
    for raw in input.lines() {
        let s = raw.trim();
        if s.is_empty() {
            prev_blank = true;
            continue;
        }
        // 跳过分隔线（不当作旁白，也不另算段落分隔）
        if is_divider(s) {
            continue;
        }
        // 常见章节标记转成 #s
        if s.starts_with("# ") || s.starts_with("## ") {
            let title = s.trim_start_matches('#').trim();
            if !title.is_empty() {
                out.rgl.push_str(&format!("#s {title}\n"));
            }
            prev_blank = false;
            continue;
        }
        if prev_blank {
            out.paragraphs += 1;
        }
        prev_blank = false;
        let dl = try_parse_line(s);
        if dl.text.is_empty() {
            continue;
        }
        if dl.explicit {
            out.explicit_lines += 1;
        } else {
            out.narration_lines += 1;
        }
        if !out.speakers.contains(&dl.speaker) {
            out.speakers.push(dl.speaker.clone());
        }
        // 去除台词中的换行、避免破坏 RGL 单行结构
        let safe_text = dl.text.replace('\n', " ");
        out.rgl.push_str(&format!("[{}]:{}\n", dl.speaker, safe_text));
        out.lines.push(dl);
    }
    out
}

#[derive(Clone)]
pub struct SmartDraftState {
    pub source: String,
    pub project_name: String,
}

impl Default for SmartDraftState {
    fn default() -> Self {
        Self {
            source: "小白：雪越下越大了，先去旧宅避一避吧。
小黑：等等，门口好像站着一个人影。
老管家(紧张)：少爷，门我没有锁。
门外的风忽然停了，雪落在石阶上。
[小白.default]:你看门把手上……有血迹。".to_string(),
            project_name: String::new(),
        }
    }
}

/// 把生成的 RGL 提交为新工程文档并进入普通模式。
pub fn create_project_from_rgl(st: &mut AppState, name: &str, rgl: &str) {
    st.new_blank_project();
    st.project_name = Some(name.to_string());
    if let Some(doc) = st.doc_raw.as_mut() {
        doc["rgl"] = serde_json::Value::String(rgl.to_string());
        doc["media"] = serde_json::Value::String(default_media_defs().to_string());
        doc["chars"] = serde_json::Value::String(build_default_chars_rgl(rgl));
        if let Some(meta) = doc.get_mut("meta") {
            meta["name"] = serde_json::Value::String(name.to_string());
        } else if let Some(obj) = doc.as_object_mut() {
            obj.insert("meta".to_string(), serde_json::json!({ "name": name, "describe": "由对话稿智能识别创建" }));
        }
    }
    // 走标准接口（内部写 st.rgl + doc.rgl + history + mark_dirty + 防抖编译）
    st.set_script(rgl.to_string(), "对话稿导入", false);
    st.compile_now();
    // 在线模式直接保存到服务端；离线演示模式（Mock 不支持落盘）保持本地会话 + 标脏
    if !st.connection.is_offline_demo() {
        st.save_project();
    }
    st.toast(ToastLevel::Success, &format!("已从对话稿创建工程「{name}」（已进入普通模式）"));
}

fn build_default_chars_rgl(rgl: &str) -> String {
    let mut speakers: Vec<String> = Vec::new();
    for line in rgl.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix('[') {
            if let Some(rb) = rest.find(']') {
                let raw_name = &rest[..rb];
                let name = raw_name.split('.').next().unwrap_or(raw_name).trim();
                if !name.is_empty() && !speakers.iter().any(|s| s == name) {
                    speakers.push(name.to_string());
                }
            }
        }
    }
    let mut out = String::from("Name\tSubtype\tAnimation\tBubble\tVoice\tSpeechRate\tPitchRate\tHeader\tHitPoint\n");
    for (i, name) in speakers.iter().enumerate() {
        let bubble = if name == "旁白" || name == "KP" { "bubble_caption" } else if i % 2 == 0 { "bubble_left" } else { "bubble_right" };
        let rate = if name == "旁白" { 240 } else { 220 };
        out.push_str(&format!("{name}\tdefault\tNA\t{bubble}\tNA\t{rate}\t0\t{name}\tNA\n"));
    }
    out
}

fn default_media_defs() -> &'static str {
    "bubble_left = Bubble(pos=(96,690),size=(820,318),font_size=34,line_limit=18,shape='round',tail='left',fill='#F6F0E2',text_color='#211D18',name_plate='true')\nbubble_right = Bubble(pos=(1004,690),size=(820,318),font_size=34,line_limit=18,shape='round',tail='right',fill='#F6F0E2',text_color='#231F1A',name_plate='true')\nbubble_caption = Bubble(pos=(196,132),size=(1528,232),font_size=31,line_limit=36,shape='caption',tail='none',fill='rgba(8,10,14,0.58)',text_color='#EDE6D6',caption='true')\n"
}

/// 在首页绘制「从对话稿新建」模态浮层。返回 true 表示仍打开。
pub fn draw_smart_modal(ui: &mut Ui, st: &mut AppState, t: &Tokens, full: Rect, clip: Rect) {
    let key_open: &str = "home_smart_open";
    let mut open: bool = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new(key_open))).unwrap_or(true);
    if !open {
        return;
    }
    let mut sd: SmartDraftState = crate::widgets::load_state(ui, "home_smart_draft", SmartDraftState::default);
    if sd.project_name.is_empty() {
        sd.project_name = format!("对话稿新建 {}", (sd.source.chars().count() % 89) + 10);
    }

    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(full, 0.0, alpha(t.scrim, 120.0));
    let box_w = 780.0_f32.min(full.width() - 40.0);
    let box_h = 600.0_f32.min(full.height() - 48.0);
    let box_r = Rect::from_center_size(full.center(), Vec2::new(box_w, box_h));
    p.rect_filled(box_r, 4.0, t.bg_raised);
    p.rect_stroke(box_r.shrink(0.5), egui::Rounding::same(4.0), Stroke::new(1.0, t.line1));

    let scrim_resp = ui.interact(full, ui.id().with("home-smart-scrim"), Sense::click());
    let esc = ui.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Escape, pressed: true, .. })));
    if esc || (scrim_resp.clicked() && ui.input(|i| i.pointer.interact_pos()).map(|q| !box_r.contains(q)).unwrap_or(false)) {
        open = false;
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(key_open), false));
        return;
    }
    let _ = ui.interact(box_r, ui.id().with("home-smart-box"), Sense::click());

    let x0 = box_r.left() + 22.0;
    let x1 = box_r.right() - 22.0;
    let mut y = box_r.top() + 16.0;
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(box_w - 80.0, 28.0)), "从对话稿新建", 18.0, t.fg1, Align2::LEFT_CENTER);
    let close_r = Rect::from_min_size(Pos2::new(x1 - 28.0, y + 2.0), Vec2::splat(24.0));
    if widgets::button_ex(ui, "home-smart-close", close_r, "×", BtnStyle::Icon, t, true, Some(15.0)).clicked() {
        open = false;
    }
    y += 36.0;
    widgets::draw_wrapped(ui, clip, Pos2::new(x0, y), box_w - 44.0, "直接粘贴 QQ/微信群聊记录或纯文本对白稿。支持「名字：台词」「[名字]:台词」「名字(差分)：台词」，无说话人的行自动归为旁白。", 12.0, t.fg2, 18.0);
    y += 42.0;

    // 左侧：粘贴区；右侧：识别预览统计
    let left_w = (box_w - 60.0) * 0.56;
    let src_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(left_w, box_h - 198.0));
    ui.painter().with_clip_rect(clip).rect_filled(src_rect, 2.0, t.bg_sunken);
    widgets::text_area(ui, t, src_rect.shrink(2.0), "home-smart-source", &mut sd.source, 13.0);
    if sd.source.trim().is_empty() {
        widgets::draw_text(ui, clip, src_rect.shrink2(Vec2::new(12.0, 8.0)), "粘贴对白到这里…\n例如：\n小白：门怎么开着？\n[小黑]:先进去看看。\n外面开始下雪了。", 12.0, t.fg_disabled, Align2::LEFT_TOP);
    }

    let px = src_rect.right() + 14.0;
    let pw = x1 - px;
    let parsed = parse_dialogue_script(&sd.source);
    ui.painter().with_clip_rect(clip).rect_filled(Rect::from_min_size(Pos2::new(px, y), Vec2::new(pw, src_rect.height())), 2.0, t.bg_surface);
    let info = [
        format!("识别台词：{} 行", parsed.lines.len()),
        format!("说话人：{} 位", parsed.speakers.len()),
        format!("段落：{} 段", parsed.paragraphs),
        format!("显式角色台词：{} 行", parsed.explicit_lines),
        format!("纯文本旁白：{} 行", parsed.narration_lines),
    ];
    let mut iy = y + 10.0;
    for line in &info {
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(px + 12.0, iy), Vec2::new(pw - 24.0, 22.0)), line, 12.5, t.fg1, Align2::LEFT_CENTER);
        iy += 24.0;
    }
    iy += 6.0;
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(px + 12.0, iy), Vec2::new(pw - 24.0, 20.0)), "说话人列表", 12.0, t.fg2, Align2::LEFT_CENTER);
    iy += 24.0;
    for sp in parsed.speakers.iter().take(12) {
        if iy + 22.0 > y + src_rect.height() - 8.0 {
            break;
        }
        widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(px + 12.0, iy), Vec2::new(pw - 24.0, 20.0)), &format!("· {sp}"), 12.0, t.accent_ink, Align2::LEFT_CENTER);
        iy += 22.0;
    }
    y = src_rect.bottom() + 12.0;

    // 底部：工程名 + 填充示例 + 取消 + 创建工程
    let name_w = (box_w - 380.0).max(180.0);
    widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(60.0, 28.0)), "工程名", 12.5, t.fg2, Align2::LEFT_CENTER);
    widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(x0 + 58.0, y), Vec2::new(name_w, 28.0)), "home-smart-name", &mut sd.project_name, "输入工程名");
    let ex_r = Rect::from_min_size(Pos2::new(x0 + 58.0 + name_w + 8.0, y), Vec2::new(56.0, 28.0));
    if widgets::button_ex(ui, "home-smart-example", ex_r, "填示例", BtnStyle::Ghost, t, true, Some(12.0)).clicked() {
        sd.source = "小白：雪越下越大了。\n小黑：先进旧宅避一避吧。\n门外传来一声很轻的响动。\n老管家(紧张)：少爷，门我没有锁。\n[小白.default]:你看门把手上……有血迹。".to_string();
    }
    y += 40.0;
    let cancel_r = Rect::from_min_size(Pos2::new(x1 - 260.0, y), Vec2::new(120.0, 30.0));
    if widgets::button_ex(ui, "home-smart-cancel", cancel_r, "取消", BtnStyle::Secondary, t, true, Some(12.5)).clicked() {
        open = false;
    }
    let create_r = Rect::from_min_size(Pos2::new(x1 - 130.0, y), Vec2::new(130.0, 30.0));
    let can_create = parsed.lines.iter().any(|l| !l.text.trim().is_empty());
    if widgets::button_ex(ui, "home-smart-create", create_r, "创建工程", BtnStyle::Primary, t, can_create, Some(12.5)).clicked() && can_create {
        let name = sd.project_name.trim().trim_end_matches(".emprojects").to_string();
        let name = if name.is_empty() { "对话稿新建".to_string() } else { name };
        let rgl = if parsed.rgl.trim().is_empty() { "#s 第一幕\n[旁白]:第一行台词。\n".to_string() } else { parsed.rgl.clone() };
        create_project_from_rgl(st, &name, &rgl);
        open = false;
    }

    crate::widgets::save_state(ui, "home_smart_draft", sd);
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(key_open), open));
}
