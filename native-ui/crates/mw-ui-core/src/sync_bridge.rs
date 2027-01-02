//! 两套 UI 实时互通桥（纯自包含，只依赖 serde / serde_json / ureq / std）。
//!
//! 设计要点：
//! - 不依赖 egui、tauri 或 crate 内部私有项：既能被 `lib.rs` 通过 `#[path]` 引入，
//!   也能在 `mw-ui-core/tests/` 里通过 `#[path = "../src/sync_bridge.rs"] mod sync_bridge;` 独立编译。
//! - 跨端选中行 / 播放头 / 播放状态 / 模式：通过本机文件信箱（原子写 + seq 防回声）同步。
//! - 工程文档内容 / 编译结果：通过 `moworkshop-server` 的 HTTP 接口（`/api/project/load`、`/api/compile`、
//!   只读 MCP `/api/mcp`）同步；绝不伪造编辑器窗口身份去抢前台所有权。

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// 当前 Unix 毫秒时间戳（失败回退 0）。
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Web 模式名 `"stage"` ↔ 原生 Mode::id() `"composer"` 双向归一。
/// `for_native = true` 输出原生内部 id（stage→composer）；false 输出 Web 模式名（composer→stage）。
pub fn normalize_mode(mode: &str, for_native: bool) -> String {
    let m = mode.trim().to_ascii_lowercase();
    match (m.as_str(), for_native) {
        ("stage", true) => "composer".to_string(),
        ("composer", false) => "stage".to_string(),
        ("normal" | "pro" | "avg" | "battle" | "stage" | "composer", _) => m,
        _ => if for_native { "normal".into() } else { "normal".into() },
    }
}

/// 两套 UI 共享的焦点状态（行号从 1 起，0 表示未选中；帧号从 0 起）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiFocusState {
    pub project: String,
    pub mode: String,
    pub line: usize,
    pub frame: u32,
    pub playing: bool,
    pub seq: u64,
}

impl Default for UiFocusState {
    fn default() -> Self {
        Self {
            project: String::new(),
            mode: "normal".to_string(),
            line: 0,
            frame: 0,
            playing: false,
            seq: 0,
        }
    }
}

impl UiFocusState {
    pub fn to_json_string(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|e| e.to_string())
    }

    /// 宽松解析：非对象或损坏 JSON 返回 Err；缺字段按默认值补齐。
    pub fn from_json_str(text: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("JSON 解析失败: {e}"))?;
        Self::from_value(&v).ok_or_else(|| "JSON 不是对象".to_string())
    }

    pub fn from_value(v: &Value) -> Option<Self> {
        let obj = v.as_object()?;
        let str_field = |k: &str| obj.get(k).and_then(|x| x.as_str()).unwrap_or("");
        Some(Self {
            project: str_field("project").to_string(),
            mode: {
                let m = str_field("mode");
                if m.is_empty() { "normal".into() } else { normalize_mode(m, false) }
            },
            line: obj.get("line").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
            frame: obj.get("frame").and_then(|x| x.as_u64()).unwrap_or(0).min(u32::MAX as u64) as u32,
            playing: obj.get("playing").and_then(|x| x.as_bool()).unwrap_or(false),
            seq: obj.get("seq").and_then(|x| x.as_u64()).unwrap_or(0),
        })
    }
}

/// 信箱里的完整记录：平铺 UiFocusState 的 6 个字段，外加 writer / updated_ms / revision。
/// 平铺的好处：Tauri 命令 `ui_sync_read` 返回的 JSON 可以直接在 JS 里读 `s.line`、`s.writer`。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncEnvelope {
    pub project: String,
    pub mode: String,
    pub line: usize,
    pub frame: u32,
    pub playing: bool,
    pub seq: u64,
    pub writer: String,
    pub updated_ms: u64,
    #[serde(default)]
    pub revision: String,
}

impl SyncEnvelope {
    pub fn new(writer: &str, state: UiFocusState) -> Self {
        Self {
            project: state.project,
            mode: state.mode,
            line: state.line,
            frame: state.frame,
            playing: state.playing,
            seq: state.seq,
            writer: writer.to_string(),
            updated_ms: now_ms(),
            revision: String::new(),
        }
    }

    pub fn focus(&self) -> UiFocusState {
        UiFocusState {
            project: self.project.clone(),
            mode: self.mode.clone(),
            line: self.line,
            frame: self.frame,
            playing: self.playing,
            seq: self.seq,
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "project": self.project,
            "mode": self.mode,
            "line": self.line,
            "frame": self.frame,
            "playing": self.playing,
            "seq": self.seq,
            "writer": self.writer,
            "updated_ms": self.updated_ms,
            "revision": self.revision,
        })
    }

    pub fn from_json_str(text: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("JSON 解析失败: {e}"))?;
        let obj = v.as_object().ok_or("信封不是 JSON 对象")?;
        let focus = UiFocusState::from_value(&v).ok_or("信封缺少有效字段")?;
        let writer = obj.get("writer").and_then(|x| x.as_str()).unwrap_or("unknown").to_string();
        let updated_ms = obj.get("updated_ms").and_then(|x| x.as_u64()).unwrap_or(0);
        let revision = obj.get("revision").and_then(|x| x.as_str()).unwrap_or("").to_string();
        Ok(Self {
            project: focus.project,
            mode: focus.mode,
            line: focus.line,
            frame: focus.frame,
            playing: focus.playing,
            seq: focus.seq,
            writer,
            updated_ms,
            revision,
        })
    }
}

/// 单调递增序号发生器：即使对端已经写到很大的 seq，本地下一次写入也保证更大，杜绝回声覆盖。
#[derive(Debug, Default)]
pub struct SeqClock {
    last: u64,
}

impl SeqClock {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn observe(&mut self, seq: u64) {
        if seq > self.last {
            self.last = seq;
        }
    }
    pub fn next(&mut self) -> u64 {
        let floor = now_ms().max(self.last.saturating_add(1));
        self.last = floor;
        self.last
    }
}

/// 本机文件信箱：写 `.tmp` 后原子 rename；读时坏 JSON / 不存在返回 `Ok(None)`（不 panic、不清空对方数据）。
pub struct FileMailbox {
    pub path: PathBuf,
}

impl FileMailbox {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn default_path() -> PathBuf {
        if let Ok(p) = std::env::var("MW_SYNC_FILE") {
            if !p.trim().is_empty() {
                return PathBuf::from(p);
            }
        }
        config_home_dir().join("ui-sync-state.json")
    }

    pub fn read(&self) -> Result<Option<SyncEnvelope>, String> {
        read_envelope_file(&self.path)
    }

    pub fn write(&self, env: &SyncEnvelope) -> Result<(), String> {
        write_envelope_file(&self.path, env)
    }
}

pub fn config_home_dir() -> PathBuf {
    if let Ok(h) = std::env::var("MW_NATIVE_HOME") {
        if !h.trim().is_empty() {
            return PathBuf::from(h);
        }
    }
    if let Ok(a) = std::env::var("APPDATA") {
        if !a.trim().is_empty() {
            return PathBuf::from(a).join("moworkshop-native");
        }
    }
    PathBuf::from(".moworkshop-native")
}

pub fn read_envelope_file(path: &Path) -> Result<Option<SyncEnvelope>, String> {
    match fs::read_to_string(path) {
        Ok(txt) => match SyncEnvelope::from_json_str(&txt) {
            Ok(env) => Ok(Some(env)),
            Err(_) => Ok(None), // 坏 JSON 容错：视为暂无有效远端状态，不报错打断 UI
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("读取信箱失败 {}: {e}", path.display())),
    }
}

pub fn write_envelope_file(path: &Path, env: &SyncEnvelope) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("创建信箱目录失败 {}: {e}", parent.display()))?;
        }
    }
    let text = serde_json::to_string(env).map_err(|e| e.to_string())?;
    // 每个写者独立 tmp 名，避免两个进程同时写同一 .tmp 互相踩踏
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    fs::write(&tmp, text.as_bytes()).map_err(|e| format!("写信箱临时文件失败: {e}"))?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(first_err) => {
            // Windows 目标被并发打开时偶发 rename 失败，重试 2 次；仍失败清理 tmp 并上报
            for delay_ms in [15u64, 40u64] {
                std::thread::sleep(Duration::from_millis(delay_ms));
                if fs::rename(&tmp, path).is_ok() {
                    return Ok(());
                }
            }
            let _ = fs::remove_file(&tmp);
            Err(format!("原子替换信箱失败 {}: {first_err}", path.display()))
        }
    }
}

/// 双向合并规则：只接受「来自他人」且 seq 严格大于本地已见最大 seq 的信封；同 seq 同 writer 忽略。
pub fn should_accept_remote(env: &SyncEnvelope, self_writer: &str, max_seen_seq: u64) -> bool {
    env.writer != self_writer && env.seq > max_seen_seq
}

// ============================ HTTP 后端同步 ============================

/// 后端适配客户端：只调 `moworkshop-server` 现有公开只读/编译接口。
/// - `load_project_doc(name)`：GET `/api/project/load?name=...` 取完整 `doc`（未知字段原样保留）
/// - `compile_doc(doc)`：POST `/api/compile` 编译指定文档
/// - `server_state()`：只读 MCP `moworkshop_state`（查看服务端会话工程名/行数/帧数/scope）
/// - `server_project_revision()`：只读 MCP `moworkshop_get_project` 的 `revision`，用于判断工程是否变了需要重载
pub struct BackendSync {
    pub base_url: String,
    agent: ureq::Agent,
}

impl BackendSync {
    pub fn new(base_url: &str) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_millis(1500))
            .timeout(Duration::from_secs(10))
            .build();
        Self { base_url: base_url.trim_end_matches('/').to_string(), agent }
    }

    fn get_json(&self, path: &str) -> Result<Value, String> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self.agent.get(&url).call().map_err(|e| format!("GET {url} 失败: {e}"))?;
        resp.into_json::<Value>().map_err(|e| format!("GET {url} 解析 JSON 失败: {e}"))
    }

    fn post_json(&self, path: &str, body: &Value) -> Result<Value, String> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self.agent.post(&url).send_json(body.clone()).map_err(|e| format!("POST {url} 失败: {e}"))?;
        resp.into_json::<Value>().map_err(|e| format!("POST {url} 解析 JSON 失败: {e}"))
    }

    pub fn health(&self) -> Result<bool, String> {
        let v = self.get_json("/api/health")?;
        Ok(v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false))
    }

    pub fn load_project_doc(&self, name: &str) -> Result<Value, String> {
        let mut q = String::new();
        for b in name.as_bytes() {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.') {
                q.push(*b as char);
            } else {
                q.push_str(&format!("%{:02X}", b));
            }
        }
        let v = self.get_json(&format!("/api/project/load?name={q}&readOnly=1"))?;
        let doc = v.get("doc").cloned().filter(|d| !d.is_null());
        doc.ok_or_else(|| format!("load_project({name}) 返回缺少 doc"))
    }

    pub fn compile_doc(&self, doc: &Value) -> Result<Value, String> {
        // 不带 editor 身份参数，避免抢占前端编辑器的同步会话（Snapshot::compile 对 temporary 不写入 last）
        self.post_json("/api/compile", &json!({ "doc": doc, "editor": { "temporary": true } }))
    }

    fn mcp_call(&self, tool: &str, args: Value) -> Result<Value, String> {
        let resp = self.post_json(
            "/api/mcp",
            &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}}),
        )?;
        let result = resp.get("result").cloned().unwrap_or(Value::Null);
        if result.get("isError").and_then(|x| x.as_bool()) == Some(true) {
            return Err(format!("MCP {tool} 返回 isError"));
        }
        result.get("structuredContent").cloned().ok_or_else(|| format!("MCP {tool} 缺少 structuredContent"))
    }

    /// 只读服务端当前会话状态（name / totalLines / totalFrames / scope / fps 等）。
    pub fn server_state(&self) -> Result<Value, String> {
        self.mcp_call("moworkshop_state", json!({}))
    }

    pub fn server_project_doc_and_revision(&self) -> Result<(Value, String), String> {
        let v = self.mcp_call("moworkshop_get_project", json!({}))?;
        let doc = v.get("doc").cloned().filter(|d| !d.is_null()).ok_or("MCP get_project 缺少 doc")?;
        let rev = v.get("revision").and_then(|x| x.as_str()).unwrap_or("").to_string();
        Ok((doc, rev))
    }
}

// ============================ 高层轮询协调器（供原生端每帧或 200ms 定时器调用） ============================

pub struct SyncCoordinator {
    pub writer: String,
    pub mailbox: FileMailbox,
    clock: SeqClock,
    pub last_applied: UiFocusState,
    last_local_sent: UiFocusState,
    pub last_revision: String,
    pub last_publish_ms: u64,
}

impl SyncCoordinator {
    pub fn new(writer: &str, mailbox_path: PathBuf) -> Self {
        Self {
            writer: writer.to_string(),
            mailbox: FileMailbox::new(mailbox_path),
            clock: SeqClock::new(),
            last_applied: UiFocusState::default(),
            last_local_sent: UiFocusState::default(),
            last_revision: String::new(),
            last_publish_ms: 0,
        }
    }

    /// 本地状态有变化时发布到信箱（内部维护 seq 严格递增）。返回是否实际写入了新状态。
    /// 注意：`last_applied` 只在对端状态被采纳时更新，避免「刚发出的状态把远端更新挡掉」。
    pub fn publish(&mut self, mut state: UiFocusState, force: bool) -> Result<bool, String> {
        let cur = self.mailbox.read().ok().flatten();
        if let Some(env) = &cur {
            self.clock.observe(env.seq);
        }
        if !force {
            let mut a = state.clone();
            let mut b = self.last_local_sent.clone();
            a.seq = 0;
            b.seq = 0;
            if a == b && now_ms().saturating_sub(self.last_publish_ms) < 500 {
                return Ok(false);
            }
        }
        state.seq = self.clock.next();
        let mut env = SyncEnvelope::new(&self.writer, state.clone());
        env.revision = self.last_revision.clone();
        self.mailbox.write(&env)?;
        self.last_local_sent = state;
        self.last_publish_ms = now_ms();
        Ok(true)
    }

    /// 轮询信箱：返回 `Some(state)` 表示有来自对方的更新需要应用（调用方负责把 state 应用到本地 UI，且不要立刻原样回写）。
    pub fn poll(&mut self) -> Option<UiFocusState> {
        let env = self.mailbox.read().ok().flatten()?;
        if !should_accept_remote(&env, &self.writer, self.clock.last) {
            return None;
        }
        self.clock.observe(env.seq);
        self.last_applied = env.focus();
        if !env.revision.is_empty() {
            self.last_revision = env.revision.clone();
        }
        Some(env.focus())
    }
}
