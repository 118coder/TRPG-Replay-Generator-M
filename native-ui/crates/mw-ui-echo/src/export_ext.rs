//! 导出弹窗真实增强：PR XML 8 轨 + SRT、整集出片 /api/movie 进度与取消、批量多集导出。
use egui::{Align2, Pos2, Rect, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, ExportFormat, ToastLevel};
use mw_ui_core::tokens::Tokens;
use serde_json::{json, Value};

use crate::widgets::{self, BtnStyle};

/// PR XML 8 个轨道分组：(key, 中文标签)，与 kernel `PREMIERE_TRACK_KEYS` 一致。
pub const XML_TRACKS: [(&str, &str); 8] = [
    ("bg", "背景"), ("am", "动态立绘"), ("ams", "常驻立绘"), ("bb", "气泡底图"),
    ("bb_tx", "气泡文字"), ("bgm", "音乐"), ("se", "音效"), ("voice", "配音"),
];

#[derive(Clone, Debug)]
pub struct ExportLocal {
    pub srt: bool,
    pub tracks: [bool; 8],
    pub force_split: bool,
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
}

impl Default for ExportLocal {
    fn default() -> Self {
        Self {
            srt: true, tracks: [true; 8], force_split: false, save_out: true,
            width_idx: 0, gpu: true, movie_srt: true,
            job_id: String::new(), job: None, job_err: None, next_poll: 0.0,
            batch_sel: Vec::new(), batch_inited: false, batch_log: Vec::new(),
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
            if loc.srt {
                match st.backend.post_json_raw("/api/export", &build_srt_body(&doc)) {
                    Ok(sv) => {
                        let sname = sv["filename"].as_str().unwrap_or("subtitle.srt");
                        match call_export_save(st, sname, &resp_text(&sv), &out_dir_c) {
                            Ok(p) => saved.push(if p.is_empty() { sname.to_string() } else { p }),
                            Err(e) => { st.export_error = Some(e); return; }
                        }
                    }
                    Err(e) => { st.export_error = Some(format!("SRT 导出失败：{}", e.message())); return; }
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

pub fn start_movie(st: &mut AppState, loc: &mut ExportLocal) {
    if st.backend.kind() != "http" {
        loc.job_err = Some("离线模式无法出片，请连接 moworkshop-server".into());
        st.toast(ToastLevel::Warn, "离线模式无法出片，请连接 moworkshop-server");
        return;
    }
    let Some(doc) = st.doc_raw.clone() else {
        st.toast(ToastLevel::Warn, "请先打开或新建工程");
        return;
    };
    let width = if loc.width_idx == 1 { 1920 } else { 1280 };
    let ep = st.episode.clone().unwrap_or_default();
    let req = build_movie_request("start", Some(&doc), None, width, loc.gpu, &st.export_path, loc.movie_srt, &ep);
    match st.backend.post_json_raw("/api/movie", &req) {
        Ok(v) => {
            let job = v.get("job").cloned().unwrap_or(v);
            let id = job["id"].as_str().unwrap_or("").to_string();
            loc.job_err = None;
            loc.job = Some(job);
            loc.job_id = id;
            loc.next_poll = now_secs() + 0.5;
            st.toast(ToastLevel::Info, "已开始整集出片（服务端渲染）");
        }
        Err(e) => { loc.job_err = Some(e.message()); }
    }
}

fn now_secs() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// 每帧调用：每 0.5s 轮询 `/api/movie` status。
pub fn tick_movie(st: &mut AppState, loc: &mut ExportLocal) {
    if loc.job_id.is_empty() { return; }
    let terminal = loc.job.as_ref().and_then(|j| j["terminal"].as_bool()).unwrap_or(true);
    if terminal { return; }
    let now = now_secs();
    if now < loc.next_poll { return; }
    loc.next_poll = now + 0.5;
    let req = build_movie_request("status", None, Some(&loc.job_id), 1280, true, "", false, "");
    match st.backend.post_json_raw("/api/movie", &req) {
        Ok(v) => { loc.job = Some(v.get("job").cloned().unwrap_or(v)); loc.job_err = None; }
        Err(e) => { loc.job_err = Some(e.message()); }
    }
}

pub fn cancel_movie(st: &mut AppState, loc: &mut ExportLocal) {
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
        y += 26.0;
        let colw = (cw - 12.0) / 4.0;
        for (i, (_, label)) in XML_TRACKS.iter().enumerate() {
            let col = i % 4;
            let row = i / 4;
            let r = Rect::from_min_size(Pos2::new(x0 + col as f32 * colw, y + row as f32 * 24.0), Vec2::new(colw - 6.0, 22.0));
            if widgets::checkbox(ui, t, r, ("exp-trk", i), loc.tracks[i], label).clicked() { loc.tracks[i] = !loc.tracks[i]; }
        }
        y += 54.0;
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

    // 整集出片区块（服务端渲染）
    p.rect_filled(Rect::from_min_max(Pos2::new(x0 - 8.0, y - 2.0), Pos2::new(x0 + cw + 8.0, y + 112.0)), 4.0, t.bg_sunken);
    widgets::draw_bold(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(300.0, 24.0)), "整集出片（MP4 · 服务端渲染）", t.f(2), t.fg1, Align2::LEFT_CENTER);
    let seg_r = Rect::from_min_size(Pos2::new(x0 + 250.0, y + 1.0), Vec2::new(128.0, 22.0));
    if let Some(i) = widgets::segmented(ui, t, seg_r, "exp-mv-w", &[("1280p", loc.width_idx == 0), ("1920p", loc.width_idx == 1)], t.f(1)) { loc.width_idx = i; }
    if widgets::checkbox(ui, t, Rect::from_min_size(Pos2::new(x0 + 388.0, y + 1.0), Vec2::new(190.0, 22.0)), "exp-mv-gpu", loc.gpu, "极速 H.264（GPU）").clicked() { loc.gpu = !loc.gpu; }
    if widgets::checkbox(ui, t, Rect::from_min_size(Pos2::new(x0 + 584.0, y + 1.0), Vec2::new(140.0, 22.0)), "exp-mv-srt", loc.movie_srt, "内挂字幕 SRT").clicked() { loc.movie_srt = !loc.movie_srt; }
    y += 28.0;

    let online = st.backend.kind() == "http";
    if widgets::button(ui, "exp-mv-start", Rect::from_min_size(Pos2::new(x0, y), Vec2::new(126.0, 26.0)), "开始出片 MP4", BtnStyle::Primary, t, st.has_project() && online).clicked() {
        start_movie(st, loc);
    }
    let running = !loc.job_id.is_empty() && !loc.job.as_ref().and_then(|j| j["terminal"].as_bool()).unwrap_or(true);
    if widgets::button(ui, "exp-mv-cancel", Rect::from_min_size(Pos2::new(x0 + 134.0, y), Vec2::new(88.0, 26.0)), "取消出片", BtnStyle::Secondary, t, running).clicked() {
        cancel_movie(st, loc);
    }
    let phase = loc.job.as_ref().and_then(|j| j["phase"].as_str()).unwrap_or("尚未开始");
    let done = loc.job.as_ref().and_then(|j| j["done"].as_u64()).unwrap_or(0);
    let frames = loc.job.as_ref().and_then(|j| j["frames"].as_u64()).unwrap_or(0);
    let pct = (job_fraction(loc.job.as_ref().unwrap_or(&Value::Null)) * 100.0).round() as u32;
    let status_line = if !online {
        "离线模式无法出片，请连接 moworkshop-server".to_string()
    } else if let Some(e) = &loc.job_err {
        format!("出片状态：{e}")
    } else if loc.job_id.is_empty() {
        "编码器：极速 H.264（推荐 · 自动 GPU）· 编码回退 NVENC/QSV/AMF→软编码".to_string()
    } else {
        format!("阶段 {phase} · {done}/{frames} 帧 · {pct}%{}", if running { "" } else { "（已结束）" })
    };
    widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(x0 + 232.0, y), Vec2::new(cw - 232.0, 26.0)), &status_line, t.f(1), if loc.job_err.is_some() || !online { t.danger_ink } else { t.fg2 }, Align2::LEFT_CENTER);
    y += 30.0;

    let track = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 8.0));
    p.rect_filled(track, 3.0, t.line1);
    let frac = job_fraction(loc.job.as_ref().unwrap_or(&Value::Null));
    if frac > 0.0 {
        p.rect_filled(Rect::from_min_max(track.min, Pos2::new(track.left() + track.width() * frac, track.bottom())), 3.0, t.accent);
    }
    y += 12.0;
    if let Some(job) = &loc.job {
        let out = job["path"].as_str().filter(|s| !s.is_empty()).unwrap_or_else(|| job["directory"].as_str().unwrap_or(""));
        let msg = job["message"].as_str().unwrap_or("");
        let tail = if !out.is_empty() { format!("输出：{out}") } else if !msg.is_empty() { msg.to_string() } else { String::new() };
        widgets::draw_text_fit(ui, clip, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(cw, 18.0)), &tail, t.f(1), if job["ok"] == json!(false) { t.danger_ink } else { t.ok_ink }, Align2::LEFT_CENTER);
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
}
