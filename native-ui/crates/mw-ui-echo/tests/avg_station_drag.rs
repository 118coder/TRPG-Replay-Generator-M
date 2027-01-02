//! AVG 卡片拖拽排序与站位网格写回行为断言测试。
use mw_ui_echo::avg_station_drag;

use mw_ui_core::config::NativeConfig;
use mw_ui_core::state::AppState;

#[test]
fn station_mark_toggle_same_cell_clears_and_matches_web_format() {
    let rgl = "[小白]:第一句\n[小白]:第二句";
    // 点击 近·中右（near + cright）→ 新增标记行
    let r1 = avg_station_drag::toggle_station_in_rgl(rgl, 1, "near", "cright");
    assert!(r1.ends_with("\n# mw-pos:1 dist=near pos=cright"), "标记格式必须与 Web 完全一致: {r1}");
    let m = avg_station_drag::read_station_mark(&r1, 1);
    assert_eq!((m.dist.as_str(), m.pos.as_str()), ("near", "cright"));

    // 再点同一格（near + cright）→ 两者同时取消，空标记行被移除
    let r2 = avg_station_drag::toggle_station_in_rgl(&r1, 1, "near", "cright");
    assert_eq!(r2, rgl, "再点同一格应取消并删除标记行");
    assert_eq!(avg_station_drag::read_station_mark(&r2, 1).mark_line, 0);

    // 切换不同格（远·左）→ 覆盖同一行标记不新增行
    let r3 = avg_station_drag::toggle_station_in_rgl(&r1, 1, "far", "left");
    assert_eq!(r3.lines().count(), 3, "切换不同站位格不应新增额外行");
    assert!(r3.ends_with("# mw-pos:1 dist=far pos=left"));

    // 恢复基准 clear_station 删除标记
    let r4 = avg_station_drag::clear_station_in_rgl(&r3, 1);
    assert_eq!(r4, rgl);
}

#[test]
fn insert_move_remaps_overrides_and_undo_restores() {
    let cfg = NativeConfig::default();
    let mut st = AppState::bootstrap(&cfg, true);
    st.open_project("示例·雪夜旧宅");
    // 给一个非第 1 行设置 overrides.duration（验证行号键随搬移走）
    let target = 7usize; // 第 7 行（1-based）
    st.patch_overrides_and_recompile("测试设时长", |ov| {
        ov["lines"]["7"]["duration"] = serde_json::json!(77);
    });
    let before_rgl = st.rgl.clone();
    let before_ov7 = st.doc_raw.as_ref().unwrap()["overrides"]["lines"]["7"]["duration"].clone();

    // 把第 7 行拖到第 2 行前（插入下标 1）：新行号应为 2
    let nl = avg_station_drag::move_card_to(&mut st, 7, 1).expect("移动应生效");
    assert_eq!(nl, 2, "第 7 行移到第 2 行前后新行号应为 2");
    let moved_line_text = st.line_text(2).to_string();
    assert_eq!(moved_line_text, before_rgl.split('\n').nth(6).unwrap(), "搬移后的行文本应等于原第 7 行");
    assert_eq!(
        st.doc_raw.as_ref().unwrap()["overrides"]["lines"]["2"]["duration"],
        serde_json::json!(77),
        "原第 7 行的 overrides.duration 必须随搬移映射到新的第 2 行"
    );
    assert!(st.doc_raw.as_ref().unwrap()["overrides"]["lines"].get("7").is_none() || st.doc_raw.as_ref().unwrap()["overrides"]["lines"]["7"]["duration"].is_null());

    // 撤销必须同时恢复 RGL 顺序与 overrides 行号键
    st.undo();
    assert_eq!(st.rgl, before_rgl, "撤销后剧本原文顺序必须完全还原");
    assert_eq!(
        st.doc_raw.as_ref().unwrap()["overrides"]["lines"]["7"]["duration"],
        before_ov7,
        "撤销后 overrides.duration 也必须回到原第 7 行"
    );
}

#[test]
fn pure_mapping_forward_and_backward_consistent() {
    // 10 行：把第 8 行插到最前（index 0）
    let m = avg_station_drag::moved_line_mapping(10, 8, 0);
    assert_eq!(m[7], 1); // 旧第 8 行 → 新第 1 行
    assert_eq!(m[0], 2); // 旧第 1 行 → 新第 2 行
    assert_eq!(m[6], 8); // 旧第 7 行 → 新第 8 行

    // 把第 2 行插到第 5 行之后（原索引语义目标行=6，插入下标 5）
    let m2 = avg_station_drag::moved_line_mapping(10, 2, 5);
    assert_eq!(m2[1], 6); // 旧第 2 行 → 新第 6 行
    assert_eq!(m2[2], 2); // 旧第 3 行 → 新第 2 行
    assert_eq!(m2[5], 5); // 旧第 6 行 → 新第 5 行
}
