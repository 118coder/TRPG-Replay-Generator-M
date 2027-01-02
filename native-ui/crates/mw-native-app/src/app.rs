//! 原生界面宿主：eframe 窗口 + 主题解析 + echo/egui 前端调度 + 自动降级（catch_unwind / 自检 / 错误计数 / 冷却重试）。
//! 宿主只依赖 `mw-ui-core` 的 trait 与两个前端 crate，不依赖任何前端内部实现。

use crate::fonts;
use mw_ui_core::config::{default_config_path, NativeConfig};
use mw_ui_core::degrade::DegradeController;
use mw_ui_core::frontend::{Frontend, FrontendError, FrontendId, FrontendProbe, UiEnv};
use mw_ui_core::state::{AppCommand, AppState, ToastLevel};
use mw_ui_core::theme::{resolve_scheme, Theme};
use mw_ui_core::tokens::{Scheme, Skin};
use std::path::PathBuf;
use std::time::Duration;

pub struct NativeApp {
    state: AppState,
    theme: Theme,
    theme_key: (Skin, Scheme),
    controller: DegradeController,
    echo: Option<mw_ui_echo::EchoFrontend>,
    egui_fe: mw_ui_egui::EguiFrontend,
    cfg: NativeConfig,
    cfg_path: PathBuf,
    cjk_font: bool,
    font_info: String,
    last_time: f64,
    emergency: Option<String>,
    renderer: String,
    vsync_grace: u32,
    sync_poller: Option<crate::sync::SyncPoller>,
    #[cfg(target_os = "windows")]
    stage_host: Option<crate::stage_host::PixelStageHost>,
    #[cfg(target_os = "windows")]
    stage_init_tried: bool,
    #[cfg(target_os = "windows")]
    audio_player: crate::audio_player::NativeAudioPlayer,
    prev_playing: bool,
    prev_playhead: u32,
    #[cfg(target_os = "windows")]
    last_stage_seq: u64,
}

impl NativeApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        cfg: NativeConfig,
        cfg_path: PathBuf,
        theme: Theme,
        offline: bool,
    ) -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|x| x.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        let (cjk_font, font_info) = fonts::install_fonts(&cc.egui_ctx, &exe_dir);
        cc.egui_ctx.set_visuals(theme.egui_visuals.clone());

        let state = AppState::bootstrap(&cfg, offline);
        mw_ui_core::showzh::set_enabled(state.language_zh);
        let controller = DegradeController::with_defaults(cfg.frontend_enum());
        let theme_key = (theme.skin, theme.scheme);
        let mut app = NativeApp {
            state,
            theme,
            theme_key,
            controller,
            echo: None,
            egui_fe: mw_ui_egui::EguiFrontend::new(),
            cfg,
            cfg_path,
            cjk_font,
            font_info,
            last_time: 0.0,
            emergency: None,
            renderer: "eframe/glow".to_string(),
            vsync_grace: 0,
            sync_poller: std::env::var("MW_SYNC_FILE").ok().filter(|s| !s.trim().is_empty()).map(crate::sync::SyncPoller::new),
            #[cfg(target_os = "windows")]
            stage_host: None,
            #[cfg(target_os = "windows")]
            stage_init_tried: false,
            #[cfg(target_os = "windows")]
            audio_player: crate::audio_player::NativeAudioPlayer::new(),
            prev_playing: false,
            prev_playhead: 0,
            #[cfg(target_os = "windows")]
            last_stage_seq: u64::MAX,
        };
        // 命令行 --open=<工程名>：启动后直接打开工程（验收 / 演示 / 直达工作台）
        if let Ok(name) = std::env::var("MW_OPEN_PROJECT") {
            if !name.is_empty() {
                app.state.open_project(&name);
            }
        }
        if let Ok(m) = std::env::var("MW_START_MODE") {
            if app.state.has_project() {
                use mw_ui_core::state::Mode;
                match m.as_str() {
                    "normal" => app.state.switch_mode(Mode::Normal),
                    "pro" => {
                        app.state.switch_mode(Mode::Pro);
                        // 对齐 Web `autoSelectFirstSeg`：优先「有背景 + 有台词」的段，退而第一句台词；
                        // 注意 select_line 接收 0-based 下标。
                        let pick_line = app.state.segments.iter()
                            .find(|sg| sg.frames > 0 && sg.kind == "dialog" && !sg.scene.get("background").map(|b| b.is_null()).unwrap_or(true))
                            .or_else(|| app.state.segments.iter().find(|sg| sg.frames > 0 && sg.kind == "dialog"))
                            .or_else(|| app.state.segments.iter().find(|sg| sg.frames > 0))
                            .map(|sg| sg.line);
                        if let Some(line1) = pick_line.filter(|l| *l > 0) {
                            app.state.select_line(line1 - 1);
                        }
                    }
                    "avg" => app.state.switch_mode(Mode::Avg),
                    "stage" => app.state.switch_mode(Mode::Composer),
                    "battle" => app.state.switch_mode(Mode::Battle),
                    _ => {}
                }
            }
        }
        if let Ok(f) = std::env::var("MW_START_FRAME") {
            if let Ok(fr) = f.parse::<u32>() {
                app.state.playhead_frame = fr;
            }
        }
        if let Ok(line) = std::env::var("MW_START_LINE") {
            if let Ok(l1) = line.parse::<usize>() {
                app.state.select_line(l1.saturating_sub(1));
                if let Ok(f) = std::env::var("MW_START_FRAME") {
                    if let Ok(fr) = f.parse::<u32>() { app.state.playhead_frame = fr; }
                }
            }
        }
        if std::env::var("MW_START_FOCUS_PREVIEW").as_deref() == Ok("1") {
            app.state.focus_preview = true;
        }
        // 首帧前：首选 echo 时执行启动自检，失败立即自动降级到 egui 保底
        if app.controller.preferred() == FrontendId::Echo {
            app.boot_echo(&cc.egui_ctx, 0.0);
        }
        app.sync_degrade_status(0.0);
        app
    }

    fn probe(&self, ctx: &egui::Context) -> FrontendProbe {
        let vp = ctx.screen_rect();
        FrontendProbe {
            cjk_font: self.cjk_font,
            pixels_per_point: ctx.pixels_per_point(),
            viewport: [vp.width(), vp.height()],
            renderer: self.renderer.clone(),
        }
    }

    /// 新建 echo 实例并做启动自检；自检失败按自动降级处理。
    fn boot_echo(&mut self, ctx: &egui::Context, now: f64) {
        let probe = self.probe(ctx);
        let mut echo = mw_ui_echo::EchoFrontend::new();
        match echo.self_check(&probe) {
            Ok(()) => {
                self.echo = Some(echo);
            }
            Err(e) => {
                self.echo = None;
                if self.controller.on_error(&e, now) {
                    self.state.push_toast(ToastLevel::Warn, &format!("echo 前端启动自检未通过，已自动切换到 egui 保底界面：{}", e.describe()));
                }
            }
        }
    }

    fn sync_degrade_status(&mut self, now: f64) {
        let st = self.controller.status(now);
        self.state.active_frontend = st.active;
        self.state.auto_degraded = st.auto_degraded;
        self.state.degrade_reason = st.reason;
        self.state.degrade_cooldown = st.cooldown_remaining;
        self.state.degrade_count = st.degrade_count;
    }

    fn on_echo_error(&mut self, err: FrontendError, now: f64) {
        let switched = self.controller.on_error(&err, now);
        if switched {
            self.echo = None;
            // 清理瞬态浮层，避免保底界面残留半开弹窗
            self.state.modal = None;
            self.state.ctx_menu = None;
            self.state.push_toast(ToastLevel::Warn, &format!("echo 界面出现异常，已自动切换到 egui 保底界面：{}", err.describe()));
        }
    }

    fn save_config(&mut self) {
        let p = &self.state.prefs;
        self.cfg.set_skin(p.skin);
        self.cfg.set_scheme(p.scheme);
        self.cfg.frontend = p.frontend_choice.id().to_string();
        self.cfg.egui_manual = p.frontend_choice == FrontendId::Egui;
        self.cfg.server_url = p.server_url.clone();
        self.cfg.autosave = self.state.autosave;
        self.cfg.reduce_motion = self.state.reduce_motion;
        self.cfg.language = if self.state.language_zh { "zh-CN".into() } else { "en".into() };
        self.cfg.guide_left_open = self.state.guide.left_open;
        self.cfg.guide_right_open = self.state.guide.right_open;
        self.cfg.window = self.state.window;
        if let Err(e) = self.cfg.save(&self.cfg_path) {
            self.state.push_toast(ToastLevel::Error, &format!("保存界面配置失败：{e}"));
        }
    }

    fn process_outbox(&mut self, ctx: &egui::Context, now: f64) {
        let cmds: Vec<AppCommand> = self.state.outbox.drain(..).collect();
        for cmd in cmds {
            match cmd {
                AppCommand::SaveConfig => self.save_config(),
                AppCommand::SwitchFrontend(id) => {
                    let changed = self.controller.manual_select(id, now);
                    if changed {
                        self.state.prefs.frontend_choice = id;
                        self.cfg.set_frontend(id);
                        self.save_config();
                        match id {
                            FrontendId::Echo => {
                                self.boot_echo(ctx, now);
                                if self.echo.is_some() {
                                    self.state.push_toast(ToastLevel::Info, "已切换到 echo 原生界面");
                                }
                            }
                            FrontendId::Egui => {
                                self.echo = None;
                                self.state.push_toast(ToastLevel::Info, "已切换到 egui 保底界面（可在主题设置中随时切回 echo）");
                            }
                        }
                    }
                }
                AppCommand::RetryEcho => {
                    if self.controller.active() == FrontendId::Egui {
                        self.controller.retry_echo(now);
                        self.state.prefs.frontend_choice = FrontendId::Echo;
                        self.cfg.set_frontend(FrontendId::Echo);
                        self.save_config();
                        self.boot_echo(ctx, now);
                        if self.echo.is_some() {
                            self.state.push_toast(ToastLevel::Info, "已切回 echo 原生界面");
                        }
                    }
                }
                AppCommand::Reconnect(url) => {
                    self.state.prefs.server_url = url.clone();
                    self.state.reconnect(&url);
                    self.save_config();
                }
                AppCommand::Minimize => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
                AppCommand::ToggleMaximize => {
                    let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
                }
                AppCommand::Quit => {
                    self.state.window = [ctx.screen_rect().width(), ctx.screen_rect().height()];
                    self.save_config();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        self.sync_degrade_status(now);
    }

    fn run_echo(&mut self, ctx: &egui::Context, now: f64) {
        let Some(mut echo) = self.echo.take() else {
            // 实例丢失：视为不可恢复错误，立即切 egui
            self.on_echo_error(FrontendError::unrecoverable("echo 前端实例缺失"), now);
            return;
        };
        let state = &mut self.state;
        let theme = &self.theme;
        if let Some(msg) = state.debug_force_echo_error.take() {
            self.on_echo_error(FrontendError::unrecoverable(msg), now);
            return;
        }
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // 验收/诊断开关：MW_DEBUG_ECHO_FAULT=panic|render|compat 用于在真机上验证自动降级链路（不影响正常使用）。
            if let Ok(kind) = std::env::var("MW_DEBUG_ECHO_FAULT") {
                match kind.as_str() {
                    "panic" => panic!("QA 注入：echo 模拟不可恢复 panic"),
                    "render" => return Err(FrontendError::render("QA 注入：echo 模拟渲染失败")),
                    "compat" => return Err(FrontendError::compat("QA 注入：echo 模拟兼容性检查失败")),
                    "unrecoverable" => return Err(FrontendError::unrecoverable("QA 注入：echo 模拟不可恢复错误")),
                    _ => {}
                }
            }
            let mut env = UiEnv::new(ctx, state, theme);
            echo.update(&mut env)
        }));
        match r {
            Ok(Ok(())) => {
                self.controller.on_frame_ok();
                self.echo = Some(echo);
            }
            Ok(Err(e)) => {
                self.on_echo_error(e, now);
                // 未触发降级（可恢复错误未达阈值）：放回继续用；触发降级时 on_echo_error 已丢弃实例
                if !self.controller.auto_degraded() {
                    self.echo = Some(echo);
                } else {
                    self.echo = None;
                }
            }
            Err(payload) => {
                let msg = panic_message(payload);
                self.on_echo_error(FrontendError::panic(msg), now);
                // 异常实例直接丢弃，重试时用全新实例
                self.echo = None;
            }
        }
    }

    fn run_egui(&mut self, ctx: &egui::Context, now: f64) {
        let fe = &mut self.egui_fe;
        let state = &mut self.state;
        let theme = &self.theme;
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut env = UiEnv::new(ctx, state, theme);
            fe.update(&mut env)
        }));
        match r {
            Ok(Ok(())) => {
                self.controller.on_frame_ok();
            }
            Ok(Err(e)) => {
                self.emergency = Some(format!("egui 保底前端报告错误：{}", e.describe()));
            }
            Err(payload) => {
                self.emergency = Some(format!("egui 保底前端发生异常：{}", panic_message(payload)));
            }
        }
        let _ = now;
    }

    /// 连 egui 保底都异常时的最后兜底画面（纯宿主绘制 + 最小交互）。
    fn draw_emergency(&mut self, ctx: &egui::Context, now: f64) {
        let reason = self.emergency.clone().unwrap_or_else(|| "未知错误".into());
        let t = self.theme.tokens.clone();
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(t.bg_app).inner_margin(egui::Margin::symmetric(24.0, 24.0)))
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(format!("{} · 紧急恢复界面", mw_ui_core::gen_assets::changelog::PRODUCT_NAME)).size(22.0).strong());
                ui.add_space(8.0);
                ui.label(egui::RichText::new("echo 原生界面与 egui 保底界面都出现了异常；程序仍可操作：").size(13.0));
                ui.label(egui::RichText::new(&reason).size(12.0).color(t.danger_ink));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.button("重试 echo 原生界面").clicked() {
                        self.emergency = None;
                        self.controller.retry_echo(now);
                        self.state.prefs.frontend_choice = FrontendId::Echo;
                        self.boot_echo(ctx, now);
                    }
                    if ui.button("重试 egui 保底界面").clicked() {
                        self.emergency = None;
                        self.egui_fe = mw_ui_egui::EguiFrontend::new();
                    }
                    if ui.button("退出").clicked() {
                        self.save_config();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.add_space(12.0);
                ui.label(egui::RichText::new("提示：工程文件未被改动；可重启程序，或从完整版（Tauri 工作台）打开同一个工程。").size(12.0).color(t.fg2));
                let _ = &self.font_info;
            });
    }
}

impl eframe::App for NativeApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);
        let dt = (now - self.last_time).max(0.0);
        let _ = dt;
        self.last_time = now;

        #[cfg(target_os = "windows")]
        {
            let vkeys = crate::stage_host::drain_virtual_keys();
            if !vkeys.is_empty() && self.controller.active() == FrontendId::Echo {
                for (k, m) in vkeys {
                    mw_ui_echo::handle_virtual_key(ctx, &mut self.state, &k, &m);
                }
            }
        }

        // 主题：皮肤/亮暗偏好变化 → 下一帧前重建（不重建工程/剧本）
        let want = (self.state.prefs.skin, resolve_scheme(self.state.prefs.scheme));
        if want != self.theme_key {
            self.theme = Theme::from_scheme(want.0, want.1);
            self.theme_key = want;
            ctx.set_visuals(self.theme.egui_visuals.clone());
        }

        self.state.now = now;
        self.state.tick(now);
        if let Some(sp) = self.sync_poller.as_mut() {
            sp.poll(&mut self.state, now);
        }
        self.state.window = [ctx.screen_rect().width(), ctx.screen_rect().height()];

        // 冷却到期：自动重试 echo（每次重试用全新实例 + 自检）
        if self.controller.try_recover(now) {
            self.boot_echo(ctx, now);
            self.sync_degrade_status(now);
        }

        // 窗口最小化时跳过前端绘制，避免无谓报错
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if !minimized {
            if self.emergency.is_some() {
                self.draw_emergency(ctx, now);
            } else {
                match self.controller.active() {
                    FrontendId::Echo => self.run_echo(ctx, now),
                    FrontendId::Egui => self.run_egui(ctx, now),
                }
            }
        }
        self.process_outbox(ctx, now);

        #[cfg(target_os = "windows")]
        {
            if mw_ui_core::stage_bridge::enabled() && !self.stage_init_tried {
                self.stage_init_tried = true;
                let url = self.state.backend.base_url();
                self.stage_host = Some(crate::stage_host::PixelStageHost::new(frame, &url));
            }
            // 非舞台界面（首页/手册/战斗等本帧无 draw_stage 调用）强制隐藏像素 WebView，绝不遮挡其它页面
            let seq_now = mw_ui_core::stage_bridge::slot_snapshot().frame_seq;
            if seq_now == self.last_stage_seq {
                mw_ui_core::stage_bridge::update_slot(|s| { s.rect = None; });
            }
            self.last_stage_seq = seq_now;
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-pixel-cand-area"), 0.0_f32));
            let slot = mw_ui_core::stage_bridge::slot_snapshot();
            let is_echo = self.controller.active() == FrontendId::Echo && self.emergency.is_none();
            if let Some(host) = self.stage_host.as_mut() {
                host.sync_with_slot(&slot, is_echo, ctx);
            }
            if !is_echo {
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-pixel-stage-shown"), false));
            }
            // 原生音频播放：与播放状态与音频 cue 同步
            mw_ui_core::stage_bridge::sync_audio_tick(&self.state, self.prev_playing, self.prev_playhead);
            self.prev_playing = self.state.playing;
            self.prev_playhead = self.state.playhead_frame;
            let audio_cmds = mw_ui_core::stage_bridge::drain_audio_cmds();
            if !audio_cmds.is_empty() {
                let su = self.state.backend.base_url();
                self.audio_player.poll(audio_cmds, &su, "");
            }
            if self.state.playing || self.prev_playing {
                ctx.request_repaint_after(Duration::from_millis(30));
            }
        }

        self.vsync_grace = self.vsync_grace.wrapping_add(1);

        // 重绘节奏：播放 / toast / 动画 / 降级冷却期间加快
        let busy = self.state.playing
            || !self.state.toasts.items().is_empty()
            || self.state.modal.is_some()
            || self.controller.auto_degraded();
        ctx.request_repaint_after(Duration::from_millis(if busy { 40 } else { 200 }));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        #[cfg(target_os = "windows")]
        self.audio_player.stop();
        self.save_config();
    }
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        s.to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "未知 panic".to_string()
    }
}

/// 宿主启动辅助：把 CLI/URL 覆盖落到配置后解析主题（首帧前定主题，避免闪烁）。
pub fn bootstrap_config(cli: &mw_ui_core::config::CliOverrides) -> (NativeConfig, PathBuf, Theme, bool) {
    if let Some(home) = &cli.home {
        std::env::set_var("MW_NATIVE_HOME", home);
    }
    let cfg_path = default_config_path();
    let mut cfg = NativeConfig::load(&cfg_path);
    cfg.apply_overrides(cli);
    let theme = Theme::from_scheme(cfg.skin_enum(), resolve_scheme(cfg.scheme_pref()));
    (cfg, cfg_path, theme, cli.offline)
}
