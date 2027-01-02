//! 演出台「结尾还原」规划与参数化演出容器构建（纯规则，经 `rules::dispatch` 的 `perf.*` op 供前端 WASM 与原生 `/api/rules` 共用）。
//!
//! 集中维护：
//! - 某类演出结束后画面会留下什么（`restore_supports`）；
//! - 演出在时间轴上的相对位置（`restore_time_of`）；
//! - 复位指令行生成（`restore_plan`，含 `dim / 0.9`、`LENS_BACK`、`curtain.close` → `curtain.open`）；
//! - 单效果/内置预设无损包装为 `<compose>` v2 容器（`preset_container`）。

use regex::Regex;
use serde_json::{json, Value};
use std::sync::OnceLock;

const LENS_BACK: &[(&str, &str, &str)] = &[
    ("bloom", "fx.bloom", "amount"),
    ("blur", "fx.blur", "amount"),
    ("mono", "fx.mono", "amount"),
    ("speed", "fx.speed", "amount"),
    ("film", "fx.film", "amount"),
    ("scan", "fx.scan", "amount"),
    ("ca", "fx.ca", "amount"),
    ("bars", "fx.bars", "size"),
];

const EXPOSE_KEYS: &[&str] = &[
    "amount", "strength", "dur", "frames", "hold", "color", "soft", "size", "dir", "ease",
    "radius", "text", "emo",
];

fn re_inline_time() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"(?i)(?:^|[:,])\s*(?:time|时间)\s*=\s*\(\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*\)")
            .expect("valid inline time regex")
    })
}

fn re_at_prefix() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?i)^<at>\s*:").expect("valid at prefix regex"))
}

fn re_id_of() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"^<fx:([A-Za-z0-9_]+\.[A-Za-z0-9_-]+)").expect("valid fx id regex")
    })
}

fn num_val(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().filter(|x| x.is_finite()).unwrap_or(0.0),
        Some(Value::String(s)) => s
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .unwrap_or(0.0),
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

fn num_opt(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Number(n)) => n.as_f64().filter(|x| x.is_finite()),
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                t.parse::<f64>().ok().filter(|x| x.is_finite())
            }
        }
        _ => None,
    }
}

fn nz(v: Option<&Value>) -> bool {
    num_val(v).abs() > 1e-6
}

fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let rounded = (v * 1000.0).round() / 1000.0;
    if rounded == 0.0 {
        return "0".to_string();
    }
    if rounded.fract() == 0.0 && rounded.abs() < 1e15 {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded}")
    }
}

fn pair_val(v: Option<&Value>) -> String {
    let s = fmt_num(num_val(v));
    format!("({s},{s})")
}

fn pair_f64(v: f64) -> String {
    let s = fmt_num(v);
    format!("({s},{s})")
}

fn str_of(v: Option<&Value>) -> &str {
    v.and_then(Value::as_str).unwrap_or("")
}

pub fn id_of(text: &str) -> String {
    re_id_of()
        .captures(text)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .unwrap_or_default()
}

pub fn inline_time(text: &str) -> Option<(i64, i64)> {
    let c = re_inline_time().captures(text)?;
    let s = c.get(1)?.as_str().parse::<f64>().ok()?.round() as i64;
    let e = c.get(2)?.as_str().parse::<f64>().ok()?.round() as i64;
    Some((s, e))
}

fn at_time(text: &str) -> Option<(i64, i64)> {
    let t = text.trim();
    let m = re_at_prefix().find(t)?;
    inline_time(&t[m.end()..])
}

fn grade_of(v: Option<&Value>) -> String {
    let g = str_of(v).trim().to_ascii_lowercase();
    if g.is_empty() || g == "none" {
        "none".to_string()
    } else {
        g
    }
}

pub fn restore_supports(id: &str, timing: Option<&str>) -> Option<&'static str> {
    let (tag, kind) = id.split_once('.')?;
    match tag {
        "camera" => match kind {
            "reset" | "shake" | "grade" => None,
            "handheld" | "pulse" => Some("persist"),
            _ => Some("end"),
        },
        "fx" => {
            if timing != Some("persist") || matches!(kind, "clear" | "stop") {
                None
            } else {
                Some("persist")
            }
        }
        "particle" => {
            if kind == "stop" {
                None
            } else {
                Some("persist")
            }
        }
        "curtain" => {
            if kind == "close" {
                Some("end")
            } else {
                None
            }
        }
        "video" => {
            if kind == "bg" {
                Some("persist")
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn restore_time_of(frames_raw: f64, text: &str, before: &str) -> Value {
    let frames = if frames_raw.is_finite() && frames_raw > 0.0 {
        frames_raw
    } else {
        0.0
    };
    if let Some((start, end)) = at_time(before) {
        if end > start {
            return json!({
                "fixed": true,
                "start": start,
                "end": end,
                "frames": end - start,
            });
        }
    }
    if let Some((start, end)) = inline_time(text) {
        if start > 0 && end > start {
            return json!({
                "fixed": true,
                "start": start,
                "end": end,
                "frames": end - start,
            });
        }
    }
    json!({
        "fixed": false,
        "start": 0,
        "end": frames,
        "frames": frames,
    })
}

fn lens_back(prev: &Value) -> Vec<String> {
    let lens = prev.get("lens");
    let mut lines = Vec::new();
    for (key, fx, param) in LENS_BACK {
        let val = lens.and_then(|l| l.get(*key));
        if !nz(val) {
            continue;
        }
        let dir = if *key == "speed" {
            let d = lens.and_then(|l| l.get("speedDir")).and_then(Value::as_str).unwrap_or("");
            if !d.is_empty() && d != "radial" {
                format!(",dir={d}")
            } else {
                String::new()
            }
        } else {
            String::new()
        };
        lines.push(format!("<fx:{fx}>:{param}={}{dir}", pair_val(val)));
    }
    if nz(prev.get("vignette")) {
        lines.push(format!("<fx:fx.vignette>:amount={}", pair_val(prev.get("vignette"))));
    }
    if nz(prev.get("dim")) {
        let restored = num_val(prev.get("dim")) / 0.9;
        lines.push(format!("<fx:fx.dim>:amount={}", pair_f64(restored)));
    }
    lines
}

fn camera_lines(cam: &Value, span: &str) -> Vec<String> {
    let timed = |id: &str, params: &[String]| -> String {
        let mut all = Vec::with_capacity(params.len() + 1);
        if !span.is_empty() {
            all.push(span.to_string());
        }
        all.extend(params.iter().cloned());
        format!("<fx:{id}>:{}", all.join(","))
    };
    let plain = |id: &str, params: &[String]| -> String {
        format!("<fx:{id}>:{}", params.join(","))
    };
    let mut lines = Vec::new();
    let push_val = cam.get("push");
    if nz(push_val) && (num_val(push_val) - 1.0).abs() > 1e-6 {
        lines.push(timed("camera.push", &[format!("amount={}", pair_val(push_val))]));
    }
    if nz(cam.get("panX")) || nz(cam.get("panY")) {
        lines.push(timed(
            "camera.pan",
            &[
                format!("x={}", pair_val(cam.get("panX"))),
                format!("y={}", pair_val(cam.get("panY"))),
            ],
        ));
    }
    if nz(cam.get("rot")) {
        lines.push(timed("camera.rot", &[format!("angle={}", pair_val(cam.get("rot")))]));
    }
    if nz(cam.get("handheld")) {
        let mut args = vec![format!("strength={}", pair_val(cam.get("handheld")))];
        if nz(cam.get("handheldPeriod")) {
            args.push(format!("period={}", pair_val(cam.get("handheldPeriod"))));
        }
        lines.push(plain("camera.handheld", &args));
    }
    if nz(cam.get("pulse")) {
        let mut args = vec![format!("strength={}", pair_val(cam.get("pulse")))];
        if nz(cam.get("pulsePeriod")) {
            args.push(format!("period={}", pair_val(cam.get("pulsePeriod"))));
        }
        lines.push(plain("camera.pulse", &args));
    }
    let grade = grade_of(cam.get("grade"));
    if grade != "none" {
        lines.push(plain("fx.grade", &[format!("grade={grade}")]));
    }
    if lines.is_empty() {
        vec![timed("camera.reset", &[])]
    } else {
        lines
    }
}

pub fn restore_plan(r: &Value) -> Value {
    let text = str_of(r.get("text"));
    let before = str_of(r.get("before"));
    let info = r.get("info");
    let def = r.get("def").filter(|v| !v.is_null());
    let prev = r.get("prev").unwrap_or(&Value::Null);
    let info_id = info.and_then(|i| i.get("id")).and_then(Value::as_str).unwrap_or("");
    let id = if !info_id.is_empty() {
        info_id.to_string()
    } else {
        id_of(text)
    };
    let Some(def) = def else {
        return Value::Null;
    };
    let timing = def.get("timing").and_then(Value::as_str);
    let Some(when) = restore_supports(&id, timing) else {
        return Value::Null;
    };
    let frames = num_val(info.and_then(|i| i.get("frames")));
    let timed = restore_time_of(frames, text, before);
    if when == "end" {
        let end_num = num_val(timed.get("end")).max(0.0);
        let r_s = fmt_num(end_num);
        let r_plus1 = fmt_num(end_num + 1.0);
        let span = format!("time=({r_s},{r_plus1})");
        let lines = if id == "curtain.close" {
            if timed.get("fixed").and_then(Value::as_bool).unwrap_or(false) {
                let r_plus24 = fmt_num(end_num + 24.0);
                vec![format!("<fx:curtain.open>:time=({r_s},{r_plus24})")]
            } else {
                vec!["<fx:curtain.open>:time=(0,24)".to_string()]
            }
        } else {
            camera_lines(prev.get("camera").unwrap_or(&Value::Null), &span)
        };
        return json!({
            "when": when,
            "lines": lines,
            "time": timed,
        });
    }
    let Some((tag, kind)) = id.split_once('.') else {
        return Value::Null;
    };
    let lines = match tag {
        "camera" => {
            let cam = prev.get("camera");
            let (v, period) = if kind == "handheld" {
                (
                    cam.and_then(|c| c.get("handheld")),
                    cam.and_then(|c| c.get("handheldPeriod")),
                )
            } else {
                (
                    cam.and_then(|c| c.get("pulse")),
                    cam.and_then(|c| c.get("pulsePeriod")),
                )
            };
            let strength = if nz(v) { pair_val(v) } else { "(0,0)".to_string() };
            let line = format!("<fx:{id}>:strength={strength}");
            if nz(period) && nz(v) {
                vec![format!("{line},period={}", pair_val(period))]
            } else {
                vec![line]
            }
        }
        "particle" => vec!["<fx:particle.stop>:".to_string()],
        "video" => vec!["<fx:video.stop>:".to_string()],
        _ => {
            let lens = prev.get("lens");
            match kind {
                "bars" => vec![format!("<fx:fx.bars>:size={}", pair_val(lens.and_then(|l| l.get("bars"))))],
                "grade" => vec![format!("<fx:fx.grade>:grade={}", grade_of(prev.get("grade")))],
                "mask" => {
                    let mask_on = lens.and_then(|l| l.get("mask")).is_some_and(|v| match v {
                        Value::Bool(b) => *b,
                        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
                        Value::String(s) => !s.is_empty() && s != "0" && s != "false",
                        _ => false,
                    });
                    let radius = if mask_on {
                        let mr = num_val(lens.and_then(|l| l.get("maskR")));
                        if mr != 0.0 { mr } else { 420.0 }
                    } else {
                        0.0
                    };
                    vec![format!("<fx:fx.mask>:radius={}", pair_f64(radius))]
                }
                "vignette" => vec![format!("<fx:fx.vignette>:amount={}", pair_val(prev.get("vignette")))],
                "dim" => {
                    let restored = if nz(prev.get("dim")) {
                        num_val(prev.get("dim")) / 0.9
                    } else {
                        0.0
                    };
                    vec![format!("<fx:fx.dim>:amount={}", pair_f64(restored))]
                }
                _ => {
                    if def.get("group").and_then(Value::as_str) == Some("mood") {
                        let mut out = vec![format!("<fx:{id}>:amount=(0,0)")];
                        out.extend(lens_back(prev));
                        let grade = grade_of(prev.get("grade"));
                        if grade != "none" {
                            out.push(format!("<fx:fx.grade>:grade={grade}"));
                        }
                        out
                    } else {
                        vec![format!("<fx:{id}>:amount={}", pair_val(lens.and_then(|l| l.get(kind))))]
                    }
                }
            }
        }
    };
    json!({
        "when": when,
        "lines": lines,
        "time": Value::Null,
    })
}

fn pick_duration(def: Option<&Value>, params: &Value) -> i64 {
    let raw_dur = num_opt(params.get("dur")).or_else(|| num_opt(params.get("frames")));
    let base = match raw_dur.filter(|v| *v > 0.0) {
        Some(v) => v.round() as i64,
        None => match num_opt(def.and_then(|d| d.get("defaultDur"))).filter(|v| *v > 0.0) {
            Some(v) => v.round() as i64,
            None => 45,
        },
    };
    let id = def.and_then(|d| d.get("id")).and_then(Value::as_str).unwrap_or("");
    if id == "curtain.blink" {
        let hold = num_opt(params.get("hold")).unwrap_or(6.0).round().max(0.0) as i64;
        return (base * 2 + hold).max(12);
    }
    if id == "curtain.closeopen" {
        let hold = num_opt(params.get("hold")).unwrap_or(12.0).round().max(0.0) as i64;
        return (base * 2 + hold).max(16);
    }
    base.clamp(10, 600)
}

fn build_controls(layer_id: i64, def: Option<&Value>, params: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    let Some(def) = def else {
        return out;
    };
    let mut defs = Vec::new();
    if let Some(arr) = def.get("macroParams").and_then(Value::as_array) {
        defs.extend(arr.iter());
    }
    if let Some(arr) = def.get("params").and_then(Value::as_array) {
        defs.extend(arr.iter());
    }
    for p in defs {
        if out.len() >= 6 {
            break;
        }
        let Some(key) = p.get("key").and_then(Value::as_str).filter(|k| !k.is_empty()) else {
            continue;
        };
        if !EXPOSE_KEYS.contains(&key) {
            continue;
        }
        let val = params
            .get(key)
            .filter(|v| !v.is_null())
            .or_else(|| p.get("default").filter(|v| !v.is_null()))
            .cloned()
            .unwrap_or_else(|| json!(""));
        let p_type = p.get("type").and_then(Value::as_str).unwrap_or("");
        let c_type = match p_type {
            "color" => "color",
            "enum" | "select" => "select",
            "text" | "string" => "text",
            _ => "number",
        };
        let label = p
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(key);
        let mut ctrl = json!({
            "id": format!("ctrl-{key}"),
            "layer": layer_id,
            "param": key,
            "label": label,
            "type": c_type,
            "value": val,
        });
        if c_type == "number" {
            if let Some(obj) = ctrl.as_object_mut() {
                if let Some(v) = num_opt(p.get("min")) {
                    obj.insert("min".to_string(), json!(v));
                }
                if let Some(v) = num_opt(p.get("max")) {
                    obj.insert("max".to_string(), json!(v));
                }
                if let Some(v) = num_opt(p.get("step")) {
                    obj.insert("step".to_string(), json!(v));
                }
            }
        }
        if c_type == "select" {
            if let Some(opts) = p.get("options").and_then(Value::as_array) {
                if let Some(obj) = ctrl.as_object_mut() {
                    obj.insert("options".to_string(), Value::Array(opts.clone()));
                }
            }
        }
        out.push(ctrl);
    }
    out
}

pub fn preset_container(r: &Value) -> Value {
    let def = r.get("def").filter(|v| v.is_object());
    let params = r.get("params").filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}));
    let def_id = def.and_then(|d| d.get("id")).and_then(Value::as_str).unwrap_or("");
    let raw_id = str_of(r.get("id"));
    let fx_id = if !def_id.is_empty() {
        def_id.to_string()
    } else if !raw_id.is_empty() {
        raw_id.to_string()
    } else {
        "fx.flash".to_string()
    };
    let total = pick_duration(def, &params);
    let fps = match num_opt(r.get("fps")).filter(|v| *v > 0.0) {
        Some(v) => v.round() as i64,
        None => 30,
    };
    let is_act = fx_id.starts_with("act.");
    let is_title = fx_id.starts_with("text.")
        || def.and_then(|d| d.get("tag")).and_then(Value::as_str) == Some("title");
    let raw_name = str_of(r.get("name"));
    let def_name = def.and_then(|d| d.get("name")).and_then(Value::as_str).unwrap_or("");
    let title_src = if !raw_name.is_empty() {
        raw_name
    } else if !def_name.is_empty() {
        def_name
    } else {
        "参数化演出容器"
    };
    let title = title_src.trim().to_string();
    let bg_src = {
        let s = str_of(r.get("bgSrc"));
        if s.is_empty() { "bg:street" } else { s }
    };
    let char_src = {
        let s = str_of(r.get("charSrc"));
        if s.is_empty() { "bai-normal" } else { s }
    };

    let mut layers = Vec::new();
    let mut next_id: i64 = 1;
    let bg_id = next_id;
    next_id += 1;
    layers.push(json!({
        "id": bg_id,
        "uid": format!("slot-bg-{bg_id}"),
        "name": "背景容器",
        "type": "场景",
        "src": bg_src,
        "slot": "background",
        "a": 0,
        "b": total,
        "p": {},
        "keys": [{ "t": 0, "x": 960, "y": 540, "s": 100, "r": 0, "o": 100, "e": "平滑" }],
    }));

    let mut target_id = bg_id;
    if is_act {
        target_id = next_id;
        next_id += 1;
        layers.push(json!({
            "id": target_id,
            "uid": format!("slot-char-{target_id}"),
            "name": "角色容器",
            "type": "角色",
            "src": char_src,
            "slot": "current_diff",
            "a": 0,
            "b": total,
            "p": {},
            "keys": [
                { "t": 0, "x": 960, "y": 580, "s": 100, "r": 0, "o": 100, "e": "平滑" },
                { "t": (total - 1).max(0), "x": 960, "y": 580, "s": 100, "r": 0, "o": 100, "e": "平滑" },
            ],
        }));
    }

    let fx_layer_id = next_id;
    let src_text = if is_title {
        let t = str_of(params.get("text"));
        if t.is_empty() { "在这里输入文字" } else { t }
    } else {
        ""
    };
    let y_val = if is_title {
        let y = num_val(params.get("y"));
        if y != 0.0 { y } else { 540.0 }
    } else {
        540.0
    };
    layers.push(json!({
        "id": fx_layer_id,
        "uid": format!("fx-{fx_layer_id}"),
        "name": title,
        "type": if is_title { "文字" } else { "效果" },
        "src": src_text,
        "fx": fx_id,
        "target": if is_act { target_id } else { 0 },
        "a": 0,
        "b": total,
        "p": params,
        "keys": [{ "t": 0, "x": 960, "y": y_val, "s": 100, "r": 0, "o": 100, "e": "平滑" }],
    }));

    let doc_id_suffix: String = fx_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '-' })
        .collect();
    let head_len = (total / 4).min(8);
    let tail_len = (total / 4).min(8);
    json!({
        "version": 2,
        "schemaVersion": 2,
        "docId": format!("container-{doc_id_suffix}"),
        "name": title,
        "fps": fps,
        "avoid": false,
        "layers": layers,
        "controls": build_controls(fx_layer_id, def, &params),
        "regions": {
            "head": head_len,
            "tail": tail_len,
            "mode": "stretch",
        },
    })
}

/// `perf.*` 规则 op（经 `rules::dispatch` 同时提供给浏览器 WASM 与原生 `/api/rules`）。
pub fn dispatch(op: &str, r: &Value) -> Result<Value, String> {
    match op {
        "perf.restoreIdOf" => Ok(json!(id_of(str_of(r.get("text"))))),
        "perf.restoreInlineTime" => Ok(match inline_time(str_of(r.get("text"))) {
            Some((start, end)) => json!({ "start": start, "end": end }),
            None => Value::Null,
        }),
        "perf.restoreSupports" => {
            let def = r.get("def").filter(|v| !v.is_null());
            let Some(def) = def else {
                return Ok(Value::Null);
            };
            let id = str_of(r.get("id"));
            let timing = def.get("timing").and_then(Value::as_str);
            Ok(match restore_supports(id, timing) {
                Some(w) => json!(w),
                None => Value::Null,
            })
        }
        "perf.restoreTimeOf" => {
            let frames = num_val(r.get("info").and_then(|i| i.get("frames")));
            Ok(restore_time_of(frames, str_of(r.get("text")), str_of(r.get("before"))))
        }
        "perf.restorePlan" => Ok(restore_plan(r)),
        "perf.presetContainer" => Ok(preset_container(r)),
        _ => Err("不支持的内核规则操作".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_supports_and_dim_roundtrip() {
        assert_eq!(restore_supports("curtain.close", Some("timed")), Some("end"));
        assert_eq!(restore_supports("camera.shake", Some("timed")), None);
        assert_eq!(restore_supports("camera.handheld", Some("persist")), Some("persist"));
        assert_eq!(restore_supports("fx.dim", Some("persist")), Some("persist"));
        assert_eq!(restore_supports("fx.flash", Some("timed")), None);
        let p = restore_plan(&json!({
            "def": { "id": "fx.dim", "timing": "persist", "group": "lens" },
            "info": { "id": "fx.dim", "frames": 0 },
            "text": "<fx:fx.dim>:amount=(0.5,0.5)",
            "before": "",
            "prev": { "dim": 0.45 },
        }));
        assert_eq!(p["when"], "persist");
        assert_eq!(p["lines"], json!(["<fx:fx.dim>:amount=(0.5,0.5)"]));
    }

    #[test]
    fn restore_curtain_and_mood_lines() {
        let cur = restore_plan(&json!({
            "def": { "id": "curtain.close", "timing": "timed", "group": "curtain" },
            "info": { "id": "curtain.close", "frames": 24 },
            "text": "<fx:curtain.close>:time=(10,34)",
            "before": "",
            "prev": {},
        }));
        assert_eq!(cur["lines"], json!(["<fx:curtain.open>:time=(34,58)"]));
        let mood = restore_plan(&json!({
            "def": { "id": "fx.dream", "timing": "persist", "group": "mood" },
            "info": { "id": "fx.dream", "frames": 0 },
            "text": "<fx:fx.dream>:amount=(1,1)",
            "before": "",
            "prev": { "lens": { "speed": 0.4, "speedDir": "linear" }, "grade": "warm" },
        }));
        assert_eq!(
            mood["lines"],
            json!([
                "<fx:fx.dream>:amount=(0,0)",
                "<fx:fx.speed>:amount=(0.4,0.4),dir=linear",
                "<fx:fx.grade>:grade=warm"
            ])
        );
    }

    #[test]
    fn preset_container_act_and_title() {
        let act = preset_container(&json!({
            "id": "act.jump",
            "def": {
                "id": "act.jump",
                "name": "跳一下",
                "defaultDur": 20,
                "params": [{ "key": "amount", "name": "强度", "type": "number", "default": 1, "min": 0, "max": 2, "step": 0.1 }],
            },
            "params": { "amount": 1.5 },
            "fps": 30,
        }));
        assert_eq!(act["layers"].as_array().unwrap().len(), 3);
        assert_eq!(act["layers"][2]["target"], 2);
        assert_eq!(act["controls"][0]["value"], 1.5);
        assert_eq!(act["docId"], "container-act-jump");
    }
}
