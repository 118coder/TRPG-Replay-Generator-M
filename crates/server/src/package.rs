//! 便携工程打包：ZIP 内是标准 `.emprojects` + 同目录 media，解压后直接打开 `.emprojects`。
use super::{
    asset_target, has_wildcard, kernel_build, media_links, resolve_wildcard_files, safe_name,
    urlencode, wildcard_match, App, ProjectBundle, ProjectDoc,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeSet, HashMap},
    fs::{self, File},
    io,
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

fn internal_portable_key(src: &str) -> Option<String> {
    for (key, folder) in [("@texture/", "textures"), ("@video/", "videos")] {
        if let Some(name) = src.strip_prefix(key) {
            if !name.is_empty() && !name.contains(['/', '\\', ':']) && !name.starts_with('.') {
                return Some(format!("media/{folder}/{name}"));
            }
        }
    }
    None
}

fn media_folder_label(type_key: &str) -> &str {
    match type_key {
        "Animation" => "立绘",
        "Background" => "背景",
        "Bubble" => "气泡",
        "Text" => "字体",
        "Audio" => "音频",
        "Pos" => "位置",
        other => other,
    }
}

/// 解析 `doc.media` 中 `# mw-folders: <json>` 注释，返回 `(素材名 -> 分类目录名)`。
/// 例如 `Animation` 下的文件夹 `小明` 映射为 `立绘-小明`。
fn parse_media_folders(media_text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in media_text.lines() {
        let Some(rest) = line.trim().strip_prefix("# mw-folders:") else {
            continue;
        };
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(rest.trim()) else {
            break;
        };
        for (type_key, list) in map {
            let Some(arr) = list.as_array() else {
                continue;
            };
            let cat = safe_name(media_folder_label(&type_key)).replace("..", "-");
            for item in arr {
                let Some(folder_name) = item.get("name").and_then(Value::as_str) else {
                    continue;
                };
                let folder_safe = safe_name(folder_name.trim()).replace("..", "-");
                if folder_safe.is_empty() {
                    continue;
                }
                let dir = format!("{cat}-{folder_safe}");
                let Some(members) = item.get("items").and_then(Value::as_array) else {
                    continue;
                };
                for m in members {
                    if let Some(m_name) = m.as_str() {
                        let m_name = m_name.trim();
                        if !m_name.is_empty() {
                            out.entry(m_name.to_owned()).or_insert_with(|| dir.clone());
                        }
                    }
                }
            }
        }
        break;
    }
    out
}

fn portable_key(src: &str, i: usize, folder: Option<&str>) -> String {
    let path = Path::new(src);
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let group = match folder {
        Some(dir) if !dir.is_empty() => dir,
        _ => match ext.as_str() {
            "mp3" | "ogg" | "wav" | "m4a" | "m4b" | "flac" | "aac" | "opus" | "wma" | "aiff"
            | "aif" => "声音",
            "ttf" | "otf" | "ttc" | "woff" | "woff2" => "字体",
            "mp4" | "mkv" | "webm" | "mov" | "avi" | "ogv" | "m4v" => "视频",
            _ => "图片",
        },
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

struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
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

fn collect_staging_files(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            collect_staging_files(root, &path, out)?;
        } else if kind.is_file() {
            out.push(path.strip_prefix(root)?.to_path_buf());
        }
    }
    Ok(())
}

fn add_zip_file(
    output: &mut ZipWriter<File>,
    disk: &Path,
    inside: &str,
    compress: bool,
) -> Result<()> {
    let options = if compress {
        Options::default()
            .compression_method(CompressionMethod::Deflated)
            .large_file(true)
    } else {
        Options::default()
            .compression_method(CompressionMethod::Stored)
            .large_file(true)
    };
    output.start_file(inside, options)?;
    let mut file = File::open(disk)?;
    io::copy(&mut file, output)?;
    Ok(())
}

fn find_emproject(root: &Path) -> Option<PathBuf> {
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                dirs.push(path);
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("emprojects"))
            {
                return Some(path);
            }
        }
    }
    None
}

fn rehearse(zip: &Path, skipped: &[String], expected: &ProjectBundle) -> Result<Value> {
    let folder = zip.parent().ok_or("缺少工程目录")?.join(format!(
        ".mw-check-{}-{}",
        std::process::id(),
        stamp()
    ));
    fs::create_dir(&folder)?;
    let temp = Temporary(folder);
    let count = unpack(&temp.0, zip)?;
    let emproject = find_emproject(&temp.0).ok_or("便携工程 ZIP 中没有 .emprojects 工程文件")?;
    let root = emproject.parent().ok_or("工程文件没有所在文件夹")?;
    let bytes = fs::read(&emproject)?;
    let text = crate::decode_emproject_container(&bytes)?;
    let mut bundle = crate::parse_project_bundle(&text)?;
    if bundle.episodes != expected.episodes || bundle.episode != expected.episode {
        return Err("解压后剧本目录或当前集不一致".into());
    }
    let mut refs = BTreeSet::new();
    for ep in &bundle.episodes {
        let d = &bundle.docs[ep];
        if d.rgl != expected.docs[ep].rgl || d.overrides != expected.docs[ep].overrides {
            return Err(format!("解压后剧本「{ep}」内容不一致").into());
        }
        refs.extend(dependencies(d));
    }
    let manifest = bundle.manifest.clone();
    let _ = crate::emproject_v3::auto_resolve_bundle(&mut bundle, &manifest, Some(root), true);
    let mut missing = BTreeSet::from_iter(skipped.iter().cloned());
    for src in &refs {
        let s = src.trim_matches(['\'', '"']);
        if has_wildcard(s) {
            let pat = s.rsplit(['/', '\\']).next().unwrap_or(s);
            let dir = s
                .strip_prefix("@/")
                .and_then(|p| Path::new(p).parent())
                .map(|p| root.join(p));
            let ok = dir.is_some_and(|d| {
                d.is_dir()
                    && fs::read_dir(&d).is_ok_and(|rd| {
                        rd.flatten().any(|e| {
                            e.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
                                && wildcard_match(pat, &e.file_name().to_string_lossy())
                        })
                    })
            });
            if !ok {
                missing.insert(s.to_string());
            }
        } else if let Some(name) = s.strip_prefix("@texture/") {
            if !root.join("media/textures").join(name).is_file() {
                missing.insert(s.to_string());
            }
        } else if let Some(name) = s.strip_prefix("@video/") {
            if !root.join("media/videos").join(name).is_file() {
                missing.insert(s.to_string());
            }
        } else if let Some(rest) = s.strip_prefix("@/") {
            if !root.join(rest).is_file() {
                missing.insert(s.to_string());
            }
        } else if file_like(s) {
            missing.insert(s.to_string());
        }
    }
    let mut errors = vec![];
    let mut lines = 0;
    for ep in &bundle.episodes {
        let doc = &bundle.docs[ep];
        lines += doc.rgl.lines().count();
        errors.extend(
            kernel_build(doc)
                .diagnostics
                .errors
                .iter()
                .map(|e| format!("{ep}：{e}")),
        );
    }
    let passed = missing.is_empty() && errors.is_empty();
    fs::remove_dir_all(&temp.0)?;
    Ok(json!({
        "passed": passed,
        "missing": missing,
        "errors": errors,
        "entries": count,
        "references": refs.len(),
        "episodes":bundle.episodes,"episodeCount":bundle.episodes.len(),
        "lines": lines,
        "cleaned": true,
    }))
}

pub(super) fn pack(app: &App, mut bundle: ProjectBundle) -> Result<Value> {
    let doc = &bundle.doc;
    let folder = safe_name(&doc.meta.name).replace("..", "-");
    let zip_name = format!("{folder}-便携工程.zip");
    let path = app.projects.join(&zip_name);
    let tmp = app.projects.join(format!(".pack-{}.partial", stamp()));
    let staging = Temporary(app.projects.join(format!(
        ".mw-portable-{}-{}",
        std::process::id(),
        stamp()
    )));
    fs::create_dir(&staging.0)?;

    let mut skipped = vec![];
    let mut map = HashMap::new();
    let mut manifest = vec![];
    let mut owners = std::collections::BTreeMap::<String, BTreeSet<String>>::new();
    let mut folder_by_src = HashMap::<String, String>::new();
    let mut by_file = HashMap::<PathBuf, String>::new();
    for ep in &bundle.episodes {
        let ep_doc = &bundle.docs[ep];
        let folders = parse_media_folders(&ep_doc.media);
        for link in media_links::collect(ep_doc) {
            if file_like(&link.value) {
                owners
                    .entry(link.value.clone())
                    .or_default()
                    .insert(format!("{ep} · {}", link.name));
                if let Some(dir) = folders.get(link.name.trim()) {
                    // 立绘文件夹优先：同一文件同时被立绘与其他位置引用时优先归入 `立绘-xxx`。
                    let replace = match folder_by_src.get(&link.value) {
                        None => true,
                        Some(cur) => !cur.starts_with("立绘-") && dir.starts_with("立绘-"),
                    };
                    if replace {
                        folder_by_src.insert(link.value.clone(), dir.clone());
                    }
                }
            }
        }
    }
    for src in owners.keys().cloned() {
        let names = owners
            .get(&src)
            .map(|v| v.iter().cloned().collect::<Vec<_>>())
            .unwrap_or_default()
            .join("、");
        let target_folder = folder_by_src.get(&src).map(String::as_str);
        if has_wildcard(&src) {
            let Ok(files) = resolve_wildcard_files(app, &src) else {
                skipped.push(src);
                continue;
            };
            if files.is_empty() {
                skipped.push(src);
                continue;
            }
            let seq_dir = match target_folder {
                Some(dir) if !dir.is_empty() => format!("media/{dir}/序列-{:04}", manifest.len() + 1),
                _ => format!("media/序列/{:04}", manifest.len() + 1),
            };
            let pat_name = src.rsplit(['/', '\\']).next().unwrap_or(&src);
            map.insert(src.clone(), format!("@/{seq_dir}/{pat_name}"));
            let mut total_bytes = 0u64;
            for p in files {
                let Ok(meta) = fs::metadata(&p) else { continue };
                if !meta.is_file() || meta.len() == 0 {
                    continue;
                }
                let fname = p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let rel = format!("{seq_dir}/{fname}");
                let dest = staging.0.join(&rel);
                fs::create_dir_all(dest.parent().ok_or("目录错误")?)?;
                fs::copy(&p, &dest)?;
                total_bytes += meta.len();
            }
            manifest.push(
                json!({"name":names,"packed":format!("{seq_dir}/{pat_name}"),"bytes":total_bytes}),
            );
            continue;
        }
        let Ok(p) = asset_target(app, &src) else {
            skipped.push(src);
            continue;
        };
        let Ok(meta) = fs::metadata(&p) else {
            skipped.push(src);
            continue;
        };
        if !meta.is_file() || meta.len() == 0 {
            skipped.push(src);
            continue;
        }
        let (portable, keep_ref) = match internal_portable_key(&src) {
            Some(key) => (key, true),
            None => (portable_key(&src, manifest.len() + 1, target_folder), false),
        };
        if !keep_ref {
            let key = fs::canonicalize(&p)?;
            if let Some(existing) = by_file.get(&key) {
                map.insert(src, format!("@/{existing}"));
                if let Some(entry) = manifest.iter_mut().find(|e| e["packed"] == *existing) {
                    entry["name"] = json!(format!(
                        "{}、{names}",
                        entry["name"].as_str().unwrap_or_default()
                    ));
                }
                continue;
            }
            by_file.insert(key, portable.clone());
        }
        let dest = staging.0.join(&portable);
        fs::create_dir_all(dest.parent().ok_or("目录错误")?)?;
        fs::copy(&p, &dest)?;
        // @texture / @video 是内核校验的共享素材库键，保持引用不变；打开时自动补进本机素材库。
        if !keep_ref {
            map.insert(src.clone(), format!("@/{portable}"));
        }
        manifest.push(json!({"name":names,"packed":portable,"bytes":meta.len()}));
    }
    for part in bundle.docs.values_mut() {
        remap(part, &map);
    }
    bundle.doc = bundle.docs[&bundle.episode].clone();
    let doc = &bundle.doc;
    let emproject_name = format!("{folder}.emprojects");
    let emproject_bytes = bundle.encode(Some(&staging.0), None)?;
    fs::write(staging.0.join(&emproject_name), &emproject_bytes)?;
    let media_count = manifest.len();
    let readme = format!(
        "摸工坊便携工程：{}\n\n请保持本文件夹完整，不要只移动 .emprojects 文件。\n打开方法：进入本文件夹，直接打开 {}；也可以把 {} 拖进摸工坊，或在「打开工程文件」中选择它。\n普通素材在 media 里（已在媒体库归入文件夹的素材会按「分类-文件夹名」自动分类存放，如 media/立绘-小明）；战斗/演出台贴图在 media/textures，视频在 media/videos，打开时软件会自动补进本机素材库（不覆盖已有同名文件）。\n软件会自动定位同目录素材；如果仍找不到，会按素材索引里的内容指纹在附近查找。\n",
        doc.meta.name, emproject_name, emproject_name
    );
    fs::write(staging.0.join("README.txt"), readme)?;
    let index = json!({
        "project": doc.meta.name, "episode":bundle.episode,"episodes":bundle.episodes,
        "folder": folder,
        "projectFile": emproject_name,
        "mediaCount": media_count,
        "skipped": &skipped,
        "media": &manifest,
    });
    fs::write(
        staging.0.join("素材索引.json"),
        serde_json::to_string_pretty(&index)?,
    )?;

    let result = (|| -> Result<Value> {
        let mut output = ZipWriter::new(File::create_new(&tmp)?);
        let mut rels = Vec::new();
        collect_staging_files(&staging.0, &staging.0, &mut rels)?;
        rels.sort();
        for rel in rels {
            let rel = rel.to_string_lossy().replace('\\', "/");
            let inside = format!("{folder}/{rel}");
            let compress =
                rel.ends_with(".emprojects") || rel.ends_with(".json") || rel.ends_with(".txt");
            add_zip_file(&mut output, &staging.0.join(&rel), &inside, compress)?;
        }
        output.finish()?.sync_all()?;
        let report = rehearse(&tmp, &skipped, &bundle)?;
        fs::rename(&tmp, &path)?;
        Ok(report)
    })();
    let report = result.inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })?;
    Ok(json!({
        "ok": true,
        "name": zip_name,
        "path": path.to_string_lossy(),
        "bytes": fs::metadata(&path)?.len(),
        "files": media_count,
        "skipped": skipped,
        "rehearsal": report,
        "downloadUrl": format!("/api/pack/download?name={}", urlencode(&zip_name)),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(app: &App, doc: ProjectDoc) -> Result<Value> {
        super::pack(app, ProjectBundle::single(doc, crate::DEFAULT_EPISODE))
    }

    fn open_zip_rehearsal(app: &App, zip_path: &Path) -> Value {
        let out = Temporary(app.projects.join(format!(".mw-test-open-{}", stamp())));
        fs::create_dir(&out.0).unwrap();
        unpack(&out.0, zip_path).unwrap();
        let em = find_emproject(&out.0).expect("便携 ZIP 里应有 .emprojects");
        let prev = app.current_root.lock().ok().and_then(|g| g.clone());
        let opened = crate::open_emproject_path(app, &em, None).unwrap();
        if let Ok(mut g) = app.current_root.lock() {
            *g = prev;
        }
        assert_eq!(opened["ok"], true);
        assert_eq!(opened["bundle"], true);
        opened
    }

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
        let after = pack(&app, doc).unwrap();
        assert_eq!(after["rehearsal"]["passed"], true, "{after}");
        assert!(after["name"].as_str().unwrap().ends_with("-便携工程.zip"));
        assert_eq!(after["files"], 1);
        assert!(fs::read_dir(&root.0)
            .unwrap()
            .flatten()
            .all(|e| !e.file_name().to_string_lossy().starts_with(".mw-check")));
        let zip_path = PathBuf::from(after["path"].as_str().unwrap());
        let mut arch = ZipArchive::new(File::open(&zip_path).unwrap()).unwrap();
        let names: Vec<String> = (0..arch.len())
            .map(|i| arch.by_index(i).unwrap().name().to_string())
            .collect();
        let folder = safe_name(&expected_title);
        assert!(
            names.contains(&format!("{folder}/{folder}.emprojects")),
            "{names:?}"
        );
        assert!(
            names
                .iter()
                .any(|n| n.starts_with(&format!("{folder}/media/"))),
            "{names:?}"
        );
        assert!(names.contains(&format!("{folder}/README.txt")));
        assert!(names.contains(&format!("{folder}/素材索引.json")));
        let opened = open_zip_rehearsal(&app, &zip_path);
        assert_eq!(
            opened["doc"]["meta"]["name"].as_str(),
            Some(expected_title.as_str())
        );
        assert!(opened["doc"]["rgl"]
            .as_str()
            .unwrap_or("")
            .contains("离线彩排"));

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
        let opened = open_zip_rehearsal(&app, Path::new(complete["path"].as_str().unwrap()));
        assert!(
            opened["doc"]["rgl"]
                .as_str()
                .unwrap_or("")
                .contains("@texture/arena.png"),
            "{opened}"
        );
        let complete_path = PathBuf::from(complete["path"].as_str().unwrap());
        let mut batch = ZipArchive::new(File::open(&complete_path).unwrap()).unwrap();
        let packed: Vec<String> = (0..batch.len())
            .map(|i| batch.by_index(i).unwrap().name().to_string())
            .collect();
        assert!(
            packed
                .iter()
                .any(|n| n.ends_with("/media/textures/arena.png")),
            "{packed:?}"
        );

        // 通配符帧序列打包与彩排验证
        let mut seq_doc = moworkshop_kernel::project::sample_doc();
        seq_doc.rgl = "[KP]:通配符序列测试\n".into();
        seq_doc.media = "AnimSeq = Animation(filepath='@/sp_[0-9].png')\n".into();
        fs::write(root.0.join("sp_1.png"), b"f1").unwrap();
        fs::write(root.0.join("sp_2.png"), b"f2").unwrap();
        let seq_pack = pack(&app, seq_doc).unwrap();
        assert_eq!(seq_pack["rehearsal"]["passed"], true, "{seq_pack}");
    }

    #[test]
    fn folders_classify_packed_media_paths() {
        let temp = std::env::temp_dir().join(format!("mw-pack-folder-{}", stamp()));
        fs::create_dir(&temp).unwrap();
        let root = Temporary(temp);
        fs::write(root.0.join("xm_daily.png"), b"xm1").unwrap();
        fs::write(root.0.join("cls_day.png"), b"bg1").unwrap();
        fs::write(root.0.join("loose.png"), b"l1").unwrap();
        fs::write(root.0.join("f_1.png"), b"s1").unwrap();
        fs::write(root.0.join("f_2.png"), b"s2").unwrap();
        let mut doc = moworkshop_kernel::project::sample_doc();
        doc.meta.name = "分类打包测试".into();
        doc.rgl = "[小明]:测试\n".into();
        doc.portraits.clear();
        doc.media = [
            "小明.日常 = Animation(filepath='@/xm_daily.png')",
            "小明.序列 = Animation(filepath='@/f_[0-9].png')",
            "教室_白 = Background(filepath='@/cls_day.png')",
            "零散 = Animation(filepath='@/loose.png')",
            r#"# mw-folders: {"Animation":[{"id":"f1","name":"小明","items":["小明.日常","小明.序列"]}],"Background":[{"id":"f2","name":"教室","items":["教室_白"]}]}"#,
        ]
        .join("\n");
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
        let packed = pack(&app, doc).unwrap();
        assert_eq!(packed["rehearsal"]["passed"], true, "{packed}");
        let zip_path = PathBuf::from(packed["path"].as_str().unwrap());
        let mut arch = ZipArchive::new(File::open(&zip_path).unwrap()).unwrap();
        let names: Vec<String> = (0..arch.len())
            .map(|i| arch.by_index(i).unwrap().name().to_string())
            .collect();
        assert!(
            names.iter().any(|n| n.contains("/media/立绘-小明/") && n.ends_with("-xm_daily.png")),
            "{names:?}"
        );
        assert!(
            names.iter().any(|n| n.contains("/media/立绘-小明/序列-") && n.ends_with("/f_1.png")),
            "{names:?}"
        );
        assert!(
            names.iter().any(|n| n.contains("/media/背景-教室/") && n.ends_with("-cls_day.png")),
            "{names:?}"
        );
        assert!(
            names.iter().any(|n| n.contains("/media/图片/") && n.ends_with("-loose.png")),
            "{names:?}"
        );
        let opened = open_zip_rehearsal(&app, &zip_path);
        assert!(opened["doc"]["media"]
            .as_str()
            .unwrap_or("")
            .contains("# mw-folders:"));
    }
}
