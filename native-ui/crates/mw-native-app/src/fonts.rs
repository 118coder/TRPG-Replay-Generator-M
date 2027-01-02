//! 中文字体加载：优先思源黑体（echo 主题字体），其次系统微软雅黑/黑体；
//! 同时加载粗体字重（微软雅黑 Bold `msyhbd.ttc`）为独立字体族 `"mw-bold"`，供标题/徽标 600/700 字重使用。
//! 返回是否加载到中文字体（供 echo 前端自检；加载失败不算致命，egui 保底界面仍可显示英文/数字）。

use std::path::{Path, PathBuf};

fn candidates(exe_dir: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(p) = std::env::var("MW_NATIVE_FONT") {
        if !p.trim().is_empty() {
            v.push(PathBuf::from(p));
        }
    }
    let rel = ["frontend", "skins", "echo", "fonts", "SourceHanSansCN-Regular.otf"];
    // exe 同级（便携包布局：exe 与 frontend 同级）
    let mut p = exe_dir.to_path_buf();
    for part in rel {
        p.push(part);
    }
    v.push(p);
    // 向上最多 6 级查找 frontend/（开发时 target/debug 深处）
    let mut cur = exe_dir.to_path_buf();
    for _ in 0..6 {
        if !cur.pop() {
            break;
        }
        let mut q = cur.clone();
        for part in rel {
            q.push(part);
        }
        v.push(q);
    }
    // 编译期工作区路径（开发运行）
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut q = manifest.to_path_buf();
    for _ in 0..4 {
        q.push("..");
    }
    for part in rel {
        q.push(part);
    }
    v.push(q);
    // 系统字体回退
    v.push(PathBuf::from("C:/Windows/Fonts/msyh.ttc"));
    v.push(PathBuf::from("C:/Windows/Fonts/simhei.ttf"));
    v
}

fn bold_candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(p) = std::env::var("MW_NATIVE_BOLD_FONT") {
        if !p.trim().is_empty() {
            v.push(PathBuf::from(p));
        }
    }
    v.push(PathBuf::from("C:/Windows/Fonts/msyhbd.ttc"));
    v.push(PathBuf::from("C:/Windows/Fonts/simhei.ttf"));
    v
}

fn read_font(cands: &[PathBuf]) -> Option<(String, Vec<u8>)> {
    for c in cands {
        if c.is_file() {
            if let Ok(bytes) = std::fs::read(c) {
                if bytes.len() > 100_000 {
                    return Some((c.display().to_string(), bytes));
                }
            }
        }
    }
    None
}

/// 加载字体到 egui；返回 (是否加载了中文字体, 实际字体路径或说明)。
pub fn install_fonts(ctx: &egui::Context, exe_dir: &Path) -> (bool, String) {
    let mut fonts = egui::FontDefinitions::default();
    let Some((path, bytes)) = read_font(&candidates(exe_dir)) else {
        return (false, "未找到可用的中文字体".to_string());
    };
    let data = egui::FontData::from_owned(bytes);
    fonts.font_data.insert("mw-cjk".to_owned(), data);
    // 比例字体：思源黑体放最前（echo 界面字体）
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "mw-cjk".to_owned());
    // 等宽字体：作为回退追加末尾
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .push("mw-cjk".to_owned());

    // 粗体家族 "mw-bold"：粗体放最前，普通中文与默认字体兜底（避免个别字符缺字形）
    let mut bold_fam: Vec<String> = Vec::new();
    if let Some((_bp, bbytes)) = read_font(&bold_candidates()) {
        fonts.font_data.insert("mw-cjk-bold".to_owned(), egui::FontData::from_owned(bbytes));
        bold_fam.push("mw-cjk-bold".to_owned());
    }
    bold_fam.push("mw-cjk".to_owned());
    for f in fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default() {
        if !bold_fam.contains(&f) {
            bold_fam.push(f);
        }
    }
    fonts.families.insert(egui::FontFamily::Name("mw-bold".into()), bold_fam);
    ctx.set_fonts(fonts);
    mw_ui_echo::widgets::BOLD_READY.store(true, std::sync::atomic::Ordering::Relaxed);
    (true, path)
}
