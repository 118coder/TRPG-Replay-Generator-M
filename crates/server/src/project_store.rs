//! 本机工程存档（`.emprojects`）的读写、封套编解码、批处理与新建/删除集。
use super::{emproject_v3, normalize_zorder, safe_name, ProjectDoc};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};


const EMPROJECT_EXT: &str = "emprojects";

/// 单个工程文件：`projects/<safe_name>.emprojects`。
/// 旧版本按文件夹保存（`projects/<name>/project.json` 等），读取/列表仍兼容。
pub(crate) fn emproject_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{}.{}", safe_name(name), EMPROJECT_EXT))
}

/// 工程来源：返回 `(相对素材根目录, 当前工程文件路径)`。
/// 新单文件位于 projects 根目录；旧文件夹以它自己的目录为根。
pub(crate) fn project_source_path(dir: &Path, name: &str) -> (PathBuf, PathBuf) {
    let file = emproject_path(dir, name);
    if file.is_file() {
        (dir.to_path_buf(), file)
    } else {
        let root = dir.join(safe_name(name));
        let legacy = root.join("project.json");
        (root, legacy)
    }
}

fn normalize_project_doc(mut doc: ProjectDoc) -> ProjectDoc {
    doc.config.zorder = normalize_zorder(&doc.config.zorder);
    doc
}

#[allow(dead_code)]
pub(crate) const EMPROJECT_MAGIC: &[u8] = emproject_v3::MAGIC_V3;

/// v2/v3 文件共享区：整个工程的项目信息、画布配置、媒体表、角色表与立绘映射只在这里存一份。
pub(crate) fn emproject_shared(doc: &ProjectDoc) -> Value {
    json!({
        "meta": doc.meta,
        "config": doc.config,
        "media": doc.media,
        "chars": doc.chars,
        "portraits": doc.portraits,
    })
}

/// `.emprojects` v3 容器：魔数 + Flags + 长度/CRC32/解压上限 + 未压缩头 + gzip 正文。
fn encode_emproject_container(
    payload: &Value,
    header: &Value,
    has_manifest: bool,
) -> Result<Vec<u8>, String> {
    emproject_v3::encode_v3(payload, header, has_manifest)
}

pub(crate) fn decode_emproject_container(bytes: &[u8]) -> Result<String, String> {
    emproject_v3::decode_container(bytes).map(|(text, _)| text)
}

#[allow(dead_code)]
pub(crate) fn emproject_header(bytes: &[u8]) -> Option<Value> {
    emproject_v3::read_header_bytes(bytes)
}

pub(crate) fn emproject_bytes_with_manifest(
    doc: &ProjectDoc,
    base_dir: Option<&Path>,
    prev_manifest: Option<&[emproject_v3::AssetEntry]>,
) -> Result<Vec<u8>, String> {
    let normalized = normalize_project_doc(doc.clone());
    let manifest = emproject_v3::build_asset_manifest(
        std::iter::once(&normalized),
        base_dir,
        prev_manifest,
    );
    let has_manifest = !manifest.is_empty();
    let payload = json!({
        "format": "emprojects",
        "version": 3,
        "encoding": "gzip",
        "episode": "",
        "episodes": [],
        "project": emproject_shared(&normalized),
        "doc": { "rgl": normalized.rgl, "overrides": normalized.overrides },
        "assetManifest": manifest,
    });
    let header = json!({
        "format": "emprojects",
        "version": 3,
        "encoding": "gzip",
        "title": normalized.meta.name,
        "episode": "",
        "episodes": [],
        "episodeCount": 0,
        "hasScript": !normalized.rgl.trim().is_empty(),
        "assetCount": manifest.len(),
        "portable": true,
    });
    encode_emproject_container(&payload, &header, has_manifest)
}

pub(crate) fn emproject_bytes(doc: &ProjectDoc) -> Result<Vec<u8>, String> {
    emproject_bytes_with_manifest(doc, None, None)
}

/// 完整多集工程封套：project 为全工程共享区，docs 每集只保存 rgl / overrides，manifest 记录便携素材清单。
#[derive(Default)]
pub(crate) struct ProjectBundle {
    pub(crate) doc: ProjectDoc,
    pub(crate) episode: String,
    pub(crate) episodes: Vec<String>,
    pub(crate) docs: std::collections::BTreeMap<String, ProjectDoc>,
    pub(crate) manifest: Vec<emproject_v3::AssetEntry>,
}

fn v2_episode_doc(shared: &ProjectDoc, item: &Value) -> ProjectDoc {
    let mut doc = shared.clone();
    if let Some(rgl) = item.get("rgl").and_then(Value::as_str) {
        doc.rgl = rgl.to_string();
    }
    if let Some(ov) = item.get("overrides") {
        if let Ok(v) = serde_json::from_value(ov.clone()) {
            doc.overrides = v;
        }
    }
    normalize_project_doc(doc)
}

pub(crate) fn parse_project_bundle(text: &str) -> Result<ProjectBundle, String> {
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("工程文件损坏：{}", e))?;
    let version = value.get("version").and_then(Value::as_u64).unwrap_or(1);
    let mut docs = std::collections::BTreeMap::new();
    let (doc, episode, raw_order) = if version >= 2 && value.get("project").is_some() {
        let shared: ProjectDoc = serde_json::from_value(
            value.get("project").cloned().unwrap_or(Value::Null),
        )
        .map_err(|e| format!("工程文件损坏：{}", e))?;
        let shared = normalize_project_doc(shared);
        if let Some(map) = value.get("docs").and_then(Value::as_object) {
            for (name, item) in map {
                if item.is_object() {
                    docs.insert(name.clone(), v2_episode_doc(&shared, item));
                }
            }
        }
        let fallback = value
            .get("doc")
            .filter(|v| v.is_object())
            .map(|item| v2_episode_doc(&shared, item))
            .unwrap_or(shared);
        let ep = value
            .get("episode")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let order: Vec<String> = value
            .get("episodes")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        (fallback, ep, order)
    } else {
        let raw = value.get("doc").unwrap_or(&value);
        let doc = normalize_project_doc(
            serde_json::from_value(raw.clone()).map_err(|e| format!("工程文件损坏：{}", e))?,
        );
        if let Some(map) = value.get("docs").and_then(Value::as_object) {
            for (name, item) in map {
                if let Ok(d) = serde_json::from_value::<ProjectDoc>(item.clone()) {
                    docs.insert(name.clone(), normalize_project_doc(d));
                }
            }
        }
        let raw_order: Vec<String> = value
            .get("episodes")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let episode = value
            .get("episode")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        (doc, episode, raw_order)
    };
    let mut episode = episode;
    if !episode.is_empty() {
        docs.entry(episode.clone()).or_insert_with(|| doc.clone());
    }
    let mut episodes = Vec::new();
    let keys: Vec<String> = docs.keys().cloned().collect();
    for name in raw_order.into_iter().chain(keys) {
        if docs.contains_key(&name) && !episodes.iter().any(|x| x == &name) {
            episodes.push(name);
        }
    }
    if episode.is_empty() && !episodes.is_empty() {
        episode = episodes[0].clone();
    }
    let current = if !episode.is_empty() {
        docs.get(&episode).cloned().unwrap_or(doc)
    } else {
        doc
    };
    let manifest = emproject_v3::parse_manifest(&value);
    Ok(ProjectBundle {
        doc: current,
        episode,
        episodes,
        docs,
        manifest,
    })
}

pub(crate) fn emproject_bundle_bytes_with_manifest(
    doc: &ProjectDoc,
    episode: &str,
    episodes: &[String],
    docs: &std::collections::BTreeMap<String, ProjectDoc>,
    base_dir: Option<&Path>,
    prev_manifest: Option<&[emproject_v3::AssetEntry]>,
) -> Result<Vec<u8>, String> {
    let normalized = normalize_project_doc(doc.clone());
    let current_ep = if episode.trim().is_empty() {
        "剧本".to_string()
    } else {
        episode.trim().to_string()
    };
    let mut all_docs = docs.clone();
    all_docs.insert(current_ep.clone(), normalized.clone());
    let mut order: Vec<String> = Vec::new();
    for name in episodes
        .iter()
        .map(String::as_str)
        .chain(std::iter::once(current_ep.as_str()))
    {
        if !name.is_empty()
            && all_docs.contains_key(name)
            && !order.iter().any(|x| x == name)
        {
            order.push(name.to_string());
        }
    }
    for name in all_docs.keys() {
        if !order.iter().any(|x| x == name) {
            order.push(name.clone());
        }
    }
    let mut ep_docs = serde_json::Map::new();
    let mut normalized_docs: Vec<ProjectDoc> = Vec::with_capacity(order.len());
    let mut has_script = false;
    for name in &order {
        if let Some(d) = all_docs.get(name) {
            let d = normalize_project_doc(d.clone());
            if !d.rgl.trim().is_empty() {
                has_script = true;
            }
            ep_docs.insert(
                name.clone(),
                json!({ "rgl": d.rgl, "overrides": d.overrides }),
            );
            normalized_docs.push(d);
        }
    }
    let manifest = emproject_v3::build_asset_manifest(
        normalized_docs.iter(),
        base_dir,
        prev_manifest,
    );
    let has_manifest = !manifest.is_empty();
    let payload = json!({
        "format": "emprojects",
        "version": 3,
        "encoding": "gzip",
        "episode": current_ep,
        "episodes": order,
        "project": emproject_shared(&normalized),
        "docs": Value::Object(ep_docs),
        "assetManifest": manifest,
    });
    let header = json!({
        "format": "emprojects",
        "version": 3,
        "encoding": "gzip",
        "title": normalized.meta.name,
        "episode": current_ep,
        "episodes": order,
        "episodeCount": order.len(),
        "hasScript": has_script,
        "assetCount": manifest.len(),
        "portable": true,
    });
    encode_emproject_container(&payload, &header, has_manifest)
}

pub(crate) fn emproject_bundle_bytes(
    doc: &ProjectDoc,
    episode: &str,
    episodes: &[String],
    docs: &std::collections::BTreeMap<String, ProjectDoc>,
) -> Result<Vec<u8>, String> {
    emproject_bundle_bytes_with_manifest(doc, episode, episodes, docs, None, None)
}

fn parse_project_text(text: &str) -> Result<ProjectDoc, String> {
    parse_project_bundle(text).map(|b| b.doc)
}

fn project_title(raw: &Value, fallback: &str) -> String {
    let doc = raw.get("doc").unwrap_or(raw);
    doc.get("meta")
        .and_then(|m| m.get("name"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(fallback)
        .to_string()
}

pub(crate) fn list_projects(dir: &Path) -> Vec<Value> {
    let mut out = vec![];
    let mut seen = std::collections::BTreeSet::new();
    let mut legacy = vec![];
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let file_name = e.file_name().to_string_lossy().to_string();
            if file_name.starts_with('.') {
                continue;
            }
            let path = e.path();
            let kind = e.file_type().ok();
            let is_file = kind.is_some_and(|t| t.is_file());
            let is_dir = kind.is_some_and(|t| t.is_dir());
            if is_file
                && path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case(EMPROJECT_EXT))
            {
                let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().to_string())
                else {
                    continue;
                };
                if stem.is_empty() || stem.starts_with('.') {
                    continue;
                }
                // 有界头部读取：仅读 v3/v2 头部字节，不解压、不读取多 MB 正文。
                let head = emproject_v3::read_header_file(&path);
                let (title, has_script, version, asset_count, portable) = if let Some(h) = head {
                    let title = h
                        .get("title")
                        .and_then(Value::as_str)
                        .filter(|v| !v.trim().is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| stem.clone());
                    let has = h.get("hasScript").and_then(Value::as_bool).unwrap_or(false);
                    let ver = h.get("version").and_then(Value::as_u64).unwrap_or(2);
                    let ac = h.get("assetCount").and_then(Value::as_u64).unwrap_or(0);
                    let port = h.get("portable").and_then(Value::as_bool).unwrap_or(false);
                    (title, has, ver, ac, port)
                } else {
                    // 旧 v1 纯文本 .emprojects：有界读取小型明文文件（<= 2 MiB）。
                    let text = emproject_v3::read_v1_list_text(&path);
                    let doc = text.as_deref().and_then(|t| parse_project_text(t).ok());
                    let meta: Option<Value> =
                        text.as_deref().and_then(|t| serde_json::from_str(t).ok());
                    let title = meta
                        .as_ref()
                        .map(|v| project_title(v, &stem))
                        .unwrap_or_else(|| stem.clone());
                    let has = doc.as_ref().is_some_and(|d| !d.rgl.trim().is_empty());
                    (title, has, 1, 0, false)
                };
                let updated = e
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .map(|t| {
                        t.duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0)
                    })
                    .unwrap_or(0);
                seen.insert(stem.to_lowercase());
                out.push(json!({
                    "name": stem,
                    "title": title,
                    "updated": updated,
                    "hasScript": has_script,
                    "format": "emprojects",
                    "version": version,
                    "assetCount": asset_count,
                    "portable": portable,
                    "file": format!("{}.{}", stem, EMPROJECT_EXT),
                    "path": path.to_string_lossy(),
                }));
            } else if is_dir {
                legacy.push((file_name, path));
            }
        }
    }
    for (name, folder) in legacy {
        if seen.contains(&name.to_lowercase()) {
            continue;
        }
        let meta = fs::read_to_string(folder.join("project.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok());
        let updated = fs::metadata(folder.join("project.json"))
            .ok()
            .and_then(|m| m.modified().ok())
            .map(|t| {
                t.duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0)
            })
            .unwrap_or(0);
        out.push(json!({
            "name": name,
            "title": meta.as_ref().map(|v| project_title(v, &name)).unwrap_or_else(|| name.clone()),
            "updated": updated,
            "hasScript": folder.join("script.rgl").exists(),
            "format": "legacy",
            "file": name,
            "path": folder.to_string_lossy(),
        }));
    }
    out.sort_by(|a, b| {
        b["updated"]
            .as_u64()
            .unwrap_or(0)
            .cmp(&a["updated"].as_u64().unwrap_or(0))
    });
    out
}

const BACKUP_DIR: &str = ".moworkshop-backups";
const BACKUP_MIN_GAP_SECS: u64 = 60;

fn backup_dir(dir: &Path, name: &str) -> PathBuf {
    dir.join(BACKUP_DIR).join(safe_name(name))
}

fn epoch_secs(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn valid_backup_id(id: &str) -> bool {
    id.starts_with("backup-")
        && id.ends_with(".emprojects")
        && id.len() <= 120
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        && !id.contains("..")
}

fn backup_entries(root: &Path) -> Vec<(PathBuf, String, u64, u64)> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(root) {
        for entry in rd.flatten() {
            let id = entry.file_name().to_string_lossy().to_string();
            if !valid_backup_id(&id) {
                continue;
            }
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let created = meta.modified().map(epoch_secs).unwrap_or(0);
            out.push((path, id, created, meta.len()));
        }
    }
    out.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.1.cmp(&a.1)));
    out
}

/// Keep recent 8 backups; thin older ones to one per hour (up to 6), then one per day (up to 6).
fn prune_project_backups(root: &Path) -> Result<(), String> {
    let entries = backup_entries(root);
    let mut keep: HashSet<PathBuf> = HashSet::new();
    for (path, _, _, _) in entries.iter().take(8) {
        keep.insert(path.clone());
    }
    let mut hours = HashSet::new();
    let mut added_hours = 0usize;
    for (path, _, created, _) in entries.iter().skip(8) {
        if added_hours >= 6 {
            break;
        }
        if hours.insert(created / 3600) {
            keep.insert(path.clone());
            added_hours += 1;
        }
    }
    let mut days = HashSet::new();
    let mut added_days = 0usize;
    for (path, _, created, _) in entries.iter().skip(8) {
        if added_days >= 6 {
            break;
        }
        if keep.contains(path) {
            continue;
        }
        if days.insert(created / 86400) {
            keep.insert(path.clone());
            added_days += 1;
        }
    }
    for (path, _, _, _) in entries {
        if !keep.contains(&path) {
            let _ = fs::remove_file(path);
        }
    }
    Ok(())
}

fn create_project_backup(dir: &Path, name: &str, old: &[u8]) -> Result<Option<String>, String> {
    let root = backup_dir(dir, name);
    fs::create_dir_all(&root).map_err(|e| format!("创建备份目录失败：{e}"))?;
    let entries = backup_entries(&root);
    let now = epoch_secs(SystemTime::now());
    if let Some((_, _, created, _)) = entries.first() {
        if now.saturating_sub(*created) < BACKUP_MIN_GAP_SECS {
            return Ok(None);
        }
    }
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = NEXT.fetch_add(1, Ordering::Relaxed);
    let id = format!("backup-{millis}-{seq}.emprojects");
    let target = root.join(&id);
    let tmp = root.join(format!(".tmp-{id}"));
    fs::write(&tmp, old).map_err(|e| format!("写入旧版本备份失败：{e}"))?;
    if let Err(e) = fs::rename(&tmp, &target) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("落盘旧版本备份失败：{e}"));
    }
    prune_project_backups(&root)?;
    Ok(Some(id))
}

/// List automatic server-side backups of one project, newest first.
pub(crate) fn list_project_backups(dir: &Path, name: &str) -> Vec<Value> {
    backup_entries(&backup_dir(dir, name))
        .into_iter()
        .map(|(_, id, created, bytes)| json!({ "id": id, "bytes": bytes, "created": created }))
        .collect()
}

/// Restore one backup as a new local project copy. Never overwrites an existing project.
pub(crate) fn restore_project_backup(
    dir: &Path,
    name: &str,
    id: &str,
    as_name: &str,
) -> Result<Value, String> {
    if !valid_backup_id(id) {
        return Err("备份编号不合法".into());
    }
    let source = backup_dir(dir, name).join(id);
    if !source.is_file() {
        return Err("磁盘备份不存在或已被清理".into());
    }
    let bytes = fs::read(&source).map_err(|e| format!("读取磁盘备份失败：{e}"))?;
    let text = decode_emproject_container(&bytes).map_err(|e| format!("备份文件损坏：{e}"))?;
    let bundle = parse_project_bundle(&text).map_err(|e| format!("备份工程无法解析：{e}"))?;
    let target = if as_name.trim().is_empty() {
        let base_name = safe_name(name);
        let short: String = base_name.chars().take(52).collect();
        let base = format!("{}-磁盘备份", short.trim_end_matches('-'));
        let mut candidate = base.clone();
        let mut seq = 2usize;
        while emproject_path(dir, &candidate).exists() {
            if seq > 999 {
                return Err("同名备份副本过多，请先清理或指定副本名".into());
            }
            candidate = format!("{base}-{seq}");
            seq += 1;
        }
        candidate
    } else {
        let candidate = safe_name(as_name);
        if emproject_path(dir, &candidate).exists() {
            return Err("同名工程已存在，请换一个名称".into());
        }
        candidate
    };
    let path = write_emproject_atomic(dir, &target, &bytes)?;
    Ok(json!({
        "ok": true,
        "name": target,
        "title": bundle.doc.meta.name,
        "path": path,
        "episodes": bundle.episodes,
        "backup": id,
    }))
}

pub(crate) fn write_emproject_atomic(dir: &Path, name: &str, bytes: &[u8]) -> Result<String, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = emproject_path(dir, name);
    if path.is_file() {
        let old = fs::read(&path).map_err(|e| format!("读取旧工程以便备份失败：{e}"))?;
        if old != bytes {
            let _ = create_project_backup(dir, name, &old)
                .map_err(|e| format!("写入前备份旧工程失败，已中止保存：{e}"))?;
        }
    }
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let tmp = dir.join(format!(
        ".emproject-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    if let Err(e) = fs::write(&tmp, bytes) {
        let _ = fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    if let Err(e) = fs::rename(&tmp, &path) {
        let _ = fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(path.to_string_lossy().to_string())
}

pub(crate) fn save_project(dir: &Path, name: &str, doc: &ProjectDoc) -> Result<String, String> {
    let existing_manifest = emproject_path(dir, name)
        .is_file()
        .then(|| fs::read(emproject_path(dir, name)).ok())
        .flatten()
        .and_then(|b| decode_emproject_container(&b).ok())
        .and_then(|t| parse_project_bundle(&t).ok())
        .map(|b| b.manifest);
    let bytes = emproject_bytes_with_manifest(doc, None, existing_manifest.as_deref())?;
    write_emproject_atomic(dir, name, &bytes)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn save_project_bundle_with_manifest(
    dir: &Path,
    name: &str,
    doc: &ProjectDoc,
    episode: &str,
    episodes: &[String],
    docs: &std::collections::BTreeMap<String, ProjectDoc>,
    base_dir: Option<&Path>,
    prev_manifest: Option<&[emproject_v3::AssetEntry]>,
) -> Result<String, String> {
    let bytes = emproject_bundle_bytes_with_manifest(
        doc,
        episode,
        episodes,
        docs,
        base_dir,
        prev_manifest,
    )?;
    write_emproject_atomic(dir, name, &bytes)
}

#[allow(dead_code)]
pub(crate) fn save_project_bundle(
    dir: &Path,
    name: &str,
    doc: &ProjectDoc,
    episode: &str,
    episodes: &[String],
    docs: &std::collections::BTreeMap<String, ProjectDoc>,
) -> Result<String, String> {
    let existing_manifest = emproject_path(dir, name)
        .is_file()
        .then(|| fs::read(emproject_path(dir, name)).ok())
        .flatten()
        .and_then(|b| decode_emproject_container(&b).ok())
        .and_then(|t| parse_project_bundle(&t).ok())
        .map(|b| b.manifest);
    save_project_bundle_with_manifest(
        dir,
        name,
        doc,
        episode,
        episodes,
        docs,
        None,
        existing_manifest.as_deref(),
    )
}

/// MCP/新建副本：只新建 `.emprojects`，同名文件已存在时拒绝，不覆盖。
pub(crate) fn create_project(dir: &Path, name: &str, doc: &ProjectDoc) -> Result<String, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = emproject_path(dir, name);
    let bytes = emproject_bytes(doc)?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "无法新建副本，请换名：同名工程已存在".to_string()
            } else {
                format!("无法新建副本，请换名：{e}")
            }
        })?;
    if let Err(e) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(format!("无法新建副本，请换名：{e}"));
    }
    Ok(path.to_string_lossy().to_string())
}

pub(crate) fn load_project_bundle_with_meta(
    dir: &Path,
    name: &str,
    episode: Option<&str>,
) -> Result<(ProjectBundle, emproject_v3::ContainerMeta), String> {
    let file = emproject_path(dir, name);
    let bytes = if file.is_file() {
        fs::read(&file).map_err(|_| "工程不存在".to_string())?
    } else {
        let folder = dir.join(safe_name(name));
        fs::read(folder.join("project.json")).map_err(|_| "工程不存在".to_string())?
    };
    let (text, meta) = emproject_v3::decode_container(&bytes)?;
    let mut bundle = parse_project_bundle(&text)?;
    if let Some(want) = episode.filter(|s| !s.trim().is_empty()) {
        if let Some(doc) = bundle.docs.get(want).cloned() {
            bundle.doc = doc;
            bundle.episode = want.to_string();
        } else if !bundle.docs.is_empty() {
            return Err(format!("剧集不存在：{want}"));
        }
    }
    Ok((bundle, meta))
}

pub(crate) fn load_project_bundle(
    dir: &Path,
    name: &str,
    episode: Option<&str>,
) -> Result<ProjectBundle, String> {
    load_project_bundle_with_meta(dir, name, episode).map(|(b, _)| b)
}

#[allow(dead_code)]
pub(crate) fn load_project(dir: &Path, name: &str) -> Result<ProjectDoc, String> {
    load_project_bundle(dir, name, None).map(|b| b.doc)
}

/// 对完整多集 `.emprojects` 调整剧本顺序或删除整集（保留至少一集）。
pub(crate) fn update_project_bundle_episodes(
    dir: &Path,
    name: &str,
    action: &str,
    episode: &str,
    order: &[String],
) -> Result<(ProjectBundle, bool), String> {
    let bytes_opt = {
        let file = emproject_path(dir, name);
        if file.is_file() {
            Some(fs::read(&file).map_err(|e| e.to_string())?)
        } else {
            None
        }
    };
    let Some(bytes) = bytes_opt else {
        return Err("本地工程不存在或不是完整多集工程".into());
    };
    let text = decode_emproject_container(&bytes)?;
    let mut bundle = parse_project_bundle(&text)?;
    if bundle.docs.len() <= 1 && bundle.episodes.len() <= 1 {
        return Err("当前工程只有一集，没有可调整的剧本列表".into());
    }
    match action {
        "reorder" => {
            let mut next_order = Vec::new();
            for e in order {
                if bundle.docs.contains_key(e) && !next_order.contains(e) {
                    next_order.push(e.clone());
                }
            }
            bundle.episodes = next_order;
            for key in bundle.docs.keys() {
                if !bundle.episodes.contains(key) {
                    bundle.episodes.push(key.clone());
                }
            }
            Ok((bundle, true))
        }
        "delete" => {
            if !bundle.docs.contains_key(episode) {
                return Ok((bundle, false));
            }
            if bundle.docs.len() <= 1 {
                return Err("至少保留一个剧本".into());
            }
            bundle.docs.remove(episode);
            bundle.episodes.retain(|e| e != episode);
            if bundle.episode == episode {
                bundle.episode = bundle.episodes.first().cloned().unwrap_or_default();
                if let Some(doc) = bundle.docs.get(&bundle.episode) {
                    bundle.doc = doc.clone();
                }
            }
            Ok((bundle, true))
        }
        _ => Err("action 仅支持 reorder / delete".into()),
    }
}

#[cfg(test)]
mod backup_tests {
    use super::*;

    #[test]
    fn rolling_project_backup_restores_as_copy_without_overwriting() {
        let root = std::env::temp_dir().join(format!("mw-project-backup-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut doc = moworkshop_kernel::project::sample_doc();
        doc.meta.name = "备份测试".into();
        save_project(&root, "备份测试", &doc).unwrap();
        let first_rgl = doc.rgl.clone();
        doc.rgl.push_str("\n# 第二版");
        save_project(&root, "备份测试", &doc).unwrap();

        let backups = list_project_backups(&root, "备份测试");
        assert_eq!(backups.len(), 1);
        let id = backups[0]["id"].as_str().unwrap();
        assert!(restore_project_backup(&root, "备份测试", id, "备份测试").is_err());

        let restored = restore_project_backup(&root, "备份测试", id, "").unwrap();
        let copy_name = restored["name"].as_str().unwrap();
        assert!(copy_name.contains("备份"));
        let loaded = load_project(&root, copy_name).unwrap();
        assert_eq!(loaded.rgl, first_rgl);
        let current = load_project(&root, "备份测试").unwrap();
        assert!(current.rgl.contains("# 第二版"));
        let listed = list_projects(&root);
        assert_eq!(listed.len(), 2);
        assert!(listed.iter().all(|p| p["name"].as_str() != Some(BACKUP_DIR)));
        let _ = fs::remove_dir_all(&root);
    }
}
