//! Frame-domain rules shared by the native service and the browser's Rust/WASM kernel.
use serde_json::{json, Value};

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

pub fn dispatch(op: &str, r: &Value) -> Result<Value, String> {
    match op {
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
