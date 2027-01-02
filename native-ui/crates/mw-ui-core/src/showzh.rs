//! 中文指令显示引擎（与前端 `ShowSyntax` + `CommandZh.show` 同源口径）。
//! 数据来自 `show_catalog.json`（由真实前端 `MW.ShowSyntax.effects()` 与 `MW.CommandLanguages.LEX` 导出）。
//! 输入工程里的内部英文指令（如 `<fx:weather.snow>:amount=(0.35,0.35)`），输出 Web 卡片显示的中文指令文本。

use serde_json::Value;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

struct Catalog {
    raw: Value,
    effects: Vec<Value>,
    lex: Value,
}

fn cat() -> &'static Catalog {
    static C: OnceLock<Catalog> = OnceLock::new();
    C.get_or_init(|| {
        let raw: Value = serde_json::from_str(include_str!("show_catalog.json")).unwrap_or(Value::Null);
        let effects = raw["effects"].as_array().cloned().unwrap_or_default();
        let lex = raw["lex"].clone();
        Catalog { raw, effects, lex }
    })
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

pub fn find_def(id: &str) -> Option<&'static Value> {
    cat().effects.iter().find(|e| s(&e["id"]) == id)
}

fn label_word(zh: &str) -> &str {
    zh
}

fn lex_translate(zh: &str, rev: bool) -> String {
    let _ = label_word(zh);
    if rev {
        return zh.to_string();
    }
    zh.to_string()
}

fn tag_name(tag: &str) -> String {
    match tag {
        "cine" => "光影卷", "compose" => "演出模板", "interactive" => "互动", "particle" => "粒子",
        "fx" => "特效", "camera" => "镜头", "act" => "立绘动作", "transition" => "转场", "curtain" => "幕布",
        "title" => "标题", "video" => "视频", "at" => "定时", "perf" => "演出段", "weather" => "天气", "prop" => "道具",
        "background" => "背景", "animation" => "立绘", "bubble" => "气泡", "BGM" => "背景音乐", "bgm" => "背景音乐",
        "set" => "设置", "table" => "角色表", "move" => "移动", "clear" => "清空聊天窗", "hitpoint" => "血量",
        "dice" => "骰子", "wait" => "等待",
        other => other,
    }
    .to_string()
}

fn method_name(word: &str) -> String {
    match word {
        "replace" => "直接替换", "delay" => "延迟替换", "cross" => "交叉溶解", "black" => "黑场", "white" => "白场",
        "push" => "推入", "cover" => "覆盖", "pass" => "滑动", "leap" => "跃入", "static" => "静止", "circular" => "环绕",
        "shake" => "震动", "shake8" => "震屏", "fade" => "淡出", "slide" => "滑出", "slidefade" => "滑出淡出",
        "up" => "向上", "down" => "向下", "left" => "向左", "right" => "向右", "major" => "大幅", "minor" => "小幅",
        "entire" => "全幅", "in" => "入场", "out" => "离场", "both" => "进出", "all" => "全部显示", "w2w" => "逐字",
        "l2l" => "逐行", "run" => "滚动", "default" => "默认",
        other => other,
    }
    .to_string()
}

pub fn method(s_in: &str) -> String {
    let mut out = String::new();
    for (i, part) in s_in.split(|c| c == '_' || c == '·').enumerate() {
        if i > 0 {
            out.push('·');
        }
        if let Some(num) = part.strip_prefix("DG") {
            if num.parse::<f64>().is_ok() {
                out.push_str("方向");
                out.push_str(num);
                continue;
            }
        }
        if let Some(num) = part.strip_prefix("shake") {
            if num != "8" && num.parse::<u32>().is_ok() {
                out.push_str("震屏");
                out.push_str(num);
                continue;
            }
        }
        out.push_str(&method_name(part));
    }
    out
}

fn method_token(tok: &str) -> String {
    if tok.starts_with('<') && tok.ends_with('>') && tok.len() >= 2 {
        format!("<{}>", method(&tok[1..tok.len() - 1]))
    } else {
        tok.to_string()
    }
}

/// 顶层分隔（忽略括号、引号内部的分隔符），等价 `ShowSyntax.splitTop`。
pub fn split_top(text: &str, seps: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut depth = 0i32;
    let mut escaped = false;
    for ch in text.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        if let Some(q) = quote {
            if ch == '\\' && q == '"' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            cur.push(ch);
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            cur.push(ch);
            continue;
        }
        if "((［【{".contains(ch) || ch == '(' {
            depth += 1;
        } else if "))］】}".contains(ch) || ch == ')' {
            depth -= 1;
        }
        if depth == 0 && seps.contains(ch) {
            out.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() || (!text.trim_end().is_empty() && seps.contains(text.trim_end().chars().last().unwrap_or(' '))) {
        out.push(cur.trim().to_string());
    }
    out
}

fn split_eq(tok: &str) -> Option<(String, String)> {
    let mut quote: Option<char> = None;
    let mut depth = 0i32;
    let mut escaped = false;
    for (i, ch) in tok.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if let Some(q) = quote {
            if ch == '\\' && q == '"' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            continue;
        }
        if "([{（【".contains(ch) {
            depth += 1;
        } else if ")]}）】".contains(ch) {
            depth -= 1;
        } else if (ch == '=' || ch == '＝') && depth == 0 {
            let eq_len = ch.len_utf8();
            return Some((tok[..i].trim().to_string(), tok[i + eq_len..].trim().to_string()));
        }
    }
    None
}

fn decode_val(raw: &str) -> String {
    let t = raw.trim();
    let bytes = t.as_bytes();
    if bytes.len() >= 2 && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"') || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\'')) {
        if bytes[0] == b'"' {
            if let Ok(v) = serde_json::from_str::<String>(t) {
                return v;
            }
        }
        return t[1..t.len() - 1].to_string();
    }
    t.to_string()
}

fn quote_val(v: &str) -> String {
    let need = v.chars().any(|c| matches!(c, ',' | '，' | '"' | '\'' | '=' | '<' | '>'))
        || v.starts_with(char::is_whitespace)
        || v.ends_with(char::is_whitespace);
    if need {
        serde_json::to_string(v).unwrap_or_else(|_| format!("\"{}\"", v))
    } else {
        v.to_string()
    }
}

fn is_time_key(raw: &str) -> bool {
    let t = raw.trim();
    t == "time" || t == "时间" || s(&cat().lex["时间"]).contains(t) || cat().lex["时间"].as_array().map(|a| a.iter().any(|v| s(v) == t)).unwrap_or(false)
}

fn parse_tuple(raw: &str) -> Option<Vec<String>> {
    let t = raw.trim();
    if t.len() < 2 || !(t.starts_with('(') || t.starts_with('（')) || !(t.ends_with(')') || t.ends_with('）')) {
        return None;
    }
    let inner: String = t.chars().skip(1).take(t.chars().count() - 2).collect();
    Some(split_top(&inner, ",，").into_iter().map(|x| decode_val(&x)).collect())
}

fn format_tuple(vals: &[String]) -> String {
    format!("({})", vals.join(","))
}

fn field_by_key<'a>(def: &'a Value, key: &str) -> Option<&'a Value> {
    def["fields"].as_array().and_then(|arr| arr.iter().find(|f| s(&f["key"]) == key || s(&f["name"]) == key))
}

fn show_value(field: &Value, val: &str) -> String {
    if field.is_null() {
        return val.to_string();
    }
    if let Some(opts) = field["options"].as_array() {
        if let Some(o) = opts.iter().find(|o| s(&o["value"]) == val) {
            return s(&o["label"]).to_string();
        }
    }
    if s(&field["type"]) == "enum" {
        return label_word(val).to_string();
    }
    val.to_string()
}

/// 转换 `<fx:动作=目标>:body` 为 `<特效:中文名=目标>:中文键=(...)`。解析失败（如 timed 缺 time=）返回 None。
pub fn show_fx_line(raw: &str) -> Option<String> {
    let s_in = raw.trim();
    if !s_in.starts_with("<fx:") {
        return None;
    }
    let rest = &s_in[4..];
    let gt = rest.find('>')?;
    let head = &rest[..gt];
    let body = rest[gt + 1..].strip_prefix(':')?;
    let (action, target) = match head.split_once('=') {
        Some((a, t)) => (a.trim(), t.trim()),
        None => (head.trim(), ""),
    };
    let def = find_def(action)?;
    let prim_key = s(&def["prim"]);
    let timing = s(&def["timing"]);
    let tokens = split_top(body, ",，");
    let mut parts: Vec<String> = Vec::new();
    let mut time_seen = false;
    let mut error = false;

    for tok in tokens {
        let tok = tok.trim();
        if tok.is_empty() {
            continue;
        }
        if tok.starts_with('(') || tok.starts_with('（') {
            error = true;
            parts.push(tok.to_string());
            continue;
        }
        let Some((k, v)) = split_eq(tok) else {
            error = true;
            parts.push(tok.to_string());
            continue;
        };
        if is_time_key(&k) {
            if timing != "timed" || v.is_empty() {
                error = true;
                parts.push(tok.to_string());
                continue;
            }
            match parse_tuple(&v) {
                Some(tup) if tup.len() == 2 && tup.iter().all(|x| x.parse::<f64>().is_ok()) => {
                    let a: f64 = tup[0].parse().unwrap_or(0.0);
                    let b: f64 = tup[1].parse().unwrap_or(0.0);
                    if b < a {
                        error = true;
                    }
                    parts.push(format!("时间={}", format_tuple(&tup)));
                    time_seen = true;
                }
                _ => {
                    error = true;
                    parts.push(tok.to_string());
                }
            }
            continue;
        }
        let field = field_by_key(def, &k).cloned();
        let Some(f) = field else {
            error = true;
            parts.push(tok.to_string());
            continue;
        };
        let fkey = s(&f["key"]).to_string();
        let fname = if s(&f["name"]).is_empty() { fkey.clone() } else { s(&f["name"]).to_string() };
        if v.is_empty() {
            parts.push(format!("{}=", fname));
            continue;
        }
        if v.starts_with('(') || v.starts_with('（') {
            match parse_tuple(&v) {
                Some(tup) if !tup.is_empty() && tup.len() <= 2 && tup.iter().all(|x| x.parse::<f64>().is_ok()) => {
                    let ftype = s(&f["type"]);
                    if !matches!(ftype, "int" | "float" | "coords") || (ftype == "coords" && tup.len() != 2) {
                        error = true;
                    }
                    parts.push(format!("{}={}", fname, format_tuple(&tup)));
                    continue;
                }
                _ => {
                    error = true;
                    parts.push(tok.to_string());
                    continue;
                }
            }
        }
        let val = decode_val(&v);
        let _ = prim_key;
        parts.push(format!("{}={}", fname, quote_val(&show_value(&f, &val))));
    }

    if timing == "timed" && !time_seen {
        error = true;
    }
    if error {
        return None;
    }
    let zh_action = s(&def["zh"]);
    let target_out = match target {
        "" => String::new(),
        "background" => "背景".to_string(),
        "screen" => "全屏".to_string(),
        "all" => "全部".to_string(),
        other => other.to_string(),
    };
    let eq = if target_out.is_empty() { "" } else { "=" };
    let sep = if target_out.is_empty() { "" } else { "=" };
    Some(format!("<特效:{}{}{}>:{}", zh_action, sep, target_out, parts.join(",")))
}

fn body_of(tag: &str, body: &str) -> String {
    match tag {
        "BGM" | "bgm" => match body.trim() {
            "stop" => "停止播放".into(),
            other => other.to_string(),
        },
        "bubble" => {
            let mut out = String::new();
            let mut rest = body;
            while let Some(a) = rest.find('<') {
                out.push_str(&rest[..a]);
                if let Some(b) = rest[a..].find('>') {
                    let inner = &rest[a + 1..a + b];
                    out.push_str(&format!("<{}>", method(inner)));
                    rest = &rest[a + b + 1..];
                } else {
                    out.push_str(&rest[a..]);
                    rest = "";
                    break;
                }
            }
            out.push_str(rest);
            out
        }
        _ => body.to_string(),
    }
}

static ENABLED: AtomicBool = AtomicBool::new(true);

/// 设置「中文指令」全局开关（顶栏 `中文指令 / English` 按钮联动）。
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// 当前「中文指令」是否开启（默认开启）。
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// 等价 `CommandZh.show(line)`（尊重全局「中文指令」开关：关闭时返回原英文指令）。
pub fn show_line(raw: &str) -> String {
    if !enabled() {
        return raw.to_string();
    }
    let s_in = raw;
    let trimmed = s_in.trim();
    if trimmed.starts_with("# mw-fragment") {
        let rest = trimmed.trim_start_matches('#').trim().trim_start_matches("mw-fragment").trim();
        return if rest.is_empty() { "<AVG分段>".into() } else { format!("<AVG分段>:{}", rest) };
    }
    if let Some(fx) = show_fx_line(trimmed) {
        return fx;
    }
    if trimmed.starts_with('<') {
        if let Some(gt) = trimmed.find('>') {
            let inner = &trimmed[1..gt];
            if let Some(body) = trimmed[gt + 1..].strip_prefix(':') {
                let (tag_raw, sub) = match inner.split_once(':') {
                    Some((a, b)) => (a, Some(b)),
                    None => (inner, None),
                };
                if matches!(tag_raw, "fx" | "camera" | "particle" | "curtain" | "transition" | "act" | "title" | "video" | "weather" | "prop" | "compose" | "at" | "perf") {
                    return s_in.to_string();
                }
                let tname = tag_name(tag_raw);
                if tname == tag_raw {
                    return s_in.to_string();
                }
                let mut out = format!("<{}", tname);
                if let Some(sub_t) = sub {
                    out.push(':');
                    out.push_str(sub_t);
                }
                out.push('>');
                let (meth_tok, real_body) = if body.starts_with('<') {
                    if let Some(me) = body.find('>') {
                        (&body[..me + 1], &body[me + 1..])
                    } else {
                        ("", body)
                    }
                } else {
                    ("", body)
                };
                if !meth_tok.is_empty() {
                    out.push_str(&method_token(meth_tok));
                }
                out.push(':');
                out.push_str(&body_of(tag_raw, real_body));
                return out;
            }
        }
        return s_in.to_string();
    }
    if trimmed.starts_with('[') {
        if let Some(close) = trimmed.find(']') {
            let head = &s_in[..close + 1];
            let mut after = &s_in[close + 1..];
            let mut tags_out = String::new();
            while after.starts_with('<') {
                if let Some(e) = after.find('>') {
                    tags_out.push_str(&method_token(&after[..=e]));
                    after = &after[e + 1..];
                } else {
                    break;
                }
            }
            return format!("{}{}{}", head, tags_out, after);
        }
    }
    s_in.to_string()
}
