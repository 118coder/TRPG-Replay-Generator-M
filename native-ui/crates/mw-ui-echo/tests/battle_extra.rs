//! 战斗地图卡库、手操走位校验、分档运镜与技能预设表测试。
use mw_ui_echo::battle::battle_extra as bx;

#[test]
fn twelve_fx_presets_match_kernel_battle_fx_table() {
    assert_eq!(bx::FX_PRESETS.len(), 12, "与内核 battle_fx.rs 的 12 个预设一一对应");
    let lotus = bx::fx_preset("lotus").unwrap();
    assert_eq!(lotus.name, "青莲愈");
    assert_eq!(lotus.style, "heal");
    assert_eq!(lotus.amount, -24);
    let moon = bx::fx_preset("moon").unwrap();
    assert_eq!((moon.name, moon.style, moon.amount), ("月弧斩", "slash", 24));
    assert!(bx::fx_preset("not-exist").is_none());
}

#[test]
fn map_presets_have_four_web_scenery_themes_and_valid_sizes() {
    assert_eq!(bx::MAP_PRESETS.len(), 4);
    let ids: Vec<&str> = bx::MAP_PRESETS.iter().map(|m| m.id).collect();
    assert_eq!(ids, vec!["bamboo", "snow", "aether", "maple"]);
    for m in &bx::MAP_PRESETS {
        assert!(m.cols >= 2 && m.cols <= 20 && m.rows >= 2 && m.rows <= 20);
        assert!(m.name.starts_with(|c: char| c.is_alphanumeric()));
    }
}

#[test]
fn manual_walk_rejects_diagonal_offboard_and_occupied_cells() {
    // 棋盘 8x6：起点 (2,2)，占用 (3,2)
    let occ = vec![(3, 2)];
    assert!(bx::check_walk_step(8, 6, &occ, (2, 2), (3, 2)).is_err(), "不能穿过占位格");
    assert!(bx::check_walk_step(8, 6, &occ, (2, 2), (3, 3)).is_err(), "不能斜走");
    assert!(bx::check_walk_step(8, 6, &occ, (0, 0), (-1, 0)).is_err(), "不能越界");

    // extend_walk_path：同行直线自动补格 (2,2)->(2,5) 经过 (2,3),(2,4),(2,5)
    let p = bx::extend_walk_path(8, 6, (2, 2), &occ, (2, 5), &[]).unwrap();
    assert_eq!(p, vec![(2, 3), (2, 4), (2, 5)]);
    // 斜线目标被拒绝
    assert!(bx::extend_walk_path(8, 6, (2, 2), &occ, (4, 5), &[]).is_err());
    // 点在已有路径节点上折返回撤
    let p2 = bx::extend_walk_path(8, 6, (2, 2), &occ, (2, 3), &p).unwrap();
    assert_eq!(p2, vec![(2, 3)]);
}

#[test]
fn shots_and_walk_tiers_match_kernel_walcs_table() {
    assert_eq!(bx::SHOTS.len(), 6);
    assert_eq!(bx::shot_label("first"), "第一人称");
    assert_eq!(bx::shot_label("third"), "第三人称");
    assert_eq!(bx::walk_tier(true, 3), 3);
    assert_eq!(bx::walk_tier(true, 20), 12, "WALKS 最多 12 档，超出截断到 12");
    assert_eq!(bx::walk_tier(false, 5), 0);
    assert_eq!(bx::WALKS[0], [0.00, 0.000, 0.00, 0.35, 0.00]);
}
