//! 演出台「录制关键帧」与自动精简（v0.2.1，1:1 对齐 Web `composer-keyframes.js` + `scene-prop-tracks.js`）。
//!
//! - 录制打点写入标准逐属性轨道 `curve_json.extra.animTracks`：
//!   `x/y/s/r/o` 各自 `{ keys: [{ t, v, e, kid, slopeIn?, slopeOut? }] }`；
//!   `x/y` 在原生内部为相对画面中心偏移（`compose_persist` 写出时转回 Web 绝对画布坐标）。
//! - `t` 为 30fps 帧号，`e` 为中文缓动名（平滑/匀速/加速/减速/急停/弹跳/保持），与 Web/内核一致。
//! - 停止录制时按 Web `recThin` 算法逐个试删内部关键帧：首尾永远保留；删后按同一插值器
//!   在 7 个等距采样点比较误差（位置 3px，缩放/旋转/不透明度 2 单位）；先试原缓动，
//!   再试「匀速」，匀速直线会被合并为两键。
//! - 与 `ae_graph_editor.rs` 的曲线读写共享同一轨道结构，与属性面板秒表双向同步。

use super::composer_model::{CompLocal, StageLayer};
use crate::ae_graph_editor::{eval_keyframes, keys_of_target, KeyTarget, Keyframe};
use mw_ui_core::state::{AppState, ToastLevel};
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicU64, Ordering};

/// 演出台关键帧轨统一使用 30fps（与 `compose_persist::FPS` 一致）。
pub const FPS: f32 = 30.0;

pub const TRACK_PROPS: [&str; 5] = ["x", "y", "s", "r", "o"];

static KID_SEQ: AtomicU64 = AtomicU64::new(1);

fn gen_kid() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = KID_SEQ.fetch_add(1, Ordering::Relaxed);
    // 与 Web `key-<uuid>` 同风格：`key-<hex>`，不依赖外部随机库。
    format!("key-{:x}{:x}", nanos as u64, seq)
}

/// 与 Web `Math` 数值读取同语义的容错转换（兼容数字、数字字符串）。
fn num_like_js(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Null) | None => 0.0,
        Some(Value::Bool(b)) => if *b { 1.0 } else { 0.0 },
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.trim().parse::<f64>().unwrap_or(0.0),
        _ => f64::NAN,
    }
}

/// 普通缓动：存储使用中文名；空值按「平滑」。
fn ease_or_default(e: Option<&str>) -> String {
    let s = e.unwrap_or("").trim();
    if s.is_empty() { "平滑".to_string() } else { s.to_string() }
}

fn parse_track_keys(arr: &[Value]) -> Vec<Keyframe> {
    let mut out: Vec<Keyframe> = arr.iter().filter_map(|k| {
        let t = num_like_js(k.get("t"));
        if !t.is_finite() { return None; }
        let v = num_like_js(k.get("v"));
        let e = ease_or_default(k.get("e").and_then(Value::as_str));
        let si = k.get("slopeIn").and_then(Value::as_f64).filter(|x| x.is_finite());
        let so = k.get("slopeOut").and_then(Value::as_f64).filter(|x| x.is_finite());
        Some(Keyframe { t, v, e, slope_in: si, slope_out: so, is_track: true })
    }).collect();
    out.sort_by(|a, b| a.t.total_cmp(&b.t));
    out
}

fn track_root<'a>(curve: &'a Value, prop: &str) -> Option<&'a Vec<Value>> {
    let roots = [curve.get("extra").and_then(|e| e.get("animTracks")), curve.get("animTracks")];
    for r in roots.into_iter().flatten() {
        if let Some(arr) = r.get(prop).and_then(|t| t.get("keys")).and_then(Value::as_array) {
            if !arr.is_empty() {
                return Some(arr);
            }
        }
    }
    None
}

fn ensure_tracks_root_mut(curve: &mut Value) -> &mut Map<String, Value> {
    if !curve.is_object() {
        *curve = json!({"p": {}});
    }
    if curve.get("animTracks").map(|v| v.is_object()).unwrap_or(false) && curve.get("extra").is_none() {
        return curve.get_mut("animTracks").unwrap().as_object_mut().unwrap();
    }
    let obj = curve.as_object_mut().unwrap();
    if !obj.get("extra").map(|v| v.is_object()).unwrap_or(false) {
        obj.insert("extra".into(), json!({}));
    }
    let extra = obj.get_mut("extra").unwrap().as_object_mut().unwrap();
    if !extra.get("animTracks").map(|v| v.is_object()).unwrap_or(false) {
        extra.insert("animTracks".into(), json!({}));
    }
    extra.get_mut("animTracks").unwrap().as_object_mut().unwrap()
}

fn track_slot_mut<'a>(curve: &'a mut Value, prop: &str) -> &'a mut Map<String, Value> {
    let tracks = ensure_tracks_root_mut(curve);
    if !tracks.get(prop).map(|v| v.is_object()).unwrap_or(false) {
        tracks.insert(prop.to_string(), json!({"keys": []}));
    }
    let slot = tracks.get_mut(prop).unwrap().as_object_mut().unwrap();
    if !slot.get("keys").map(|v| v.is_array()).unwrap_or(false) {
        slot.insert("keys".into(), json!([]));
    }
    slot
}

fn remove_track_entry(curve: &mut Value, prop: &str) {
    let mut emptied_anim = false;
    if let Some(extra) = curve.get_mut("extra").and_then(|e| e.as_object_mut()) {
        let mut remove_anim = false;
        if let Some(at) = extra.get_mut("animTracks").and_then(|v| v.as_object_mut()) {
            at.remove(prop);
            remove_anim = at.is_empty();
        }
        if remove_anim {
            extra.remove("animTracks");
        }
        if extra.is_empty() {
            emptied_anim = true;
        }
    }
    if let Some(at) = curve.get_mut("animTracks").and_then(|v| v.as_object_mut()) {
        at.remove(prop);
    }
    if emptied_anim {
        if let Some(obj) = curve.as_object_mut() {
            obj.remove("extra");
        }
    }
}

/// 当前是否已有某属性的独立轨道（与 Web `PT.has` 一致：keys 非空才算）。
pub fn track_has(layer: &StageLayer, prop: &str) -> bool {
    track_root(&layer.curve_json, prop).is_some()
}

/// 当前图层是否有任意逐属性轨道。
pub fn has_any_track(layer: &StageLayer) -> bool {
    TRACK_PROPS.iter().any(|p| track_has(layer, p))
}

/// 读取某属性轨道的关键帧帧号（升序）。
pub fn track_key_frames(layer: &StageLayer, prop: &str) -> Vec<f64> {
    let Some(arr) = track_root(&layer.curve_json, prop) else { return Vec::new() };
    let mut v: Vec<f64> = arr.iter().map(|k| num_like_js(k.get("t"))).filter(|t| t.is_finite()).collect();
    v.sort_by(|a, b| a.total_cmp(b));
    v
}

/// 读取某属性轨道的关键帧时间（秒）。
pub fn track_key_times(layer: &StageLayer, prop: &str) -> Vec<f32> {
    track_key_frames(layer, prop).into_iter().map(|f| (f / FPS as f64) as f32).collect()
}

/// 图层全部轨道关键帧帧号（去重升序），供时间轴画菱形。
pub fn all_key_frames(layer: &StageLayer) -> Vec<f64> {
    let mut set: Vec<f64> = Vec::new();
    for p in TRACK_PROPS {
        for f in track_key_frames(layer, p) {
            let rf = f.round();
            if !set.iter().any(|x| (*x - rf).abs() < 0.5) {
                set.push(rf);
            }
        }
    }
    set.sort_by(|a, b| a.total_cmp(b));
    set
}

/// 把图层开始/结束秒换算成轨道帧范围，并把实时帧夹到 `[a, b-1]`（对齐 Web `here(l)`）。
pub fn frame_at_layer(layer: &StageLayer, time_sec: f32, fps: f32) -> i64 {
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { FPS };
    let a = (layer.start.max(0.0) * fps).round() as i64;
    let b = (layer.end.max(layer.start) * fps).round() as i64;
    let t = (time_sec.max(0.0) * fps).round() as i64;
    if b > a { t.clamp(a, b - 1) } else { t.max(0) }
}

fn static_prop_value(layer: &StageLayer, prop: &str) -> f64 {
    match prop {
        "x" => layer.x as f64,
        "y" => layer.y as f64,
        "s" => layer.scale as f64 * 100.0,
        "r" => layer.rot as f64,
        "o" => layer.opacity as f64,
        _ => 0.0,
    }
}

fn set_static_prop_value(layer: &mut StageLayer, prop: &str, v: f64) {
    if !v.is_finite() { return; }
    match prop {
        "x" => layer.x = v as f32,
        "y" => layer.y = v as f32,
        "s" => layer.scale = (v / 100.0) as f32,
        "r" => layer.rot = v as f32,
        "o" => layer.opacity = v as f32,
        _ => {}
    }
}

/// 读取属性在指定时间（秒）的值：轨道优先，其次旧联合关键帧（x/y 绝对坐标换算成偏移），最后静态值。
pub fn current_prop_value(layer: &StageLayer, prop: &str, time_sec: f32, fps: f32) -> f64 {
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { FPS };
    let t = (time_sec.max(0.0) as f64) * fps as f64;
    if let Some(arr) = track_root(&layer.curve_json, prop) {
        let ks = parse_track_keys(arr);
        if !ks.is_empty() {
            return eval_keyframes(&ks, t);
        }
    }
    // 旧联合关键帧（没有独立轨道时）：读出来做坐标换算。
    let legacy = keys_of_target(&layer.curve_json, &KeyTarget::prop(prop));
    let legacy: Vec<Keyframe> = legacy.into_iter().filter(|k| !k.is_track).collect();
    if !legacy.is_empty() {
        let mut v = eval_keyframes(&legacy, t);
        if prop == "x" { v -= 960.0; } else if prop == "y" { v -= 540.0; }
        if v.is_finite() { return v; }
    }
    static_prop_value(layer, prop)
}

/// 按当前播放头把轨道值写回图层静态字段与 `curve_json.p`（让属性面板与预览同步）。
pub fn sync_static_pose_from_tracks(layer: &mut StageLayer, time_sec: f32, fps: f32) {
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { FPS };
    let mut vals: Vec<(&str, f64)> = Vec::new();
    for prop in TRACK_PROPS {
        if let Some(arr) = track_root(&layer.curve_json, prop) {
            let ks = parse_track_keys(arr);
            if !ks.is_empty() {
                let v = eval_keyframes(&ks, time_sec.max(0.0) as f64 * fps as f64);
                if v.is_finite() { vals.push((prop, v)); }
            }
        }
    }
    if vals.is_empty() { return; }
    if !layer.curve_json.is_object() { layer.curve_json = json!({"p": {}}); }
    if !layer.curve_json.get("p").map(|v| v.is_object()).unwrap_or(false) {
        layer.curve_json["p"] = json!({});
    }
    for (prop, v) in vals {
        set_static_prop_value(layer, prop, v);
        layer.curve_json["p"][prop] = json!(v);
    }
}

fn update_legacy_col(layer: &mut StageLayer, col: usize, abs_v: f64) {
    for field in ["keys", "关键帧"] {
        if let Some(arr) = layer.curve_json.get_mut(field).and_then(Value::as_array_mut) {
            for row in arr.iter_mut() {
                if let Some(r) = row.as_array_mut() {
                    if r.len() <= col { r.resize(col + 1, json!(0)); }
                    r[col] = json!(abs_v);
                } else if let Some(o) = row.as_object_mut() {
                    let key = match col { 1 => "x", 2 => "y", 3 => "s", 4 => "r", 5 => "o", _ => continue };
                    o.insert(key.into(), json!(abs_v));
                }
            }
        }
    }
}

/// 写入/覆盖某属性轨道在指定帧的关键帧（同帧覆盖值，保留原 kid/slope 等扩展字段）。
pub fn set_track_key_at(layer: &mut StageLayer, prop: &str, frame: i64, value: f64, ease: Option<&str>) -> bool {
    if !value.is_finite() || prop.is_empty() { return false; }
    let frame = frame.max(0);
    let slot = track_slot_mut(&mut layer.curve_json, prop);
    let keys = slot.get_mut("keys").unwrap().as_array_mut().unwrap();
    if let Some(k) = keys.iter_mut().find(|k| num_like_js(k.get("t")).round() as i64 == frame) {
        k["v"] = json!(value);
        if let Some(e) = ease {
            k["e"] = json!(ease_or_default(Some(e)));
        }
        if !k.get("kid").and_then(Value::as_str).map(|s| !s.is_empty()).unwrap_or(false) {
            k["kid"] = json!(gen_kid());
        }
        return true;
    }
    if keys.len() >= 4096 { return false; }
    let e = ease.map(|x| ease_or_default(Some(x)))
        .or_else(|| keys.last().and_then(|k| k.get("e")).and_then(Value::as_str).map(|x| ease_or_default(Some(x))))
        .unwrap_or_else(|| "平滑".to_string());
    let mut obj = Map::new();
    obj.insert("t".into(), json!(frame));
    obj.insert("v".into(), json!(value));
    obj.insert("e".into(), json!(e));
    obj.insert("kid".into(), json!(gen_kid()));
    keys.push(Value::Object(obj));
    keys.sort_by(|a, b| num_like_js(a.get("t")).total_cmp(&num_like_js(b.get("t"))));
    true
}

fn track_entry_has_frame(curve: &Value, prop: &str, frame: i64) -> bool {
    track_root(curve, prop).map(|arr| arr.iter().any(|k| num_like_js(k.get("t")).round() as i64 == frame)).unwrap_or(false)
}

fn remove_key_at_frame(curve: &mut Value, prop: &str, frame: i64) -> bool {
    let mut removed = false;
    if let Some(arr) = curve.get_mut("extra").and_then(|e| e.get_mut("animTracks")).and_then(|a| a.get_mut(prop)).and_then(|t| t.get_mut("keys")).and_then(Value::as_array_mut) {
        let before = arr.len();
        arr.retain(|k| num_like_js(k.get("t")).round() as i64 != frame);
        if arr.len() != before { removed = true; }
    }
    if let Some(arr) = curve.get_mut("animTracks").and_then(|a| a.get_mut(prop)).and_then(|t| t.get_mut("keys")).and_then(Value::as_array_mut) {
        let before = arr.len();
        arr.retain(|k| num_like_js(k.get("t")).round() as i64 != frame);
        if arr.len() != before { removed = true; }
    }
    removed
}

/// 秒表从关到开：把旧联合关键帧换算成独立轨道（保留原动作）；没有旧动作就在当前帧记当前值。
/// 对齐 Web `timeline-props.js::seed`。
pub fn seed_prop(layer: &mut StageLayer, prop: &str, time_sec: f32, fps: f32) {
    if track_has(layer, prop) { return; }
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { FPS };
    let frame = frame_at_layer(layer, time_sec, fps);
    // 旧联合关键帧（仅在无轨道时返回 legacy）
    let legacy: Vec<Keyframe> = keys_of_target(&layer.curve_json, &KeyTarget::prop(prop))
        .into_iter()
        .filter(|k| !k.is_track)
        .collect();
    let mut seeded: Vec<Value> = Vec::new();
    if legacy.len() > 1 {
        for k in legacy {
            let mut v = k.v;
            if prop == "x" { v -= 960.0; } else if prop == "y" { v -= 540.0; }
            if !v.is_finite() { continue; }
            if seeded.len() >= 4096 { break; }
            seeded.push(json!({
                "t": k.t.round() as i64, "v": v, "e": ease_or_default(Some(&k.e)), "kid": gen_kid(),
            }));
        }
    }
    if seeded.is_empty() {
        let v = current_prop_value(layer, prop, frame as f32 / fps, fps);
        seeded.push(json!({
            "t": frame, "v": v, "e": "平滑", "kid": gen_kid(),
        }));
    }
    seeded.sort_by(|a, b| num_like_js(a.get("t")).total_cmp(&num_like_js(b.get("t"))));
    let slot = track_slot_mut(&mut layer.curve_json, prop);
    slot.insert("keys".into(), Value::Array(seeded));
}

/// 秒表从开到关：删除独立轨道，把当前帧的值写回静态属性与旧联合关键帧（不再带动画）。
pub fn freeze_prop(layer: &mut StageLayer, prop: &str, time_sec: f32, fps: f32) {
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { FPS };
    let val = current_prop_value(layer, prop, time_sec, fps);
    remove_track_entry(&mut layer.curve_json, prop);
    if val.is_finite() {
        set_static_prop_value(layer, prop, val);
        if !layer.curve_json.is_object() { layer.curve_json = json!({"p": {}}); }
        if !layer.curve_json.get("p").map(|v| v.is_object()).unwrap_or(false) {
            layer.curve_json["p"] = json!({});
        }
        match prop {
            "x" => { layer.curve_json["p"]["x"] = json!(val); update_legacy_col(layer, 1, val + 960.0); }
            "y" => { layer.curve_json["p"]["y"] = json!(val); update_legacy_col(layer, 2, val + 540.0); }
            "s" => { layer.curve_json["p"]["s"] = json!(val); update_legacy_col(layer, 3, val); }
            "r" => { layer.curve_json["p"]["r"] = json!(val); update_legacy_col(layer, 4, val); }
            "o" => { layer.curve_json["p"]["o"] = json!(val); update_legacy_col(layer, 5, val); }
            _ => {}
        }
    }
    sync_legacy_prop(layer, prop);
}

/// 时间轴秒表对应的属性开关是否已动画；维护 `props_anim` / `prop_keys`（遗留字段）同步。
pub fn sync_legacy_prop(layer: &mut StageLayer, prop: &str) {
    let Some(idx) = ["x", "y", "s", "r"].iter().position(|p| *p == prop) else { return; };
    if let Some(arr) = track_root(&layer.curve_json, prop) {
        let times: Vec<f32> = arr.iter().map(|k| (num_like_js(k.get("t")) / FPS as f64) as f32).collect();
        layer.props_anim[idx] = !times.is_empty();
        layer.prop_keys[idx] = times;
    } else {
        layer.props_anim[idx] = false;
        layer.prop_keys[idx].clear();
    }
}

/// 在当前帧添加/移除关键帧（属性面板菱形按钮）。返回操作后该帧是否存在关键帧。
pub fn toggle_key_at(layer: &mut StageLayer, prop: &str, time_sec: f32, fps: f32) -> bool {
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { FPS };
    let frame = frame_at_layer(layer, time_sec, fps);
    if !track_has(layer, prop) {
        seed_prop(layer, prop, time_sec, fps);
        let has = track_entry_has_frame(&layer.curve_json, prop, frame);
        sync_legacy_prop(layer, prop);
        return has;
    }
    if track_entry_has_frame(&layer.curve_json, prop, frame) {
        remove_key_at_frame(&mut layer.curve_json, prop, frame);
        let empty = track_root(&layer.curve_json, prop).is_none();
        if empty { remove_track_entry(&mut layer.curve_json, prop); }
        sync_legacy_prop(layer, prop);
        false
    } else {
        let v = current_prop_value(layer, prop, time_sec, fps);
        set_track_key_at(layer, prop, frame, v, None);
        sync_legacy_prop(layer, prop);
        true
    }
}

/// 录制打点：把图层指定属性在实时帧写成逐属性关键帧；同帧重复写入自动合并。
/// 返回 (实际写入帧号)。锁定图层忽略。
pub fn rec_key(layer: &mut StageLayer, prop: &str, value: f64, time_sec: f32, fps: f32) -> Option<i64> {
    if layer.lock || !value.is_finite() || layer.curve_json.is_null() { return None; }
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { FPS };
    let frame = frame_at_layer(layer, time_sec, fps);
    if !track_has(layer, prop) {
        seed_prop(layer, prop, frame as f32 / fps, fps);
    }
    if set_track_key_at(layer, prop, frame, value, None) {
        sync_legacy_prop(layer, prop);
        Some(frame)
    } else {
        None
    }
}

/// 录制打点（多属性）：x/y 一起按实时帧写入。
pub fn rec_key_many(layer: &mut StageLayer, values: &[(&str, f64)], time_sec: f32, fps: f32) -> Vec<(String, i64)> {
    let mut out = Vec::new();
    if layer.lock { return out; }
    for (prop, v) in values {
        if let Some(f) = rec_key(layer, prop, *v, time_sec, fps) {
            out.push(((*prop).to_string(), f));
        }
    }
    out
}

/// 容差（与 Web `TOL={x:3,y:3,s:2,r:2,o:2}` 一致）。
pub fn tol_for(prop: &str) -> f64 {
    match prop {
        "x" | "y" => 3.0,
        "s" | "r" | "o" => 2.0,
        _ => 0.0,
    }
}

fn eval_json_keys(keys: &[Value], t: f64) -> f64 {
    let ks = parse_track_keys(keys);
    eval_keyframes(&ks, t)
}

/// 自动精简核心（严格对齐 Web `recThin`）：逐个试删内部键；删后按原缓动或「匀速」在
/// 7 个等距采样点比较误差，全部 ≤ `tol` 才真删；首尾键永远保留。
pub fn thin_keys_json(keys: &mut Vec<Value>, tol: f64) -> usize {
    if keys.len() < 3 || !(tol >= 0.0) { return 0; }
    let mut removed = 0usize;
    let mut progress = true;
    while progress {
        progress = false;
        let mut i = 1usize;
        while i + 1 < keys.len() {
            let a_t = num_like_js(keys[i - 1].get("t"));
            let c_t = num_like_js(keys[i + 1].get("t"));
            if !a_t.is_finite() || !c_t.is_finite() || c_t <= a_t {
                i += 1;
                continue;
            }
            let old_e = ease_or_default(keys[i - 1].get("e").and_then(Value::as_str));
            let mut done = false;
            for mode in [old_e.clone(), "匀速".to_string()] {
                keys[i - 1]["e"] = json!(mode);
                let mut ok = true;
                let keep: Vec<Value> = keys.iter().enumerate().filter(|(idx, _)| *idx != i).map(|(_, k)| k.clone()).collect();
                for s in 1..=7 {
                    let t = (a_t + (c_t - a_t) * s as f64 / 8.0).round();
                    let diff = (eval_json_keys(keys, t) - eval_json_keys(&keep, t)).abs();
                    if !(diff <= tol) {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    keys.remove(i);
                    removed += 1;
                    done = true;
                    progress = true;
                    break;
                }
            }
            if !done {
                keys[i - 1]["e"] = json!(old_e);
            }
            if progress { break; }
            i += 1;
        }
    }
    removed
}

/// 精简指定属性轨道；返回删除的关键帧数。
pub fn thin_prop(layer: &mut StageLayer, prop: &str) -> usize {
    let tol = tol_for(prop);
    let Some(arr) = layer.curve_json.get_mut("extra").and_then(|e| e.get_mut("animTracks")).and_then(|a| a.get_mut(prop)).and_then(|t| t.get_mut("keys")).and_then(Value::as_array_mut) else {
        // 兼容顶层 animTracks
        let Some(arr) = layer.curve_json.get_mut("animTracks").and_then(|a| a.get_mut(prop)).and_then(|t| t.get_mut("keys")).and_then(Value::as_array_mut) else {
            return 0;
        };
        return thin_keys_json(arr, tol);
    };
    thin_keys_json(arr, tol)
}

/// 精简图层全部 5 条变换轨道（对齐 Web recEnd 对 touched 图层遍历 PT.TRANSFORM）。
pub fn thin_layer(layer: &mut StageLayer) -> usize {
    let mut removed = 0usize;
    for prop in TRACK_PROPS {
        removed += thin_prop(layer, prop);
        if track_has(layer, prop) {
            sync_legacy_prop(layer, prop);
        }
    }
    removed
}

/// 开始录制（对齐 Web `recBegin`）：关循环、从当前帧开始播放；锁定/无图层仅提示。
pub fn begin_rec(local: &mut CompLocal, st: &mut AppState) {
    if local.layers.is_empty() {
        st.toast(ToastLevel::Warn, "先在演出台编辑页载入草稿，再录制关键帧");
        return;
    }
    if local.rec.is_some() {
        end_rec(local, st);
        return;
    }
    let dur = super::composer_model::duration_sec(&local.comp_dur);
    let last_frame = (dur * FPS).round().max(1.0);
    let last_sec = (last_frame - 1.0) / FPS;
    if local.head_sec >= last_sec - 0.0001 {
        local.head_sec = 0.0;
    }
    local.loop_play = false;
    local.rec = Some(super::composer_model::RecState::default());
    local.last_sec = -1.0;
    st.playing = true;
    st.toast(
        ToastLevel::Success,
        "录制中：直接在预览窗口拖动元件，位置/缩放/旋转会随播放头写入关键帧；播放结束或再点一次自动保存并精简",
    );
}

/// 停止录制并自动精简（对齐 Web `recEnd`）：返回 (精简前点数, 精简后点数, 图层数)。
pub fn end_rec(local: &mut CompLocal, st: &mut AppState) -> (usize, usize, usize) {
    let Some(rec) = local.rec.take() else { return (0, 0, 0); };
    st.playing = false;
    local.last_sec = -1.0;
    let before = rec.uniq.len();
    let mut removed = 0usize;
    for lid in &rec.touched {
        if let Some(layer) = local.layers.iter_mut().find(|l| l.id == *lid) {
            removed += thin_layer(layer);
            // 精简后再同步一次遗留秒表标记（保证时间轴/属性面板显示一致）
            for prop in ["x", "y", "s", "r"] {
                sync_legacy_prop(layer, prop);
            }
        }
    }
    let after = before.saturating_sub(removed);
    let touched = rec.touched.len();
    local.dirty = local.dirty || before > 0;
    let (level, msg) = if after < before {
        (ToastLevel::Success, format!("录制完成：捕捉 {} 点自动精简为 {} 个关键帧（{} 个图层），效果不变", before, after, touched))
    } else if before > 0 {
        (ToastLevel::Success, format!("录制完成：{} 个关键帧写入 {} 个图层", after, touched))
    } else {
        (ToastLevel::Warn, "录制已停止：没有捕捉到元件操作".to_string())
    };
    st.toast(level, &msg);
    (before, after, touched)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::composer::composer_model::StageLayer;

    fn role_layer() -> StageLayer {
        let mut l = StageLayer::scene_container();
        l.id = 2;
        l.kind = "角色".into();
        l.name = "小白".into();
        l.start = 0.0;
        l.end = 5.0;
        l.x = 10.0;
        l.y = -20.0;
        l
    }

    fn linear_keys(n: i64, x0: f64, x1: f64, y0: f64, y1: f64) -> Vec<Value> {
        (0..n).map(|i| {
            let t = 1 + i * 3;
            let p = i as f64 / (n - 1) as f64;
            json!({"t": t, "v": x0 + (x1 - x0) * p, "e": "平滑", "kid": format!("k{}", i)})
        }).collect()
    }

    fn key(t: i64, v: f64, e: &str) -> Value {
        json!({"t": t, "v": v, "e": e, "kid": format!("k{}", t)})
    }

    #[test]
    fn thin_merges_uniform_line_to_two_keys_and_keeps_endpoints() {
        // 真实录制点距（每 3 帧约 20px）：容差 3 内可把整段直线合并为匀速首尾 2 键
        let mut ks = linear_keys(12, 100.0, 320.0, 0.0, 0.0);
        let before = ks.len();
        let removed = thin_keys_json(&mut ks, 3.0);
        assert_eq!(before - removed, 2, "匀速直线 12 点应精简为首尾 2 键");
        assert_eq!(removed, 10);
        assert_eq!(ks.len(), 2);
        assert_eq!(ks[0]["t"], json!(1));
        assert_eq!(ks[1]["t"], json!(34));
        assert_eq!(ks[0]["e"], json!("匀速"), "合并后缓动应为匀速");
    }

    #[test]
    fn thin_keeps_middle_key_when_curve_exceeds_tolerance() {
        // 0→100→0 的峰谷：删中点误差约 50 > 3，必须保留
        let mut ks = vec![key(0, 0.0, "平滑"), key(15, 100.0, "平滑"), key(30, 0.0, "平滑")];
        let removed = thin_keys_json(&mut ks, 3.0);
        assert_eq!(removed, 0);
        assert_eq!(ks.len(), 3);
        // 首尾永远保留
        assert_eq!(ks.first().unwrap()["t"], json!(0));
        assert_eq!(ks.last().unwrap()["t"], json!(30));
    }

    #[test]
    fn thin_respects_tolerance_and_never_drops_endpoints_for_small_wiggle() {
        // 小幅抖动 ±1，在缩放/旋转容差 2 内应能删掉内部键
        let mut ks = vec![key(0, 100.0, "平滑"), key(5, 101.2, "平滑"), key(10, 99.4, "平滑"), key(15, 100.0, "平滑")];
        let removed = thin_keys_json(&mut ks, 2.0);
        assert!(removed >= 1, "容差 2 内的小抖动应至少删掉一个内部键");
        assert_eq!(ks.first().unwrap()["t"], json!(0));
        assert_eq!(ks.last().unwrap()["t"], json!(15));
    }

    #[test]
    fn rec_key_writes_track_per_property_and_clamps_to_layer_range() {
        let mut l = role_layer();
        let t0 = crate::ae_graph_editor::eval_curve(&l.curve_json, &KeyTarget::prop("x"), 0.0);
        assert_eq!(t0, 0.0, "初始无轨道");
        let f1 = rec_key(&mut l, "x", 120.0, 0.5, FPS);
        let f2 = rec_key(&mut l, "x", 220.0, 0.5, FPS);
        assert_eq!(f1, Some(15));
        assert_eq!(f2, Some(15), "同一帧重复写入应合并");
        let arr = track_root(&l.curve_json, "x").unwrap();
        assert_eq!(arr.len(), 1, "同帧覆盖只保留一个键");
        assert_eq!(arr[0]["v"], json!(220.0));
        assert!(arr[0].get("kid").and_then(Value::as_str).map(|s| s.starts_with("key-")).unwrap_or(false), "录制键应带 Web 兼容 kid");
        // 超出图层 out 点的时间应夹到 b-1 = 149 帧
        rec_key(&mut l, "x", 300.0, 99.0, FPS);
        let frames = track_key_frames(&l, "x");
        assert_eq!(frames.last().copied(), Some(149.0));
    }

    #[test]
    fn seed_freeze_and_toggle_sync_with_static_pose() {
        let mut l = role_layer();
        l.x = 42.0;
        // 秒表开启：当前帧打第一个键
        seed_prop(&mut l, "x", 0.0, FPS);
        assert!(track_has(&l, "x"));
        assert_eq!(track_key_frames(&l, "x"), vec![0.0]);
        sync_legacy_prop(&mut l, "x");
        assert!(l.props_anim[0]);
        // 在 1 秒处加键并移动播放头后，静态值随轨道同步
        rec_key(&mut l, "x", 120.0, 1.0, FPS);
        sync_static_pose_from_tracks(&mut l, 1.0, FPS);
        assert!((l.x - 120.0).abs() < 0.01);
        // 秒表关闭：删除轨道并把当前值冻结为静态
        freeze_prop(&mut l, "x", 1.0, FPS);
        assert!(!track_has(&l, "x"));
        assert!(!l.props_anim[0]);
        assert!((l.x - 120.0).abs() < 0.01);
        // 菱形按钮：无轨道时开一帧，再点去掉
        let has = toggle_key_at(&mut l, "y", 2.0, FPS);
        assert!(has);
        assert!(track_has(&l, "y"));
        let has2 = toggle_key_at(&mut l, "y", 2.0, FPS);
        assert!(!has2);
        assert!(!track_has(&l, "y"));
    }

    #[test]
    fn recorded_tracks_roundtrip_through_compose_line() {
        let mut l = role_layer();
        local_roundtrip(&mut l);
    }

    fn local_roundtrip(l: &mut StageLayer) {
        // 录下位置、缩放与不透明度轨道
        for i in 0..4 {
            let t = i as f32 * 0.5;
            rec_key(l, "x", (i as f64) * 60.0, t, FPS);
            rec_key(l, "o", 100.0 - (i as f64) * 15.0, t, FPS);
        }
        rec_key(l, "s", 100.0, 0.0, FPS);
        rec_key(l, "s", 140.0, 1.5, FPS);
        let line = crate::composer::compose_persist::encode_compose_line(&[l.clone()], "录制往返", 5.0);
        let (decoded, _) = crate::composer::compose_persist::decode_compose_line(&line).expect("可解码");
        let d = &decoded[0];
        let xr = crate::ae_graph_editor::KeyTarget::prop("x");
        let or = crate::ae_graph_editor::KeyTarget::prop("o");
        let sr = crate::ae_graph_editor::KeyTarget::prop("s");
        for f in [0.0, 15.0, 30.0, 45.0] {
            let a = crate::ae_graph_editor::eval_curve(&l.curve_json, &xr, f);
            let b = crate::ae_graph_editor::eval_curve(&d.curve_json, &xr, f);
            assert!((a - b).abs() < 1e-6, "x @{}: {} vs {}", f, a, b);
            let ao = crate::ae_graph_editor::eval_curve(&l.curve_json, &or, f);
            let bo = crate::ae_graph_editor::eval_curve(&d.curve_json, &or, f);
            assert!((ao - bo).abs() < 1e-6, "opacity @{}: {} vs {}", f, ao, bo);
        }
        let as_ = crate::ae_graph_editor::eval_curve(&l.curve_json, &sr, 22.5);
        let bs = crate::ae_graph_editor::eval_curve(&d.curve_json, &sr, 22.5);
        assert!((as_ - bs).abs() < 1e-5, "scale @22.5: {} vs {}", as_, bs);
        assert!(track_has(d, "x") && track_has(d, "o") && track_has(d, "s"), "重启还原后逐属性轨道仍在");
        let arr = track_root(&d.curve_json, "o").unwrap();
        assert!(arr.iter().all(|k| k.get("kid").and_then(Value::as_str).map(|s| s.starts_with("key-")).unwrap_or(false)));
        // 写出的 Web 顶层 animTracks：x 为绝对画布坐标，且保留 kid
        assert!(line.contains("\"animTracks\""));
        let (_, _, _, data) = crate::composer::compose_persist::parse_compose_parts(&line).unwrap();
        let at_x = &data["图层"][0]["animTracks"]["x"]["keys"][1];
        assert!((at_x["v"].as_f64().unwrap() - (60.0 + 960.0)).abs() < 1e-6, "Web x 应为绝对坐标: {}", at_x);
        assert!(at_x.get("kid").and_then(Value::as_str).is_some());
    }

    #[test]
    fn end_rec_thins_and_updates_dirty_state() {
        let mut local = CompLocal::default();
        let l = role_layer();
        local.layers.push(l.clone());
        local.comp_dur = "5.00".into();
        local.rec = Some(super::super::composer_model::RecState::default());
        for i in 0..12 {
            let t = (i as f32) * 0.1;
            let x = 0.0 + i as f64 * 20.0;
            let rec = local.rec.as_mut().unwrap();
            if let Some(f) = rec_key(&mut local.layers[1], "x", x, t, FPS) {
                rec.touch(local.layers[1].id, "x", f);
            }
        }
        let mut st = AppState::bootstrap(&mw_ui_core::config::NativeConfig::default(), true);
        let (before, after, touched) = end_rec(&mut local, &mut st);
        assert_eq!(touched, 1);
        assert_eq!(before, 12);
        assert!(after < before, "直线运动应被自动精简");
        assert_eq!(after, 2, "匀速直线应精简为 2 键，got {}", after);
        assert!(local.dirty);
        let frames = track_key_frames(&local.layers[1], "x");
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0], 0.0);
        assert_eq!(*frames.last().unwrap(), 33.0);
    }
}
