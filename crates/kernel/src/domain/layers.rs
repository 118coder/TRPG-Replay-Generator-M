//! 图层/zorder 纯领域规则：回声工坊默认层序、动态/常驻槽位上限与解析。
//!
//! 本模块的规则本体只依赖标准库，不引用 HTTP 或渲染设施；内核编译、导出、
//! 服务端与前端共享同一份规则真值。公共路径由 `crate::model` 重导出保持稳定。
//! 文末 `dispatch` 用 serde_json 把同一批纯函数暴露成 `layers.*` op，经 `rules::dispatch`
//! 同时提供给浏览器 WASM 与 `/api/rules`；前端 `echo-order.js` 只保留 DOM 预览与缓存，不再自算层序。

/// 回声工坊 `ProjConfig.py` 的默认图层顺序（从下到上）：
/// `BG2,BG1,Am3,Am2,Am1,AmS,Bb,BbS`。
/// 内核、服务、RGPJ 导入导出与前端共用这一份基准，不再各自维护。
pub const ECHO_DEFAULT_ZORDER: &[&str] = &[
    "BG2", "BG1", "Am3", "Am2", "Am1", "AmS", "Bb", "BbS",
];

/// 回声默认 `Zorder` 的独立副本。
pub fn echo_default_zorder() -> Vec<String> {
    ECHO_DEFAULT_ZORDER.iter().map(|s| (*s).to_string()).collect()
}

/// 一行对话最多同时出场的角色数：`Am1` … `Am10`。
pub const MAX_DYNAMIC_CHARACTERS: usize = 10;
/// 同时常驻的立绘 / 气泡上限：`AmS1` … `AmS8`、`BbS1` … `BbS8`。
pub const MAX_PERSISTENT_SPRITES: usize = 8;
pub const MAX_PERSISTENT_BUBBLES: usize = 8;

/// 槽位编号：`1`…`10`，不接受前导零、正号或非数字（与前端原有正则 `^Am([1-9]|10)$` 一致）。
fn slot_number(rest: &str) -> Option<usize> {
    if rest.is_empty() || rest.len() > 2 || !rest.bytes().all(|b| b.is_ascii_digit()) || rest.starts_with('0') {
        return None;
    }
    rest.parse().ok()
}

/// 动态立绘槽位：`Am1` … `Am10` -> Some(1..=10)。`AmS` 不属于动态立绘。
pub fn dynamic_actor_layer(layer: &str) -> Option<usize> {
    slot_number(layer.strip_prefix("Am")?).filter(|n| (1..=MAX_DYNAMIC_CHARACTERS).contains(n))
}

/// 常驻立绘槽位：`AmS`（兼容旧单槽，等同 `AmS1`）与 `AmS1` … `AmS8` -> Some(1..=8)。
pub fn persistent_actor_layer(layer: &str) -> Option<usize> {
    if layer == "AmS" {
        return Some(1);
    }
    slot_number(layer.strip_prefix("AmS")?).filter(|n| (1..=MAX_PERSISTENT_SPRITES).contains(n))
}

/// 常驻气泡槽位：`BbS`（兼容旧单槽，等同 `BbS1`）与 `BbS1` … `BbS8` -> Some(1..=8)。
pub fn persistent_bubble_layer(layer: &str) -> Option<usize> {
    if layer == "BbS" {
        return Some(1);
    }
    slot_number(layer.strip_prefix("BbS")?).filter(|n| (1..=MAX_PERSISTENT_BUBBLES).contains(n))
}

/// 动态或常驻立绘层。
pub fn is_actor_layer(layer: &str) -> bool {
    dynamic_actor_layer(layer).is_some() || persistent_actor_layer(layer).is_some()
}

/// 发言气泡 `Bb` 或任一常驻气泡槽位。
pub fn is_bubble_layer(layer: &str) -> bool {
    layer == "Bb" || persistent_bubble_layer(layer).is_some()
}

/// 时间轴自定义轨道层：`X` 后跟至少一位数字（如 `X1`、`X12`）。
pub fn is_custom_layer(layer: &str) -> bool {
    layer.strip_prefix('X').is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

/// 舞台认识并会绘制的层：背景、立绘、气泡、自定义层。
pub fn is_known_stage_layer(layer: &str) -> bool {
    matches!(layer, "BG2" | "BG1") || is_actor_layer(layer) || is_bubble_layer(layer) || is_custom_layer(layer)
}

/// 角色页默认预览层（对齐 CTBPreviewCanvas.preview）：只认 `Am1` 与 `Bb`，按 zorder 顺序。
/// 两项都没写时保留 `["char","bubble"]` 的可用默认顺序。
pub fn preview_layers(zorder: &[String]) -> Vec<&'static str> {
    let mut out = vec![];
    for layer in normalize_zorder(zorder) {
        match layer.as_str() {
            "Am1" if !out.contains(&"char") => out.push("char"),
            "Bb" if !out.contains(&"bubble") => out.push("bubble"),
            _ => {}
        }
    }
    if out.is_empty() {
        out.extend(["char", "bubble"]);
    }
    out
}

/// 舞台各图层的叠放顺序：扩展后的 zorder 里每个可渲染层 `{key, index}`（从下到上）。
pub fn stage_phases(zorder: &[String]) -> Vec<(String, usize)> {
    let effective = effective_zorder(zorder);
    effective
        .iter()
        .enumerate()
        .filter(|(_, l)| is_known_stage_layer(l))
        .map(|(i, l)| (l.clone(), i))
        .collect()
}

/// 单层分类结果，供前端预览/判断使用；所有槽位字段 0 表示「不是这一类」。
pub fn classify(layer: &str) -> LayerKind {
    LayerKind {
        dynamic: dynamic_actor_layer(layer).unwrap_or(0),
        persistent_actor: persistent_actor_layer(layer).unwrap_or(0),
        persistent_bubble: persistent_bubble_layer(layer).unwrap_or(0),
        actor: is_actor_layer(layer),
        bubble: is_bubble_layer(layer),
        custom: is_custom_layer(layer),
        known: is_known_stage_layer(layer),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerKind {
    pub dynamic: usize,
    pub persistent_actor: usize,
    pub persistent_bubble: usize,
    pub actor: bool,
    pub bubble: bool,
    pub custom: bool,
    pub known: bool,
}

impl LayerKind {
    fn to_value(self) -> serde_json::Value {
        serde_json::json!({
            "dynamic": self.dynamic,
            "persistentActor": self.persistent_actor,
            "persistentBubble": self.persistent_bubble,
            "actor": self.actor,
            "bubble": self.bubble,
            "custom": self.custom,
            "known": self.known,
        })
    }
}

fn zorder_arg(r: &serde_json::Value) -> Vec<String> {
    r.get("zorder")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().map(|v| v.as_str().unwrap_or("").trim().to_string()).collect())
        .unwrap_or_default()
}

/// `layers.*` op：与其它规则 op 同一套 JSON 协议，服务端与 WASM 共用。
pub fn dispatch(op: &str, r: &serde_json::Value) -> Result<serde_json::Value, String> {
    match op {
        "layers.effective" => Ok(serde_json::json!(effective_zorder(&zorder_arg(r)))),
        "layers.stagePhases" => Ok(serde_json::json!(
            stage_phases(&zorder_arg(r)).into_iter().map(|(key, index)| serde_json::json!({"key": key, "index": index})).collect::<Vec<_>>()
        )),
        "layers.preview" => Ok(serde_json::json!(preview_layers(&zorder_arg(r)))),
        "layers.classify" => Ok(serde_json::Value::Array(
            r.get("layers")
                .and_then(|v| v.as_array())
                .ok_or("缺少数组字段 layers")?
                .iter()
                .map(|v| classify(v.as_str().unwrap_or("")).to_value())
                .collect(),
        )),
        "layers.catalog" => Ok(serde_json::json!({
            "default": ECHO_DEFAULT_ZORDER,
            "maxDynamic": MAX_DYNAMIC_CHARACTERS,
            "maxPersistentSprites": MAX_PERSISTENT_SPRITES,
            "maxPersistentBubbles": MAX_PERSISTENT_BUBBLES,
        })),
        _ => Err("不支持的内核规则操作".into()),
    }
}


/// 清洗并归一 `zorder`：空白项丢弃，缺失/全空回退回声默认。
/// 显式写出的自定义顺序（包括「背景→气泡→立绘」）原样保留。
pub fn normalize_zorder(zorder: &[String]) -> Vec<String> {
    let cleaned: Vec<String> = zorder
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if cleaned.is_empty() {
        echo_default_zorder()
    } else {
        cleaned
    }
}

/// 实际参与绘制的图层顺序：在回声默认/自定义 zorder 上扩展新槽位。
///
/// - 只要 zorder 写入了任一动态立绘槽位（`Am1`…`Am10`），就把未显式写出的
///   `Am4`…`Am10` 补在第一个动态槽位之前（更靠下），让旧工程的默认 8 层顺序
///   无需手工修改也能画出第 4–10 个同屏角色；
/// - 旧的 `AmS` / `BbS` 分别展开成 `AmS1`…`AmS8`、`BbS1`…`BbS8`；若已经显式
///   写出带编号的 `AmS1`… / `BbS1`…，则 `AmS` / `BbS` 只作为第 1 槽别名。
///
/// 前端 `MW.EchoOrder.stagePhases` 与 Premiere XML 发轨共用同一规则。
pub fn effective_zorder(zorder: &[String]) -> Vec<String> {
    let base = normalize_zorder(zorder);
    let explicit_ams = base
        .iter()
        .any(|l| persistent_actor_layer(l).is_some() && l != "AmS");
    let explicit_bbs = base
        .iter()
        .any(|l| persistent_bubble_layer(l).is_some() && l != "BbS");
    let explicit_dynamic: std::collections::BTreeSet<usize> = base
        .iter()
        .filter_map(|l| dynamic_actor_layer(l))
        .collect();
    let any_dynamic = !explicit_dynamic.is_empty();
    let mut out: Vec<String> = Vec::new();
    let mut pushed_extra_dynamic = false;
    let push = |layer: &str, out: &mut Vec<String>| {
        if !out.iter().any(|x| x == layer) {
            out.push(layer.to_string());
        }
    };
    for layer in &base {
        if any_dynamic
            && !pushed_extra_dynamic
            && dynamic_actor_layer(layer).is_some()
        {
            for n in (4..=MAX_DYNAMIC_CHARACTERS).rev() {
                if !explicit_dynamic.contains(&n) {
                    push(&format!("Am{n}"), &mut out);
                }
            }
            pushed_extra_dynamic = true;
        }
        match layer.as_str() {
            "AmS" => {
                if explicit_ams {
                    push("AmS1", &mut out);
                } else {
                    for n in 1..=MAX_PERSISTENT_SPRITES {
                        push(&format!("AmS{n}"), &mut out);
                    }
                }
            }
            "BbS" => {
                if explicit_bbs {
                    push("BbS1", &mut out);
                } else {
                    for n in 1..=MAX_PERSISTENT_BUBBLES {
                        push(&format!("BbS{n}"), &mut out);
                    }
                }
            }
            _ => push(layer, &mut out),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_parsing_is_strict_like_frontend_regex() {
        assert_eq!(dynamic_actor_layer("Am1"), Some(1));
        assert_eq!(dynamic_actor_layer("Am10"), Some(10));
        assert_eq!(dynamic_actor_layer("Am11"), None);
        for bad in ["Am01", "Am+1", "Am 1", "Am1e0", "Am", "AMS1"] {
            assert_eq!(dynamic_actor_layer(bad), None, "{bad}");
        }
        assert_eq!(persistent_actor_layer("AmS"), Some(1));
        assert_eq!(persistent_actor_layer("AmS8"), Some(8));
        assert_eq!(persistent_actor_layer("AmS9"), None);
        assert_eq!(persistent_bubble_layer("BbS"), Some(1));
        assert_eq!(persistent_bubble_layer("BbS08"), None);
    }

    #[test]
    fn stage_layer_classification() {
        assert!(is_known_stage_layer("BG1") && is_known_stage_layer("BG2") && is_known_stage_layer("Am3") && is_known_stage_layer("AmS4") && is_known_stage_layer("Bb") && is_known_stage_layer("BbS2") && is_known_stage_layer("X12"));
        assert!(!is_known_stage_layer("X") && !is_known_stage_layer("X1a") && !is_known_stage_layer("am1") && !is_known_stage_layer(""));
        assert!(is_actor_layer("AmS") && !is_bubble_layer("AmS"));
        assert!(is_bubble_layer("BbS") && !is_actor_layer("BbS"));
        assert!(classify("X3").custom && !classify("X3").bubble);
    }

    #[test]
    fn preview_follows_zorder_and_falls_back() {
        assert_eq!(preview_layers(&[]), ["char", "bubble"]);
        assert_eq!(preview_layers(&["Bb".into(), "Am1".into()]), ["bubble", "char"]);
        assert_eq!(preview_layers(&["BG1".into()]), ["char", "bubble"]);
        assert_eq!(preview_layers(&["Am1".into()]), ["char"]);
    }

    #[test]
    fn stage_phases_skip_unknown_layers() {
        let z: Vec<String> = ["BG2", "BG1", "Am1", "Bb", "weird", "X2"].iter().map(|s| s.to_string()).collect();
        assert_eq!(stage_phases(&z), [("BG2", 0), ("BG1", 1), ("Am10", 2), ("Am9", 3), ("Am8", 4), ("Am7", 5), ("Am6", 6), ("Am5", 7), ("Am4", 8), ("Am1", 9), ("Bb", 10), ("X2", 12)]
            .iter().map(|(k, i)| (k.to_string(), *i)).collect::<Vec<_>>());
    }

    #[test]
    fn dispatch_ops_match_native_helpers() {
        let r = serde_json::json!({"zorder": ["BG1", "Am1", "BbS"]});
        assert_eq!(dispatch("layers.effective", &r).unwrap(), serde_json::json!(effective_zorder(&["BG1".into(), "Am1".into(), "BbS".into()])));
        let phases = dispatch("layers.stagePhases", &r).unwrap();
        assert_eq!(phases[0], serde_json::json!({"key": "BG1", "index": 0}));
        assert!(phases.as_array().unwrap().iter().all(|p| p["key"] != "Am11"));
        assert_eq!(dispatch("layers.preview", &serde_json::json!({"zorder": ["Bb", "Am1"]})).unwrap(), serde_json::json!(["bubble", "char"]));
        assert_eq!(dispatch("layers.classify", &serde_json::json!({"layers": ["X12", "Am1", "nope"]})).unwrap()[0]["known"], true);
        assert!(dispatch("layers.classify", &serde_json::json!({})).is_err());
        assert_eq!(dispatch("layers.catalog", &serde_json::json!({})).unwrap()["default"][0], "BG2");
        assert!(dispatch("layers.nope", &serde_json::json!({})).is_err());
    }
}
