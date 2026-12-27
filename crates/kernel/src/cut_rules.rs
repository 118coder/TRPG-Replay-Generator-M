//! Frame-domain rules shared by the native service and the browser's Rust/WASM kernel.
use serde_json::{json, Value};

#[path = "edit_plan.rs"]
mod edit_plan;

const LIMIT: i64 = 2_160_000;
fn n(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap_or_default().clamp(-LIMIT, LIMIT)
}

/// Build once per drag, not once per pointer move. Markers, cues, playhead and visible edges use the same clock.
#[derive(Default)]
pub struct SnapIndex(Vec<i64>);
impl SnapIndex {
    pub fn load(&mut self, points: &Value) {
        self.0.clear();
        self.0.extend(
            points
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_i64)
                .filter(|x| *x >= 0),
        );
        self.0.sort_unstable();
        self.0.dedup();
    }
    pub fn pick(&self, request: &Value) -> Value {
        let raw = request["frame"]
            .as_i64()
            .unwrap_or(0)
            .clamp(-LIMIT, LIMIT * 100);
        let span = n(request, "span").max(0);
        let radius = request["radius"]
            .as_f64()
            .unwrap_or(0.)
            .clamp(0., LIMIT as f64);
        let mut best = None;
        for edge in [0, span] {
            let f = raw + edge;
            let idx = self.0.partition_point(|&p| p < f);
            for &point in self.0[idx.saturating_sub(1)..(idx + 1).min(self.0.len())].iter() {
                let distance = point.abs_diff(f);
                if point >= edge
                    && (distance as f64) <= radius
                    && best.is_none_or(|(d, _, _)| distance < d)
                {
                    best = Some((distance, point - edge, point));
                }
            }
        }
        match best {
            Some((_, start, guide)) => json!({"frame":start,"guide":guide}),
            None => json!({"frame":raw}),
        }
    }
}

/// Preview and commit use the same clamp. A left trim moves the source in-point, a move never does.
fn trim(r: &Value) -> Result<Value, String> {
    let c = &r["clip"];
    let voice = c["lane"] == "voice";
    let old = n(c, "start");
    let len = n(c, "frames");
    let source = n(c, "sourceIn").max(0);
    let min = if voice { 0 } else { n(c, "origin").max(0) };
    let max = if voice {
        LIMIT
    } else {
        (min + n(c, "span")).min(LIMIT)
    };
    if old < min || len < 1 || old + len > max {
        return Err("片段范围无效，请重新选择".into());
    }
    let f = n(r, "frame");
    let (start, end, source_in) = match r["side"].as_str() {
        Some("left") => {
            let start = f.clamp(
                if voice { (old - source).max(0) } else { min },
                old + len - 1,
            );
            (
                start,
                old + len,
                if voice { source + start - old } else { 0 },
            )
        }
        Some("set") => {
            let start = f.clamp(min, max - 1);
            (start, (start + n(r, "frames").max(1)).min(max), source)
        }
        Some("right") => (old, f.clamp(old + 1, max), source),
        Some("move") => {
            let start = f.clamp(min, max - len);
            (start, start + len, source)
        }
        _ => return Err("未知裁剪方式".into()),
    };
    if source_in > LIMIT {
        return Err("源入点过大".into());
    }
    Ok(json!({"start":start,"frames":end-start,"sourceIn":source_in,"from":start-min,"to":end-min}))
}

/// The script already closes sequential dialogue gaps. Only migrate absolute clocks here;
/// do not apply the same delta a second time to relative timings or touch a locked track.
fn ripple(r: &Value) -> Result<Value, String> {
    let st = &r["selected"];
    let start = n(st, "start");
    let end = n(st, "end");
    let line = n(st, "line");
    if start < 0
        || end <= start
        || line <= 0
        || n(st, "track") != 0
        || !st["block"].is_null()
        || st["advances"] != true
        || st["fixed"] == true
    {
        return Err("波纹删除只用于顺排主轨大节，固定位置或并行段请用普通删除".into());
    }
    if r["locked"] == true || r["pinned"] == true {
        return Err("后方有锁定轨或紧邻的固定排程，未移动任何内容".into());
    }
    let shift = |frame: i64| {
        if frame < start {
            frame
        } else {
            (frame - (end - start)).max(start)
        }
    };
    let mut markers = r["markers"].as_array().cloned().unwrap_or_default();
    for m in &mut markers {
        if let Some(f) = m["frame"].as_i64() {
            m["frame"] = json!(shift(f))
        }
    }
    let mut voices = Vec::new();
    for v in r["voices"].as_array().into_iter().flatten() {
        let owner = n(v, "line");
        if owner > line {
            voices.push(json!({"line":owner,"start":(n(v,"start")-(end-start)).max(0)}));
        }
    }
    Ok(json!({"markers":markers,"voices":voices,"frame":shift(n(r,"frame")),"removed":end-start}))
}

/// Preview uses [start,end); the user's out point is the last *visible* frame.
fn preview(r: &Value) -> Result<Value, String> {
    let total = r["total"]
        .as_i64()
        .filter(|&v| v > 0 && v <= i32::MAX as i64)
        .ok_or("没有可预览的画面")?;
    let at = r["frame"].as_i64().unwrap_or(0).clamp(0, total - 1);
    let mut start = r["start"].as_i64().unwrap_or(0).clamp(0, total - 1);
    let mut end = r["end"].as_i64().unwrap_or(total).clamp(1, total);
    match r["action"].as_str() {
        Some("in") => {
            start = at;
            end = end.max(at + 1);
        }
        Some("out") => {
            end = at + 1;
            start = start.min(at);
        }
        Some("fit") => {
            let a = r["start"].as_i64().ok_or("缺少入点")?;
            let b = r["end"].as_i64().ok_or("缺少出点")?;
            if a >= total || b <= 0 || b <= a {
                return Err("选区已失效，请重新选择".into());
            }
        }
        _ => return Err("未知的选区操作".into()),
    }
    Ok(json!({"start":start,"end":end}))
}

/// Return a strict neighbour without cycling. A single pass is sufficient for unsorted tracks.
fn navigate(r: &Value) -> Result<Value, String> {
    let total = r["total"].as_i64().filter(|&v| v > 0).ok_or("时间轴为空")?;
    let at = r["frame"].as_i64().ok_or("播放位置无效")?;
    let points = r["points"]
        .as_array()
        .ok_or("缺少定位点")?
        .iter()
        .filter_map(Value::as_i64)
        .filter(|&p| (0..total).contains(&p));
    let hit = match r["dir"].as_i64() {
        Some(1) => points.filter(|&x| x > at).min(),
        Some(-1) => points.filter(|&x| x < at).max(),
        _ => return Err("跳转方向无效".into()),
    };
    Ok(json!({"frame":hit}))
}

/// Validate the whole gesture before JS edits any track. Occupied positions vacated by
/// the same selection may be reused. Distinct properties have independent clocks.
fn move_keys(r: &Value) -> Result<Value, String> {
    use std::collections::BTreeSet;
    let delta = r["delta"].as_i64().ok_or("位移无效")?;
    let tracks = r["tracks"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("请先选择属性关键帧")?;
    let mut result = Vec::with_capacity(tracks.len());
    for track in tracks {
        if track["locked"] == true {
            return Err("选区包含锁定图层，未改动任何关键帧".into());
        }
        let (Some(a), Some(b)) = (track["start"].as_i64(), track["end"].as_i64()) else {
            return Err("图层范围无效".into());
        };
        let frames = |name: &str| -> Result<BTreeSet<i64>, String> {
            let list = track[name].as_array().ok_or("关键帧数据不完整")?;
            let times: BTreeSet<_> = list.iter().filter_map(Value::as_i64).collect();
            if times.len() != list.len() {
                return Err("关键帧时间无效或重复".into());
            }
            Ok(times)
        };
        let all = frames("all")?;
        let picked = frames("picked")?;
        if picked.is_empty() || !picked.is_subset(&all) {
            return Err("选区已变化，请重新选点".into());
        }
        let mut next = Vec::with_capacity(picked.len());
        for &old in &picked {
            let to = old
                .checked_add(delta)
                .filter(|x| (a..b).contains(x))
                .ok_or("关键帧将超出图层范围，未移动")?;
            if all.contains(&to) && !picked.contains(&to) {
                return Err("目标帧已有关键帧，未覆盖".into());
            }
            next.push([old, to]);
        }
        result.push(next);
    }
    Ok(json!({"moves": result}))
}

pub fn dispatch(op: &str, r: &Value) -> Result<Value, String> {
    match op {
        "cut.batch" => edit_plan::batch(r),
        "cut.roll" => edit_plan::roll(r),
        "cut.pack" => edit_plan::pack(r),
        "cut.speed" => edit_plan::speed(r),
        "cut.arrange" => edit_plan::arrange(r),
        "cut.curve" => edit_plan::curve(r),
        "cut.align" => edit_plan::align(r),
        "cut.reorder" => edit_plan::reorder(r),
        "cut.range" => preview(r),
        "cut.navigate" => navigate(r),
        "cut.keys" => move_keys(r),
        "cut.trim" => trim(r),
        "cut.ripple" => ripple(r),
        "cut.snap" => {
            let mut idx = SnapIndex::default();
            idx.load(&r["points"]);
            Ok(idx.pick(r))
        }
        _ => Err("未知时间轴操作".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn out_frame_included_and_reversed_marks_stay_valid() {
        for (action, frame) in [("in", 9), ("out", 0)] {
            assert_eq!(
                preview(&json!({"total":10,"action":action,"frame":frame,"start":2,"end":7}))
                    .unwrap(),
                json!({"start":frame,"end":frame+1})
            );
        }
        assert_eq!(
            preview(&json!({"total":1,"action":"out","frame":0})).unwrap(),
            json!({"start":0,"end":1})
        );
        assert!(preview(&json!({"total":5,"action":"fit","start":7,"end":8})).is_err());
        assert_eq!(
            preview(&json!({"total":5,"action":"fit","start":2,"end":9})).unwrap()["end"],
            5
        );
    }
    #[test]
    fn seek_skips_duplicates_and_exclusive_end() {
        let mut r = json!({"total":9,"points":[9,8,4,2,4,-1,3],"frame":4,"dir":-1});
        assert_eq!(navigate(&r).unwrap()["frame"], 3);
        r["dir"] = json!(1);
        assert_eq!(navigate(&r).unwrap()["frame"], 8);
        r["frame"] = json!(8);
        assert!(navigate(&r).unwrap()["frame"].is_null());
    }
    #[test]
    fn key_group_moves_are_all_or_nothing() {
        let tr = json!({"start":3,"end":10,"all":[3,4,8],"picked":[4,3]});
        let mut r = json!({"delta":1,"tracks":[tr,tr]});
        assert_eq!(move_keys(&r).unwrap()["moves"][0], json!([[3, 4], [4, 5]]));
        for d in [-1, 4, 6, i64::MAX] {
            r["delta"] = json!(d);
            assert!(move_keys(&r).is_err());
        }
        r["delta"] = json!(1);
        r["tracks"][1]["locked"] = json!(true);
        assert!(move_keys(&r).is_err());
        r["tracks"][1]["locked"] = json!(false);
        r["tracks"][1]["picked"] = json!([7]);
        assert!(move_keys(&r).is_err());
    }
    #[test]
    fn both_edges_and_clamped_source() {
        let mut idx = SnapIndex::default();
        idx.load(&json!([200, 100, 100]));
        assert_eq!(
            idx.pick(&json!({"frame":77,"span":25,"radius":3})),
            json!({"frame":75,"guide":100})
        );
        assert!(idx.pick(&json!({"frame":97,"radius":2}))["guide"].is_null());
        let c = json!({"start":32,"frames":30,"sourceIn":4,"lane":"voice"});
        let t = trim(&json!({"clip":c,"side":"left","frame":0})).unwrap();
        assert_eq!(
            (t["start"].as_i64(), t["sourceIn"].as_i64()),
            (Some(28), Some(0))
        );
        assert_eq!(
            trim(&json!({"clip":c,"side":"move","frame":10})).unwrap()["sourceIn"],
            4
        );
    }
    #[test]
    fn ripple_protects_locks_and_relative_clocks() {
        let mut r = json!({"selected":{"line":3,"start":30,"end":60,"advances":true},"markers":[{"frame":10},{"frame":45},{"frame":80}],"voices":[{"line":2,"start":80},{"line":5,"start":81}]});
        let result = ripple(&r).unwrap();
        assert_eq!(
            result["markers"],
            json!([{"frame":10},{"frame":30},{"frame":50}])
        );
        assert_eq!(result["voices"], json!([{"line":5,"start":51}]));
        r["locked"] = json!(true);
        assert!(ripple(&r).is_err());
    }
}
