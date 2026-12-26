//! Shared, side-effect free editing plans. Reject the entire gesture before touching a document.
use serde_json::{json, Value};
use std::collections::BTreeSet;
fn times(v: &Value) -> Result<BTreeSet<i64>, String> {
    let list = v.as_array().ok_or("关键帧数据不完整")?;
    let set: BTreeSet<i64> = list
        .iter()
        .filter_map(Value::as_i64)
        .filter(|n| (0..=i32::MAX as i64).contains(n))
        .collect();
    if set.len() != list.len() || set.len() > 4096 {
        return Err("时间点重复或不在范围内".into());
    }
    Ok(set)
}
struct Track {
    a: i64,
    b: i64,
    all: BTreeSet<i64>,
    picked: BTreeSet<i64>,
}
/// One global pivot preserves cross-track offsets. A copied key never vacates its original slot.
pub(super) fn arrange(r: &Value) -> Result<Value, String> {
    let kind = r["action"].as_str().ok_or("缺少操作")?;
    let clone = matches!(kind, "duplicate" | "paste");
    let mut tracks = Vec::new();
    let mut first = i64::MAX;
    let mut last = 0;
    for t in r["tracks"].as_array().ok_or("缺少属性轨道")? {
        if t["locked"] == true {
            return Err("选区包含锁定层，未更改任何点".into());
        }
        let (Some(a), Some(b)) = (t["start"].as_i64(), t["end"].as_i64()) else {
            return Err("缺少图层边界".into());
        };
        let all = times(&t["all"])?;
        let picked = times(&t["picked"])?;
        if picked.is_empty() || kind != "paste" && !picked.is_subset(&all) {
            return Err("选点已变化，请重新选择".into());
        }
        if clone && picked.len() + all.len() > 4096 {
            return Err("每条属性最多 4096 个点".into());
        }
        first = first.min(*picked.first().unwrap());
        last = last.max(*picked.last().unwrap());
        tracks.push(Track { a, b, all, picked });
    }
    if tracks.is_empty() {
        return Err("请先选中属性点".into());
    }
    if kind == "space" && (tracks.len() != 1 || first == last) {
        return Err("请在同一属性上选择两个端点".into());
    }
    let pivot = if r["anchor"] == "end" { last } else { first };
    let factor = r["factor"].as_f64().unwrap_or(0.0);
    let delta = r["delta"].as_i64().unwrap_or(0);
    let mut result = Vec::new();
    for Track {
        a,
        b,
        all,
        mut picked,
    } in tracks
    {
        if kind == "space" {
            picked = all.range(first..=last).copied().collect();
            if picked.len() < 3 {
                return Err("两端之间没有可均分的点".into());
            }
        }
        let mut taken = if clone {
            all.clone()
        } else {
            all.difference(&picked).copied().collect()
        };
        let mut plan = Vec::new();
        for (i, &old) in picked.iter().enumerate() {
            let to = match kind {
                "move" | "duplicate" => old.checked_add(delta),
                "paste" => r["head"].as_i64().and_then(|h| h.checked_add(old - first)),
                "scale" if first != last && (0.001..=1000.).contains(&factor) => {
                    Some(pivot + ((old - pivot) as f64 * factor).round() as i64)
                }
                "space" => {
                    let d = picked.len() as i64 - 1;
                    Some(first + ((last - first) * i as i64 + d / 2) / d)
                }
                _ => return Err("需要至少两个不同时间的点，缩放比例必须为正".into()),
            }
            .filter(|v| (a..b).contains(v))
            .ok_or("目标超出图层范围，未移动")?;
            if !taken.insert(to) {
                return Err(format!("第 {to} 帧已有点或缩放后重合，未覆盖"));
            }
            plan.push([old, to]);
        }
        result.push(plan);
    }
    Ok(json!({"moves":result}))
}
/// Cubic Hermite interpolation: slopes are units per frame in the saved track.
pub(super) fn curve(r: &Value) -> Result<Value, String> {
    let number = |k: &str| {
        r[k].as_f64()
            .filter(|v| v.is_finite())
            .ok_or("曲线数据无效")
    };
    let p = number("p")?.clamp(0., 1.);
    let a = number("a")?;
    let b = number("b")?;
    let dt = number("frames")?.max(1.);
    let q = 1. - p;
    let default = if r["linear"] == true {
        (b - a) / dt
    } else {
        0.
    };
    let v = a * q * q * (1. + 2. * p)
        + b * p * p * (1. + 2. * q)
        + dt * p
            * q
            * (q * r["out"].as_f64().unwrap_or(default) - p * r["in"].as_f64().unwrap_or(default));
    if !v.is_finite() {
        return Err("曲线斜率无效".into());
    }
    Ok(json!(v))
}
/// Align bounds rather than origins. For main-layer distribution keep the primary centre fixed.
pub(super) fn align(r: &Value) -> Result<Value, String> {
    let items = r["items"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("请选择图层")?;
    let mut rows = vec![];
    for (i, v) in items.iter().enumerate() {
        let (Some(x), Some(w)) = (v["center"].as_f64(), v["size"].as_f64()) else {
            return Err("无法计算图层边界".into());
        };
        rows.push((i, x, w.abs()))
    }
    let lo = rows
        .iter()
        .map(|(_, x, w)| x - w / 2.)
        .fold(f64::INFINITY, f64::min);
    let hi = rows
        .iter()
        .map(|(_, x, w)| x + w / 2.)
        .fold(f64::NEG_INFINITY, f64::max);
    let main = r["main"].as_u64().unwrap_or(0) as usize;
    let (start, end) = match r["reference"].as_str() {
        Some("canvas") => (0., r["extent"].as_f64().ok_or("缺少画布尺寸")?),
        Some("main") => {
            let &(_, x, w) = rows.get(main).ok_or("没有主图层")?;
            (x - w / 2., x + w / 2.)
        }
        Some("selection") => (lo, hi),
        _ => return Err("请选择对齐参考".into()),
    };
    let mut changes = vec![0.; rows.len()];
    if r["mode"] == "distribute" {
        if rows.len() < 2 {
            return Err("至少需要两层进行分布".into());
        }
        rows.sort_by(|a, b| a.1.total_cmp(&b.1));
        let (a, b) = if r["reference"] == "canvas" {
            (start + rows[0].2 / 2., end - rows.last().unwrap().2 / 2.)
        } else {
            (rows[0].1, rows.last().unwrap().1)
        };
        let step = (b - a) / (rows.len() - 1) as f64;
        for (n, (i, x, _)) in rows.iter().enumerate() {
            changes[*i] = a + step * n as f64 - x;
        }
        if r["reference"] == "main" {
            let delta = changes[main];
            for x in &mut changes {
                *x -= delta;
            }
        }
    } else {
        for (i, x, w) in rows {
            changes[i] = match r["mode"].as_str() {
                Some("start") => start + w / 2.,
                Some("end") => end - w / 2.,
                Some("center") => (start + end) / 2.,
                _ => return Err("未知对齐操作".into()),
            } - x;
        }
    }
    Ok(json!(changes))
}
const LIMIT: i64 = 2_160_000;
fn frame(v: &Value) -> Result<i64, String> {
    v.as_i64()
        .filter(|n| (0..=LIMIT).contains(n))
        .ok_or_else(|| "片段时间无效".to_owned())
}
fn span(v: &Value) -> Result<(i64, i64), String> {
    let a = frame(&v["start"])?;
    let n = frame(&v["frames"])?;
    if n == 0 || a + n > LIMIT {
        return Err("片段超出可编辑范围".to_owned());
    }
    Ok((a, a + n))
}
/// All-or-none movement across independent clocks. The caller applies one history entry.
pub(super) fn batch(r: &Value) -> Result<Value, String> {
    let delta = r["delta"]
        .as_i64()
        .filter(|n| (-LIMIT..=LIMIT).contains(n))
        .ok_or("移动量超出范围")?;
    let clips = r["clips"]
        .as_array()
        .filter(|v| !v.is_empty())
        .ok_or("请先框选片段")?;
    let mut starts = vec![];
    for c in clips {
        if c["locked"] == true {
            return Err("有轨道锁定，整组未移动".into());
        }
        let (a, b) = span(c)?;
        let lo = if c["lo"].is_null() {
            0
        } else {
            frame(&c["lo"])?
        };
        let hi = if c["hi"].is_null() {
            LIMIT
        } else {
            frame(&c["hi"])?
        };
        if a + delta < lo || b + delta > hi {
            return Err("有片段超出素材边界，整组未移动".into());
        }
        starts.push(a + delta);
    }
    Ok(json!(starts))
}
pub(super) fn roll(r: &Value) -> Result<Value, String> {
    let (a, b) = span(&r["left"])?;
    let (c, d) = span(&r["right"])?;
    if b != c || r["left"]["locked"] == true || r["right"]["locked"] == true {
        return Err("相邻切口不连续或已锁定".into());
    }
    let cut = frame(&r["cut"])?.clamp(a + 1, d - 1);
    Ok(json!({"cut":cut,"left":cut-a,"right":d-cut}))
}
/// Interval partition in start order. Return sublanes in original input order.
pub(super) fn pack(r: &Value) -> Result<Value, String> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let clips = r["clips"].as_array().ok_or("缺少音频片段")?;
    let mut list = Vec::with_capacity(clips.len());
    for (i, c) in clips.iter().enumerate() {
        let (a, b) = span(c)?;
        list.push((a, b, i));
    }
    list.sort_unstable();
    let mut rows = vec![0; list.len()];
    let mut ends = BinaryHeap::new();
    let mut free = BinaryHeap::new();
    let mut count = 0;
    for (a, b, i) in list {
        while let Some(&Reverse((e, n))) = ends.peek() {
            if e > a {
                break;
            }
            ends.pop();
            free.push(Reverse(n));
        }
        let lane = if let Some(Reverse(n)) = free.pop() {
            n
        } else {
            count += 1;
            count - 1
        };
        rows[i] = lane;
        ends.push(Reverse((b, lane)));
    }
    Ok(json!({"rows":rows,"count":count}))
}
pub(super) fn speed(r: &Value) -> Result<Value, String> {
    let (a, b) = span(r)?;
    let len = frame(&r["framesNew"])?;
    if len < 1 {
        return Err("至少保留一帧".into());
    }
    let rate = (b - a) as f64 / len as f64;
    if !(0.25..=4.).contains(&rate) {
        return Err("变速范围为 0.25× 到 4×".into());
    }
    let start = if r["left"] == true { b - len } else { a };
    if start < 0 || start + len > LIMIT {
        return Err("变速后超出时间轴".into());
    }
    Ok(json!({"rate":rate,"frames":len,"start":start}))
}
/// The editor supplies visible siblings in front-to-back order. Only those slots
/// in the render stack will be permuted. Hidden or off-stage rows stay put.
pub(super) fn reorder(r: &Value) -> Result<Value, String> {
    let mut order: Vec<u32> =
        serde_json::from_value(r["order"].clone()).map_err(|_| "找不到图层顺序")?;
    let selected: Vec<u32> =
        serde_json::from_value(r["picked"].clone()).map_err(|_| "请先选择图层")?;
    let locked: BTreeSet<u32> =
        serde_json::from_value(r["locked"].clone()).map_err(|_| "无法确认图层锁定状态")?;
    let ids: BTreeSet<_> = order.iter().copied().collect();
    let picked: BTreeSet<_> = selected.iter().copied().collect();
    if order.len() > 256
        || ids.len() != order.len()
        || ids.contains(&0)
        || picked.is_empty()
        || picked.len() != selected.len()
        || !picked.is_subset(&ids)
    {
        return Err("图层已折叠、被筛掉或不在同一个文件夹，请重新选择".into());
    }
    if !locked.is_disjoint(&picked) {
        return Err("选择中包含锁定层，请取消选中或先解锁".into());
    }
    let action = r["action"].as_str().ok_or("缺少排序方式")?;
    match action {
        "up" | "down" => {
            // Each contiguous block advances once, even for a disjoint selection.
            if action == "down" {
                order.reverse()
            }
            for i in 1..order.len() {
                if picked.contains(&order[i]) && !picked.contains(&order[i - 1]) {
                    order.swap(i - 1, i);
                }
            }
            if action == "down" {
                order.reverse()
            }
        }
        "above" | "below" => {
            let target: u32 = serde_json::from_value(r["target"].clone())
                .map_err(|_| "请拖到目标图层的上方或下方")?;
            if picked.contains(&target) {
                return Ok(json!(order));
            }
            let moving: Vec<_> = order
                .iter()
                .copied()
                .filter(|id| picked.contains(id))
                .collect();
            order.retain(|id| !picked.contains(id));
            let at = order
                .iter()
                .position(|id| *id == target)
                .ok_or("请拖到同一文件夹里的图层")?
                + usize::from(action == "below");
            order.splice(at..at, moving);
        }
        _ => return Err("未知的图层排序方式".into()),
    }
    Ok(json!(order))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_layer_order_preserves_groups_and_rejects_partial_edits() {
        let mut r =
            json!({"order":[7,5,4,2,1],"picked":[2,5],"locked":[],"action":"above","target":7});
        assert_eq!(reorder(&r).unwrap(), json!([5, 2, 7, 4, 1]));
        r["action"] = json!("below");
        r["target"] = json!(1);
        assert_eq!(reorder(&r).unwrap(), json!([7, 4, 1, 5, 2]));
        r["target"] = json!(2);
        assert_eq!(reorder(&r).unwrap(), r["order"]);
        r["target"] = json!(9);
        assert!(reorder(&r).is_err());
        r["action"] = json!("up");
        assert_eq!(reorder(&r).unwrap(), json!([5, 7, 2, 4, 1]));
        r["action"] = json!("down");
        assert_eq!(reorder(&r).unwrap(), json!([7, 4, 5, 1, 2]));
        r["picked"] = json!([5, 4]);
        assert_eq!(reorder(&r).unwrap(), json!([7, 2, 5, 4, 1]));
        r["locked"] = json!([5]);
        assert!(reorder(&r).is_err());
        r["picked"] = json!([7, 9]);
        assert!(reorder(&r).is_err());
        r["order"] = json!([7, 5, 7, 9]);
        assert!(reorder(&r).is_err());
    }
    #[test]
    fn timeline_plans() {
        let mut v = json!({"clips":[{"start":10,"frames":6},{"start":1,"frames":12},{"start":13,"frames":3}],"delta":-1});
        assert_eq!(batch(&v).unwrap(), json!([9, 0, 12]));
        v["delta"] = json!(-2);
        assert!(batch(&v).is_err());
        v["delta"] = json!(5);
        v["clips"][0]["locked"] = json!(true);
        assert!(batch(&v).is_err());
        assert_eq!(pack(&v).unwrap()["rows"], json!([1, 0, 0]));
        let q = json!({"left":v["clips"][1],"right":v["clips"][2],"cut":10});
        assert_eq!(roll(&q).unwrap(), json!({"cut":10,"left":9,"right":6}));
        assert_eq!(
            speed(&json!({"start":2,"frames":20,"framesNew":10,"left":true})).unwrap()["start"],
            12
        );
    }
    #[test]
    fn time_edits() {
        let mut r = json!({"action":"space","tracks":[{"start":0,"end":50,"all":[3,4,16,21],"picked":[3,21]}]});
        assert_eq!(
            arrange(&r).unwrap()["moves"][0],
            json!([[3, 3], [4, 9], [16, 15], [21, 21]])
        );
        r["action"] = json!("scale");
        r["anchor"] = json!("end");
        r["factor"] = json!(0.5);
        assert_eq!(arrange(&r).unwrap()["moves"][0][0], json!([3, 12]));
        r["action"] = json!("duplicate");
        r["delta"] = json!(1);
        assert!(arrange(&r).is_err());
        r["delta"] = json!(2);
        assert!(arrange(&r).is_ok());
        r["action"] = json!("paste");
        r["head"] = json!(30);
        assert_eq!(arrange(&r).unwrap()["moves"][0][1], json!([21, 48]));
        r["head"] = json!(32);
        assert!(arrange(&r).is_err());
    }
    #[test]
    fn handles_and_alignment() {
        assert_eq!(
            curve(&json!({"a":0,"b":100,"p":0.5,"frames":10,"out":20,"in":0})).unwrap(),
            75.
        );
        let mut r = json!({"items":[{"center":27,"size":6},{"center":15,"size":4},{"center":89,"size":2}],"reference":"main","main":0,"mode":"distribute"});
        assert_eq!(align(&r).unwrap(), json!([0., -25., -25.]));
        r["mode"] = json!("start");
        assert_eq!(align(&r).unwrap()[1], 11.);
    }
}
