//! Work only on the pathurl fields emitted by our xmeml writer. No external XML/DTD resolution.
use super::*;
use base64::Engine;
use std::collections::{BTreeMap, BTreeSet};

fn media_path(url: &str) -> Option<String> {
    let encoded = url.strip_prefix("file://localhost/")?;
    if !encoded.is_ascii() {
        return None;
    }
    let path = url_decode(encoded);
    if path.is_empty() || path.contains(['\0', '\r', '\n']) || path.starts_with(['/', '\\']) {
        return None;
    }
    #[cfg(not(windows))]
    if Path::new("/").join(&path).is_file() {
        return Some(format!("/{path}"));
    }
    Some(path)
}

fn allowed(p: &Path) -> bool {
    let ext = p
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    p.is_file()
        && matches!(
            ext.as_str(),
            "png"
                | "jpg"
                | "jpeg"
                | "webp"
                | "gif"
                | "bmp"
                | "avif"
                | "tiff"
                | "tif"
                | "psd"
                | "apng"
                | "wav"
                | "flac"
                | "mp3"
                | "ogg"
                | "m4a"
                | "m4b"
                | "aac"
                | "wma"
                | "opus"
                | "aif"
                | "aiff"
                | "mp4"
                | "mov"
                | "avi"
                | "mkv"
                | "webm"
                | "m4v"
        )
}

// Keep extension and original name, prefix with a stable index for case-insensitive file systems.
fn local_name(index: usize, p: &Path) -> String {
    let stem = safe_name(&p.file_stem().unwrap_or_default().to_string_lossy());
    let ext = p.extension().unwrap_or_default().to_string_lossy();
    format!("{index:04}-{stem}.{ext}")
}
fn rewrite(xml: &str, urls: &BTreeMap<&str, String>) -> Result<String, String> {
    let mut out = String::with_capacity(xml.len());
    let mut parts = xml.split("<pathurl>");
    out.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let (url, tail) = part.split_once("</pathurl>").ok_or("素材地址不完整")?;
        out.push_str("<pathurl>");
        out.push_str(urls.get(url).ok_or("素材未完成收集")?);
        out.push_str("</pathurl>");
        out.push_str(tail);
    }
    Ok(out)
}

pub(super) fn run(app: &App, req: &Value) -> Result<Value, String> {
    if req["action"] == "recheck" {
        let path = req["path"].as_str().filter(|s| !s.is_empty()).ok_or("缺少重查路径")?;
        let ok = asset_target(app, path).is_ok_and(|file| allowed(&file));
        return Ok(json!({"ok":true,"checked":1,"available":ok}));
    }
    let xml = req["xml"]
        .as_str()
        .filter(|s| s.contains("<xmeml version=\"4\">") && s.contains("</xmeml>"))
        .ok_or("需要本次生成的多轨 XML")?;
    let mut missing = Vec::new();
    let mut duplicates = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut refs = BTreeMap::new();
    let mut unique = BTreeMap::new();
    let mut texts = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for part in xml.split("<pathurl>").skip(1) {
        let (url, _) = part.split_once("</pathurl>").ok_or("XML 素材地址不完整")?;
        if !seen.insert(url) {
            continue;
        }
        if let Some(token) = url.strip_prefix("mw-text://") {
            if token
                .strip_prefix("auto_TX_")
                .and_then(|x| x.strip_suffix(".png"))
                .is_none_or(|x| x.parse::<u32>().is_err())
            {
                return Err("无效的文字图编号".into());
            }
            texts.insert(url);
            refs.insert(url, format!("Text/{token}"));
            continue;
        }
        let raw = media_path(url).ok_or("XML 含不支持的外部地址")?;
        let Some(p) = asset_target(app, &raw).ok().filter(|p| allowed(p)) else {
            missing.push(raw);
            continue;
        };
        let idx = unique.len() + 1;
        let name = unique.entry(p.clone()).or_insert_with(|| {
            let file = p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if !names.insert(file.clone()) {
                duplicates.insert(file);
            }
            format!("Media/{}", local_name(idx, &p))
        });
        refs.insert(url, name.clone());
    }
    let mut report = json!({"ok":true,"files":unique.len(),"textCount":texts.len(),"missing":missing,"duplicates":duplicates,
        "markers":xml.matches("<marker>").count()});
    if req["action"] == "check" {
        return Ok(report);
    }
    if req["action"] != "collect" {
        return Err("未知交接操作".into());
    }
    if !missing.is_empty() {
        return Err(format!(
            "{} 份素材缺失或不在已打开的工程内，已停止收集：{}",
            missing.len(),
            missing[0]
        ));
    }
    let dir = app.projects.join("PR交接");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let root = canonical(&app.projects).ok_or("工程库不可用")?;
    if canonical(&dir).is_none_or(|p| p.parent() != Some(&root)) {
        return Err("交接目录不在工程库中".into());
    }
    let stem = safe_name(
        req["name"]
            .as_str()
            .unwrap_or("精剪")
            .trim_end_matches(".xml"),
    );
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let staging = dir.join(format!(".collect-{id:x}"));
    let dest =
        std::path::absolute(dir.join(format!("{stem}-{id:x}"))).map_err(|e| e.to_string())?;
    fs::create_dir(&staging).map_err(|e| e.to_string())?;
    let write = || -> Result<(), String> {
        for part in ["Media", "Text"] {
            fs::create_dir(staging.join(part)).map_err(|e| e.to_string())?;
        }
        for (path, name) in &unique {
            let count =
                fs::copy(path, staging.join(name)).map_err(|e| format!("收集 {name} 失败：{e}"))?;
            if count == 0 || count != fs::metadata(path).map_err(|e| e.to_string())?.len() {
                return Err(format!("素材为空或正在写入：{name}"));
            }
        }
        let images = req["images"].as_object();
        for token in texts {
            let encoded = images
                .and_then(|m| m.get(token))
                .and_then(Value::as_str)
                .ok_or("缺少文字轨图片")?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .map_err(|_| "文字图无法解码")?;
            if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Err("文字图不是 PNG 格式".into());
            }
            fs::write(staging.join(&refs[token]), bytes).map_err(|e| e.to_string())?;
        }
        let urls = refs
            .iter()
            .map(|(&key, name)| {
                (
                    key,
                    kexport::premiere_media_url(&dest.join(name).to_string_lossy()),
                )
            })
            .collect();
        let content = rewrite(xml, &urls)?;
        fs::write(staging.join(format!("{stem}.xml")), content).map_err(|e| e.to_string())?;
        if let Some(sub) = req["srt"].as_str() {
            fs::write(staging.join(format!("{stem}.srt")), sub).map_err(|e| e.to_string())?;
        }
        fs::write(
            staging.join("交接清单.json"),
            serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        fs::rename(&staging, &dest).map_err(|e| format!("交接文件夹保存失败：{e}"))
    };
    if let Err(e) = write() {
        let _ = fs::remove_dir_all(&staging);
        return Err(e);
    }
    report["path"] = json!(dest.join(format!("{stem}.xml")));
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn collect_keeps_distinct_same_names_and_refuses_missing_files() {
        let root = std::env::temp_dir().join(format!(
            "mw-pr-check-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let first = root.join("a/同 名.wav");
        let second = root.join("b/同 名.wav");
        for (file, data) in [(&first, b"one"), (&second, b"two")] {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, data).unwrap();
        }
        let app = App {
            frontend: root.clone(),
            projects: root.clone(),
            last: Default::default(),
            preview: Default::default(),
            asset_roots: Mutex::new(vec![root.clone()]),
            source_files: Default::default(),
            search_roots: Vec::new(),
            current_root: Mutex::new(Some(root.clone())),
            rgpj: Mutex::new(None),
            started: Instant::now(),
        };
        let xml = format!(
            "<xmeml version=\"4\"><pathurl>{}</pathurl><pathurl>{}</pathurl></xmeml>",
            kexport::premiere_media_url(&first.to_string_lossy()),
            kexport::premiere_media_url(&second.to_string_lossy())
        );
        let req = json!({"xml":xml,"action":"collect","name":"同名测试.xml"});
        let report = run(&app, &req).unwrap();
        assert_eq!(report["duplicates"], json!(["同 名.wav"]));
        let media = Path::new(report["path"].as_str().unwrap())
            .parent()
            .unwrap()
            .join("Media");
        assert_eq!(fs::read_dir(&media).unwrap().count(), 2);
        assert_eq!(fs::read(media.join("0001-同-名.wav")).unwrap(), b"one");
        assert_eq!(fs::read(media.join("0002-同-名.wav")).unwrap(), b"two");
        fs::remove_file(second).unwrap();
        assert!(run(&app, &req).is_err());
        assert_eq!(fs::read_dir(root.join("PR交接")).unwrap().count(), 1);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn only_generated_path_fields_are_rewritten() {
        let token = "mw-text://auto_TX_1.png";
        let urls = BTreeMap::from([(token, "file://localhost/E%3a/a.png".to_owned())]);
        assert_eq!(
            rewrite(
                &format!("<name>{token}</name><pathurl>{token}</pathurl>"),
                &urls
            )
            .unwrap(),
            "<name>mw-text://auto_TX_1.png</name><pathurl>file://localhost/E%3a/a.png</pathurl>"
        );
        assert!(media_path("https://example.invalid/audio.wav").is_none());
        assert_eq!(
            media_path("file://localhost/E%3a/a%20b%2B.wav").unwrap(),
            "E:/a b+.wav"
        );
    }
}
