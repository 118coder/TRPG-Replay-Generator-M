//! 便携版只更新受管程序文件。先在同盘暂存并校验最终结果，最后一次性交给退出后的替换器。
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

pub const STATE: &str = "frontend/.mw-version.json";
pub const EXE: &str = "MoWorkshop-portable.exe";
const TOOLS: [&str; 3] = ["ffmpeg.exe", "ffprobe.exe", "FFMPEG-LICENSE.txt"];
const LIMIT: u64 = 512 * 1024 * 1024;
pub const SOURCE: &str = "https://github.com/118coder/TRPG-Replay-Generator-M/releases/download/v";
pub const PATCH_SOURCE: &str =
    "https://github.com/118coder/TRPG-Replay-Generator-M-patches/releases/download/";
pub const KEEP_PATCHES: usize = 10;
pub type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct State {
    pub version: String,
    #[serde(default)]
    pub revision: u32,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
}

impl State {
    pub fn id(&self) -> String {
        format!("{}-r{}", self.version, self.revision)
    }

    pub fn label(&self) -> String {
        if self.revision == 0 {
            self.version.clone()
        } else {
            format!("{} 补丁 {}", self.version, self.revision)
        }
    }

    pub fn order(&self) -> Result<([u32; 3], u32)> {
        let v = self
            .version
            .split('.')
            .map(str::parse::<u32>)
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|_| "版本号格式错误")?;
        Ok((v.try_into().map_err(|_| "需要三段版本号")?, self.revision))
    }

    fn validate(&self) -> Result<()> {
        self.order()?;
        if self.files.len() > 5000
            || [EXE, TOOLS[0], TOOLS[1], "frontend/index.html"]
                .iter()
                .any(|k| !self.files.contains_key(*k))
        {
            return Err("更新清单缺少必要文件或数量异常".into());
        }
        let mut keys = HashSet::new();
        for (name, hash) in &self.files {
            if !managed(name) || !valid_hash(hash) || !keys.insert(name.to_lowercase()) {
                return Err(format!("更新清单含有无效或重复文件 {name}"));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
pub struct Asset {
    pub kind: String,
    pub name: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    #[serde(default)]
    pub api_id: Option<u64>,
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub target: String,
}

#[derive(Debug, Deserialize)]
pub struct Manifest {
    #[serde(flatten)]
    pub state: State,
    #[serde(default)]
    pub notes: String,
    pub assets: Vec<Asset>,
}

fn valid_hash(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|c| c.is_ascii_hexdigit())
}

fn managed(name: &str) -> bool {
    if name == EXE || TOOLS.contains(&name) {
        return true;
    }
    name.starts_with("frontend/")
        && !name.eq_ignore_ascii_case(STATE)
        && name.split('/').all(|part| {
            let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
            !part.is_empty()
                && !part.ends_with(['.', ' '])
                && !part.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])
                && !part.chars().any(char::is_control)
                && !matches!(stem.as_str(), "CON" | "NUL" | "PRN" | "AUX")
                && !(stem.len() == 4
                    && (stem.starts_with("COM") || stem.starts_with("LPT"))
                    && stem.as_bytes()[3].is_ascii_digit())
        })
}

pub fn installed(dir: &Path, version: &str) -> Result<State> {
    let path = dir.join(STATE);
    if !path.try_exists().map_err(err)? {
        return Err("缺少便携版更新记录，请将完整包解压到新目录，保留原文件。".into());
    }
    check_path(dir, STATE)?;
    let state: State = serde_json::from_slice(&fs::read(path).map_err(err)?).map_err(err)?;
    state.validate()?;
    if state.version != version {
        return Err("便携版与本地版本记录不同，请重新解压完整包到新目录".into());
    }
    Ok(state)
}

impl Manifest {
    pub fn select(&self, current: &State) -> Result<Vec<&Asset>> {
        if self.state.order()? <= current.order()? {
            return Ok(vec![]);
        }
        self.state.validate()?;
        current.validate()?;
        let full = self
            .assets
            .iter()
            .find(|a| a.kind == "portable")
            .ok_or("未找到完整便携包")?;
        let mut steps = Vec::new();
        let mut id = current.id();
        let mut size = 0u64;
        for a in self.assets.iter().filter(|a| a.kind == "patch").take(KEEP_PATCHES) {
            if a.base != id {
                continue;
            }
            steps.push(a);
            id.clone_from(&a.target);
            size = size.saturating_add(a.size);
            if id == self.state.id() {
                break;
            }
        }
        if id != self.state.id() || size >= full.size {
            steps = vec![full];
        }
        for a in &steps {
            let valid_url = if a.kind == "patch" {
                let tag = a.target.split_once("-r").ok_or("补丁编号错误")?.0;
                let safe_id = |s: &str| {
                    !s.is_empty()
                        && s.bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"-._".contains(&c))
                };
                let patch_tag = format!("patch-{}-to-{}", a.base, a.target);
                (tag.bytes().all(|c| c.is_ascii_digit() || c == b'.')
                    && a.url == format!("{SOURCE}{tag}/{}", a.name))
                    || (safe_id(&a.base)
                        && safe_id(&a.target)
                        && a.url == format!("{PATCH_SOURCE}{patch_tag}/{}", a.name))
            } else {
                let tag = self.state.version.as_str();
                tag.bytes().all(|c| c.is_ascii_digit() || c == b'.')
                    && a.url == format!("{SOURCE}{tag}/{}", a.name)
            };
            if !(a.name.starts_with("MoWorkshop-")
                || a.name.starts_with("TRPG-Replay-Generator-M-")
                || a.name.starts_with("EchoWorkshopM-"))
                || !a.name.ends_with(".zip")
                || !a
                    .name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-._".contains(&c))
                || !valid_url
                || !valid_hash(&a.sha256)
                || a.size == 0
                || a.size > LIMIT
            {
                return Err("更新来源、大小或校验信息不正确".into());
            }
        }
        Ok(steps)
    }
}

pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn digest(p: &Path) -> Result<String> {
    let mut sha = Sha256::new();
    io::copy(&mut fs::File::open(p).map_err(err)?, &mut sha).map_err(err)?;
    Ok(hex::encode(sha.finalize()))
}

fn check_path(dir: &Path, name: &str) -> Result<()> {
    let mut p = dir.to_path_buf();
    for part in name.split('/') {
        p.push(part);
        match fs::symlink_metadata(&p) {
            Ok(m) => {
                let mut link = m.is_symlink();
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    link |= m.file_attributes() & 0x400 != 0;
                }
                if link {
                    return Err(format!("更新路径含链接 {name}"));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => break,
            Err(e) => return Err(err(e)),
        }
    }
    Ok(())
}

#[derive(Serialize)]
struct Op {
    name: String,
    old: Option<String>,
    new: Option<String>,
}

fn extract(archive: &Path, next: &Path, target: &State, remaining: &mut u64) -> Result<()> {
    let mut z = zip::ZipArchive::new(fs::File::open(archive).map_err(err)?).map_err(err)?;
    let mut seen = HashSet::new();
    if z.len() > 5001 {
        return Err("更新包文件数量异常".into());
    }
    for i in 0..z.len() {
        let entry = z.by_index(i).map_err(err)?;
        let name = entry.name().to_owned();
        if name == STATE {
            continue;
        } // 使用清单重建本地记录
        if entry.enclosed_name().is_none()
            || !managed(&name)
            || !seen.insert(name.to_lowercase())
            || entry.is_dir()
            || entry.is_symlink()
        {
            return Err(format!("拒绝更新包中的路径 {name}"));
        }
        // 多跳更新中，旧补丁里的某些文件可能在最终版已退役。
        if !target.files.contains_key(&name) {
            continue;
        }
        let path = next.join(&name);
        fs::create_dir_all(path.parent().unwrap()).map_err(err)?;
        let n = io::copy(
            &mut entry.take(*remaining + 1),
            &mut fs::File::create(path).map_err(err)?,
        )
        .map_err(err)?;
        *remaining = remaining.checked_sub(n).ok_or("更新包展开大小超限")?;
    }
    Ok(())
}

pub fn stage(
    exe: &Path,
    work: &Path,
    old: &State,
    target: &State,
    assets: &[&Asset],
    mut fetch: impl FnMut(&Asset, &Path) -> Result<()>,
) -> Result<PathBuf> {
    let root = exe.parent().ok_or("缺少程序目录")?;
    let leaf = exe
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("无法识别程序名")?;
    if !leaf.to_ascii_lowercase().ends_with(".exe")
        || TOOLS.iter().any(|n| n.eq_ignore_ascii_case(leaf))
    {
        return Err("无法识别便携程序名".into());
    }
    target.validate()?;
    old.validate()?;
    let next = work.join("next");
    fs::create_dir(&next).map_err(err)?;
    let mut remaining = LIMIT;
    let zip = work.join("payload.zip");
    for a in assets {
        fetch(a, &zip)?;
        if fs::metadata(&zip).map_err(err)?.len() != a.size || digest(&zip)? != a.sha256 {
            return Err("更新包校验失败，请重新检查更新".into());
        }
        extract(&zip, &next, target, &mut remaining)?;
        fs::remove_file(&zip).map_err(err)?;
    }
    let mut ops = Vec::new();
    let mut names: Vec<_> = target.files.keys().chain(old.files.keys()).collect();
    names.sort();
    names.dedup();
    let mut unique = HashSet::new();
    for name in names {
        if !unique.insert(name.to_lowercase()) {
            return Err("存在仅大小写不同的路径，请解压新版到新目录".into());
        }
        let path = if name == EXE { leaf } else { name };
        check_path(root, path)?;
        let current = root.join(path);
        let before = if current.try_exists().map_err(err)? {
            Some(digest(&current)?)
        } else {
            None
        };
        let after = target.files.get(name);
        if before.as_ref() == after {
            continue;
        }
        if before.as_ref() != old.files.get(name) {
            return Err(format!(
                "{path} 有本地修改，已停止更新。请备份后解压完整包到新目录。"
            ));
        }
        if let Some(expected) = after {
            let staged = next.join(name);
            if !staged.is_file() || digest(&staged)? != *expected {
                return Err(format!("补丁缺少文件或内容不匹配 {name}"));
            }
            if path != name && !path.eq_ignore_ascii_case(name) {
                fs::rename(staged, next.join(path)).map_err(err)?;
            }
        }
        ops.push(Op {
            name: path.to_owned(),
            old: before,
            new: after.cloned(),
        });
    }
    let state = next.join(STATE);
    fs::create_dir_all(state.parent().unwrap()).map_err(err)?;
    fs::write(&state, serde_json::to_vec(target).map_err(err)?).map_err(err)?;
    let prior = root.join(STATE);
    ops.push(Op {
        name: STATE.into(),
        old: if prior.is_file() {
            Some(digest(&prior)?)
        } else {
            None
        },
        new: Some(digest(&state)?),
    });
    let plan = serde_json::json!({"exe":leaf, "files":ops});
    fs::write(
        work.join("plan.json"),
        serde_json::to_vec(&plan).map_err(err)?,
    )
    .map_err(err)?;
    let script = work.join("apply.ps1");
    fs::write(&script, format!("\u{feff}{}", include_str!("apply.ps1"))).map_err(err)?;
    Ok(script)
}
