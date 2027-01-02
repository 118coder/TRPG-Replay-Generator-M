//! 方法修饰符、音效框与设置值的原子解析与字符串化。
use super::*;

static_re!(re_modify, r"^<(\w+)(?:=(\d+))?>$");
static_re!(re_sound, r"^\{([^{}]*)\}$");
static_re!(re_float, r"^-?\d+(?:\.\d+)?$");

/// 解析 `<method>` 或 `<method=30>`。兼容 `default` 写法。
pub fn parse_method(s: &str) -> EfResult<Option<MethodSpec>> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    let caps = re_modify()
        .captures(s)
        .ok_or_else(|| EfError::new("E_METHOD", format!("无法解析效果修饰符: {}", s)))?;
    let method = caps.get(1).unwrap().as_str().to_string();
    let duration = caps.get(2).and_then(|m| m.as_str().parse::<u64>().ok());
    Ok(Some(MethodSpec { method, duration }))
}

/// 解析 `{音效}` / `{音效;30}` / `{音效;*5}`
pub fn parse_sound(s: &str) -> EfResult<SoundRef> {
    let caps = re_sound()
        .captures(s.trim())
        .ok_or_else(|| EfError::new("E_SOUND", format!("无法解析音效框: {}", s)))?;
    let inner = caps.get(1).unwrap().as_str();
    let parts: Vec<&str> = inner.split(';').collect();
    let name = parts.first().copied().unwrap_or("").trim().to_string();
    let tail = parts.get(1).map(|s| s.trim()).unwrap_or("");
    let mut delay = None;
    let mut asterisk = None;
    if let Some(rest) = tail.strip_prefix('*') {
        asterisk = rest.parse::<f64>().ok();
        if asterisk.is_none() {
            return Err(EfError::new(
                "E_SOUND",
                format!("星标音频间隔不是数字: {}", tail),
            ));
        }
    } else if !tail.is_empty() {
        delay = tail.parse::<u64>().ok();
        if delay.is_none() {
            return Err(EfError::new(
                "E_SOUND",
                format!("音效延迟不是帧数: {}", tail),
            ));
        }
    }
    Ok(SoundRef {
        name,
        delay,
        asterisk,
    })
}

pub fn sound_to_string(s: &SoundRef) -> String {
    let tail = if let Some(a) = s.asterisk {
        format!(
            ";*{}",
            if a.fract() == 0.0 {
                format!("{}", a as u64)
            } else {
                format!("{}", a)
            }
        )
    } else if let Some(d) = s.delay {
        format!(";{}", d)
    } else {
        String::new()
    };
    format!("{{{}{}}}", s.name, tail)
}

pub fn method_to_string(m: &MethodSpec) -> String {
    match m.duration {
        Some(d) => format!("<{}={}>", m.method, d),
        None => format!("<{}>", m.method),
    }
}

pub(super) fn parse_setting_value(target: &str, raw: &str) -> EfResult<SettingValue> {
    use crate::model::SettingValueType as T;
    let v = raw.trim();
    if v.starts_with('<') && v.ends_with('>') {
        return Ok(SettingValue::method(parse_method(v)?.unwrap_or(
            MethodSpec {
                method: "default".into(),
                duration: None,
            },
        )));
    }
    if crate::formulas::is_formula(v) {
        return Ok(SettingValue {
            value_type: T::Function,
            value: serde_json::Value::String(v.to_string()),
        });
    }
    if let Ok(n) = v.parse::<i64>() {
        return Ok(SettingValue {
            value_type: T::Digit,
            value: serde_json::Value::Number(n.into()),
        });
    }
    if re_float().is_match(v) {
        if let Ok(f) = v.parse::<f64>() {
            if let Some(num) = serde_json::Number::from_f64(f) {
                return Ok(SettingValue {
                    value_type: T::Float,
                    value: serde_json::Value::Number(num),
                });
            }
        }
    }
    let _ = target;
    Ok(SettingValue::text(v))
}

fn clean_sound_name(raw: &str) -> String {
    let t = raw.trim();
    if t.len() >= 2 {
        let bytes = t.as_bytes();
        if (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\'')
            || (bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
        {
            return t[1..t.len() - 1].to_string();
        }
    }
    t.to_string()
}

struct BoxSpan {
    utf16_index: usize,
    byte_start: usize,
    byte_end: usize,
    full: String,
    name_raw: String,
    name: String,
    star: bool,
    delay: Option<u64>,
}

fn parse_trailing_sound_boxes(raw: &str) -> Vec<BoxSpan> {
    let mut boxes = Vec::new();
    let mut end = raw.trim_end().len();
    while end > 0 && raw.as_bytes()[end - 1] == b'}' {
        let Some(open) = raw[..end].rfind('{') else {
            break;
        };
        let full = &raw[open..end];
        let inner = &full[1..full.len() - 1];
        if inner.contains('}') {
            break;
        }
        let mut parts = inner.splitn(2, ';');
        let name_raw = parts.next().unwrap_or("").trim();
        let tail = parts.next().unwrap_or("").trim();
        let star = tail.starts_with('*');
        let mut delay = None;
        if !tail.is_empty() {
            if star {
                if tail.len() == 1 || tail[1..].parse::<f64>().ok().is_none_or(|x| !x.is_finite()) {
                    break;
                }
            } else {
                match tail.parse::<u64>() {
                    Ok(d) => delay = Some(d),
                    Err(_) => break,
                }
            }
        }
        boxes.push(BoxSpan {
            utf16_index: raw[..open].encode_utf16().count(),
            byte_start: open,
            byte_end: end,
            full: full.to_string(),
            name_raw: name_raw.to_string(),
            name: clean_sound_name(name_raw),
            star,
            delay,
        });
        end = raw[..open].trim_end().len();
    }
    boxes.reverse();
    boxes
}

/// `soundBox.*` 规则 op（经 `rules::dispatch` 供时间轴/素材拖入/检查器共用 `{音效;延迟}` 解析与编辑）。
pub fn sound_box_dispatch(op: &str, r: &serde_json::Value) -> Result<serde_json::Value, String> {
    use serde_json::{json, Value};
    let raw = r.get("raw").and_then(Value::as_str).unwrap_or("");
    match op {
        "soundBox.parse" => {
            let items: Vec<Value> = parse_trailing_sound_boxes(raw)
                .into_iter()
                .map(|b| {
                    json!({
                        "index": b.utf16_index,
                        "full": b.full,
                        "nameRaw": b.name_raw,
                        "name": b.name,
                        "star": b.star,
                        "delay": b.delay,
                    })
                })
                .collect();
            Ok(Value::Array(items))
        }
        "soundBox.updateDelay" => {
            let idx = r.get("tokenIndex").and_then(Value::as_u64).unwrap_or(usize::MAX as u64) as usize;
            let delay = r
                .get("delay")
                .and_then(Value::as_f64)
                .filter(|x| x.is_finite() && *x > 0.0)
                .map(|x| x.round() as u64);
            let boxes = parse_trailing_sound_boxes(raw);
            let Some(b) = boxes.get(idx) else {
                return Ok(json!(raw));
            };
            let next_box = match delay {
                Some(d) => format!("{{{};{d}}}", b.name_raw),
                None => format!("{{{}}}", b.name_raw),
            };
            Ok(json!(format!("{}{}{}", &raw[..b.byte_start], next_box, &raw[b.byte_end..])))
        }
        "soundBox.remove" => {
            let idx = r.get("tokenIndex").and_then(Value::as_u64).unwrap_or(usize::MAX as u64) as usize;
            let boxes = parse_trailing_sound_boxes(raw);
            let Some(b) = boxes.get(idx) else {
                return Ok(json!(raw));
            };
            Ok(json!(format!("{}{}", &raw[..b.byte_start], &raw[b.byte_end..])))
        }
        "soundBox.append" => {
            let name = r.get("name").and_then(Value::as_str).unwrap_or("").trim();
            if name.is_empty() || name.chars().any(|c| matches!(c, '{' | '}' | '\r' | '\n')) {
                return Ok(Value::Null);
            }
            let dedupe = r.get("dedupe").and_then(Value::as_bool).unwrap_or(false);
            let delay = r
                .get("delay")
                .and_then(Value::as_f64)
                .filter(|x| x.is_finite() && *x > 0.0)
                .map(|x| x.round() as u64);
            if dedupe {
                let want = clean_sound_name(name);
                if parse_trailing_sound_boxes(raw)
                    .iter()
                    .any(|b| b.name == want && b.delay == delay)
                {
                    return Ok(json!(raw));
                }
            }
            let body = raw.trim_end();
            let ws = &raw[body.len()..];
            let suffix = match delay {
                Some(d) => format!("{{{name};{d}}}"),
                None => format!("{{{name}}}"),
            };
            Ok(json!(format!("{body}{suffix}{ws}")))
        }
        _ => Err("不支持的内核规则操作".into()),
    }
}

#[cfg(test)]
mod sound_box_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sound_box_parse_update_remove_append() {
        let line = "[小白]:你好{SE1}{SE2;15} ";
        let parsed = sound_box_dispatch("soundBox.parse", &json!({ "raw": line })).unwrap();
        let arr = parsed.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["name"], "SE1");
        assert_eq!(arr[1]["name"], "SE2");
        assert_eq!(arr[1]["delay"], 15);
        assert_eq!(
            sound_box_dispatch("soundBox.updateDelay", &json!({ "raw": line, "tokenIndex": 0, "delay": 20 })).unwrap(),
            "[小白]:你好{SE1;20}{SE2;15} "
        );
        assert_eq!(
            sound_box_dispatch("soundBox.remove", &json!({ "raw": line, "tokenIndex": 1 })).unwrap(),
            "[小白]:你好{SE1} "
        );
        assert_eq!(
            sound_box_dispatch("soundBox.append", &json!({ "raw": line, "name": "SE2", "delay": 15, "dedupe": true })).unwrap(),
            line
        );
        assert_eq!(
            sound_box_dispatch("soundBox.append", &json!({ "raw": line, "name": "SE3", "delay": 5 })).unwrap(),
            "[小白]:你好{SE1}{SE2;15}{SE3;5} "
        );
    }
}
