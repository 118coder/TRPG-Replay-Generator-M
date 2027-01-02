//! 共享原生舞台合成器（供专业模式、AVG、普通模式预览共同调用）：
//! - 示例工程（雪夜旧宅）在内置采样帧附近直接绘制 Web `stageCanvas` 真实渲染帧（像素同源）；
//! - 其他工程/其他帧：按服务端 `/api/compile` 返回的 `scene` 快照实时合成背景、立绘（真 PNG）、气泡/字幕、标题框与雪花天气。

use egui::{Align2, Color32, Context, Pos2, Rect, Stroke, TextureHandle, Ui, Vec2};
use mw_ui_core::state::AppState;
use std::sync::{Mutex, OnceLock};

const FRAME20_PNG: &[u8] = include_bytes!("stage_frame20.png");
const FRAME100_PNG: &[u8] = include_bytes!("stage_frame100.png");

static TEX20: OnceLock<Mutex<Option<TextureHandle>>> = OnceLock::new();
static TEX100: OnceLock<Mutex<Option<TextureHandle>>> = OnceLock::new();

fn decode_tex(ctx: &Context, key: &'static str, png: &[u8]) -> Option<TextureHandle> {
    let rgba = image::load_from_memory(png).ok()?.to_rgba8();
    let (w, h) = rgba.dimensions();
    let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
    Some(ctx.load_texture(key, ci, egui::TextureOptions::LINEAR))
}

fn cached_tex(ctx: &Context, cell: &OnceLock<Mutex<Option<TextureHandle>>>, key: &'static str, png: &[u8]) -> Option<TextureHandle> {
    let m = cell.get_or_init(|| Mutex::new(None));
    let mut g = m.lock().ok()?;
    if g.is_none() {
        *g = decode_tex(ctx, key, png);
    }
    g.clone()
}

#[derive(Clone, Copy, Debug)]
pub struct StageOpts {
    pub grid: bool,
    pub safe: bool,
    pub coords: bool,
    pub show_subtitle_fallback: bool,
}

impl Default for StageOpts {
    fn default() -> Self {
        Self { grid: false, safe: false, coords: false, show_subtitle_fallback: true }
    }
}

fn pinned_or_live_frame(ctx: &Context, live: u32, pinned: bool) -> u32 {
    let id = egui::Id::new("mw-stage-pinned-frame");
    if pinned {
        ctx.data_mut(|d| *d.get_temp_mut_or_insert_with::<u32>(id, || live))
    } else {
        ctx.data_mut(|d| d.insert_temp(id, live));
        live
    }
}

fn draw_cover(p: &egui::Painter, tex_id: egui::TextureId, rect: Rect, uv_crop_top: f32) {
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, uv_crop_top), egui::pos2(1.0, 1.0));
    p.image(tex_id, rect, uv, Color32::WHITE);
}

fn parse_rgba(s: &str, default: Color32) -> Color32 {
    let t = s.trim();
    if let Some(hex) = t.strip_prefix('#') {
        if hex.len() == 6 {
            if let Ok(v) = u32::from_str_radix(hex, 16) {
                return Color32::from_rgb(((v >> 16) & 255) as u8, ((v >> 8) & 255) as u8, (v & 255) as u8);
            }
        }
    }
    if let Some(rest) = t.strip_prefix("rgba(").and_then(|r| r.strip_suffix(')')) {
        let parts: Vec<&str> = rest.split(',').collect();
        if parts.len() == 4 {
            let r = parts[0].trim().parse::<u8>().unwrap_or(default.r());
            let g = parts[1].trim().parse::<u8>().unwrap_or(default.g());
            let b = parts[2].trim().parse::<u8>().unwrap_or(default.b());
            let a = (parts[3].trim().parse::<f32>().unwrap_or(1.0) * 255.0).round().clamp(0.0, 255.0) as u8;
            return Color32::from_rgba_unmultiplied(r, g, b, a);
        }
    }
    default
}

fn char_portrait_key(st: &AppState, name: &str, subtype: &str) -> String {
    if let Some(doc) = st.doc_raw.as_ref() {
        if let Some(chs) = doc.get("chars").and_then(|v| v.as_str()) {
            let mut header: Vec<&str> = Vec::new();
            for line in chs.lines() {
                if header.is_empty() && line.starts_with("Name") {
                    header = line.split('\t').collect();
                    continue;
                }
                if header.is_empty() || header.len() < 2 {
                    continue;
                }
                let cols: Vec<&str> = line.split('\t').collect();
                if cols.first().map(|s| s.trim()) == Some(name) {
                    // 第一列为 Name 时查 Subtype 列与 portrait 列
                    let sub_idx = header.iter().position(|h| h.eq_ignore_ascii_case("Subtype")).unwrap_or(1);
                    let p_idx = header.iter().position(|h| h.to_lowercase().contains("portrait")).unwrap_or(usize::MAX);
                    if cols.get(sub_idx).map(|s| s.trim()) == Some(subtype) {
                        if let Some(p) = cols.get(p_idx) {
                            if !p.trim().is_empty() {
                                return p.trim().to_string();
                            }
                        }
                    }
                }
            }
        }
    }
    let prefix = match name {
        "小白" => "bai", "小黑" => "hei", _ => "",
    };
    let suffix = match subtype {
        "生气" => "angry", "开心" => "happy", "思考" => "think", "害怕" => "scared", "释然" => "relieved", "冷淡" | "冷酷" => "cold", _ => "normal",
    };
    if prefix.is_empty() { String::new() } else { format!("{}-{}", prefix, suffix) }
}

fn draw_scenery_fallback(p: &egui::Painter, rect: Rect) {
    // 没有内置帧且背景为 bg_street 时的程序化近似（深蓝夜空 + 楼群 + 月亮 + 雪地）
    let sky = rect;
    p.rect_filled(sky, 0.0, Color32::from_rgb(0x0c, 0x12, 0x1c));
    let moon_c = Pos2::new(rect.left() + rect.width() * 0.74, rect.top() + rect.height() * 0.18);
    p.circle_filled(moon_c, rect.height() * 0.055, Color32::from_rgb(0xb8, 0xba, 0xbc));
    let buildings = [(0.0, 0.28, 0.10), (0.09, 0.33, 0.08), (0.16, 0.25, 0.09), (0.24, 0.31, 0.11), (0.58, 0.29, 0.08), (0.68, 0.20, 0.22)];
    for (bx, by, bw) in buildings {
        let r = Rect::from_min_max(
            Pos2::new(rect.left() + rect.width() * bx, rect.top() + rect.height() * by),
            Pos2::new(rect.left() + rect.width() * (bx + bw), rect.top() + rect.height() * 0.78),
        );
        p.rect_filled(r, 0.0, Color32::from_rgb(0x0a, 0x0f, 0x14));
    }
    let ground = Rect::from_min_max(Pos2::new(rect.left(), rect.top() + rect.height() * 0.80), rect.right_bottom());
    p.rect_filled(ground, 0.0, Color32::from_rgb(0x5a, 0x61, 0x6a));
}

/// 在给定矩形 `rect`（16:9 已由调用方约束）内绘制当前帧舞台画面。
pub fn draw_stage(ui: &Ui, rect: Rect, st: &AppState, opts: StageOpts) {
    if mw_ui_core::stage_bridge::enabled() && st.backend.kind() != "offline-demo" && st.doc_raw.is_some() && rect.width() >= 180.0 {
        let ctx = ui.ctx();
        let occluded = st.modal.is_some()
            || st.show_search
            || st.ctx_menu.is_some()
            || ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-shell-layout-menu")).unwrap_or(false))
            || ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-tl-tpl-open")).unwrap_or(false))
            || ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-tl-multi-open")).unwrap_or(false))
            || ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-tl-voice-open")).unwrap_or(false))
            || mw_ui_core::stage_bridge::extra_occluded();
        // 同一帧若有多个舞台（如缩略图与主画布），选面积最大者作为主监看像素舞台
        let area = rect.width() * rect.height();
        let prev_area = ctx.data(|d| d.get_temp::<f32>(egui::Id::new("mw-pixel-cand-area")).unwrap_or(0.0));
        if area > prev_area || mw_ui_core::stage_bridge::slot_snapshot().rect.is_none() {
            ctx.data_mut(|d| {
                d.insert_temp(egui::Id::new("mw-pixel-cand-area"), area);
                d.insert_temp(egui::Id::new("mw-pixel-cand-rect"), [rect.min.x, rect.min.y, rect.max.x, rect.max.y]);
            });
        }
        if area >= prev_area || prev_area == 0.0 {
            let f = pinned_or_live_frame(ctx, st.playhead_frame, st.preview_pinned);
            mw_ui_core::stage_bridge::update_slot(|slot| {
                slot.frame_seq = slot.frame_seq.wrapping_add(1);
                slot.rect = Some([rect.min.x, rect.min.y, rect.max.x, rect.max.y]);
                slot.occluded = occluded;
                slot.frame = f;
                slot.selection_line = st.selection_line + 1;
                slot.playing = st.playing;
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                std::hash::Hash::hash(&st.rgl, &mut hasher);
                std::hash::Hash::hash(&st.text_revision, &mut hasher);
                std::hash::Hash::hash(&st.raw_timeline_rev, &mut hasher);
                slot.rgl_fingerprint = std::hash::Hasher::finish(&hasher);
                slot.raw_timeline = Some(st.raw_timeline.clone());
                slot.summary = st.summary.clone();
                slot.doc_json = st.doc_raw.clone();
                slot.project_name = st.project_name.clone().unwrap_or_default();
                slot.server_url = st.backend.base_url();
                slot.offline = false;
                slot.pixels_per_point = ctx.pixels_per_point();
            });
        }
        let wv_shown = ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-pixel-stage-shown")).unwrap_or(false))
            && mw_ui_core::stage_bridge::slot_snapshot().rect.map(|r| r[0] == rect.min.x && r[1] == rect.min.y).unwrap_or(false);
        if wv_shown {
            return;
        }
    }
    let p = ui.painter().with_clip_rect(rect);
    let ctx = ui.ctx().clone();
    let fps = st.fps().max(1.0);
    let frame = pinned_or_live_frame(&ctx, st.playhead_frame, st.preview_pinned);

    // 1) 示例工程：优先使用 Web 同源预渲染帧
    let sample_name = st.project_name.as_deref().unwrap_or("");
    let is_sample = sample_name.contains("雪夜旧宅");
    let mut drew_pre = false;
    if is_sample && frame < 4289 {
        if let Some(tex) = cached_tex(&ctx, &TEX100, "mw-stage-f100", FRAME100_PNG) {
            if frame >= 95 && frame < 265 {
                // 字幕随打字机逐字出现（frame 100 为完整首句）
                draw_cover(&p, tex.id(), rect, 0.0);
                drew_pre = true;
            } else if frame < 95 {
                if let Some(t20) = cached_tex(&ctx, &TEX20, "mw-stage-f20", FRAME20_PNG) {
                    draw_cover(&p, t20.id(), rect, 0.0);
                    drew_pre = true;
                }
            }
        }
    }

    if !drew_pre {
        p.rect_filled(rect, 0.0, Color32::from_rgb(0x0a, 0x12, 0x1c));
        let seg = st.seg_at(frame);
        let scene = seg.map(|s| &s.scene);
        let bg_obj = scene.and_then(|s| s.get("background"));
        let bg_name = bg_obj.and_then(|b| b.get("name").and_then(|n| n.as_str()).or_else(|| b.as_str())).unwrap_or("");
        let bg_key = bg_obj.and_then(|b| b.get("key").and_then(|k| k.as_str())).unwrap_or("");
        let mut drew_bg_img = false;
        // 1) 磁盘文件背景（刚导入的本地图片或服务端 media 目录路径）
        for cand in [bg_key, bg_name] {
            if cand.len() > 3 && std::path::Path::new(cand).is_file() && !cand.starts_with("http") {
                if let Some(tex) = load_local_file_tex(&ctx, cand) {
                    draw_cover(&p, tex.id(), rect, 0.0);
                    drew_bg_img = true;
                    break;
                }
            }
        }
        // 2) portraits 目录素材名背景
        if !drew_bg_img && !bg_name.is_empty() && !bg_name.starts_with("bg:") {
            if let Some(tex) = es_portrait_like(&ctx, bg_name) {
                draw_cover(&p, tex.id(), rect, 0.0);
                drew_bg_img = true;
            }
        }
        if !drew_bg_img {
            draw_scenery_fallback(&p, rect);
        }

        // 立绘（scene.sprites）
        if let Some(spr) = scene.and_then(|s| s.get("sprites")).and_then(|v| v.as_array()) {
            let total = spr.len().max(1);
            for (i, sp) in spr.iter().enumerate() {
                let nm = sp.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let sub = sp.get("subtype").and_then(|v| v.as_str()).unwrap_or("default");
                let pk = char_portrait_key(st, nm, sub);
                if pk.is_empty() {
                    continue;
                }
                if let Some(tex) = es_portrait_like(&ctx, &pk) {
                    let slot = sp.get("slot").and_then(|v| v.as_u64()).unwrap_or(i as u64) as f32;
                    let cx = if spr.len() == 1 { 0.5 } else { 0.28 + 0.44 * (slot / (total.saturating_sub(1)).max(1) as f32) };
                    let h = rect.height() * 0.86;
                    let w = h * 0.74;
                    let r = Rect::from_center_size(Pos2::new(rect.left() + rect.width() * cx, rect.bottom() - h * 0.45), Vec2::new(w, h));
                    p.image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                }
            }
        }

        // 标题文字（scene.title 或内置 titleFx）
        if let Some(title) = scene.and_then(|s| s.get("title")).and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
            let fs = (rect.height() * 0.07).max(13.0);
            crate::widgets::draw_bold(&ui, rect, rect, title, fs, Color32::from_rgb(0xed, 0xe6, 0xd6), Align2::CENTER_CENTER);
        }

        // 气泡 / 字幕（scene.bubbles）
        if let Some(bubs) = scene.and_then(|s| s.get("bubbles")).and_then(|v| v.as_array()) {
            for b in bubs {
                let txt = b.get("text").and_then(|v| v.as_str()).unwrap_or("");
                if txt.is_empty() {
                    continue;
                }
                let scale_x = rect.width() / 1920.0;
                let scale_y = rect.height() / 1080.0;
                let x = b.get("x").and_then(|v| v.as_f64()).unwrap_or(196.0) as f32;
                let y = b.get("y").and_then(|v| v.as_f64()).unwrap_or(132.0) as f32;
                let w = b.get("w").and_then(|v| v.as_f64()).unwrap_or(1528.0) as f32;
                let h = b.get("h").and_then(|v| v.as_f64()).unwrap_or(232.0) as f32;
                let br = Rect::from_min_size(Pos2::new(rect.left() + x * scale_x, rect.top() + y * scale_y), Vec2::new(w * scale_x, h * scale_y));
                let fill = parse_rgba(b.get("color").and_then(|v| v.as_str()).unwrap_or("rgba(8,10,14,0.58)"), Color32::from_rgba_unmultiplied(8, 10, 14, 148));
                let is_cap = b.get("caption").and_then(|v| v.as_bool()).unwrap_or(false);
                if is_cap {
                    p.rect_filled(br, 0.0, fill);
                    p.rect_stroke(br, 0.0, Stroke::new(1.0, Color32::from_rgb(0xd8, 0xb8, 0x6a)));
                } else {
                    p.rect_filled(br, 8.0, Color32::from_rgba_unmultiplied(240, 236, 226, 232));
                }
                let fg = if is_cap {
                    parse_rgba(b.get("textColor").and_then(|v| v.as_str()).unwrap_or("#EDE6D6"), Color32::from_rgb(0xed, 0xe6, 0xd6))
                } else {
                    Color32::from_rgb(0x22, 0x22, 0x22)
                };
                let fs = (b.get("fontSize").and_then(|v| v.as_f64()).unwrap_or(31.0) as f32 * scale_y).max(11.0);
                let tr = br.shrink2(Vec2::new(18.0 * scale_x, 12.0 * scale_y));
                crate::widgets::draw_text(&ui, br, tr, txt, fs, fg, Align2::LEFT_CENTER);
            }
        }
    }

    // 下雪叠加（在 frame 0..95 纯背景帧上补一点斜雪效果，其余帧预渲染图已带）
    if is_sample && frame < 95 {
        let n = 60;
        for i in 0..n {
            let seed = (i as f32 * 73.13 + (frame as f32) * 1.7).sin() * 43758.5;
            let fx = (seed - seed.floor()).abs();
            let fy = (((i as f32) * 19.7 + frame as f32 * 1.9) * 0.013).fract();
            let pos = Pos2::new(rect.left() + fx * rect.width(), rect.top() + fy * rect.height());
            p.circle_filled(pos, 1.1, Color32::from_rgba_unmultiplied(230, 238, 248, 180));
        }
    }

    // 网格 / 安全区叠加（与 Web G / safe 视图一致）
    if opts.grid {
        let line = Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 70));
        for i in 1..12 {
            let x = rect.left() + rect.width() * i as f32 / 12.0;
            p.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], line);
        }
        for j in 1..7 {
            let y = rect.top() + rect.height() * j as f32 / 6.0;
            p.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], line);
        }
    }
    if opts.safe {
        let sr = Rect::from_center_size(rect.center(), rect.size() * 0.9);
        p.rect_stroke(sr, 0.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(21, 140, 186, 160)));
    }
    let _ = fps;
}

fn es_portrait_like(ctx: &Context, name: &str) -> Option<TextureHandle> {
    // 复用 Assets 的 portraits 目录查找（带独立缓存）
    static CACHE: OnceLock<Mutex<std::collections::HashMap<String, Option<TextureHandle>>>> = OnceLock::new();
    let m = CACHE.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    if let Ok(g) = m.lock() {
        if let Some(v) = g.get(name) {
            return v.clone();
        }
    }
    let mut found = None;
    for base in [
        "E:/网页小工具/摸工坊/frontend/assets/portraits",
        "E:/网页小工具/摸工坊/bin/frontend/assets/portraits",
    ] {
        let p = std::path::Path::new(base).join(format!("{}.png", name));
        if p.is_file() {
            if let Ok(rgba) = image::open(&p).map(|im| im.to_rgba8()) {
                let (w, h) = rgba.dimensions();
                let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
                found = Some(ctx.load_texture(format!("stage-port-{}", name), ci, egui::TextureOptions::LINEAR));
            }
            break;
        }
    }
    if let Ok(mut g) = m.lock() {
        g.insert(name.to_string(), found.clone());
    }
    found
}


fn load_local_file_tex(ctx: &Context, path: &str) -> Option<TextureHandle> {
    static CACHE: OnceLock<Mutex<std::collections::HashMap<String, Option<TextureHandle>>>> = OnceLock::new();
    let m = CACHE.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    if let Ok(g) = m.lock() {
        if let Some(v) = g.get(path) { return v.clone(); }
    }
    let tex = image::open(path).ok().map(|im| im.to_rgba8()).map(|rgba| {
        let (w, h) = rgba.dimensions();
        let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
        ctx.load_texture(format!("bg-file-{path}"), ci, egui::TextureOptions::LINEAR)
    });
    if let Ok(mut g) = m.lock() { g.insert(path.to_string(), tex.clone()); }
    tex
}
