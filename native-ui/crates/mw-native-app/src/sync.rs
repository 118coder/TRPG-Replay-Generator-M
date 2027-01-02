//! 宿主与 Tauri WebView 的双向状态信箱轮询（文件信箱协议与 `sync_bridge.rs` 保持一致）。
//! 字段：`writer`（"web" | "native"）、`project`、`mode`、`line`（1-based 行号，与 Web `S.selection.line` 一致）、
//! `frame`（播放头帧号）、`playing`、`seq`（单调递增版本号）、`ts`（毫秒时间戳）。
//! 防回声：用签名对比区分「远端应用导致的变化」与「本端用户操作导致的变化」。

use mw_ui_core::state::{AppState, Mode};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FocusSnapshot {
    pub project: String,
    pub mode: String,
    /// 1-based 行号（与 Web `S.selection.line` 一致）
    pub line: usize,
    pub frame: u32,
    pub playing: bool,
    pub seq: u64,
    pub writer: String,
}

pub struct SyncPoller {
    pub path: String,
    last_poll: f64,
    pub last_seq: u64,
    /// 本端已应用或已发送的状态签名，用于识别本端新产生的改动
    last_sig: Option<(usize, u32, bool, String, String)>,
}

fn web_mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Normal => "normal",
        Mode::Pro => "pro",
        Mode::Avg => "avg",
        Mode::Composer => "stage",
        Mode::Battle => "battle",
    }
}

fn mode_from_str(s: &str) -> Option<Mode> {
    match s.trim().to_ascii_lowercase().as_str() {
        "normal" => Some(Mode::Normal),
        "pro" => Some(Mode::Pro),
        "avg" => Some(Mode::Avg),
        "stage" | "composer" => Some(Mode::Composer),
        "battle" => Some(Mode::Battle),
        _ => None,
    }
}

impl SyncPoller {
    pub fn new(path: String) -> Self {
        Self { path, last_poll: -1.0, last_seq: 0, last_sig: None }
    }

    pub fn poll(&mut self, st: &mut AppState, now: f64) {
        // 首次立即读一次（让后启动的一方先对齐信箱里已有的最新状态），此后每 0.2s 轮询
        if self.last_poll >= 0.0 && now - self.last_poll < 0.2 {
            self.maybe_publish(st);
            return;
        }
        self.last_poll = now;
        self.read_remote(st);
        self.maybe_publish(st);
    }

    fn read_remote(&mut self, st: &mut AppState) {
        let Ok(text) = std::fs::read_to_string(&self.path) else { return };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return };
        let writer = v.get("writer").and_then(|x| x.as_str()).unwrap_or("");
        if writer.is_empty() || writer == "native" {
            // 自己写的文件不重复应用
            let seq = v.get("seq").and_then(|x| x.as_u64()).unwrap_or(0);
            self.last_seq = self.last_seq.max(seq);
            self.last_sig = Some(sig_of(st));
            return;
        }
        let seq = v.get("seq").and_then(|x| x.as_u64()).unwrap_or(0);
        if seq < self.last_seq {
            return; // 旧消息不应用
        }
        if seq == self.last_seq && self.last_sig.is_some() {
            // 已经应用过的同一条消息：若本端自上次同步后产生了新操作，直接让位给 maybe_publish 发出新状态，
            // 绝不能在这里又把本端改回旧消息的值（否则用户点一下就被旧信箱覆盖回去）。
            return;
        }
        let project = v.get("project").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let mode = v.get("mode").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let line1 = v.get("line").and_then(|x| x.as_u64()).unwrap_or(1) as usize;
        let frame = v.get("frame").and_then(|x| x.as_u64()).unwrap_or(st.playhead_frame as u64) as u32;
        let playing = v.get("playing").and_then(|x| x.as_bool()).unwrap_or(st.playing);

        if !project.is_empty() && st.project_name.as_deref() != Some(project.as_str()) {
            st.open_project(&project);
        }
        if let Some(m) = mode_from_str(&mode) {
            if st.mode != m && st.has_project() {
                st.switch_mode(m);
            }
        }
        if line1 > 0 && st.has_project() && st.selection_line != line1 - 1 {
            st.select_line(line1 - 1);
        }
        if st.playhead_frame != frame {
            st.playhead_frame = frame.min(st.duration_frames());
        }
        st.playing = playing;

        self.last_seq = seq;
        self.last_sig = Some(sig_of(st));
    }

    fn maybe_publish(&mut self, st: &mut AppState) {
        let sig = sig_of(st);
        if self.last_sig.as_ref() == Some(&sig) {
            return;
        }
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        self.last_seq = now_ms.max(self.last_seq.saturating_add(1));
        let v = serde_json::json!({
            "writer": "native",
            "project": st.project_name.clone().unwrap_or_default(),
            "mode": web_mode_name(st.mode),
            "line": st.selection_line + 1,
            "frame": st.playhead_frame,
            "playing": st.playing,
            "seq": self.last_seq,
            "ts": (st.now * 1000.0).round() as u64,
        });
        if let Some(parent) = std::path::Path::new(&self.path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = format!("{}.native.tmp", self.path);
        if std::fs::write(&tmp, serde_json::to_vec(&v).unwrap_or_default()).is_ok() {
            if std::fs::rename(&tmp, &self.path).is_ok() {
                self.last_sig = Some(sig);
            }
        }
    }
}

fn sig_of(st: &AppState) -> (usize, u32, bool, String, String) {
    (
        st.selection_line,
        st.playhead_frame,
        st.playing,
        st.mode.key().to_string(),
        st.project_name.clone().unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_ui_core::config::NativeConfig;

    #[test]
    fn mailbox_sync_roundtrip_and_no_echo() {
        let dir = std::env::temp_dir().join(format!("mw-sync-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("ui-sync.json");
        let pstr = path.to_string_lossy().replace('\\', "/");

        let cfg = NativeConfig::default();
        let mut native = AppState::bootstrap(&cfg, true);
        native.open_project("示例·雪夜旧宅");
        native.select_line(5); // 0-based 5 = 第 6 行

        let mut poller = SyncPoller::new(pstr.clone());
        poller.poll(&mut native, 0.0); // 首次把本端初始状态写进信箱

        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(raw["writer"], "native");
        assert_eq!(raw["line"], 6, "写入信箱的 line 必须是 1-based（第 6 行）");

        // 模拟 Web 写入新状态（writer="web", seq 更大，line=1）
        let web_state = serde_json::json!({
            "writer": "web", "project": "示例·雪夜旧宅", "mode": "pro", "line": 1, "frame": 0, "playing": false, "seq": raw["seq"].as_u64().unwrap() + 5, "ts": 100
        });
        std::fs::write(&path, serde_json::to_vec(&web_state).unwrap()).unwrap();
        poller.poll(&mut native, 1.0);
        assert_eq!(native.selection_line, 0, "native 应应用 web 发来的第 1 行（0-based 0）");

        // 紧接着下一轮：不应因为本端状态与 last_sent 不同而产生回声写回（seq 不变）
        let seq_after_apply = serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(&path).unwrap()).unwrap()["seq"].as_u64().unwrap();
        poller.poll(&mut native, 2.0);
        let seq_later = serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(&path).unwrap()).unwrap()["seq"].as_u64().unwrap();
        assert_eq!(seq_after_apply, seq_later, "应用远端状态后不得产生回声写入");

        // 本端用户手动改行 → 应写回信箱给 Web
        native.select_line(2);
        poller.poll(&mut native, 2.5);
        let raw2: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(raw2["writer"], "native");
        assert_eq!(raw2["line"], 3);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
