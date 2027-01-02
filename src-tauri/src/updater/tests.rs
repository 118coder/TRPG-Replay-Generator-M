use super::*;
use std::path::Path;
use std::process::Command;

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Fixture {
    fn new() -> Self {
        // 4 个测试并行起夹具：Windows 时钟精度有限，纯时间戳目录名可能撞车，撞了就换一个再建。
        let mut path = std::env::temp_dir().join(format!(
            "mw 补丁 [演示] '{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        for _ in 0..100 {
            match fs::create_dir(&path) {
                Ok(()) => break,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    path.set_file_name(format!(
                        "mw 补丁 [演示] '{}-{}",
                        std::process::id(),
                        SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap()
                            .as_nanos()
                    ));
                }
                Err(e) => panic!("{e}"),
            }
        }
        let fixture = Self(path);
        let tools = std::env::var_os("MW_UPDATE_TEST_TOOLS")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools"));
        let status = Command::new("python")
            .args(["-B"])
            .arg(tools.join("test_demo_patch.py"))
            .arg("--fixture")
            .arg(&fixture.0)
            .status()
            .unwrap();
        assert!(status.success());
        fixture
    }

    fn manifest(&self, name: &str) -> Manifest {
        serde_json::from_slice(&fs::read(self.0.join(name)).unwrap()).unwrap()
    }
    fn live(&self) -> PathBuf {
        self.0.join("live")
    }
    fn staged(&self, n: u32, m: &Manifest, corrupt: bool) -> Result<PathBuf> {
        let dir = self.live();
        let old = installed(&dir, "0.2.1")?;
        let work = dir.join(format!(".mw-update-1234-{n}"));
        fs::create_dir(&work).unwrap();
        stage(
            &dir.join("摸工坊.exe"),
            &work,
            &old,
            &m.state,
            &m.select(&old)?,
            |a, p| {
                if corrupt {
                    fs::write(p, "broken").map_err(err)?;
                } else {
                    fs::copy(self.0.join("dist").join(&a.name), p).map_err(err)?;
                }
                Ok(())
            },
        )
    }

    fn check_private(&self) {
        for (path, expected) in [
            ("projects/第一集.emprojects", "my work"),
            ("settings.json", "my settings"),
            ("frontend/local.txt", "my own file"),
            ("ffmpeg.exe", "base-ffmpeg.exe"),
            ("ffprobe.exe", "base-ffprobe.exe"),
        ] {
            assert_eq!(
                fs::read_to_string(self.live().join(path)).unwrap(),
                expected
            );
        }
    }
}

#[cfg(windows)]
fn apply(script: &Path, success: bool) {
    use std::os::windows::process::CommandExt;
    let out = Command::new("powershell.exe")
        .creation_flags(0x08000000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(script)
        .arg("-NoRestart")
        .output()
        .unwrap();
    let dir = script.parent().unwrap();
    assert_eq!(
        out.status.success(),
        success,
        "{}\n{:?}",
        String::from_utf8_lossy(&out.stderr),
        fs::read_to_string(dir.join("error.txt"))
    );
    assert_eq!(
        fs::read_to_string(dir.join("complete")).unwrap(),
        if success { "ok" } else { "rolled back" }
    );
}

#[test]
fn same_version_and_skipped_updates() {
    let f = Fixture::new();
    let hot = f.manifest("hot.json");
    let end = f.manifest("dist/update-manifest.json");
    let old = installed(&f.live(), "0.2.1").unwrap();
    let info = describe(&hot, &old).unwrap();
    assert!(info.has_update && info.latest.contains("补丁 1"));
    assert_eq!(info.asset_kind, "patch");
    assert_eq!(info.asset_size, Some(hot.assets[1].size));
    assert_eq!(end.select(&old).unwrap().len(), 2);
    assert_eq!(end.select(&hot.state).unwrap().len(), 1);
    assert!(hot.select(&end.state).unwrap().is_empty());
    assert!(end.select(&end.state).unwrap().is_empty());
    let mut missing = old.clone();
    missing.files.clear();
    assert!(end.select(&missing).is_err());
    let mut larger = f.manifest("dist/update-manifest.json");
    larger.assets[1].size = larger.assets[0].size;
    assert_eq!(larger.select(&old).unwrap()[0].kind, "portable");
    assert!(f.staged(1, &hot, true).unwrap_err().contains("校验失败"));
    let script = f.staged(2, &end, false).unwrap();
    #[cfg(windows)]
    {
        apply(&script, true);
        assert_eq!(
            fs::read_to_string(f.live().join("摸工坊.exe")).unwrap(),
            "updated-exe"
        );
        assert!(!f.live().join("frontend/历史.css").exists());
        assert_eq!(
            fs::read_to_string(f.live().join("frontend/新增.js")).unwrap(),
            "new"
        );
        assert_eq!(
            fs::read_to_string(f.live().join("frontend/index.html")).unwrap(),
            "updated"
        );
        assert_eq!(
            installed(&f.live(), "0.2.2").unwrap().files,
            end.state.files
        );
    }
    assert!(script.exists());
    f.check_private();
}

#[test]
fn local_changes_and_invalid_paths_stop_before_replacement() {
    let f = Fixture::new();
    assert!(installed(&f.0, "0.2.1").unwrap_err().contains("缺少"));
    let old = installed(&f.live(), "0.2.1").unwrap();
    let mut m = f.manifest("hot.json");
    fs::write(f.live().join("frontend/历史.css"), "custom").unwrap();
    assert!(f.staged(1, &m, false).unwrap_err().contains("本地修改"));
    for k in [
        "projects/设置.json",
        "frontend/../project",
        "frontend/a:b",
        "frontend/CON.txt",
        "frontend/A\\B",
        "frontend/INDEX.html",
        "frontend/.MW-VERSION.json",
    ] {
        m.state.files.insert(k.into(), "0".repeat(64));
        assert!(m.select(&old).is_err());
        m.state.files.remove(k);
    }
    m.assets[1].url = "https://example.org/file.zip".into();
    assert!(m.select(&old).is_err());
    f.check_private();
}

#[test]
#[cfg(windows)]
fn rollback_on_late_failure_and_multi_instance_lock() {
    use std::os::windows::fs::OpenOptionsExt;
    let f = Fixture::new();
    let m = f.manifest("dist/update-manifest.json");
    let script = f.staged(1, &m, false).unwrap();
    let guard = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(3)
        .create_new(true)
        .open(f.live().join(".mw-runtime.lock"))
        .unwrap();
    apply(&script, false);
    drop(guard);
    let script = f.staged(2, &m, false).unwrap();
    // Force the last operation to fail after EXE replacement, file addition and deletion.
    fs::write(
        script.parent().unwrap().join("next").join(patch::STATE),
        "invalid",
    )
    .unwrap();
    apply(&script, false);
    assert!(
        fs::read_to_string(script.parent().unwrap().join("error.txt"))
            .unwrap()
            .contains(".mw-version.json")
    );
    assert_eq!(
        fs::read_to_string(f.live().join("摸工坊.exe")).unwrap(),
        "base-MoWorkshop-portable.exe"
    );
    assert!(f.live().join("frontend/历史.css").exists());
    assert!(!f.live().join("frontend/新增.js").exists());
    assert_eq!(
        fs::read_to_string(f.live().join("frontend/index.html")).unwrap(),
        "base-frontend/index.html"
    );
    assert_eq!(installed(&f.live(), "0.2.1").unwrap().revision, 0);
    f.check_private();
}

#[test]
#[cfg(windows)]
fn consecutive_hot_patch_then_full_fallback() {
    let f = Fixture::new();
    let hot = f.manifest("hot.json");
    apply(&f.staged(1, &hot, false).unwrap(), true);
    let now = installed(&f.live(), "0.2.1").unwrap();
    assert!(hot.select(&now).unwrap().is_empty());
    assert_eq!(now.revision, 1);
    let mut end = f.manifest("dist/update-manifest.json");
    end.assets.truncate(1);
    apply(&f.staged(2, &end, false).unwrap(), true);
    assert_eq!(installed(&f.live(), "0.2.2").unwrap().revision, 0);
    f.check_private();
}
