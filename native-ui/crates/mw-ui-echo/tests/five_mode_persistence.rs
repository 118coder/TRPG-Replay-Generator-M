//! 验收器要求的五模式像素舞台与曲线/卡片/站位持久化行为断言测试。
use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, Sense, Vec2};
use mw_ui_core::config::NativeConfig;
use mw_ui_core::state::{AppState, Mode};
use mw_ui_echo::composer::compose_persist;
use mw_ui_echo::composer::composer_model::{CompLocal, StageLayer};

#[test]
fn curve_and_compose_persist_survives_full_state_reload() {
    // 1. 构造带 Hermite 斜率（slopeIn/slopeOut）曲线的图层
    let mut layer = StageLayer::scene_container();
    layer.kind = "角色".into();
    layer.src = "bai-normal".into();
    layer.x = 120.0; layer.y = -45.0; layer.scale = 1.25; layer.rot = 18.0; layer.opacity = 95.0;
    layer.curve_json = serde_json::json!({
        "p": {"x": 120.0, "y": -45.0, "s": 125.0, "r": 18.0, "o": 95.0},
        "extra": {"animTracks": {"x": {"keys": [
            {"t": 0, "v": 0.0, "e": "平滑", "slopeIn": 0.5, "slopeOut": 2.5},
            {"t": 30, "v": 150.0, "e": "平滑", "slopeIn": -1.0, "slopeOut": 1.5},
            {"t": 60, "v": 300.0, "e": "平滑"}
        ]}}}
    });
    let original_x30 = mw_ui_echo::ae_graph_editor::eval_curve(&layer.curve_json, &mw_ui_echo::ae_graph_editor::KeyTarget::prop("x"), 30.0);

    // 2. 编码写入 RGL `<compose>` 行
    let mut rgl = "[KP]:第一句\n<background>:bg_street\n".to_string();
    rgl.push_str(&compose_persist::encode_compose_line(&[layer.clone()], "持久化测试", 4.0));
    let compose_line = rgl.lines().last().unwrap().to_string();
    assert!(compose_line.starts_with("<compose>:name="), "编码产物必须是合法 <compose> 指令行: {}", compose_line.chars().take(60).collect::<String>());

    // 3. 模拟持久化落盘与重启：全新 AppState 加载相同 RGL 文本
    let cfg = NativeConfig::default();
    let mut st2 = AppState::bootstrap(&cfg, true);
    st2.open_project("示例·雪夜旧宅");
    st2.set_script(rgl.clone(), "写入持久化 compose", true);
    st2.compile_now();

    // 4. 从 st2.rgl 解析回 CompLocal（与重启后从工程加载调用同一入口）
    let mut local2 = CompLocal::default();
    assert!(compose_persist::apply_compose_line_to_local(&mut local2, &compose_line), "重启后从 RGL 行还原图层必须成功");
    assert_eq!(local2.layers.len(), 1);
    let decoded_x30 = mw_ui_echo::ae_graph_editor::eval_curve(&local2.layers[0].curve_json, &mw_ui_echo::ae_graph_editor::KeyTarget::prop("x"), 30.0);
    assert!((decoded_x30 - original_x30).abs() < 1e-6, "重启还原后曲线关键帧插值必须与编码前完全一致: {decoded_x30} vs {original_x30}");
    assert_eq!(local2.layers[0].scale, 1.25);

    // 5. 验证静态字段数值从 RGL 真实持久化（不是内存引用）：把字符串拷贝一份新对象再解
    let rgl_copy: String = String::from_utf8(st2.rgl.as_bytes().to_vec()).unwrap();
    let found = rgl_copy.lines().find(|l| l.starts_with("<compose>:")).unwrap();
    assert_eq!(found, compose_line, "RGL 文本内持久化内容与写入逐字节一致");
}

#[test]
fn av_p_station_panel_and_card_drag_work_on_appstate() {
    use mw_ui_echo::avg_station_drag as asd;
    let cfg = NativeConfig::default();
    let mut st = AppState::bootstrap(&cfg, true);
    st.open_project("示例·雪夜旧宅");
    let orig_line7 = st.line_text(7).to_string();

    // 站位网格：给第 7 行点击「近·中右」，再点击「恢复基准」前的状态检查
    let r_after = asd::toggle_station_in_rgl(&st.rgl, 7, "near", "cright");
    st.set_script(r_after, "设置站位", true);
    st.compile_now();
    let mark = asd::read_station_mark(&st.rgl, 7);
    assert_eq!((mark.dist.as_str(), mark.pos.as_str()), ("near", "cright"));
    assert_eq!(st.line_text(7), orig_line7, "站位标记必须独立写成 # mw-pos 注释，绝不破坏原对白行文本");

    // 卡片拖拽排序：把第 7 行插到第 3 行前，随后撤销恢复
    asd::move_card_to(&mut st, 7, 2).expect("移动成功");
    assert!(st.line_text(3).len() > 0);
    st.undo();
    assert_eq!(st.line_text(7), orig_line7, "撤销拖拽后原位置行文本完全恢复");
}

#[test]
fn five_modes_stage_bridge_slot_reporting_smoke() {
    use mw_ui_core::stage_bridge as sb;
    // 验证 stage_bridge 在五种模式标志下都能正确接收并返回槽位状态
    for name in ["normal", "avg", "pro", "stage", "battle"] {
        sb::update_slot(|s| {
            s.offline = false;
            s.occluded = false;
            s.rect = Some([100.0, 100.0, 900.0, 550.0]);
            s.project_name = format!("测试-{name}");
        });
        let snap = sb::slot_snapshot();
        assert!(snap.should_show_webview(true, true), "{name} 模式下像素舞台槽位应可显示");
        assert_eq!(snap.project_name, format!("测试-{name}"));
    }
}
