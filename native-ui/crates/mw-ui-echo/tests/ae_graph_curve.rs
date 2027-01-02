//! 曲线编辑器测试：用 `#[path]` 直接引入自包含模块验证。
use egui::{Event, Modifiers, Pos2, RawInput, Rect, Vec2};
use serde_json::{json, Value};

#[path = "../src/ae_graph_editor.rs"]
mod ae_graph_editor;
use ae_graph_editor::*;

fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "数值不一致: {} vs {}", a, b);
}

#[test]
fn ease_presets_match_web_kernel() {
    let cases: [(&str, [f64; 10]); 8] = [
        ("平滑", [0.0, 0.0, 0.0338, 0.125, 0.3528, 0.5, 0.6472, 0.8942, 1.0, 1.0]),
        ("匀速", [0.0, 0.0, 0.13, 0.25, 0.42, 0.5, 0.58, 0.77, 1.0, 1.0]),
        ("加速", [0.0, 0.0, 0.0169, 0.0625, 0.1764, 0.25, 0.3364, 0.5929, 1.0, 1.0]),
        ("减速", [0.0, 0.0, 0.2431, 0.4375, 0.6636, 0.75, 0.8236, 0.9471, 1.0, 1.0]),
        ("急停", [0.0, 0.0, 0.42710239, 0.68359375, 0.88683504, 0.9375, 0.96888304, 0.99720159, 1.0, 1.0]),
        ("弹跳", [0.0, 0.0, 0.04219375, 0.02734375, 0.240975, 0.234375, 0.130975, 0.59994375, 1.0, 1.0]),
        ("保持", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0]),
        ("未知", [0.0, 0.0, 0.0338, 0.125, 0.3528, 0.5, 0.6472, 0.8942, 1.0, 1.0]),
    ];
    let ps = [-0.2, 0.0, 0.13, 0.25, 0.42, 0.5, 0.58, 0.77, 1.0, 1.4];
    for (name, expected) in cases {
        for (i, &p) in ps.iter().enumerate() {
            let got = if name == "未知" { track_ease("平滑", p) } else { track_ease(name, p) };
            approx(got, expected[i]);
        }
        let _ = ease_influence(name);
        let _ = preset_bezier_controls(name);
    }
    assert_eq!(ease_influence("未知"), (0.33, 0.67));
    // 内核 pose 的保持与未知回退。
    assert_eq!(kernel_ease("保持", 0.3), 0.3);
    approx(kernel_ease("匀速", 0.42), 0.42);
}

#[test]
fn track_eval_matches_js_proptracks_cut_curve() {
    // 由 Node 执行原版 scene-prop-tracks.js + kernel cut.curve 得到的真值。
    let layer = json!({
        "keys": [{"t":0,"x":100,"e":"平滑"},{"t":30,"x":400,"e":"加速"}],
        "extra": { "animTracks": { "x": { "keys": [
            {"t":0,"v":100,"e":"平滑","slopeOut":0.5},
            {"t":30,"v":400,"e":"平滑","slopeIn":-0.2},
            {"t":50,"v":250,"e":"保持","slopeOut":0.8},
            {"t":70,"v":500,"e":"匀速","slopeOut":2.0},
            {"t":100,"v":600,"e":"加速"}
        ] } } }
    });
    let target = KeyTarget::prop("x");
    let expected = [
        (-5.0, 100.0), (0.0, 100.0), (5.0, 124.09722222222223), (12.3, 212.67328899999998),
        (29.0, 399.22522222222216), (30.0, 400.0), (40.0, 325.0), (49.5, 250.1875),
        (50.0, 250.0), (60.0, 250.0), (69.0, 250.0), (70.0, 500.0), (85.0, 545.0),
        (100.0, 600.0), (105.0, 600.0),
    ];
    for (t, v) in expected {
        approx(eval_curve(&layer, &target, t), v);
    }
}

#[test]
fn legacy_pose_and_chinese_keys_match_kernel_pose() {
    // 内核 pose 在「保持」段恒返回 a 值；其它段用命名缓动（注意与 PropTracks 对「保持」走 a.e 的细微差别：二者一致都返回 a.v）。
    let layer = json!({
        "p": {"value": "18"},
        "keys": [
            {"t": 0, "x": 0, "y": 0, "s": 100, "r": 0, "o": 0, "e": "平滑", "v": {"value": 0}},
            {"t": 40, "x": 400, "y": 200, "s": 100, "r": 90, "o": 100, "e": "保持", "v": {"value": 20}},
            {"t": 80, "x": 800, "y": 400, "s": 200, "r": 0, "o": 50, "e": "加速", "v": {"value": 60}}
        ]
    });
    let x = KeyTarget::prop("x");
    approx(eval_curve(&layer, &x, -5.0), 0.0);
    approx(eval_curve(&layer, &x, 0.0), 0.0);
    // inout(10/40=0.25) = 2*0.25^2 = 0.125 -> x = 50
    approx(eval_curve(&layer, &x, 10.0), 50.0);
    // 保持段 40..80 内 x 保持 400。
    approx(eval_curve(&layer, &x, 60.0), 400.0);
    // 第三段 e=保持 在区间 40..80 保持；80 之后用 key[1].e='保持' 恒返回 400。
    approx(eval_curve(&layer, &x, 79.9), 400.0);
    approx(eval_curve(&layer, &x, 80.0), 800.0);
    let pk = KeyTarget::param("value");
    // PropTracks.apply 无参数轨道时参数走 a.v 插值，b 在 v 里缺省用 start，内核 pose 对保持段原样返回 a.v。
    approx(eval_curve(&layer, &pk, 20.0), 10.0);

    // 中文 <compose> 编码：关键帧数组 [t,x,y,s,r,o,e,v]。
    let cn = json!({
        "名称": "测试", "参数": {"value": "10"},
        "关键帧": [[0, 0, 0, 100, 0, 0, "匀速", {"value": 0}], [20, 100, 0, 100, 0, 100, "匀速", {"value": 100}]]
    });
    approx(eval_curve(&cn, &x, 5.0), 25.0);
    approx(eval_curve(&cn, &pk, 10.0), 50.0);
    assert_eq!(keys_of_target(&cn, &x).len(), 2);
}

#[test]
fn apply_curves_and_handle_drag_write_back_json() {
    let mut layer = json!({
        "lock": false,
        "keys": [
            {"t": 0, "x": 0, "e": "保持"},
            {"t": 40, "x": 400, "e": "匀速"},
            {"t": 80, "x": 800, "e": "平滑"}
        ]
    });
    let x = KeyTarget::prop("x");
    // 数值修改：旧联合键原地更新，并保留两位小数舍入。
    assert!(set_key_value(&mut layer, &x, 40.0, 123.456));
    assert_eq!(layer["keys"][1]["x"], json!(123.46));

    // 预设切换清理 slope 并写 e。
    layer["extra"]["animTracks"]["x"]["keys"] = json!([{"t":0,"v":0,"e":"平滑"},{"t":40,"v":123.46,"e":"匀速","slopeOut":3.0},{"t":80,"v":800,"e":"平滑"}]);
    assert!(set_key_ease_preset(&mut layer, &x, 40.0, "加速"));
    assert_eq!(layer["extra"]["animTracks"]["x"]["keys"][1]["e"], json!("加速"));
    assert!(layer["extra"]["animTracks"]["x"]["keys"][1].get("slopeOut").is_none());

    // 句柄拖动：右柄拖动后 slopeOut 写入轨道，保持段自动恢复平滑。
    layer["extra"]["animTracks"]["x"]["keys"][0]["e"] = json!("保持");
    let keys = keys_of_target(&layer, &x);
    let st = ArmDragStart::from_keys(&keys, 0, 1, 120.0, 800.0).unwrap();
    assert!(apply_handle_drag(&mut layer, &x, 0.0, &st, 12.0, 40.0, 0.1, 0.5, false));
    let k0 = &layer["extra"]["animTracks"]["x"]["keys"][0];
    assert_eq!(k0["e"], json!("平滑"));
    assert!(k0["slopeIn"].is_number() && k0["slopeOut"].is_number());
    assert_eq!(k0["slopeIn"], k0["slopeOut"]);

    // Alt 单侧：只改右侧，不动左侧。
    let before_in = k0["slopeIn"].clone();
    let st_right = ArmDragStart::from_keys(&keys_of_target(&layer, &x), 0, 1, 120.0, 800.0).unwrap();
    assert!(apply_handle_drag(&mut layer, &x, 0.0, &st_right, 0.0, -30.0, 0.1, 0.5, true));
    let k0b = &layer["extra"]["animTracks"]["x"]["keys"][0];
    assert_eq!(k0b["slopeIn"], before_in);

    // 帧位置移动夹取在相邻关键帧之间。
    let nt = move_key_time(&mut layer, &x, 40.0, -10.0).unwrap();
    assert_eq!(nt, 1.0);

    // apply_curves_to_layer 批量写回并排序。
    let batch = vec![
        Keyframe { t: 60.0, v: 700.0, e: "匀速".into(), slope_in: None, slope_out: None, is_track: true },
        Keyframe { t: 10.0, v: 20.0, e: "平滑".into(), slope_in: None, slope_out: Some(1.0), is_track: true },
    ];
    assert!(apply_curves_to_layer(&mut layer, &x, &batch));
    let arr = layer["extra"]["animTracks"]["x"]["keys"].as_array().unwrap();
    assert_eq!(arr[0]["t"], json!(10));
    assert_eq!(arr[1]["t"], json!(60));
}

use mw_ui_core::theme::Theme;
use mw_ui_core::tokens::{Scheme, Skin};

fn setup_ui() -> (egui::Context, Theme) {
    let ctx = egui::Context::default();
    let mut fdefs = egui::FontDefinitions::default();
    if let Ok(bytes) = std::fs::read("E:/网页小工具/摸工坊/frontend/skins/echo/fonts/SourceHanSansCN-Regular.otf") {
        fdefs.font_data.insert("test-cjk".into(), egui::FontData::from_owned(bytes));
        fdefs.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "test-cjk".into());
    }
    ctx.set_fonts(fdefs);
    (ctx, Theme::from_scheme(Skin::Echo, Scheme::Light))
}

fn run_ui_frame(
    ctx: &egui::Context, theme: &Theme, layer: &mut Value, state: &mut GraphEditorState,
    head: f64, events: Vec<Event>, t: f64,
) -> GraphEditorResult {
    let mut res = GraphEditorResult::default();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 320.0))),
        time: Some(t), events, focused: true, ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            res = draw_graph_editor(ui, &theme.tokens, Some(layer), 120.0, 30.0, head, Some((10.0, 100.0)), state);
        });
    });
    res
}

#[test]
fn headless_draw_click_drag_and_preset_buttons() {
    let (ctx, theme) = setup_ui();
    let mut layer = json!({
        "name": "测试角色", "lock": false,
        "keys": [
            {"t": 0, "x": 100, "e": "平滑"},
            {"t": 40, "x": 500, "e": "匀速"},
            {"t": 80, "x": 200, "e": "平滑"}
        ]
    });
    let mut state = GraphEditorState::default();
    state.mode = GraphMode::Value;
    for i in 0..3 {
        run_ui_frame(&ctx, &theme, &mut layer, &mut state, 20.0, vec![], 1.0 + i as f64 * 0.05);
    }
    let geom = state.last_geometry.expect("应记录绘图几何");
    let x40 = geom.x_of(40.0);
    let y40 = geom.y_value(500.0);
    assert!(geom.plot.contains(Pos2::new(x40, y40)));

    // 点击第 40 帧关键帧：seek 到 40 并选中。
    let p = Pos2::new(x40, y40);
    run_ui_frame(&ctx, &theme, &mut layer, &mut state, 20.0, vec![Event::PointerMoved(p)], 1.2);
    let r1 = run_ui_frame(&ctx, &theme, &mut layer, &mut state, 20.0, vec![
        Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ], 1.25);
    assert_eq!(r1.seek_to, Some(40.0));
    assert_eq!(state.selected_t, Some(40.0));

    // 拖动关键帧数值：向上拖 30px 应增加 v。
    let press = run_ui_frame(&ctx, &theme, &mut layer, &mut state, 20.0, vec![
        Event::PointerMoved(p),
        Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
    ], 1.3);
    assert_eq!(state.selected_t, Some(40.0));
    let p2 = Pos2::new(p.x + 2.0, p.y - 30.0);
    let mut changed_any = press.changed;
    for i in 1..=4 {
        let pp = Pos2::new(p.x + 2.0, p.y - 30.0 * i as f32 / 4.0);
        let r = run_ui_frame(&ctx, &theme, &mut layer, &mut state, 20.0, vec![Event::PointerMoved(pp)], 1.3 + i as f64 * 0.02);
        changed_any |= r.changed;
    }
    run_ui_frame(&ctx, &theme, &mut layer, &mut state, 20.0, vec![
        Event::PointerButton { pos: p2, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ], 1.45);
    assert!(changed_any, "拖动关键帧应触发写回");
    let v40 = keys_of_target(&layer, &KeyTarget::prop("x")).into_iter().find(|k| k.t == 40.0).unwrap().v;
    assert!(v40 > 505.0, "向上拖关键帧应增大数值，实际 {}", v40);

    // 切回速度图验证绘制与手柄/按钮不崩溃。
    state.mode = GraphMode::Speed;
    for i in 0..4 {
        run_ui_frame(&ctx, &theme, &mut layer, &mut state, 25.0, vec![], 2.0 + i as f64 * 0.03);
    }
}

#[test]
fn hermite_24_random_cases_match_cut_curve() {
    let rows = [
        (887.49, 1.06, 113.0, 0.377, Some(0.382), Some(0.497), true, 605.865675),
        (-471.92, 958.98, 79.0, 0.439, None, Some(-0.139), false, 114.439451),
        (594.02, -723.03, 72.0, 0.627, Some(-0.343), None, false, -312.161707),
        (-903.64, -733.80, 100.0, 0.642, Some(0.590), Some(-1.418), true, -757.738828),
        (918.72, -2.40, 184.0, 0.839, Some(1.388), Some(1.852), false, 28.475389),
        (-365.83, 566.66, 168.0, 0.214, None, Some(1.014), false, -262.126441),
        (-145.52, -484.25, 185.0, 0.092, Some(0.966), None, true, -137.434980),
        (-331.22, 129.10, 79.0, 0.632, Some(-0.473), Some(-1.441), false, 1.500722),
        (-772.23, 543.86, 86.0, 0.915, Some(0.447), Some(1.047), false, 510.796612),
        (235.27, 468.40, 63.0, 0.863, None, Some(-1.677), true, 471.028151),
        (-138.06, 702.71, 17.0, 0.927, Some(-0.957), None, false, 689.842389),
        (633.31, 213.95, 182.0, 0.109, Some(0.388), Some(1.330), false, 622.997094),
        (-824.55, 967.77, 117.0, 0.484, Some(-1.791), Some(-0.816), true, 13.145403),
        (452.35, -572.76, 115.0, 0.962, None, Some(0.007), false, -568.460032),
        (612.91, 904.03, 41.0, 0.603, Some(-0.672), None, false, 800.193317),
        (-522.73, 895.02, 198.0, 0.342, Some(-0.563), Some(-0.954), true, -140.646455),
        (-261.60, 770.30, 178.0, 0.670, Some(0.517), Some(-0.982), false, 539.953299),
        (-771.74, -299.75, 125.0, 0.686, None, Some(1.068), false, -429.861079),
        (-18.01, -563.10, 65.0, 0.189, Some(0.034), None, true, -52.997547),
        (-585.57, -627.93, 133.0, 0.705, Some(-1.146), Some(1.628), false, -660.144334),
        (601.42, 729.26, 153.0, 0.660, Some(-0.744), Some(-1.415), false, 718.353184),
        (-356.39, -224.69, 81.0, 0.821, None, Some(1.934), true, -251.275083),
        (-495.22, -641.48, 84.0, 0.987, Some(1.468), None, false, -641.385920),
        (811.50, 314.10, 6.0, 0.693, Some(-0.758), Some(1.223), false, 424.575435),
    ];
    for (a, b, dt, p, so, si, lin, exp) in rows {
        approx(eval_hermite(a, b, dt, p, so, si, lin), exp);
    }
}

#[test]
fn headless_handle_drag_and_ease_button_click() {
    let (ctx, theme) = setup_ui();
    let mut layer = json!({
        "name": "测试角色", "lock": false,
        "extra": { "animTracks": { "x": { "keys": [
            {"t": 0, "v": 100, "e": "平滑"},
            {"t": 40, "v": 500, "e": "保持"},
            {"t": 80, "v": 200, "e": "平滑"}
        ] } } }
    });
    let mut state = GraphEditorState::default();
    state.prop_token = "p:x".into();
    state.mode = GraphMode::Value;
    for i in 0..3 { run_ui_frame(&ctx, &theme, &mut layer, &mut state, 20.0, vec![], 5.0 + i as f64 * 0.05); }
    let geom = state.last_geometry.unwrap();

    // 第 40 帧右柄默认位置（hold 段斜率默认 0，手柄在关键帧水平位置偏右）。
    let idx = 1usize;
    let dt = default_arm_dt(&keys_of_target(&layer, &KeyTarget::prop("x")), idx, 1, 120.0, geom.plot.width() as f64).unwrap();
    let hx = geom.x_of(40.0 + dt);
    let hy = geom.y_value(500.0);
    let hp = Pos2::new(hx, hy);
    run_ui_frame(&ctx, &theme, &mut layer, &mut state, 20.0, vec![Event::PointerMoved(hp)], 5.3);
    run_ui_frame(&ctx, &theme, &mut layer, &mut state, 20.0, vec![
        Event::PointerButton { pos: hp, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
    ], 5.35);
    for i in 1..=4 {
        let p = Pos2::new(hp.x + i as f32 * 3.0, hp.y - i as f32 * 8.0);
        run_ui_frame(&ctx, &theme, &mut layer, &mut state, 20.0, vec![Event::PointerMoved(p)], 5.4 + i as f64 * 0.03);
    }
    run_ui_frame(&ctx, &theme, &mut layer, &mut state, 20.0, vec![
        Event::PointerButton { pos: Pos2::new(hp.x + 12.0, hp.y - 32.0), button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ], 5.6);
    let ks = keys_of_target(&layer, &KeyTarget::prop("x"));
    let k40 = &ks[1];
    assert!(k40.slope_out.is_some(), "拖动右柄后 slopeOut 必须写入轨道");
    assert!(k40.slope_out.unwrap() > 0.0, "手柄向上拖动斜率应为正，实际 {:?}", k40.slope_out);
    assert_eq!(k40.e, "平滑", "保持段拖动切线后应自动恢复为平滑");

    // 点击顶栏「急停」预设按钮（第 5 个缓动按钮）：通过扫描按钮文字位置精确点击。
    let mut hit_pos = None;
    let full = ctx.run(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 320.0))), time: Some(5.9), ..Default::default() }, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            draw_graph_editor(ui, &theme.tokens, Some(&mut layer), 120.0, 30.0, 40.0, None, &mut state);
        });
    });
    for cs in &full.shapes {
        if let egui::epaint::Shape::Text(ts) = &cs.shape {
            if ts.galley.text() == "急停" { hit_pos = Some(ts.pos + ts.galley.size() * 0.5); }
        }
    }
    let bp = hit_pos.expect("应绘制急停按钮文字");
    state.selected_t = Some(40.0);
    run_ui_frame(&ctx, &theme, &mut layer, &mut state, 40.0, vec![Event::PointerMoved(bp)], 6.0);
    let r = run_ui_frame(&ctx, &theme, &mut layer, &mut state, 40.0, vec![
        Event::PointerButton { pos: bp, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        Event::PointerButton { pos: bp, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ], 6.02);
    assert_eq!(r.ease_applied.as_deref(), Some("急停"));
    assert!(keys_of_target(&layer, &KeyTarget::prop("x"))[1].slope_in.is_none(), "切换预设后应清除自定义斜率");
}
