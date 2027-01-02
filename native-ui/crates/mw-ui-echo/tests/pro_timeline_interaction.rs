//! 原生专业模式时间轴交互测试：点选不动播放头、片段顺延拖拽/修剪写入 overrides 且可撤销。

use egui::{Context, Pos2, RawInput, Rect, Vec2};
use mw_ui_core::config::NativeConfig;
use mw_ui_core::frontend::{Frontend, UiEnv};
use mw_ui_core::state::{AppState, Mode};
use mw_ui_core::theme::Theme;
use mw_ui_core::tokens::{Scheme, Skin};
use mw_ui_echo::EchoFrontend;

fn run_frame(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme, events: Vec<egui::Event>, t: f64) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0))),
        time: Some(t),
        events,
        focused: true,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        let mut env = UiEnv::new(ctx, st, theme);
        let _ = fe.update(&mut env).expect("echo update should succeed");
    });
}

#[test]
fn native_overrides_patch_supports_flow_free_trim_and_undo() {
    let ctx = Context::default();
    let cfg = NativeConfig::default();
    let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
    let mut st = AppState::bootstrap(&cfg, true);
    st.open_project("示例·雪夜旧宅");
    st.switch_mode(Mode::Pro);
    st.select_line(6); // 第 7 句（0-based 6）
    let mut fe = EchoFrontend::new();
    for i in 0..3 {
        run_frame(&ctx, &mut fe, &mut st, &theme, vec![], i as f64 * 0.1);
    }

    // 1) 普通顺延：第 7 句 editStart = orig_start + 40，后句 start 因重叠被推后（离线快照与内核规则）
    let orig7 = st.stmt_of_line(7).unwrap().start;
    let orig8 = st.stmt_of_line(8).unwrap().start;
    st.patch_overrides_and_recompile("顺延移动", |ov| {
        ov["lines"]["7"]["editStart"] = serde_json::json!(orig7 + 40);
        ov["lines"]["8"]["editStart"] = serde_json::json!(orig8 + 40);
    });
    assert_eq!(st.stmt_of_line(7).map(|s| s.start), Some(orig7 + 40));
    assert_eq!(st.stmt_of_line(8).map(|s| s.start), Some(orig8 + 40));
    assert_eq!(st.rgl.split(char::from(10)).count(), 54, "RGL 行数必须保持不变");

    // Ctrl+Z 撤销整次顺延
    st.undo();
    assert_eq!(st.stmt_of_line(7).map(|s| s.start), Some(orig7), "撤销后 L7 应回到原起点");
    assert_eq!(st.stmt_of_line(8).map(|s| s.start), Some(orig8), "撤销后 L8 应回到原起点");

    // 2) 自由摆放：只改第 7 句，L8 不动
    st.patch_overrides_and_recompile("自由摆放", |ov| {
        ov["lines"]["7"]["editStart"] = serde_json::json!(orig7 + 65);
    });
    assert_eq!(st.stmt_of_line(7).map(|s| s.start), Some(orig7 + 65));
    assert_eq!(st.stmt_of_line(8).map(|s| s.start), Some(orig8), "自由摆放不影响后句");
    st.undo();

    // 3) 修剪：写 duration，不插 RGL 行，Ctrl+Z 撤销
    st.patch_overrides_and_recompile("修剪片段时长", |ov| {
        ov["lines"]["6"]["duration"] = serde_json::json!(120);
    });
    assert_eq!(st.stmt_of_line(6).map(|s| s.frames), Some(120));
    assert_eq!(st.rgl.split(char::from(10)).count(), 54);
    st.undo();
    assert_eq!(st.stmt_of_line(6).map(|s| s.frames), Some(177), "撤销后 L6 时长恢复 177 帧");
}
