//! 在副本上改写路径。彩排重新打开刚生成的 zip；解析时完全不访问当前工程的素材目录。
use super::{
    asset_target, emproject_path, has_wildcard, kernel_build, media_links,
    resolve_wildcard_files, safe_name, urlencode, wildcard_match, App, ProjectDoc,
};
use base64::Engine as _;
use serde_json::{json, Value};
use std::{
    collections::{BTreeSet, HashMap},
    fs::{self, File},
    io::{self, Cursor, Read, Write},
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use zip::{write::SimpleFileOptions as Options, CompressionMethod, ZipArchive, ZipWriter};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}
fn file_like(s: &str) -> bool {
    let s = s.trim();
    !s.is_empty()
        && !s.starts_with('$')
        && !s.starts_with("@builtin/")
        && (s.contains(['/', '\\'])
            || Path::new(s).extension().is_some_and(|x| {
                matches!(
                    x.to_ascii_lowercase().to_str(),
                    Some(
                        "png"
                            | "jpg"
                            | "jpeg"
                            | "webp"
                            | "gif"
                            | "bmp"
                            | "svg"
                            | "mp3"
                            | "ogg"
                            | "wav"
                            | "m4a"
                            | "m4b"
                            | "flac"
                            | "aac"
                            | "aiff"
                            | "aif"
                            | "ttf"
                            | "otf"
                            | "ttc"
                            | "webm"
                            | "mp4"
                            | "mov"
                            | "mkv"
                            | "avi"
                            | "woff"
                            | "woff2"
                            | "apng"
                            | "avif"
                            | "opus"
                            | "wma"
                            | "m4v"
                            | "ogv"
                    )
                )
            }))
}
// 同一份依赖遍历用于收集和复核，含模板嵌套、立绘覆盖、台词直引配音。
fn dependencies(doc: &ProjectDoc) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut add = |s: &str| {
        let s = s.trim_matches(['\'', '"']);
        if file_like(s) {
            out.insert(s.to_owned());
        }
    };
    for link in media_links::collect(doc) {
        add(&link.value);
    }
    out
}
fn internal(src: &str) -> Option<String> {
    for (key, folder) in [("@texture/", "textures"), ("@video/", "videos")] {
        if let Some(name) = src.strip_prefix(key) {
            if !name.is_empty() && !name.contains(['/', '\\', ':']) && !name.starts_with('.') {
                return Some(format!("projects/.moworkshop/{folder}/{name}"));
            }
        }
    }
    None
}
fn portable_key(src: &str, i: usize) -> String {
    let path = Path::new(src);
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let group = match ext.as_str() {
        "mp3" | "ogg" | "wav" | "m4a" | "m4b" | "flac" | "aac" | "opus" | "wma" | "aiff"
        | "aif" => "声音",
        "ttf" | "otf" | "ttc" | "woff" | "woff2" => "字体",
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "ogv" | "m4v" => "视频",
        _ => "图片",
    };
    let stem =
        safe_name(&path.file_stem().unwrap_or_default().to_string_lossy()).replace("..", "-");
    format!(
        "media/{group}/{i:04}-{stem}.{}",
        ext.chars()
            .filter(char::is_ascii_alphanumeric)
            .take(12)
            .collect::<String>()
    )
}
fn remap(doc: &mut ProjectDoc, map: &HashMap<String, String>) {
    for link in media_links::collect(doc).into_iter().rev() {
        if let Some(new) = map.get(&link.value) {
            link.replace(doc, new.clone());
        }
    }
}
const MAX_ARCHIVE_UNPACK_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_ARCHIVE_UPLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_ARCHIVE_CHUNK_BYTES: usize = 16 * 1024 * 1024;
const ARCHIVE_UPLOAD_DIR: &str = ".moworkshop-archive-uploads";

fn unpack_archive<R: io::Read + io::Seek>(root: &Path, arch: &mut ZipArchive<R>) -> Result<usize> {
    let mut total = 0u64;
    for i in 0..arch.len() {
        let mut f = arch.by_index(i)?;
        let relative = f.enclosed_name().ok_or("压缩包路径不合法")?;
        if f.is_symlink()
            || relative
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
            || f.name().contains([':', '\\'])
        {
            return Err("工程包内出现非法路径".into());
        }
        total = total.checked_add(f.size()).ok_or("压缩包过大")?;
        if total > MAX_ARCHIVE_UNPACK_BYTES {
            return Err("工程包解压后超过 2 GB，已拒绝导入".into());
        }
        let dest = root.join(relative);
        if f.is_dir() {
            fs::create_dir_all(&dest)?;
            continue;
        }
        fs::create_dir_all(dest.parent().ok_or("目录错误")?)?;
        let mut target = File::create_new(dest)?;
        if io::copy(&mut f, &mut target)? != f.size() {
            return Err("文件未完整解压".into());
        }
    }
    Ok(arch.len())
}

#[allow(dead_code)]
fn unpack_zip_bytes(root: &Path, bytes: &[u8]) -> Result<usize> {
    let mut arch = ZipArchive::new(Cursor::new(bytes))?;
    unpack_archive(root, &mut arch)
}

fn collect_archive_files(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            collect_archive_files(root, &path, out)?;
        } else if kind.is_file() {
            out.push(path.strip_prefix(root)?.to_path_buf());
        }
    }
    Ok(())
}

fn inspect_archive_reader<R: io::Read + io::Seek>(arch: &mut ZipArchive<R>) -> Result<Value> {
    let mut file = arch
        .by_name("project/project.json")
        .map_err(|_| "不是摸工坊完整工程包：缺少 project/project.json")?;
    if file.size() > 16 * 1024 * 1024 {
        return Err("归档中的 project.json 过大，已拒绝".into());
    }
    let mut raw = Vec::new();
    file.read_to_end(&mut raw)?;
    let doc: ProjectDoc = serde_json::from_slice(&raw).map_err(|e| format!("归档工程无法解析：{e}"))?;
    Ok(json!({ "ok": true, "title": doc.meta.name, "kind": "packzip" }))
}

/// Read only the title from a full archive without extracting anything.
pub(crate) fn inspect_archive(bytes: &[u8]) -> Result<Value> {
    let mut arch = ZipArchive::new(Cursor::new(bytes))?;
    inspect_archive_reader(&mut arch)
}

pub(crate) fn inspect_archive_path(path: &Path) -> Result<Value> {
    let mut arch = ZipArchive::new(File::open(path)?)?;
    inspect_archive_reader(&mut arch)
}

fn import_archive_reader<R: io::Read + io::Seek>(app: &App, arch: &mut ZipArchive<R>) -> Result<Value> {
    let temp = Temporary(app.projects.join(format!(
        ".mw-archive-{}-{}",
        std::process::id(),
        stamp()
    )));
    fs::create_dir(&temp.0)?;
    unpack_archive(&temp.0, arch)?;
    let src = temp.0.join("project");
    let doc_path = src.join("project.json");
    if !doc_path.is_file() {
        return Err("不是摸工坊完整工程包：缺少 project/project.json".into());
    }
    let mut doc: ProjectDoc =
        serde_json::from_slice(&fs::read(&doc_path)?).map_err(|e| format!("归档工程无法解析：{e}"))?;
    let base_name = safe_name(&doc.meta.name);
    let short: String = base_name.chars().take(52).collect();
    let base = format!("{}-完整归档", short.trim_end_matches('-'));
    let mut target = base.clone();
    let mut seq = 2usize;
    while emproject_path(&app.projects, &target).exists() || app.projects.join(&target).exists() {
        if seq > 999 {
            return Err("同名归档副本过多，请先清理 projects 目录".into());
        }
        target = format!("{base}-{seq}");
        seq += 1;
    }

    let internal_root = src.join("projects").join(".moworkshop");
    let mut rels = Vec::new();
    collect_archive_files(&internal_root, &internal_root, &mut rels)?;
    let mut copies = Vec::new();
    for rel in rels {
        let from = internal_root.join(&rel);
        let dest = app.projects.join(".moworkshop").join(&rel);
        if dest.is_file() {
            if fs::read(&from)? != fs::read(&dest)? {
                return Err(format!(
                    "完整归档里的素材库文件 {} 与本机已有文件内容不同，请先备份或重命名本机同名文件再导入",
                    rel.display()
                ).into());
            }
        } else if dest.exists() {
            return Err(format!("素材库目标路径被占用：{}", rel.display()).into());
        } else {
            copies.push((from, dest));
        }
    }
    let mut created = Vec::new();
    for (from, dest) in copies {
        if let Some(parent) = dest.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                for p in &created {
                    let _ = fs::remove_file(p);
                }
                return Err(format!("创建素材库目录失败：{e}").into());
            }
        }
        if let Err(e) = fs::copy(&from, &dest) {
            for p in &created {
                let _ = fs::remove_file(p);
            }
            return Err(format!("复制归档素材库文件失败：{e}").into());
        }
        created.push(dest);
    }
    doc.meta.name = target.clone();
    fs::write(&doc_path, serde_json::to_vec_pretty(&doc)?)?;
    let _ = fs::remove_dir_all(src.join("projects"));
    let dest_dir = app.projects.join(&target);
    if let Err(e) = fs::rename(&src, &dest_dir) {
        for p in &created {
            let _ = fs::remove_file(p);
        }
        return Err(format!("放置完整归档工程失败：{e}").into());
    }
    Ok(json!({ "ok": true, "name": target, "title": target, "path": dest_dir.to_string_lossy() }))
}

/// Import a full pack ZIP as a new legacy-folder project copy. Existing projects and
/// conflicting shared-library assets are never overwritten.
pub(crate) fn import_archive(app: &App, bytes: &[u8]) -> Result<Value> {
    let mut arch = ZipArchive::new(Cursor::new(bytes))?;
    import_archive_reader(app, &mut arch)
}

pub(crate) fn import_archive_path(app: &App, path: &Path) -> Result<Value> {
    let mut arch = ZipArchive::new(File::open(path)?)?;
    import_archive_reader(app, &mut arch)
}

struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn archive_upload_valid_id(id: &str) -> bool {
    id.starts_with('u') && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn archive_upload_dir(app: &App) -> PathBuf {
    app.projects.join(ARCHIVE_UPLOAD_DIR)
}

fn archive_upload_path(app: &App, id: &str) -> PathBuf {
    archive_upload_dir(app).join(format!("{id}.part"))
}

fn cleanup_stale_archive_uploads(root: &Path) {
    let now = SystemTime::now();
    if let Ok(rd) = fs::read_dir(root) {
        for entry in rd.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            let stale = meta
                .modified()
                .ok()
                .and_then(|m| now.duration_since(m).ok())
                .is_some_and(|d| d.as_secs() > 24 * 3600);
            if stale {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

pub(crate) fn archive_upload_begin(app: &App, filename: &str, size: u64) -> std::result::Result<Value, String> {
    let label = Path::new(filename)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    if label.is_empty() {
        return Err("缺少完整归档文件名".into());
    }
    if size == 0 {
        return Err("完整归档为空".into());
    }
    if size > MAX_ARCHIVE_UPLOAD_BYTES {
        return Err("完整归档超过 2 GB 上限".into());
    }
    let root = archive_upload_dir(app);
    fs::create_dir_all(&root).map_err(|e| format!("创建上传临时目录失败：{e}"))?;
    cleanup_stale_archive_uploads(&root);
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = format!(
        "u{:x}-{:x}",
        stamp(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    File::create_new(archive_upload_path(app, &id))
        .map_err(|e| format!("创建上传临时文件失败：{e}"))?;
    Ok(json!({ "ok": true, "id": id, "size": size, "filename": label }))
}

pub(crate) fn archive_upload_chunk(
    app: &App,
    id: &str,
    offset: u64,
    data: &str,
) -> std::result::Result<Value, String> {
    if !archive_upload_valid_id(id) {
        return Err("上传编号不合法".into());
    }
    if data.is_empty() {
        return Err("上传分块为空".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| "上传分块不是合法 base64".to_string())?;
    if bytes.is_empty() || bytes.len() > MAX_ARCHIVE_CHUNK_BYTES {
        return Err("上传分块大小不合法".into());
    }
    let path = archive_upload_path(app, id);
    let current = fs::metadata(&path)
        .map_err(|_| "上传会话不存在或已结束".to_string())?
        .len();
    if current != offset {
        return Err("上传分块顺序不正确".into());
    }
    let next = offset
        .checked_add(bytes.len() as u64)
        .ok_or("完整归档过大")?;
    if next > MAX_ARCHIVE_UPLOAD_BYTES {
        return Err("完整归档超过 2 GB 上限".into());
    }
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .map_err(|e| format!("打开上传临时文件失败：{e}"))?;
    file.write_all(&bytes)
        .map_err(|e| format!("写入上传分块失败：{e}"))?;
    Ok(json!({ "ok": true, "bytes": next }))
}

pub(crate) fn archive_upload_inspect(app: &App, id: &str) -> std::result::Result<Value, String> {
    if !archive_upload_valid_id(id) {
        return Err("上传编号不合法".into());
    }
    let path = archive_upload_path(app, id);
    if !path.is_file() {
        return Err("上传会话不存在或已结束".into());
    }
    let mut info = inspect_archive_path(&path).map_err(|e| e.to_string())?;
    info["uploadId"] = json!(id);
    Ok(info)
}

pub(crate) fn archive_upload_finish(app: &App, id: &str) -> std::result::Result<Value, String> {
    if !archive_upload_valid_id(id) {
        return Err("上传编号不合法".into());
    }
    let path = archive_upload_path(app, id);
    if !path.is_file() {
        return Err("上传会话不存在或已结束".into());
    }
    let result = import_archive_path(app, &path).map_err(|e| e.to_string());
    let _ = fs::remove_file(&path);
    result
}

pub(crate) fn archive_upload_cancel(app: &App, id: &str) -> std::result::Result<Value, String> {
    if !archive_upload_valid_id(id) {
        return Err("上传编号不合法".into());
    }
    let path = archive_upload_path(app, id);
    let removed = if path.is_file() {
        fs::remove_file(&path).map_err(|e| format!("清理上传临时文件失败：{e}"))?;
        true
    } else {
        false
    };
    Ok(json!({ "ok": true, "removed": removed }))
}

fn unpack(root: &Path, zip: &Path) -> Result<usize> {
    let mut arch = ZipArchive::new(File::open(zip)?)?;
    let mut size = 0u64;
    for i in 0..arch.len() {
        let mut f = arch.by_index(i)?;
        let relative = f.enclosed_name().ok_or("压缩包路径不合法")?;
        if f.is_symlink()
            || relative
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
            || f.name().contains([':', '\\'])
        {
            return Err("工程包内出现非法路径".into());
        }
        let dest = root.join(relative);
        if f.is_dir() {
            fs::create_dir_all(&dest)?;
            continue;
        }
        fs::create_dir_all(dest.parent().ok_or("目录错误")?)?;
        let mut target = File::create_new(dest)?;
        size = size.checked_add(f.size()).ok_or("压缩包过大")?;
        if io::copy(&mut f, &mut target)? != f.size() {
            return Err("文件未完整解压".into());
        }
    }
    Ok(arch.len())
}
fn rehearse(zip: &Path, skipped: &[String]) -> Result<Value> {
    let folder = zip.parent().ok_or("缺少工程目录")?.join(format!(
        ".mw-check-{}-{}",
        std::process::id(),
        stamp()
    ));
    fs::create_dir(&folder)?;
    let temp = Temporary(folder);
    let count = unpack(&temp.0, zip)?;
    let project = temp.0.join("project");
    let copy: ProjectDoc = serde_json::from_slice(&fs::read(project.join("project.json"))?)?;
    let b = kernel_build(&copy);
    let mut missing = BTreeSet::from_iter(skipped.iter().cloned());
    let refs = dependencies(&copy);
    for src in &refs {
        if has_wildcard(src) {
            let pat_name = src.rsplit(['/', '\\']).next().unwrap_or(src);
            let ok = src
                .strip_prefix("@/media/")
                .and_then(|s| Path::new(s).parent())
                .map(|rel_dir| project.join("media").join(rel_dir))
                .is_some_and(|dir| {
                    dir.strip_prefix(&temp.0)
                        .is_ok_and(|r| r.components().all(|x| matches!(x, Component::Normal(_))))
                        && fs::read_dir(&dir).is_ok_and(|rd| {
                            rd.flatten().any(|e| {
                                e.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
                                    && wildcard_match(pat_name, &e.file_name().to_string_lossy())
                            })
                        })
                });
            if !ok {
                missing.insert(src.clone());
            }
            continue;
        }
        let file = internal(src).map(|p| temp.0.join(p)).or_else(|| {
            src.strip_prefix("@/media/")
                .map(|s| project.join("media").join(s))
        });
        let ok = file.is_some_and(|p| {
            p.strip_prefix(&temp.0)
                .is_ok_and(|rel| rel.components().all(|x| matches!(x, Component::Normal(_))))
                && p.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
        });
        if !ok {
            missing.insert(src.clone());
        }
    }
    let errors = b
        .diagnostics
        .errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    fs::remove_dir_all(&temp.0)?;
    Ok(
        json!({"passed":missing.is_empty()&&errors.is_empty(),"missing":missing,"errors":errors,"entries":count,"references":refs.len(),"lines":copy.rgl.lines().count(),"cleaned":true}),
    )
}
pub(super) fn pack(app: &App, mut doc: ProjectDoc) -> Result<Value> {
    let name = format!("{}-打包.zip", safe_name(&doc.meta.name).replace("..", "-"));
    let path = app.projects.join(&name);
    let tmp = app.projects.join(format!(".pack-{}.partial", stamp()));
    let mut output = ZipWriter::new(File::create_new(&tmp)?);
    let mut skipped = vec![];
    let mut map = HashMap::new();
    let mut manifest = vec![];
    let storage = Options::default()
        .compression_method(CompressionMethod::Stored)
        .large_file(true);
    let text = Options::default().compression_method(CompressionMethod::Deflated);
    let result = (|| -> Result<()> {
        let mut owners = std::collections::BTreeMap::<String, BTreeSet<String>>::new();
        for link in media_links::collect(&doc) {
            if file_like(&link.value) {
                owners.entry(link.value).or_default().insert(link.name);
            }
        }
        for src in owners.keys().cloned() {
            if has_wildcard(&src) {
                let Ok(files) = resolve_wildcard_files(app, &src) else {
                    skipped.push(src);
                    continue;
                };
                if files.is_empty() {
                    skipped.push(src);
                    continue;
                }
                let seq_dir = format!("media/序列/{:04}", manifest.len() + 1);
                let pat_name = src.rsplit(['/', '\\']).next().unwrap_or(&src);
                map.insert(src.clone(), format!("@/{seq_dir}/{pat_name}"));
                let mut total_bytes = 0u64;
                for p in files {
                    let Ok(mut file) = File::open(&p) else {
                        continue;
                    };
                    if !file.metadata()?.is_file() || file.metadata()?.len() == 0 {
                        continue;
                    }
                    let fname = p
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    let packed = format!("project/{seq_dir}/{fname}");
                    output.start_file(&packed, storage)?;
                    total_bytes += io::copy(&mut file, &mut output)?;
                }
                let names = owners
                    .get(&src)
                    .map(|v| v.iter().cloned().collect::<Vec<_>>())
                    .unwrap_or_default();
                manifest.push(json!({"name":names.join("、"),"packed":format!("project/{seq_dir}/{pat_name}"),"bytes":total_bytes}));
                continue;
            }
            let Ok(p) = asset_target(app, &src) else {
                skipped.push(src);
                continue;
            };
            let Ok(mut file) = File::open(&p) else {
                skipped.push(src);
                continue;
            };
            if !file.metadata()?.is_file() || file.metadata()?.len() == 0 {
                skipped.push(src);
                continue;
            }
            let packed = internal(&src).unwrap_or_else(|| {
                let key = portable_key(&src, manifest.len() + 1);
                map.insert(src.clone(), format!("@/{key}"));
                format!("project/{key}")
            });
            output.start_file(&packed, storage)?;
            let bytes = io::copy(&mut file, &mut output)?;
            let names = owners
                .get(&src)
                .map(|v| v.iter().cloned().collect::<Vec<_>>())
                .unwrap_or_default();
            manifest.push(json!({"name":names.join("、"),"packed":packed,"bytes":bytes}));
        }
        remap(&mut doc, &map);
        for (key,data) in [("project/project.json",serde_json::to_string_pretty(&doc)?),("project/script.rgl",doc.rgl.clone()),("project/media.txt",doc.media.clone()),("project/characters.tsv",doc.chars.clone()),
            ("project/README.txt",format!("解压后，将 project 文件夹改为一个未占用的工程名（例如 {}）放到摸工坊的 projects 里。有 projects/.moworkshop 素材时，请合并该文件夹到程序同名目录，不覆盖已有文件。随后用「打开工程」载入。",safe_name(&doc.meta.name))),
            ("media-index.json",serde_json::to_string_pretty(&json!({"project":doc.meta.name,"packed":manifest.len(),"media":manifest,"missing":skipped.len()}))?)] {
            output.start_file(key,text)?;output.write_all(data.as_bytes())?;
        }
        output.finish()?.sync_all()?;
        fs::rename(&tmp, &path)?;
        Ok(())
    })();
    if let Err(err) = result {
        let _ = fs::remove_file(tmp);
        return Err(err);
    }
    let report = rehearse(&path, &skipped).unwrap_or_else(
        |e| json!({"passed":false,"errors":[format!("未能完成解压彩排：{e}")],"missing":skipped}),
    );
    Ok(
        json!({"ok":true,"name":name,"path":path.to_string_lossy(),"bytes":fs::metadata(&path)?.len(),"files":manifest.len(),"skipped":skipped,"rehearsal":report,"downloadUrl":format!("/api/pack/download?name={}",urlencode(&name))}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_offline() {
        let temp = std::env::temp_dir().join(format!("mw-pack-test-{}", stamp()));
        fs::create_dir(&temp).unwrap();
        let root = Temporary(temp);
        let mut doc = moworkshop_kernel::project::sample_doc();
        doc.rgl = "[KP]:离线彩排".into();
        doc.media
            .push_str("\n海报 = Animation(filepath='D:/offline/海报.png')\n");
        let app = App {
            frontend: root.0.clone(),
            projects: root.0.clone(),
            last: Default::default(),
            preview: Default::default(),
            current_root: std::sync::Mutex::new(Some(root.0.clone())),
            asset_roots: std::sync::Mutex::new(vec![root.0.clone()]),
            source_files: Default::default(),
            search_roots: vec![],
            rgpj: Default::default(),
            started: std::time::Instant::now(),
        };
        let before = pack(&app, doc.clone()).unwrap();
        assert_eq!(before["rehearsal"]["passed"], false);
        assert!(!before["rehearsal"]["missing"]
            .as_array()
            .unwrap()
            .is_empty());
        fs::write(root.0.join("海报.png"), b"test-media").unwrap();
        doc.media = doc.media.replace("D:/offline/", "@/");
        let expected_title = doc.meta.name.clone();
        let expected_rgl = doc.rgl.clone();
        let after = pack(&app, doc).unwrap();
        assert_eq!(after["rehearsal"]["passed"], true, "{after}");
        assert!(fs::read_dir(&root.0)
            .unwrap()
            .flatten()
            .all(|e| !e.file_name().to_string_lossy().starts_with(".mw-check")));

        // 完整归档 ZIP：只看标题不落盘；导入时生成新副本，原工程和同名目标不被覆盖。
        let archive_bytes = fs::read(after["path"].as_str().unwrap()).unwrap();
        let inspected = inspect_archive(&archive_bytes).unwrap();
        assert_eq!(inspected["title"], json!(expected_title));
        let imported = import_archive(&app, &archive_bytes).unwrap();
        let imported_name = imported["name"].as_str().unwrap();
        assert!(imported_name.contains("完整归档"), "{imported}");
        let loaded = crate::load_project(&app.projects, imported_name).unwrap();
        assert_eq!(loaded.meta.name, imported_name);
        assert_eq!(loaded.rgl, expected_rgl);
        let imported_dir = app.projects.join(imported_name);
        assert!(imported_dir.join("project.json").is_file());
        assert!(imported_dir.join("media").is_dir());
        assert!(!imported_dir.join("projects").exists());
        assert!(inspect_archive(b"not a zip").is_err());

        // 自定义战斗立绘、每一帧序列图都要随工程走，缺一张也要指出。
        let images = app.projects.join(".moworkshop/textures");
        fs::create_dir_all(&images).unwrap();
        let mut battle = moworkshop_kernel::project::sample_doc();
        battle.media.clear();
        battle.portraits.clear();
        let log = json!({"version":3,"map":{"cols":9,"rows":6,"src":"@texture/arena.png"},"cast":[{"id":1,"name":"小白","src":"bai-normal","hp":100,"x":-1,"z":0},
            {"id":2,"name":"立牌","src":"@texture/role.png","hp":80,"x":1,"z":0}],
            "skills":[{"id":1,"name":"星环","style":"frames","castFrames":["@texture/pre.png"],"flightFrames":["@texture/fly.png"],"frames":["@texture/1.png","@texture/2.png"]}],
            "moves":[{"id":1,"round":1,"actor":1,"target":2,"skill":1,"amount":10,"ms":1800,"shot":"orbit"}]});
        let board = json!({"版本":2,"帧率":30,"图层":[{"编号":1,"类型":"场景","素材":"black","关键帧":[[0,960,540]],"battleLog":log}]});
        battle.rgl = format!("<compose>:name=战斗,time=(0,54),data={board}");
        for n in ["arena.png", "role.png", "1.png", "pre.png", "fly.png"] {
            fs::write(images.join(n), b"sample").unwrap();
        }
        let incomplete = pack(&app, battle.clone()).unwrap();
        assert_eq!(
            incomplete["skipped"],
            json!(["@texture/2.png"]),
            "{incomplete}"
        );
        fs::write(images.join("2.png"), b"sample").unwrap();
        let complete = pack(&app, battle).unwrap();
        assert_eq!(complete["files"], 6, "{complete}");
        assert_eq!(complete["rehearsal"]["passed"], true, "{complete}");
        let internal_bytes = fs::read(complete["path"].as_str().unwrap()).unwrap();
        let imported_internal = import_archive(&app, &internal_bytes).unwrap();
        let internal_name = imported_internal["name"].as_str().unwrap();
        assert!(internal_name.contains("完整归档"), "{imported_internal}");
        assert!(app.projects.join(internal_name).join("project.json").is_file());
        assert!(images.join("arena.png").is_file());

        // 通配符帧序列打包与彩排验证
        let mut seq_doc = moworkshop_kernel::project::sample_doc();
        seq_doc.rgl = "[KP]:通配符序列测试\n".into();
        seq_doc.media = "AnimSeq = Animation(filepath='@/sp_[0-9].png')\n".into();
        fs::write(root.0.join("sp_1.png"), b"f1").unwrap();
        fs::write(root.0.join("sp_2.png"), b"f2").unwrap();
        let seq_pack = pack(&app, seq_doc).unwrap();
        assert_eq!(seq_pack["rehearsal"]["passed"], true, "{seq_pack}");
    }
}
