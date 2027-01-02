//! 回声工坊：M 原生界面（moworkshop-native）：独立 Rust 原生 UI 宿主。
//! 默认 echo 原生界面（1:1 复刻现有前端，echo 主题），异常时自动切换到 egui 保底界面。
//!
//! 用法：
//!   moworkshop-native [--skin=echo|macos|studio] [--theme=light|dark|auto]
//!                     [--frontend=echo|egui] [--server=http://127.0.0.1:8787]
//!                     [--home=<配置目录>] [--offline] [--help] [--version]

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
#[cfg(target_os = "windows")]
mod audio_player;
mod fonts;
#[cfg(target_os = "windows")]
mod stage_host;
mod sync;

use mw_ui_core::config::{parse_args, CliOverrides};

fn print_help() {
    println!(
        "moworkshop-native {} · {} 原生界面\n\n\
         选项：\n\
           --skin=echo|macos|studio     皮肤（默认 echo；优先级：命令行 > 上次选择 > 默认）\n\
           --theme=light|dark|auto      亮暗（默认 auto 跟随系统）\n\
           --frontend=echo|egui         界面方案（默认 echo；egui 为保底，可手动启用）\n\
           --server=<url>               moworkshop-server 地址（默认 http://127.0.0.1:8787）\n\
           --home=<dir>                 配置目录（native-ui.json 所在目录）\n\
           --offline                    强制离线演示数据（不连接服务）\n\
           --open=<工程名>              启动后直接打开该工程（进入对应工作台）\n\
           --mode=normal|pro|avg|stage|battle  启动后直达指定模式\n\
           --help / --version\n\n\
         也可用 URL 形式：mw://?skin=echo&theme=dark&frontend=egui",
        mw_ui_core::VERSION,
        mw_ui_core::gen_assets::changelog::PRODUCT_NAME
    );
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // --open=<工程名>：交给宿主首帧前打开（不在 CliOverrides 里，避免影响配置字段）
    if let Some(name) = args.iter().find_map(|a| a.strip_prefix("--open=")) {
        std::env::set_var("MW_OPEN_PROJECT", name);
    }
    // --sync-file=<路径>：启用与 Tauri WebView 的双向状态信箱（选中行/播放头/播放态/模式同步）
    if let Some(p) = args.iter().find_map(|a| a.strip_prefix("--sync-file=")) {
        if !p.trim().is_empty() {
            std::env::set_var("MW_SYNC_FILE", p);
        }
    }
    // --mode=normal|pro|avg|stage|battle：直达指定模式（验收 / 对照用）
    if let Some(m) = args.iter().find_map(|a| a.strip_prefix("--mode=")) {
        std::env::set_var("MW_START_MODE", m);
    }
    let cli: CliOverrides = parse_args(args);
    if cli.help {
        print_help();
        return Ok(());
    }
    if cli.version {
        println!("moworkshop-native {} · {}", mw_ui_core::VERSION, mw_ui_core::gen_assets::changelog::PRODUCT_NAME);
        return Ok(());
    }
    let (cfg, cfg_path, theme, offline) = app::bootstrap_config(&cli);

    // 首帧前定主题（先读配置 → 判亮暗 → 再建窗口），避免启动闪烁
    let viewport = egui::ViewportBuilder::default()
        .with_title(format!("{} · 原生界面", mw_ui_core::gen_assets::changelog::PRODUCT_NAME))
        .with_inner_size(cfg.window)
        .with_min_inner_size([900.0, 560.0])
        .with_decorations(!cfg.frameless)
        .with_app_id("moworkshop-native");
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };

    let app_cfg = cfg.clone();
    let app_path = cfg_path.clone();
    eframe::run_native(
        "moworkshop-native",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::NativeApp::new(cc, app_cfg.clone(), app_path.clone(), theme.clone(), offline)))
        }),
    )
}
