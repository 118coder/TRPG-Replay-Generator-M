//! 中文显示指令 → 内核标准英文指令（等价 Web `CommandZh.read`）。
//! 源码视图与检查器的编辑框显示 `showzh::show_line(raw)`，失焦/回车写回时先经 `read_line`
//! 还原为英文语法，保证内核解析零歧义；若某行无法识别（用户手写的英文原指令/自定义写法）则原样写回。

use mw_ui_core::showzh;
use serde_json::Value;
use std::sync::OnceLock;

fn catalog() -> &'static Value {
    static C: OnceLock<Value> = OnceLock::new();
    C.get_or_init(|| {
        serde_json::from_str(include_str!("../../mw-ui-core/src/show_catalog.json")).unwrap_or(Value::Null)
    })
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

fn lex_row(zh_key: &str) -> Vec<String> {
    catalog()["lex"][zh_key]
        .as_array()
        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn in_lex(zh_key: &str, word: &str) -> bool {
    let w = word.trim();
    lex_row(zh_key).iter().any(|x| x == w)
}

fn rev_lex(zh_key: &str, word: &str) -> String {
    let w = word.trim();
    if in_lex(zh_key, w) {
        zh_key.to_string()
    } else {
        w.to_string()
    }
}

const TAG_PAIRS: &[(&str, &str)] = &[
    ("cine", "光影卷"), ("compose", "演出模板"), ("interactive", "互动"), ("particle", "粒子"),
    ("fx", "特效"), ("camera", "镜头"), ("act", "立绘动作"), ("transition", "转场"), ("curtain", "幕布"),
    ("title", "标题"), ("video", "视频"), ("at", "定时"), ("perf", "演出段"), ("weather", "天气"), ("prop", "道具"),
    ("background", "背景"), ("animation", "立绘"), ("bubble", "气泡"), ("BGM", "背景音乐"),
    ("set", "设置"), ("table", "角色表"), ("move", "移动"), ("clear", "清空聊天窗"), ("hitpoint", "血量"),
    ("dice", "骰子"), ("wait", "等待"), ("global", "全局"), ("soundpreset", "音效预设"),
];

fn tag_reverse(raw: &str) -> String {
    let t = raw.trim();
    for (en, zh) in TAG_PAIRS {
        if t.eq_ignore_ascii_case(en) || t == *zh {
            return en.to_string();
        }
    }
    t.to_string()
}

fn method_reverse(word: &str) -> String {
    const M: &[(&str, &str)] = &[
        ("replace", "直接替换"), ("delay", "延迟替换"), ("cross", "交叉溶解"), ("black", "黑场"),
        ("white", "白场"), ("push", "推入"), ("cover", "覆盖"), ("pass", "滑动"), ("leap", "跃入"),
        ("static", "静止"), ("circular", "环绕"), ("shake", "震动"), ("shake8", "震屏"), ("fade", "淡出"),
        ("slide", "滑出"), ("slidefade", "滑出淡出"), ("up", "向上"), ("down", "向下"), ("left", "向左"),
        ("right", "向右"), ("major", "大幅"), ("minor", "小幅"), ("entire", "全幅"), ("in", "入场"),
        ("out", "离场"), ("both", "进出"), ("all", "全部显示"), ("w2w", "逐字"), ("l2l", "逐行"), ("run", "滚动"),
    ];
    let w = word.trim();
    for (en, zh) in M {
        if w.eq_ignore_ascii_case(en) || w == *zh {
            return en.to_string();
        }
    }
    w.to_string()
}

fn find_fx_def(action: &str) -> Option<&'static Value> {
    let a = action.trim();
    if a.is_empty() {
        return None;
    }
    for e in catalog()["effects"].as_array()?.iter() {
        if s(&e["id"]) == a || s(&e["name"]) == a || s(&e["zh"]) == a {
            return Some(e);
        }
    }
    None
}

fn field_reverse<'a>(def: &'a Value, key: &str) -> Option<&'a Value> {
    let k = key.trim();
    def["fields"].as_array()?.iter().find(|f| s(&f["key"]) == k || s(&f["name"]) == k)
}

fn is_time_key(k: &str) -> bool {
    let t = k.trim();
    t == "time" || t == "时间" || in_lex("时间", t)
}

fn decode_val(raw: &str) -> String {
    let t = raw.trim();
    if t.len() >= 2 {
        if t.starts_with('"') && t.ends_with('"') {
            if let Ok(v) = serde_json::from_str::<String>(t) {
                return v;
            }
        }
        if (t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')) {
            return t[1..t.len() - 1].to_string();
        }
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

fn parse_tuple(raw: &str) -> Option<Vec<String>> {
    let t = raw.trim();
    if t.len() < 2 || !(t.starts_with('(') || t.starts_with('（')) || !(t.ends_with(')') || t.ends_with('）')) {
        return None;
    }
    let inner: String = t.chars().skip(1).take(t.chars().count() - 2).collect();
    Some(showzh::split_top(&inner, ",，").into_iter().map(|x| decode_val(&x)).collect())
}

fn format_tuple(vals: &[String]) -> String {
    format!("({})", vals.join(","))
}

fn value_reverse(f: &Value, raw: &str) -> String {
    let val = decode_val(raw);
    if let Some(opts) = f["options"].as_array() {
        for o in opts {
            if s(&o["value"]) == val || s(&o["label"]) == val {
                return s(&o["value"]).to_string();
            }
        }
    }
    val
}

fn target_reverse(raw: &str) -> String {
    let t = raw.trim();
    match t {
        "背景" => "background".into(),
        "全屏" => "screen".into(),
        "全部" => "all".into(),
        _ => t.to_string(),
    }
}

fn read_fx_body(def: &Value, body: &str) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for tok in showzh::split_top(body.trim(), ",，") {
        let t = tok.trim();
        if t.is_empty() {
            continue;
        }
        if t.starts_with('(') || t.starts_with('（') {
            return None;
        }
        let (k, v) = t.split_once('=').or_else(|| t.split_once('＝'))?;
        let key = k.trim();
        let val = v.trim();
        if is_time_key(key) {
            let tup = parse_tuple(val)?;
            if tup.len() != 2 {
                return None;
            }
            parts.push(format!("time={}", format_tuple(&tup)));
        } else {
            let f = field_reverse(def, key)?;
            let fkey = s(&f["key"]);
            if val.starts_with('(') || val.starts_with('（') {
                let tup = parse_tuple(val)?;
                let out: Vec<String> = tup.iter().map(|x| value_reverse(f, x)).collect();
                parts.push(format!("{}={}", fkey, format_tuple(&out)));
            } else {
                parts.push(format!("{}={}", fkey, quote_val(&value_reverse(f, val))));
            }
        }
    }
    Some(parts.join(","))
}

fn read_fx_full(line: &str) -> Option<String> {
    let s_in = line.trim();
    if !s_in.starts_with('<') {
        return None;
    }
    let gt = s_in.find('>')?;
    let inner = &s_in[1..gt];
    let (_, tail) = match inner.split_once(':').or_else(|| inner.split_once('：')) {
        Some((a, b)) => (a.trim(), Some(b.trim())),
        None => (inner.trim(), None),
    };
    let after = s_in[gt + 1..].trim_start();
    let body = after.strip_prefix(':').or_else(|| after.strip_prefix('：'))?;
    let (act, tgt) = match tail {
        Some(t) => match t.split_once('=').or_else(|| t.split_once('＝')) {
            Some((a, b)) => (a.trim(), b.trim()),
            None => (t, ""),
        },
        None => return None,
    };
    let def = find_fx_def(act)?;
    let params = read_fx_body(def, body)?;
    let target_str = match target_reverse(tgt).as_str() {
        "" => String::new(),
        o => format!("={}", o),
    };
    Some(format!("<fx:{}{}>:{}", s(&def["id"]), target_str, params))
}

/// 把一行中文显示指令转换为内核标准英文 RGL；已是英文或无法识别的原样返回。
pub fn read_line(input: &str) -> String {
    let s_in = input.trim();
    if s_in.is_empty() {
        return input.to_string();
    }
    if let Some(rest) = s_in.strip_prefix('<').or_else(|| s_in.strip_prefix('〈')) {
        let close = rest.find(['>', '〉']);
        if let Some(gt) = close {
            let inner = &rest[..gt];
            if inner.eq_ignore_ascii_case("avg分段") {
                let after = rest[gt + 1..].trim_start();
                let title = after.strip_prefix(':').or_else(|| after.strip_prefix('：')).unwrap_or("").trim();
                return if title.is_empty() { "# mw-fragment".into() } else { format!("# mw-fragment {}", title) };
            }
            if inner == "特效" || inner.eq_ignore_ascii_case("fx") || inner.starts_with("特效:") || inner.starts_with("特效：") {
                if let Some(fx) = read_fx_full(s_in) {
                    return fx;
                }
            }
            return read_tag_line(s_in);
        }
    }
    input.to_string()
}

fn convert_method_modifier(m: &str) -> String {
    let inner = m.trim().trim_start_matches('<').trim_end_matches('>');
    match inner.split_once('=').or_else(|| inner.split_once('＝')) {
        Some((k, v)) => format!("<{}={}>", method_reverse(k), v.trim()),
        None => format!("<{}>", method_reverse(inner)),
    }
}

fn read_tag_line(s_in: &str) -> String {
    let rest = s_in.trim_start_matches('<').trim_start_matches('〈');
    let Some(gt) = rest.find(['>', '〉']) else { return s_in.to_string() };
    let inner = &rest[..gt];
    let after_tag = rest[gt + 1..].trim_start();
    let (tag_raw, target_part) = match inner.split_once(':').or_else(|| inner.split_once('：')) {
        Some((a, b)) => (a.trim(), Some(b.trim())),
        None => (inner.trim(), None),
    };
    let tag = tag_reverse(tag_raw);
    let (method_str, body_part) = if after_tag.starts_with('<') || after_tag.starts_with('〈') {
        if let Some(mg) = after_tag.find(['>', '〉']) {
            (convert_method_modifier(&after_tag[..=mg]), after_tag[mg + 1..].trim_start())
        } else {
            (String::new(), after_tag)
        }
    } else {
        (String::new(), after_tag)
    };
    let Some(mut body_s) = body_part.strip_prefix(':').or_else(|| body_part.strip_prefix('：')).map(|b| b.to_string()) else {
        return s_in.to_string();
    };
    let mut target_out = String::new();
    match tag.as_str() {
        "BGM" => {
            if body_s == "停止播放" {
                body_s = "stop".into();
            }
        }
        "set" => {
            let key = match target_part.unwrap_or("").trim() {
                "语速" => "speech_speed".to_string(),
                "" => String::new(),
                other => other.to_string(),
            };
            target_out = format!(":{}", key);
        }
        "interactive" => {
            let sub_raw = target_part.unwrap_or("");
            let mut segs: Vec<String> = sub_raw.split(':').map(|seg| match seg.trim() {
                "双人交替" => "turn".into(),
                "三人交替" => "turn3".into(),
                "主角模式" => "host".into(),
                "退出互动模式" | "退出" => "clear".into(),
                "设置" => "settings".into(),
                other => other.to_string(),
            }).collect();
            while segs.len() > 1 && segs.last().map(String::is_empty).unwrap_or(false) {
                segs.pop();
            }
            if !segs.is_empty() && !segs[0].is_empty() {
                target_out = format!(":{}", segs.join(":"));
            }
            if body_s == "开启" || body_s == "开" {
                body_s = "on".into();
            } else if body_s == "关闭" || body_s == "关" {
                body_s = "off".into();
            }
        }
        "move" | "table" => {
            if let Some(tp) = target_part {
                target_out = format!(":{}", tp.trim());
            }
        }
        _ => {
            if let Some(tp) = target_part {
                target_out = format!(":{}", tp.trim());
            }
        }
    }
    format!("<{}{}>{}{}:{}", tag, target_out, method_str, if method_str.is_empty() { "" } else { "" }, body_s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_common_lines() {
        let cases = [
            "<fx:text.title>:time=(0,100),text=第一幕 · 雪夜来访",
            "<fx:weather.snow>:amount=(0.35,0.35)",
            "<fx:camera.push>:time=(0,30),amount=(1.2,1.2)",
            "<fx:trans.dissolve>:time=(0,24)",
            "<fx:fx.bars>:size=(100,100)",
            "<fx:fx.grade>:grade=warm",
            "<background><cross=24>:bg_street",
            "<background>:bg_street",
            "<BGM>:stop",
            "<BGM>:音乐_雪夜",
            "<wait>:30",
            "<set:speech_speed>:220",
            "<dice>:(侦查,100,50,17)",
            "<hitpoint>:(小白,10,10,7)",
        ];
        for raw in cases {
            let zh = showzh::show_line(raw);
            let back = read_line(&zh);
            assert_eq!(back, raw, "zh={zh} -> {back} (want {raw})");
        }
        assert_eq!(read_line("<AVG分段>:新片段"), "# mw-fragment 新片段");
        assert_eq!(read_line("[小白.生气]:你好"), "[小白.生气]:你好");
        assert_eq!(read_line("<fx:weather.clear>:"), "<fx:weather.clear>:");
        assert_eq!(read_line("<特效:下雪>:强度=(0.5,0.5)"), "<fx:weather.snow>:amount=(0.5,0.5)");
    }
}

#[cfg(test)]
mod interactive_tests {
    #[test]
    fn extra_zh_lines() {
        assert_eq!(super::read_line("<背景><交叉溶解=24>:bg_street"), "<background><cross=24>:bg_street");
        assert_eq!(super::read_line("<设置:语速>:220"), "<set:speech_speed>:220");
        assert_eq!(super::read_line("<互动:双人交替>:开启"), "<interactive:turn>:on");
        assert_eq!(super::read_line("<立绘><交叉溶解=10>:bai"), "<animation><cross=10>:bai");
    }
}
