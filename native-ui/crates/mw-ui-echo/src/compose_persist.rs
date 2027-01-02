//! `<compose>` 行持久化闭环：图层属性 + 联合关键帧 + 逐属性曲线（`extra.animTracks` 含 Hermite 斜率）+ 特效栈。
//! 写出格式与 Web `rules.rs::encode` / `containers.js` 完全兼容：
//! - 中文键：`编号/名称/类型/素材/入点/出点/隐藏/锁定/镜像/混合/预设/对象/参数/关键帧/关键帧编号`；
//! - Web `layer.extra` 在内核 encode 时平铺到图层顶层（decode 时收进 `layer.extra`），所以 `animTracks` 与 `fx`
//!   写在图层对象顶层，Web `PropTracks` / 像素舞台可直接读取；
//! - 原生私有往返信息（`curve_json` 原文、`props_anim` 秒表、`prop_keys` 秒标记、`effects` 特效栈、精确浮点变换值）
//!   放在图层顶层扩展键 `nativeComp`（内核 `extra()` 未知键自动透传）与文档顶层 `nativeCompMeta`，不干扰 Web 渲染。
use super::{LayerFx, StageLayer};
use mw_ui_core::state::AppState;
use serde_json::{json, Map, Value};

pub const FPS: f32 = 30.0;
const TYPES: [&str; 8] = ["场景", "角色", "常驻立绘", "视频", "文字", "音效", "效果", "组合"];
const PROP_IDS: [&str; 4] = ["x", "y", "s", "r"];
const NATIVE_LAYER_KEY: &str = "nativeComp";

fn n(v: Option<&Value>, d: f64) -> f64 {
    v.and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(d)
}
fn clamp_frames(a: f32, b: f32, dur_frames: i64) -> (i64, i64) {
    let a = (a * FPS).round().clamp(0.0, (dur_frames - 1).max(0) as f32) as i64;
    let b = (b * FPS).round().max(a as f32 + 1.0).min(dur_frames.max(1) as f32) as i64;
    (a, b)
}
fn fx_row(frame: i64, kx: f64, ky: f64, ks: f64, kr: f64, ko: f64, e: &str) -> Value {
    json!([frame, (kx * 100.0).round() / 100.0, (ky * 100.0).round() / 100.0, (ks * 100.0).round() / 100.0, (kr * 1000.0).round() / 1000.0, (ko * 100.0).round() / 100.0, if e.is_empty() { "平滑" } else { e }])
}

/// 从 `curve_json` 取某属性已有的轨道关键帧 JSON（兼容 `extra.animTracks` 与顶层 `animTracks`）。
fn track_keys_value(curve: &Value, prop: &str) -> Option<Value> {
    let roots = [curve.get("extra").and_then(|e| e.get("animTracks")), curve.get("animTracks")];
    for r in roots.into_iter().flatten() {
        if let Some(ks) = r.get(prop).and_then(|t| t.get("keys")).and_then(Value::as_array) {
            if !ks.is_empty() {
                return Some(Value::Array(ks.clone()));
            }
        }
    }
    None
}

fn legacy_keys(curve: &Value) -> Vec<Value> {
    curve.get("keys").or_else(|| curve.get("关键帧")).and_then(Value::as_array).cloned().unwrap_or_default()
}

fn static_pose(l: &StageLayer) -> [f64; 5] {
    // Web 画布绝对坐标与百分比
    [960.0 + l.x as f64, 540.0 + l.y as f64, l.scale as f64 * 100.0, l.rot as f64, l.opacity as f64]
}

/// 生成 Web 兼容的 `关键帧` 联合数组 `[t,x,y,s,r,o,e,v?]`。
/// 优先使用 `curve_json` 的联合关键帧；否则按秒表开启的 `prop_keys`（秒）或静态起止点生成。
fn build_joint_keys(l: &StageLayer, a: i64, b: i64) -> Vec<Value> {
    let base = static_pose(l);
    let mut rows: std::collections::BTreeMap<i64, [f64; 5]> = std::collections::BTreeMap::new();
    let mut extra_vals: std::collections::BTreeMap<i64, Map<String, Value>> = std::collections::BTreeMap::new();
    let mut eases: std::collections::HashMap<i64, String> = std::collections::HashMap::new();
    let legacy = legacy_keys(&l.curve_json);
    for row in &legacy {
        let (t, vals, e, vmap) = if let Some(arr) = row.as_array() {
            if arr.len() < 6 { continue; }
            (n(arr.first(), 0.0).round() as i64,
             [n(arr.get(1), base[0]), n(arr.get(2), base[1]), n(arr.get(3), base[2]), n(arr.get(4), base[3]), n(arr.get(5), base[4])],
             arr.get(6).and_then(Value::as_str).unwrap_or("平滑").to_string(),
             arr.get(7).and_then(Value::as_object).cloned())
        } else {
            let Some(obj) = row.as_object() else { continue };
            let t = n(obj.get("t"), f64::NAN);
            if !t.is_finite() { continue; }
            (t.round() as i64,
             [obj.get("x").map(|v| n(Some(v), base[0])).unwrap_or(base[0]), obj.get("y").map(|v| n(Some(v), base[1])).unwrap_or(base[1]),
              obj.get("s").map(|v| n(Some(v), base[2])).unwrap_or(base[2]), obj.get("r").map(|v| n(Some(v), base[3])).unwrap_or(base[3]),
              obj.get("o").map(|v| n(Some(v), base[4])).unwrap_or(base[4])],
             obj.get("e").and_then(Value::as_str).unwrap_or("平滑").to_string(),
             obj.get("v").and_then(Value::as_object).cloned())
        };
        rows.insert(t, vals);
        eases.insert(t, e);
        if let Some(vm) = vmap { extra_vals.insert(t, vm); }
    }
    if legacy.is_empty() {
        let mut times = vec![a, (b - 1).max(a)];
        for i in 0..4 {
            if l.props_anim[i] {
                for &sec in &l.prop_keys[i] { times.push((sec * FPS).round().clamp(a as f32, (b - 1) as f32) as i64); }
            }
        }
        for t in times { rows.entry(t).or_insert(base); eases.entry(t).or_insert("平滑".into()); }
    }
    // 逐属性轨道（含不透明度 o，v0.2.1 录制关键帧会写到 o）同步进 Web 联合关键帧数组。
    for (i, prop) in ["x", "y", "s", "r", "o"].iter().enumerate() {
        if let Some(tks) = track_keys_value(&l.curve_json, prop) {
            if let Some(arr) = tks.as_array() {
                for tk in arr {
                    let t = n(tk.get("t"), a as f64).round() as i64;
                    let raw_v = n(tk.get("v"), 0.0);
                    let v = if i < 2 { raw_v + [960.0, 540.0][i] } else { raw_v };
                    rows.entry(t).or_insert(base)[i] = v;
                    if let Some(e) = tk.get("e").and_then(Value::as_str) { eases.entry(t).or_insert_with(|| e.to_string()); }
                }
            }
        }
    }
    let mut out = Vec::new();
    for (t, vals) in &rows {
        if *t < a || *t >= b { continue; }
        let e = eases.get(t).map(String::as_str).unwrap_or("平滑");
        let mut row = fx_row(*t, vals[0], vals[1], vals[2], vals[3], vals[4], e);
        if let Some(vm) = extra_vals.get(t).filter(|m| !m.is_empty()) { row[7] = Value::Object(vm.clone()); }
        out.push(row);
    }
    if out.is_empty() { out.push(fx_row(a, base[0], base[1], base[2], base[3], base[4], "平滑")); }
    out
}

fn fx_params_map(fx: &LayerFx) -> Value {
    let mut m = Map::new();
    for (k, v) in &fx.params { m.insert(k.clone(), json!(v.to_string())); }
    Value::Object(m)
}

/// 编码单个图层为 Web `<compose>` 图层对象（额外携带顶层 `animTracks` 与私有 `nativeComp` 元数据）。
pub fn encode_layer_to_compose_json(layer: &StageLayer, index: usize, dur_frames: i64) -> Value {
    encode_layer_with_id(layer, (index + 1) as u64, dur_frames)
}

fn encode_layer_with_id(l: &StageLayer, id: u64, dur_frames: i64) -> Value {
    let a_raw = (l.start * FPS).round().max(0.0);
    let a = (a_raw.min((dur_frames - 1).max(0) as f32)) as i64;
    let b = (l.end * FPS).round().max(a as f32 + 1.0).min(dur_frames.max(1) as f32) as i64;
    let kind = if TYPES.contains(&l.kind.as_str()) { l.kind.as_str() } else { "场景" };
    let keys = build_joint_keys(l, a, b);
    let mut obj = json!({
        "编号": id,
        "名称": l.name,
        "类型": kind,
        "素材": l.src,
        "入点": a,
        "出点": b,
        "关键帧": keys,
    });
    if l.lock { obj["锁定"] = json!(true); }
    if !l.visible { obj["隐藏"] = json!(true); }
    if !l.fx.is_empty() { obj["预设"] = json!(l.fx); }
    // Web extra 平铺：顶层 animTracks 由 rules.rs::decode 收进 layer.extra.animTracks，PropTracks 直接读取。
    let at = l.curve_json.get("extra").and_then(|e| e.get("animTracks"))
        .or_else(|| l.curve_json.get("animTracks"));
    if let Some(t) = at.filter(|v| v.is_object()) { obj["animTracks"] = web_anim_tracks(t); }
    if let Some(p) = l.curve_json.get("p").and_then(Value::as_object).filter(|m| !m.is_empty()) {
        let mut params = Map::new();
        for (k, v) in p {
            if !["x", "y", "s", "r", "o"].contains(&k.as_str()) {
                // 字符串参数（LUT look / lutdata）原样写入，不能带 JSON 引号；数字按 Web 习惯字符串化。
                let s = match v {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    Value::Bool(b) => b.to_string(),
                    other => other.to_string(),
                };
                params.insert(k.clone(), json!(s));
            }
        }
        if !params.is_empty() { obj["参数"] = Value::Object(params); }
    }
    obj[NATIVE_LAYER_KEY] = json!({
        "id": l.id, "fx": l.fx, "curve": l.curve_json,
        "propsAnim": l.props_anim, "propKeys": l.prop_keys,
        "effects": l.effects.iter().map(fx_to_json).collect::<Vec<_>>(),
        "pose": [l.x, l.y, l.scale, l.rot, l.opacity],
    });
    obj
}

fn fx_to_json(fx: &LayerFx) -> Value {
    json!({"name": fx.name, "fxId": fx.fx_id, "anim": fx.anim, "keys": fx.keys, "params": fx.params})
}

/// 把原生 `curve_json` 的 `animTracks`（x/y 为相对中心偏移）转成 Web 绝对画布坐标的 `animTracks`。
fn web_anim_tracks(at: &Value) -> Value {
    let mut out = at.clone();
    if let Some(obj) = out.as_object_mut() {
        for (prop, base) in [("x", 960.0), ("y", 540.0)] {
            if let Some(ks) = obj.get_mut(prop).and_then(|t| t.get_mut("keys")).and_then(Value::as_array_mut) {
                for k in ks.iter_mut() {
                    if let Some(v) = k.get("v").and_then(Value::as_f64) { k["v"] = json!(v + base); }
                }
            }
        }
    }
    out
}

/// 把 Web 图层顶层/ extra.animTracks（绝对画布坐标）转回原生相对中心偏移的轨道对象。
fn native_anim_tracks(obj: &Value) -> Value {
    let at = obj.get("extra").and_then(|e| e.get("animTracks")).or_else(|| obj.get("animTracks"));
    let mut out = at.cloned().unwrap_or_else(|| json!({}));
    if let Some(m) = out.as_object_mut() {
        for (prop, base) in [("x", 960.0), ("y", 540.0)] {
            if let Some(ks) = m.get_mut(prop).and_then(|t| t.get_mut("keys")).and_then(Value::as_array_mut) {
                for k in ks.iter_mut() {
                    if let Some(v) = k.get("v").and_then(Value::as_f64) { k["v"] = json!(v - base); }
                }
            }
        }
    }
    out
}

/// 编码整份草稿为 `<compose>:name=...,time=(0,帧数),data={...}` 行（30fps）。
pub fn encode_compose_line(layers: &[StageLayer], name: &str, dur_sec: f32) -> String {
    encode_compose_line_fps(layers, name, dur_sec, FPS)
}

pub fn encode_compose_line_fps(layers: &[StageLayer], name: &str, dur_sec: f32, fps: f32) -> String {
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { FPS };
    let frames = (dur_sec.max(0.1) * fps).round().clamp(1.0, 144000.0) as i64;
    let mut layer_objs: Vec<Value> = Vec::new();
    let mut next_id = 1u64;
    let mut assigned_ids: Vec<u64> = Vec::new();
    for l in layers {
        let mut obj = encode_layer_with_id(l, next_id, frames);
        // 参数里带上 effects 参数（字符串化，内核 `参数` 规则兼容）
        if !l.effects.is_empty() {
            let mut params = obj.get("参数").and_then(Value::as_object).cloned().unwrap_or_default();
            for fx in &l.effects {
                if let Some(pm) = fx_params_map(fx).as_object() {
                    for (k, v) in pm { params.entry(format!("{}_{}", fx.fx_id.replace('.', "_"), k)).or_insert(v.clone()); }
                }
            }
            obj["参数"] = Value::Object(params);
        }
        assigned_ids.push(l.id);
        layer_objs.push(obj);
        next_id += 1;
    }
    // Web `framePlan` 通过独立 `类型:"效果"` 图层（`预设`=fx、`对象`=目标图层编号）实现图层特效栈，
    // 同时保留 `nativeComp.effects` 供原生解码精确还原 `StageLayer.effects`。
    let base_count = layer_objs.len();
    for (i, l) in layers.iter().enumerate() {
        let target_id = i + 1;
        let start_f = (l.start * fps).round().max(0.0) as i64;
        let end_f = ((l.end * fps).round().max(start_f as f32 + 1.0)) as i64;
        for fx in &l.effects {
            if fx.fx_id.trim().is_empty() { continue; }
            let a = start_f.clamp(0, frames - 1);
            let b = end_f.clamp(a + 1, frames);
            let mut params = Map::new();
            for (k, v) in &fx.params { params.insert(k.clone(), json!(v.to_string())); }
            // 调色色表：把图层 `p.look` / `p.lutdata` 带到派生的 `cine.lut` 效果层参数，Web/内核按此应用色表。
            if fx.fx_id == "cine.lut" {
                if let Some(p) = l.curve_json.get("p") {
                    if let Some(look) = p.get("look").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                        params.insert("look".into(), json!(look));
                    }
                    if let Some(raw) = p.get("lutdata").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                        params.insert("lutdata".into(), json!(raw));
                    }
                }
            }
            let mut obj = json!({
                "编号": next_id, "名称": fx.name, "类型": "效果", "素材": fx.fx_id,
                "入点": a, "出点": b, "预设": fx.fx_id, "对象": target_id,
                "关键帧": [fx_row(a, 960.0, 540.0, 100.0, 0.0, 100.0, "平滑")],
            });
            if !params.is_empty() { obj["参数"] = Value::Object(params); }
            obj["hidden"] = json!(false);
            obj[NATIVE_LAYER_KEY] = json!({"derivedEffect": true, "owner": target_id, "fxId": fx.fx_id});
            layer_objs.push(obj);
            next_id += 1;
        }
    }
    let _ = base_count;
    let _ = assigned_ids;
    let clean_name = name.replace(['\n', '\r'], " ");
    let name_tok = quote_name(&clean_name);
    let data = json!({
        "版本": 2, "schemaVersion": 2, "docId": format!("native-{}", clean_name.chars().count()),
        "帧率": fps, "自由叠放": true, "图层": layer_objs,
    });
    format!("<compose>:name={},time=(0,{}),data={}", name_tok, frames, data)
}

fn quote_name(name: &str) -> String {
    if name.is_empty() || name.contains([',', '，', '"', '\'', '=', '(', ')', '<', '>']) || name.trim() != name {
        serde_json::to_string(name).unwrap_or_else(|_| name.to_string())
    } else {
        name.to_string()
    }
}

/// 解析 `<compose>` 行头：`name`、`(start_frame, end_frame)`、`data` JSON 文本。
pub fn parse_compose_parts(line: &str) -> Option<(String, i64, i64, Value)> {
    let t = line.trim();
    let body = t.strip_prefix("<compose>:")?;
    let mut name: Option<String> = None;
    let mut range: Option<(i64, i64)> = None;
    let mut data: Option<Value> = None;
    for tok in split_top(body) {
        let (k, v) = tok.split_once('=')?;
        let (k, v) = (k.trim(), v.trim());
        match k {
            "name" => name = Some(decode_name_token(v)),
            "time" | "时间" => {
                let inner = v.strip_prefix('(').or_else(|| v.strip_prefix('（'))?
                    .strip_suffix(')').or_else(|| v.strip_suffix('）'))?;
                let mut it = split_top(inner).into_iter();
                let s = it.next()?.trim().parse::<f64>().ok()? as i64;
                let e = it.next()?.trim().parse::<f64>().ok()? as i64;
                if e <= s || s < 0 || e > 144000 { return None; }
                range = Some((s, e));
            }
            "data" => data = Some(serde_json::from_str(v).ok()?),
            _ => return None,
        }
    }
    let (s, e) = range?;
    let data = data?;
    if name.as_deref().unwrap_or("").is_empty() { return None; }
    Some((name.unwrap(), s, e, data))
}

fn decode_name_token(raw: &str) -> String {
    if (raw.starts_with('"') && raw.ends_with('"')) || (raw.starts_with('\'') && raw.ends_with('\'')) {
        if let Ok(s) = serde_json::from_str::<String>(raw) { return s; }
        return raw[1..raw.len().saturating_sub(1)].to_string();
    }
    raw.to_string()
}

/// 按顶层逗号切分参数（跳过 `{}` / `[]` / `()` 嵌套与引号字符串内的逗号，兼容中文逗号）。
fn split_top(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    for (i, ch) in s.char_indices() {
        if in_str {
            if esc { esc = false; } else if ch == char::from(92) { esc = true; } else if ch == '"' { in_str = false; }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' | '[' | '(' => depth += 1,
            '}' | ']' | ')' => depth -= 1,
            ',' | '，' if depth <= 0 => { out.push(s[start..i].to_string()); start = i + ch.len_utf8(); }
            _ => {}
        }
    }
    if start <= s.len() { out.push(s[start..].to_string()); }
    out
}

fn layer_from_json(o: &Value, fallback_idx: usize, dur_frames: i64) -> StageLayer {
    let kind = o.get("类型").or_else(|| o.get("type")).and_then(Value::as_str).unwrap_or("场景").to_string();
    let src = o.get("素材").or_else(|| o.get("src")).and_then(Value::as_str).unwrap_or("").to_string();
    let fx = o.get("预设").or_else(|| o.get("fx")).and_then(Value::as_str).unwrap_or("").to_string();
    let a_f = o.get("入点").or_else(|| o.get("a")).and_then(Value::as_f64).unwrap_or(0.0);
    let b_f = o.get("出点").or_else(|| o.get("b")).and_then(Value::as_f64).unwrap_or(dur_frames as f64);
    let start = (a_f / FPS as f64) as f32;
    let end = (b_f.max(a_f + 1.0) / FPS as f64) as f32;
    let name = o.get("名称").or_else(|| o.get("name")).and_then(Value::as_str).unwrap_or(&kind).to_string();
    let visible = !(o.get("隐藏").or_else(|| o.get("hidden")).and_then(Value::as_bool).unwrap_or(false));
    let lock = o.get("锁定").or_else(|| o.get("lock")).and_then(Value::as_bool).unwrap_or(false);

    let mut curve = o.clone();
    if curve.get("extra").is_none() {
        if let Some(at) = o.get("animTracks") {
            curve["extra"] = json!({"animTracks": at.clone()});
        }
    }
    // 外部 Web `<compose>` 行把参数（含色表 look / lutdata）放在 `参数` 对象里；原生侧统一读 `p.*`。
    if let Some(pv) = o.get("参数").and_then(Value::as_object) {
        for key in ["look", "lutdata"] {
            if let Some(val) = pv.get(key) {
                if !curve.get("p").map(|v| v.is_object()).unwrap_or(false) {
                    curve["p"] = json!({});
                }
                if curve.get("p").and_then(|p| p.get(key)).is_none() {
                    curve["p"][key] = val.clone();
                }
            }
        }
    }
    // 还原原生相对中心偏移的 extra.animTracks 与曲线
    let native_at = native_anim_tracks(o);
    if native_at.as_object().map(|m| !m.is_empty()).unwrap_or(false) {
        curve["extra"] = json!({"animTracks": native_at});
        if let Some(m) = curve.as_object_mut() { m.remove("animTracks"); }
    }

    let mut props_anim = [false; 4];
    let mut prop_keys: [Vec<f32>; 4] = Default::default();
    let mut pose = [
        o.get("x").and_then(Value::as_f64).unwrap_or_else(|| first_legacy_col(o, 1, 0.0)) as f32,
        o.get("y").and_then(Value::as_f64).unwrap_or_else(|| first_legacy_col(o, 2, 0.0)) as f32,
        (o.get("s").and_then(Value::as_f64).unwrap_or_else(|| first_legacy_col(o, 3, 100.0)) / 100.0) as f32,
        o.get("r").and_then(Value::as_f64).unwrap_or_else(|| first_legacy_col(o, 4, 0.0)) as f32,
        o.get("o").and_then(Value::as_f64).unwrap_or_else(|| first_legacy_col(o, 5, 100.0)) as f32,
    ];
    let mut effects: Vec<LayerFx> = Vec::new();
    if let Some(nc) = o.get(NATIVE_LAYER_KEY) {
        if let Some(p) = nc.get("pose").and_then(Value::as_array) {
            for (i, slot) in pose.iter_mut().enumerate() { if let Some(v) = p.get(i).and_then(Value::as_f64) { *slot = v as f32; } }
        }
        if let Some(c) = nc.get("curve").filter(|v| v.is_object()) {
            curve = c.clone();
            // curve_json 已是原生偏移坐标，直接用原文；上方转换的轨道不覆盖原文。
        }
        if let Some(pa) = nc.get("propsAnim").and_then(Value::as_array) {
            for (i, b) in pa.iter().take(4).enumerate() { props_anim[i] = b.as_bool().unwrap_or(false); }
        }
        if let Some(pk) = nc.get("propKeys").and_then(Value::as_array) {
            for (i, arr) in pk.iter().take(4).enumerate() {
                if let Some(a) = arr.as_array() { prop_keys[i] = a.iter().filter_map(Value::as_f64).map(|v| v as f32).collect(); }
            }
        }
        if let Some(effs) = nc.get("effects").and_then(Value::as_array) {
            for e in effs {
                effects.push(LayerFx {
                    name: e.get("name").and_then(Value::as_str).unwrap_or("效果").to_string(),
                    fx_id: e.get("fxId").and_then(Value::as_str).unwrap_or("").to_string(),
                    anim: e.get("anim").and_then(Value::as_bool).unwrap_or(false),
                    keys: e.get("keys").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).map(|v| v as f32).collect()).unwrap_or_default(),
                    params: e.get("params").and_then(Value::as_array).map(|a| a.iter().filter_map(|p| {
                        let pair = p.as_array()?; Some((pair.first()?.as_str()?.to_string(), pair.get(1)?.as_f64()? as f32))
                    }).collect()).unwrap_or_default(),
                });
            }
        }
    } else {
        // 非本工具原生编码的外部行：从关键帧/轨道推导语义（x/y 画布坐标 → 偏移）
        pose[0] -= 960.0; pose[1] -= 540.0;
        for (i, col) in [1usize, 2, 3, 4].iter().enumerate() {
            let keys: Vec<f64> = legacy_or_keys(o).iter().map(|r| {
                if r.is_array() { r.get(*col).and_then(Value::as_f64).unwrap_or(pose[i] as f64) } else { r.get(PROP_IDS[i]).and_then(Value::as_f64).unwrap_or(pose[i] as f64) }
            }).collect();
            if keys.len() > 1 || curve.get("extra").and_then(|e| e.get("animTracks")).and_then(|a| a.get(PROP_IDS[i])).is_some() {
                props_anim[i] = true;
                prop_keys[i] = legacy_or_keys(o).iter().map(|r| {
                    let t = if r.is_array() { r.get(0).and_then(Value::as_f64).unwrap_or(0.0) } else { r.get("t").and_then(Value::as_f64).unwrap_or(0.0) };
                    (t / FPS as f64) as f32
                }).collect();
            }
        }
    }
    let id = o.get(NATIVE_LAYER_KEY).and_then(|n| n.get("id")).and_then(Value::as_u64)
        .or_else(|| o.get("编号").and_then(Value::as_u64)).unwrap_or((fallback_idx + 1) as u64);
    let fx_val = if fx.is_empty() { o.get(NATIVE_LAYER_KEY).and_then(|n| n.get("fx")).and_then(Value::as_str).unwrap_or("").to_string() } else { fx };
    StageLayer {
        id, name, kind, src, fx: fx_val, visible, lock,
        x: pose[0], y: pose[1], scale: pose[2], rot: pose[3], opacity: pose[4], start, end,
        props_anim, prop_keys, effects, curve_json: curve,
    }
}

fn legacy_or_keys(o: &Value) -> Vec<Value> {
    o.get("关键帧").or_else(|| o.get("keys")).and_then(Value::as_array).cloned().unwrap_or_default()
}
fn first_legacy_col(o: &Value, col: usize, d: f64) -> f64 {
    legacy_or_keys(o).first().and_then(|r| if r.is_array() { r.get(col).and_then(Value::as_f64) } else { r.get(["t", "x", "y", "s", "r", "o"][col]).and_then(Value::as_f64) }).unwrap_or(d)
}

/// 从 `<compose>` 的 `data` JSON 还原 `Vec<StageLayer>`（跳过由 `effects` 派生出来的独立效果图层，避免重复）。
pub fn decode_layers_from_compose_data(data: &Value, dur_frames: i64) -> Vec<StageLayer> {
    let arr = data.get("图层").or_else(|| data.get("layers")).and_then(Value::as_array).cloned().unwrap_or_default();
    let mut out = Vec::new();
    for (i, o) in arr.iter().enumerate() {
        // 跳过由 l.effects 展开的附属效果图层（主图层已通过 nativeComp.effects 完整还原）
        if o.get(NATIVE_LAYER_KEY).and_then(|n| n.get("derivedEffect")).and_then(Value::as_bool) == Some(true) {
            continue;
        }
        out.push(layer_from_json(o, out.len().max(i), dur_frames));
    }
    out
}

/// 从整行 `<compose>` 文本解析出图层列表与时长（秒）。
pub fn decode_compose_line(line: &str) -> Option<(Vec<StageLayer>, f32)> {
    let (_, s, e, data) = parse_compose_parts(line)?;
    let n = (e - s).max(1);
    Some((decode_layers_from_compose_data(&data, n), n as f32 / FPS))
}

use super::CompLocal as CompLocalType; type CompLocal = CompLocalType;
use std::sync::{Mutex, OnceLock};

fn pending_slot() -> &'static Mutex<Option<CompLocal>> {
    static SLOT: OnceLock<Mutex<Option<CompLocal>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// 把一行 `<compose>` 应用进 `local`（图层、曲线、选中项、名称与时长秒数）。
pub fn apply_compose_line_to_local(local: &mut CompLocal, line: &str) -> bool {
    let Some((name, s, e, data)) = parse_compose_parts(line) else { return false };
    let n = (e - s).max(1);
    let layers = decode_layers_from_compose_data(&data, n);
    let dur_sec = (n as f32 / FPS).round();
    local.layers = layers;
    local.sel_layer = 0;
    local.head_sec = 0.0;
    local.next_layer_id = local.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
    local.on_stage = vec![true; local.layers.len()];
    local.dirty = false;
    local.saved_snapshot = format!("{}|{:.2}", name, dur_sec);
    Some(local).map(|l| { l.comp_dur = format!("{:.2}", dur_sec); }).unwrap();
    true
}

/// 仅接收 `AppState` 的公开入口：从 `st.rgl` 当前选中行（或其上一行）解析 `<compose>` 行。
/// 解析成功后暂存到待消费队列，`composer::draw` 下一帧会把它合入会话 `local`（同时更新标题/时长输入框）；
/// 也可配合 `take_pending_compose_load()` 立即取走结果（供测试与无头工具使用）。
pub fn load_compose_from_line(st: &mut AppState) -> bool {
    let lines: Vec<String> = st.rgl.lines().map(str::to_string).collect();
    let total = lines.len();
    if total == 0 { return false; }
    let sel = st.selection_line.min(total - 1);
    let candidates = [Some(sel), sel.checked_sub(1), Some(sel + 1).filter(|i| *i < total)];
    for idx in candidates.into_iter().flatten() {
        let line = &lines[idx];
        if !line.trim_start().starts_with("<compose>:") { continue; }
        if let Some((layers, dur_sec)) = decode_compose_line(line) {
            let mut local = CompLocal::default();
            let name = parse_compose_parts(line).map(|p| p.0).unwrap_or_else(|| "未命名演出".into());
            let _ = apply_compose_line_to_local(&mut local, line);
            local.layers = layers;
            local.link_line = idx + 1;
            local.saved_snapshot = format!("{}|{:.2}", name, dur_sec);
            local.dirty = false;
            if let Ok(mut slot) = pending_slot().lock() { *slot = Some(local); }
            st.selection_line = idx;
            return true;
        }
    }
    false
}

/// 取出由 `load_compose_from_line` 暂存的草稿（返回 `(图层, 标题, 时长秒)`）。
pub fn take_pending_compose_load() -> Option<(Vec<StageLayer>, String, f32, usize)> {
    let local = pending_slot().lock().ok()?.take()?;
    let dur = super::duration_sec(&local.comp_dur);
    let name = local.saved_snapshot.split('|').next().unwrap_or("未命名演出").to_string();
    Some((local.layers, name, dur, local.link_line))
}

/// 便捷方法：从 `st.rgl` 指定 1 基行号加载 `<compose>` 到待消费队列。
pub fn load_compose_at_line(st: &mut AppState, one_based_line: usize) -> bool {
    let prev = st.selection_line;
    st.selection_line = one_based_line.saturating_sub(1);
    let ok = load_compose_from_line(st);
    if !ok { st.selection_line = prev; }
    ok
}
