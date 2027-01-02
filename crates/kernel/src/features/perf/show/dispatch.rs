//! 统一特效动作语法的规则 op（`show.*`）：供前端 `domain/show-syntax.js` 薄壳与原生 `/api/rules` 共用。
//!
//! 只含纯内存规则：目录规格（字段/主参数/目标支持）、顶层切分与值编解码、
//! 参数体解析（`parseEntries`）、Tab 补全状态机（`bodyState`）、`<compose>` 信息与内部行拆解。
//! 中文/多语言显示标签与目录查询留在前端；`def` 由调用方传入，键名按当前语言归一后仍按参数 `key`/`name` 识别。

use super::spec::TIME_KEYS;
use super::syntax::{decode_value, parse_tuple, split_eq, split_top};
use regex::Regex;
use serde_json::{json, Value};
use std::sync::OnceLock;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

fn js_value_string(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => fmt_js_number(n.as_f64().unwrap_or(0.0)),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// JS `String(n)` 对有限数的常规输出（整数不带 `.0`，`-0` 归一为 `0`）。
fn fmt_js_number(n: f64) -> String {
    if n == 0.0 {
        return "0".to_string();
    }
    format!("{n}")
}

/// JS `Number(v)`：null→0、布尔→0/1、空串→0；非有限值或无法解析返回 None。
fn js_number(v: &Value) -> Option<f64> {
    let n = match v {
        Value::Null => 0.0,
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                0.0
            } else {
                t.parse::<f64>().ok().filter(|x| x.is_finite())?
            }
        }
        _ => return None,
    };
    n.is_finite().then_some(n)
}

/// JS `Math.round`：.5 向正无穷进位。
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// 合并宏参数与详细参数，按 key 去重（保持声明顺序）。
fn fields(def: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for group in ["macroParams", "params"] {
        let Some(arr) = def.get(group).and_then(Value::as_array) else {
            continue;
        };
        for p in arr {
            let key = p.get("key").and_then(Value::as_str).unwrap_or("");
            if key.is_empty() || seen.iter().any(|x| x == key) {
                continue;
            }
            seen.push(key.to_string());
            out.push(p.clone());
        }
    }
    out
}

fn timing_of(def: &Value) -> &str {
    def.get("timing")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .unwrap_or("timed")
}

fn time_param(def: &Value) -> &'static str {
    match text(def, "tag") {
        "transition" | "title" => "frames",
        _ => "dur",
    }
}

fn primary(def: &Value) -> Option<Value> {
    if !def.is_object() || timing_of(def) == "instant" {
        return None;
    }
    fields(def).into_iter().find(|p| {
        let key = text(p, "key");
        let kind = text(p, "type");
        !TIME_KEYS.contains(&key) && matches!(kind, "int" | "float")
    })
}

fn supports_target(def: &Value) -> bool {
    def.is_object()
        && (fields(def).iter().any(|p| text(p, "key") == "target") || text(def, "id") == "fx.shake")
}

fn field_by_key(def: &Value, key: &str) -> Option<Value> {
    let k = key.trim();
    if k.is_empty() {
        return None;
    }
    if let Some(f) = fields(def)
        .into_iter()
        .find(|f| text(f, "key") == k || text(f, "name") == k)
    {
        return Some(f);
    }
    if k == "target" && supports_target(def) {
        return Some(json!({"key": "target", "name": "目标", "type": "target", "options": []}));
    }
    None
}

fn is_time_key(raw: &str, time_keys: &[String]) -> bool {
    let t = raw.trim();
    !t.is_empty() && (t == "time" || time_keys.iter().any(|x| x == t))
}

fn time_keys(r: &Value) -> Vec<String> {
    match r.get("timeKeys").and_then(Value::as_array) {
        Some(arr) => {
            let mut out: Vec<String> = arr
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect();
            if !out.iter().any(|x| x == "时间") {
                out.push("时间".to_string());
            }
            out
        }
        None => vec!["时间".to_string()],
    }
}

fn quote_val(v: &Value) -> String {
    let s = js_value_string(v);
    let need = s
        .chars()
        .any(|c| matches!(c, ',' | '，' | '"' | '\'' | '=' | '<' | '>'))
        || s.trim() != s;
    if need {
        serde_json::to_string(&s).unwrap_or_else(|_| s.clone())
    } else {
        s
    }
}

fn fmt_num(raw: &str) -> String {
    let t = raw.trim();
    match js_number(&Value::String(t.to_string())) {
        Some(n) => fmt_js_number(n),
        None => t.to_string(),
    }
}

fn push_used(used: &mut Vec<String>, key: &str) {
    if !used.iter().any(|x| x == key) {
        used.push(key.to_string());
    }
}

fn parse_entries(def: &Value, body: &str, time_keys: &[String]) -> Value {
    let tokens: Vec<String> = split_top(body, &[',', '，'])
        .into_iter()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    let mut entries: Vec<Value> = Vec::new();
    let mut error = String::new();
    let mut time_seen = false;
    let mut value_seen = false;
    let timing = timing_of(def);
    let prim = primary(def);
    let prim_key = prim.as_ref().map(|p| text(p, "key").to_string());
    let mut used: Vec<String> = Vec::new();
    for tok in &tokens {
        if tok.starts_with('(') || tok.starts_with('（') {
            entries.push(json!({"kind": "raw", "token": tok}));
            if error.is_empty() {
                error = "参数要写成 键=值 或 键=(起始,结束)，不能写裸元组".into();
            }
            continue;
        }
        let Some((key_raw, val_raw)) = split_eq(tok) else {
            entries.push(json!({"kind": "raw", "token": tok}));
            if error.is_empty() {
                error = "参数要写成 键=值".into();
            }
            continue;
        };
        let (key_raw, val_raw) = (key_raw.trim(), val_raw.trim());
        if is_time_key(key_raw, time_keys) {
            if timing != "timed" {
                entries.push(json!({"kind": "raw", "token": tok}));
                if error.is_empty() {
                    error = "这个动作没有时间参数".into();
                }
                continue;
            }
            if val_raw.is_empty() {
                entries.push(json!({"kind": "partial", "key": "time", "token": tok}));
                continue;
            }
            let tuple = parse_tuple(val_raw);
            let tuple_ok = tuple.as_ref().is_some_and(|t| {
                t.len() == 2 && t.iter().all(|v| js_number(&Value::String(v.clone())).is_some())
            });
            if !tuple_ok {
                entries.push(json!({"kind": "raw", "token": tok}));
                if error.is_empty() {
                    error = "时间要写 时间=(开始,结束)".into();
                }
                continue;
            }
            let t = tuple.unwrap_or_default();
            let a = js_number(&Value::String(t[0].clone())).unwrap_or(0.0);
            let b = js_number(&Value::String(t[1].clone())).unwrap_or(0.0);
            if b < a {
                entries.push(json!({"kind": "raw", "token": tok}));
                if error.is_empty() {
                    error = "结束时间不能早于开始时间".into();
                }
                continue;
            }
            if time_seen && error.is_empty() {
                error = "时间重复".into();
            }
            entries.push(json!({"kind": "time", "key": "time", "vals": t}));
            time_seen = true;
            continue;
        }
        let Some(field) = field_by_key(def, key_raw) else {
            entries.push(json!({"kind": "raw", "token": tok}));
            if error.is_empty() {
                error = format!("未知参数 {key_raw}");
            }
            continue;
        };
        let field_key = text(&field, "key").to_string();
        if val_raw.is_empty() {
            entries.push(json!({"kind": "partial", "key": &field_key, "field": &field, "token": tok}));
            continue;
        }
        if val_raw.starts_with('(') || val_raw.starts_with('（') {
            let Some(tuple) = parse_tuple(val_raw) else {
                entries.push(json!({"kind": "raw", "token": tok}));
                if error.is_empty() {
                    error = "参数范围要写 (起始,结束)".into();
                }
                continue;
            };
            if tuple.is_empty() || tuple.len() > 2 {
                entries.push(json!({"kind": "raw", "token": tok}));
                if error.is_empty() {
                    error = "参数范围要写 (起始,结束)".into();
                }
                continue;
            }
            let kind = text(&field, "type");
            if !matches!(kind, "int" | "float" | "coords") {
                entries.push(json!({"kind": "raw", "token": tok}));
                if error.is_empty() {
                    error = "该参数不能写 (起始,结束) 范围".into();
                }
                continue;
            }
            if kind == "coords" && tuple.len() != 2 {
                entries.push(json!({"kind": "raw", "token": tok}));
                if error.is_empty() {
                    error = "位置要写 位置=(x,y)".into();
                }
                continue;
            }
            if !tuple.iter().all(|v| js_number(&Value::String(v.clone())).is_some()) {
                entries.push(json!({"kind": "raw", "token": tok}));
                if error.is_empty() {
                    error = "参数范围必须是数字".into();
                }
                continue;
            }
            if prim_key.as_deref() == Some(field_key.as_str()) {
                entries.push(json!({"kind": "value", "key": &field_key, "vals": tuple, "field": &field}));
                value_seen = true;
            } else {
                entries.push(json!({"kind": "namedTuple", "key": &field_key, "vals": tuple, "field": &field}));
            }
            push_used(&mut used, &field_key);
            continue;
        }
        let value = decode_value(val_raw);
        if prim_key.as_deref() == Some(field_key.as_str()) && !value_seen {
            entries.push(json!({"kind": "value", "key": &field_key, "vals": [value], "scalar": true, "field": &field}));
            value_seen = true;
        } else {
            entries.push(json!({"kind": "named", "key": &field_key, "value": value, "field": &field}));
        }
        push_used(&mut used, &field_key);
    }
    if timing == "timed" && !time_seen && error.is_empty() {
        error = "缺少 时间=(开始,结束)".into();
    }
    let time = entries
        .iter()
        .find(|e| e.get("kind").and_then(Value::as_str) == Some("time"))
        .cloned()
        .unwrap_or(Value::Null);
    let value = entries
        .iter()
        .find(|e| e.get("kind").and_then(Value::as_str) == Some("value"))
        .cloned()
        .unwrap_or(Value::Null);
    let extras: Vec<Value> = entries
        .iter()
        .filter(|e| !matches!(e.get("kind").and_then(Value::as_str), Some("time" | "value")))
        .cloned()
        .collect();
    json!({
        "entries": entries,
        "time": time,
        "value": value,
        "extras": extras,
        "error": error,
        "used": used,
        "timeSeen": time_seen,
        "valueSeen": value_seen,
        "timing": timing,
        "prim": prim,
    })
}

fn body_state(def: &Value, body: &str, time_keys: &[String]) -> Value {
    if !def.is_object() {
        return json!({"stage": "none"});
    }
    let raw = body;
    let timing = timing_of(def);
    let prim = primary(def);
    let mut tokens: Vec<String> = split_top(raw, &[',', '，'])
        .into_iter()
        .map(|t| t.trim().to_string())
        .collect();
    let ended_comma = raw
        .trim_end()
        .chars()
        .last()
        .is_some_and(|c| c == ',' || c == '，');
    if ended_comma && tokens.last().is_some_and(|t| t.is_empty()) {
        tokens.pop();
    }
    if raw.trim().is_empty() {
        if timing == "timed" {
            return json!({"stage": "time"});
        }
        if prim.is_some() {
            return json!({"stage": "value"});
        }
        return json!({"stage": "extra", "used": [], "endedComma": false});
    }
    let last = tokens.last().cloned().unwrap_or_default();
    if !last.is_empty() {
        match split_eq(&last) {
            Some((k, v)) => {
                let (key_raw, val_raw) = (k.trim(), v.trim());
                if val_raw.starts_with('(') || val_raw.starts_with('（') {
                    if parse_tuple(val_raw).is_none() {
                        return json!({"stage": "typing"});
                    }
                } else if val_raw.is_empty() {
                    let is_prim = prim.as_ref().is_some_and(|p| {
                        key_raw == text(p, "key") || key_raw == text(p, "name")
                    });
                    if is_time_key(key_raw, time_keys) || is_prim {
                        return json!({"stage": "typing"});
                    }
                    let key = field_by_key(def, key_raw)
                        .map(|f| text(&f, "key").to_string())
                        .filter(|k| !k.is_empty())
                        .unwrap_or_else(|| key_raw.to_string());
                    return json!({"stage": "extra_value", "key": key});
                }
            }
            None => {
                if (last.starts_with('(') || last.starts_with('（')) && parse_tuple(&last).is_none() {
                    return json!({"stage": "typing"});
                }
            }
        }
    }
    let parsed = parse_entries(def, &tokens.join(","), time_keys);
    let err = text(&parsed, "error");
    let has_time = !parsed["time"].is_null();
    let has_value = !parsed["value"].is_null();
    let extras_len = parsed["extras"].as_array().map(|a| a.len()).unwrap_or(0);
    if !err.is_empty() && !has_time && !has_value && extras_len == 0 {
        return json!({"stage": "typing"});
    }
    let used = parsed["used"].clone();
    let time_seen = parsed["timeSeen"].as_bool().unwrap_or(false);
    let value_seen = parsed["valueSeen"].as_bool().unwrap_or(false);
    let entries_len = parsed["entries"].as_array().map(|a| a.len()).unwrap_or(0);
    if timing == "timed" && !time_seen && !value_seen && extras_len == 0 {
        return json!({"stage": "time"});
    }
    if prim.is_some() && timing != "instant" && !value_seen {
        if timing == "persist" && entries_len == 0 {
            return json!({"stage": "value"});
        }
        if timing == "timed" && time_seen && extras_len == 0 {
            return json!({"stage": "value"});
        }
    }
    if ended_comma && prim.is_some() && timing != "instant" && time_seen && !value_seen && extras_len == 0 {
        return json!({"stage": "value"});
    }
    json!({"stage": "extra", "used": used, "endedComma": ended_comma})
}

fn compose_info(line: &str) -> Value {
    let t = line.trim();
    let Some(rest) = t.strip_prefix("<compose>:") else {
        return Value::Null;
    };
    let mut name = String::new();
    let mut frames = 0.0_f64;
    let mut data: Option<String> = None;
    for tok in split_top(rest, &[',', '，']) {
        if tok.is_empty() {
            continue;
        }
        let Some((k, v)) = split_eq(&tok) else {
            return Value::Null;
        };
        let (key, raw) = (k.trim(), v.trim());
        match key {
            "name" => name = decode_value(raw),
            "time" | "时间" => {
                let Some(tup) = parse_tuple(raw) else {
                    return Value::Null;
                };
                if tup.len() != 2 {
                    return Value::Null;
                }
                let (Some(a), Some(b)) = (
                    js_number(&Value::String(tup[0].clone())),
                    js_number(&Value::String(tup[1].clone())),
                ) else {
                    return Value::Null;
                };
                frames = js_round(b - a).max(0.0);
            }
            "data" => data = Some(raw.to_string()),
            _ => return Value::Null,
        }
    }
    match data {
        Some(d) => json!({"name": name, "frames": frames as u64, "data": d}),
        None => Value::Null,
    }
}

fn parse_internal(line: &str) -> Value {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"^<fx:([A-Za-z0-9_]+\.[A-Za-z0-9_.-]+)(?:[=＝]([^<>]*))?>:(.*)$").unwrap()
    });
    let t = line.trim();
    let Some(c) = re.captures(t) else {
        return Value::Null;
    };
    json!({
        "action": c.get(1).map(|m| m.as_str()).unwrap_or(""),
        "target": c.get(2).map(|m| m.as_str()).unwrap_or(""),
        "body": c.get(3).map(|m| m.as_str()).unwrap_or(""),
        "raw": t,
    })
}

fn synthetic_defs() -> Value {
    let weather = |id: &str, name: &str| {
        json!({
            "id": id, "group": "misc", "name": name, "doc": "天气天气状态",
            "timing": "persist", "defaultDur": 0, "synthetic": true,
            "macroParams": [{"key": "amount", "name": "强度", "type": "float", "min": 0, "max": 2, "step": 0.05, "default": "0.35"}],
            "params": [],
        })
    };
    json!([
        weather("weather.rain", "下雨"),
        weather("weather.snow", "下雪"),
        weather("weather.fog", "雾"),
        weather("weather.mist", "薄雾"),
        weather("weather.dust", "浮尘"),
        weather("weather.ember", "余烬"),
        {"id": "weather.clear", "group": "misc", "name": "清除天气", "doc": "恢复无天气",
         "timing": "instant", "defaultDur": 0, "synthetic": true, "macroParams": [], "params": []},
        {"id": "prop.show", "group": "misc", "name": "显示道具", "doc": "显示工程里的 Prop 或立绘素材",
         "timing": "instant", "defaultDur": 0, "synthetic": true, "macroParams": [],
         "params": [{"key": "name", "name": "名称", "type": "text", "default": ""},
                    {"key": "pos", "name": "位置", "type": "coords", "default": ""}]},
        {"id": "prop.clear", "group": "misc", "name": "清除道具", "doc": "清掉当前道具",
         "timing": "instant", "defaultDur": 0, "synthetic": true, "macroParams": [], "params": []},
    ])
}

pub fn dispatch(op: &str, r: &Value) -> Result<Value, String> {
    let str_arg = |k: &str| -> String { js_value_string(r.get(k).unwrap_or(&Value::Null)) };
    match op {
        "show.synthetic" => Ok(synthetic_defs()),
        "show.fields" => Ok(Value::Array(fields(&r["def"]))),
        "show.timeParam" => Ok(json!(time_param(&r["def"]))),
        "show.primary" => Ok(primary(&r["def"]).unwrap_or(Value::Null)),
        "show.supportsTarget" => Ok(json!(supports_target(&r["def"]))),
        "show.extraFields" => {
            let p = primary(&r["def"]);
            let used: Vec<String> = r
                .get("used")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let out: Vec<Value> = fields(&r["def"])
                .into_iter()
                .filter(|f| {
                    let key = text(f, "key");
                    !TIME_KEYS.contains(&key)
                        && !p.as_ref().is_some_and(|x| text(x, "key") == key)
                        && !used.iter().any(|u| u == key)
                })
                .collect();
            Ok(Value::Array(out))
        }
        "show.fieldByKey" => {
            let key = r.get("key").and_then(Value::as_str).unwrap_or("");
            Ok(field_by_key(&r["def"], key).unwrap_or(Value::Null))
        }
        "show.spec" => Ok(json!({
            "fields": fields(&r["def"]),
            "primary": primary(&r["def"]),
            "timeParam": time_param(&r["def"]),
            "supportsTarget": supports_target(&r["def"]),
        })),
        "show.splitTop" => {
            let seps: Vec<char> = r
                .get("seps")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(",，")
                .chars()
                .collect();
            Ok(json!(split_top(&str_arg("text"), &seps)))
        }
        "show.splitEq" => match split_eq(&str_arg("token")) {
            Some((k, v)) => Ok(json!([k, v])),
            None => Ok(Value::Null),
        },
        "show.decodeVal" => Ok(Value::String(decode_value(&str_arg("raw")))),
        "show.quoteVal" => Ok(Value::String(quote_val(r.get("value").unwrap_or(&Value::Null)))),
        "show.parseTuple" => match parse_tuple(&str_arg("token")) {
            Some(v) => Ok(json!(v)),
            None => Ok(Value::Null),
        },
        "show.num" => Ok(match js_number(r.get("value").unwrap_or(&Value::Null)) {
            Some(n) => json!(n),
            None => Value::Null,
        }),
        "show.fmtNum" => Ok(Value::String(fmt_num(&str_arg("raw")))),
        "show.parseEntries" => {
            let keys = time_keys(r);
            Ok(parse_entries(&r["def"], &str_arg("body"), &keys))
        }
        "show.bodyState" => {
            let keys = time_keys(r);
            Ok(body_state(&r["def"], &str_arg("body"), &keys))
        }
        "show.composeInfo" => Ok(compose_info(&str_arg("line"))),
        "show.parseInternal" => Ok(parse_internal(&str_arg("line"))),
        _ => Err("不支持的内核规则操作".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(op: &str, r: Value) -> Value {
        dispatch(op, &r).unwrap()
    }

    fn catalog() -> Value {
        json!([
            {"id": "fx.flash", "group": "flash", "tag": "fx", "kind": "flash", "name": "闪白",
             "timing": "timed", "defaultDur": 24,
             "macroParams": [{"key": "color", "name": "颜色", "type": "color", "default": "#fff8ea"},
                             {"key": "dur", "name": "时长", "type": "int", "default": "24"}],
             "params": [{"key": "amount", "name": "强度", "type": "float", "default": "0.9"}]},
            {"id": "fx.film", "group": "lens", "tag": "fx", "kind": "film", "name": "老电影",
             "timing": "persist", "defaultDur": 0,
             "macroParams": [{"key": "amount", "name": "强度", "type": "float", "default": "0.7"}],
             "params": []},
            {"id": "fx.clear", "group": "flash", "tag": "fx", "kind": "clear", "name": "清除画面效果",
             "timing": "instant", "defaultDur": 1, "macroParams": [], "params": []}
        ])
    }

    #[test]
    fn synthetic_defs_match_frontend_list_and_spec() {
        let list = call("show.synthetic", json!({}));
        let arr = list.as_array().unwrap();
        assert_eq!(arr.len(), 9);
        assert_eq!(arr[0]["id"], "weather.rain");
        assert_eq!(arr[0]["name"], "下雨");
        assert_eq!(arr[0]["macroParams"][0]["key"], "amount");
        assert_eq!(arr[6]["id"], "weather.clear");
        assert_eq!(arr[7]["id"], "prop.show");
        assert_eq!(arr[8]["id"], "prop.clear");
        let rain = arr[0].clone();
        assert_eq!(call("show.primary", json!({"def": rain}))["key"], "amount");
        let prop = arr[7].clone();
        assert!(call("show.primary", json!({"def": prop})).is_null());
        assert_eq!(call("show.timeParam", json!({"def": rain})), "dur");
        assert_eq!(call("show.timeParam", json!({"def": {"tag": "transition"}})), "frames");
    }

    #[test]
    fn fields_merge_macro_then_params_and_keep_order() {
        let cat = catalog();
        let def = &cat[0];
        let f = call("show.fields", json!({"def": def}));
        let keys: Vec<&str> = f.as_array().unwrap().iter().map(|p| p["key"].as_str().unwrap()).collect();
        assert_eq!(keys, ["color", "dur", "amount"]);
        assert_eq!(call("show.primary", json!({"def": def}))["key"], "amount");
        assert_eq!(call("show.supportsTarget", json!({"def": def})), false);
        assert_eq!(call("show.supportsTarget", json!({"def": {"id": "fx.shake"}})), true);
        let fb = call("show.fieldByKey", json!({"def": def, "key": "强度"}));
        assert_eq!(fb["key"], "amount");
        let tar = call("show.fieldByKey", json!({"def": {"id": "fx.shake"}, "key": "target"}));
        assert_eq!(tar["key"], "target");
        assert_eq!(tar["type"], "target");
        let extra = call("show.extraFields", json!({"def": def, "used": ["color"]}));
        assert!(extra.as_array().unwrap().is_empty());
    }

    #[test]
    fn text_helpers_match_js_semantics() {
        let split = call("show.splitTop", json!({"text": "a,'b,c',(1,2)"}));
        assert_eq!(split, json!(["a", "'b,c'", "(1,2)"]));
        let split_cn = call("show.splitTop", json!({"text": "a，b，「c,d」"}));
        assert_eq!(split_cn, json!(["a", "b", "「c,d」"]));
        assert_eq!(call("show.splitEq", json!({"token": "time=(0,24)"})), json!(["time", "(0,24)"]));
        assert_eq!(call("show.splitEq", json!({"token": "强度＝(1,2)"})), json!(["强度", "(1,2)"]));
        assert!(call("show.splitEq", json!({"token": "plain"})).is_null());
        assert_eq!(call("show.decodeVal", json!({"raw": "\"a\\nb\""})), "a\nb");
        assert_eq!(call("show.decodeVal", json!({"raw": "'abc'"})), "abc");
        assert_eq!(call("show.quoteVal", json!({"value": "a,b"})), "\"a,b\"");
        assert_eq!(call("show.quoteVal", json!({"value": "hello"})), "hello");
        assert_eq!(call("show.parseTuple", json!({"token": "(0,24)"})), json!(["0", "24"]));
        assert!(call("show.parseTuple", json!({"token": "x"})).is_null());
        assert_eq!(call("show.fmtNum", json!({"raw": "0.50"})), "0.5");
        assert_eq!(call("show.fmtNum", json!({"raw": "abc"})), "abc");
        assert_eq!(call("show.num", json!({"value": "1.5"})), 1.5);
        assert!(call("show.num", json!({"value": "x"})).is_null());
    }

    #[test]
    fn parse_entries_named_tuple_and_errors() {
        let cat = catalog();
        let flash = &cat[0];
        let parsed = call("show.parseEntries", json!({"def": flash, "body": "time=(0,24),amount=(0.9,0.5),color=#ff0000"}));
        assert_eq!(parsed["error"], "");
        assert_eq!(parsed["time"]["vals"], json!(["0", "24"]));
        assert_eq!(parsed["value"]["vals"], json!(["0.9", "0.5"]));
        assert_eq!(parsed["extras"].as_array().unwrap().len(), 1);
        assert_eq!(parsed["extras"][0]["key"], "color");
        assert_eq!(parsed["used"], json!(["amount", "color"]));
        let bad = call("show.parseEntries", json!({"def": flash, "body": "(0,24),(0.9,0.5),color=#ff0000"}));
        assert!(!bad["error"].as_str().unwrap().is_empty());
        let cn = call("show.parseEntries", json!({"def": flash, "body": "时间=(0,24),强度=(0.9,0.9),时间=(0,1)"}));
        assert_eq!(cn["error"], "时间重复");
        let no_time = call("show.parseEntries", json!({"def": flash, "body": "amount=1"}));
        assert_eq!(no_time["error"], "缺少 时间=(开始,结束)");
        let unknown = call("show.parseEntries", json!({"def": flash, "body": "time=(0,1),nope=1"}));
        assert_eq!(unknown["error"], "未知参数 nope");
        // 本地化时间键（日/韩/繁）由前端词表传入
        let jp = call("show.parseEntries", json!({"def": flash, "body": "時間=(0,60),amount=1", "timeKeys": ["时间", "時間", "시간"]}));
        assert_eq!(jp["error"], "");
        assert_eq!(jp["time"]["vals"], json!(["0", "60"]));
    }

    #[test]
    fn body_state_matches_tab_completion_stages() {
        let cat = catalog();
        let flash = &cat[0];
        let film = &cat[1];
        let clear = &cat[2];
        let syn = call("show.synthetic", json!({}));
        let prop = &syn[7];
        let state = |def: &Value, body: &str| call("show.bodyState", json!({"def": def, "body": body}));
        assert_eq!(state(flash, "")["stage"], "time");
        assert_eq!(state(flash, "time=(0,24)")["stage"], "value");
        assert_eq!(state(flash, "time=(0,24),amount=(0.9,0.9)")["stage"], "extra");
        let ev = state(flash, "time=(0,24),amount=(0.9,0.9),color=");
        assert_eq!(ev["stage"], "extra_value");
        assert_eq!(ev["key"], "color");
        assert_eq!(state(flash, "time=(0,")["stage"], "typing");
        assert_eq!(state(film, "")["stage"], "value");
        assert_eq!(state(clear, "")["stage"], "extra");
        assert_eq!(state(prop, "")["stage"], "extra");
        let done = state(flash, "time=(0,24),amount=0.9,");
        assert_eq!(done["stage"], "extra");
        assert_eq!(done["used"], json!(["amount"]));
        assert_eq!(done["endedComma"], true);
    }

    #[test]
    fn compose_and_internal_line_parsing() {
        let info = call("show.composeInfo", json!({"line": "<compose>:name=夜雨,time=(0,120),data={}"}));
        assert_eq!(info["name"], "夜雨");
        assert_eq!(info["frames"], 120);
        assert_eq!(info["data"], "{}");
        assert!(call("show.composeInfo", json!({"line": "<compose>:name=x,time=(0,1)"})).is_null());
        let inner = call("show.parseInternal", json!({"line": "<fx:video.play=背景>:time=(0,30),src='a.mp4'"}));
        assert_eq!(inner["action"], "video.play");
        assert_eq!(inner["target"], "背景");
        assert_eq!(inner["body"], "time=(0,30),src='a.mp4'");
        assert!(call("show.parseInternal", json!({"line": "[甲]:对白"})).is_null());
    }

    #[test]
    fn unknown_op_is_rejected() {
        assert!(dispatch("show.nope", &json!({})).is_err());
    }
}
