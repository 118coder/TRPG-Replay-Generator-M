//! 演出台预设/指令存档、ffprobe 探测与演出参数归一化辅助。
use super::{krender, perf, App};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;

struct CachedPerfCatalog {
    projects: PathBuf,
    sig: Option<(u64, u128)>,
    etag: String,
    body: Vec<u8>,
}

fn perf_catalog_cache() -> &'static Mutex<Option<CachedPerfCatalog>> {
    static C: OnceLock<Mutex<Option<CachedPerfCatalog>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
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

/// 预序列化 `/api/perf/catalog` JSON 并附带强 ETag（随 `presets.json` 大小/时间自动失效）。
pub(crate) fn perf_catalog_reply(
    app: &App,
    if_none_match: Option<&str>,
) -> super::asset_serve::StaticReply {
    let sig = file_sig(&presets_path(app));
    if let Ok(guard) = perf_catalog_cache().lock() {
        if let Some(hit) = guard.as_ref() {
            if hit.projects == app.projects && hit.sig == sig {
                if super::asset_serve::etag_matches(if_none_match, &hit.etag) {
                    return super::asset_serve::StaticReply {
                        status: 304,
                        mime: "application/json; charset=utf-8",
                        body: Vec::new(),
                        etag: Some(hit.etag.clone()),
                        gzip: false,
                        cache_control: "no-cache",
                    };
                }
                return super::asset_serve::StaticReply {
                    status: 200,
                    mime: "application/json; charset=utf-8",
                    body: hit.body.clone(),
                    etag: Some(hit.etag.clone()),
                    gzip: false,
                    cache_control: "no-cache",
                };
            }
        }
    }
    let cat = perf::catalog_json();
    let body = serde_json::to_vec(&json!({
        "ok": true,
        "groups": cat["groups"],
        "effects": cat["effects"],
        "commands": perf::builtin_commands(),
        "items": catalog_items(app),
    }))
    .unwrap_or_else(|_| b"{\"ok\":false}".to_vec());
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in &body {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    let etag = format!("\"mw-pc-{h:016x}\"");
    if let Ok(mut guard) = perf_catalog_cache().lock() {
        *guard = Some(CachedPerfCatalog {
            projects: app.projects.clone(),
            sig,
            etag: etag.clone(),
            body: body.clone(),
        });
    }
    if super::asset_serve::etag_matches(if_none_match, &etag) {
        return super::asset_serve::StaticReply {
            status: 304,
            mime: "application/json; charset=utf-8",
            body: Vec::new(),
            etag: Some(etag),
            gzip: false,
            cache_control: "no-cache",
        };
    }
    super::asset_serve::StaticReply {
        status: 200,
        mime: "application/json; charset=utf-8",
        body,
        etag: Some(etag),
        gzip: false,
        cache_control: "no-cache",
    }
}


// ---- 演出台的预设 / 指令存储：工程目录下的 .moworkshop\presets.json（跨工程共用） ----

pub(crate) fn presets_path(app: &App) -> PathBuf {
    app.projects.join(".moworkshop").join("presets.json")
}

pub(crate) fn load_presets(app: &App) -> Vec<Value> {
    let text = fs::read_to_string(presets_path(app)).unwrap_or_default();
    serde_json::from_str::<Value>(&text)
        .ok()
        .and_then(|v| v.get("items").and_then(|i| i.as_array()).cloned())
        .unwrap_or_default()
}

/// 内置预设/模板 + 用户保存的预设/指令/模板；同 id 时用户版本覆盖内置（便于将来升级或改参数）。
pub(crate) fn catalog_items(app: &App) -> Vec<Value> {
    let user = load_presets(app);
    let user_ids: std::collections::HashSet<&str> = user
        .iter()
        .filter_map(|x| x.get("id").and_then(Value::as_str))
        .collect();
    let mut out: Vec<Value> = perf::builtin_items()
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter(|x| {
                    x.get("id")
                        .and_then(Value::as_str)
                        .is_some_and(|id| !user_ids.contains(id))
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    out.extend(user);
    out
}

pub(crate) fn builtin_item_exists(id: &str) -> bool {
    perf::builtin_items()
        .as_array()
        .is_some_and(|arr| arr.iter().any(|x| x.get("id").and_then(Value::as_str) == Some(id)))
}

pub(crate) fn save_presets(app: &App, items: &[Value]) -> Result<(), String> {
    let path = presets_path(app);
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    // 先写临时文件再改名：写一半断电也不会把存档写坏
    let tmp = path.with_extension("json.tmp");
    fs::write(
        &tmp,
        serde_json::to_vec_pretty(&json!({ "version": 1, "items": items })).unwrap_or_default(),
    )
    .map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// ffprobe：环境变量 MW_FFPROBE > 与 ffmpeg 同目录 > PATH
pub(crate) fn find_ffprobe() -> Option<PathBuf> {
    static FOUND: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    if let Some(p) = FOUND.get() {
        return Some(p.clone());
    }
    let p = detect_ffprobe()?;
    let _ = FOUND.set(p.clone());
    Some(p)
}

fn detect_ffprobe() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = vec![];
    let explicit = std::env::var("MW_FFPROBE").unwrap_or_default();
    if !explicit.is_empty() {
        candidates.push(PathBuf::from(explicit));
    }
    if let Some(ffmpeg) = krender::find_ffmpeg() {
        if ffmpeg != Path::new("ffmpeg") {
            if let Some(dir) = ffmpeg.parent() {
                candidates.push(dir.join(if cfg!(windows) {
                    "ffprobe.exe"
                } else {
                    "ffprobe"
                }));
            }
        }
    }
    candidates.push(PathBuf::from("ffprobe"));
    candidates.into_iter().find(|p| {
        krender::media_command(p)
            .arg("-version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    })
}

/// 演出参数统一成文字：界面传来的可能是数字（300）也可能是文字（"300"），都按文字处理。
pub(crate) fn perf_params(value: Option<&Value>) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    if let Some(map) = value.and_then(|v| v.as_object()) {
        for (k, v) in map {
            let s = match v {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                Value::Bool(b) => {
                    if *b {
                        "1".into()
                    } else {
                        "0".into()
                    }
                }
                _ => continue,
            };
            out.insert(k.clone(), s);
        }
    }
    out
}
