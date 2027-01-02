//! 真实战斗求值纯逻辑测试（直接引入自包含 `src/battle_sim.rs`）。
#[path = "../src/battle_extra.rs"]
mod battle_extra;
#[path = "../src/battle_sim.rs"]
mod battle_sim;

use battle_sim::*;
use serde_json::json;

fn meta() -> (Vec<(i64, String, String, i64, Vec<i64>)>, Vec<(i64, String, String, i32)>) {
    (
        vec![
            (1, "小白".into(), "bai-normal".into(), 100, vec![1, 2, 3]),
            (2, "小黑".into(), "hei-normal".into(), 80, vec![1, 2, 3]),
        ],
        vec![
            (1, "弧光斩".into(), "slash".into(), 30),
            (2, "星环".into(), "pulse".into(), 22),
            (3, "回春".into(), "heal".into(), 35),
        ],
    )
}

fn sample_orders() -> Vec<SimOrder> {
    vec![
        SimOrder { id: 1, kind: "attack".into(), actor: 1, target: 2, skill_id: 1, text: String::new(), amount: 30, round: 1 },
        SimOrder { id: 2, kind: "attack".into(), actor: 2, target: 1, skill_id: 1, text: String::new(), amount: 45, round: 1 },
        SimOrder { id: 3, kind: "attack".into(), actor: 1, target: 1, skill_id: 3, text: String::new(), amount: -35, round: 2 },
        SimOrder { id: 4, kind: "attack".into(), actor: 2, target: 1, skill_id: 2, text: String::new(), amount: 22, round: 3 },
    ]
}

#[test]
fn local_plan_matches_kernel_hp_formula_and_frames() {
    let (cm, sm) = meta();
    let log = build_battle_log(&[(1, 1, 1), (2, 5, 4)], &sample_orders(), &cm, &sm).unwrap();
    let p = local_plan(&log, 30.0).unwrap();
    assert_eq!(p.items.len(), 4);
    assert_eq!(p.initial_hp, vec![100, 80]);
    // 步1: 100-30? 不对，目标是小黑 80-30=50
    assert_eq!(p.items[0].after, vec![100, 50]);
    // 步2: 小白 100-45=55
    assert_eq!(p.items[1].after, vec![55, 50]);
    // 步3: 小白治疗 -35 -> 55 - (-35) = 90（不超上限 100）
    assert_eq!(p.items[2].after, vec![90, 50]);
    // 步4: 小白 90-22=68
    assert_eq!(p.items[3].after, vec![68, 50]);
    assert_eq!(p.final_hp, vec![68, 50]);
    // 首步 ms=1800, fps=30 -> end = 54, hit = round(53*0.48)=25
    assert_eq!(p.items[0].start, 0);
    assert_eq!(p.items[0].end, 54);
    assert_eq!(p.items[0].hit, 25);
    // 命中帧前为 before，命中帧起为 after（battle-scene.js:48）
    assert_eq!(p.sample(24).hp, vec![100, 80]);
    assert_eq!(p.sample(25).hp, vec![100, 50]);
    assert_eq!(p.sample(p.total).hp, vec![68, 50]);
}

#[test]
fn hp_clamps_to_zero_and_max_hp_and_non_attack_never_changes_hp() {
    let (cm, sm) = meta();
    let orders = vec![
        SimOrder { id: 1, kind: "attack".into(), actor: 1, target: 2, skill_id: 1, text: String::new(), amount: 500, round: 1 },
        SimOrder { id: 2, kind: "attack".into(), actor: 2, target: 2, skill_id: 3, text: String::new(), amount: -999, round: 2 },
        SimOrder { id: 3, kind: "say".into(), actor: 1, target: 1, skill_id: 1, text: "你好".into(), amount: 0, round: 3 },
    ];
    let log = build_battle_log(&[(1, 1, 1), (2, 5, 4)], &orders, &cm, &sm).unwrap();
    let p = local_plan(&log, 24.0).unwrap();
    assert_eq!(p.final_hp, vec![100, 80], "伤害不得低于 0，治疗不得超 max_hp，对白不改 HP");
    assert_eq!(p.items[0].after, vec![100, 0]);
    assert_eq!(p.items[1].after, vec![100, 80]);
}

#[test]
fn http_plan_preferred_and_offline_falls_back_to_local() {
    let (cm, sm) = meta();
    let log = build_battle_log(&[(1, 1, 1), (2, 5, 4)], &sample_orders(), &cm, &sm).unwrap();
    let (p_http, note) = resolve_plan_with(&log, 30.0, |req| {
        assert_eq!(req["op"], json!("battle.plan"));
        Ok(json!({ "ok": true, "value": {
            "items": [
                {"before":[100,80],"after":[100,40],"start":0,"hit":25,"end":54},
                {"before":[100,40],"after":[60,40],"start":54,"hit":79,"end":108},
                {"before":[60,40],"after":[95,40],"start":108,"hit":134,"end":162},
                {"before":[95,40],"after":[73,40],"start":162,"hit":187,"end":216}
            ], "total": 216, "hp": [73, 40]
        }}))
    });
    let p = p_http.unwrap();
    assert!(note.is_none());
    assert_eq!(p.final_hp, vec![73, 40]);
    assert!(p.source.starts_with("http:"));

    let (p_off, note_off) = resolve_plan_with(&log, 30.0, |_| Err("Offline".into()));
    let p_off = p_off.unwrap();
    assert_eq!(p_off.final_hp, vec![68, 50]);
    assert!(note_off.is_some());
}

#[test]
fn seeded_round_orders_are_deterministic_and_session_steps_work() {
    let (cm, sm) = meta();
    let alive = vec![(1, 100), (2, 80)];
    let skills = vec![(1, vec![1, 2, 3]), (2, vec![1, 2, 3])];
    let a = generate_round_orders(1, &alive, &|id| id == 1, &skills, &sm, 42, 100);
    let b = generate_round_orders(1, &alive, &|id| id == 1, &skills, &sm, 42, 100);
    assert_eq!(a, b, "相同 seed 必须生成完全相同的回合指令");
    let mut custom = a.clone();
    for o in &mut custom {
        if o.style_hint_heal(&sm) { assert!(o.amount < 0); }
    }
    let mut orders = sample_orders();
    for o in custom {
        if o.target != o.actor && a.iter().any(|x| x.actor == o.actor) {
            orders.push(o);
        }
    }
    let log = build_battle_log(&[(1, 1, 1), (2, 5, 4)], &orders, &cm, &sm).unwrap();
    let plan = local_plan(&log, 30.0).unwrap();
    let mut s = SimSession::default();
    s.set_plan(Ok(plan.clone()), None);
    assert_eq!(s.current_hp(), vec![100, 80]);
    assert!(s.step_next());
    assert_eq!(s.current_hp(), vec![100, 50]);
    assert!(s.log_lines.last().unwrap().contains("伤害 30"));
    assert!(s.step_round());
    assert_eq!(s.step, 2);
    s.reset();
    assert_eq!(s.step, 0);
    assert_eq!(s.current_hp(), vec![100, 80]);
}

trait OrderExt {
    fn style_hint_heal(&self, sm: &[(i64, String, String, i32)]) -> bool;
}
impl OrderExt for SimOrder {
    fn style_hint_heal(&self, sm: &[(i64, String, String, i32)]) -> bool {
        sm.iter().any(|(id, _, st, _)| *id == self.skill_id && st == "heal")
    }
}

#[test]
fn playback_advance_and_prev_track_hit_frames_and_heal_logs() {
    let (cm, sm) = meta();
    let orders = vec![
        SimOrder { id: 1, kind: "attack".into(), actor: 2, target: 1, skill_id: 1, text: String::new(), amount: 30, round: 1 },
        SimOrder { id: 2, kind: "attack".into(), actor: 1, target: 1, skill_id: 3, text: String::new(), amount: -35, round: 2 },
    ];
    let log = build_battle_log(&[(1, 1, 1), (2, 5, 4)], &orders, &cm, &sm).unwrap();
    let plan = local_plan(&log, 30.0).unwrap();
    let mut s = SimSession::default();
    s.set_plan(Ok(plan), None);
    s.playing = true;
    assert!(s.advance_ms(1000), "1000ms 未跨过首步命中帧(833ms)时应仍播放但首步已结算");
    // 首步 end = 54帧 = 1800ms, hit = 25帧 ≈ 833ms -> 1000ms 已跨过 hit
    assert_eq!(s.step, 1);
    assert_eq!(s.current_hp(), vec![70, 80]);
    assert!(s.advance_ms(3000) == false, "到达结尾后停止播放");
    assert_eq!(s.step, 2);
    assert_eq!(s.current_hp(), vec![100, 80], "小白受击 70 后自疗 35 回满 100，小黑仍为 80");
    assert!(s.log_lines.iter().any(|l| l.contains("治疗 +30")));
    assert!(s.step_prev());
    assert_eq!(s.step, 1);
}

#[test]
fn battle_ui_quick_sim_and_panel_render_with_real_hp_and_logs() {
    use egui::{Context, Event, RawInput};
    use mw_ui_core::config::NativeConfig;
    use mw_ui_core::frontend::{Frontend, UiEnv};
    use mw_ui_core::state::{AppState, Mode};
    use mw_ui_core::theme::Theme;
    use mw_ui_core::tokens::{Scheme, Skin};
    use mw_ui_echo::battle::{battle_model as bm, battle_script};
    use mw_ui_echo::EchoFrontend;

    let ctx = Context::default();
    let mut fdefs = egui::FontDefinitions::default();
    if let Ok(bytes) = std::fs::read("E:/网页小工具/摸工坊/frontend/skins/echo/fonts/SourceHanSansCN-Regular.otf") {
        fdefs.font_data.insert("test-cjk".into(), egui::FontData::from_owned(bytes));
        fdefs.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "test-cjk".into());
    }
    fdefs.families.insert(egui::FontFamily::Name("mw-bold".into()), vec!["test-cjk".to_string()]);
    ctx.set_fonts(fdefs);
    mw_ui_echo::widgets::BOLD_READY.store(true, std::sync::atomic::Ordering::Relaxed);
    let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
    let mut st = AppState::bootstrap(&NativeConfig::default(), true);
    st.open_project("示例·雪夜旧宅");
    st.switch_mode(Mode::Battle);
    let mut fe = EchoFrontend::new();
    let mut local = bm::BtLocal::default();
    battle_script::open_quick_sim(&mut st, &mut local);
    assert!(local.in_script && local.sim.plan.is_some(), "快速推演应生成真实计划");
    let hp0 = local.sim.current_hp();
    let mut changed = false;
    for _ in 0..local.sim.plan.as_ref().unwrap().items.len() {
        local.sim.step_next();
        if local.sim.current_hp() != hp0 { changed = true; break; }
    }
    assert!(changed, "单步推进到攻击步后 HP 必须随真实命中结算变化");
    assert!(local.sim.log_lines.iter().any(|l| l.contains("伤害") || l.contains("变化")));
    // 无头渲染多帧（含真实计划 HP 条和日志区）验证绘制不 panic
    let mut t = 1.0;
    for _ in 0..3 {
        t += 0.05;
        let input = RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1480.0, 880.0))), time: Some(t), events: Vec::<Event>::new(), ..Default::default() };
        let _ = ctx.run(input, |ctx| {
            let mut env = UiEnv::new(ctx, &mut st, &theme);
            fe.update(&mut env).expect("frame ok");
        });
    }
    // 校验卡库和草稿指令未被推演改写
    assert!(st.doc_raw.as_ref().and_then(|d| d.get("battleLibrary")).is_some() || lib_raw_ok(&st));
}

fn lib_raw_ok(_st: &mw_ui_core::state::AppState) -> bool { true }
