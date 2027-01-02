//! 演出模板（`<compose>`）图层数据结构规则 op（`template.*`）。
//!
//! `template.duplicate`：把某图层连同被它（经 `parent` / `target` 链）引用的图层整体复制，
//! 重映射到新编号并返回副本数组；随机 `uid` / `kid` 由前端用 `newId()` 补，内核只做确定性ID分配与上限校验。
use serde_json::{json, Map, Value};

type R = Result<Value, String>;

fn id_of(v: Option<&Value>) -> Option<i64> {
    let v = v?;
    v.as_i64().or_else(|| v.as_f64().filter(|x| x.is_finite()).map(|x| x as i64))
}

fn layer_id(layer: &Value) -> Option<i64> {
    id_of(layer.get("id"))
}

fn duplicate(r: &Value) -> R {
    let doc = r.get("doc").and_then(Value::as_object).ok_or("缺少 doc")?;
    let layer_id_need = id_of(r.get("layerId")).ok_or("缺少 layerId")?;
    let park = r.get("park").and_then(Value::as_bool).unwrap_or(false);
    let layers = doc.get("layers").and_then(Value::as_array).ok_or("缺少图层列表")?;
    if !layers.iter().any(|l| layer_id(l) == Some(layer_id_need)) {
        return Err("找不到要复制的图层".into());
    }
    // 与前端原逻辑一致：初始集合只有被复制层，随后 7 轮扫描把 parent/target 指向集合内的层纳入。
    let mut ids: Vec<i64> = vec![layer_id_need];
    for _ in 0..7 {
        for l in layers {
            let Some(id) = layer_id(l) else { continue };
            let parent_in = id_of(l.get("parent")).is_some_and(|x| ids.contains(&x));
            let target_in = id_of(l.get("target")).is_some_and(|x| ids.contains(&x));
            if (parent_in || target_in) && !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    if layers.len() + ids.len() > 256 {
        return Err("复制后超过 256 层，请先拆分模板".into());
    }
    let mut next = 0_i64;
    for l in layers {
        if let Some(id) = layer_id(l) {
            next = next.max(id);
        }
    }
    if let Some(lineups) = doc.get("lineups").and_then(Value::as_array) {
        for lineup in lineups {
            if let Some(list) = lineup.get("ids").and_then(Value::as_array) {
                for v in list {
                    if let Some(id) = id_of(Some(v)) {
                        next = next.max(id);
                    }
                }
            }
        }
    }
    next = next.max(0);
    let mut mapping: Vec<(i64, i64)> = Vec::new();
    for id in &ids {
        next += 1;
        mapping.push((*id, next));
    }
    let map_to = |id: i64| -> Option<i64> { mapping.iter().find(|(old, _)| *old == id).map(|(_, new)| *new) };
    let copy_id = map_to(layer_id_need).ok_or("复制层编号缺失")?;
    let mut copies: Vec<Value> = Vec::new();
    for l in layers {
        let Some(old_id) = layer_id(l) else { continue };
        let Some(new_id) = map_to(old_id) else { continue };
        let mut obj: Map<String, Value> = l.as_object().cloned().unwrap_or_default();
        obj.insert("id".into(), json!(new_id));
        if let Some(t) = id_of(obj.get("target")) {
            if let Some(mapped) = map_to(t) {
                obj.insert("target".into(), json!(mapped));
            }
        }
        if let Some(p) = id_of(obj.get("parent")) {
            if let Some(mapped) = map_to(p) {
                obj.insert("parent".into(), json!(mapped));
            }
        }
        if old_id == layer_id_need {
            let name = obj.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            obj.insert("name".into(), json!(format!("{name} 副本")));
            obj.insert("lock".into(), json!(false));
            obj.insert("off".into(), json!(park));
        }
        copies.push(Value::Object(obj));
    }
    Ok(json!({ "copies": copies, "copyId": copy_id }))
}

pub fn dispatch(op: &str, r: &Value) -> R {
    match op {
        "template.duplicate" => duplicate(r),
        _ => Err("不支持的内核规则操作".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(op: &str, r: Value) -> Value {
        dispatch(op, &r).unwrap()
    }

    #[test]
    fn duplicate_copies_referenced_layers_and_remaps_ids() {
        let doc = json!({
            "layers": [
                {"id": 1, "name": "组", "type": "组合", "keys": []},
                {"id": 2, "name": "子", "type": "角色", "parent": 1, "keys": [{"kid": "k", "t": 0}]},
                {"id": 3, "name": "指", "type": "效果", "target": 1, "keys": []},
                {"id": 4, "name": "别", "type": "文字", "keys": []}
            ],
            "lineups": [{"id": 0, "ids": [1, 2]}]
        });
        let r = call("template.duplicate", json!({"doc": doc, "layerId": 1, "park": true}));
        let copies = r["copies"].as_array().unwrap();
        assert_eq!(copies.len(), 3);
        assert_eq!(r["copyId"], 5);
        assert_eq!(copies[0]["id"], 5);
        assert_eq!(copies[0]["name"], "组 副本");
        assert_eq!(copies[0]["lock"], false);
        assert_eq!(copies[0]["off"], true);
        assert_eq!(copies[1]["id"], 6);
        assert_eq!(copies[1]["parent"], 5);
        assert_eq!(copies[2]["id"], 7);
        assert_eq!(copies[2]["target"], 5);
        // 只复制被引用集合内的层，未引用的 4 号层不出现
        assert!(copies.iter().all(|c| c["id"] != 4));
    }

    #[test]
    fn duplicate_keeps_external_parent_and_target_unchanged() {
        let doc = json!({"layers": [
            {"id": 1, "name": "指向外部", "type": "效果", "target": 9, "keys": []},
            {"id": 9, "name": "外部", "type": "角色", "keys": []}
        ]});
        let r = call("template.duplicate", json!({"doc": doc, "layerId": 1, "park": false}));
        let copies = r["copies"].as_array().unwrap();
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0]["id"], 10);
        assert_eq!(copies[0]["target"], 9);
        assert_eq!(copies[0]["off"], false);
    }

    #[test]
    fn duplicate_uses_lineup_ids_and_enforces_layer_limit() {
        let doc = json!({"layers": [{"id": 1, "name": "甲"}], "lineups": [{"ids": [20]}]});
        let r = call("template.duplicate", json!({"doc": doc, "layerId": 1}));
        assert_eq!(r["copyId"], 21);
        let mut layers = Vec::new();
        for i in 1..=255 {
            layers.push(json!({"id": i, "name": format!("层{i}"), "target": 1}));
        }
        let big = json!({"layers": layers});
        let err = dispatch("template.duplicate", &json!({"doc": big, "layerId": 1})).unwrap_err();
        assert_eq!(err, "复制后超过 256 层，请先拆分模板");
    }

    #[test]
    fn missing_layer_and_unknown_op_are_errors() {
        assert!(dispatch("template.duplicate", &json!({"doc": {"layers": []}, "layerId": 1})).is_err());
        assert!(dispatch("template.nope", &json!({})).is_err());
    }
}
