//! 演出台 AE 图形编辑器（关键帧曲线编辑器）：1:1 对齐 Web `ae-graph-editor.js` 与 `PropTracks` / `SceneEngine`。
//! 自包含模块：不依赖 `crate::widgets` 或 `composer_*`，仅依赖 `egui` / `serde_json` / `mw_ui_core`。

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use serde_json::{json, Map, Value};

/// Web `BASE_PROPS`：5 个基础变换属性。
pub const BASE_PROPS: [(&str, &str, &str, &str); 5] = [
    ("p:x", "x", "位置 X", "px"),
    ("p:y", "y", "位置 Y", "px"),
    ("p:s", "s", "缩放", "%"),
    ("p:r", "r", "旋转", "°"),
    ("p:o", "o", "不透明度", "%"),
];

/// Web `composer.js` 的 `EASE_ORDER`：缓动预设按钮顺序。
pub const EASE_ORDER: [&str; 7] = ["平滑", "加速", "减速", "匀速", "保持", "急停", "弹跳"];

/// Web `ae-graph-editor.js` 的 `EASE_INFLUENCE`：影响率展示值。
pub fn ease_influence(name: &str) -> (f64, f64) {
    match name {
        "匀速" => (0.01, 0.01),
        "平滑" => (0.42, 0.58),
        "加速" => (0.78, 0.16),
        "减速" => (0.16, 0.78),
        "急停" => (0.90, 0.18),
        "弹跳" => (0.22, 0.90),
        "保持" => (0.99, 0.99),
        _ => (0.33, 0.67),
    }
}

/// 预设缓动对应的三次贝塞尔控制点 `(x1, y1, x2, y2)`（标准 CSS 三次贝塞尔定义，供预览小图标使用）。
pub fn preset_bezier_controls(name: &str) -> (f64, f64, f64, f64) {
    match name {
        "平滑" => (0.42, 0.0, 0.58, 1.0),
        "加速" => (0.42, 0.0, 1.0, 1.0),
        "减速" => (0.0, 0.0, 0.58, 1.0),
        "匀速" => (0.0, 0.0, 1.0, 1.0),
        "急停" => (0.10, 0.85, 0.20, 1.0),
        "弹跳" => (0.22, 0.0, 0.90, 1.4),
        "保持" => (0.99, 0.0, 0.99, 0.0),
        _ => (0.33, 0.0, 0.67, 1.0),
    }
}

/// 内核 `ease_named` 的 `bounce-out` 基础函数。
fn bounce_out(p: f64) -> f64 {
    let (x, b) = if p < 1.0 / 2.75 {
        (p, 0.0)
    } else if p < 2.0 / 2.75 {
        (p - 1.5 / 2.75, 0.75)
    } else if p < 2.5 / 2.75 {
        (p - 2.25 / 2.75, 0.9375)
    } else {
        (p - 2.625 / 2.75, 0.984375)
    };
    7.5625 * x * x + b
}

/// 与内核 `rules.rs::ease_named` 完全一致。
pub fn ease_named(name: &str, p: f64) -> f64 {
    let p = if p.is_finite() { p.clamp(0.0, 1.0) } else { 0.0 };
    match name {
        "linear" => p,
        "in" => p * p,
        "out" => 1.0 - (1.0 - p).powi(2),
        "snap" => 1.0 - (1.0 - p).powi(4),
        "inout" => {
            if p < 0.5 { 2.0 * p * p } else { 1.0 - (-2.0 * p + 2.0).powi(2) / 2.0 }
        }
        "bounce-out" => 1.0 - bounce_out(1.0 - p),
        _ => {
            let Some((family, mode)) = name.rsplit_once('-') else {
                return ease_named("inout", p);
            };
            let enter = |x: f64| match family {
                "sine" => 1.0 - (x * std::f64::consts::PI / 2.0).cos(),
                "cubic" => x.powi(3),
                "quart" => x.powi(4),
                "expo" => if x == 0.0 { 0.0 } else { 2f64.powf(10.0 * (x - 1.0)) },
                "bounce" => 1.0 - bounce_out(1.0 - x),
                _ => x,
            };
            match mode {
                "in" => enter(p),
                "out" => 1.0 - enter(1.0 - p),
                "inout" => {
                    if p < 0.5 { enter(p * 2.0) / 2.0 } else { 1.0 - enter((1.0 - p) * 2.0) / 2.0 }
                }
                _ => ease_named("inout", p),
            }
        }
    }
}

/// 内核 `pose` 的中文缓动映射（注意：内核 `pose` 里「保持」已在外层拦截，未知键回退 linear）。
pub fn kernel_ease(e: &str, p: f64) -> f64 {
    let name = match e {
        "平滑" => "inout",
        "加速" => "in",
        "减速" => "out",
        "急停" => "snap",
        "弹跳" => "bounce-out",
        _ => "linear",
    };
    ease_named(name, p)
}

/// `PropTracks` 的缓动进度（`保持` 在 t < 1 时恒为 0，未知键按 `平滑` 处理）。
pub fn track_ease(e: &str, p: f64) -> f64 {
    if p <= 0.0 { return 0.0; }
    if p >= 1.0 { return 1.0; }
    let canonical = match e {
        "匀速" => "linear",
        "加速" => "in",
        "减速" => "out",
        "急停" => "snap",
        "弹跳" => "bounce-out",
        "保持" => return 0.0,
        _ => "inout",
    };
    ease_named(canonical, p)
}

/// 内核 `cut.curve`：三次 Hermite 插值（`slopeIn`/`slopeOut` 单位为「单位/帧」）。
/// 与三次贝塞尔等价：控制点 P0=(0,a), P1=(dt/3, a + out*dt/3), P2=(2dt/3, b - in*dt/3), P3=(dt,b)，x 方向线性。
pub fn eval_hermite(a: f64, b: f64, frames: f64, p: f64, out: Option<f64>, slope_in: Option<f64>, linear: bool) -> f64 {
    let p = if p.is_finite() { p.clamp(0.0, 1.0) } else { 0.0 };
    let dt = if frames.is_finite() { frames.max(1.0) } else { 1.0 };
    let q = 1.0 - p;
    let default = if linear { (b - a) / dt } else { 0.0 };
    let m0 = out.filter(|v| v.is_finite()).unwrap_or(default);
    let m1 = slope_in.filter(|v| v.is_finite()).unwrap_or(default);
    let v = a * q * q * (1.0 + 2.0 * p)
        + b * p * p * (1.0 + 2.0 * q)
        + dt * p * q * (q * m0 - p * m1);
    if v.is_finite() { v } else { a }
}

/// 标准三次贝塞尔缓动求值：`y(x)`（牛顿迭代 + 二分兜底，精度 1e-6）。
pub fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    if x <= 0.0 { return 0.0; }
    if x >= 1.0 { return 1.0; }
    let bx = |t: f64| {
        let u = 1.0 - t;
        3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t
    };
    let by = |t: f64| {
        let u = 1.0 - t;
        3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t
    };
    let mut t = x;
    for _ in 0..8 {
        let err = bx(t) - x;
        if err.abs() < 1e-7 { return by(t); }
        let u = 1.0 - t;
        let dx = 3.0 * u * u * x1 + 6.0 * u * t * (x2 - x1) + 3.0 * t * t * (1.0 - x2);
        if dx.abs() < 1e-6 { break; }
        t -= err / dx;
        t = t.clamp(0.0, 1.0);
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    t = x;
    for _ in 0..40 {
        let v = bx(t);
        if (v - x).abs() < 1e-7 { break; }
        if v < x { lo = t; } else { hi = t; }
        t = (lo + hi) * 0.5;
    }
    by(t)
}

/// 单个关键帧（曲线编辑器视角）。
#[derive(Clone, Debug, PartialEq)]
pub struct Keyframe {
    pub t: f64,
    pub v: f64,
    pub e: String,
    pub slope_in: Option<f64>,
    pub slope_out: Option<f64>,
    /// 是否来自独立属性轨道（`extra.animTracks`）。
    pub is_track: bool,
}

/// 曲线目标属性（对应 Web `token`：`p:x` 等基础属性，或 `k:param` 参数）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyTarget {
    pub prop: String,
    pub param_key: Option<String>,
}

impl KeyTarget {
    pub fn prop(p: &str) -> Self { Self { prop: p.to_string(), param_key: None } }
    pub fn param(key: &str) -> Self { Self { prop: String::new(), param_key: Some(key.to_string()) } }
    pub fn token(&self) -> String {
        match &self.param_key {
            Some(k) => format!("k:{}", k),
            None => format!("p:{}", self.prop),
        }
    }
    pub fn label(&self) -> String {
        if let Some(k) = &self.param_key { return k.clone(); }
        BASE_PROPS.iter().find(|b| b.1 == self.prop).map(|b| b.2.to_string()).unwrap_or_else(|| self.prop.clone())
    }
    pub fn unit(&self) -> &str {
        if self.param_key.is_some() { return ""; }
        BASE_PROPS.iter().find(|b| b.1 == self.prop).map(|b| b.3).unwrap_or("")
    }
    fn track_slot<'a>(&self, tracks: &'a mut Map<String, Value>) -> &'a mut Value {
        match &self.param_key {
            Some(k) => {
                if !tracks.get("params").map(|v| v.is_object()).unwrap_or(false) {
                    tracks.insert("params".into(), json!({}));
                }
                tracks.get_mut("params").unwrap().as_object_mut().unwrap()
                    .entry(k.clone()).or_insert_with(|| json!({"keys": []}))
            }
            None => tracks.entry(self.prop.clone()).or_insert_with(|| json!({"keys": []})),
        }
    }
}

fn num_like_js(v: &Value) -> f64 {
    match v {
        Value::Null => 0.0,
        Value::Bool(b) => if *b { 1.0 } else { 0.0 },
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => s.trim().parse::<f64>().unwrap_or(0.0),
        _ => f64::NAN,
    }
}

/// 找到目标对应的 `animTracks` 条目（优先 `extra.animTracks`，兼容顶层 `animTracks`）。
fn track_obj<'a>(layer: &'a Value, target: &KeyTarget) -> Option<&'a Value> {
    let roots = [layer.get("extra").and_then(|e| e.get("animTracks")), layer.get("animTracks")];
    for r in roots.into_iter().flatten() {
        let v = match &target.param_key {
            Some(k) => r.get("params").and_then(|p| p.get(k)),
            None => r.get(&target.prop),
        };
        if v.and_then(|o| o.get("keys")).and_then(Value::as_array).map(|a| !a.is_empty()).unwrap_or(false) {
            return v;
        }
    }
    None
}

fn parse_track_key(k: &Value) -> Option<Keyframe> {
    let t = k.get("t").map(num_like_js).unwrap_or(f64::NAN);
    if !t.is_finite() { return None; }
    let v = k.get("v").map(num_like_js).unwrap_or(0.0);
    let e = k.get("e").and_then(Value::as_str).unwrap_or("平滑").to_string();
    let si = k.get("slopeIn").and_then(Value::as_f64).filter(|x| x.is_finite());
    let so = k.get("slopeOut").and_then(Value::as_f64).filter(|x| x.is_finite());
    Some(Keyframe { t, v, e, slope_in: si, slope_out: so, is_track: true })
}

/// 联合关键帧里的属性列下标（兼容中文数组编码 `[t,x,y,s,r,o,e,v]`）。
fn legacy_prop_index(target: &KeyTarget) -> Option<usize> {
    if target.param_key.is_some() { return None; }
    match target.prop.as_str() {
        "x" => Some(1), "y" => Some(2), "s" => Some(3), "r" => Some(4), "o" => Some(5), _ => None,
    }
}

/// 读取目标属性关键帧列表（与 Web `keysOf(desc)` 一致：轨道优先，否则旧联合 `keys` / `关键帧`）。
pub fn keys_of_target(layer: &Value, target: &KeyTarget) -> Vec<Keyframe> {
    if let Some(tr) = track_obj(layer, target) {
        let mut out: Vec<Keyframe> = tr["keys"].as_array().unwrap().iter().filter_map(parse_track_key).collect();
        out.sort_by(|a, b| a.t.total_cmp(&b.t));
        return out;
    }
    let legacy = layer.get("keys").and_then(Value::as_array)
        .or_else(|| layer.get("关键帧").and_then(Value::as_array));
    let Some(arr) = legacy else { return Vec::new() };
    let mut out = Vec::new();
    for item in arr {
        if let Some(arr_k) = item.as_array() {
            if target.param_key.is_some() { continue; }
            let (Some(idx), Some(t)) = (legacy_prop_index(target), arr_k.first().map(num_like_js)) else { continue };
            if !t.is_finite() { continue; }
            let v = arr_k.get(idx).map(num_like_js).unwrap_or(0.0);
            let e = arr_k.get(6).and_then(Value::as_str).unwrap_or("平滑").to_string();
            out.push(Keyframe { t, v, e, slope_in: None, slope_out: None, is_track: false });
        } else if item.is_object() {
            let t = item.get("t").map(num_like_js).unwrap_or(f64::NAN);
            if !t.is_finite() { continue; }
            let raw = match &target.param_key {
                Some(pk) => item.get("v").and_then(|m| m.get(pk)),
                None => item.get(&target.prop),
            };
            let Some(raw) = raw else { continue };
            let v = num_like_js(raw);
            let e = item.get("e").and_then(Value::as_str).unwrap_or("平滑").to_string();
            out.push(Keyframe { t, v, e, slope_in: None, slope_out: None, is_track: false });
        }
    }
    out.sort_by(|a, b| a.t.total_cmp(&b.t));
    out
}

/// 求值区间插值（`keys` 已按 `t` 升序）：1:1 对应 `PropTracks.evalTrack`。
pub fn eval_keyframes(keys: &[Keyframe], t: f64) -> f64 {
    if keys.is_empty() { return 0.0; }
    if t <= keys[0].t { return keys[0].v; }
    if t >= keys[keys.len() - 1].t { return keys[keys.len() - 1].v; }
    let mut lo = 0usize;
    let mut hi = keys.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        if keys[mid].t <= t { lo = mid + 1; } else { hi = mid; }
    }
    let a = &keys[lo - 1];
    let b = &keys[lo];
    if t <= a.t || a.e == "保持" { return a.v; }
    let span = b.t - a.t;
    if span <= 0.0 { return b.v; }
    let p = (t - a.t) / span;
    if a.slope_out.is_some() || b.slope_in.is_some() {
        return eval_hermite(a.v, b.v, span, p, a.slope_out, b.slope_in, a.e == "匀速");
    }
    a.v + (b.v - a.v) * track_ease(&a.e, p)
}

/// 兼容旧联合关键帧的 `pose`（对齐内核 `rules.rs::pose`：旧路径不使用 slope，保持段恒取 a）。
fn eval_legacy_pose(layer: &Value, t: f64) -> Map<String, Value> {
    let arr = layer.get("keys").and_then(Value::as_array)
        .or_else(|| layer.get("关键帧").and_then(Value::as_array));
    let mut keys: Vec<(f64, f64, f64, f64, f64, f64, String, Value)> = Vec::new();
    if let Some(list) = arr {
        for item in list {
            if let Some(r) = item.as_array() {
                let t = num_like_js(r.first().unwrap_or(&Value::Null));
                if !t.is_finite() { continue; }
                let g = |i: usize, d: f64| r.get(i).map(num_like_js).filter(|v| v.is_finite()).unwrap_or(d);
                let e = r.get(6).and_then(Value::as_str).unwrap_or("平滑").to_string();
                let v = r.get(7).filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}));
                keys.push((t, g(1, 0.0), g(2, 0.0), g(3, 0.0), g(4, 0.0), g(5, 0.0), e, v));
            } else if item.is_object() {
                let kt = item.get("t").map(num_like_js).unwrap_or(f64::NAN);
                if !kt.is_finite() { continue; }
                let g = |k: &str, d: f64| item.get(k).map(num_like_js).filter(|v| v.is_finite()).unwrap_or(d);
                let e = item.get("e").and_then(Value::as_str).unwrap_or("平滑").to_string();
                let v = item.get("v").filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}));
                keys.push((kt, g("x", 0.0), g("y", 0.0), g("s", 0.0), g("r", 0.0), g("o", 0.0), e, v));
            }
        }
    }
    if keys.is_empty() {
        let mut m = Map::new();
        m.insert("x".into(), json!(0.0)); m.insert("y".into(), json!(0.0));
        m.insert("s".into(), json!(0.0)); m.insert("r".into(), json!(0.0)); m.insert("o".into(), json!(0.0));
        m.insert("v".into(), json!({}));
        return m;
    }
    keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    let i = keys.partition_point(|k| k.0 <= t);
    let a = &keys[i.saturating_sub(1)];
    if i >= keys.len() || t <= a.0 || a.6 == "保持" {
        return pose_map(a.1, a.2, a.3, a.4, a.5, &a.7);
    }
    let b = &keys[i];
    let p = kernel_ease(&a.6, (t - a.0) / (b.0 - a.0));
    let lerp = |s: f64, e: f64| s + (e - s) * p;
    pose_map(lerp(a.1, b.1), lerp(a.2, b.2), lerp(a.3, b.3), lerp(a.4, b.4), lerp(a.5, b.5), &{
        let src_map = a.7.as_object().cloned().unwrap_or_default();
        let mut vm = src_map.clone();
        for (k, sv) in &src_map {
            let s = num_like_js(sv);
            let ev = b.7.get(k).map(num_like_js).unwrap_or(s);
            vm.insert(k.clone(), json!(lerp(s, ev)));
        }
        json!(Value::Object(vm))
    })
}

fn pose_map(x: f64, y: f64, s: f64, r: f64, o: f64, v: &Value) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("x".into(), json!(x)); m.insert("y".into(), json!(y));
    m.insert("s".into(), json!(s)); m.insert("r".into(), json!(r)); m.insert("o".into(), json!(o));
    m.insert("v".into(), v.clone());
    m
}

/// 完整图层姿态求值：对齐 `SceneEngine.pose`（内核 `pose` + `PropTracks.apply` 覆盖）。
pub fn eval_pose(layer: &Value, t: f64) -> Value {
    let mut base = eval_legacy_pose(layer, t);
    let mut tracks: Vec<(String, Vec<Keyframe>)> = Vec::new();
    for (_, prop, _, _) in BASE_PROPS {
        let ks = keys_of_target(layer, &KeyTarget::prop(prop));
        if !ks.is_empty() && ks.iter().any(|k| k.is_track) { tracks.push((prop.to_string(), ks)); }
    }
    let roots = [layer.get("extra").and_then(|e| e.get("animTracks")), layer.get("animTracks")];
    let mut params: Vec<(String, Vec<Keyframe>)> = Vec::new();
    for root in roots.into_iter().flatten() {
        if let Some(pm) = root.get("params").and_then(Value::as_object) {
            for k in pm.keys() {
                if params.iter().any(|(ek, _)| ek == k) { continue; }
                let ks = keys_of_target(layer, &KeyTarget::param(k));
                if !ks.is_empty() { params.push((k.clone(), ks)); }
            }
        }
    }
    for (prop, ks) in tracks {
        base.insert(prop, json!(eval_keyframes(&ks, t)));
    }
    if !params.is_empty() {
        let mut vmap = base.get("v").and_then(Value::as_object).cloned().unwrap_or_default();
        for (k, ks) in params { vmap.insert(k, json!(eval_keyframes(&ks, t))); }
        base.insert("v".into(), Value::Object(vmap));
    }
    Value::Object(base)
}

/// 按目标求值曲线数值（对应 Web `readVal(desc, t)`，与 `SceneEngine` 对齐）。
pub fn eval_curve(layer: &Value, target: &KeyTarget, t: f64) -> f64 {
    let pose = eval_pose(layer, t);
    if let Some(pk) = &target.param_key {
        if let Some(v) = pose.get("v").and_then(|m| m.get(pk)) {
            let n = num_like_js(v);
            if n.is_finite() { return n; }
        }
        let raw = layer.get("p").and_then(|p| p.get(pk)).map(num_like_js).unwrap_or(0.0);
        return if raw.is_finite() { raw } else { 0.0 };
    }
    pose.get(&target.prop).map(num_like_js).filter(|v| v.is_finite()).unwrap_or(0.0)
}

/// 图层 `lock` 或 `锁定` 是否为真（与 Web 拖动前检查 `owner.lock` 一致）。
pub fn layer_locked(layer: &Value) -> bool {
    layer.get("lock").or_else(|| layer.get("锁定")).map(truthy_js).unwrap_or(false)
}

fn truthy_js(v: &Value) -> bool {
    match v { Value::Null => false, Value::Bool(b) => *b, Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0, Value::String(s) => !s.is_empty(), _ => true }
}

fn new_key_kid() -> String {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("key-{:x}{:x}", nanos, seq)
}

fn key_to_json(k: &Keyframe) -> Value {
    let mut m = Map::new();
    m.insert("t".into(), json!(k.t.round() as i64));
    m.insert("v".into(), json!(k.v));
    m.insert("e".into(), json!(if k.e.is_empty() { "平滑" } else { &k.e }));
    m.insert("kid".into(), json!(new_key_kid()));
    if let Some(si) = k.slope_in.filter(|v| v.is_finite()) { m.insert("slopeIn".into(), json!(si)); }
    if let Some(so) = k.slope_out.filter(|v| v.is_finite()) { m.insert("slopeOut".into(), json!(so)); }
    Value::Object(m)
}

fn ensure_tracks_root_mut(layer: &mut Value) -> &mut Map<String, Value> {
    // 已存在顶层 animTracks 就沿用；否则放 extra.animTracks（与 Web PropTracks 一致）。
    if layer.get("animTracks").map(|v| v.is_object()).unwrap_or(false) && !layer.get("extra").is_some() {
        return layer.as_object_mut().unwrap().get_mut("animTracks").unwrap().as_object_mut().unwrap();
    }
    let obj = layer.as_object_mut().expect("layer 必须是 JSON 对象");
    if !obj.get("extra").map(|v| v.is_object()).unwrap_or(false) { obj.insert("extra".into(), json!({})); }
    let extra = obj.get_mut("extra").unwrap().as_object_mut().unwrap();
    if !extra.get("animTracks").map(|v| v.is_object()).unwrap_or(false) { extra.insert("animTracks".into(), json!({})); }
    extra.get_mut("animTracks").unwrap().as_object_mut().unwrap()
}

fn set_key_array_field(k: &mut Value, target: &KeyTarget, field_idx: usize, val: f64) {
    if target.param_key.is_some() {
        let pk = target.param_key.as_ref().unwrap();
        if !k[7].is_object() { k[7] = json!({}); }
        k[7][pk.as_str()] = json!(val);
        return;
    }
    if let Some(arr) = k.as_array_mut() {
        if arr.len() <= field_idx { arr.resize(field_idx + 1, json!(0)); }
        arr[field_idx] = json!(val);
    }
}

fn set_key_obj_field(k: &mut Value, target: &KeyTarget, val: f64) {
    if let Some(pk) = &target.param_key {
        if !k.get("v").map(|v| v.is_object()).unwrap_or(false) { k["v"] = json!({}); }
        k["v"][pk.as_str()] = json!(val);
    } else {
        k[&target.prop] = json!(val);
    }
}

fn write_legacy_value(layer: &mut Value, target: &KeyTarget, frame_t: i64, val: f64, ease: Option<&str>) -> bool {
    for field in ["keys", "关键帧"] {
        let Some(arr) = layer.get_mut(field).and_then(Value::as_array_mut) else { continue };
        for k in arr.iter_mut() {
            let kt = k.get("t").map(num_like_js).or_else(|| k.get(0).map(num_like_js)).unwrap_or(f64::NAN);
            if (kt - frame_t as f64).abs() < 1e-6 {
                if k.is_array() {
                    set_key_array_field(k, target, legacy_prop_index(target).unwrap_or(1), val);
                    if let Some(e) = ease { k[6] = json!(e); }
                } else {
                    set_key_obj_field(k, target, val);
                    if let Some(e) = ease { k["e"] = json!(e); }
                }
                return true;
            }
        }
    }
    false
}

/// 把某属性的旧联合关键帧播种为独立轨道（与 `timeline-props.js::seed` 一致，已有轨道则不动）。
pub fn seed_track(layer: &mut Value, target: &KeyTarget, fallback_t: f64) -> bool {
    if track_obj(layer, target).is_some() { return false; }
    let keys = keys_of_target(layer, target);
    let legacy: Vec<Keyframe> = keys.into_iter().filter(|k| !k.is_track).collect();
    let mut seeded: Vec<Keyframe> = if target.param_key.is_some() {
        legacy
    } else if legacy.len() > 1 {
        legacy
    } else {
        Vec::new()
    };
    if seeded.is_empty() {
        seeded.push(Keyframe { t: fallback_t.round(), v: eval_curve(layer, target, fallback_t), e: "平滑".into(), slope_in: None, slope_out: None, is_track: true });
    }
    write_track_keys(layer, target, &seeded);
    true
}

fn write_track_keys(layer: &mut Value, target: &KeyTarget, keys: &[Keyframe]) {
    if layer.get("animTracks").map(|v| v.is_object()).unwrap_or(false)
        && layer.get("extra").and_then(|e| e.get("animTracks")).is_none()
    {
        let tracks = layer.get_mut("animTracks").unwrap().as_object_mut().unwrap();
        let slot = target.track_slot(tracks);
        slot["keys"] = Value::Array(keys.iter().map(key_to_json).collect());
        return;
    }
    let tracks = ensure_tracks_root_mut(layer);
    let slot = target.track_slot(tracks);
    slot["keys"] = Value::Array(keys.iter().map(key_to_json).collect());
}

fn sorted_track_keys_mut<'a>(slot: &'a mut Value) -> &'a mut Vec<Value> {
    let arr = slot.get_mut("keys").and_then(Value::as_array_mut).expect("keys 必须是数组");
    arr.sort_by(|a, b| num_like_js(&a["t"]).total_cmp(&num_like_js(&b["t"])));
    arr
}

/// 直接写回目标曲线关键帧（自动保留 `kid` 等原有扩展字段），对应 `apply_curves_to_layer` 的底层实现。
pub fn apply_curves_to_layer(layer: &mut Value, target: &KeyTarget, keys: &[Keyframe]) -> bool {
    if !layer.is_object() || layer_locked(layer) { return false; }
    let mut sorted = keys.to_vec();
    sorted.sort_by(|a, b| a.t.total_cmp(&b.t));
    let prefer_track = sorted.iter().any(|k| k.is_track) || track_obj(layer, target).is_some()
        || sorted.iter().any(|k| k.slope_in.is_some() || k.slope_out.is_some());
    if prefer_track {
        seed_track(layer, target, sorted.first().map(|k| k.t).unwrap_or(0.0));
        let mut old_meta: Vec<Value> = Vec::new();
        if let Some(tr) = track_obj(layer, target) {
            old_meta = tr["keys"].as_array().cloned().unwrap_or_default();
        }
        let out: Vec<Value> = sorted.iter().map(|k| {
            let mut v = old_meta.iter().find(|ok| (num_like_js(&ok["t"]) - k.t).abs() < 1e-6).cloned().unwrap_or_else(|| json!({}));
            v["t"] = json!(k.t.round() as i64);
            v["v"] = json!(k.v);
            v["e"] = json!(if k.e.is_empty() { "平滑" } else { &k.e });
            // Web 兼容：逐属性轨道关键帧统一带 `kid`；新增键自动补（已有键原样保留）。
            if v.get("kid").and_then(Value::as_str).map(|s| s.is_empty()).unwrap_or(true) {
                v["kid"] = json!(new_key_kid());
            }
            match k.slope_in.filter(|x| x.is_finite()) { Some(si) => v["slopeIn"] = json!(si), None => { if let Some(o) = v.as_object_mut() { o.remove("slopeIn"); } } }
            match k.slope_out.filter(|x| x.is_finite()) { Some(so) => v["slopeOut"] = json!(so), None => { if let Some(o) = v.as_object_mut() { o.remove("slopeOut"); } } }
            v
        }).collect();
        write_track_values_raw(layer, target, out);
        return true;
    }
    // 非轨道模式：写回旧联合关键帧（数组或对象）。
    let mut updated: Vec<Value> = layer.get("keys").or_else(|| layer.get("关键帧")).and_then(Value::as_array).cloned().unwrap_or_default();
    for nk in &sorted {
        let mut found = false;
        for k in updated.iter_mut() {
            let kt = k.get("t").map(num_like_js).or_else(|| k.get(0).map(num_like_js)).unwrap_or(f64::NAN);
            if (kt - nk.t.round()).abs() < 1e-6 {
                if k.is_array() { set_key_array_field(k, target, legacy_prop_index(target).unwrap_or(1), nk.v); k[6] = json!(&nk.e); }
                else { set_key_obj_field(k, target, nk.v); k["e"] = json!(&nk.e); }
                found = true; break;
            }
        }
        if !found {
            let mut k = if layer.get("关键帧").is_some() {
                json!([nk.t.round() as i64, 960, 540, 100, 0, 100, nk.e])
            } else {
                json!({"t": nk.t.round() as i64, "x": 960, "y": 540, "s": 100, "r": 0, "o": 100, "e": nk.e})
            };
            if k.is_array() { set_key_array_field(&mut k, target, legacy_prop_index(target).unwrap_or(1), nk.v); }
            else { set_key_obj_field(&mut k, target, nk.v); }
            updated.push(k);
        }
    }
    updated.sort_by(|a, b| num_like_js(a.get("t").unwrap_or(&a[0])).total_cmp(&num_like_js(b.get("t").unwrap_or(&b[0]))));
    if layer.get("关键帧").is_some() { layer["关键帧"] = Value::Array(updated); }
    else { layer["keys"] = Value::Array(updated); }
    true
}

fn write_track_values_raw(layer: &mut Value, target: &KeyTarget, arr: Vec<Value>) {
    let tracks = ensure_tracks_root_mut(layer);
    let slot = target.track_slot(tracks);
    slot["keys"] = Value::Array(arr);
}

/// 切换缓动预设（与 Web `composer.js` 右键菜单一致：清除 `slopeIn`/`slopeOut`，写入 `e`）。
pub fn set_key_ease_preset(layer: &mut Value, target: &KeyTarget, t: f64, preset: &str) -> bool {
    if !layer.is_object() || layer_locked(layer) { return false; }
    if track_obj(layer, target).is_some() {
        seed_track(layer, target, t);
        let tracks = ensure_tracks_root_mut(layer);
        let slot = target.track_slot(tracks);
        let arr = sorted_track_keys_mut(slot);
        for k in arr.iter_mut() {
            if (num_like_js(&k["t"]) - t).abs() < 1e-6 {
                k["e"] = json!(preset);
                if let Some(o) = k.as_object_mut() { o.remove("slopeIn"); o.remove("slopeOut"); }
            }
        }
        return true;
    }
    write_legacy_value(layer, target, t.round() as i64, eval_curve(layer, target, t), Some(preset))
}

/// 修改关键帧数值（与 Web 值图拖动一致：`Math.round(v*100)/100` 保留两位小数）。
pub fn set_key_value(layer: &mut Value, target: &KeyTarget, t: f64, new_v: f64) -> bool {
    if !layer.is_object() || layer_locked(layer) || !new_v.is_finite() { return false; }
    let nv = (new_v * 100.0).round() / 100.0;
    if track_obj(layer, target).is_some() {
        let tracks = ensure_tracks_root_mut(layer);
        let slot = target.track_slot(tracks);
        for k in sorted_track_keys_mut(slot).iter_mut() {
            if (num_like_js(&k["t"]) - t).abs() < 1e-6 { k["v"] = json!(nv); return true; }
        }
        return false;
    }
    write_legacy_value(layer, target, t.round() as i64, nv, None)
}

/// 读取切线当前斜率（与 Web 手柄默认斜率一致：`匀速` 邻段取 `(other.v - k.v)/(other.t - k.t)`，否则 0）。
pub fn key_slope(keys: &[Keyframe], idx: usize, side: i32) -> f64 {
    let Some(k) = keys.get(idx) else { return 0.0 };
    let other = if side < 0 { idx.checked_sub(1) } else { Some(idx + 1) }.and_then(|i| keys.get(i));
    let Some(o) = other else { return 0.0 };
    let explicit = if side < 0 { k.slope_in } else { k.slope_out };
    explicit.unwrap_or_else(|| {
        let e_ref = if side < 0 { &o.e } else { &k.e };
        if e_ref == "匀速" && o.t != k.t { (o.v - k.v) / (o.t - k.t) } else { 0.0 }
    })
}

/// Web 默认手柄帧距：`side * min(span*0.36, max(0.01, (n-1)*42/plotW))`（左侧为负，右侧为正）。
pub fn default_arm_dt(keys: &[Keyframe], idx: usize, side: i32, n: f64, plot_w: f64) -> Option<f64> {
    let other = if side < 0 { idx.checked_sub(1) } else { Some(idx + 1) }.and_then(|i| keys.get(i))?;
    let span = (other.t - keys[idx].t).abs();
    let max_w = ((n - 1.0) * 42.0 / plot_w.max(1.0)).max(0.01);
    Some(side as f64 * (span * 0.36).min(max_w))
}

/// 句柄拖动会话起始快照（对应 Web `pointerdown` 时计算的 `origin` 与 `startSlope`）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmDragStart {
    pub side: i32,
    pub origin_dt: f64,
    pub start_slope: f64,
    pub other_initial: Option<f64>,
}

impl ArmDragStart {
    pub fn from_keys(keys: &[Keyframe], idx: usize, side: i32, n: f64, plot_w: f64) -> Option<Self> {
        let k = keys.get(idx)?;
        let other_idx = if side < 0 { idx.checked_sub(1) } else { Some(idx + 1) }?;
        keys.get(other_idx)?;
        Some(Self {
            side,
            origin_dt: default_arm_dt(keys, idx, side, n, plot_w)?,
            start_slope: key_slope(keys, idx, side),
            other_initial: if side < 0 { k.slope_out } else { k.slope_in },
        })
    }

    /// 由像素位移求当前斜率（`dx_px` 右为正，`dy_px` 屏幕向下为正）。
    pub fn slope_for(&self, dx_px: f64, dy_px: f64, frames_per_px: f64, units_per_px: f64) -> (f64, f64) {
        let side_f = self.side as f64;
        let dt_raw = self.origin_dt + dx_px * frames_per_px;
        let dt = side_f * (side_f * dt_raw).max(0.1);
        let slope = (self.origin_dt * self.start_slope + dy_px * units_per_px) / dt;
        (dt, slope)
    }
}

/// 应用句柄拖动结果（写回 `slopeIn`/`slopeOut`，必要时播种独立轨道；Alt 仅改单侧；`保持` 自动回 `平滑`）。
pub fn apply_handle_drag(
    layer: &mut Value, target: &KeyTarget, frame_t: f64, st: &ArmDragStart,
    dx_px: f64, dy_px: f64, frames_per_px: f64, units_per_px: f64, alt: bool,
) -> bool {
    if !layer.is_object() || layer_locked(layer) { return false; }
    seed_track(layer, target, frame_t);
    let keys = keys_of_target(layer, target);
    let Some(idx) = keys.iter().position(|k| (k.t - frame_t).abs() < 1e-6) else { return false };
    let (_dt, slope) = st.slope_for(dx_px, dy_px, frames_per_px, units_per_px);
    let mut next = keys.clone();
    let k = &mut next[idx];
    if st.side < 0 {
        k.slope_in = Some(slope);
        if !alt { k.slope_out = Some(slope); } else { k.slope_out = st.other_initial; }
    } else {
        k.slope_out = Some(slope);
        if !alt { k.slope_in = Some(slope); } else { k.slope_in = st.other_initial; }
    }
    if st.side > 0 && k.e == "保持" { k.e = "平滑".into(); }
    if st.side < 0 {
        if let Some(prev) = next.get_mut(idx.wrapping_sub(1)) {
            if prev.e == "保持" { prev.e = "平滑".into(); }
        }
    }
    apply_curves_to_layer(layer, target, &next)
}

/// 移动关键帧所在帧（保持顺序、不越过相邻关键帧，最小间隔 1 帧；同步更新轨道 `t` 或旧联合键 `t`）。
pub fn move_key_time(layer: &mut Value, target: &KeyTarget, old_t: f64, new_t: f64) -> Option<f64> {
    if !layer.is_object() || layer_locked(layer) || !new_t.is_finite() { return None; }
    let keys = keys_of_target(layer, target);
    let idx = keys.iter().position(|k| (k.t - old_t).abs() < 1e-6)?;
    let lo = keys.get(idx.wrapping_sub(1)).map(|k| k.t + 1.0).unwrap_or(0.0);
    let hi = keys.get(idx + 1).map(|k| k.t - 1.0).unwrap_or(new_t.max(0.0));
    let nt = new_t.round().clamp(lo, hi.max(lo));
    let final_t = if hi < lo { old_t.round() } else { nt };
    if (final_t - old_t).abs() < 1e-6 { return Some(old_t); }
    if track_obj(layer, target).is_some() {
        let tracks = ensure_tracks_root_mut(layer);
        let slot = target.track_slot(tracks);
        for k in sorted_track_keys_mut(slot).iter_mut() {
            if (num_like_js(&k["t"]) - old_t).abs() < 1e-6 { k["t"] = json!(final_t as i64); break; }
        }
        let tracks = ensure_tracks_root_mut(layer);
        let _ = sorted_track_keys_mut(target.track_slot(tracks));
    } else {
        for field in ["keys", "关键帧"] {
            if let Some(arr) = layer.get_mut(field).and_then(Value::as_array_mut) {
                for k in arr.iter_mut() {
                    let kt = k.get("t").map(num_like_js).or_else(|| k.get(0).map(num_like_js)).unwrap_or(f64::NAN);
                    if (kt - old_t).abs() < 1e-6 {
                        if k.is_array() { k[0] = json!(final_t as i64); } else { k["t"] = json!(final_t as i64); }
                        break;
                    }
                }
            }
        }
        for field in ["keys", "关键帧"] {
            if let Some(arr) = layer.get_mut(field).and_then(Value::as_array_mut) {
                arr.sort_by(|a, b| {
                    let ta = a.get("t").map(num_like_js).unwrap_or_else(|| num_like_js(&a[0]));
                    let tb = b.get("t").map(num_like_js).unwrap_or_else(|| num_like_js(&b[0]));
                    ta.total_cmp(&tb)
                });
            }
        }
    }
    Some(final_t)
}

/// 曲线显示模式（Web `mode: 'speed' | 'value'`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphMode { Speed, Value }

/// 下拉框可选属性项。
#[derive(Clone, Debug, PartialEq)]
pub struct PropOption {
    pub token: String,
    pub label: String,
    pub unit: String,
    pub target: KeyTarget,
}

/// 收集图层可编辑属性：5 个基础变换属性 + 独立轨道参数键 + 旧关键帧 `v` 参数键。
pub fn prop_options(layer: &Value) -> Vec<PropOption> {
    let mut out: Vec<PropOption> = BASE_PROPS.iter().map(|(tok, prop, label, unit)| {
        PropOption { token: tok.to_string(), label: label.to_string(), unit: unit.to_string(), target: KeyTarget::prop(prop) }
    }).collect();
    let mut params: Vec<String> = Vec::new();
    let roots = [layer.get("extra").and_then(|e| e.get("animTracks")), layer.get("animTracks")];
    for root in roots.into_iter().flatten() {
        if let Some(pm) = root.get("params").and_then(Value::as_object) {
            for k in pm.keys() { if !params.contains(k) { params.push(k.clone()); } }
        }
    }
    if let Some(ks) = layer.get("keys").or_else(|| layer.get("关键帧")).and_then(Value::as_array) {
        for k in ks {
            let vm = k.get("v").or_else(|| k.get(7)).and_then(Value::as_object);
            if let Some(vm) = vm { for key in vm.keys() { if !params.contains(key) { params.push(key.clone()); } } }
        }
    }
    for pk in params {
        out.push(PropOption { token: format!("k:{}", pk), label: pk.clone(), unit: String::new(), target: KeyTarget::param(&pk) });
    }
    out
}

fn resolve_option(layer: &Value, options: &[PropOption], state: &mut GraphEditorState) -> PropOption {
    if let Some(hit) = options.iter().find(|o| o.token == state.prop_token) { return hit.clone(); }
    // 兼容只传 'x'/'y' 的写法（Web `resolveDesc`）。
    if !state.prop_token.contains(':') {
        if let Some(hit) = options.iter().find(|o| o.target.prop == state.prop_token) {
            state.prop_token = hit.token.clone();
            return hit.clone();
        }
    }
    if !state.explicit { return auto_pick_prop(layer, options); }
    state.prop_token = options.first().map(|o| o.token.clone()).unwrap_or_else(|| "p:x".into());
    options.first().cloned().unwrap_or_else(|| PropOption { token: "p:x".into(), label: "位置 X".into(), unit: "px".into(), target: KeyTarget::prop("x") })
}

fn has_motion(keys: &[Keyframe]) -> bool {
    if keys.len() < 2 { return false; }
    keys.iter().any(|k| (k.v * 10.0).round() != (keys[0].v * 10.0).round())
}

/// Web `autoPickProp`：优先当前属性有运动的关键帧曲线，否则自动切到首个有运动的属性。
fn auto_pick_prop(layer: &Value, options: &[PropOption]) -> PropOption {
    let first = options.first().cloned().unwrap_or(PropOption { token: "p:x".into(), label: "位置 X".into(), unit: "px".into(), target: KeyTarget::prop("x") });
    if let Some(hit) = options.iter().find(|o| has_motion(&keys_of_target(layer, &o.target))) { return hit.clone(); }
    first
}

/// 编辑器会话状态（宿主持有，跨帧保留选中属性 / 模式 / 拖动会话 / 选中关键帧）。
#[derive(Clone, Debug)]
pub struct GraphEditorState {
    pub prop_token: String,
    pub mode: GraphMode,
    pub selected_t: Option<f64>,
    pub explicit: bool,
    /// 内部：正在拖动关键帧数值 `(起始关键帧帧号, 起始值, 起始鼠标位置)`。
    key_drag: Option<KeyDrag>,
    /// 内部：正在拖动切线句柄。
    arm_drag: Option<ArmDragSession>,
    /// 内部：上一帧布局信息（供测试定位交互像素坐标）。
    pub last_geometry: Option<GraphGeometry>,
}

#[derive(Clone, Debug)]
struct KeyDrag { frame_t: f64, start_v: f64, start_pos: Pos2, moved: bool }

#[derive(Clone, Debug)]
struct ArmDragSession { frame_t: f64, side: i32, start: ArmDragStart, press_pos: Pos2, moved: bool }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphGeometry {
    pub plot: Rect,
    pub n: f64,
    pub min_v: f64,
    pub max_v: f64,
    pub max_speed: f64,
}

impl GraphGeometry {
    pub fn x_of(&self, t: f64) -> f32 { self.plot.left() + (t as f32 / (self.n - 1.0).max(1.0) as f32) * self.plot.width() }
    pub fn t_at(&self, x: f32) -> f64 { ((x - self.plot.left()) / self.plot.width().max(1.0) as f32) as f64 * (self.n - 1.0) }
    pub fn y_value(&self, v: f64) -> f32 {
        let bot = self.plot.bottom(); let h = self.plot.height();
        bot - ((v - self.min_v) / (self.max_v - self.min_v).max(1e-3)) as f32 * h
    }
    pub fn y_speed(&self, sp: f64) -> f32 {
        let bot = self.plot.bottom(); let h = self.plot.height();
        bot - (sp / self.max_speed.max(1e-3)) as f32 * h
    }
}

impl Default for GraphEditorState {
    fn default() -> Self {
        Self { prop_token: "p:x".into(), mode: GraphMode::Speed, selected_t: None, explicit: false, key_drag: None, arm_drag: None, last_geometry: None }
    }
}

/// 曲线采样结果（字段对齐 Web `sampleSeries`）。
#[derive(Clone, Debug)]
pub struct SampleSeries {
    pub keys: Vec<Keyframe>,
    /// `(t, value, speed)` 采样点。
    pub samples: Vec<(f64, f64, f64)>,
    pub max_speed: f64,
    pub min_v: f64,
    pub max_v: f64,
    pub n: f64,
    pub fps: f64,
}

/// 与 Web `sampleSeries` 一致：`step = max(1, floor(n/140))`，末端补 `(n-1, vLast, 0)`，`pad = span*0.14`。
pub fn sample_series(layer: &Value, target: &KeyTarget, n: f64, fps: f64) -> SampleSeries {
    let keys = keys_of_target(layer, target);
    let n = n.max(2.0).floor();
    let fps = fps.max(1.0);
    let step = ((n as i64) / 140).max(1);
    let mut samples = Vec::new();
    let (mut max_speed, mut min_val, mut max_val) = (1.0f64, f64::INFINITY, f64::NEG_INFINITY);
    let mut t = 0.0f64;
    while t < n {
        let v1 = eval_curve(layer, target, t);
        let t2 = (n - 1.0).min(t + 1.0);
        let v2 = eval_curve(layer, target, t2);
        let dt = (t2 - t).max(1.0) / fps;
        let sp = (v2 - v1).abs() / dt;
        if sp > max_speed { max_speed = sp; }
        if v1 < min_val { min_val = v1; }
        if v1 > max_val { max_val = v1; }
        samples.push((t, v1, sp));
        t += step as f64;
    }
    if samples.last().map(|s| s.0 != n - 1.0).unwrap_or(true) {
        let vl = eval_curve(layer, target, n - 1.0);
        if vl < min_val { min_val = vl; }
        if vl > max_val { max_val = vl; }
        samples.push((n - 1.0, vl, 0.0));
    }
    for k in &keys {
        if k.v < min_val { min_val = k.v; }
        if k.v > max_val { max_val = k.v; }
    }
    if !min_val.is_finite() { min_val = 0.0; max_val = 100.0; }
    let pad = (max_val - min_val).max(1.0) * 0.14;
    SampleSeries { keys, samples, max_speed, min_v: min_val - pad, max_v: max_val + pad, n, fps }
}

/// 曲线编辑器每次绘制的返回事件。
#[derive(Clone, Debug, Default)]
pub struct GraphEditorResult {
    /// 点击关键帧后请求播放头跳转到的帧。
    pub seek_to: Option<f64>,
    /// 本帧是否写回了 `layer`（数值 / 帧位置 / 斜率 / 缓动）。
    pub changed: bool,
    /// 本次通过按钮或右键菜单应用的缓动预设名。
    pub ease_applied: Option<String>,
}

struct GraphPalette {
    kf_blue: Color32,
    kf_ease: Color32,
    curve: Color32,
    area: Color32,
    grid: Color32,
    outside: Color32,
    bg: Color32,
    bar: Color32,
    line: Color32,
    fg1: Color32,
    fg2: Color32,
    fg3: Color32,
    accent: Color32,
    accent_soft: Color32,
    fg_on_accent: Color32,
    playhead: Color32,
    handle_bg: Color32,
}

impl GraphPalette {
    fn from_tokens(t: &mw_ui_core::tokens::Tokens) -> Self {
        let dark = (t.bg_app.r() as u32 + t.bg_app.g() as u32 + t.bg_app.b() as u32) < 384;
        let kf_blue = if dark { Color32::from_rgb(0x4d, 0xb8, 0xff) } else { Color32::from_rgb(0x15, 0x8c, 0xba) };
        let kf_ease = if dark { Color32::from_rgb(0xed, 0xa6, 0x3b) } else { Color32::from_rgb(0xff, 0x85, 0x1b) };
        Self {
            kf_blue,
            kf_ease,
            curve: kf_blue,
            area: Color32::from_rgba_unmultiplied(kf_blue.r(), kf_blue.g(), kf_blue.b(), 40),
            grid: t.line2,
            outside: Color32::from_rgba_unmultiplied(t.bg_inverse.r(), t.bg_inverse.g(), t.bg_inverse.b(), 24),
            bg: t.bg_surface,
            bar: t.bg_sunken,
            line: t.line1,
            fg1: t.fg1,
            fg2: t.fg2,
            fg3: t.fg3,
            accent: t.accent,
            accent_soft: t.accent_soft,
            fg_on_accent: t.fg_on_accent,
            playhead: t.playhead,
            handle_bg: t.bg_surface,
        }
    }
}

fn fmt_num(v: f64) -> String {
    let a = v.abs();
    if a >= 100.0 { format!("{}", v.round() as i64) }
    else if a >= 10.0 { format!("{:.1}", v) }
    else { format!("{:.2}", v) }
}

fn text(ui: &Ui, pos: Pos2, s: &str, size: f32, color: Color32, align: Align2) {
    ui.painter().text(pos, align, s, FontId::proportional(size), color);
}

/// 绘制完整的 AE 关键帧曲线编辑器。
/// - `layer`：`None` 时显示空态提示；支持解码后图层 JSON（`keys`）或原始中文 `<compose>` 图层（`关键帧` / `extra.animTracks`）。
/// - `n`：合成总帧数；`fps`：帧率；`head`：当前播放头帧号；`work_area`：可选工作区 `(in, out)` 帧范围。
pub fn draw_graph_editor(
    ui: &mut Ui,
    t: &mw_ui_core::tokens::Tokens,
    layer: Option<&mut Value>,
    n: f64,
    fps: f64,
    head: f64,
    work_area: Option<(f64, f64)>,
    state: &mut GraphEditorState,
) -> GraphEditorResult {
    let pal = GraphPalette::from_tokens(t);
    let mut out = GraphEditorResult::default();
    let Some(layer) = layer else {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 80.0), Sense::hover());
        ui.painter().rect_filled(r, 3.0, pal.bg);
        text(ui, r.center(), "请先选择一个图层以查看速度 / 值曲线。", 12.0, pal.fg3, Align2::CENTER_CENTER);
        return out;
    };
    let n = n.max(2.0).floor();
    let fps = fps.max(1.0);
    let layer_name = layer.get("name").or_else(|| layer.get("名称")).and_then(Value::as_str).unwrap_or("图层").to_string();
    let options = prop_options(layer);
    let desc = resolve_option(layer, &options, state);
    let locked = layer_locked(layer);
    let mut switch_token: Option<String> = None;

    // 顶栏：标题 + 属性下拉 + 速度图/值图 + 缓动预设按钮 + 影响率信息。
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.add(egui::Label::new(egui::RichText::new(format!("图形编辑器 · {}", layer_name)).size(12.5).color(pal.fg1)).selectable(false));
        let unit_suffix = if desc.unit.is_empty() { String::new() } else { format!(" ({}{})", desc.unit, if state.mode == GraphMode::Speed { "/s" } else { "" }) };
        egui::ComboBox::from_id_salt(ui.id().with("ae_graph_prop"))
            .selected_text(format!("{}{}", desc.label, unit_suffix))
            .width(130.0)
            .show_ui(ui, |ui| {
                for o in &options {
                    if ui.selectable_label(o.token == desc.token, &o.label).clicked() { switch_token = Some(o.token.clone()); }
                }
            });
        for (m, label) in [(GraphMode::Speed, "速度图"), (GraphMode::Value, "值图")] {
            let on = state.mode == m;
            let col = if on { pal.fg_on_accent } else { pal.fg2 };
            let btn = egui::Button::new(egui::RichText::new(label).size(11.0).color(col)).fill(if on { pal.accent } else { pal.bar }).stroke(Stroke::new(1.0, pal.line));
            if ui.add(btn).clicked() {
                state.mode = m;
            }
        }
        ui.separator();
        let cur_keys = keys_of_target(layer, &desc.target);
        let active_e = active_ease(&cur_keys, state.selected_t.unwrap_or(head)).to_string();
        for preset in EASE_ORDER {
            let selected = active_e == preset;
            let btn = egui::Button::new(egui::RichText::new(preset).size(11.0).color(if selected { pal.kf_ease } else { pal.fg2 }))
                .fill(if selected { pal.accent_soft } else { pal.bg })
                .stroke(Stroke::new(1.0, if selected { pal.kf_ease } else { pal.line }));
            let target_t = pick_target_key(&cur_keys, head, state.selected_t);
            let tip = match target_t { Some(tt) => format!("应用到第 {} 帧（或最近前一关键帧）", tt.round() as i64), None => "至少需要 1 个关键帧".into() };
            if ui.add_enabled(!locked, btn).on_hover_text(tip).clicked() {
                if let Some(tt) = target_t {
                    if set_key_ease_preset(layer, &desc.target, tt, preset) {
                        out.changed = true;
                        out.ease_applied = Some(preset.to_string());
                        state.selected_t = Some(tt);
                    }
                }
            }
        }
    });
    if let Some(tok) = switch_token {
        state.prop_token = tok;
        state.explicit = true;
    }
    draw_plot(ui, &pal, layer, &desc, n, fps, head, work_area, state, locked, &mut out);
    out
}

fn pick_target_key(keys: &[Keyframe], head: f64, selected: Option<f64>) -> Option<f64> {
    if let Some(s) = selected { if keys.iter().any(|k| (k.t - s).abs() < 1e-6) { return Some(s); } }
    if let Some(k) = keys.iter().find(|k| (k.t - head).abs() < 1e-6) { return Some(k.t); }
    keys.iter().rev().find(|k| k.t <= head).map(|k| k.t).or_else(|| keys.first().map(|k| k.t))
}

fn active_ease<'a>(keys: &'a [Keyframe], t: f64) -> &'a str {
    keys.iter().find(|k| (k.t - t).abs() < 1e-6).or_else(|| keys.iter().rev().find(|k| k.t <= t)).or_else(|| keys.first())
        .map(|k| k.e.as_str()).unwrap_or("平滑")
}

fn draw_plot(
    ui: &mut Ui, pal: &GraphPalette, layer: &mut Value, desc: &PropOption,
    n: f64, fps: f64, head: f64, work_area: Option<(f64, f64)>,
    state: &mut GraphEditorState, locked: bool, out: &mut GraphEditorResult,
) {
    let data = sample_series(layer, &desc.target, n, fps);
    let has_motion = data.keys.len() >= 2;
    let mode = state.mode;
    let avail_w = ui.available_width().max(120.0);
    let h = (ui.available_height() - 26.0).clamp(170.0, 320.0);
    let (total_rect, _bg) = ui.allocate_exact_size(Vec2::new(avail_w, h + 26.0), Sense::hover());
    let pad_l = 46.0;
    let pad_r = 10.0;
    let pad_t = 8.0;
    let pad_b = 22.0;
    let top_band = 24.0;
    let plot = Rect::from_min_max(
        Pos2::new(total_rect.left() + pad_l, total_rect.top() + top_band + pad_t),
        Pos2::new(total_rect.right() - pad_r, total_rect.bottom() - pad_b),
    );
    let geom = GraphGeometry { plot, n: data.n, min_v: data.min_v, max_v: data.max_v, max_speed: data.max_speed };
    state.last_geometry = Some(geom);
    let plot_bg_resp = ui.interact(plot, ui.id().with("ae_plot_bg"), Sense::click());

    let active_key_t = pick_target_key(&data.keys, head, state.selected_t);
    let cur_e = active_key_t.map(|t| active_ease(&data.keys, t)).unwrap_or("平滑");
    let inf = ease_influence(cur_e);
    let inf_text = if has_motion {
        format!("当前缓动：{} · 影响率 {:.0}% / {:.0}%", cur_e, inf.0 * 100.0, inf.1 * 100.0)
    } else { "至少需要 2 个关键帧才能生成运动曲线".into() };
    let meta_right = match mode {
        GraphMode::Value => "拖动圆柄调速度 · Alt 单侧".into(),
        GraphMode::Speed => format!("峰值 {}{}/s · 右键改缓动", fmt_num(data.max_speed), desc.unit),
    };
    text(ui, Pos2::new(total_rect.left() + 6.0, total_rect.top() + 10.0), &inf_text, 10.5, pal.fg3, Align2::LEFT_CENTER);
    text(ui, Pos2::new(total_rect.right() - 6.0, total_rect.top() + 10.0), &meta_right, 10.5, pal.fg3, Align2::RIGHT_CENTER);

    let p = ui.painter().with_clip_rect(total_rect);
    p.rect_filled(total_rect.shrink(0.5), 3.0, pal.bg);
    p.rect_stroke(total_rect.shrink(0.5), 3.0, Stroke::new(1.0, pal.line));
    if let Some((wa_in, wa_out)) = work_area {
        let x1 = geom.x_of(wa_in).clamp(plot.left(), plot.right());
        let x2 = geom.x_of(wa_out.min(n - 1.0)).clamp(plot.left(), plot.right());
        p.rect_filled(Rect::from_min_max(Pos2::new(plot.left(), plot.top()), Pos2::new(x1, plot.bottom())), 0.0, pal.outside);
        p.rect_filled(Rect::from_min_max(Pos2::new(x2, plot.top()), Pos2::new(plot.right(), plot.bottom())), 0.0, pal.outside);
    }
    for frac in [0.0, 0.5, 1.0] {
        let y = plot.bottom() - frac as f32 * plot.height();
        p.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(0.8, pal.grid));
    }
    for i in 0..5 {
        let t_tick = (data.n - 1.0) * (i as f64 / 4.0);
        let x = geom.x_of(t_tick);
        p.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], Stroke::new(0.5, pal.grid));
        text(ui, Pos2::new(x, plot.bottom() + 11.0), &format!("{}", t_tick.round() as i64), 9.5, pal.fg3, Align2::CENTER_CENTER);
    }

    let y_top = if mode == GraphMode::Value { fmt_num(data.max_v) } else { fmt_num(data.max_speed) };
    let y_mid = if mode == GraphMode::Value { fmt_num((data.min_v + data.max_v) / 2.0) } else { fmt_num(data.max_speed / 2.0) };
    let y_bot = if mode == GraphMode::Value { fmt_num(data.min_v) } else { "0".into() };
    text(ui, Pos2::new(plot.left() - 6.0, plot.top()), &y_top, 10.0, pal.fg3, Align2::RIGHT_CENTER);
    text(ui, Pos2::new(plot.left() - 6.0, plot.center().y), &y_mid, 10.0, pal.fg3, Align2::RIGHT_CENTER);
    text(ui, Pos2::new(plot.left() - 6.0, plot.bottom()), &y_bot, 10.0, pal.fg3, Align2::RIGHT_CENTER);

    // 曲线折线与速度面积填充。
    let points: Vec<Pos2> = data.samples.iter().map(|&(t, v, sp)| {
        Pos2::new(geom.x_of(t), if mode == GraphMode::Value { geom.y_value(v) } else { geom.y_speed(sp) })
    }).collect();
    if has_motion && !points.is_empty() {
        if mode == GraphMode::Speed {
            let mut poly = points.clone();
            poly.push(Pos2::new(points.last().unwrap().x, plot.bottom()));
            poly.push(Pos2::new(points[0].x, plot.bottom()));
            p.add(egui::Shape::convex_polygon(poly, pal.area, Stroke::NONE));
        }
        p.add(egui::Shape::line(points, Stroke::new(2.4, pal.curve)));
    }

    // 收集控制柄与关键帧屏幕坐标，先做命中检测，再画柄线和方块。
    let plot_w_px = plot.width() as f64;
    let h_px = plot.height() as f64;
    let units_per_px = (data.max_v - data.min_v) / h_px.max(1.0);
    let frames_per_px = (data.n - 1.0) / plot_w_px;
    let alt = ui.input(|i| i.modifiers.alt);

    let mut arm_handles: Vec<(usize, i32, Pos2, Pos2)> = Vec::new();
    if mode == GraphMode::Value && !locked {
        for (idx, k) in data.keys.iter().enumerate() {
            let kpos = Pos2::new(geom.x_of(k.t), geom.y_value(k.v));
            for side in [-1i32, 1i32] {
                if default_arm_dt(&data.keys, idx, side, data.n, plot_w_px).is_none() { continue; }
                let slope = key_slope(&data.keys, idx, side);
                let dt = default_arm_dt(&data.keys, idx, side, data.n, plot_w_px).unwrap();
                let hx = geom.x_of(k.t + dt);
                let hy = geom.y_value(k.v + dt * slope).clamp(total_rect.top() + 6.0, total_rect.bottom() - 6.0);
                arm_handles.push((idx, side, kpos, Pos2::new(hx, hy)));
            }
        }
    }

    // 控制柄拖动（先画线和小圆点，再处理鼠标按下与拖动）。
    let mut hovered_handle: Option<Pos2> = None;
    for (idx, side, kpos, hpos) in &arm_handles {
        p.line_segment([*kpos, *hpos], Stroke::new(1.4, pal.kf_ease));
        p.circle(*hpos, 4.5, pal.kf_ease, Stroke::new(1.0, pal.handle_bg));
        let r = Rect::from_center_size(*hpos, Vec2::splat(14.0));
        let id = ui.id().with("ae_arm").with((idx * 2) + if *side > 0 { 1 } else { 0 }).with(state.prop_token.clone());
        let resp = ui.interact(r, id, Sense::click_and_drag());
        if resp.hovered() { hovered_handle = Some(*hpos); }
        if !locked {
            if resp.drag_started() {
                if let Some(st) = ArmDragStart::from_keys(&data.keys, *idx, *side, data.n, plot_w_px) {
                    state.arm_drag = Some(ArmDragSession { frame_t: data.keys[*idx].t, side: *side, start: st, press_pos: resp.interact_pointer_pos().unwrap_or(*hpos), moved: false });
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                }
            }
            if let Some(session) = state.arm_drag.clone() {
                if session.frame_t == data.keys[*idx].t && session.side == *side {
                    if resp.dragged() || (ui.input(|i| i.pointer.any_down()) && ui.input(|i| i.pointer.interact_pos().is_some())) {
                        if let Some(cur) = ui.input(|i| i.pointer.interact_pos()) {
                            let dx_px = (cur.x - session.press_pos.x) as f64;
                            let dy_px = (session.press_pos.y - cur.y) as f64; // 向上为正
                            if (cur - session.press_pos).length() >= 3.0 {
                                if let Some(s) = state.arm_drag.as_mut() { s.moved = true; }
                                if apply_handle_drag(layer, &desc.target, session.frame_t, &session.start, dx_px, dy_px, frames_per_px, units_per_px, alt) {
                                    out.changed = true;
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                                }
                            }
                        }
                    } else if session.moved {
                        state.arm_drag = None;
                    }
                }
            }
        }
    }
    if hovered_handle.is_some() { ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair); }

    // 关键帧方块（Web：linear 蓝色，其它缓动橙色；值图可上下拖改数值）。
    let mut context_menu_target: Option<(f64, Pos2)> = None;
    for (idx, k) in data.keys.iter().enumerate() {
        let pos = Pos2::new(geom.x_of(k.t), if mode == GraphMode::Value { geom.y_value(k.v) } else { plot.bottom() });
        let is_sel = state.selected_t.map(|st| (st - k.t).abs() < 1e-6).unwrap_or(false);
        let col = if k.e == "匀速" { pal.kf_blue } else { pal.kf_ease };
        let sz = if is_sel { 11.0 } else { 9.0 };
        p.rect_filled(Rect::from_center_size(pos, Vec2::splat(sz)), 1.0, col);
        p.rect_stroke(Rect::from_center_size(pos, Vec2::splat(sz)), 1.0, Stroke::new(if is_sel { 1.5 } else { 1.0 }, if is_sel { pal.fg1 } else { pal.handle_bg }));

        let hit = Rect::from_center_size(pos, Vec2::splat(18.0));
        let kid = ui.id().with("ae_kf").with(idx).with(data.keys[idx].t.to_bits()).with(state.prop_token.clone());
        let resp = ui.interact(hit, kid, Sense::click_and_drag());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(if mode == GraphMode::Value && !locked { egui::CursorIcon::ResizeVertical } else { egui::CursorIcon::PointingHand });
            let tip = match mode {
                GraphMode::Value => format!("第 {} 帧 · {}{} · {}（上下拖动改数值，右键改缓动）", k.t.round() as i64, fmt_num(k.v), desc.unit, k.e),
                GraphMode::Speed => format!("第 {} 帧 · {}（点击定位，右键改缓动）", k.t.round() as i64, k.e),
            };
            egui::show_tooltip_at_pointer(ui.ctx(), ui.layer_id(), kid.with("tip"), |ui| { ui.label(tip); });
        }
        if resp.clicked() {
            state.selected_t = Some(k.t);
            out.seek_to = Some(k.t);
        }
        if mode == GraphMode::Value && !locked {
            if resp.drag_started() {
                state.selected_t = Some(k.t);
                state.key_drag = Some(KeyDrag { frame_t: k.t, start_v: k.v, start_pos: resp.interact_pointer_pos().unwrap_or(pos), moved: false });
            }
            if let Some(kd) = state.key_drag.clone() {
                if (kd.frame_t - k.t).abs() < 1e-6 {
                    if resp.dragged() && ui.input(|i| i.pointer.button_down(egui::PointerButton::Primary)) {
                        if let Some(cur) = ui.input(|i| i.pointer.interact_pos()) {
                            let dy_px = (kd.start_pos.y - cur.y) as f64;
                            if (cur - kd.start_pos).length() >= 3.0 {
                                if let Some(s) = state.key_drag.as_mut() { s.moved = true; }
                                if set_key_value(layer, &desc.target, kd.frame_t, kd.start_v + dy_px * units_per_px) { out.changed = true; }
                            }
                        }
                    } else if kd.moved {
                        state.key_drag = None;
                    }
                }
            }
        }
        if resp.secondary_clicked() { context_menu_target = Some((k.t, pos)); }
    }

    // 右键缓动菜单（与 Web 右键菜单一致，切换时清理 slopeIn/slopeOut）。
    let secondary_open = ui.input(|i| {
        i.events.iter().any(|e| matches!(e, egui::Event::PointerButton { button: egui::PointerButton::Secondary, pressed: true, pos, .. } if plot.contains(*pos)))
    });
    if context_menu_target.is_some() || secondary_open {
        ui.data_mut(|d| {
            d.insert_temp(egui::Id::new("ae_ctx_open").with(ui.id()), ui.input(|i| i.time));
            if let Some(t) = context_menu_target.map(|(t, _)| t).or_else(|| active_key_t) { d.insert_temp(egui::Id::new("ae_ctx_target").with(ui.id()), t); }
        });
    }
    let menu_t = ui.data_mut(|d| d.get_temp::<f64>(egui::Id::new("ae_ctx_target").with(ui.id())));
    let opened_t = ui.data_mut(|d| d.get_temp::<f64>(egui::Id::new("ae_ctx_open").with(ui.id())).unwrap_or(-100.0));
    if ui.input(|i| i.time) - opened_t < 30.0 {
        let pos = context_menu_target.map(|(_, p)| p).or_else(|| ui.input(|i| i.pointer.interact_pos())).unwrap_or(plot.center());
        egui::Area::new(ui.id().with("ae_ease_ctx_popup")).order(egui::Order::Foreground).fixed_pos(pos + Vec2::new(4.0, -4.0)).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                for preset in EASE_ORDER {
                    if ui.add_enabled(!locked, egui::Button::new(format!("缓动：{}", preset))).clicked() {
                        if let Some(tt) = menu_t {
                            if set_key_ease_preset(layer, &desc.target, tt, preset) {
                                out.changed = true;
                                out.ease_applied = Some(preset.to_string());
                                state.selected_t = Some(tt);
                            }
                        }
                        ui.data_mut(|d| d.insert_temp(egui::Id::new("ae_ctx_open").with(ui.id()), -100.0));
                        ui.close_menu();
                    }
                }
            });
        });
    }

    // 播放头竖线与绘图区点击定位（对齐 Web cm-g-needle）。
    let nx = geom.x_of(head).clamp(plot.left(), plot.right());
    p.line_segment([Pos2::new(nx, plot.top() - 4.0), Pos2::new(nx, plot.bottom() + 4.0)], Stroke::new(1.6, pal.playhead));
    if plot_bg_resp.clicked() {
        if let Some(pos) = plot_bg_resp.interact_pointer_pos() {
            let t = geom.t_at(pos.x).round().clamp(0.0, n - 1.0);
            out.seek_to = Some(t);
        }
    }
}
