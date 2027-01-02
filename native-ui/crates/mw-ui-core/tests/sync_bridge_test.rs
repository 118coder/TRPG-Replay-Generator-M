//! `sync_bridge.rs` 独立集成测试（通过 #[path] 引入，不依赖 mw-ui-core 的 lib.rs 声明）。
#![allow(dead_code)]

#[path = "../src/sync_bridge.rs"]
mod sync_bridge;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use sync_bridge::{
    normalize_mode, read_envelope_file, should_accept_remote, FileMailbox, SeqClock, SyncCoordinator,
    SyncEnvelope, UiFocusState,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mw-sync-bridge-{}-{tag}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_state(seq: u64) -> UiFocusState {
    UiFocusState {
        project: "示例·雪夜旧宅".to_string(),
        mode: "pro".to_string(),
        line: 12,
        frame: 348,
        playing: true,
        seq,
    }
}

#[test]
fn serialization_roundtrip_and_defaults() {
    let st = sample_state(42);
    let s = st.to_json_string().unwrap();
    let back = UiFocusState::from_json_str(&s).unwrap();
    assert_eq!(back, st);

    // 缺字段走默认
    let partial = UiFocusState::from_json_str(r#"{"line": 7}"#).unwrap();
    assert_eq!(partial.line, 7);
    assert_eq!(partial.frame, 0);
    assert_eq!(partial.mode, "normal");
    assert!(!partial.playing);

    // 信封平铺格式：Tauri 与 JS 直接读字段名一致
    let env = SyncEnvelope::new("web", st.clone());
    let env_text = serde_json::to_string(&env).unwrap();
    let env_val: serde_json::Value = serde_json::from_str(&env_text).unwrap();
    assert_eq!(env_val["writer"], "web");
    assert_eq!(env_val["line"], 12);
    assert_eq!(env_val["frame"], 348);
    let parsed_env = SyncEnvelope::from_json_str(&env_text).unwrap();
    assert_eq!(parsed_env.focus(), st);
    assert_eq!(parsed_env.writer, "web");
}

#[test]
fn mode_mapping_stage_and_composer() {
    assert_eq!(normalize_mode("stage", true), "composer");
    assert_eq!(normalize_mode("composer", false), "stage");
    assert_eq!(normalize_mode("pro", true), "pro");
    assert_eq!(normalize_mode("PRO", false), "pro");
    assert_eq!(normalize_mode("unknown", true), "normal");
}

#[test]
fn mailbox_bidirectional_read_write() {
    let dir = temp_dir("bidir");
    let file = dir.join("ui-sync-state.json");
    let web_box = FileMailbox::new(&file);
    let native_box = FileMailbox::new(&file);

    // 初始不存在 → Ok(None)
    assert_eq!(native_box.read().unwrap(), None);

    // web 写 → native 读到
    let mut web_env = SyncEnvelope::new("web", sample_state(1));
    web_env.line = 5;
    web_box.write(&web_env).unwrap();
    let got_by_native = native_box.read().unwrap().unwrap();
    assert_eq!(got_by_native.writer, "web");
    assert_eq!(got_by_native.line, 5);
    assert!(should_accept_remote(&got_by_native, "native", 0));
    assert!(!should_accept_remote(&got_by_native, "web", 0));

    // native 写 → web 读到
    let mut native_env = SyncEnvelope::new("native", sample_state(2));
    native_env.line = 9;
    native_env.playing = false;
    native_box.write(&native_env).unwrap();
    let got_by_web = web_box.read().unwrap().unwrap();
    assert_eq!(got_by_web.writer, "native");
    assert_eq!(got_by_web.line, 9);
    assert!(!got_by_web.playing);

    // 临时文件不留残渣（原子 rename 已替换掉）
    let leftovers: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| {
        let p = e.unwrap().path();
        if p.extension().and_then(|s| s.to_str()) == Some("tmp") { Some(p) } else { None }
    }).collect();
    assert!(leftovers.is_empty(), "原子写完成后不应残留 .tmp: {leftovers:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn older_seq_does_not_override_newer_state() {
    assert!(should_accept_remote(&SyncEnvelope::new("web", sample_state(10)), "native", 9));
    assert!(!should_accept_remote(&SyncEnvelope::new("web", sample_state(10)), "native", 10), "同 seq 不重复应用");
    assert!(!should_accept_remote(&SyncEnvelope::new("web", sample_state(9)), "native", 10), "更旧 seq 不覆盖");
    assert!(!should_accept_remote(&SyncEnvelope::new("native", sample_state(11)), "native", 10), "自己的写入不回声");

    let mut clock = SeqClock::new();
    clock.observe(500);
    let n1 = clock.next();
    assert!(n1 > 500, "seq 必须严格大于已观察的最大值");
    clock.observe(100); // 更小的观察不回退时钟
    let n2 = clock.next();
    assert!(n2 > n1, "seq 必须单调递增");
    // 真实重启恢复由 SyncCoordinator::publish 读信箱后 clock.observe 保证（下方 coordinator 测试覆盖）
    let _ = n1;
}

#[test]
fn corrupt_json_is_tolerated_without_panic() {
    let dir = temp_dir("corrupt");
    let file = dir.join("ui-sync-state.json");
    let mb = FileMailbox::new(&file);
    std::fs::write(&file, "{ not valid json !!!").unwrap();
    assert_eq!(mb.read().unwrap(), None, "坏 JSON 应容错为 None 而非 Err 或 panic");

    std::fs::write(&file, "[1, 2, 3]").unwrap();
    assert_eq!(mb.read().unwrap(), None, "非对象 JSON 同样容错为 None");

    assert!(UiFocusState::from_json_str("{bad").is_err());
    assert!(SyncEnvelope::from_json_str("null").is_err());
    assert_eq!(read_envelope_file(&file).unwrap(), None);

    // 坏文件存在时，正常写入仍能覆盖恢复
    mb.write(&SyncEnvelope::new("web", sample_state(77))).unwrap();
    assert_eq!(mb.read().unwrap().unwrap().seq, 77);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn coordinator_two_way_sync_and_no_ping_pong() {
    let dir = temp_dir("coord");
    let file = dir.join("ui-sync-state.json");
    let mut web = SyncCoordinator::new("web", file.clone());
    let mut native = SyncCoordinator::new("native", file.clone());

    // web 发布 → native 收到一次；紧接着再 poll 不会重复收到同一条
    let mut s = sample_state(0);
    s.line = 20;
    assert!(web.publish(s.clone(), true).unwrap());
    let got1 = native.poll().expect("native 应收到 web 首次发布");
    assert_eq!(got1.line, 20);
    assert!(native.poll().is_none(), "同一条消息不能重复投递造成回声");

    // native 基于收到状态改一行再发回 → web 只收到一次
    let mut reply = got1.clone();
    reply.line = 21;
    native.publish(reply, true).unwrap();
    let got_web = web.poll().expect("web 应收到 native 的回复");
    assert_eq!(got_web.line, 21);
    assert!(web.poll().is_none(), "web 采纳后不得把回复再发回去形成 ping-pong");
    assert!(native.poll().is_none(), "native 自己的写入不应被自己 poll 出来");

    // 模拟 native 进程重启（全新内存状态）：先写一次，seq 必须仍大于 web 此前收到的最大 seq，web 才能继续收到
    let prev_web_seen = got_web.seq;
    let mut native_restarted = SyncCoordinator::new("native", file.clone());
    let mut s2 = sample_state(0);
    s2.line = 99;
    native_restarted.publish(s2, true).unwrap();
    let got_after_restart = web.poll().expect("重启后的 native 写入的 seq 必须大于历史最大值，web 不能丢更新");
    assert_eq!(got_after_restart.line, 99);
    assert!(got_after_restart.seq > prev_web_seen);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn backend_sync_live_only_when_online() {
    let b = sync_bridge::BackendSync::new("http://127.0.0.1:8787");
    match b.health() {
        Ok(true) => {
            // 仅使用只读接口验证连通性，绝不写入或抢占前台工程所有权
            let st = b.server_state().expect("在线服务 moworkshop_state 应可用");
            assert!(st.get("totalLines").is_some(), "state 应包含 totalLines");
            println!("在线后端只读检查通过：name={}, scope={:?}",
                st.get("name").and_then(|x| x.as_str()).unwrap_or("?"),
                st.get("scope").and_then(|x| x.as_str()).unwrap_or("?"));
        }
        _ => {
            println!("8787 服务不在线，跳过在线后端用例（离线容错正常）");
        }
    }

    // 未在线端口必须快速返回 Err 而不是 panic 或卡死
    let dead = sync_bridge::BackendSync::new("http://127.0.0.1:1");
    assert!(dead.health().is_err());
}
