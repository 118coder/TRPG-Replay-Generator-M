//! Demo 便携版。只读检查与下载分离，下载前重新确认用户看到的版本、体积和包类型。
#[path = "updater/patch.rs"]
mod patch;

use patch::{err, installed, stage, Asset, Manifest, Result, State};
use serde::Serialize;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PATCH_LATEST: &str =
    "https://raw.githubusercontent.com/118coder/TRPG-Replay-Generator-M-patches/main/update-manifest.json";
const MAIN_LATEST: &str =
    "https://github.com/118coder/TRPG-Replay-Generator-M/releases/latest/download/update-manifest.json";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const PATCH_API: &str = "https://api.github.com/repos/118coder/TRPG-Replay-Generator-M-patches/releases";
const MAIN_API: &str = "https://api.github.com/repos/118coder/TRPG-Replay-Generator-M/releases";
static PENDING: Mutex<Option<PathBuf>> = Mutex::new(None);

#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    current: String,
    latest: String,
    has_update: bool,
    notes: String,
    install_kind: String,
    available: bool,
    asset_name: Option<String>,
    asset_size: Option<u64>,
    asset_kind: String,
    ticket: String,
    error: Option<String>,
}

pub fn current_version() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|e| installed(e.parent()?, VERSION).ok())
        .map(|s| s.label())
        .unwrap_or_else(|| VERSION.into())
}

pub fn detect_install_kind() -> String {
    if !cfg!(feature = "embedded-frontend")
        && std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|p| p.join("frontend/index.html").is_file()))
            .unwrap_or(false)
    {
        "portable".into()
    } else {
        "unsupported".into()
    }
}

pub fn failure(message: String) -> UpdateInfo {
    UpdateInfo {
        current: current_version(),
        install_kind: detect_install_kind(),
        error: Some(message),
        ..Default::default()
    }
}

fn client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .user_agent("moworkshop-updater/2")
        .https_only(true)
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(err)
}

fn asset_request(
    c: &reqwest::blocking::Client,
    api_base: &str,
    id: u64,
) -> reqwest::blocking::RequestBuilder {
    c.get(format!("{api_base}/assets/{id}"))
        .header("Accept", "application/octet-stream")
}

fn read_manifest_from_api(
    c: &reqwest::blocking::Client,
    api_base: &str,
    deadline: Duration,
) -> Result<reqwest::blocking::Response> {
    let rel: serde_json::Value = c
        .get(format!("{api_base}/latest"))
        .timeout(deadline)
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.json())
        .map_err(err)?;
    let id = rel["assets"]
        .as_array()
        .and_then(|list| list.iter().find(|a| a["name"] == "update-manifest.json"))
        .and_then(|a| a["id"].as_u64())
        .ok_or("发行页还没有更新清单")?;
    asset_request(c, api_base, id)
        .timeout(deadline)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(err)
}

fn fetch(c: &reqwest::blocking::Client) -> Result<Manifest> {
    let deadline = Duration::from_secs(20);
    let resp = read_manifest_from_api(c, PATCH_API, deadline)
        .or_else(|_| {
            c.get(PATCH_LATEST)
                .timeout(deadline)
                .send()
                .and_then(|r| r.error_for_status())
                .map_err(err)
        })
        .or_else(|_| read_manifest_from_api(c, MAIN_API, deadline))
        .or_else(|_| {
            c.get(MAIN_LATEST)
                .timeout(deadline)
                .send()
                .and_then(|r| r.error_for_status())
                .map_err(err)
        })
        .map_err(|e| format!("暂时无法读取更新清单 {e}"))?;
    serde_json::from_reader(resp.take(2 * 1024 * 1024)).map_err(|e| format!("更新清单无效 {e}"))
}

fn describe(m: &Manifest, current: &State) -> Result<UpdateInfo> {
    use sha2::{Digest, Sha256};
    let selected = m.select(current)?;
    let first = selected.first();
    let mut sha = Sha256::new();
    sha.update(m.state.id().as_bytes());
    for a in &selected {
        sha.update(a.kind.as_bytes());
        sha.update(a.size.to_le_bytes());
        sha.update(a.sha256.as_bytes());
    }
    let has = first.is_some();
    Ok(UpdateInfo {
        current: current.label(),
        latest: m.state.label(),
        has_update: has,
        available: has,
        notes: m.notes.clone(),
        install_kind: "portable".into(),
        asset_kind: first.map(|a| a.kind.clone()).unwrap_or_default(),
        asset_size: has.then(|| selected.iter().map(|a| a.size).sum()),
        asset_name: first.map(|a| a.name.clone()),
        ticket: hex::encode(sha.finalize()),
        error: None,
    })
}

fn portable() -> Result<PathBuf> {
    if detect_install_kind() != "portable" {
        return Err("请先在新目录解压 Demo 便携版，再使用补丁更新".into());
    }
    std::env::current_exe().map_err(err)
}

pub fn check() -> UpdateInfo {
    (|| {
        let exe = portable()?;
        let current = installed(exe.parent().unwrap(), VERSION)?;
        describe(&fetch(&client()?)?, &current)
    })()
    .unwrap_or_else(failure)
}

fn download(c: &reqwest::blocking::Client, a: &Asset, dst: &Path) -> Result<()> {
    let api_base = if a.url.contains("/TRPG-Replay-Generator-M-patches/") {
        PATCH_API
    } else {
        MAIN_API
    };
    let direct = || c.get(&a.url).send().and_then(|r| r.error_for_status());
    let resp = match a.api_id {
        Some(id) => asset_request(c, api_base, id)
            .send()
            .and_then(|r| r.error_for_status())
            .or_else(|_| direct()),
        None => direct(),
    }
    .map_err(err)?;
    let mut file = fs::File::create_new(dst).map_err(err)?;
    io::copy(&mut resp.take(a.size + 1), &mut file).map_err(err)?;
    Ok(())
}

pub fn install(ticket: String) -> Result<String> {
    let mut pending = PENDING.try_lock().map_err(|_| "正在处理另一项更新")?;
    if pending.is_some() {
        return Err("上次更新还未完成".into());
    }
    let exe = portable()?;
    let dir = exe.parent().unwrap();
    let current = installed(dir, VERSION)?;
    let c = client()?;
    let manifest = fetch(&c)?;
    let preview = describe(&manifest, &current)?;
    if !preview.available || ticket != preview.ticket {
        return Err("更新内容已变化，请重新检查并确认下载大小".into());
    }
    let assets = manifest.select(&current)?;
    let work = dir.join(format!(
        ".mw-update-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(err)?
            .as_nanos()
    ));
    fs::create_dir(&work).map_err(|e| format!("无法在程序目录准备更新 {e}"))?;
    match stage(&exe, &work, &current, &manifest.state, &assets, |a, dst| {
        download(&c, a, dst)
    }) {
        Ok(script) => *pending = Some(script),
        Err(e) => {
            let _ = fs::remove_dir_all(&work);
            return Err(e);
        }
    }
    Ok(format!("{} 已校验", preview.latest))
}

pub fn finish(cancel: bool) -> Result<()> {
    let script = PENDING
        .lock()
        .map_err(err)?
        .take()
        .ok_or("还没有已校验的更新")?;
    if cancel {
        return fs::remove_dir_all(script.parent().unwrap()).map_err(err);
    }
    let mut command = Command::new("powershell.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script)
        .arg("-HostPid")
        .arg(std::process::id().to_string())
        .spawn()
        .map_err(|e| format!("无法启动替换程序 {e}"))?;
    Ok(())
}

// 正常运行时允许多开。替换器必须拿到独占句柄，避免其他窗口读到半套新版文件。
pub fn runtime_guard(dir: &Path) -> io::Result<Option<fs::File>> {
    if detect_install_kind() != "portable" && !dir.join(".mw-runtime.lock").exists() {
        return Ok(None);
    }
    let mut opts = fs::OpenOptions::new();
    opts.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(3);
    }
    match opts.open(dir.join(".mw-runtime.lock")) {
        Ok(lock) => Ok(Some(lock)),
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied && e.raw_os_error() != Some(32) => {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

pub fn cleanup() {
    let Ok(exe) = portable() else { return };
    let Some(dir) = exe.parent() else { return };
    let Ok(files) = fs::read_dir(dir) else { return };
    for entry in files.flatten() {
        let name = entry.file_name();
        let Some((pid, stamp)) = name
            .to_str()
            .and_then(|n| n.strip_prefix(".mw-update-"))
            .and_then(|n| n.split_once('-'))
        else {
            continue;
        };
        let path = entry.path();
        if pid.parse::<u32>().is_ok()
            && stamp.parse::<u128>().is_ok()
            && entry.file_type().is_ok_and(|t| t.is_dir())
            && path.join("plan.json").is_file()
            && path.join("apply.ps1").is_file()
            && matches!(
                fs::read_to_string(path.join("complete")).as_deref(),
                Ok("ok" | "rolled back")
            )
        {
            let _ = fs::remove_dir_all(path);
        }
    }
}

#[cfg(test)]
#[path = "updater/tests.rs"]
mod tests;
