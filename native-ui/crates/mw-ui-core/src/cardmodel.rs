//! 共享卡片模型（与 `frontend/js/shared/script-card.js` + `frontend/js/editor.js` 的卡片行同口径）。
//! 专业模式剧本坞与 AVG 卡片区共用，避免各画一套导致文案、时长、类型徽标不一致。

use crate::backend::SegmentSummary;
use crate::showzh;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKind {
    Dialog,
    Narration,
    Scene,
    Perf,
    Logic,
    Note,
    Extend,
    Raw,
}

impl CardKind {
    pub fn label(self) -> &'static str {
        match self {
            CardKind::Dialog => "对白",
            CardKind::Narration => "旁白",
            CardKind::Scene => "场景",
            CardKind::Perf => "演出",
            CardKind::Logic => "逻辑",
            CardKind::Note => "备注",
            CardKind::Extend => "扩展",
            CardKind::Raw => "原文",
        }
    }

    /// (徽标底色 RGB, 徽标文字色 RGB) —— 来自 echo skin 实测值。
    pub fn colors(self) -> (u32, u32) {
        match self {
            CardKind::Dialog => (0x729acc, 0x111a26),
            CardKind::Narration => (0xa690e0, 0x1b1428),
            CardKind::Scene => (0xe60074, 0xffffff),
            CardKind::Perf => (0xeda63b, 0x241705),
            CardKind::Logic => (0x6fb3a0, 0x0d241d),
            CardKind::Note => (0xbfbfbf, 0x1f1f1f),
            CardKind::Extend => (0xeda63b, 0x241705),
            CardKind::Raw => (0xbfc6cd, 0x222222),
        }
    }

    pub fn css(self) -> &'static str {
        match self {
            CardKind::Dialog => "dialog",
            CardKind::Narration => "narration",
            CardKind::Scene => "scene",
            CardKind::Perf => "perf",
            CardKind::Logic => "logic",
            CardKind::Note => "note",
            CardKind::Extend => "extend",
            CardKind::Raw => "raw",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Speaker {
    pub name: String,
    pub subtype: String,
    pub alpha: Option<u32>,
}

#[derive(Clone, Debug)]
pub enum Parsed {
    Blank,
    Comment { chapter: bool, text: String, title: String },
    Dialog { speakers: Vec<Speaker>, method: String, effect: String, text: String, sounds: Vec<String> },
    Place { what: String, method: String, target: String },
    Dice(String),
    Hitpoint(String),
    Fx { action: String, target: String, body: String },
    Command { cmd: String, target: String, body: String },
    Raw(String),
}

#[derive(Clone, Debug)]
pub struct CardModel {
    pub line: usize,
    pub raw: String,
    pub parsed: Parsed,
    pub kind: CardKind,
    pub kind_label: &'static str,
    pub is_dialog: bool,
    pub title: String,
    pub sub: String,
    pub speaker: String,
    pub subtype: String,
    pub text: String,
    pub arg: String,
    pub icon: String,
    pub start: Option<u32>,
    pub frames: u32,
    pub time_text: String,
    pub sounds: Vec<String>,
    pub tags: Vec<String>,
}

pub fn fmt_time(frames: f64, fps: f64) -> String {
    let f = fps.max(1.0);
    let frames = if frames.is_finite() { frames.max(0.0) } else { 0.0 };
    let total = frames / f;
    let m = (total / 60.0).floor() as i64;
    let s = total - (m as f64) * 60.0;
    format!("{:02}:{:05.2}", m, s)
}

/// 去掉 `{音效}`、`<...>`、`[...]` 富文本标签后的纯文本（保留可读文本）。
pub fn plain_text(s: &str) -> String {
    let mut out = String::new();
    let mut depth_b = 0i32;
    let mut depth_c = 0i32;
    let mut depth_k = 0i32;
    for c in s.chars() {
        match c {
            '[' => depth_b += 1,
            ']' => { if depth_b > 0 { depth_b -= 1; } else { out.push(c); } }
            '{' => depth_k += 1,
            '}' => { if depth_k > 0 { depth_k -= 1; } else { out.push(c); } }
            '<' => depth_c += 1,
            '>' => { if depth_c > 0 { depth_c -= 1; } else { out.push(c); } }
            _ => {
                if depth_b == 0 && depth_k == 0 && depth_c == 0 {
                    out.push(c);
                }
            }
        }
    }
    out.replace('^', " ").trim().to_string()
}

pub fn parse_line(raw: &str) -> Parsed {
    let t = raw.trim();
    if t.is_empty() {
        return Parsed::Blank;
    }
    if t.starts_with('#') {
        let is_ch = t.starts_with("#s") && (t.len() == 2 || t.as_bytes()[2].is_ascii_whitespace());
        if is_ch {
            let title = t.trim_start_matches('#').trim_start_matches('s').trim().to_string();
            return Parsed::Comment { chapter: true, title: title.clone(), text: title };
        }
        return Parsed::Comment { chapter: false, title: String::new(), text: t[1..].trim().to_string() };
    }
    if t.starts_with('[') {
        if let Some(end) = t.find(']') {
            let names_part = &t[1..end];
            let mut rest = &t[end + 1..];
            let mut method = String::new();
            if rest.starts_with('<') {
                if let Some(gt) = rest.find('>') {
                    method = rest[1..gt].to_string();
                    rest = &rest[gt + 1..];
                }
            }
            if let Some(after_colon) = rest.strip_prefix(':') {
                let mut speakers = Vec::new();
                for part in names_part.split(',') {
                    let mut p = part.trim().to_string();
                    if p.is_empty() {
                        continue;
                    }
                    let mut alpha = None;
                    if let Some(open) = p.find('(') {
                        if p.ends_with(')') {
                            let num = &p[open + 1..p.len() - 1];
                            alpha = num.parse::<u32>().ok();
                            p = p[..open].trim().to_string();
                        }
                    }
                    let (name, subtype) = match p.rsplit_once('.') {
                        Some((n, s)) if !n.is_empty() && !s.is_empty() => (n.trim().to_string(), s.trim().to_string()),
                        _ => (p, "default".to_string()),
                    };
                    speakers.push(Speaker { name, subtype, alpha });
                }
                let mut sounds = Vec::new();
                let mut body = String::new();
                let mut chars = after_colon.chars().peekable();
                while let Some(c) = chars.next() {
                    if c == '{' {
                        let mut inner = String::new();
                        for n in chars.by_ref() {
                            if n == '}' {
                                break;
                            }
                            inner.push(n);
                        }
                        sounds.push(inner);
                    } else {
                        body.push(c);
                    }
                }
                let mut effect = String::new();
                let body_trim = body.trim_end();
                if body_trim.ends_with('>') {
                    if let Some(lt) = body_trim.rfind('<') {
                        let inner = &body_trim[lt + 1..body_trim.len() - 1];
                        if !inner.is_empty() && !inner.contains('>') {
                            effect = inner.to_string();
                            body = body_trim[..lt].to_string();
                        }
                    }
                }
                return Parsed::Dialog { speakers, method, effect, text: body, sounds };
            }
        }
    }
    if let Some(rest) = t.strip_prefix('<') {
        if let Some(gt) = rest.find('>') {
            let tag_head = &rest[..gt];
            let after = &rest[gt + 1..];
            let (tag, method_after) = if tag_head == "background" || tag_head == "animation" || tag_head == "bubble" {
                if after.starts_with('<') {
                    if let Some(mg) = after.find('>') {
                        (tag_head, &after[1..mg])
                    } else {
                        (tag_head, "")
                    }
                } else {
                    (tag_head, "")
                }
            } else {
                (tag_head, "")
            };
            if matches!(tag_head, "background" | "animation" | "bubble") {
                let col_pos = if method_after.is_empty() { after.strip_prefix(':').map(|_| 1) } else { after.find(">:").map(|i| i + 2) };
                if let Some(cp) = col_pos {
                    let target = after[cp..].trim().to_string();
                    return Parsed::Place { what: tag.to_string(), method: method_after.to_string(), target };
                }
            }
            if tag_head == "dice" || tag_head == "hitpoint" {
                if let Some(b) = after.strip_prefix(':') {
                    return if tag_head == "dice" { Parsed::Dice(b.to_string()) } else { Parsed::Hitpoint(b.to_string()) };
                }
            }
            if let Some(fx_part) = tag_head.strip_prefix("fx:") {
                if after.starts_with(':') {
                    let (act, target) = match fx_part.split_once('=') {
                        Some((a, b)) => (a.to_string(), b.to_string()),
                        None => (fx_part.to_string(), String::new()),
                    };
                    return Parsed::Fx { action: act, target, body: after[1..].to_string() };
                }
            }
            let (cmd, target) = match tag_head.split_once(':') {
                Some((c, tg)) => (c.to_string(), tg.to_string()),
                None => (tag_head.to_string(), String::new()),
            };
            let is_cmd = !cmd.is_empty() && cmd.chars().all(|c| c.is_ascii_alphabetic());
            if is_cmd && after.starts_with(':') {
                return Parsed::Command { cmd, target, body: after[1..].to_string() };
            }
        }
    }
    Parsed::Raw(t.to_string())
}

fn is_narration_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    name == "旁白" || lower == "narrator" || lower == "kp"
}

pub fn kind_of(parsed: &Parsed, raw: &str, seg_kind: Option<&str>) -> CardKind {
    match parsed {
        Parsed::Dialog { speakers, .. } => {
            let first = speakers.first().map(|s| s.name.as_str()).unwrap_or("旁白");
            if is_narration_name(first) { CardKind::Narration } else { CardKind::Dialog }
        }
        Parsed::Place { what, .. } if what == "background" || what == "bubble" => CardKind::Scene,
        Parsed::Command { cmd, .. } => match cmd.as_str() {
            "compose" => CardKind::Perf,
            c if c.eq_ignore_ascii_case("bgm") => CardKind::Perf,
            "animation" | "perf" | "at" => CardKind::Perf,
            "set" | "table" | "move" | "clear" | "wait" => CardKind::Logic,
            c if matches!(c, "particle" | "transition" | "curtain" | "video") => CardKind::Perf,
            _ => CardKind::Extend,
        },
        Parsed::Fx { action, .. } if !action.is_empty() => CardKind::Perf,
        Parsed::Dice(_) | Parsed::Hitpoint(_) => CardKind::Logic,
        Parsed::Comment { .. } => CardKind::Note,
        Parsed::Blank => CardKind::Note,
        Parsed::Raw(_) => {
            let t = raw.trim();
            if seg_kind == Some("comment") { CardKind::Note }
            else if t.starts_with("<fx:") { CardKind::Perf }
            else if t.starts_with("<") { CardKind::Extend }
            else if !t.is_empty() { CardKind::Raw }
            else { CardKind::Note }
        }
        _ => CardKind::Extend,
    }
}

use crate::backend::StmtInfo;

/// 构建卡片模型（`pro` 剧本坞 / `avg` 卡片通用）。
/// `stmt` = `st.stmt_of_line(line)`，`seg` = `st.segment_of_line(line)`；`label` = seg.label（扩展类兜底标题）。
pub fn build_card(line: usize, raw: &str, stmt: Option<&StmtInfo>, seg: Option<&SegmentSummary>) -> CardModel {
    let parsed = parse_line(raw);
    let seg_kind = seg.map(|s| s.kind.as_str());
    let kind = kind_of(&parsed, raw, seg_kind);
    let is_dialog_flag = matches!(parsed, Parsed::Dialog { .. });
    let kind_label = kind.label();
    let fps = 30.0f64;
    let (start_opt, frames) = if let Some(st) = stmt {
        (Some(st.start), st.frames)
    } else if let Some(s) = seg {
        (Some(s.start_frame), s.frames)
    } else {
        (None, 0)
    };
    let mut title = kind_label.to_string();
    let mut sub = String::new();
    let mut speaker = String::new();
    let mut subtype = String::new();
    let mut text = String::new();
    let mut arg = String::new();
    let mut icon = "settings".to_string();
    let mut tags = Vec::new();
    let mut sounds: Vec<String> = Vec::new();
    let mut time_text = String::new();

    match &parsed {
        Parsed::Dialog { speakers, method, effect, text: t, sounds: snd } => {
            let mut names = Vec::new();
            for sp in speakers {
                if !sp.name.trim().is_empty() {
                    names.push(sp.name.trim().to_string());
                }
            }
            if names.is_empty() {
                names.push("旁白".to_string());
            }
            speaker = names[0].clone();
            if let Some(first) = speakers.first() {
                subtype = first.subtype.clone();
            }
            title = names.join("，");
            text = t.clone();
            sounds = snd.iter().map(|x| {
                // `{音效_门;10}` 前段是名字，后端可能带 `;延迟`；去掉括号参数
                let nm = x.split(';').next().unwrap_or(x).split('|').next().unwrap_or(x).trim().to_string();
                nm
            }).filter(|x| !x.is_empty() && x.chars().all(|c| !c.is_ascii_digit())).collect();
            if !method.is_empty() {
                tags.push(showzh::method(method));
            }
            if !effect.is_empty() {
                tags.push(showzh::method(effect));
            }
            if let Some(st) = start_opt {
                time_text = format!("{} · {:.1}s", fmt_time(st as f64, fps), frames as f64 / fps);
            }
        }
        Parsed::Comment { text: ct, .. } => {
            title = "备注".into();
            text = ct.clone();
            arg = if ct.starts_with("mw-fragment") { showzh::show_line(raw) } else { ct.clone() };
            icon = "note".into();

            if let (Some(st), true) = (start_opt, frames > 0) {
                time_text = format!("{} · {:.1}s", fmt_time(st as f64, fps), frames as f64 / fps);
            }
        }
        Parsed::Blank => {
            title = "空行".into();
        }
        _ => {
            let ci = if showzh::enabled() { command_info(&parsed, raw) } else { command_info_en(&parsed, raw) };
            title = ci.0;
            arg = ci.1;
            icon = ci.2;
            if kind == CardKind::Extend {
                if let Some(s) = seg {
                    if !s.label.is_empty() {
                        title = s.label.clone();
                    }
                }
            }
            if let Some(st) = start_opt {
                time_text = if frames > 0 {
                    format!("{} · {:.1}s", fmt_time(st as f64, fps), frames as f64 / fps)
                } else {
                    fmt_time(st as f64, fps)
                };
            }
        }
    }

    if subtype == "default" {
        // 保留 subtype 给头像/立绘选择，但卡片 sub 只在非 default 时显示
    }
    CardModel {
        line, raw: raw.to_string(), parsed, kind, kind_label, is_dialog: is_dialog_flag,
        title, sub, speaker, subtype, text, arg, icon, start: start_opt, frames, time_text, sounds, tags,
    }
}

fn command_info_en(p: &Parsed, raw: &str) -> (String, String, String) {
    match p {
        Parsed::Place { what, target, .. } => {
            let t = if what == "background" { "背景" } else if what == "animation" { "立绘" } else { "气泡" };
            (t.into(), target.clone(), "image".into())
        }
        Parsed::Command { cmd, body, .. } => (cmd.clone(), body.clone(), "settings".into()),
        Parsed::Fx { action, body, .. } => (showzh::find_def(action).map(|d| d["name"].as_str().unwrap_or("fx").to_string()).unwrap_or_else(|| action.clone()), body.clone(), "wand".into()),
        Parsed::Dice(b) => ("dice".into(), b.replace(['(', ')'], " ").trim().to_string(), "dice".into()),
        Parsed::Hitpoint(b) => ("hitpoint".into(), b.clone(), "heart".into()),
        Parsed::Comment { text: t, .. } => ("备注".into(), t.clone(), "note".into()),
        _ => ("原文".into(), raw.trim().to_string(), "warning".into()),
    }
}

fn command_info(p: &Parsed, raw: &str) -> (String, String, String) {
    match p {
        Parsed::Place { what, target, .. } => {
            if what == "background" {
                ("切换背景".into(), target.clone(), "image".into())
            } else if what == "animation" {
                ("放置立绘".into(), target.clone(), "user".into())
            } else {
                ("放置气泡".into(), target.clone(), "bubble".into())
            }
        }
        Parsed::Command { cmd, target, body } => {
            if cmd == "compose" {
                let nm = extract_compose_name(body);
                return ("演出模板".into(), nm, "settings".into());
            }
            if cmd.eq_ignore_ascii_case("bgm") {
                let txt = if body.trim() == "stop" { "停止播放" } else { body.as_str() };
                return ("背景音乐".into(), txt.to_string(), "music".into());
            }
            let title = match cmd.as_str() {
                "set" => "设置".into(),
                "move" => "移动".into(),
                "table" => "表格".into(),
                "clear" => "清除".into(),
                "wait" => "等待".into(),
                other => showzh::show_line(&format!("<{}>:x", other)).split('>').next().unwrap_or("").trim_start_matches('<').to_string(),
            };
            let title = if title.is_empty() { cmd.clone() } else { title };
            let icon = match cmd.as_str() {
                "set" => "settings", "move" => "arrow-up", "table" => "note", "wait" => "clock", "clear" => "eraser",
                "video" => "film", _ => "settings",
            }.to_string();
            let arg = if !target.is_empty() { format!("{} = {}", target, body) } else { body.clone() };
            (title, arg, icon)
        }
        Parsed::Fx { action, .. } => {
            let def_name = showzh::find_def(action).map(|d| d["zh"].as_str().unwrap_or("特效").to_string()).unwrap_or_else(|| "特效".into());
            let icon = showzh::find_def(action).map(|d| {
                let g = d["group"].as_str().unwrap_or("");
                match g {
                    "camera" => "camera", "text" => "text", _ => "wand",
                }.to_string()
            }).unwrap_or_else(|| "wand".into());
            (def_name, showzh::show_line(raw.trim()), icon)
        }
        Parsed::Dice(b) => ("骰子检定".into(), b.replace(['(', ')'], " ").trim().to_string(), "dice".into()),
        Parsed::Hitpoint(b) => ("血量变化".into(), b.clone(), "heart".into()),
        Parsed::Raw(r) => ("原文".into(), r.clone(), "warning".into()),
        _ => ("".into(), "".into(), "settings".into()),
    }
}

fn extract_compose_name(body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(n) = v.get("name").and_then(|x| x.as_str()) {
            return n.to_string();
        }
    }
    String::new()
}

/// 专业模式剧本坞：该行是否应显示在卡片列表中（对应 editor.js render 的过滤规则）。
pub fn visible_in_pro_dock(raw: &str, search: &str, only_issues: bool, has_diag: bool) -> bool {
    if only_issues && !has_diag {
        return false;
    }
    if !search.trim().is_empty() {
        let q = search.trim().to_lowercase();
        let hay = format!("{} {} {}", raw, showzh::show_line(raw), plain_text(raw)).to_lowercase();
        return hay.contains(&q);
    }
    if raw.trim().is_empty() {
        return false;
    }
    true
}

/// 子显示名（非 default 差分名）。
pub fn display_sub(c: &CardModel) -> &str {
    if c.subtype != "default" && !c.subtype.is_empty() { &c.subtype } else { "" }
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{StmtInfo, sample_precompiled};

    #[test]
    fn matches_web_script_card_samples() {
        // 对照真实前端抓取的 15 行卡片输出（见 docs/03-验证记录）
        let doc = crate::sample::sample_doc();
        let comp = sample_precompiled(&doc).unwrap();
        let cases = [
            (2, "<特效:标题>:时间=(0,100),文字=第一幕 · 雪夜来访", "演出", "标题"),
            (3, "bg_street", "场景", "切换背景"),
            (4, "音乐_雪夜", "演出", "背景音乐"),
            (5, "<特效:下雪>:强度=(0.35,0.35)", "演出", "下雪"),
            (21, "<特效:显示道具>:名称=手电筒,位置=(1268,612)", "演出", "显示道具"),
            (22, "<特效:暗角>:强度=(0.45,0.45)", "演出", "暗角"),
            (29, "<特效:推近>:时间=(0,45),倍率=(1.18,1.18)", "演出", "推近"),
            (35, "停止播放", "演出", "背景音乐"),
            (47, "灵感,100,60,52", "逻辑", "骰子检定"),
        ];
        for (line, want_arg, want_kind, want_title) in cases {
            let raw = doc["rgl"].as_str().unwrap().lines().nth(line - 1).unwrap();
            let st = comp.timeline.stmts.iter().find(|s| s.line == line);
            let seg = comp.segments.iter().find(|s| s.line == line);
            let cm = build_card(line, raw, st, seg);
            assert_eq!(cm.arg, want_arg, "line {} arg", line);
            assert_eq!(cm.kind_label, want_kind, "line {} kind", line);
            assert_eq!(cm.title, want_title, "line {} title", line);
        }
        let cm6 = build_card(6, "[KP]:雪落在旧宅的屋檐上，像有人在外头轻轻叩门。{音效_门;10}", comp.timeline.stmts.get(5), None);
        assert_eq!(cm6.kind, CardKind::Narration);
        assert_eq!(cm6.time_text, "00:03.33 · 5.9s");
        assert_eq!(cm6.text, "雪落在旧宅的屋檐上，像有人在外头轻轻叩门。");
        let cm5 = build_card(5, "<fx:weather.snow>:amount=(0.35,0.35)", comp.timeline.stmts.get(4), None);
        assert_eq!(cm5.time_text, "00:03.33 · 0.0s");
        let cm2 = build_card(2, "<fx:text.title>:time=(0,100),text=第一幕", comp.timeline.stmts.get(1), None);
        assert_eq!(cm2.time_text, "00:00.00 · 3.3s");
        let _ = StmtInfo::default();
    }

    #[test]
    fn showzh_preserves_unknown_or_non_timed() {
        assert_eq!(showzh::show_line("<fx:weather.clear>:"), "<特效:清除天气>:");
    }
}
