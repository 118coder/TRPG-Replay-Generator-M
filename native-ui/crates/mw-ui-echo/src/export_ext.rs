//! 导出弹窗真实增强：PR XML 8 轨 + SRT、整集出片 /api/movie 进度与取消、批量多集导出。
use egui::{Align2, Pos2, Rect, Ui, Vec2};
use mw_ui_core::state::{AppState, ExportFormat, ToastLevel};
use mw_ui_core::tokens::Tokens;
use serde_json::{json, Value};

use crate::widgets::{self, BtnStyle};

/// PR XML 8 个轨道分组：(key, 中文标签)，与 kernel `PREMIERE_TRACK_KEYS` 一致。
pub const XML_TRACKS: [(&str, &str); 8] = [
    ("bg", "背景"), ("am", "动态立绘"), ("ams", "常驻立绘"), ("bb", "气泡底图"),
    ("bb_tx", "气泡文字"), ("bgm", "音乐"), ("se", "音效"), ("voice", "配音"),
];

/// 整集出片（MP4 黑白蒙版 / 音频混音轨）透明导出图层勾选，与 Web `movie-export.js` 一致。
pub const MOVIE_LAYERS: [(&str, &str); 7] = [
    ("bg", "背景"), ("am", "动态立绘"), ("ams", "常驻立绘"), ("bb", "气泡"), ("bbs", "常驻气泡"),
    ("subtitle", "字幕"), ("fx", "特效"),
];

/// 出片方式（对齐 Web `movie-export.js` 的 format 选项：mp4 / matte / audio / png）。
pub const MOVIE_FORMATS: [(&str, &str); 4] = [
    ("mp4", "MP4 · H.264 成片"),
    ("matte", "MP4 · 原视频 + 黑白蒙版"),
    ("audio", "音频 · 独立混音轨"),
    ("png", "PNG · 单帧"),
];

#[derive(Clone, Debug)]
pub struct ExportLocal {
    pub srt: bool,
    pub tracks: [bool; 8],
    pub force_split: bool,
    pub pr_collect: bool,
    pub pr_report: String,
    pub save_out: bool,
    pub width_idx: usize, // 0=1280, 1=1920
    pub gpu: bool,
    pub movie_srt: bool,
    pub job_id: String,
    pub job: Option<Value>,
    pub job_err: Option<String>,
    pub next_poll: f64,
    pub batch_sel: Vec<String>,
    pub batch_inited: bool,
    pub batch_log: Vec<String>,
    // ---- v0.2.1/v0.2.2 游戏/视频导出补齐：出片方式/档位/质量/音频格式/多剧本 ----
    pub movie_fmt: usize,       // MOVIE_FORMATS 下标
    pub movie_crf: String,      // 质量（0..51）
    pub movie_renderer: usize,  // 0=极速 H.264(echo)，1=高级编码(voukoder)
    pub movie_audio_fmt: usize, // 0=mp3, 1=wav
    pub movie_alpha_exp: bool,  // 同时导出 Alpha 蒙版
    pub movie_layers: [bool; 7],
    pub movie_eps: Vec<String>,
    pub movie_eps_inited: bool,
    pub movie_queue: Vec<String>,
    pub movie_index: usize,
    pub movie_total: usize,
    pub movie_results: Vec<String>,
    pub movie_result_recorded: bool,
    pub movie_active_ep: String,
}

impl Default for ExportLocal {
    fn default() -> Self {
        Self {
            srt: true, tracks: [true; 8], force_split: false, pr_collect: false, pr_report: String::new(), save_out: true,
            width_idx: 0, gpu: true, movie_srt: true,
            job_id: String::new(), job: None, job_err: None, next_poll: 0.0,
            batch_sel: Vec::new(), batch_inited: false, batch_log: Vec::new(),
            movie_fmt: 0, movie_crf: "18".into(), movie_renderer: 0, movie_audio_fmt: 0,
            movie_alpha_exp: false,
            movie_layers: [false, true, true, true, true, true, true],
            movie_eps: Vec::new(), movie_eps_inited: false,
            movie_queue: Vec::new(), movie_index: 0, movie_total: 0,
            movie_results: Vec::new(), movie_result_recorded: false,
            movie_active_ep: String::new(),
        }
    }
}

pub fn selected_track_keys(sel: &[bool; 8]) -> Vec<&'static str> {
    XML_TRACKS.iter().zip(sel.iter()).filter(|(_, on)| **on).map(|((k, _), _)| *k).collect()
}

/// 构造 `/api/export` XML 请求体；字幕 SRT 由 `export_srt` 单独接口导出。
pub fn build_xml_export_body(doc: &Value, tracks: &[bool; 8], _srt: bool, out_dir: &str, ep: &str, project: &str, source: Option<&str>) -> Value {
    let mut body = json!({
        "doc": doc, "format": "xml",
        "tracks": selected_track_keys(tracks),
    });
    if !project.trim().is_empty() { body["projectName"] = json!(project); }
    if !ep.trim().is_empty() { body["episodeName"] = json!(ep); }
    if let Some(s) = source.filter(|s| !s.trim().is_empty()) { body["source"] = json!(s); }
    let _ = out_dir;
    body
}

pub fn build_save_body(filename: &str, content: &str, out_dir: &str) -> Value {
    let mut b = json!({ "filename": filename, "content": content });
    if !out_dir.trim().is_empty() {
        b["outDir"] = json!(out_dir.trim());
    }
    b
}

pub fn build_srt_body(doc: &Value) -> Value {
    json!({ "doc": doc, "format": "srt" })
}

pub fn build_pack_body(doc: &Value) -> Value {
    json!({ "doc": doc })
}

/// 整集出片请求体（`/api/movie`）：action 为 start / plan / status / cancel。
pub fn build_movie_request(action: &str, doc: Option<&Value>, job_id: Option<&str>, width: u64, hwaccels: bool, out_dir: &str, srt: bool, ep: &str) -> Value {
    match action {
        "status" | "cancel" => json!({ "action": action, "id": job_id.unwrap_or("") }),
        _ => {
            let mut opts = json!({
                "doc": doc.cloned().unwrap_or(Value::Null),
                "format": "mp4", "renderer": "echo", "hwaccels": hwaccels,
                "width": width, "audio": true, "srt": srt, "crf": 18,
            });
            if !out_dir.trim().is_empty() { opts["outDir"] = json!(out_dir.trim()); }
            if !ep.trim().is_empty() { opts["episodeName"] = json!(ep); }
            json!({ "action": action, "options": opts })
        }
    }
}

/// 构造扩展版 `/api/movie` start 请求：支持 mp4 / matte / audio / png、质量 CRF、音频格式、
/// 渲染档位、Alpha/图层蒙版与多剧本命名/时间戳（对齐 Web `movie-export.js`）。
pub fn build_movie_start_request(
    loc: &ExportLocal, doc: &Value, width: u64, out_dir: &str, ep: &str, project: &str,
    stamp: &str, start_frame: i64, total_frames: i64,
) -> Value {
    let (fmt, _) = MOVIE_FORMATS.get(loc.movie_fmt).copied().unwrap_or(("mp4", "MP4"));
    let mut opts = json!({
        "doc": doc, "format": fmt, "renderer": if loc.movie_renderer == 1 { "voukoder" } else { "echo" },
        "width": width, "projectName": project, "episodeName": ep, "stamp": stamp,
    });
    if !out_dir.trim().is_empty() { opts["outDir"] = json!(out_dir.trim()); }
    match fmt {
        "png" => {
            opts["start"] = json!(start_frame.max(0));
        }
        "audio" => {
            if total_frames > 0 { opts["end"] = json!(total_frames); }
            opts["audio"] = json!(true);
            opts["audioFormat"] = json!(if loc.movie_audio_fmt == 1 { "wav" } else { "mp3" });
        }
        _ => {
            if total_frames > 0 { opts["end"] = json!(total_frames); }
            let crf: i64 = loc.movie_crf.trim().parse::<i64>().ok().unwrap_or(18).clamp(0, 51);
            opts["start"] = json!(0);
            opts["crf"] = json!(crf);
            opts["audio"] = json!(true);
            opts["srt"] = json!(loc.movie_srt);
            opts["hwaccels"] = json!(loc.gpu);
            let alpha = fmt == "mp4" && loc.movie_alpha_exp;
            opts["alphaexp"] = json!(alpha);
            if loc.movie_renderer == 1 {
                opts["vkCodec"] = json!("h264");
                opts["vkPreset"] = json!("");
            }
            if fmt == "matte" || alpha {
                let mut layers = serde_json::Map::new();
                for (i, (k, _)) in MOVIE_LAYERS.iter().enumerate() {
                    layers.insert((*k).to_string(), json!(loc.movie_layers.get(i).copied().unwrap_or(true)));
                }
                opts["layers"] = Value::Object(layers);
            }
        }
    }
    json!({ "action": "start", "options": opts })
}

/// 本地时间戳 `YYYYMMDD-HHMMSS`（多剧本出片子目录命名，与 Web exportStamp 同格式）。
pub fn stamp_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // UTC 民用历换算（Howard Hinnant 算法），避免新增时间库依赖。
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", year, m, d, rem / 3600, (rem % 3600) / 60, rem % 60)
}

pub fn job_fraction(job: &Value) -> f32 {
    let done = job["done"].as_f64().unwrap_or(0.0);
    let total = job["frames"].as_f64().unwrap_or(0.0);
    if total > 0.0 { (done / total).clamp(0.0, 1.0) as f32 } else if job["generated"] == json!(true) { 1.0 } else { 0.0 }
}

fn resp_text(v: &Value) -> String {
    if let Some(s) = v["content"].as_str() { s.to_string() }
    else { serde_json::to_string_pretty(v).unwrap_or_default() }
}

fn call_export_save(st: &mut AppState, filename: &str, content: &str, out_dir: &str) -> Result<String, String> {
    let v = st.backend.post_json_raw("/api/export/save", &build_save_body(filename, content, out_dir)).map_err(|e| e.message())?;
    Ok(v["path"].as_str().unwrap_or("").to_string())
}

/// XML 导出：请求 XML + 可选 SRT；勾选了「保存到路径」则调 `/api/export/save` 落盘。
pub fn run_xml_export(st: &mut AppState, loc: &mut ExportLocal) {
    let Some(doc) = st.doc_raw.clone() else {
        st.toast(ToastLevel::Warn, "请先打开或新建工程");
        return;
    };
    if selected_track_keys(&loc.tracks).is_empty() {
        st.export_error = Some("请至少勾选一个轨道".into());
        return;
    }
    if !valid_out_dir(&st.export_path) {
        st.export_error = Some("导出路径要填完整绝对路径，例如 D:\\导出；留空则导出到项目目录".into());
        st.toast(ToastLevel::Warn, "导出路径要填完整绝对路径，例如 D:\\导出；留空则导出到项目目录");
        return;
    }
    let ep = st.episode.clone().unwrap_or_default();
    let proj = st.project_name.clone().unwrap_or_default();
    let src = doc.get("source").and_then(|s| s.as_str()).map(str::to_string);
    let out_dir_c = st.export_path.clone();
    let mut req = build_xml_export_body(&doc, &loc.tracks, loc.srt, &out_dir_c, &ep, &proj, src.as_deref());
    req["forceSplitClip"] = json!(loc.force_split);
    if !loc.save_out {
        st.export_selected(ExportFormat::Xml);
        return;
    }
    match st.backend.post_json_raw("/api/export", &req) {
        Ok(v) => {
            let fname = v["filename"].as_str().unwrap_or("export.xml").to_string();
            let content = resp_text(&v);
            let mut saved = Vec::new();
            match call_export_save(st, &fname, &content, &out_dir_c) {
                Ok(p) => saved.push(if p.is_empty() { fname.clone() } else { p }),
                Err(e) => {
                    st.export_error = Some(e.clone());
                    st.toast(ToastLevel::Error, &format!("保存 XML 失败：{e}"));
                    return;
                }
            }
            let mut srt_content: Option<String> = None;
            if loc.srt {
                match st.backend.post_json_raw("/api/export", &build_srt_body(&doc)) {
                    Ok(sv) => {
                        let sname = sv["filename"].as_str().unwrap_or("subtitle.srt").to_string();
                        let text = resp_text(&sv);
                        match call_export_save(st, &sname, &text, &out_dir_c) {
                            Ok(p) => saved.push(if p.is_empty() { sname.clone() } else { p }),
                            Err(e) => { st.export_error = Some(e); return; }
                        }
                        srt_content = Some(text);
                    }
                    Err(e) => { st.export_error = Some(format!("SRT 导出失败：{}", e.message())); return; }
                }
            }
            // 收集素材到 PR 交接（服务端重写 XML 指向副本；离线/旧服务端会如实报错）
            if loc.pr_collect {
                let mut payload = json!({ "action": "collect", "name": fname, "xml": content, "images": {} });
                if let Some(srt) = &srt_content { payload["srt"] = json!(srt); }
                match st.backend.post_json_raw("/api/pr/handoff", &payload) {
                    Ok(rv) => {
                        let path = rv["path"].as_str().unwrap_or("");
                        let files = rv["files"].as_u64().unwrap_or(0);
                        if !path.is_empty() { saved.push(path.to_string()); }
                        loc.pr_report = format!("PR 交接完成：收集 {} 份素材 · {}", files, path);
                    }
                    Err(e) => {
                        st.export_error = Some(format!("PR 交接收集失败：{}", e.message()));
                        st.toast(ToastLevel::Error, &format!("PR 交接收集失败：{}", e.message()));
                        return;
                    }
                }
            }
            st.export_error = None;
            st.export_last = Some(mw_ui_core::backend::ExportResult {
                filename: fname.clone(), mime: "application/xml".into(), bytes: content.len(), content,
            });
            st.toast(ToastLevel::Success, &format!("已导出并保存：{}", saved.join(" · ")));
        }
        Err(e) => {
            st.export_error = Some(e.message());
            st.toast(ToastLevel::Error, &format!("导出失败：{}", e.message()));
        }
    }
}

/// 只检查 PR XML 涉及的素材（不落盘）：请求 XML 后调 `/api/pr/handoff {action:"check"}`，
/// 报告素材数 / 缺失 / 重名，对齐 Web 导出弹窗「只检查素材」。
pub fn check_pr_materials(st: &mut AppState, loc: &mut ExportLocal) {
    let Some(doc) = st.doc_raw.clone() else {
        st.toast(ToastLevel::Warn, "请先打开或新建工程");
        return;
    };
    if selected_track_keys(&loc.tracks).is_empty() {
        st.export_error = Some("请至少勾选一个轨道".into());
        return;
    }
    let ep = st.episode.clone().unwrap_or_default();
    let proj = st.project_name.clone().unwrap_or_default();
    let src = doc.get("source").and_then(|s| s.as_str()).map(str::to_string);
    let mut req = build_xml_export_body(&doc, &loc.tracks, loc.srt, "", &ep, &proj, src.as_deref());
    req["forceSplitClip"] = json!(loc.force_split);
    let content = match st.backend.post_json_raw("/api/export", &req) {
        Ok(v) => resp_text(&v),
        Err(e) => {
            loc.pr_report = format!("素材检查失败：{}", e.message());
            st.export_error = Some(e.message());
            return;
        }
    };
    match st.backend.post_json_raw("/api/pr/handoff", &json!({ "action": "check", "xml": content })) {
        Ok(rv) => {
            let files = rv["files"].as_u64().unwrap_or(0);
            let text_count = rv["textCount"].as_u64().unwrap_or(0);
            let markers = rv["markers"].as_u64().unwrap_or(0);
            let missing: Vec<String> = rv["missing"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
            let dups: Vec<String> = rv["duplicates"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
            let mut report = format!("素材 {} 份 · 生成图 {} 张 · 标记 {} 个 · 缺失/未授权 {} 项 · 重名 {} 项", files, text_count, markers, missing.len(), dups.len());
            if let Some(m) = missing.first() { report.push_str(&format!(" · 找不到：{}", m)); }
            if let Some(d) = dups.first() { report.push_str(&format!(" · 重名：{}", d)); }
            loc.pr_report = report.clone();
            st.export_error = None;
            if missing.is_empty() {
                st.toast(ToastLevel::Success, &format!("素材检查通过：{}", report));
            } else {
                st.toast(ToastLevel::Warn, &format!("素材检查：{}", report));
            }
        }
        Err(e) => {
            loc.pr_report = format!("素材检查失败：{}", e.message());
            st.export_error = Some(e.message());
        }
    }
}

/// 其他格式真实导出（video 走开始出片按钮；rgpj 落盘；pack 调 `/api/project/pack`；json 走 `/api/export` 并可选落盘）。
pub fn run_other_export(st: &mut AppState, loc: &mut ExportLocal) {
    let Some(doc) = st.doc_raw.clone() else {
        st.toast(ToastLevel::Warn, "请先打开或新建工程");
        return;
    };
    match st.export_format {
        ExportFormat::Xml => run_xml_export(st, loc),
        ExportFormat::Pack => {
            match st.backend.post_json_raw("/api/project/pack", &build_pack_body(&doc)) {
                Ok(v) => {
                    let path = v["path"].as_str().unwrap_or("").to_string();
                    st.export_error = None;
                    st.toast(ToastLevel::Success, &format!("便携工程包已生成：{path}"));
                }
                Err(e) => { st.export_error = Some(e.message()); }
            }
        }
        ExportFormat::Rgpj | ExportFormat::Json => {
            st.export_selected(st.export_format);
            if loc.save_out {
                if let Some(res) = st.export_last.clone().filter(|_| st.export_error.is_none()) {
                    let out_d = st.export_path.clone();
                    match call_export_save(st, &res.filename, &res.content, &out_d) {
                        Ok(p) if !p.is_empty() => { st.toast(ToastLevel::Success, &format!("已保存到 {p}")); }
                        Ok(_) => {}
                        Err(e) => st.export_error = Some(e),
                    }
                }
            }
        }
        ExportFormat::Video => start_movie(st, loc),
    }
}

fn load_doc_for_episode(st: &mut AppState, ep: &str) -> Result<(Value, String), String> {
    let cur = st.episode.clone();
    if cur.as_deref() == Some(ep) || st.episodes.is_empty() || ep == "当前剧本" {
        return st.doc_raw.clone().map(|d| (d, cur.unwrap_or_else(|| ep.to_string())))
            .ok_or_else(|| "请先打开或新建工程".to_string());
    }
    let name = st.project_name.clone().ok_or_else(|| format!("无法读取剧本「{ep}」：缺少工程名"))?;
    let p = st.backend.load_project_episode(&name, ep).map_err(|e| format!("读取剧本「{ep}」失败：{}", e.message()))?;
    Ok((p.doc, p.episode.unwrap_or_else(|| ep.to_string())))
}

fn start_movie_episode(st: &mut AppState, loc: &mut ExportLocal, ep: &str) -> Result<(), String> {
    let (doc, label) = load_doc_for_episode(st, ep)?;
    let width = if loc.width_idx == 1 { 1920 } else { 1280 };
    let is_cur = st.episodes.is_empty() || st.episode.as_deref() == Some(ep) || ep == "当前剧本";
    let total = if is_cur { st.duration_frames() as i64 } else { 0 };
    let project = st.project_name.clone().unwrap_or_else(|| "未命名工程".into());
    let req = build_movie_start_request(loc, &doc, width, &st.export_path, &label, &project, &stamp_now(), st.playhead_frame as i64, total);
    let v = st.backend.post_json_raw("/api/movie", &req).map_err(|e| e.message())?;
    let job = v.get("job").cloned().unwrap_or(v);
    let id = job["id"].as_str().unwrap_or("").to_string();
    loc.job_err = None;
    loc.job = Some(job);
    loc.job_id = id;
    loc.next_poll = now_secs() + 0.5;
    loc.movie_result_recorded = false;
    loc.movie_active_ep = label;
    Ok(())
}

fn movie_episode_choices(st: &AppState, loc: &ExportLocal) -> Vec<String> {
    let mut eps: Vec<String> = loc.movie_eps.iter()
        .filter(|e| st.episodes.is_empty() || st.episodes.contains(e))
        .cloned()
        .collect();
    if st.episodes.is_empty() {
        eps.retain(|e| e == "当前剧本" || st.episode.as_deref() == Some(e.as_str()));
    }
    if eps.is_empty() {
        if let Some(cur) = &st.episode { eps.push(cur.clone()); }
        else if !st.episodes.is_empty() { eps.push(st.episodes[0].clone()); }
    }
    if eps.is_empty() { eps.push("当前剧本".into()); }
    if loc.movie_fmt == 3 { eps.truncate(1); }
    eps
}

/// 导出路径校验：留空允许（默认工程目录），填写时必须为完整绝对路径（对齐 Web movie-export.js）。
pub fn valid_out_dir(d: &str) -> bool {
    let t = d.trim();
    if t.is_empty() {
        return true;
    }
    let b = t.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/'))
        || t.starts_with("\\\\")
        || t.starts_with("//")
        || t.starts_with('/')
}

pub fn start_movie(st: &mut AppState, loc: &mut ExportLocal) {
    if st.backend.kind() != "http" {
        loc.job_err = Some("离线模式无法出片，请连接 moworkshop-server".into());
        st.toast(ToastLevel::Warn, "离线模式无法出片，请连接 moworkshop-server");
        return;
    }
    if !valid_out_dir(&st.export_path) {
        loc.job_err = Some("导出路径要填完整绝对路径，例如 D:\\导出；留空则导出到项目目录".into());
        st.toast(ToastLevel::Warn, "导出路径要填完整绝对路径，例如 D:\\导出；留空则导出到项目目录");
        return;
    }
    let Some(_doc) = st.doc_raw.clone() else {
        st.toast(ToastLevel::Warn, "请先打开或新建工程");
        return;
    };
    if !loc.movie_eps_inited {
        loc.movie_eps = st.episode.clone().into_iter().collect();
        if loc.movie_eps.is_empty() { loc.movie_eps = st.episodes.iter().take(1).cloned().collect(); }
        loc.movie_eps_inited = true;
    }
    let eps = movie_episode_choices(st, loc);
    if eps.is_empty() {
        st.toast(ToastLevel::Warn, "请至少勾选一个要导出的剧本");
        return;
    }
    let crf_txt = loc.movie_crf.trim();
    if loc.movie_fmt != 3 && !crf_txt.is_empty() && !crf_txt.parse::<i64>().map(|v| (0..=51).contains(&v)).unwrap_or(false) {
        loc.job_err = Some("请检查出片质量 CRF 的范围（0–51 的整数）".into());
        st.toast(ToastLevel::Warn, "请检查出片质量 CRF 的范围（0–51 的整数）");
        return;
    }
    loc.movie_results.clear();
    loc.movie_queue.clear();
    loc.movie_total = eps.len();
    loc.movie_index = 0;
    loc.movie_result_recorded = false;
    let first = eps[0].clone();
    loc.movie_queue = eps[1..].to_vec();
    match start_movie_episode(st, loc, &first) {
        Ok(_) => {
            let msg = if loc.movie_total > 1 {
                format!("已开始导出 {} 个剧本（服务端渲染）", loc.movie_total)
            } else {
                "已开始整集出片（服务端渲染）".to_string()
            };
            st.toast(ToastLevel::Info, &msg);
        }
        Err(e) => {
            loc.job_err = Some(e.clone());
            st.toast(ToastLevel::Error, &e);
        }
    }
}

fn now_secs() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// 每帧调用：每 0.5s 轮询 `/api/movie` status；多剧本导出在上一集 terminal 后自动启动下一集。
pub fn tick_movie(st: &mut AppState, loc: &mut ExportLocal) {
    if loc.job_id.is_empty() { return; }
    let terminal = loc.job.as_ref().and_then(|j| j["terminal"].as_bool()).unwrap_or(true);
    if !terminal {
        let now = now_secs();
        if now < loc.next_poll { return; }
        loc.next_poll = now + 0.5;
        let req = build_movie_request("status", None, Some(&loc.job_id), 1280, true, "", false, "");
        match st.backend.post_json_raw("/api/movie", &req) {
            Ok(v) => { loc.job = Some(v.get("job").cloned().unwrap_or(v)); loc.job_err = None; }
            Err(e) => { loc.job_err = Some(e.message()); }
        }
        return;
    }
    // 当前集结束：记录结果一次
    if !loc.movie_result_recorded {
        loc.movie_result_recorded = true;
        let job = loc.job.clone().unwrap_or(Value::Null);
        let paths: Vec<String> = ["colorPath", "alphaPath", "path", "subtitle"].iter()
            .filter_map(|k| job.get(*k).and_then(Value::as_str))
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        let ok = job["generated"].as_bool().unwrap_or(false) || !paths.is_empty();
        let label = if loc.movie_active_ep.is_empty() { "当前剧本".to_string() } else { loc.movie_active_ep.clone() };
        if ok {
            if !paths.is_empty() { loc.movie_results.push(format!("{}：{}", label, paths.join(" · "))); }
        } else {
            let msg = job["message"].as_str().filter(|s| !s.is_empty()).unwrap_or("未生成文件").to_string();
            loc.movie_results.push(format!("{}：失败 {}", label, msg));
            loc.job_err = Some(format!("{}：{}", label, msg));
        }
    }
    // 还有排队的剧本：依次发起下一集（失败的跳过继续下一集）
    if !loc.movie_queue.is_empty() {
        loc.job_id.clear();
        while !loc.movie_queue.is_empty() {
            let next = loc.movie_queue.remove(0);
            loc.movie_index = loc.movie_index.saturating_add(1);
            match start_movie_episode(st, loc, &next) {
                Ok(_) => break,
                Err(e) => {
                    loc.job_err = Some(e.clone());
                    loc.movie_results.push(format!("{next}：失败 {e}"));
                }
            }
        }
    }
}

pub fn cancel_movie(st: &mut AppState, loc: &mut ExportLocal) {
    loc.movie_queue.clear();
    if loc.job_id.is_empty() { return; }
    let req = build_movie_request("cancel", None, Some(&loc.job_id), 1280, true, "", false, "");
    match st.backend.post_json_raw("/api/movie", &req) {
        Ok(v) => { loc.job = Some(v.get("job").cloned().unwrap_or(v)); }
        Err(e) => { loc.job_err = Some(e.message()); }
    }
}

/// 批量导出所选剧集：逐集读取 doc，按当前格式真实调用后端导出/出片计划，汇总结果，不伪造进度。
pub fn run_batch_export(st: &mut AppState, loc: &mut ExportLocal) {
    let Some(cur) = st.episode.clone() else {
        st.toast(ToastLevel::Warn, "当前工程没有剧集信息");
        return;
    };
    let targets: Vec<String> = st.episodes.iter().filter(|e| loc.batch_sel.contains(e)).cloned().collect();
    if targets.is_empty() {
        st.toast(ToastLevel::Warn, "请先勾选要导出的剧集");
        return;
    }
    loc.batch_log.clear();
    let cur_doc = st.doc_raw.clone();
    for ep in &targets {
        let doc_res = if ep == &cur { Ok(cur_doc.clone().unwrap_or(Value::Null)) } else {
            match st.project_name.as_deref() {
                Some(name) => st.backend.load_project_episode(name, ep).map(|p| p.doc).map_err(|e| e.message()),
                None => Err("缺少工程名".into()),
            }
        };
        match doc_res {
            Ok(doc) => match st.export_format {
                ExportFormat::Xml => {
                    let mut req = build_xml_export_body(&doc, &loc.tracks, loc.srt, &st.export_path, ep, st.project_name.as_deref().unwrap_or(""), None);
                    req["forceSplitClip"] = json!(loc.force_split);
                    match st.backend.post_json_raw("/api/export", &req) {
                        Ok(v) => {
                            let fname = v["filename"].as_str().unwrap_or("export.xml");
                            let out_d = st.export_path.clone();
                            match call_export_save(st, fname, &resp_text(&v), &out_d) {
                                Ok(p) => loc.batch_log.push(format!("{ep}：XML 已保存 {}", if p.is_empty() { fname.into() } else { p })),
                                Err(e) => loc.batch_log.push(format!("{ep}：XML 保存失败 {e}")),
                            }
                        }
                        Err(e) => loc.batch_log.push(format!("{ep}：导出失败 {}", e.message())),
                    }
                }
                _ => match st.backend.export(&doc, st.export_format.id()) {
                    Ok(r) => loc.batch_log.push(format!("{ep}：已生成 {}（{} 字节）", r.filename, r.bytes)),
                    Err(e) => loc.batch_log.push(format!("{ep}：失败 {}", e.message())),
                },
            },
            Err(e) => loc.batch_log.push(format!("{ep}：读取剧集失败 {e}")),
        }
    }
    st.toast(ToastLevel::Info, &format!("批量导出完成：处理 {} 集", targets.len()));
}

/// 绘制导出路径以下的增强区块（XML 轨道 / 批量多集 / 整集出片 / 结果框），返回更新后的 y。
pub fn draw_sections(ui: &mut Ui, st: &mut AppState, t: &Tokens, loc: &mut ExportLocal, x0: f32, mut y: f32, cw: f32) -> f32 {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    if st.export_format == ExportFormat::Xml {
        if widgets::checkbox(ui, t, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(190.0, 22.0)), "exp-xml-srt", loc.srt, "同时导出字幕 SRT").clicked() { loc.srt = !loc.srt; }
        if widgets::checkbox(ui, t, Rect::from_min_size(Pos2::new(x0 + 200.0, y), Vec2::new(230.0, 22.0)), "exp-xml-split", loc.force_split, "小节断点强制切分片段").clicked() { loc.force_split = !loc.force_split; }
        if widgets::button_ex(ui, "exp-trk-all", Rect::from_min_size(Pos2::new(x0 + 436.0, y - 1.0), Vec2::new(48.0, 22.0)), "全选", BtnStyle::Ghost, t, true, Some(t.f(1))).clicked() { loc.tracks = [true; 8]; }
        if widgets::button_ex(ui, "exp-trk-none", Rect::from_min_size(Pos2::new(x0 + 488.0, y - 1.0), Vec2::new(48.0, 22.0)), "清空", BtnStyle::Ghost, t, true, Some(t.f(1))).clicked() { loc.tracks = [false; 8]; }
        if widgets::checkbox(ui, t, Rect::from_min_size(Pos2::new(x0 + 544.0, y), Vec2::new(150.0, 22.0)), "exp-pr-collect", loc.pr_collect, "收集素材到 PR交接").clicked() { loc.pr_collect = !loc.pr_collect; }
        if widgets::button_ex(ui, "exp-pr-check", Rect::from_min_size(Pos2::new(x0 + cw - 78.0, y - 1.0), Vec2::new(78.0, 22.0)), "检查素材", BtnStyle::Ghost, t, st.has_project(), Some(t.f(1))).clicked() { check_pr_materials(st, loc); }
        y += 26.0;
        let colw = (cw - 12.0) / 4.0;
        for (i, (_, label)) in XML_TRACKS.iter().enumerate() {
            let col = i % 4;
            let row = i / 4;
            let r = Rect::from_min_size(Pos2::new(x0 + col as f32 * colw, y + row as f32 * 24.0), Vec2::new(colw - 6.0, 22.0));
            if widgets::checkbox(ui, t, r, ("exp-trk", i), loc.tracks[i], label).clicked() { loc.tracks[i] = !loc.tracks[i]; }
        }
        y += 54.0;
        if !loc.pr_report.is_empty() {
            widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 18.0)), &loc.pr_report, t.f(1), t.fg3, Align2::LEFT_CENTER);
            y += 18.0;
        }
    }

    if st.episodes.len() > 1 {
        if !loc.batch_inited {
            loc.batch_sel = st.episode.clone().into_iter().collect();
            loc.batch_inited = true;
        }
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw - 160.0, 22.0)), &format!("批量导出所选剧集（共 {} 集）", st.episodes.len()), t.f(2), t.fg2, Align2::LEFT_CENTER);
        if widgets::button(ui, "exp-batch-go", Rect::from_min_size(Pos2::new(x0 + cw - 150.0, y - 2.0), Vec2::new(150.0, 25.0)), "批量导出所选剧集", BtnStyle::Secondary, t, st.has_project()).clicked() {
            run_batch_export(st, loc);
        }
        y += 26.0;
        let mut bx = x0;
        for (i, ep) in st.episodes.iter().enumerate() {
            let checked = loc.batch_sel.contains(ep);
            let w = widgets::text_width(ui, ep, t.f(1)) + 34.0;
            if bx + w > x0 + cw { bx = x0; y += 24.0; }
            let r = Rect::from_min_size(Pos2::new(bx, y), Vec2::new(w, 22.0));
            if widgets::checkbox(ui, t, r, ("exp-bep", i), checked, ep).clicked() {
                if checked { loc.batch_sel.retain(|s| s != ep); } else { loc.batch_sel.push(ep.clone()); }
            }
            bx += w + 8.0;
        }
        y += 26.0;
        for line in loc.batch_log.iter().rev().take(2).rev() {
            widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 18.0)), line, t.f(1), t.fg3, Align2::LEFT_CENTER);
            y += 18.0;
        }
        y += 4.0;
    }

    // 整集出片区块（服务端渲染：MP4 / 黑白蒙版 / 音频混音轨 / 单帧 PNG；支持多剧本顺序出片）
    if !loc.movie_eps_inited {
        loc.movie_eps = st.episode.clone().into_iter().collect();
        if loc.movie_eps.is_empty() {
            loc.movie_eps = st.episodes.iter().take(1).cloned().collect();
        }
        loc.movie_eps_inited = true;
    }
    let fmt_idx = loc.movie_fmt.min(MOVIE_FORMATS.len() - 1);
    let fmt = MOVIE_FORMATS[fmt_idx].0;
    let is_video_fmt = fmt == "mp4" || fmt == "matte";
    let transparent = fmt == "matte" || (fmt == "mp4" && loc.movie_alpha_exp);
    let ep_row = st.episodes.len() > 1;
    let opt_row = is_video_fmt;
    let extra_rows = (if ep_row { 1 } else { 0 }) + (if opt_row { 1 } else { 0 });
    let block_h = 112.0 + extra_rows as f32 * 26.0;
    p.rect_filled(Rect::from_min_max(Pos2::new(x0 - 8.0, y - 2.0), Pos2::new(x0 + cw + 8.0, y + block_h)), 4.0, t.bg_sunken);
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(160.0, 24.0)), "整集出片（服务端渲染）", t.f(2), t.fg1, Align2::LEFT_CENTER);
    // 出片方式循环按钮
    let fmt_short = ["MP4 · H.264 成片", "原视频 + 黑白蒙版", "音频 · 独立混音轨", "PNG · 单帧"];
    let fmt_r = Rect::from_min_size(Pos2::new(x0 + 164.0, y + 1.0), Vec2::new(188.0, 22.0));
    if widgets::button_ex(ui, "exp-mv-fmt", fmt_r, fmt_short[fmt_idx], BtnStyle::Chip, t, true, Some(t.f(1))).on_hover_text("切换出片方式：MP4 / 原视频+黑白蒙版 / 音频混音轨 / 单帧 PNG").clicked() {
        loc.movie_fmt = (fmt_idx + 1) % MOVIE_FORMATS.len();
    }
    // 分辨率（音频/单帧时禁用但仍显示）
    let seg_r = Rect::from_min_size(Pos2::new(x0 + 358.0, y + 1.0), Vec2::new(116.0, 22.0));
    if let Some(i) = widgets::segmented(ui, t, seg_r, "exp-mv-w", &[("1280p", loc.width_idx == 0), ("1920p", loc.width_idx == 1)], t.f(1)) { loc.width_idx = i; }
    if is_video_fmt {
        let ren_txt = if loc.movie_renderer == 1 { "高级编码" } else { "极速 H.264" };
        let ren_r = Rect::from_min_size(Pos2::new(x0 + 480.0, y + 1.0), Vec2::new(92.0, 22.0));
        if widgets::button_ex(ui, "exp-mv-renderer", ren_r, ren_txt, BtnStyle::Chip, t, true, Some(t.f(1))).on_hover_text("导出档位：极速 H.264（自动 GPU）/ 高级编码（H.265 / 无损管道）").clicked() {
            loc.movie_renderer = (loc.movie_renderer + 1) % 2;
        }
        let crf_r = Rect::from_min_size(Pos2::new(x0 + 578.0, y + 1.0), Vec2::new(54.0, 22.0));
        widgets::text_input(ui, t, crf_r, "exp-mv-crf", &mut loc.movie_crf, "CRF");
        if widgets::checkbox(ui, t, Rect::from_min_size(Pos2::new(x0 + 640.0, y + 1.0), Vec2::new(126.0, 22.0)), "exp-mv-gpu", loc.gpu, "GPU 加速").clicked() {
            loc.gpu = !loc.gpu;
        }
    } else if fmt == "audio" {
        let af_txt = if loc.movie_audio_fmt == 1 { "音频 WAV" } else { "音频 MP3" };
        let af_r = Rect::from_min_size(Pos2::new(x0 + 480.0, y + 1.0), Vec2::new(96.0, 22.0));
        if widgets::button_ex(ui, "exp-mv-afmt", af_r, af_txt, BtnStyle::Chip, t, true, Some(t.f(1))).on_hover_text("音频格式：MP3 (256kbps) / WAV (PCM 16-bit)").clicked() {
            loc.movie_audio_fmt = (loc.movie_audio_fmt + 1) % 2;
        }
    } else {
        widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(x0 + 480.0, y + 1.0), Vec2::new(200.0, 22.0)), "当前帧导出为 PNG", t.f(1), t.fg3, Align2::LEFT_CENTER);
    }
    y += 28.0;

    // 多剧本勾选行
    if ep_row {
        let mut ex = x0;
        let limit = x0 + cw - 108.0;
        for (i, ep) in st.episodes.iter().enumerate() {
            let w = (widgets::text_width(ui, ep, t.f(1)) + 28.0).max(48.0);
            if ex + w > limit { break; }
            let r = Rect::from_min_size(Pos2::new(ex, y), Vec2::new(w, 22.0));
            let checked = if fmt == "png" {
                st.episode.as_deref() == Some(ep.as_str()) || st.episodes.len() <= 1
            } else {
                loc.movie_eps.contains(ep)
            };
            if widgets::checkbox(ui, t, r, ("exp-mv-ep", i), checked, ep).clicked() && fmt != "png" {
                if checked { loc.movie_eps.retain(|s| s != ep); } else { loc.movie_eps.push(ep.clone()); }
            }
            ex += w + 6.0;
        }
        if fmt != "png" {
            if widgets::button_ex(ui, "exp-mv-ep-all", Rect::from_min_size(Pos2::new(x0 + cw - 100.0, y), Vec2::new(46.0, 22.0)), "全选", BtnStyle::Ghost, t, true, Some(t.f(1))).clicked() {
                loc.movie_eps = st.episodes.clone();
            }
            if widgets::button_ex(ui, "exp-mv-ep-none", Rect::from_min_size(Pos2::new(x0 + cw - 50.0, y), Vec2::new(46.0, 22.0)), "清空", BtnStyle::Ghost, t, true, Some(t.f(1))).clicked() {
                loc.movie_eps.clear();
            }
        }
        y += 26.0;
    }
    // 视频选项行：内挂字幕 SRT / Alpha 蒙版 / 透明图层
    if opt_row {
        let mut cx = x0;
        if widgets::checkbox(ui, t, Rect::from_min_size(Pos2::new(cx, y), Vec2::new(84.0, 22.0)), "exp-mv-srt", loc.movie_srt, "字幕 SRT").clicked() {
            loc.movie_srt = !loc.movie_srt;
        }
        cx += 90.0;
        if fmt == "mp4" {
            if widgets::checkbox(ui, t, Rect::from_min_size(Pos2::new(cx, y), Vec2::new(112.0, 22.0)), "exp-mv-alpha", loc.movie_alpha_exp, "Alpha 蒙版").clicked() {
                loc.movie_alpha_exp = !loc.movie_alpha_exp;
            }
            cx += 118.0;
        }
        if transparent {
            let remaining = (x0 + cw - cx).max(40.0);
            let step = (remaining / MOVIE_LAYERS.len() as f32).max(52.0);
            for (i, (_key, label)) in MOVIE_LAYERS.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(cx + i as f32 * step, y), Vec2::new(step - 4.0, 22.0));
                if widgets::checkbox(ui, t, r, ("exp-mv-layer", i), loc.movie_layers[i], label).clicked() {
                    loc.movie_layers[i] = !loc.movie_layers[i];
                }
            }
        } else {
            widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(cx, y), Vec2::new(cw - (cx - x0), 22.0)), "勾选「Alpha 蒙版」或切到黑白蒙版后可勾选导出图层", t.f(1), t.fg3, Align2::LEFT_CENTER);
        }
        y += 26.0;
    }

    let online = st.backend.kind() == "http";
    let start_label = match fmt {
        "audio" => "开始导出音频",
        "png" => "导出单帧 PNG",
        _ => "开始出片",
    };
    if widgets::button(ui, "exp-mv-start", Rect::from_min_size(Pos2::new(x0, y), Vec2::new(126.0, 26.0)), start_label, BtnStyle::Primary, t, st.has_project() && online).clicked() {
        start_movie(st, loc);
    }
    let terminal = loc.job.as_ref().and_then(|j| j["terminal"].as_bool()).unwrap_or(true);
    let running = (!loc.job_id.is_empty() && !terminal) || !loc.movie_queue.is_empty();
    let cancel_enabled = running || !loc.job_id.is_empty();
    if widgets::button(ui, "exp-mv-cancel", Rect::from_min_size(Pos2::new(x0 + 134.0, y), Vec2::new(88.0, 26.0)), "取消出片", BtnStyle::Secondary, t, cancel_enabled).clicked() {
        cancel_movie(st, loc);
    }
    let phase = loc.job.as_ref().and_then(|j| j["phase"].as_str()).unwrap_or("尚未开始");
    let done = loc.job.as_ref().and_then(|j| j["done"].as_u64()).unwrap_or(0);
    let frames = loc.job.as_ref().and_then(|j| j["frames"].as_u64()).unwrap_or(0);
    let pct = (job_fraction(loc.job.as_ref().unwrap_or(&Value::Null)) * 100.0).round() as u32;
    let multi = loc.movie_total > 1;
    let prefix = if multi {
        format!("[{}/{}] {} · ", (loc.movie_index + 1).min(loc.movie_total), loc.movie_total,
            if loc.movie_active_ep.is_empty() { "当前剧本" } else { loc.movie_active_ep.as_str() })
    } else {
        String::new()
    };
    let status_line = if !online {
        "离线模式无法出片，请连接 moworkshop-server".to_string()
    } else if let Some(e) = &loc.job_err {
        format!("出片状态：{e}")
    } else if loc.job_id.is_empty() && loc.movie_queue.is_empty() {
        "编码器：极速 H.264（推荐 · 自动 GPU）· 编码回退 NVENC/QSV/AMF→软编码".to_string()
    } else {
        format!("{prefix}阶段 {phase} · {done}/{frames} 帧 · {pct}%{}", if running { "" } else { "（已结束）" })
    };
    widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(x0 + 232.0, y), Vec2::new(cw - 232.0, 26.0)), &status_line, t.f(1), if loc.job_err.is_some() || !online { t.danger_ink } else { t.fg2 }, Align2::LEFT_CENTER);
    y += 30.0;

    let track = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 8.0));
    p.rect_filled(track, 3.0, t.line1);
    let cur_frac = job_fraction(loc.job.as_ref().unwrap_or(&Value::Null));
    let frac = if multi {
        let base = loc.movie_index as f32 / loc.movie_total.max(1) as f32;
        (base + cur_frac / loc.movie_total.max(1) as f32).clamp(0.0, 1.0)
    } else {
        cur_frac
    };
    if frac > 0.0 {
        p.rect_filled(Rect::from_min_max(track.min, Pos2::new(track.left() + track.width() * frac, track.bottom())), 3.0, t.accent);
    }
    y += 12.0;
    if let Some(job) = &loc.job {
        let out = job["path"].as_str().filter(|s| !s.is_empty()).unwrap_or_else(|| job["directory"].as_str().unwrap_or(""));
        let msg = job["message"].as_str().unwrap_or("");
        let tail = if !out.is_empty() { format!("{}输出：{out}", prefix) } else if !msg.is_empty() { format!("{prefix}{msg}") } else { String::new() };
        widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 18.0)), &tail, t.f(1), if job["ok"] == json!(false) { t.danger_ink } else { t.ok_ink }, Align2::LEFT_CENTER);
    } else if !loc.movie_results.is_empty() {
        let tail = loc.movie_results.last().cloned().unwrap_or_default();
        widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 18.0)), &tail, t.f(1), t.ok_ink, Align2::LEFT_CENTER);
    }
    if running { ui.ctx().request_repaint_after(std::time::Duration::from_millis(200)); }
    y + 24.0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use mw_ui_core::state::AppState;

    #[test]
    fn build_xml_export_body_respects_track_selection() {
        let doc = json!({ "rgl": "a", "meta": { "name": "t" } });
        let mut sel = [false; 8];
        sel[0] = true;
        sel[5] = true;
        let b = build_xml_export_body(&doc, &sel, true, "E:/out", "第一集", "示例", Some("E:/p/main.rgpj"));
        assert_eq!(b["format"], "xml");
        assert_eq!(b["tracks"], json!(["bg", "bgm"]));
        assert_eq!(b["episodeName"], "第一集");
        assert_eq!(b["projectName"], "示例");
        assert_eq!(b["source"], "E:/p/main.rgpj");
        let all = selected_track_keys(&[true; 8]);
        assert_eq!(all.len(), 8);
        assert!(selected_track_keys(&[false; 8]).is_empty());
    }

    #[test]
    fn build_save_and_srt_and_pack_bodies() {
        let doc = json!({ "rgl": "x" });
        let sv = build_save_body("a.xml", "<x/>", "D:/导出目录");
        assert_eq!(sv["filename"], "a.xml");
        assert_eq!(sv["outDir"], "D:/导出目录");
        assert_eq!(sv["content"], "<x/>");
        let sv2 = build_save_body("a.srt", "1", "");
        assert!(sv2.get("outDir").is_none());
        assert_eq!(build_srt_body(&doc)["format"], "srt");
        assert_eq!(build_pack_body(&doc)["doc"]["rgl"], "x");
    }

    #[test]
    fn build_movie_requests_for_start_status_cancel() {
        let doc = json!({ "rgl": "hi" });
        let start = build_movie_request("start", Some(&doc), None, 1920, true, "E:/movies", true, "雪夜");
        assert_eq!(start["action"], "start");
        assert_eq!(start["options"]["width"], 1920);
        assert_eq!(start["options"]["hwaccels"], true);
        assert_eq!(start["options"]["format"], "mp4");
        assert_eq!(start["options"]["outDir"], "E:/movies");
        assert_eq!(start["options"]["srt"], true);
        let st = build_movie_request("status", None, Some("job-42"), 1280, false, "", false, "");
        assert_eq!(st, json!({ "action": "status", "id": "job-42" }));
        let cc = build_movie_request("cancel", None, Some("job-42"), 1280, false, "", false, "");
        assert_eq!(cc, json!({ "action": "cancel", "id": "job-42" }));
        assert!((job_fraction(&json!({"done": 50, "frames": 200})) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn offline_export_and_movie_fail_honestly_without_faking() {
        let cfg = mw_ui_core::config::NativeConfig::default();
        let mut st = AppState::bootstrap(&cfg, true);
        let mut loc = ExportLocal::default();
        assert_ne!(st.backend.kind(), "http");
        start_movie(&mut st, &mut loc);
        assert!(loc.job_id.is_empty(), "离线模式不得生成虚假 job id");
        assert!(loc.job_err.as_deref().unwrap_or("").contains("离线模式无法出片"));

        st.doc_raw = Some(json!({ "rgl": "你好", "media": "", "chars": "" }));
        loc.save_out = true;
        st.export_format = ExportFormat::Xml;
        run_other_export(&mut st, &mut loc);
        assert!(st.export_last.is_none(), "离线模式 XML 不得伪造导出成功");
        assert!(st.export_error.as_deref().unwrap_or("").contains("离线"), "离线失败原因需如实展示");
    }

    #[test]
    fn movie_start_request_supports_mat_audio_png_and_layers() {
        let doc = json!({ "rgl": "hi" });
        let mut loc = ExportLocal::default();
        // 默认 mp4：带 CRF / 字幕 / GPU / 项目名 / 时间戳 / 帧范围
        let req = build_movie_start_request(&loc, &doc, 1920, "D:/out", "第一集", "示例工程", "20270103-120000", 12, 150);
        assert_eq!(req["action"], "start");
        let o = &req["options"];
        assert_eq!(o["format"], "mp4");
        assert_eq!(o["renderer"], "echo");
        assert_eq!(o["width"], 1920);
        assert_eq!(o["crf"], 18);
        assert_eq!(o["end"], 150);
        assert_eq!(o["episodeName"], "第一集");
        assert_eq!(o["projectName"], "示例工程");
        assert_eq!(o["stamp"], "20270103-120000");
        assert_eq!(o["outDir"], "D:/out");
        assert!(o.get("layers").is_none());
        // 黑白蒙版 + Alpha 图层选择
        loc.movie_fmt = 1;
        loc.movie_layers[0] = true;
        loc.movie_layers[6] = false;
        let req = build_movie_start_request(&loc, &doc, 1280, "", "第一集", "示例工程", "", 0, 0);
        let o = &req["options"];
        assert_eq!(o["format"], "matte");
        assert_eq!(o["layers"]["bg"], true);
        assert_eq!(o["layers"]["fx"], false);
        assert_eq!(o["layers"]["am"], true);
        assert_eq!(o["alphaexp"], false);
        // 音频混音轨
        loc.movie_fmt = 2;
        loc.movie_audio_fmt = 1;
        let req = build_movie_start_request(&loc, &doc, 1280, "", "第一集", "示例工程", "", 0, 150);
        let o = &req["options"];
        assert_eq!(o["format"], "audio");
        assert_eq!(o["audioFormat"], "wav");
        assert_eq!(o["audio"], true);
        // 单帧 PNG：start 取当前帧
        loc.movie_fmt = 3;
        let req = build_movie_start_request(&loc, &doc, 1280, "", "第一集", "示例工程", "", 37, 150);
        let o = &req["options"];
        assert_eq!(o["format"], "png");
        assert_eq!(o["start"], 37);
        // 导出路径校验
        assert!(valid_out_dir(""));
        assert!(valid_out_dir("D:\\导出"));
        assert!(valid_out_dir("E:/out"));
        assert!(!valid_out_dir("相对目录"));
        assert_eq!(stamp_now().len(), 15, "YYYYMMDD-HHMMSS");
    }
}
