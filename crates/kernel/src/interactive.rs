//! 互动式对话演出系统（移植自 RMVA《又一对话框》YAWMP v5.1.0，并在摸工坊扩展为多人座位）。
//!
//! 负责统一管理五项互动能力：
//! 1. 【镜像翻转】按侧边（左/右）或角色独立水平镜像翻转。
//! 2. 【互动式对话】（Turn 模式）：从双人到十人，各自有固定座位，发言者在前排激活，其余退后待命。
//! 3. 【互动式对话-主角模式】（Host 模式）：主角常驻主侧，其他角色在对侧轮换客席。
//! 4. 【角色交替进场退场】：进场滑入淡入、退场滑出淡出、未发言方支持 dim / opacity / blur / exit 弱化并退后下沉。
//! 5. 【立绘中途切换】：台词内 `\S[差分或立绘名]` / `[switch:...]` 按可见字符进度推算切换帧并随同帧播放确定性生效。
//!
//! 开场规则（摸工坊扩展）：互动模式打开后并不是每句都排位。场上还没有互动座位上的角色时，
//! 只有「这一句之后场上有两个及以上有立绘的角色」才开场；与没有立绘的说话者同句
//! （如「[旁白,小明]」）或只有一个有立绘的角色时，立绘按普通模式站在预设位置。
//!
//! 模块拆分（公共路径仍为 `crate::interactive::*`）：
//! - `config`：模式/开关枚举、`InteractiveConfig`、座位几何 `seat_coords`；
//! - `directive`：`<set:*>` / `<interactive:*>` 指令解析与镜像查询；
//! - `seats`：座位占用者、座位切换、进出场与精灵收集；
//! - `turn`：单席/双席与主角模式的发言编排；
//! - `state`：场景精灵同步、开关/回位滑动与普通模式应用；
//! - `switch`：台词内中途切换 `\S[...]` 的解析与帧定位。

use std::collections::BTreeMap;

use crate::model::SpriteState;
use serde_json::{json, Value};

// 互动能力子模块：保持 `interactive.rs` 作为公共入口，
// 所有原 `crate::interactive::*` 公共路径与 `interactive::tests` 测试路径继续可用。
#[path = "features/interactive/config.rs"]
mod config;
#[path = "features/interactive/directive.rs"]
mod directive;
#[path = "features/interactive/seats.rs"]
mod seats;
#[path = "features/interactive/turn.rs"]
mod turn;
#[path = "features/interactive/state.rs"]
mod state;
#[path = "features/interactive/switch.rs"]
mod switch;
#[cfg(test)]
#[path = "features/interactive/tests.rs"]
mod tests;

pub use config::{
    parse_turn_seats, resolve_exit_spec, seat_coords, ExitMotion, InteractiveConfig,
    InteractiveMode, SeatLayout, SeatSystem, Side, SwitchTiming, WeakenType,
    MAX_INTERACTIVE_SEATS,
};

#[derive(Debug, Clone)]
struct SlotOccupant {
    /// 座位号：交替模式从主侧一端数起，主角模式 0 是主侧、1 是对侧。
    seat: usize,
    /// 朝外的方向：左侧为负、右侧为正、中座为 0。弱化后退和滑入滑出都沿这个方向。
    sign: f64,
    sprite: SpriteState,
    active: bool,
    was_active: bool,
    enter_start: u64,
    enter_dur: u64,
    state_start: u64,
    state_dur: u64,
    exit_start: Option<u64>,
    exit_dur: u64,
    /// 最近一次发言的帧。满座时这个数最小的让位。
    last_spoke: u64,
    /// 保留入座时的原位置（首次进入互动/已在场/剧本显式摆放）：之后再开口也不吸到座位锚点。
    keep_pos: bool,
    /// 本次退场使用的动画类型；写入精灵 interactive.weaken 的 `exit:<mode>` 供前端按模式播放。
    exit_motion: ExitMotion,
}

#[derive(Debug, Clone, Default)]
pub struct PortraitManager {
    pub cfg: InteractiveConfig,
    /// 场上座位。交替模式有 `seats` 个，主角模式固定两个。
    seats: Vec<Option<SlotOccupant>>,
    exiting: Vec<SlotOccupant>,
    /// 最近发言的座位。新角色优先坐离它最远的空位。
    last_active: Option<usize>,
    /// 还没开场时按普通模式站在场上的立绘；开场时据此判断谁已经在了。
    stage: Vec<SpriteState>,
    /// 座位对应的布局（模式、座位数、主侧、同场席位制、阵型）。布局变了才重新摆位，不动用户显式摆放的坐标。
    layout: Option<(InteractiveMode, usize, Side, SeatSystem, SeatLayout)>,
    /// 进入互动前普通模式里各角色的位置（name -> x, y），供首次入座时滑向座位。
    open_from: BTreeMap<String, (f64, f64)>,
    /// 关闭互动时座位上各角色的位置（name -> x, y），供回到普通模式时滑回原位。
    return_from: BTreeMap<String, (f64, f64)>,
    /// 刚从普通模式切到互动模式，等待下一次 sync_scene_sprites 捕获普通站位。
    opening: bool,
}

/// 系统互动面板参数 schema：数值/枚举默认值取 `InteractiveConfig::default()`，前端只保留中文标签与说明。
pub fn schema() -> Value {
    let d = InteractiveConfig::default();
    let common = vec![
        json!({"key": "major", "type": "enum", "default": d.major_side.as_str(),
               "options": [Side::Left.as_str(), Side::Right.as_str()]}),
        json!({"key": "layout", "type": "enum", "default": d.seat_layout.as_str(),
               "options": [SeatLayout::Linear.as_str(), SeatLayout::Arc.as_str(), SeatLayout::TwoRow.as_str(), SeatLayout::Court.as_str()]}),
        json!({"key": "weaken", "type": "enum", "default": d.weaken.as_str(),
               "options": [WeakenType::Dim.as_str(), WeakenType::Opacity.as_str(), WeakenType::Blur.as_str(), WeakenType::Exit.as_str(), WeakenType::None.as_str()]}),
        json!({"key": "rate", "type": "number", "default": d.rate, "min": 0, "max": 100, "step": 1}),
        json!({"key": "dur", "type": "number", "default": d.dur, "min": 0, "max": 600, "step": 1}),
        json!({"key": "back", "type": "number", "default": d.back, "min": 0, "max": 300, "step": 1}),
        json!({"key": "down", "type": "number", "default": d.down, "min": 0, "max": 300, "step": 1}),
        json!({"key": "in_dur", "type": "number", "default": d.in_dur, "min": 0, "max": 600, "step": 1}),
        json!({"key": "out_dur", "type": "number", "default": d.out_dur, "min": 0, "max": 600, "step": 1}),
        json!({"key": "dist", "type": "number", "default": d.dist, "min": 0, "max": 400, "step": 1}),
    ];
    let mut host = vec![json!({"key": "host", "type": "characters", "default": d.host})];
    host.extend(common.clone());
    json!({
        "maxSeats": MAX_INTERACTIVE_SEATS,
        "seatSystem": {
            "default": d.seat_system.as_str(),
            "options": [SeatSystem::Single.as_str(), SeatSystem::Double.as_str()],
        },
        "panels": { "host": host, "turn": common },
    })
}

/// 计算互动预览/舞台共用的座位坐标与朝外方向符号。
fn seat_coords_rule(r: &Value) -> Value {
    let layout = match r.get("layout").and_then(Value::as_str).unwrap_or("linear") {
        "arc" => SeatLayout::Arc,
        "two_row" => SeatLayout::TwoRow,
        "court" => SeatLayout::Court,
        _ => SeatLayout::Linear,
    };
    let n = r.get("n").and_then(Value::as_u64).unwrap_or(2) as usize;
    let seat = r.get("seat").and_then(Value::as_u64).unwrap_or(0) as usize;
    let major = if r.get("major").and_then(Value::as_str) == Some("right") {
        Side::Right
    } else {
        Side::Left
    };
    let natural = r.get("natural").and_then(Value::as_bool).unwrap_or(false);
    let (x, y_off, scale) = seat_coords(layout, seat, n, natural, major);
    let mut t = if n <= 1 {
        0.5
    } else {
        seat as f64 / (n - 1) as f64
    };
    if major == Side::Right {
        t = 1.0 - t;
    }
    let sign = if (t - 0.5).abs() < 1e-9 {
        0
    } else if t < 0.5 {
        -1
    } else {
        1
    };
    json!({ "x": x, "yOff": y_off, "scale": scale, "sign": sign })
}

/// 生成多人互动对话片段行（供演出组合工坊 `show-hub.js` 使用，避免 JS 重复拼装语法规则）。
fn dialogue_lines_rule(r: &Value) -> Result<Value, String> {
    let known: Vec<String> = r
        .get("known")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    let mut names: Vec<String> = Vec::new();
    if let Some(arr) = r.get("names").and_then(Value::as_array) {
        for v in arr {
            if let Some(s) = v.as_str() {
                if !s.trim().is_empty() && !names.iter().any(|x| x == s) {
                    names.push(s.to_string());
                }
            }
        }
    }
    if names.is_empty() || names.len() > MAX_INTERACTIVE_SEATS {
        return Err("请选择 1–10 位参与角色".into());
    }
    if !known.is_empty()
        && names.iter().any(|n| {
            !known.iter().any(|k| k == n)
                || n.chars().any(|c| matches!(c, '[' | ']' | '\r' | '\n' | ',' | '，'))
        })
    {
        return Err("参与角色已变化，请重新选择".into());
    }
    let mode = r.get("mode").and_then(Value::as_str).unwrap_or("turn");
    let raw_seats = r
        .get("seats")
        .and_then(Value::as_f64)
        .filter(|x| x.is_finite() && *x != 0.0)
        .unwrap_or(names.len() as f64);
    let count = (raw_seats.round() as i64).clamp(2, MAX_INTERACTIVE_SEATS as i64) as usize;
    let kind = if mode == "host" {
        "host".to_string()
    } else if count == 2 {
        "turn".to_string()
    } else {
        format!("turn{count}")
    };
    let fps = r
        .get("fps")
        .and_then(Value::as_f64)
        .filter(|x| x.is_finite() && *x > 0.0)
        .unwrap_or(30.0);
    let seconds = r
        .get("seconds")
        .and_then(Value::as_f64)
        .filter(|x| x.is_finite())
        .unwrap_or(0.0);
    let dur = (seconds * fps).round().clamp(0.0, 120.0) as i64;
    let layout = match r.get("layout").and_then(Value::as_str).unwrap_or("arc") {
        s @ ("linear" | "arc" | "two_row" | "court") => s,
        _ => "arc",
    };
    let weaken = match r.get("weaken").and_then(Value::as_str).unwrap_or("dim") {
        s @ ("dim" | "opacity" | "blur" | "exit" | "none") => s,
        _ => "dim",
    };
    let mut parameters = vec![
        format!("layout={layout}"),
        format!("weaken={weaken}"),
        format!("dur={dur}"),
    ];
    let host = r.get("host").and_then(Value::as_str).unwrap_or("");
    if mode == "host" {
        if !names.iter().any(|n| n == host) {
            return Err("请选择参与角色中的常驻主角".into());
        }
        parameters.push(format!("host={host}"));
    }
    let order: Vec<String> = match r.get("speakers").and_then(Value::as_array) {
        Some(arr) => arr.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        None => names.clone(),
    };
    if order.is_empty() {
        return Err("请至少添加一句发言".into());
    }
    if order.iter().any(|n| !names.iter().any(|x| x == n)) {
        return Err("发言顺序包含未参与的角色".into());
    }
    if order.len() > 80 {
        return Err("单次最多插入 80 句，后续可继续添加".into());
    }
    let lines = r.get("lines").and_then(Value::as_array);
    let mut rows = vec![
        "<interactive:settings>:double".to_string(),
        format!("<interactive:{kind}:settings>:{}", parameters.join(",")),
    ];
    for (i, name) in order.iter().enumerate() {
        let mut rest: Vec<String> = if i == 0 {
            names.iter().filter(|n| n.as_str() != name.as_str()).cloned().collect()
        } else {
            Vec::new()
        };
        if mode == "host" {
            rest.sort_by_key(|n| if n == host { 0 } else { 1 });
        }
        let raw_text = lines
            .and_then(|arr| arr.get(i))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let text = if raw_text.is_empty() {
            format!("{name}的台词")
        } else {
            raw_text.to_string()
        };
        if text.contains('\r') || text.contains('\n') {
            return Err("每句台词请写在一行内".into());
        }
        let take = if mode == "host" { 1 } else { count - 1 };
        let mut group = vec![name.clone()];
        group.extend(rest.into_iter().take(take));
        rows.push(format!("[{}]:{text}", group.join(",")));
    }
    rows.push(format!("<interactive:{kind}>:off"));
    Ok(json!(rows))
}

/// `interactive.*` 规则 op（经 `rules::dispatch` 同时提供给浏览器 WASM 与原生 `/api/rules`）。
pub fn dispatch(op: &str, r: &Value) -> Result<Value, String> {
    match op {
        "interactive.schema" => Ok(schema()),
        "interactive.seatCoords" => Ok(seat_coords_rule(r)),
        "interactive.dialogueLines" => dialogue_lines_rule(r),
        _ => Err("不支持的内核规则操作".into()),
    }
}

#[cfg(test)]
mod schema_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn schema_defaults_come_from_interactive_config() {
        let s = schema();
        assert_eq!(s["maxSeats"], 10);
        assert_eq!(s["seatSystem"]["default"], "single");
        assert_eq!(s["seatSystem"]["options"], json!(["single", "double"]));
        let turn = s["panels"]["turn"].as_array().unwrap();
        assert_eq!(turn.len(), 10);
        let host = s["panels"]["host"].as_array().unwrap();
        assert_eq!(host.len(), 11);
        assert_eq!(host[0]["key"], "host");
        assert_eq!(host[0]["default"], "");
        let find = |key: &str| -> Value { turn.iter().find(|p| p["key"] == key).cloned().unwrap() };
        assert_eq!(find("rate")["default"].as_f64(), Some(65.0));
        assert_eq!(find("dur")["default"], 15);
        assert_eq!(find("back")["default"].as_f64(), Some(45.0));
        assert_eq!(find("down")["default"].as_f64(), Some(30.0));
        assert_eq!(find("in_dur")["default"], 15);
        assert_eq!(find("out_dur")["default"], 15);
        assert_eq!(find("dist")["default"].as_f64(), Some(64.0));
        assert_eq!(find("major")["default"], "left");
        assert_eq!(find("layout")["default"], "linear");
        assert_eq!(find("weaken")["default"], "dim");
        assert_eq!(find("layout")["options"], json!(["linear", "arc", "two_row", "court"]));
        let c = dispatch("interactive.seatCoords", &json!({"layout":"linear","seat":0,"n":2,"major":"left"})).unwrap();
        assert_eq!(c["x"], 460.0);
        assert_eq!(c["sign"], -1);
        let rows = dispatch("interactive.dialogueLines", &json!({
            "names": ["甲", "乙"], "known": ["甲", "乙"], "mode": "turn", "seats": 2, "layout": "arc", "weaken": "dim", "seconds": 0.5, "fps": 30
        })).unwrap();
        assert_eq!(rows[0], "<interactive:settings>:double");
        assert_eq!(rows[1], "<interactive:turn:settings>:layout=arc,weaken=dim,dur=15");
        assert_eq!(rows[2], "[甲,乙]:甲的台词");
        assert_eq!(rows[3], "[乙]:乙的台词");
        assert_eq!(rows[4], "<interactive:turn>:off");
        assert!(dispatch("interactive.nope", &json!({})).is_err());
    }
}
