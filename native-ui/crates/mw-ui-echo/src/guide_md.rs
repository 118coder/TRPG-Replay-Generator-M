//! 轻量 Markdown 块级解析与行内富文本渲染（供 guide.rs / guide_more.rs 使用）。
//! 支持：#..#### 标题、``` 代码块、| 表格 |、> 提示块（含 callout 类型识别）、- / * / 1. 列表、
//! 图片 ![alt](path)、水平线、普通段落；行内支持 **粗体**、`代码`、[文字](链接)、==高亮==、*斜体*。

use super::guide_data;
use crate::widgets;
use egui::{Align2, Color32, Context, FontFamily, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Ui, Vec2};
use mw_ui_core::tokens::{alpha, Tokens};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(u8, String),
    Para(String),
    Bullet(String, usize),
    Number(usize, String, usize),
    Quote(Vec<String>),
    Code(String, Vec<String>),
    Table(Vec<Vec<String>>),
    Image(String, String),
    Rule,
}

#[derive(Clone, Debug)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub code: bool,
    pub link: Option<String>,
    pub highlight: bool,
    pub term_hint: Option<String>,
}

pub fn parse_blocks(md: &str) -> Vec<Block> {
    let owned: Vec<String> = md.split("\n").map(|s| s.trim_end().to_string()).collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < owned.len() {
        let line = &owned[i];
        let trim = line.trim();
        if trim.is_empty() {
            i += 1;
            continue;
        }
        if trim.starts_with("```") || trim.starts_with("~~~") {
            let fence = &trim[..3];
            let lang = trim[3..].trim().to_string();
            let mut code = Vec::new();
            i += 1;
            while i < owned.len() && !owned[i].trim().starts_with(fence) {
                code.push(owned[i].clone());
                i += 1;
            }
            if i < owned.len() {
                i += 1;
            }
            out.push(Block::Code(lang, code));
            continue;
        }
        if trim.starts_with('|') {
            let mut rows = Vec::new();
            while i < owned.len() && owned[i].trim().starts_with('|') {
                let l = owned[i].trim();
                if !l.chars().all(|c| c == '|' || c == '-' || c == ':' || c.is_whitespace()) {
                    let cells: Vec<String> = l.trim_matches('|').split('|').map(|c| c.trim().to_string()).collect();
                    rows.push(cells);
                }
                i += 1;
            }
            if !rows.is_empty() {
                out.push(Block::Table(rows));
            }
            continue;
        }
        if let Some(level) = heading_level(trim) {
            let text = trim[level as usize..].trim();
            let clean = strip_all_anchors(text);
            out.push(Block::Heading(level, clean));
            i += 1;
            continue;
        }
        if trim == "---" || trim == "***" || trim == "___" {
            out.push(Block::Rule);
            i += 1;
            continue;
        }
        if let Some(rest) = trim.strip_prefix('>') {
            let mut qlines = Vec::new();
            let mut cur = String::new();
            while i < owned.len() && owned[i].trim_start().starts_with('>') {
                let s = owned[i].trim_start().trim_start_matches('>').trim();
                if s.is_empty() {
                    if !cur.is_empty() {
                        qlines.push(std::mem::take(&mut cur));
                    }
                } else {
                    if !cur.is_empty() {
                        cur.push(' ');
                    }
                    cur.push_str(s);
                }
                i += 1;
            }
            if !cur.is_empty() {
                qlines.push(cur);
            }
            let _ = rest;
            out.push(Block::Quote(qlines));
            continue;
        }
        if let Some(img) = parse_image_only(trim) {
            out.push(Block::Image(img.0, img.1));
            i += 1;
            continue;
        }
        if let Some((indent, text)) = bullet_of(line) {
            out.push(Block::Bullet(text, indent));
            i += 1;
            continue;
        }
        if let Some((num, indent, text)) = ordered_of(line) {
            out.push(Block::Number(num, text, indent));
            i += 1;
            continue;
        }
        // 普通段落：合并连续非特殊行
        let mut p = String::from(trim);
        i += 1;
        while i < owned.len() {
            let l = owned[i].trim();
            if l.is_empty() || heading_level(l).is_some() || l.starts_with("```") || l.starts_with("~~~") || l.starts_with('|') || l.starts_with('>') || bullet_of(&owned[i]).is_some() || ordered_of(&owned[i]).is_some() || parse_image_only(l).is_some() {
                break;
            }
            if !p.ends_with(' ') && !ends_cjk(&p) && !starts_cjk(l) {
                p.push(' ');
            }
            p.push_str(l);
            i += 1;
        }
        out.push(Block::Para(p));
    }
    out
}

fn ends_cjk(s: &str) -> bool {
    s.chars().last().map(|c| (c as u32) > 0x2e80).unwrap_or(false)
}
fn starts_cjk(s: &str) -> bool {
    s.chars().next().map(|c| (c as u32) > 0x2e80).unwrap_or(false)
}

fn heading_level(trim: &str) -> Option<u8> {
    let mut n = 0u8;
    for ch in trim.chars() {
        if ch == '#' && n < 6 {
            n += 1;
        } else {
            break;
        }
    }
    if n >= 1 && trim[n as usize..].starts_with(char::is_whitespace) {
        Some(n)
    } else {
        None
    }
}

fn strip_all_anchors(s: &str) -> String {
    let mut out = s.to_string();
    while let Some(p) = out.rfind("{#") {
        if let Some(end) = out[p..].find('}') {
            out = format!("{}{}", out[..p].trim_end(), &out[p + end + 1..]);
        } else {
            break;
        }
    }
    out.trim().to_string()
}

fn strip_anchor_suffix(s: &str) -> String {
    if let Some(pos) = s.rfind("{#") {
        if s.ends_with('}') && pos > 0 {
            return s[..pos].trim().to_string();
        }
    }
    s.trim().to_string()
}

fn bullet_of(line: &str) -> Option<(usize, String)> {
    let indent = line.chars().take_while(|c| *c == ' ').count() / 2;
    let t = line.trim_start();
    for p in ["- ", "* ", "+ "] {
        if let Some(rest) = t.strip_prefix(p) {
            return Some((indent.min(3), rest.trim().to_string()));
        }
    }
    None
}

fn ordered_of(line: &str) -> Option<(usize, usize, String)> {
    let indent = line.chars().take_while(|c| *c == ' ').count() / 2;
    let t = line.trim_start();
    let digits: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || digits.len() > 3 {
        return None;
    }
    let rest = t[digits.len()..].strip_prefix(". ")?;
    Some((digits.parse().ok()?, indent.min(3), rest.trim().to_string()))
}

fn parse_image_only(trim: &str) -> Option<(String, String)> {
    if !trim.starts_with("![") || !trim.ends_with(')') {
        return None;
    }
    let close_br = trim.find("](")?;
    let alt = trim[2..close_br].to_string();
    let url = trim[close_br + 2..trim.len() - 1].trim().to_string();
    Some((alt, url))
}

/// 解析行内 Markdown 为 Span 序列；`t` 用于给代码/链接/词条着色。
pub fn parse_inline(s: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    let mut plain = String::new();
    let flush = |out: &mut Vec<Span>, buf: &mut String| {
        if !buf.is_empty() {
            out.push(Span { text: std::mem::take(buf), bold: false, code: false, link: None, highlight: false, term_hint: None });
        }
    };
    while i < chars.len() {
        // `code`
        if chars[i] == '`' {
            if let Some(end) = find_ch(&chars, i + 1, '`') {
                flush(&mut out, &mut plain);
                let txt: String = chars[i + 1..end].iter().collect();
                out.push(Span { text: txt, bold: false, code: true, link: None, highlight: false, term_hint: None });
                i = end + 1;
                continue;
            }
        }
        // **bold** or __bold__
        if (chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '*') || (chars[i] == '_' && i + 1 < chars.len() && chars[i + 1] == '_') {
            let d = chars[i];
            if let Some(end) = find_pair(&chars, i + 2, d, d) {
                flush(&mut out, &mut plain);
                let txt: String = chars[i + 2..end].iter().collect();
                for mut sp in parse_inline(&txt) {
                    sp.bold = true;
                    out.push(sp);
                }
                i = end + 2;
                continue;
            }
        }
        // ==highlight==
        if chars[i] == '=' && i + 1 < chars.len() && chars[i + 1] == '=' {
            if let Some(end) = find_pair(&chars, i + 2, '=', '=') {
                flush(&mut out, &mut plain);
                let txt: String = chars[i + 2..end].iter().collect();
                for mut sp in parse_inline(&txt) {
                    sp.highlight = true;
                    out.push(sp);
                }
                i = end + 2;
                continue;
            }
        }
        // *italic*
        if chars[i] == '*' {
            if let Some(end) = find_ch(&chars, i + 1, '*') {
                if end > i + 1 {
                    flush(&mut out, &mut plain);
                    let txt: String = chars[i + 1..end].iter().collect();
                    plain.push_str(&txt);
                    i = end + 1;
                    continue;
                }
            }
        }
        // [text](url) or [doc:xxx]
        if chars[i] == '!' && i + 1 < chars.len() && chars[i + 1] == '[' {
            plain.push_str("【图片】");
            i += 2;
            continue;
        }
        if chars[i] == '[' {
            if let Some(cb) = find_ch(&chars, i + 1, ']') {
                let label: String = chars[i + 1..cb].iter().collect();
                if cb + 1 < chars.len() && chars[cb + 1] == '(' {
                    if let Some(cp) = find_ch(&chars, cb + 2, ')') {
                        let url: String = chars[cb + 2..cp].iter().collect();
                        flush(&mut out, &mut plain);
                        push_link(&mut out, &label, &url);
                        i = cp + 1;
                        continue;
                    }
                }
            }
        }
        // term:rgl style inline plain token if written bare
        plain.push(chars[i]);
        i += 1;
    }
    flush(&mut out, &mut plain);
    out
}

fn find_ch(chars: &[char], from: usize, target: char) -> Option<usize> {
    for i in from..chars.len() {
        if chars[i] == target {
            return Some(i);
        }
    }
    None
}

fn find_pair(chars: &[char], from: usize, a: char, b: char) -> Option<usize> {
    for i in from..chars.len().saturating_sub(1) {
        if chars[i] == a && chars[i + 1] == b {
            return Some(i);
        }
    }
    None
}

fn push_link(out: &mut Vec<Span>, label: &str, url: &str) {
    let mut u = url.trim().to_string();
    if u.starts_with("doc:") {
        u = u[4..].to_string();
    } else if u.starts_with("term:") {
        // keep term:rgl
    } else if u.starts_with('#') {
        u = format!("anchor:{}", &u[1..]);
    } else if !u.starts_with("http://") && !u.starts_with("https://") {
        while u.starts_with("../") || u.starts_with("./") {
            if let Some(rest) = u.strip_prefix("../") {
                u = rest.to_string();
            } else if let Some(rest) = u.strip_prefix("./") {
                u = rest.to_string();
            } else {
                break;
            }
        }
        if let Some(pos) = u.find('#') {
            let (path, anchor) = u.split_at(pos);
            let path = path.trim_end_matches(".md");
            u = format!("{}#{}", path, anchor.trim_start_matches('#'));
        } else {
            u = u.trim_end_matches(".md").to_string();
        }
        if !u.contains('/') && !u.starts_with("term:") {
            // relative file in same folder: cannot know folder here, keep as-is
        }
    }
    out.push(Span {
        text: label.to_string(),
        bold: true,
        code: false,
        link: Some(u),
        highlight: false,
        term_hint: find_term_hint(label),
    });
}

/// 根据词条名 / 简称 / 链接名找悬停说明（PR73 link-preview 同源思路）。
pub fn find_term_hint(word: &str) -> Option<String> {
    let w = word.trim().trim_matches('*').trim_matches('`');
    for (name, brief) in guide_data::TERM_HINTS {
        if *name == w {
            return Some((*brief).to_string());
        }
    }
    if let Some(idx) = guide_data::find_by_id(w) {
        return Some(guide_data::ENTRIES[idx].summary.to_string());
    }
    for (name, brief) in guide_data::TERM_HINTS {
        if !name.is_empty() && w.chars().count() <= 8 && w.contains(name) {
            return Some((*brief).to_string());
        }
    }
    None
}

fn make_layout_job(spans: &[Span], size: f32, base_color: Color32, t: &Tokens, wrap_w: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap_w.max(40.0);
    job.wrap.break_anywhere = true;
    for sp in spans {
        let font_id = if sp.code {
            egui::FontId::new((size * 0.86).max(11.0), FontFamily::Monospace)
        } else if sp.bold {
            widgets::bold_font(size)
        } else {
            widgets::font(size)
        };
        let mut fmt = egui::TextFormat {
            font_id,
            color: base_color,
            background: Color32::TRANSPARENT,
            underline: Stroke::NONE,
            ..Default::default()
        };
        if sp.code {
            fmt.color = t.info_ink;
            fmt.background = alpha(t.info, 12.0);
        } else if sp.link.is_some() {
            fmt.color = t.accent_ink;
            fmt.underline = Stroke::new(1.0, alpha(t.accent, 120.0));
        } else if sp.term_hint.is_some() {
            fmt.color = t.warn_ink;
            fmt.underline = Stroke::new(1.0, alpha(t.warn, 130.0));
        } else if sp.highlight {
            fmt.color = t.fg1;
            fmt.background = alpha(t.warn, 42.0);
        }
        job.append(&sp.text, 0.0, fmt);
    }
    if job.sections.is_empty() {
        job.append("", 0.0, egui::TextFormat { font_id: widgets::font(size), color: base_color, ..Default::default() });
    }
    job
}

/// 绘制一段富文本行内片段，返回占用高度。返回 Some(url) 表示点击了链接。
pub fn draw_inline(ui: &mut Ui, clip: Rect, x: f32, y: f32, max_w: f32, text: &str, size: f32, color: Color32, row_h: f32, t: &Tokens, id_seed: impl std::hash::Hash) -> (f32, Option<String>) {
    let spans = parse_inline(text);
    draw_spans(ui, clip, x, y, max_w, &spans, size, color, row_h, t, id_seed)
}

pub fn draw_spans(ui: &mut Ui, clip: Rect, x: f32, y: f32, max_w: f32, spans: &[Span], size: f32, color: Color32, row_h: f32, t: &Tokens, id_seed: impl std::hash::Hash) -> (f32, Option<String>) {
    let job = make_layout_job(spans, size, color, t, max_w);
    let galley = ui.painter().layout_job(job);
    let h = galley.size().y.max(row_h).max(size * 1.5);
    let origin = Pos2::new(x, y);
    let p = ui.painter().with_clip_rect(clip);
    p.galley(origin, galley.clone(), color);

    let mut clicked = None;
    // Walk galley rows and track character cursor index within galley.job.text
    let mut char_idx = 0usize;
    let mut cursor_char = 0usize;
    let span_ranges: Vec<(usize, usize, Option<String>, Option<String>)> = {
        let mut v = Vec::new();
        for sp in spans {
            let s0 = cursor_char;
            cursor_char += sp.text.chars().count();
            v.push((s0, cursor_char, sp.link.clone(), sp.term_hint.clone()));
        }
        v
    };
    for row in &galley.rows {
        let rstart = char_idx;
        let rend = char_idx + row.glyphs.len();
        for (si, (s0, s1, link, hint)) in span_ranges.iter().enumerate() {
            if link.is_none() && hint.is_none() {
                continue;
            }
            let lo = (*s0).max(rstart);
            let hi = (*s1).min(rend);
            if lo >= hi {
                continue;
            }
            let g0 = &row.glyphs[lo - rstart];
            let g1 = &row.glyphs[hi - rstart - 1];
            let x0 = origin.x + g0.pos.x;
            let x1 = origin.x + g1.pos.x + g1.advance_width;
            let top = origin.y + g1.pos.y - g1.font_ascent;
            let bot = origin.y + g1.pos.y - g1.font_ascent + g1.line_height;
            let rect = Rect::from_min_max(Pos2::new(x0, top), Pos2::new(x1.max(x0 + 2.0), bot));
            if rect.intersects(clip) {
                let resp = ui.interact(rect, ui.id().with(("md-link", &id_seed, si, rstart)), Sense::click());
                let mut hint_txt = hint.clone();
                if hint_txt.is_none() {
                    if let Some(u) = link {
                        if let Some(tid) = u.strip_prefix("term:") {
                            let key = format!("term:{tid}");
                            if let Some(ti) = guide_data::find_by_id(&key) {
                                hint_txt = Some(guide_data::ENTRIES[ti].summary.to_string());
                            }
                        }
                    }
                }
                if resp.hovered() {
                    if let Some(u) = link.as_deref() {
                        if let Some(idx) = resolve_link_idx(u) {
                            let te = &guide_data::ENTRIES[idx];
                            queue_hover_card(rect, te.title.to_string(), entry_brief_text(te));
                        }
                    }
                    if !hover_slot().lock().ok().and_then(|s| s.clone()).is_some() {
                        if let Some(ht) = hint_txt {
                            let bt = brief_text(&ht);
                            let title = find_term_title(&ht).unwrap_or_else(|| sp_text_for(spans, si));
                            queue_hover_card(rect, title, if bt.is_empty() { ht } else { bt });
                        }
                    }
                }
                if resp.hovered() && link.is_some() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    clicked = link.clone();
                    if clicked.is_none() {
                        if let Some(ht) = hint {
                            let _ = ht;
                            clicked = Some(format!("term:{}", sp_text_for(spans, si)));
                        }
                    }
                }
            }
        }
        char_idx = rend;
    }
    (h, clicked)
}

fn sp_text_for(spans: &[Span], idx: usize) -> String {
    spans.get(idx).map(|s| s.text.clone()).unwrap_or_default()
}

#[path = "guide_embedded.rs"]
mod guide_embedded;

fn guide_root_candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(p) = std::env::var("MW_GUIDE_DIR") {
        v.push(PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(mut dir) = exe.parent().map(|p| p.to_path_buf()) {
            for _ in 0..8 {
                v.push(dir.join("frontend/guide/zh-CN"));
                v.push(dir.join("guide/zh-CN"));
                if !dir.pop() {
                    break;
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        v.push(cwd.join("frontend/guide/zh-CN"));
        v.push(cwd.join("../frontend/guide/zh-CN"));
    }
    // CARGO_MANIFEST_DIR = <repo>/native-ui/crates/mw-ui-echo → 向上 3 级为工程根
    v.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../frontend/guide/zh-CN"));
    v.push(PathBuf::from("E:/网页小工具/摸工坊/frontend/guide/zh-CN"));
    v
}

pub fn resolve_asset_path(url: &str) -> Option<PathBuf> {
    let u = url.split_whitespace().next().unwrap_or(url);
    let rel = u.strip_prefix("guide/zh-CN/").unwrap_or(u);
    for root in guide_root_candidates() {
        let p = root.join(rel);
        if p.is_file() {
            return Some(p);
        }
        if let Some(r) = rel.strip_prefix("guide/") {
            let p2 = root.join(r);
            if p2.is_file() {
                return Some(p2);
            }
        }
    }
    None
}

fn tex_cache() -> &'static Mutex<HashMap<String, Option<(TextureHandle, [usize; 2])>>> {
    static C: OnceLock<Mutex<HashMap<String, Option<(TextureHandle, [usize; 2])>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 加载手册内图片纹理（PNG 读盘；webp 或缺盘时查内嵌 PNG 表；按源缓存 TextureHandle）。
pub fn image_texture(ctx: &Context, url: &str) -> Option<(TextureHandle, [usize; 2])> {
    let clean = url.split_whitespace().next().unwrap_or(url).to_string();
    if let Ok(mut cache) = tex_cache().lock() {
        if let Some(entry) = cache.get(&clean) {
            return entry.clone();
        }
        let loaded = load_image_uncached(ctx, &clean);
        cache.insert(clean, loaded.clone());
        return loaded;
    }
    None
}

fn load_image_uncached(ctx: &Context, url: &str) -> Option<(TextureHandle, [usize; 2])> {
    if let Some(p) = resolve_asset_path(url) {
        if p.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("png")).unwrap_or(false) {
            if let Ok(img) = image::open(&p).map(|i| i.to_rgba8()) {
                let (w, h) = img.dimensions();
                let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
                let tex = ctx.load_texture(format!("guide-img-{url}"), ci, TextureOptions::LINEAR);
                return Some((tex, [w as usize, h as usize]));
            }
        }
    }
    let rel = url.strip_prefix("guide/zh-CN/").unwrap_or(url);
    for (k, bytes) in guide_embedded::EMBEDDED_PNGS {
        if *k == rel || rel.ends_with(*k) {
            if let Ok(img) = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).map(|i| i.to_rgba8()) {
                let (w, h) = img.dimensions();
                let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
                let tex = ctx.load_texture(format!("guide-emb-{url}"), ci, TextureOptions::LINEAR);
                return Some((tex, [w as usize, h as usize]));
            }
        }
    }
    None
}

pub struct RenderOut {
    pub height: f32,
    pub link: Option<String>,
    pub lightbox: Option<String>,
}

fn measure_inline_h(ui: &Ui, text: &str, size: f32, w: f32, t: &Tokens) -> f32 {
    let spans = parse_inline(text);
    let job = make_layout_job(&spans, size, t.fg1, t, w.max(40.0));
    let g = ui.painter().layout_job(job);
    g.size().y.max(size * 1.55) + 4.0
}

/// 在给定内容区 `rect` 内渲染块（调用方负责背景与滚动偏移 `scroll`）。
/// `content_x` / `content_w` 决定正文排版宽度，`clip` 裁剪到可视滚动区。
pub fn render_blocks(ui: &mut Ui, t: &Tokens, clip: Rect, content_x: f32, content_w: f32, top_y: f32, blocks: &[Block], scroll: f32) -> RenderOut {
    let mut out = RenderOut { height: 0.0, link: None, lightbox: None };
    // First pass: compute exact block heights so scrollbar math matches paint
    let mut heights = Vec::with_capacity(blocks.len());
    for b in blocks {
        heights.push(measure_block(ui, t, content_w, b));
    }
    let total: f32 = heights.iter().sum();
    out.height = total;
    let vis_bot = clip.bottom() + 80.0;
    let vis_top = clip.top() - 80.0;
    let mut y = top_y - scroll;
    for (bi, b) in blocks.iter().enumerate() {
        let bh = heights[bi];
        if y + bh >= vis_top && y <= vis_bot {
            let link = draw_block(ui, t, clip, content_x, content_w, y, bh, b, bi);
            if link.0.is_some() && out.link.is_none() {
                out.link = link.0;
            }
            if link.1.is_some() && out.lightbox.is_none() {
                out.lightbox = link.1;
            }
        }
        y += bh;
    }
    out
}

fn col_widths(ui: &Ui, rows: &[Vec<String>], total_w: f32) -> Vec<f32> {
    let ncol = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
    let mut ws = vec![1.0f32; ncol];
    for r in rows {
        for (ci, c) in r.iter().enumerate() {
            if ci < ncol {
                let w = widgets::text_width(ui, &strip_md_simple(c), 12.5).min(total_w / ncol as f32 * 1.8).max(40.0) + 20.0;
                ws[ci] = ws[ci].max(w);
            }
        }
    }
    let sum: f32 = ws.iter().sum();
    for w in ws.iter_mut() {
        *w = (*w / sum.max(1.0)) * total_w;
    }
    ws
}

fn strip_md_simple(s: &str) -> String {
    s.replace("**", "").replace('`', "").replace("==", "")
}

fn measure_block(ui: &Ui, t: &Tokens, w: f32, b: &Block) -> f32 {
    match b {
        Block::Heading(lv, txt) => {
            let (sz, before, after) = match lv {
                1 => (24.0, 10.0, 12.0),
                2 => (20.0, 24.0, 10.0),
                3 => (16.5, 18.0, 7.0),
                _ => (14.5, 14.0, 6.0),
            };
            before + measure_inline_h(ui, txt, sz, w, t) + after
        }
        Block::Para(s) => measure_inline_h(ui, s, 14.0, w, t) + 10.0,
        Block::Bullet(s, indent) => {
            let iw = (w - 24.0 - *indent as f32 * 18.0).max(40.0);
            measure_inline_h(ui, s, 14.0, iw, t) + 4.0
        }
        Block::Number(_, s, indent) => {
            let iw = (w - 34.0 - *indent as f32 * 18.0).max(40.0);
            measure_inline_h(ui, s, 14.0, iw, t) + 5.0
        }
        Block::Quote(qs) => {
            let mut h = 18.0;
            for q in qs {
                h += measure_inline_h(ui, q, 13.5, (w - 28.0).max(40.0), t) + 4.0;
            }
            h + 16.0
        }
        Block::Code(_, lines) => 34.0 + (lines.len().max(1) as f32) * 19.0 + 14.0 + 12.0,
        Block::Table(rows) => {
            let ws = col_widths(ui, rows, (w - 1.0).max(100.0));
            let mut h = 8.0;
            for r in rows {
                let mut rh = 24.0f32;
                for (ci, c) in r.iter().enumerate() {
                    let cw = ws.get(ci).copied().unwrap_or(80.0) - 16.0;
                    rh = rh.max(measure_inline_h(ui, &strip_all_anchors(c), 12.5, cw.max(30.0), t) + 8.0);
                }
                h += rh;
            }
            h + 14.0
        }
        Block::Image(_, url) => {
            let (iw, ih) = image_size(ui.ctx(), url).unwrap_or((1280.0, 720.0));
            let disp_w = w.min(iw.min(780.0));
            let disp_h = disp_w * ih / iw.max(1.0);
            disp_h.min(420.0) + 42.0
        }
        Block::Rule => 22.0,
    }
}

pub fn image_size(ctx: &Context, url: &str) -> Option<(f32, f32)> {
    if let Some(p) = resolve_asset_path(url) {
        if let Ok((w, h)) = image::image_dimensions(&p) {
            return Some((w as f32, h as f32));
        }
    }
    let rel = url.strip_prefix("guide/zh-CN/").unwrap_or(url);
    for (k, bytes) in guide_embedded::EMBEDDED_PNGS {
        if *k == rel || rel.ends_with(*k) {
            if let Ok(r) = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format() {
                if let Ok((w, h)) = r.into_dimensions() {
                    return Some((w as f32, h as f32));
                }
            }
        }
    }
    None
}

fn draw_block(ui: &mut Ui, t: &Tokens, clip: Rect, x: f32, w: f32, y: f32, bh: f32, b: &Block, bi: usize) -> (Option<String>, Option<String>) {
    let mut link = None;
    let mut lightbox = None;
    let p = ui.painter().with_clip_rect(clip);
    match b {
        Block::Heading(lv, txt) => {
            let (sz, before, after) = match lv {
                1 => (24.0, 10.0, 12.0),
                2 => (20.0, 24.0, 10.0),
                3 => (16.5, 18.0, 7.0),
                _ => (14.5, 14.0, 6.0),
            };
            let ty = y + before;
            if *lv == 2 {
                p.rect_filled(Rect::from_min_size(Pos2::new(x, ty + 3.0), Vec2::new(3.0, 20.0)), 0.0, t.accent);
            }
            let ox = if *lv == 2 { 12.0 } else { 0.0 };
            let (h, l) = draw_inline(ui, clip, x + ox, ty, w - ox, txt, sz, t.fg1, sz * 1.4, t, ("hd", bi));
            let _ = (h, after);
            link = l;
        }
        Block::Para(s) => {
            let (h, l) = draw_inline(ui, clip, x, y, w, s, 14.0, t.fg1, 22.0, t, ("p", bi));
            let _ = (h, bh);
            link = l;
        }
        Block::Bullet(s, indent) => {
            let indent_px = *indent as f32 * 18.0;
            let bx = x + indent_px;
            p.circle_filled(Pos2::new(bx + 5.0, y + 10.0), 2.5, t.fg3);
            let (h, l) = draw_inline(ui, clip, bx + 18.0, y, (w - 24.0 - indent_px).max(40.0), s, 14.0, t.fg1, 21.0, t, ("b", bi));
            let _ = h;
            link = l;
        }
        Block::Number(num, s, indent) => {
            let indent_px = *indent as f32 * 18.0;
            let bx = x + indent_px;
            widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(bx, y + 1.0), Vec2::new(30.0, 20.0)), &format!("{num}."), 13.0, t.fg2, Align2::LEFT_TOP);
            let (h, l) = draw_inline(ui, clip, bx + 28.0, y, (w - 34.0 - indent_px).max(40.0), s, 14.0, t.fg1, 21.0, t, ("n", bi));
            let _ = h;
            link = l;
        }
        Block::Quote(qs) => {
            let r = Rect::from_min_size(Pos2::new(x, y + 2.0), Vec2::new(w, (bh - 14.0).max(28.0)));
            p.rect_filled(r, 2.0, alpha(t.info, 14.0));
            p.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 0.0, t.info);
            let mut qy = r.top() + 7.0;
            for (qi, q) in qs.iter().enumerate() {
                let (h, l) = draw_inline(ui, clip, x + 14.0, qy, (w - 26.0).max(40.0), q, 13.5, t.fg1, 20.0, t, ("q", bi, qi));
                qy += h + 3.0;
                if link.is_none() {
                    link = l;
                }
            }
        }
        Block::Code(lang, lines) => {
            let r = Rect::from_min_size(Pos2::new(x, y + 4.0), Vec2::new(w, bh - 14.0));
            p.rect_filled(r, 2.0, t.bg_sunken);
            p.rect_stroke(r.shrink(0.5), egui::Rounding::same(2.0), Stroke::new(1.0, t.line1));
            let head = Rect::from_min_max(r.min, Pos2::new(r.right(), r.top() + 28.0));
            p.line_segment([Pos2::new(head.left(), head.bottom()), Pos2::new(head.right(), head.bottom())], Stroke::new(1.0, t.line1));
            widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(r.left() + 12.0, r.top() + 2.0), Vec2::new(w * 0.5, 26.0)), if lang.is_empty() { "代码" } else { lang.as_str() }, 11.5, t.fg3, Align2::LEFT_CENTER);
            let cb = Rect::from_min_size(Pos2::new(r.right() - 62.0, r.top() + 4.0), Vec2::new(52.0, 21.0));
            if widgets::button_ex(ui, ("code-copy", bi), cb, "复制", crate::widgets::BtnStyle::Ghost, t, true, Some(11.0)).clicked() {
                ui.ctx().copy_text(lines.join("\n"));
            }
            let mut ly = head.bottom() + 7.0;
            for line in lines {
                widgets::draw_text(ui, clip, Rect::from_min_size(Pos2::new(r.left() + 12.0, ly), Vec2::new(w - 24.0, 19.0)), line, 12.0, t.fg1, Align2::LEFT_CENTER);
                ly += 19.0;
            }
        }
        Block::Table(rows) => {
            let ws = col_widths(ui, rows, (w - 1.0).max(100.0));
            let mut ry = y + 4.0;
            for (ri, rdata) in rows.iter().enumerate() {
                let mut rh = 24.0f32;
                for (ci, c) in rdata.iter().enumerate() {
                    let cw = ws.get(ci).copied().unwrap_or(80.0) - 16.0;
                    rh = rh.max(measure_inline_h(ui, &strip_all_anchors(c), 12.5, cw.max(30.0), t) + 8.0);
                }
                let row_r = Rect::from_min_size(Pos2::new(x, ry), Vec2::new(w, rh));
                if ri == 0 {
                    p.rect_filled(row_r, 0.0, t.bg_sunken);
                }
                let mut cx = x;
                for (ci, wcol) in ws.iter().enumerate() {
                    if ci > 0 {
                        p.line_segment([Pos2::new(cx, ry), Pos2::new(cx, ry + rh)], Stroke::new(1.0, t.line1));
                    }
                    if let Some(cell) = rdata.get(ci) {
                        let (_, l) = draw_inline(ui, clip, cx + 8.0, ry + 5.0, (wcol - 16.0).max(30.0), &strip_all_anchors(cell), 12.5, t.fg1, 18.0, t, ("t", bi, ri, ci));
                        if link.is_none() {
                            link = l;
                        }
                    }
                    cx += wcol;
                }
                p.line_segment([Pos2::new(x, ry + rh), Pos2::new(x + w, ry + rh)], Stroke::new(1.0, t.line1));
                ry += rh;
            }
            p.line_segment([Pos2::new(x, y + 4.0), Pos2::new(x + w, y + 4.0)], Stroke::new(1.0, t.line1));
            p.line_segment([Pos2::new(x, y + 4.0), Pos2::new(x, ry)], Stroke::new(1.0, t.line1));
            p.line_segment([Pos2::new(x + w, y + 4.0), Pos2::new(x + w, ry)], Stroke::new(1.0, t.line1));
        }
        Block::Image(alt, url) => {
            let (iw, ih) = image_size(ui.ctx(), url).unwrap_or((1280.0, 720.0));
            let mut disp_w = w.min(iw.min(780.0));
            let mut disp_h = disp_w * ih / iw.max(1.0);
            if disp_h > 420.0 {
                disp_h = 420.0;
                disp_w = disp_h * iw / ih.max(1.0);
            }
            let ix = x + (w - disp_w) * 0.5;
            let r = Rect::from_min_size(Pos2::new(ix, y + 6.0), Vec2::new(disp_w, disp_h));
            let ctx = ui.ctx().clone();
            let mut drew = false;
            if let Some((tex, _)) = image_texture(&ctx, url) {
                p.image(tex.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                drew = true;
            }
            if !drew {
                p.rect_filled(r, 2.0, t.bg_sunken);
                widgets::draw_text(ui, clip, r, alt.as_str(), 13.0, t.fg3, Align2::CENTER_CENTER);
            }
            p.rect_stroke(r.shrink(0.5), egui::Rounding::same(2.0), Stroke::new(1.0, t.line1));
            let full_r = Rect::from_min_size(Pos2::new(x, r.bottom() + 2.0), Vec2::new(w, 20.0));
            widgets::draw_text_fit(ui, clip, full_r, if alt.is_empty() { "点击图片查看大图" } else { alt.as_str() }, 11.5, t.fg3, Align2::CENTER_CENTER);
            let resp = ui.interact(Rect::from_min_max(r.min, Pos2::new(r.right(), full_r.bottom())), ui.id().with(("md-img", bi)), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ZoomIn);
            }
            if resp.clicked() {
                lightbox = Some(url.clone());
            }
        }
        Block::Rule => {
            p.line_segment([Pos2::new(x, y + 11.0), Pos2::new(x + w, y + 11.0)], Stroke::new(1.0, t.line1));
        }
    }
    (link, lightbox)
}

pub fn block_height(ui: &Ui, t: &Tokens, w: f32, b: &Block) -> f32 {
    measure_block(ui, t, w, b)
}

pub fn text_height(ui: &Ui, text: &str, size: f32, w: f32, t: &Tokens) -> f32 {
    measure_inline_h(ui, text, size, w, t)
}

/// 纯文本化：去图片、HTML 标签、Markdown 标记并压缩空白为单空格（PR73 brief 前置清洗）。
pub fn plain_for_brief(raw: &str) -> String {
    let mut s = String::new();
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    let mut in_code_fence = false;
    while i < chars.len() {
        // skip image ![...](...)
        if chars[i] == '!' && i + 1 < chars.len() && chars[i + 1] == '[' {
            while i < chars.len() && chars[i] != ']' {
                i += 1;
            }
            if i < chars.len() {
                i += 1;
            }
            if i < chars.len() && chars[i] == '(' {
                while i < chars.len() && chars[i] != ')' {
                    i += 1;
                }
            }
            if i < chars.len() {
                i += 1;
            }
            continue;
        }
        // link [label](url) -> label
        if chars[i] == '[' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != ']' {
                j += 1;
            }
            if j + 1 < chars.len() && chars[j + 1] == '(' {
                let label: String = chars[i + 1..j].iter().collect();
                s.push_str(&label);
                i = j + 2;
                while i < chars.len() && chars[i] != ')' {
                    i += 1;
                }
                i += 1;
                continue;
            }
        }
        // html tag <tag ...>（只对英文 tag 名且紧跟 > 的 HTML 标签跳过，指令如 <fx:...> 保留正文可读）
        if chars[i] == '<' {
            let mut j = i + 1;
            let mut name = String::new();
            while j < chars.len() && (chars[j].is_ascii_alphabetic()) {
                name.push(chars[j]);
                j += 1;
            }
            let html_names = ["img", "br", "p", "div", "span", "b", "strong", "em", "a", "code", "pre", "table", "tr", "td", "th", "sub", "sup", "u", "i", "h1", "h2", "h3", "hr", "ul", "li", "blockquote"];
            if j < chars.len() && html_names.contains(&name.to_ascii_lowercase().as_str()) && (chars[j] == '>' || chars[j] == '/' || chars[j].is_whitespace()) {
                while j < chars.len() && chars[j] != '>' {
                    j += 1;
                }
                i = j + 1;
                continue;
            }
        }
        let c = chars[i];
        if c == '`' || c == '#' {
            if c == '`' && chars.get(i.wrapping_add(1)) == Some(&'`') && chars.get(i.wrapping_add(2)) == Some(&'`') {
                in_code_fence = !in_code_fence;
                i += 3;
                continue;
            }
            i += 1;
            continue;
        }
        if c == '*' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            continue;
        }
        if c == '=' && chars.get(i + 1) == Some(&'=') {
            i += 2;
            continue;
        }
        if c == '|' {
            s.push(' ');
            i += 1;
            continue;
        }
        let _ = in_code_fence;
        s.push(c);
        i += 1;
    }
    // 压缩连续空白为单空格
    let mut out = String::new();
    let mut prev_ws = true;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                out.push(' ');
            }
            prev_ws = true;
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    out.trim().to_string()
}

/// PR73 brief 口径：首句 ^.{14,82}?[。！？]，匹配不到且 >84 字截 82 字 + …，全文 ≤88 字。
pub fn brief_text(text: &str) -> String {
    let clean = plain_for_brief(text);
    if clean.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = clean.chars().collect();
    for (i, ch) in chars.iter().enumerate() {
        if matches!(ch, '。' | '！' | '？' | '!' | '?') {
            if i >= 14 && i <= 82 {
                let mut s: String = chars[..=i].iter().collect();
                if s.chars().count() > 88 {
                    s = s.chars().take(87).collect::<String>() + "…";
                }
                return s;
            }
        }
    }
    if chars.len() > 84 {
        let s: String = chars[..82].iter().collect();
        format!("{s}…")
    } else {
        clean.chars().take(88).collect()
    }
}

/// 目标手册条目悬停摘要：优先取正文首句 brief（≥14 字时），否则用条目 summary 的 brief。
pub fn entry_brief_text(e: &guide_data::GuideDocEntry) -> String {
    let body_brief = brief_text(e.body);
    if body_brief.chars().count() >= 14 {
        return body_brief;
    }
    let s_brief = brief_text(e.summary);
    if !s_brief.is_empty() {
        s_brief
    } else {
        body_brief
    }
}

fn hover_slot() -> &'static Mutex<Option<(Rect, String, String)>> {
    static H: OnceLock<Mutex<Option<(Rect, String, String)>>> = OnceLock::new();
    H.get_or_init(|| Mutex::new(None))
}

/// 在 guide::draw 开头调用清空上一帧的悬停浮层请求。
pub fn clear_hover_card() {
    if let Ok(mut s) = hover_slot().lock() {
        *s = None;
    }
}

/// 请求悬停浮层（不入键盘、不跳转、不滚动、不发请求）。
pub fn queue_hover_card(anchor: Rect, title: String, brief: String) {
    if brief.trim().is_empty() && title.trim().is_empty() {
        return;
    }
    if let Ok(mut s) = hover_slot().lock() {
        if s.is_none() {
            *s = Some((anchor, title, brief));
        }
    }
}

/// 在 guide::draw 末尾调用：绘制夹在视口内的悬停卡片。
pub fn paint_hover_card(ctx: &Context, t: &Tokens) {
    let item = hover_slot().lock().ok().and_then(|mut s| s.take());
    let Some((anchor, title, brief)) = item else { return };
    let screen = ctx.screen_rect();
    let w = 330.0_f32.min((screen.width() - 16.0).max(160.0));
    // 估算高度
    let text_len = brief.chars().count();
    let lines = ((text_len as f32) * 12.5 / (w - 28.0)).ceil().clamp(1.0, 6.0) as f32;
    let h = 18.0 + 26.0 + lines * 19.0 + 12.0;
    let mut x = anchor.right() + 10.0;
    if x + w > screen.right() - 4.0 {
        x = (anchor.left() - w - 10.0).max(screen.left() + 4.0);
    }
    if x < screen.left() + 4.0 {
        x = screen.left() + 4.0;
    }
    if x + w > screen.right() - 4.0 {
        x = (screen.right() - w - 4.0).max(screen.left());
    }
    let mut y = anchor.top();
    if y + h > screen.bottom() - 4.0 {
        y = (screen.bottom() - h - 4.0).max(screen.top() + 4.0);
    }
    if y < screen.top() {
        y = screen.top();
    }
    let pos = Pos2::new(x, y);
    egui::Area::new(egui::Id::new("mw-guide-hover-card"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
            let p = ui.painter();
            p.rect_filled(Rect::from_min_size(rect.min + Vec2::new(2.0, 3.0), rect.size()), 4.0, alpha(Color32::BLACK, 24.0));
            p.rect_filled(rect, 4.0, t.bg_raised);
            p.rect_stroke(rect.shrink(0.5), egui::Rounding::same(4.0), Stroke::new(1.0, t.line2));
            if !title.is_empty() {
                widgets::draw_bold_fit(ui, rect, Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 9.0), Vec2::new(w - 28.0, 24.0)), &title, 13.5, t.fg1, Align2::LEFT_CENTER);
            }
            widgets::draw_wrapped(ui, rect, Pos2::new(rect.left() + 14.0, rect.top() + 36.0), w - 28.0, &brief, 12.0, t.fg2, 18.5);
        });
}

fn resolve_link_idx(u: &str) -> Option<usize> {
    let clean = u.trim_start_matches("doc:");
    if let Some(i) = guide_data::find_by_id(clean) {
        return Some(i);
    }
    if let Some((p, _)) = clean.split_once('#') {
        if let Some(i) = guide_data::find_by_id(p) {
            return Some(i);
        }
    }
    let fname = clean.rsplit('/').next().unwrap_or(clean).trim_end_matches(".md");
    guide_data::ENTRIES.iter().position(|e| e.id == fname || e.id.ends_with(&format!("/{fname}")))
}

fn find_term_title(hint: &str) -> Option<String> {
    for (name, b) in guide_data::TERM_HINTS {
        if hint.starts_with(&b[..b.len().min(16)]) {
            return Some((*name).to_string());
        }
    }
    None
}
