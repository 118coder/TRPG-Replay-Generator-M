//! 运行期虚拟打包器（零源码修改）：
//! 把 `frontend/index.html` 里连续的本地 `css/...` 与非 vendor `js/...` 标签在内存中按顺序合并，
//! 将冷启动 ~300 个 HTTP 请求压减到 ~10 个，并带内容哈希版本、强 `ETag` / `304` 与 `immutable` 缓存。
//! 磁盘源文件、`frontend/index.html`、`movie.html` 与 `contract_review.py` 均保持原样不变；
//! 任一文件大小或修改时间变化时自动重算哈希并失效缓存。设 `MW_NO_BUNDLE=1` 可随时关闭。
use super::{asset_serve::StaticReply, canonical};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, UNIX_EPOCH};

struct CachedIndex {
    frontend: PathBuf,
    index_sig: (u64, u128),
    files_sig: u64,
    checked_at: Instant,
    html: Vec<u8>,
    html_etag: String,
    bundles: HashMap<String, (Vec<u8>, &'static str, String)>,
}

const STAT_TTL: Duration = Duration::from_secs(1);

fn store() -> &'static Mutex<Option<CachedIndex>> {
    static S: OnceLock<Mutex<Option<CachedIndex>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(None))
}

fn file_sig(path: &Path) -> Option<(u64, u128)> {
    let m = fs::metadata(path).ok()?;
    if !m.is_file() {
        return None;
    }
    let mt = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    Some((m.len(), mt))
}

fn fnv_update(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h ^= u64::from(b);
        *h = h.wrapping_mul(0x100000001b3);
    }
}

fn bundle_hash(frontend: &Path, rels: &[String]) -> Option<u64> {
    let mut h: u64 = 0xcbf29ce484222325;
    for rel in rels {
        let (len, mt) = file_sig(&frontend.join(rel))?;
        fnv_update(&mut h, rel.as_bytes());
        fnv_update(&mut h, &len.to_le_bytes());
        fnv_update(&mut h, &mt.to_le_bytes());
    }
    Some(h)
}

fn is_bundleable_css(tag: &str) -> Option<String> {
    let low = tag.to_ascii_lowercase();
    if !low.starts_with("<link ") || low.contains("data-skin") || low.contains("media=") {
        return None;
    }
    if !low.contains("rel=\"stylesheet\"") && !low.contains("rel='stylesheet'") {
        return None;
    }
    let href = extract_attr(tag, "href")?;
    if !href.starts_with("css/") || href.contains('?') || href.contains("..") {
        return None;
    }
    Some(href)
}

fn is_bundleable_js(tag: &str) -> Option<String> {
    let low = tag.to_ascii_lowercase();
    if !low.starts_with("<script ")
        || low.contains("type=")
        || low.contains("defer")
        || low.contains("async")
        || low.contains("nomodule")
    {
        return None;
    }
    let src = extract_attr(tag, "src")?;
    if !src.starts_with("js/") || src.starts_with("js/vendor/") || src.contains('?') || src.contains("..") {
        return None;
    }
    Some(src)
}

fn extract_attr(tag: &str, name: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let low = tag.to_ascii_lowercase();
    let pat = format!("{name}=");
    let mut pos = 0;
    while let Some(idx) = low[pos..].find(&pat) {
        let abs = pos + idx;
        if abs > 0 {
            let prev = bytes[abs - 1];
            if !prev.is_ascii_whitespace() {
                pos = abs + pat.len();
                continue;
            }
        }
        let val_start = abs + pat.len();
        let quote = *bytes.get(val_start)?;
        if quote != b'"' && quote != b'\'' {
            return None;
        }
        let rest = &tag[val_start + 1..];
        let end = rest.find(quote as char)?;
        return Some(rest[..end].to_string());
    }
    None
}

fn build_index(frontend: &Path) -> Option<CachedIndex> {
    let front_canon = canonical(frontend)?;
    let index_path = front_canon.join("index.html");
    let index_sig = file_sig(&index_path)?;
    let html_src = fs::read_to_string(&index_path).ok()?;

    let mut out = String::with_capacity(html_src.len());
    let mut bundles: HashMap<String, (Vec<u8>, &'static str, String)> = HashMap::new();
    let mut css_run: Vec<String> = Vec::new();
    let mut js_run: Vec<String> = Vec::new();
    let mut css_idx = 0usize;
    let mut js_idx = 0usize;
    let mut files_sig: u64 = 0xcbf29ce484222325;

    let flush_css = |run: &mut Vec<String>,
                     out: &mut String,
                     bundles: &mut HashMap<String, (Vec<u8>, &'static str, String)>,
                     idx: &mut usize,
                     fsig: &mut u64|
     -> bool {
        if run.is_empty() {
            return true;
        }
        if run.len() == 1 {
            out.push_str(&format!("<link rel=\"stylesheet\" href=\"{}\">", run[0]));
            run.clear();
            return true;
        }
        let Some(h) = bundle_hash(&front_canon, run) else {
            return false;
        };
        fnv_update(fsig, &h.to_le_bytes());
        let name = format!("c{}-{h:016x}.css", *idx);
        *idx += 1;
        let mut body = Vec::new();
        for rel in run.iter() {
            let Ok(bytes) = fs::read(front_canon.join(rel)) else {
                return false;
            };
            body.extend_from_slice(format!("/* === {rel} === */\n").as_bytes());
            body.extend_from_slice(&bytes);
            body.push(b'\n');
        }
        let etag = format!("\"mw-b-{h:016x}\"");
        bundles.insert(format!("css/{name}"), (body, "text/css; charset=utf-8", etag));
        out.push_str(&format!("<link rel=\"stylesheet\" href=\"/__bundle/css/{name}\">"));
        run.clear();
        true
    };

    let flush_js = |run: &mut Vec<String>,
                    out: &mut String,
                    bundles: &mut HashMap<String, (Vec<u8>, &'static str, String)>,
                    idx: &mut usize,
                    fsig: &mut u64|
     -> bool {
        if run.is_empty() {
            return true;
        }
        if run.len() == 1 {
            out.push_str(&format!("<script src=\"{}\"></script>", run[0]));
            run.clear();
            return true;
        }
        let Some(h) = bundle_hash(&front_canon, run) else {
            return false;
        };
        fnv_update(fsig, &h.to_le_bytes());
        let name = format!("j{}-{h:016x}.js", *idx);
        *idx += 1;
        let mut body = Vec::new();
        for rel in run.iter() {
            let Ok(bytes) = fs::read(front_canon.join(rel)) else {
                return false;
            };
            body.extend_from_slice(format!("\n/* === {rel} === */\n").as_bytes());
            body.extend_from_slice(&bytes);
            body.extend_from_slice(b"\n;\n");
        }
        let etag = format!("\"mw-b-{h:016x}\"");
        bundles.insert(
            format!("js/{name}"),
            (body, "application/javascript; charset=utf-8", etag),
        );
        out.push_str(&format!("<script src=\"/__bundle/js/{name}\"></script>"));
        run.clear();
        true
    };

    let mut pos = 0usize;
    let bytes = html_src.as_bytes();
    while pos < bytes.len() {
        if bytes[pos..].starts_with(b"<!--") {
            let end = html_src[pos..]
                .find("-->")
                .map(|i| pos + i + 3)
                .unwrap_or(bytes.len());
            // Preserve comments without breaking consecutive CSS/JS runs unless non-whitespace exists
            if css_run.is_empty() && js_run.is_empty() {
                out.push_str(&html_src[pos..end]);
            }
            pos = end;
            continue;
        }
        if bytes[pos] == b'<' {
            let Some(gt_rel) = html_src[pos..].find('>') else {
                if !flush_css(&mut css_run, &mut out, &mut bundles, &mut css_idx, &mut files_sig)
                    || !flush_js(&mut js_run, &mut out, &mut bundles, &mut js_idx, &mut files_sig)
                {
                    return None;
                }
                out.push_str(&html_src[pos..]);
                break;
            };
            let tag_end = pos + gt_rel + 1;
            let tag = &html_src[pos..tag_end];
            if let Some(href) = is_bundleable_css(tag) {
                if !flush_js(&mut js_run, &mut out, &mut bundles, &mut js_idx, &mut files_sig) {
                    return None;
                }
                css_run.push(href);
                pos = tag_end;
                continue;
            }
            if tag.to_ascii_lowercase().starts_with("<script ") {
                let after = &html_src[tag_end..];
                let trimmed_after = after.trim_start();
                if trimmed_after.to_ascii_lowercase().starts_with("</script>") {
                    let close_rel = after.to_ascii_lowercase().find("</script>").unwrap() + 9;
                    if let Some(src) = is_bundleable_js(tag) {
                        if !flush_css(
                            &mut css_run,
                            &mut out,
                            &mut bundles,
                            &mut css_idx,
                            &mut files_sig,
                        ) {
                            return None;
                        }
                        js_run.push(src);
                        pos = tag_end + close_rel;
                        continue;
                    }
                }
            }
            if !flush_css(&mut css_run, &mut out, &mut bundles, &mut css_idx, &mut files_sig)
                || !flush_js(&mut js_run, &mut out, &mut bundles, &mut js_idx, &mut files_sig)
            {
                return None;
            }
            out.push_str(tag);
            pos = tag_end;
            continue;
        }
        let next_lt = html_src[pos..]
            .find('<')
            .map(|i| pos + i)
            .unwrap_or(bytes.len());
        let text = &html_src[pos..next_lt];
        if !text.trim().is_empty() {
            if !flush_css(&mut css_run, &mut out, &mut bundles, &mut css_idx, &mut files_sig)
                || !flush_js(&mut js_run, &mut out, &mut bundles, &mut js_idx, &mut files_sig)
            {
                return None;
            }
            out.push_str(text);
        } else if css_run.is_empty() && js_run.is_empty() {
            out.push_str(text);
        }
        pos = next_lt;
    }

    if !flush_css(&mut css_run, &mut out, &mut bundles, &mut css_idx, &mut files_sig)
        || !flush_js(&mut js_run, &mut out, &mut bundles, &mut js_idx, &mut files_sig)
    {
        return None;
    }

    let html = out.into_bytes();
    let html_etag = format!("\"mw-idx-{files_sig:016x}-{:x}\"", index_sig.0);
    Some(CachedIndex {
        frontend: front_canon,
        index_sig,
        files_sig,
        checked_at: Instant::now(),
        html,
        html_etag,
        bundles,
    })
}

fn etag_hit(if_none_match: Option<&str>, etag: &str) -> bool {
    let Some(raw) = if_none_match else {
        return false;
    };
    let s = raw.trim();
    if s == "*" {
        return true;
    }
    s.split(',')
        .any(|part| part.trim().strip_prefix("W/").unwrap_or(part.trim()).trim() == etag)
}

fn current_files_sig(frontend: &Path) -> Option<u64> {
    let html = fs::read_to_string(frontend.join("index.html")).ok()?;
    let mut h: u64 = 0xcbf29ce484222325;
    let mut pos = 0usize;
    let bytes = html.as_bytes();
    let mut css_run: Vec<String> = Vec::new();
    let mut js_run: Vec<String> = Vec::new();
    let flush = |run: &mut Vec<String>, h: &mut u64| {
        if run.len() >= 2 {
            if let Some(bh) = bundle_hash(frontend, run) {
                fnv_update(h, &bh.to_le_bytes());
            }
        }
        run.clear();
    };
    while pos < bytes.len() {
        if bytes[pos..].starts_with(b"<!--") {
            pos = html[pos..].find("-->").map(|i| pos + i + 3).unwrap_or(bytes.len());
            continue;
        }
        if bytes[pos] == b'<' {
            let Some(gt) = html[pos..].find('>') else { break };
            let end = pos + gt + 1;
            let tag = &html[pos..end];
            if let Some(href) = is_bundleable_css(tag) {
                flush(&mut js_run, &mut h);
                css_run.push(href);
                pos = end;
                continue;
            }
            if tag.to_ascii_lowercase().starts_with("<script ") {
                let after = &html[end..];
                if after.trim_start().to_ascii_lowercase().starts_with("</script>") {
                    let close_rel = after.to_ascii_lowercase().find("</script>").unwrap() + 9;
                    if let Some(src) = is_bundleable_js(tag) {
                        flush(&mut css_run, &mut h);
                        js_run.push(src);
                        pos = end + close_rel;
                        continue;
                    }
                }
            }
            flush(&mut css_run, &mut h);
            flush(&mut js_run, &mut h);
            pos = end;
            continue;
        }
        let next = html[pos..].find('<').map(|i| pos + i).unwrap_or(bytes.len());
        if !html[pos..next].trim().is_empty() {
            flush(&mut css_run, &mut h);
            flush(&mut js_run, &mut h);
        }
        pos = next;
    }
    flush(&mut css_run, &mut h);
    flush(&mut js_run, &mut h);
    Some(h)
}

pub(crate) fn enabled() -> bool {
    std::env::var_os("MW_LIVE_DIR").is_none()
        && std::env::var("MW_NO_BUNDLE").ok().as_deref() != Some("1")
}

pub(crate) fn warm(frontend: &Path) {
    if !enabled() {
        return;
    }
    let Some(front_canon) = canonical(frontend) else {
        return;
    };
    if let Ok(mut guard) = store().lock() {
        if guard.is_none() {
            *guard = build_index(&front_canon);
        }
    }
}

pub(crate) fn serve_index(frontend: &Path, if_none_match: Option<&str>) -> Option<StaticReply> {
    let front_canon = canonical(frontend)?;
    let index_sig = file_sig(&front_canon.join("index.html"))?;
    let mut guard = store().lock().ok()?;
    let need_rebuild = match guard.as_mut() {
        Some(c) if c.frontend == front_canon && c.index_sig == index_sig => {
            if c.checked_at.elapsed() < STAT_TTL {
                false
            } else {
                let stale = current_files_sig(&front_canon) != Some(c.files_sig);
                if !stale {
                    c.checked_at = Instant::now();
                }
                stale
            }
        }
        _ => true,
    };
    if need_rebuild {
        *guard = build_index(&front_canon);
    }
    let c = guard.as_ref()?;
    if etag_hit(if_none_match, &c.html_etag) {
        return Some(StaticReply {
            status: 304,
            mime: "text/html; charset=utf-8",
            body: Vec::new(),
            etag: Some(c.html_etag.clone()),
            gzip: false,
            cache_control: "no-cache",
        });
    }
    Some(StaticReply {
        status: 200,
        mime: "text/html; charset=utf-8",
        body: c.html.clone(),
        etag: Some(c.html_etag.clone()),
        gzip: false,
        cache_control: "no-cache",
    })
}

pub(crate) fn serve_bundle(frontend: &Path, key: &str, if_none_match: Option<&str>) -> StaticReply {
    let front_canon = canonical(frontend);
    if let Ok(mut guard) = store().lock() {
        if guard.is_none() {
            if let Some(fc) = front_canon {
                *guard = build_index(&fc);
            }
        }
        if let Some(c) = guard.as_ref() {
            if let Some((body, mime, etag)) = c.bundles.get(key) {
                if etag_hit(if_none_match, etag) {
                    return StaticReply {
                        status: 304,
                        mime,
                        body: Vec::new(),
                        etag: Some(etag.clone()),
                        gzip: false,
                        cache_control: "public, max-age=31536000, immutable",
                    };
                }
                return StaticReply {
                    status: 200,
                    mime,
                    body: body.clone(),
                    etag: Some(etag.clone()),
                    gzip: false,
                    cache_control: "public, max-age=31536000, immutable",
                };
            }
        }
    }
    StaticReply {
        status: 404,
        mime: "text/plain; charset=utf-8",
        body: b"404 Not Found".to_vec(),
        etag: None,
        gzip: false,
        cache_control: "no-store",
    }
}
