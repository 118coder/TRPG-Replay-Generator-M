//! `<compose>` 图层属性 + 关键帧 + Hermite 曲线（`slopeIn`/`slopeOut`）持久化往返测试。
use mw_ui_core::config::NativeConfig;
use mw_ui_core::state::{AppState, CompileState};
use mw_ui_echo::composer::composer_model::{CompLocal, LayerFx, StageLayer};
use mw_ui_echo::composer::compose_persist as cp;
use serde_json::{json, Value};

fn sample_layer() -> StageLayer {
    let curve_json = json!({
        "p": {"x": -120.25, "y": 64.5, "s": 135.0, "r": 22.5, "o": 87.5},
        "keys": [
            [-10, 840.0, 604.0, 120.0, 10.0, 80.0, "平滑"],
            [0, 839.75, 604.5, 135.0, 22.5, 87.5, "平滑"],
            [45, 1140.0, 500.0, 160.0, 30.0, 100.0, "加速"],
            [120, 1200.0, 540.0, 150.0, 0.0, 90.0, "保持"]
        ],
        "extra": {
            "animTracks": {
                "x": {"keys": [
                    {"t": 0, "v": -120.25, "e": "平滑", "slopeIn": -0.25, "slopeOut": 3.5},
                    {"t": 30, "v": 80.0, "e": "匀速", "slopeIn": 1.25, "slopeOut": 0.5},
                    {"t": 90, "v": 240.5, "e": "保持"}
                ]},
                "s": {"keys": [
                    {"t": 0, "v": 120.0, "e": "平滑", "slopeIn": 0.4, "slopeOut": 2.75},
                    {"t": 45, "v": 180.5, "e": "减速", "slopeIn": -1.5, "slopeOut": 0.75}
                ]},
                "params": {"amount": {"keys": [
                    {"t": 0, "v": 0.5, "e": "平滑", "slopeIn": 0.1, "slopeOut": 0.8},
                    {"t": 60, "v": 1.2, "e": "平滑", "slopeIn": -0.3, "slopeOut": 0.2}
                ]}}
            }
        }
    });
    StageLayer {
        id: 7, name: "小白,主角 (特写)".into(), kind: "角色".into(), src: "bai-normal".into(),
        fx: "transform.flipX".into(), visible: true, lock: false,
        x: -120.25, y: 64.5, scale: 1.35, rot: 22.5, opacity: 87.5, start: 0.0, end: 4.0,
        props_anim: [true, true, true, false],
        prop_keys: [vec![0.0, 1.0, 3.0], vec![0.0, 2.5], vec![0.0, 1.5], vec![0.25]],
        effects: vec![LayerFx {
            name: "发光".into(), fx_id: "color.glow".into(), anim: true,
            keys: vec![0.0, 1.0], params: vec![("value".into(), 18.5)],
        }],
        curve_json,
    }
}

#[test]
fn roundtrip_preserves_keys_slopes_prop_keys_and_effects() {
    let mut layer = sample_layer();
    layer.prop_keys[3] = vec![0.25]; // 未开秒表的标记仍应保留
    let line = cp::encode_compose_line(&[layer.clone()], &layer.name.clone().replace(',', "，"), 5.0);
    let layer_line = cp::encode_compose_line(&[layer.clone()], "曲线测试", 5.0);
    assert!(layer_line.starts_with("<compose>:name=曲线测试,time=(0,150),data={"));
    assert!(line.starts_with("<compose>:name="));

    let (decoded, dur) = cp::decode_compose_line(&line).expect("compose 行可解析");
    assert!((dur - 5.0).abs() < 1e-4);
    assert_eq!(decoded.len(), 1, "派生的特效图层不应在还原成 StageLayer 时重复出现");
    let got = &decoded[0];
    assert_eq!(got.id, layer.id);
    assert_eq!(got.name, layer.name);
    assert_eq!(got.kind, layer.kind);
    assert_eq!(got.src, layer.src);
    assert_eq!(got.fx, layer.fx);
    assert_eq!(got.visible, layer.visible);
    assert_eq!(got.lock, layer.lock);
    assert!((got.x - layer.x).abs() < 1e-5);
    assert!((got.y - layer.y).abs() < 1e-5);
    assert!((got.scale - layer.scale).abs() < 1e-6);
    assert!((got.rot - layer.rot).abs() < 1e-5);
    assert!((got.opacity - layer.opacity).abs() < 1e-5);
    assert_eq!(got.props_anim, layer.props_anim);
    assert_eq!(got.prop_keys, layer.prop_keys);
    assert_eq!(got.effects, layer.effects);
    assert_eq!(got.curve_json, layer.curve_json, "curve_json 关键帧与 Hermite 斜率必须往返完全一致");

    // 校验写出的 Web 字段：顶层 animTracks（绝对坐标 + 斜率）、关键帧数组、预设。
    let (_, _, _, data) = cp::parse_compose_parts(&line).unwrap();
    let obj = &data["图层"][0];
    assert_eq!(obj["关键帧"].as_array().unwrap().len(), 4);
    let at_x = obj["animTracks"]["x"]["keys"][1].as_object().unwrap();
    assert_eq!(at_x["t"].as_f64().unwrap(), 30.0);
    assert!((at_x["v"].as_f64().unwrap() - 1040.0).abs() < 1e-6, "Web animTracks.x 应为画布绝对坐标");
    assert_eq!(at_x["slopeOut"].as_f64().unwrap(), 0.5);
    assert_eq!(at_x["slopeIn"].as_f64().unwrap(), 1.25);
    assert_eq!(obj["animTracks"]["params"]["amount"]["keys"][0]["slopeIn"].as_f64().unwrap(), 0.1);
    // 内核对 x 的编码也应带关键帧数值
    assert_eq!(obj["关键帧"][0][1].as_f64().unwrap(), 839.75);
}

#[test]
fn decodes_external_web_style_compose_line() {
    // 不带 nativeComp 的外部 Web 标准 `<compose>` 行（中文键 + 顶层 animTracks）也能还原。
    let line = "<compose>:name=Web外部,time=(0,120),data={\"版本\":2,\"帧率\":30,\"图层\":[{\"编号\":2,\"名称\":\"角色A\",\"类型\":\"角色\",\"素材\":\"bai-normal\",\"入点\":0,\"出点\":120,\"预设\":\"fx.mono\",\"animTracks\":{\"x\":{\"keys\":[{\"t\":0,\"v\":660,\"e\":\"平滑\",\"slopeOut\":4.0},{\"t\":60,\"v\":1060,\"e\":\"平滑\",\"slopeIn\":2.5}]},\"s\":{\"keys\":[{\"t\":0,\"v\":100,\"slopeOut\":1.0},{\"t\":60,\"v\":150,\"slopeIn\":-0.5}]}} ,\"关键帧\":[[0,660,540,100,0,100,\"平滑\"],[60,1060,540,150,0,100,\"平滑\"]]}]}";
    let (layers, dur) = cp::decode_compose_line(line).unwrap();
    assert_eq!(dur, 4.0);
    assert_eq!(layers.len(), 1);
    let l = &layers[0];
    assert!((l.x - (-300.0)).abs() < 1e-4, "660-960=-300, got {}", l.x);
    assert!(l.y.abs() < 1e-4, "540-540 应为 0, got {}", l.y);
    assert_eq!(l.fx, "fx.mono");
    let tracks = &l.curve_json["extra"]["animTracks"];
    assert_eq!(tracks["x"]["keys"][0]["slopeOut"].as_f64().unwrap(), 4.0);
    assert!((tracks["x"]["keys"][0]["v"].as_f64().unwrap() - (-300.0)).abs() < 1e-6);
    assert_eq!(tracks["s"]["keys"][1]["slopeIn"].as_f64().unwrap(), -0.5);
}

#[test]
fn headless_appstate_apply_load_and_rgldoc_format() {
    let mut st = AppState::bootstrap(&NativeConfig::default(), true);
    st.new_blank_project();
    assert!(st.doc_raw.is_some());
    let mut local = CompLocal::default();
    local.layers = vec![sample_layer()];
    let mut es = mw_ui_echo::uistate::EchoUi::default();
    es.stage_title_buf = "无头闭环演出".into();
    es.stage_duration_buf = "5.00".into();
    st.select_line(0);
    mw_ui_echo::composer::apply_draft_to_script(&mut st, &mut local, &es);
    assert!(st.rgl.contains("<compose>:name=无头闭环演出,time=(0,150),data="), "rgl: {}", st.rgl);
    assert!(!local.dirty);
    assert_ne!(st.compile_state, CompileState::Failed, "离线 compile_now 不应失败");
    assert!(!st.diagnostics.iter().any(|d| d.severity == "error"));

    // 找到刚写入的 <compose> 行（select_line 用 0 基索引）
    let (idx, line_txt) = st.rgl.lines().enumerate().find(|(_, l)| l.trim_start().starts_with("<compose>:")).map(|(i, l)| (i, l.to_string())).unwrap();
    assert_eq!(cp::parse_compose_parts(&line_txt).unwrap().2, 150, "time=(s,e) 参数必须合法且 e>s");
    let doc = mw_ui_echo::rgldoc::RglDoc::parse(&st.rgl);
    assert!(!doc.lines.is_empty(), "rgldoc 应能解析含 <compose> 的剧本");

    st.selection_line = idx;
    assert!(cp::load_compose_from_line(&mut st), "从 st.rgl 选中行加载 <compose> 应成功");
    let (loaded_layers, title, dur, link) = cp::take_pending_compose_load().expect("存在待消费草稿");
    assert_eq!(title, "无头闭环演出");
    assert!((dur - 5.0).abs() < 1e-4);
    assert_eq!(link, idx + 1);
    assert_eq!(loaded_layers.len(), 1);
    assert_eq!(loaded_layers[0].curve_json, local.layers[0].curve_json);
    assert_eq!(loaded_layers[0].prop_keys, local.layers[0].prop_keys);
}

#[test]
fn live_http_compile_has_zero_errors_if_server_running() {
    let cfg = NativeConfig::default();
    let mut st = AppState::bootstrap(&cfg, false);
    if st.connection.is_offline_demo() {
        eprintln!("跳过：本机 8787 服务端未运行，离线 demo_compile 已在上一测试覆盖");
        return;
    }
    st.new_blank_project();
    let mut local = CompLocal::default();
    local.layers = vec![sample_layer()];
    let mut es = mw_ui_echo::uistate::EchoUi::default();
    es.stage_title_buf = "联机编译验证".into();
    es.stage_duration_buf = "5.00".into();
    mw_ui_echo::composer::apply_draft_to_script(&mut st, &mut local, &es);
    st.compile_now();
    let errs: Vec<_> = st.diagnostics.iter().filter(|d| d.severity == "error").map(|d| &d.message).collect();
    assert!(errs.is_empty(), "服务端 /api/compile 编译 <compose> 应 0 error: {:?}", errs);
    assert_eq!(st.compile_state, CompileState::Ready);
}
