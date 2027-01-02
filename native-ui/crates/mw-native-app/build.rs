fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(all(target_os = "windows", target_env = "gnu"))]
    setup_gnu_webview2();
}

#[cfg(all(target_os = "windows", target_env = "gnu"))]
fn setup_gnu_webview2() {
    use std::env;
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    // 1) 生成 api-ms-win-core-winrt-error-l1-1-0.dll 的转发导入库（转发到 combase.dll），
    //    规避 rust-lld MinGW 模式把 API set 当物理 DLL 写进导入表导致运行时 0xC0000135 的问题。
    let def_path = out_dir.join("winrt_error.def");
    let lib_path = out_dir.join("api-ms-win-core-winrt-error-l1-1-0.lib");
    let a_path = out_dir.join("libapi-ms-win-core-winrt-error-l1-1-0.a");
    let def = "LIBRARY combase.dll\r\nEXPORTS\r\nRoOriginateErrorW\r\n";
    if fs::write(&def_path, def).is_ok() {
        if let Some(lld) = find_rust_lld() {
            let _ = Command::new(lld)
                .arg("-flavor")
                .arg("link")
                .arg(format!("/def:{}", def_path.display()))
                .arg(format!("/out:{}", lib_path.display()))
                .arg("/machine:x64")
                .status();
            let _ = fs::copy(&lib_path, &a_path);
        }
    }
    println!("cargo:rustc-link-search=native={}", out_dir.display());

    // 2) 从 cargo registry 缓存中定位 WebView2Loader.dll 并复制到最终可执行文件目录，保证运行可加载。
    if let Ok(home) = env::var("CARGO_HOME") {
        let reg_src = PathBuf::from(home).join("registry").join("src");
        if let Ok(entries) = fs::read_dir(&reg_src) {
            for entry in entries.flatten() {
                let sys = entry.path().join("webview2-com-sys-0.39.1").join("x64").join("WebView2Loader.dll");
                if sys.is_file() {
                    // OUT_DIR = <target>/debug/build/mw-native-app-xxx/out → 往上三级为 target/debug
                    if let Some(bin_dir) = out_dir.ancestors().nth(3) {
                        let _ = fs::copy(&sys, bin_dir.join("WebView2Loader.dll"));
                    }
                    println!("cargo:rustc-env=MW_WEBVIEW2_LOADER_DIR={}", sys.parent().unwrap().display());
                    break;
                }
            }
        }
    }
}

#[cfg(all(target_os = "windows", target_env = "gnu"))]
fn find_rust_lld() -> Option<std::path::PathBuf> {
    if let Ok(sysroot) = std::env::var("RUST_SYSROOT") {
        let p = std::path::PathBuf::from(sysroot).join("lib/rustlib/x86_64-pc-windows-gnu/bin/rust-lld.exe");
        if p.is_file() { return Some(p); }
    }
    let rustc = std::process::Command::new("rustc").arg("--print").arg("sysroot").output().ok()?;
    let root = String::from_utf8(rustc.stdout).ok()?;
    let p = std::path::PathBuf::from(root.trim()).join("lib/rustlib/x86_64-pc-windows-gnu/bin/rust-lld.exe");
    if p.is_file() { Some(p) } else { None }
}
