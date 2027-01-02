//! 后端契约（只依赖 `moworkshop-server` 的 HTTP JSON API，不链接内核、不读工程文件）。
//! 所有 DTO 用宽松的 `serde_json::Value` 解析，未知字段原样保留在 `doc` 里再写回，
//! 避免原生端悄悄丢字段改数据。

use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Debug, Default)]
pub struct HealthInfo {
    pub ok: bool,
    pub app: String,
    pub version: String,
    pub uptime_sec: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProjectSummary {
    pub name: String,
    pub title: String,
    pub updated: String,
    pub format: String,
    pub has_script: bool,
    /// 服务端给出的工程完整路径（首页最近项目直接显示；离线演示为空，由界面显示“本地项目”）。
    pub path: String,
}

#[derive(Clone, Debug, Default)]
pub struct LoadedProject {
    pub name: String,
    pub doc: Value,
    pub rgl: String,
    pub episode: Option<String>,
    pub episodes: Vec<String>,
    pub source: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagnostic {
    pub line: usize,
    pub severity: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpeakerSummary {
    pub name: String,
    pub subtype: String,
    pub color: String,
    pub portrait: String,
    pub bubble: String,
    pub alpha: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DialogueInfo {
    pub speakers: Vec<SpeakerSummary>,
    pub text: String,
    pub sound: Vec<String>,
}

/// 一条音频事件（时间轴 audio 数组；`kind` 为 `se` / `bgm`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioCue {
    pub name: String,
    pub kind: String,
    pub delay: u32,
    pub frame: u32,
    pub voice: bool,
    pub line: usize,
}

/// 画面段。`start`/`end` 为**秒**（由服务端的帧号换算），`start_frame`/`end_frame` 为原始帧号
/// （Web 端卡片显示 `fmtTime(m.start, fps)` 用的是帧号，必须保留）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SegmentSummary {
    pub index: usize,
    pub line: usize,
    pub start: f64,
    pub end: f64,
    pub start_frame: u32,
    pub end_frame: u32,
    pub frames: u32,
    pub kind: String,
    pub label: String,
    pub raw: String,
    pub chapter: String,
    pub track: i32,
    pub hidden: bool,
    pub note: String,
    pub audio: Vec<AudioCue>,
    pub dialogue: Option<DialogueInfo>,
    /// 该段是否带场景快照（Web `segmentForScriptLine` 的回退判据之一）。
    pub has_scene: bool,
    /// 编译内核给出的场景快照（background / sprites / bubbles / title / weather 等），用于原生舞台合成。
    pub scene: Value,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChapterInfo {
    pub title: String,
    pub start: u32,
    pub end: u32,
    pub line: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StmtInfo {
    pub line: usize,
    pub start: u32,
    pub end: u32,
    pub frames: u32,
    pub track: i32,
    pub fixed: bool,
    pub slice: u32,
    pub advances: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CueInfo {
    pub id: String,
    pub line: usize,
    pub start: u32,
    pub frames: u32,
    pub kind: String,
    pub ease: String,
}

/// 时间轴级元数据（`timeline` 里除 segments 之外的字段，Web 端时间轴/剧本卡片都依赖）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimelineData {
    pub width: f64,
    pub height: f64,
    pub fps: f64,
    pub total_frames: u32,
    pub max_track: usize,
    pub chapters: Vec<ChapterInfo>,
    pub stmts: Vec<StmtInfo>,
    pub cues: Vec<CueInfo>,
    pub audio: Vec<AudioCue>,
}

impl TimelineData {
    pub fn fps_or(&self) -> f64 {
        if self.fps > 1.0 { self.fps } else { 30.0 }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CompileResult {
    pub ok: bool,
    pub diagnostics: Vec<Diagnostic>,
    pub segments: Vec<SegmentSummary>,
    pub timeline: TimelineData,
    pub raw_timeline: Value,
    pub summary: Value,
    pub elapsed_ms: f64,
}

#[derive(Clone, Debug, Default)]
pub struct ExportResult {
    pub filename: String,
    pub mime: String,
    pub content: String,
    pub bytes: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BackendError {
    /// 连接失败 / 超时（服务未启动）
    Transport(String),
    /// HTTP 4xx/5xx 且服务端给出了 `{code,message}`
    Status(u16, String),
    /// 返回体不符合契约
    Protocol(String),
    /// 当前处于离线演示模式
    Offline(String),
}

impl BackendError {
    pub fn message(&self) -> String {
        match self {
            BackendError::Transport(e) => format!("无法连接 moworkshop-server：{e}"),
            BackendError::Status(c, m) => format!("服务返回错误（HTTP {c}）：{m}"),
            BackendError::Protocol(e) => format!("返回数据格式异常：{e}"),
            BackendError::Offline(m) => m.clone(),
        }
    }
    pub fn is_transport(&self) -> bool {
        matches!(self, BackendError::Transport(_))
    }
}

pub trait Backend: Send {
    /// http / offline-demo
    fn kind(&self) -> &'static str;
    fn base_url(&self) -> String;
    fn set_base_url(&mut self, url: String);
    fn health(&mut self) -> Result<HealthInfo, BackendError>;
    fn list_projects(&mut self) -> Result<Vec<ProjectSummary>, BackendError>;
    fn load_project(&mut self, name: &str) -> Result<LoadedProject, BackendError>;
    /// 打开指定剧集（多剧本工程，对应服务端 `GET /api/project/load?name=..&episode=..`）。
    fn load_project_episode(&mut self, name: &str, episode: &str) -> Result<LoadedProject, BackendError> {
        let _ = episode;
        self.load_project(name)
    }
    fn compile(&mut self, doc: &Value) -> Result<CompileResult, BackendError>;
    fn save_project(&mut self, name: &str, doc: &Value) -> Result<Value, BackendError>;
    fn export(&mut self, doc: &Value, format: &str) -> Result<ExportResult, BackendError>;
    /// 打开外部回声工程 `.rgpj`（只读导入，普通保存不会写回原文件）。
    fn open_rgpj(&mut self, _path: &str) -> Result<LoadedProject, BackendError> {
        Err(BackendError::Offline("当前后端不支持打开外部 .rgpj".into()))
    }
    /// 删除 selected 单文件工程（服务端有守护，不会删目录/素材/外部 .rgpj）。
    fn delete_project(&mut self, _name: &str) -> Result<(), BackendError> {
        Err(BackendError::Offline("当前后端不支持删除工程".into()))
    }
    /// 本机语音合成检测（GET /api/voice/status）：{state: online|offline|unavailable, count, reason}。
    fn voice_status(&mut self) -> Result<Value, BackendError> {
        Err(BackendError::Offline("当前后端不支持语音检测".into()))
    }
    /// 通用只读/查询 GET JSON 接口（供恢复点列表、服务状态等扩展模块调用，保持前后端解耦）。
    fn get_json_raw(&mut self, _path: &str) -> Result<Value, BackendError> {
        Err(BackendError::Offline("离线演示模式不支持访问服务端接口".into()))
    }
    /// 通用 POST JSON 接口（供出片任务 /api/movie、恢复点 /api/project/backups、文件选择 /api/dialog/pick、MCP /api/mcp、AI /api/ai/chat 等调用）。
    fn post_json_raw(&mut self, _path: &str, _body: &Value) -> Result<Value, BackendError> {
        Err(BackendError::Offline("离线演示模式不支持访问服务端接口".into()))
    }
    /// 上传二进制素材到工程 media 目录（服务端 `POST /api/media/upload?name=...`，需 Origin 与 X-MW-Video: 1 头）。
    fn upload_media(&mut self, _filename: &str, _bytes: Vec<u8>) -> Result<Value, BackendError> {
        Err(BackendError::Offline("离线演示模式不能上传媒体文件；请连接 moworkshop-server".into()))
    }
}

// ============================ 解析辅助 ============================

fn vstr(v: &Value) -> String {
    v.as_str().map(str::to_string).unwrap_or_default()
}
fn vusize(v: &Value) -> usize {
    v.as_u64().map(|n| n as usize).unwrap_or(0)
}
fn vf64(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0.0)
}

fn parse_projects(v: &Value) -> Vec<ProjectSummary> {
    let mut out = Vec::new();
    for key in ["projects", "rgpj"] {
        if let Some(arr) = v.get(key).and_then(|x| x.as_array()) {
            for p in arr {
                let name = vstr(&p["name"]);
                if name.is_empty() {
                    continue;
                }
                out.push(ProjectSummary {
                    name,
                    title: {
                        let t = vstr(&p["title"]);
                        if t.is_empty() { String::new() } else { t }
                    },
                    updated: vstr(&p["updated"]),
                    format: {
                        let f = vstr(&p["format"]);
                        if f.is_empty() {
                            if key == "rgpj" { "rgpj".into() } else { "emprojects".into() }
                        } else {
                            f
                        }
                    },
                    has_script: p["hasScript"].as_bool().unwrap_or(true),
                    path: vstr(&p["path"]),
                });
            }
        }
    }
    out.sort_by(|a, b| b.updated.cmp(&a.updated));
    out
}

fn parse_diagnostics(v: &Value) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if let Some(arr) = v.get("diagnostics").and_then(|x| x.as_array()) {
        for d in arr {
            if let Some(s) = d.as_str() {
                out.push(Diagnostic { line: 0, severity: "error".into(), message: s.to_string() });
            } else {
                let msg = {
                    let m = vstr(&d["message"]);
                    if m.is_empty() { vstr(&d["msg"]) } else { m }
                };
                let sev = {
                    let s = vstr(&d["severity"]);
                    if s.is_empty() { vstr(&d["level"]) } else { s }
                };
                out.push(Diagnostic {
                    line: vusize(&d["line"]),
                    severity: if sev.is_empty() { "error".into() } else { sev },
                    message: msg,
                });
            }
        }
    }
    out
}

fn parse_segments(timeline: &Value, fps: f64) -> Vec<SegmentSummary> {
    let mut out = Vec::new();
    let f = if fps > 1.0 { fps } else { 30.0 };
    if let Some(arr) = timeline.get("segments").and_then(|x| x.as_array()) {
        for s in arr {
            let mut audio = Vec::new();
            if let Some(a) = s.get("audio").and_then(|x| x.as_array()) {
                for e in a {
                    audio.push(AudioCue {
                        name: vstr(&e["name"]),
                        kind: { let k = vstr(&e["kind"]); if k.is_empty() { "se".into() } else { k } },
                        delay: e["delay"].as_u64().unwrap_or(0) as u32,
                        frame: e["frame"].as_u64().unwrap_or(0) as u32,
                        voice: e["voice"].as_bool().unwrap_or(false),
                        line: vusize(&e["line"]),
                    });
                }
            }
            let dialogue = s.get("dialogue").and_then(|d| {
                if d.is_null() { return None; }
                let mut speakers = Vec::new();
                if let Some(arr) = d.get("speakers").and_then(|x| x.as_array()) {
                    for sp in arr {
                        let sub = vstr(&sp["subtype"]);
                        speakers.push(SpeakerSummary {
                            name: vstr(&sp["name"]),
                            subtype: if sub.is_empty() { "default".into() } else { sub },
                            color: vstr(&sp["color"]),
                            portrait: vstr(&sp["portrait"]),
                            bubble: vstr(&sp["bubble"]),
                            alpha: sp["alpha"].as_u64().unwrap_or(100) as u32,
                        });
                    }
                }
                let sound = d.get("sound").and_then(|x| x.as_array())
                    .map(|a| a.iter().map(vstr).collect::<Vec<_>>()).unwrap_or_default();
                Some(DialogueInfo { speakers, text: vstr(&d["text"]), sound })
            });
            let start_frame = vf64(&s["start"]).max(0.0) as u32;
            let end_frame = vf64(&s["end"]).max(0.0) as u32;
            let frames = s["frames"].as_u64().unwrap_or(0) as u32;
            out.push(SegmentSummary {
                index: s["index"].as_u64().map(|n| n as usize).unwrap_or(out.len()),
                line: vusize(&s["line"]),
                start: start_frame as f64 / f,
                end: end_frame as f64 / f,
                start_frame,
                end_frame,
                frames,
                kind: vstr(&s["kind"]),
                label: vstr(&s["label"]),
                raw: vstr(&s["raw"]),
                chapter: vstr(&s["chapter"]),
                track: s["track"].as_i64().unwrap_or(0) as i32,
                hidden: s["hidden"].as_bool().unwrap_or(false),
                note: vstr(&s["note"]),
                audio,
                dialogue,
                has_scene: s.get("scene").map(|x| !x.is_null()).unwrap_or(false),
                scene: s.get("scene").cloned().filter(|x| !x.is_null()).unwrap_or(Value::Null),
            });
        }
    }
    out
}

fn parse_timeline(timeline: &Value) -> TimelineData {
    let fps = vf64(&timeline["fps"]);
    let mut chapters = Vec::new();
    if let Some(arr) = timeline.get("chapters").and_then(|x| x.as_array()) {
        for c in arr {
            chapters.push(ChapterInfo {
                title: vstr(&c["title"]),
                start: vf64(&c["start"]).max(0.0) as u32,
                end: vf64(&c["end"]).max(0.0) as u32,
                line: vusize(&c["line"]),
            });
        }
    }
    let mut stmts = Vec::new();
    if let Some(arr) = timeline.get("stmts").and_then(|x| x.as_array()) {
        for s in arr {
            stmts.push(StmtInfo {
                line: vusize(&s["line"]),
                start: vf64(&s["start"]).max(0.0) as u32,
                end: vf64(&s["end"]).max(0.0) as u32,
                frames: s["frames"].as_u64().unwrap_or(0) as u32,
                track: s["track"].as_i64().unwrap_or(0) as i32,
                fixed: s["fixed"].as_bool().unwrap_or(false),
                slice: s["slice"].as_u64().unwrap_or(0) as u32,
                advances: s["advances"].as_bool().unwrap_or(false),
            });
        }
    }
    let mut cues = Vec::new();
    if let Some(arr) = timeline.get("cues").and_then(|x| x.as_array()) {
        for c in arr {
            cues.push(CueInfo {
                id: vstr(&c["id"]),
                line: vusize(&c["line"]),
                start: vf64(&c["start"]).max(0.0) as u32,
                frames: c["frames"].as_u64().unwrap_or(0) as u32,
                kind: vstr(&c["kind"]),
                ease: vstr(&c["ease"]),
            });
        }
    }
    let mut audio = Vec::new();
    if let Some(arr) = timeline.get("audio").and_then(|x| x.as_array()) {
        for e in arr {
            audio.push(AudioCue {
                name: vstr(&e["name"]),
                kind: { let k = vstr(&e["kind"]); if k.is_empty() { "se".into() } else { k } },
                delay: e["delay"].as_u64().unwrap_or(0) as u32,
                frame: e["frame"].as_u64().unwrap_or(0) as u32,
                voice: e["voice"].as_bool().unwrap_or(false),
                line: vusize(&e["line"]),
            });
        }
    }
    TimelineData {
        width: vf64(&timeline["width"]),
        height: vf64(&timeline["height"]),
        fps: if fps > 1.0 { fps } else { 30.0 },
        total_frames: timeline["totalFrames"].as_u64().unwrap_or(0) as u32,
        max_track: timeline["maxTrack"].as_u64().unwrap_or(0) as usize,
        chapters,
        stmts,
        cues,
        audio,
    }
}

fn parse_compile(v: &Value) -> CompileResult {
    let diagnostics = parse_diagnostics(v);
    let timeline_v = v.get("timeline").cloned().unwrap_or(Value::Null);
    let timeline = parse_timeline(&timeline_v);
    let segments = parse_segments(&timeline_v, timeline.fps_or());
    CompileResult {
        ok: v["ok"].as_bool().unwrap_or(true),
        diagnostics,
        segments,
        timeline,
        raw_timeline: timeline_v,
        summary: v.get("summary").cloned().unwrap_or(Value::Null),
        elapsed_ms: vf64(&v["elapsedMs"]),
    }
}

// ============================ HTTP 实现 ============================

pub struct HttpBackend {
    base: String,
    agent: ureq::Agent,
}

impl HttpBackend {
    pub fn new(base: &str) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(2))
            .timeout(Duration::from_secs(25))
            .build();
        HttpBackend {
            base: base.trim_end_matches('/').to_string(),
            agent,
        }
    }

    fn map_err(e: ureq::Error) -> BackendError {
        match e {
            ureq::Error::Status(code, resp) => {
                let msg = resp
                    .into_json::<Value>()
                    .ok()
                    .and_then(|v| {
                        v.pointer("/error/message")
                            .and_then(|m| m.as_str())
                            .map(str::to_string)
                            .or_else(|| v.get("message").and_then(|m| m.as_str()).map(str::to_string))
                    })
                    .unwrap_or_else(|| "服务端未给出错误说明".to_string());
                BackendError::Status(code, msg)
            }
            ureq::Error::Transport(t) => BackendError::Transport(t.to_string()),
        }
    }

    fn get_json(&self, path: &str) -> Result<Value, BackendError> {
        let url = format!("{}{}", self.base, path);
        let resp = self.agent.get(&url).call().map_err(Self::map_err)?;
        resp.into_json::<Value>()
            .map_err(|e| BackendError::Protocol(format!("{url}: {e}")))
    }

    fn post_json(&self, path: &str, body: &Value) -> Result<Value, BackendError> {
        let url = format!("{}{}", self.base, path);
        let resp = self.agent.post(&url).send_json(body.clone()).map_err(Self::map_err)?;
        resp.into_json::<Value>()
            .map_err(|e| BackendError::Protocol(format!("{url}: {e}")))
    }
}

impl Backend for HttpBackend {
    fn kind(&self) -> &'static str {
        "http"
    }
    fn base_url(&self) -> String {
        self.base.clone()
    }
    fn set_base_url(&mut self, url: String) {
        self.base = url.trim_end_matches('/').to_string();
    }
    fn health(&mut self) -> Result<HealthInfo, BackendError> {
        let v = self.get_json("/api/health")?;
        Ok(HealthInfo {
            ok: v["ok"].as_bool().unwrap_or(false),
            app: vstr(&v["app"]),
            version: vstr(&v["version"]),
            uptime_sec: vf64(&v["uptimeSec"]),
        })
    }
    fn list_projects(&mut self) -> Result<Vec<ProjectSummary>, BackendError> {
        let v = self.get_json("/api/projects")?;
        Ok(parse_projects(&v))
    }
    fn load_project(&mut self, name: &str) -> Result<LoadedProject, BackendError> {
        self.load_project_episode(name, "")
    }
    fn load_project_episode(&mut self, name: &str, episode: &str) -> Result<LoadedProject, BackendError> {
        fn enc(s: &str) -> String {
            s.bytes().map(|b| {
                if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' {
                    (b as char).to_string()
                } else {
                    format!("%{:02X}", b)
                }
            }).collect()
        }
        let q = enc(name);
        let mut url = format!("/api/project/load?name={q}");
        if !episode.trim().is_empty() {
            url.push_str(&format!("&episode={}", enc(episode)));
        }
        let v = self.get_json(&url)?;
        let doc = v.get("doc").cloned().unwrap_or(Value::Null);
        if doc.is_null() {
            return Err(BackendError::Protocol("load 返回缺少 doc".into()));
        }
        let rgl = vstr(&doc["rgl"]);
        let episodes = v["episodes"]
            .as_array()
            .map(|a| a.iter().map(vstr).filter(|s| !s.is_empty()).collect())
            .unwrap_or_default();
        Ok(LoadedProject {
            name: vstr(&v["name"]),
            doc,
            rgl,
            episode: v.get("episode").and_then(|x| x.as_str()).map(str::to_string),
            episodes,
            source: {
                let s = vstr(&v["mediaSource"]);
                if s.is_empty() { "project".into() } else { s }
            },
        })
    }
    fn compile(&mut self, doc: &Value) -> Result<CompileResult, BackendError> {
        let v = self.post_json("/api/compile", &serde_json::json!({ "doc": doc }))?;
        Ok(parse_compile(&v))
    }
    fn save_project(&mut self, name: &str, doc: &Value) -> Result<Value, BackendError> {
        self.post_json(
            "/api/project/save",
            &serde_json::json!({ "name": name, "doc": doc }),
        )
    }
    fn export(&mut self, doc: &Value, format: &str) -> Result<ExportResult, BackendError> {
        let v = self.post_json(
            "/api/export",
            &serde_json::json!({ "doc": doc, "format": format }),
        )?;
        let content = match v.get("content") {
            Some(Value::String(s)) => s.clone(),
            Some(other) => serde_json::to_string_pretty(other).unwrap_or_default(),
            None => String::new(),
        };
        Ok(ExportResult {
            filename: vstr(&v["filename"]),
            mime: vstr(&v["mime"]),
            bytes: content.len(),
            content,
        })
    }
    fn voice_status(&mut self) -> Result<Value, BackendError> {
        self.get_json("/api/voice/status")
    }
    fn get_json_raw(&mut self, path: &str) -> Result<Value, BackendError> {
        self.get_json(path)
    }
    fn post_json_raw(&mut self, path: &str, body: &Value) -> Result<Value, BackendError> {
        self.post_json(path, body)
    }
    fn upload_media(&mut self, filename: &str, bytes: Vec<u8>) -> Result<Value, BackendError> {
        if !(12..=268435456).contains(&bytes.len()) {
            return Err(BackendError::Status(400, "素材大小需在 12 字节到 256 MB 之间".into()));
        }
        let fname = std::path::Path::new(filename).file_name().and_then(|s| s.to_str()).unwrap_or(filename);
        // 扩展名允许集（与内核 is_import 对齐：常见图片、音频、字体）
        let ext = std::path::Path::new(fname).extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "wav" | "mp3" | "ogg" | "flac" | "ttf" | "otf" | "woff2") {
            return Err(BackendError::Status(400, format!("不支持的素材格式 .{ext}（视频请使用视频库上传）")));
        }
        let qname: String = fname.bytes().map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.') { (c as char).to_string() } else { format!("%{:02X}", c) }
        }).collect();
        let url = format!("{}/api/media/upload?name={}", self.base, qname);
        let resp = self.agent.post(&url)
            .set("Origin", &self.base)
            .set("X-MW-Video", "1")
            .set("Content-Type", "application/octet-stream")
            .send_bytes(&bytes)
            .map_err(Self::map_err)?;
        resp.into_json::<Value>().map_err(|e| BackendError::Protocol(format!("upload: {e}")))
    }
    fn open_rgpj(&mut self, path: &str) -> Result<LoadedProject, BackendError> {
        let v = self.post_json("/api/rgpj/open", &serde_json::json!({ "path": path }))?;
        let doc = v.get("doc").cloned().unwrap_or(Value::Null);
        if doc.is_null() {
            return Err(BackendError::Protocol("rgpj/open 返回缺少 doc".into()));
        }
        let rgl = vstr(&doc["rgl"]);
        let episodes = v["episodes"]
            .as_array()
            .map(|a| a.iter().map(vstr).filter(|s| !s.is_empty()).collect())
            .unwrap_or_default();
        Ok(LoadedProject {
            name: vstr(&v["sourcePath"]),
            doc,
            rgl,
            episode: v.get("episode").and_then(|x| x.as_str()).map(str::to_string),
            episodes,
            source: "rgpj".into(),
        })
    }
    fn delete_project(&mut self, name: &str) -> Result<(), BackendError> {
        let v = self.post_json("/api/project/delete", &serde_json::json!({ "name": name }))?;
        if v["ok"].as_bool() == Some(false) {
            return Err(BackendError::Status(400, vstr(&v["error"]["message"])));
        }
        Ok(())
    }
}

// ============================ 离线演示实现 ============================

/// 离线演示后端：服务未启动时让原生界面仍可演示/验收布局；绝不写盘、不冒充真实工程数据。
pub struct MockBackend {
    base: String,
    projects: Vec<ProjectSummary>,
}

impl Default for MockBackend {
    fn default() -> Self {
        MockBackend {
            base: "offline://demo".into(),
            projects: vec![
                ProjectSummary {
                    name: "示例·雪夜旧宅".into(),
                    title: "示例·雪夜旧宅（离线演示数据）".into(),
                    updated: "2026-12-30 12:00".into(),
                    format: "emprojects".into(),
                    has_script: true,
                    path: String::new(),
                },
                ProjectSummary {
                    name: "示例·千亿小剧场".into(),
                    title: "示例·千亿小剧场（离线演示数据）".into(),
                    updated: "2026-12-29 20:10".into(),
                    format: "rgpj".into(),
                    has_script: true,
                    path: String::new(),
                },
            ],
        }
    }
}

const DEMO_RGL: &str = "# 离线演示剧本（未连接 moworkshop-server，仅用于预览原生界面）\n# 新建工程后请连接服务获取真实数据\n[旁白] 雪落在旧宅的窗沿上，屋里只剩座钟的滴答声。\n[莫卡] 你真的决定今晚就打开那扇门吗？\n[我] 钥匙已经在手里了。\n[旁白] 门轴发出细小的呻吟，像有人在深处醒来。\n";


/// 内置示例工程的真实编译快照（由 `/api/compile` 生成并精简），仅在 rgl 与内置示例完全一致时使用。
pub fn sample_precompiled(doc: &Value) -> Option<CompileResult> {
    let rgl = doc.get("rgl")?.as_str()?;
    static SAMPLE: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    let v = SAMPLE.get_or_init(|| {
        serde_json::from_str(include_str!("sample_compile.json")).unwrap_or(Value::Null)
    });
    let sample_rgl = crate::sample::sample_doc()["rgl"].as_str().unwrap_or("").to_string();
    if rgl.trim() != sample_rgl.trim() {
        return None;
    }
    let mut c = parse_compile(v);
    // 把 doc.overrides.lines 里的 editStart / duration 应用到预编译快照（与内核 plan.rs 的 placed 规则一致：
    // editStart 只改变该句自身显示起点，不改变后续句子的原剧本计时；duration 改变该句帧数）。
    if let Some(lines_ov) = doc.get("overrides").and_then(|o| o.get("lines")).and_then(|l| l.as_object()) {
        for (key, ov) in lines_ov {
            let Ok(line_no) = key.parse::<usize>() else { continue };
            if let Some(st) = c.timeline.stmts.iter_mut().find(|s| s.line == line_no) {
                if let Some(dur) = ov.get("duration").and_then(|d| d.as_u64()) {
                    if dur > 0 {
                        st.frames = dur as u32;
                        st.end = st.start + st.frames;
                    }
                }
                if let Some(es) = ov.get("editStart").and_then(|d| d.as_u64()) {
                    st.start = es as u32;
                    st.end = st.start + st.frames;
                    st.fixed = true;
                }
            }
        }
        // 同步更新 segments 里的 start_frame / end_frame / frames，让时间轴与卡片一致读取
        for seg in c.segments.iter_mut() {
            if let Some(ov) = lines_ov.get(&seg.line.to_string()) {
                if let Some(dur) = ov.get("duration").and_then(|d| d.as_u64()) {
                    if dur > 0 {
                        seg.frames = dur as u32;
                    }
                }
                if let Some(es) = ov.get("editStart").and_then(|d| d.as_u64()) {
                    seg.start_frame = es as u32;
                    seg.start = es as f64 / c.timeline.fps_or();
                }
                seg.end_frame = seg.start_frame + seg.frames;
                seg.end = seg.end_frame as f64 / c.timeline.fps_or();
            }
        }
        // totalFrames 不小于最晚结束片段（与内核表现一致）
        let max_end = c.timeline.stmts.iter().map(|s| s.end).max().unwrap_or(c.timeline.total_frames);
        if max_end > c.timeline.total_frames {
            c.timeline.total_frames = max_end;
        }
    }
    // 角色代表色优先取工程 chars 解析出的真实颜色，缺失时用快照里的 summary.characters
    if let Some(chars) = v["summary"]["characters"].as_array() {
        c.summary["characters"] = Value::Array(chars.clone());
    }
    Some(c)
}

fn demo_compile(doc: &Value) -> CompileResult {
    // 离线示例工程直接复用真实服务端 `/api/compile` 的同源快照，保证时长/章节/轨道/角色与 Web 完全一致。
    if let Some(c) = sample_precompiled(doc) {
        return c;
    }
    let rgl = doc["rgl"].as_str().unwrap_or("");
    let fps = 30.0_f64;
    let mut segments: Vec<SegmentSummary> = Vec::new();
    let mut chapters: Vec<ChapterInfo> = Vec::new();
    let mut stmts: Vec<StmtInfo> = Vec::new();
    let mut audio_all: Vec<AudioCue> = Vec::new();
    let mut t = 0u32;
    let mut line_no = 0usize;
    for line in rgl.lines() {
        line_no += 1;
        let s = line.trim();
        if s.is_empty() {
            stmts.push(StmtInfo { line: line_no, start: t, end: t, frames: 0, track: 0, fixed: false, slice: 1, advances: false });
            continue;
        }
        // 章节注释：#s 标题
        if s.starts_with("#s ") || s == "#s" {
            let title = s.trim_start_matches("#s").trim().to_string();
            chapters.push(ChapterInfo { title: title.clone(), start: t, end: t, line: line_no });
            segments.push(SegmentSummary {
                index: segments.len(),
                line: line_no,
                start: t as f64 / fps,
                end: t as f64 / fps,
                start_frame: t,
                end_frame: t,
                frames: 0,
                kind: "comment".into(),
                label: format!("注释｜{title}"),
                raw: s.to_string(),
                chapter: title,
                track: 0,
                hidden: false,
                note: String::new(),
                audio: Vec::new(),
                dialogue: None,
                has_scene: false,
                scene: Value::Null,
            });
            stmts.push(StmtInfo { line: line_no, start: t, end: t, frames: 0, track: 0, fixed: false, slice: 1, advances: false });
            continue;
        }
        let cur_chapter = chapters.last().map(|c| c.title.clone()).unwrap_or_default();
        let (kind, label, frames, dialogue, raw_audio) = if s.starts_with('#') {
            ("note".to_string(), s.trim_start_matches('#').trim().to_string(), 0u32, None, Vec::new())
        } else if let Some(end) = s.find(']') {
            if s.starts_with('[') {
                let names = &s[1..end];
                let mut speakers = Vec::new();
                for n in names.split(',') {
                    let n = n.trim();
                    if n.is_empty() { continue; }
                    let (nm, sub) = match n.split_once('.') {
                        Some((a, b)) if !b.is_empty() => (a.to_string(), b.to_string()),
                        _ => (n.to_string(), "default".to_string()),
                    };
                    speakers.push(SpeakerSummary {
                        name: nm.clone(),
                        subtype: sub,
                        color: String::new(),
                        portrait: String::new(),
                        bubble: String::new(),
                        alpha: 100,
                    });
                }
                let mut body = s[end + 1..].trim_start_matches(':').to_string();
                // 抽出 {音效;延迟} 记成音频事件（离线近似：帧 = 当前时间 + 延迟）
                let mut aud = Vec::new();
                if let (Some(a), Some(b)) = (body.find('{'), body.rfind('}')) {
                    if b > a {
                        let inner = body[a + 1..b].to_string();
                        body = format!("{}{}", &body[..a], &body[b + 1..]);
                        for part in inner.split(';') {
                            let part = part.trim();
                            if part.is_empty() || part.chars().all(|c| c.is_ascii_digit()) { continue; }
                            let nm = part.split('|').next().unwrap_or(part).trim().to_string();
                            let delay: u32 = part.rsplit_once('|').and_then(|(_, d)| d.trim().parse().ok()).unwrap_or(0);
                            aud.push(AudioCue { name: nm.clone(), kind: "se".into(), delay, frame: t + delay, voice: false, line: line_no });
                        }
                    }
                }
                let raw_audio: Vec<AudioCue> = aud;
                audio_all.extend(raw_audio.iter().cloned());
                let label = speakers.first().map(|sp| format!("{}｜{}", sp.name, body.chars().take(14).collect::<String>())).unwrap_or_else(|| "旁白".into());
                let text_frames = ((body.chars().count() as u32) * 5).max(45);
                ("dialog".to_string(), label, text_frames, Some(DialogueInfo { speakers, text: body, sound: raw_audio.iter().map(|a| a.name.clone()).collect() }), raw_audio)
            } else {
                ("action".to_string(), s.chars().take(16).collect::<String>(), 45u32, None, Vec::new())
            }
        } else {
            ("action".to_string(), s.chars().take(16).collect::<String>(), 45u32, None, Vec::new())
        };
        let audio = raw_audio;
        segments.push(SegmentSummary {
            index: segments.len(),
            line: line_no,
            start: t as f64 / fps,
            end: (t + frames) as f64 / fps,
            start_frame: t,
            end_frame: t + frames,
            frames,
            kind,
            label,
            raw: s.to_string(),
            chapter: cur_chapter,
            track: 0,
            hidden: false,
            note: String::new(),
            audio,
            dialogue,
            has_scene: false,
            scene: Value::Null,
        });
        stmts.push(StmtInfo { line: line_no, start: t, end: t + frames, frames, track: 0, fixed: false, slice: 1, advances: frames > 0 });
        t += frames;
    }
    // 章节结束帧：下一章起始帧；最后一章 = 总帧数
    for i in 0..chapters.len() {
        chapters[i].end = chapters.get(i + 1).map(|c| c.start).unwrap_or(t);
    }
    let total_seconds = t as f64 / fps;
    let dialogue_count = segments.iter().filter(|s| s.kind == "dialog").count();
    CompileResult {
        ok: true,
        diagnostics: Vec::new(),
        segments,
        raw_timeline: serde_json::Value::Null,
        timeline: TimelineData {
            width: 1920.0,
            height: 1080.0,
            fps,
            total_frames: t,
            max_track: 1,
            chapters,
            stmts,
            cues: Vec::new(),
            audio: audio_all,
        },
        summary: serde_json::json!({
            "duration": total_seconds,
            "fps": fps,
            "segments": dialogue_count,
            "stats": {
                "lines": line_no,
                "segments": dialogue_count,
                "dialogueCount": dialogue_count,
                "totalFrames": t,
                "seconds": total_seconds,
            },
            "characters": demo_characters(doc["chars"].as_str().unwrap_or("")),
        }),
        elapsed_ms: 0.0,
    }
}

/// 离线演示：按示例工程角色表给出与 Web 相同的角色代表色（连接服务端时以 /api/compile 的 summary 为准）。
fn demo_characters(chars: &str) -> Vec<Value> {
    const COLORS: [(&str, &str); 4] = [
        ("KP", "#A99BD8"),
        ("小白", "#D98C9C"),
        ("小黑", "#A99BD8"),
        ("老管家", "#D99A6C"),
    ];
    let mut seen: Vec<String> = Vec::new();
    for line in chars.lines().skip(1) {
        let name = line.split('\t').next().unwrap_or("").trim();
        if name.is_empty() || seen.iter().any(|n| n == name) {
            continue;
        }
        seen.push(name.to_string());
    }
    seen.into_iter()
        .map(|n| {
            let color = COLORS
                .iter()
                .find(|(k, _)| *k == n)
                .map(|(_, c)| *c)
                .unwrap_or("#A99BD8");
            serde_json::json!({ "name": n, "subtype": "default", "color": color })
        })
        .collect()
}

impl Backend for MockBackend {
    fn kind(&self) -> &'static str {
        "offline-demo"
    }
    fn base_url(&self) -> String {
        self.base.clone()
    }
    fn set_base_url(&mut self, url: String) {
        self.base = url;
    }
    fn health(&mut self) -> Result<HealthInfo, BackendError> {
        Ok(HealthInfo {
            ok: true,
            app: "offline-demo".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            uptime_sec: 0.0,
        })
    }
    fn list_projects(&mut self) -> Result<Vec<ProjectSummary>, BackendError> {
        Ok(self.projects.clone())
    }
    fn load_project(&mut self, name: &str) -> Result<LoadedProject, BackendError> {
        if !self.projects.iter().any(|p| p.name == name) {
            return Err(BackendError::Offline(format!("离线演示数据中没有工程「{name}」")));
        }
        let doc = if name.contains("雪夜旧宅") {
            crate::sample::sample_doc()
        } else {
            serde_json::json!({ "rgl": DEMO_RGL, "media": "", "chars": "" })
        };
        let rgl = doc["rgl"].as_str().unwrap_or("").to_string();
        let shown_name = if name.contains("雪夜旧宅") {
            doc["meta"]["name"].as_str().unwrap_or(name).to_string()
        } else {
            name.to_string()
        };
        Ok(LoadedProject {
            name: shown_name,
            doc,
            rgl,
            episode: None,
            episodes: vec![],
            source: "offline-demo".into(),
        })
    }
    fn compile(&mut self, doc: &Value) -> Result<CompileResult, BackendError> {
        Ok(demo_compile(doc))
    }
    fn save_project(&mut self, _name: &str, _doc: &Value) -> Result<Value, BackendError> {
        Err(BackendError::Offline("离线演示模式不会写入工程文件；请启动 moworkshop-server 后再保存".into()))
    }
    fn voice_status(&mut self) -> Result<Value, BackendError> {
        Ok(serde_json::json!({
            "ok": true,
            "state": "unavailable",
            "reason": "离线演示模式：未连接 moworkshop-server，无法读取系统音源"
        }))
    }
    fn export(&mut self, doc: &Value, format: &str) -> Result<ExportResult, BackendError> {
        match format {
            "rgl" | "rgl-echo" => {
                let s = doc["rgl"].as_str().unwrap_or("").to_string();
                Ok(ExportResult {
                    filename: format!("script.{format}"),
                    mime: "text/plain".into(),
                    bytes: s.len(),
                    content: s,
                })
            }
            _ => Err(BackendError::Offline(format!(
                "离线演示模式不支持导出格式 {format}；请连接 moworkshop-server"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_projects_merges_both_lists() {
        let v = serde_json::json!({
            "projects": [{"name":"a","title":"A","updated":"2","format":"emprojects","hasScript":true}],
            "rgpj": [{"name":"b","title":"B","updated":"1"}]
        });
        let list = parse_projects(&v);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "a");
        assert_eq!(list[1].format, "rgpj");
    }

    #[test]
    fn parse_compile_handles_object_and_string_diagnostics() {
        let v = serde_json::json!({
            "ok": true,
            "timeline": {"segments": [{"line": 3, "start": 0.0, "end": 1.5, "frames": 45, "kind":"dialog", "label":"莫卡"}]},
            "diagnostics": [{"line": 2, "severity": "warn", "message": "缺少角色"}, "未知指令"],
            "elapsedMs": 12.5
        });
        let r = parse_compile(&v);
        assert_eq!(r.segments.len(), 1);
        assert_eq!(r.segments[0].frames, 45);
        assert_eq!(r.diagnostics.len(), 2);
        assert_eq!(r.diagnostics[0].severity, "warn");
        assert_eq!(r.diagnostics[1].message, "未知指令");
        assert_eq!(r.elapsed_ms, 12.5);
    }

    #[test]
    fn offline_demo_compiles_script_and_refuses_save() {
        let mut b = MockBackend::default();
        let doc = serde_json::json!({"rgl": "[旁白] 第一句\n[莫卡] 第二句"});
        let r = b.compile(&doc).unwrap();
        assert_eq!(r.segments.len(), 2);
        assert!(r.segments[1].label.starts_with("莫卡｜"), "label={}", r.segments[1].label);
        assert_eq!(r.timeline.fps, 30.0);
        assert!(r.timeline.total_frames > 0);
        assert_eq!(r.timeline.stmts.len(), 2);
        let doc2 = b.load_project("示例·雪夜旧宅").unwrap().doc;
        assert!(b.save_project("x", &doc2).unwrap_err().message().contains("离线演示"));
    }

    /// 与真实服务端 /api/compile 返回体同构的样例：帧号换算为秒、章节/语句/音频/对白都要解析出来。
    #[test]
    fn parse_compile_reads_timeline_details() {
        let v = serde_json::json!({
            "ok": true,
            "elapsedMs": 9.5,
            "timeline": {
                "width": 1920, "height": 1080, "fps": 30, "totalFrames": 4289, "maxTrack": 2,
                "segments": [
                    {"index":0,"line":1,"start":0,"end":0,"frames":0,"kind":"comment","label":"注释｜s 第一幕",
                     "raw":"#s 第一幕","chapter":"第一幕","hidden":false,"note":"","track":0,
                     "scene":{"style":"ink"},"audio":[]},
                    {"index":1,"line":6,"start":101,"end":277,"frames":176,"kind":"dialog","label":"KP｜雪落…",
                     "raw":"[KP]:雪落…{音效_门;10}","chapter":"第一幕","hidden":false,"note":"","track":0,
                     "scene":{"style":"ink"},
                     "dialogue":{"speakers":[{"name":"KP","subtype":"default","alpha":100,"color":"#A99BD8","portrait":"","bubble":"bubble_caption"}],
                                 "text":"雪落…","sound":["音效_门"]},
                     "audio":[{"name":"音效_门","kind":"se","delay":10,"frame":110,"voice":false,"line":6}]}
                ],
                "chapters": [{"title":"第一幕","start":0,"end":3048,"line":1},{"title":"第二幕","start":3048,"end":4289,"line":38}],
                "stmts": [{"line":1,"start":0,"end":0,"frames":0,"track":0,"fixed":false,"slice":1,"advances":false},
                          {"line":6,"start":100,"end":277,"frames":177,"track":0,"fixed":false,"slice":4,"advances":true}],
                "cues": [{"id":"camera.push","line":29,"start":2684,"frames":45,"kind":"camera","ease":"inout"}],
                "audio": [{"name":"音乐_雪夜","kind":"bgm","delay":0,"frame":100,"voice":false,"line":6}],
                "stats": {"lines":53,"dialogueCount":22}
            },
            "summary": {"stats": {"lines": 53, "dialogueCount": 22, "totalFrames": 4289}}
        });
        let r = parse_compile(&v);
        assert_eq!(r.segments.len(), 2);
        let s = &r.segments[1];
        assert_eq!(s.start_frame, 101);
        assert!((s.start - 101.0 / 30.0).abs() < 1e-9, "start 应换算为秒");
        assert!((s.end - 277.0 / 30.0).abs() < 1e-9);
        assert_eq!(s.raw, "[KP]:雪落…{音效_门;10}");
        assert_eq!(s.chapter, "第一幕");
        assert!(s.has_scene);
        assert_eq!(s.audio.len(), 1);
        assert_eq!(s.audio[0].delay, 10);
        let d = s.dialogue.as_ref().expect("应有 dialogue");
        assert_eq!(d.speakers[0].name, "KP");
        assert_eq!(d.speakers[0].color, "#A99BD8");
        assert_eq!(d.text, "雪落…");
        assert_eq!(d.sound, vec!["音效_门".to_string()]);
        assert_eq!(r.timeline.fps, 30.0);
        assert_eq!(r.timeline.total_frames, 4289);
        assert_eq!(r.timeline.chapters.len(), 2);
        assert_eq!(r.timeline.chapters[1].line, 38);
        assert_eq!(r.timeline.stmts.len(), 2);
        assert!(r.timeline.stmts[1].advances);
        assert_eq!(r.timeline.cues[0].id, "camera.push");
        assert_eq!(r.timeline.audio[0].name, "音乐_雪夜");
        assert_eq!(r.summary["stats"]["lines"], 53);
    }
}

#[cfg(test)]
mod episode_and_lang_tests {
    use super::*;
    use crate::showzh;

    #[test]
    fn showzh_respects_language_toggle() {
        showzh::set_enabled(true);
        assert_eq!(showzh::show_line("<fx:weather.snow>:amount=(0.35,0.35)"), "<特效:下雪>:强度=(0.35,0.35)");
        showzh::set_enabled(false);
        assert_eq!(showzh::show_line("<fx:weather.snow>:amount=(0.35,0.35)"), "<fx:weather.snow>:amount=(0.35,0.35)");
        showzh::set_enabled(true);
    }
}

#[cfg(test)]
mod upload_and_raw_tests {
    use super::*;

    #[test]
    fn mock_backend_rejects_upload_and_raw_json_offline() {
        let mut m = MockBackend::default();
        let r1 = m.upload_media("test.png", vec![0u8; 64]);
        assert!(matches!(r1, Err(BackendError::Offline(_))), "离线演示不得伪造素材上传成功");
        let r2 = m.post_json_raw("/api/project/backups", &serde_json::json!({"name": "x"}));
        assert!(matches!(r2, Err(BackendError::Offline(_))));
        let r3 = m.get_json_raw("/api/projects");
        assert!(matches!(r3, Err(BackendError::Offline(_))));
    }

    #[test]
    fn upload_rejects_invalid_extension_and_size() {
        let mut h = HttpBackend::new("http://127.0.0.1:1");
        // 太小（<12 字节）直接拒绝，不发出网络请求
        assert!(matches!(h.upload_media("a.png", vec![0u8; 4]), Err(BackendError::Status(400, _))));
        // 非法后缀（可执行文件）拒绝
        assert!(matches!(h.upload_media("evil.exe", vec![0u8; 64]), Err(BackendError::Status(400, _))));
    }
}
