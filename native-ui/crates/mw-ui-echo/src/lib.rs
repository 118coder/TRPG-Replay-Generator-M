//! echo 原生前端（默认，1:1 复刻现有 Web 前端）：独立 crate，只依赖 `mw-ui-core` + egui 绘制原语。
//!
//! 模块：
//! - `widgets` 自绘基础控件（按 token 五态）
//! - `shell` 顶栏/左图标栏/状态栏；`home` 首页；`normal` / `pro` / `avg` / `composer` / `battle` / `guide` 各页面
//! - `dialogs` 全局弹窗（设置七分页、导出、问题、历史、快捷键、命令面板、打开工程、确认守护）
//! - `overlays` Toast 与右键菜单；`preview` 原生简化舞台；`commands` 命令面板与公共动作

pub mod assets;
mod avg;
pub mod avg_station_drag;
pub mod battle;
pub mod changelog_data;
pub mod commands;
pub mod ae_graph_editor;
pub mod composer;
pub mod dialogs;
pub mod extras;
pub mod fx_console;
pub mod guide;
pub mod home;
mod model;
pub mod normal;
pub mod overlays;
pub mod preview;
pub mod rgldoc;
pub mod pro;
pub mod shell;
pub mod stage_view;
pub mod svgicon;
pub mod uistate;
pub mod widgets;

pub use uistate::EchoUi;

use egui::{Key, Modifiers};
use mw_ui_core::frontend::{Frontend, FrontendError, FrontendId, FrontendProbe, UiEnv};
use mw_ui_core::state::{AppState, Modal, Mode, ToastLevel, View};
use mw_ui_core::theme::Theme;

pub struct EchoFrontend {
    pub ui: EchoUi,
}

impl Default for EchoFrontend {
    fn default() -> Self {
        EchoFrontend { ui: EchoUi::default() }
    }
}

impl EchoFrontend {
    pub fn new() -> Self {
        Self::default()
    }
}


/// 确保 `"mw-bold"` 字体族已绑定（幂等）：宿主 fonts.rs 已加载粗体时不改动；
/// 无头测试或未走宿主字体初始化的上下文自动把粗体字体文件或 Proportional 字体族绑定到 `"mw-bold"`。
pub fn ensure_bold_family(ctx: &egui::Context) {
    use std::sync::atomic::Ordering::Relaxed;
    if widgets::BOLD_READY.load(Relaxed) {
        return;
    }
    let has = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ctx.fonts(|f| f.families().into_iter().any(|fam| fam == egui::FontFamily::Name("mw-bold".into())))
    })).unwrap_or(false);
    if has {
        widgets::BOLD_READY.store(true, Relaxed);
        return;
    }
    let mut defs = egui::FontDefinitions::default();
    // 合并宿主可能已有的中文字体族（优先保留 msyh/SourceHan 顺序）
    let mut list: Vec<String> = Vec::new();
    for cand in ["C:/Windows/Fonts/msyhbd.ttc", "C:/Windows/Fonts/simhei.ttf", "C:/Windows/Fonts/msyh.ttc"] {
        if let Ok(bytes) = std::fs::read(cand) {
            if bytes.len() > 100_000 {
                defs.font_data.insert("mw-fallback-bold".to_string(), egui::FontData::from_owned(bytes));
                list.push("mw-fallback-bold".to_string());
                break;
            }
        }
    }
    for f in defs.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default() {
        if !list.contains(&f) {
            list.push(f);
        }
    }
    defs.families.insert(egui::FontFamily::Name("mw-bold".into()), list);
    ctx.set_fonts(defs);
    // set_fonts 在下一帧生效；本帧先用常规字体兜底，下一帧即切换为粗体。
    ctx.request_repaint();
}

/// 无头测试用字体初始化（跨平台、幂等）：按仓库相对路径/系统字体顺序查找中文字体，
/// 仅把“确实已加载”的字体名写入 `mw-bold` 字族，避免云端 Windows runner 缺字体时
/// egui 因引用不存在的字体名而 panic（`No font data found for ...`）。
pub fn init_test_fonts(ctx: &egui::Context) {
    use std::path::PathBuf;
    let mut fdefs = egui::FontDefinitions::default();
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut cjk: Option<Vec<u8>> = None;
    let mut cjk_candidates: Vec<PathBuf> = vec![
        manifest.join("../../../frontend/skins/echo/fonts/SourceHanSansCN-Regular.otf"),
        PathBuf::from("E:/网页小工具/摸工坊/frontend/skins/echo/fonts/SourceHanSansCN-Regular.otf"),
        PathBuf::from("C:/Windows/Fonts/msyh.ttc"),
        PathBuf::from("C:/Windows/Fonts/simhei.ttf"),
        PathBuf::from("C:/Windows/Fonts/simsun.ttc"),
    ];
    if let Ok(dir) = std::env::var("MW_NATIVE_FONT_DIR") {
        cjk_candidates.insert(0, PathBuf::from(dir).join("SourceHanSansCN-Regular.otf"));
    }
    for p in &cjk_candidates {
        if let Ok(bytes) = std::fs::read(p) {
            if bytes.len() > 100_000 {
                cjk = Some(bytes);
                break;
            }
        }
    }
    let mut names: Vec<String> = Vec::new();
    if let Some(bytes) = cjk {
        fdefs.font_data.insert("test-cjk".into(), egui::FontData::from_owned(bytes));
        fdefs.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "test-cjk".into());
        fdefs.families.entry(egui::FontFamily::Monospace).or_default().push("test-cjk".into());
        names.push("test-cjk".into());
    }
    for p in ["C:/Windows/Fonts/msyhbd.ttc", "C:/Windows/Fonts/simhei.ttf"] {
        if let Ok(bytes) = std::fs::read(p) {
            if bytes.len() > 100_000 {
                fdefs.font_data.insert("test-bold".into(), egui::FontData::from_owned(bytes));
                names.push("test-bold".into());
                break;
            }
        }
    }
    for f in fdefs.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default() {
        if !names.contains(&f) {
            names.push(f);
        }
    }
    if !names.is_empty() {
        fdefs.families.insert(egui::FontFamily::Name("mw-bold".into()), names);
    }
    ctx.set_fonts(fdefs);
    widgets::BOLD_READY.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// token 完整性校验（等价于前端 CSS lint 的编译期检查）：不满足即视为 echo 前端不可用 → 自动降级。
pub fn validate_theme(theme: &Theme) -> Result<(), FrontendError> {
    let t = theme.t();
    let required: [(&str, egui::Color32); 8] = [
        ("bg_app", t.bg_app),
        ("bg_raised", t.bg_raised),
        ("fg1", t.fg1),
        ("fg2", t.fg2),
        ("accent", t.accent),
        ("line1", t.line1),
        ("solid", t.solid),
        ("danger", t.danger),
    ];
    for (name, c) in required {
        if c.a() == 0 {
            return Err(FrontendError::self_check(format!("主题 token `{name}` 透明/缺失")));
        }
    }
    if t.fs.iter().any(|s| !s.is_finite() || *s < 11.0) {
        return Err(FrontendError::self_check("字号阶梯违反最小 11px 契约"));
    }
    if !(t.top_h.is_finite() && t.rail_w.is_finite() && t.ctl_h.is_finite()) || t.top_h < 24.0 || t.rail_w < 32.0 {
        return Err(FrontendError::self_check("外壳尺寸 token 非法"));
    }
    if t.radius.iter().any(|r| !r.is_finite() || *r < 0.0) {
        return Err(FrontendError::self_check("圆角 token 非法"));
    }
    if theme.egui_visuals.panel_fill.a() == 0 {
        return Err(FrontendError::self_check("egui 视觉派生失败"));
    }
    Ok(())
}

impl Frontend for EchoFrontend {
    fn id(&self) -> FrontendId {
        FrontendId::Echo
    }

    fn title(&self) -> &'static str {
        "echo 原生界面"
    }

    fn self_check(&mut self, probe: &FrontendProbe) -> Result<(), FrontendError> {
        if !probe.cjk_font {
            return Err(FrontendError::compat("未加载到中文字体（思源黑体/微软雅黑），中文界面无法正常渲染"));
        }
        if !probe.pixels_per_point.is_finite() || probe.pixels_per_point <= 0.1 || probe.pixels_per_point > 8.0 {
            return Err(FrontendError::compat(format!("DPI 缩放异常（pixels_per_point={}）", probe.pixels_per_point)));
        }
        if probe.renderer.trim().is_empty() {
            return Err(FrontendError::compat("渲染后端信息缺失"));
        }
        Ok(())
    }

    fn update(&mut self, env: &mut UiEnv<'_>) -> Result<(), FrontendError> {
        let ctx: egui::Context = (*env.ctx).clone();
        let theme: &Theme = env.theme;
        let state: &mut AppState = &mut *env.state;

        ensure_bold_family(&ctx);
        validate_theme(theme)?;
        let screen = ctx.screen_rect();
        if !screen.width().is_finite() || !screen.height().is_finite() || screen.width() <= 0.0 {
            return Err(FrontendError::unrecoverable("视口尺寸非法（非有限值或 ≤0）"));
        }
        if screen.width() < 480.0 || screen.height() < 320.0 {
            return Err(FrontendError::compat(format!(
                "可用视口过小（{:.0}×{:.0}，低于 480×320 下限）",
                screen.width(),
                screen.height()
            )));
        }

        self.ui.sync(state);
        self.ui.frames = self.ui.frames.wrapping_add(1);
        handle_keys(&ctx, state, &mut self.ui);

        let frame = egui::Frame::none().fill(theme.tokens.bg_app);
        let ui_state = &mut self.ui;
        egui::CentralPanel::default().frame(frame).show(&ctx, |ui| {
            let st: &mut AppState = state;
            let t = &theme.tokens;
            let es = ui_state;
            ui.set_clip_rect(ui.max_rect());
            match st.view {
                View::Home => home::draw(ui, st, t, es),
                View::Guide => guide::draw(ui, st, t),
                View::Workspace => {
                    let rects = shell::draw(ui, st, t, es);
                    let content = rects.content;
                    let p = ui.painter().with_clip_rect(content);
                    p.rect_filled(content, 0.0, t.bg_app);
                    ui.allocate_ui_at_rect(content, |ui| {
                        ui.set_clip_rect(content);
                        match st.mode {
                            Mode::Normal => normal::draw(ui, st, t, es),
                            Mode::Pro => pro::draw(ui, st, t, es),
                            Mode::Avg => avg::draw(ui, st, t, es),
                            Mode::Composer => composer::draw(ui, st, t, es),
                            Mode::Battle => battle::draw(ui, st, t, es),
                        }
                    });
                }
            }
        });

        extras::draw_coach_overlay(&ctx, state, &theme.tokens);
        overlays::draw_toasts(&ctx, state, &mut self.ui, &theme.tokens);
        dialogs::draw_modal(&ctx, state, &mut self.ui, &theme.tokens);
        overlays::draw_ctx_menu(&ctx, state, &mut self.ui, &theme.tokens);
        // 非专业模式的专注全屏像素预览（按 F 或 AVG「全屏」按钮进入，Esc / F / 双击退出）
        if state.focus_preview && state.mode != Mode::Pro {
            let screen = ctx.screen_rect();
            egui::Area::new(egui::Id::new("mw-global-focus-preview"))
                .order(egui::Order::Foreground)
                .fixed_pos(screen.min)
                .show(&ctx, |ui| {
                    let p = ui.painter().with_clip_rect(screen);
                    p.rect_filled(screen, 0.0, egui::Color32::BLACK);
                    let mut w = screen.width();
                    let mut h = w * 9.0 / 16.0;
                    if h > screen.height() { h = screen.height(); w = h * 16.0 / 9.0; }
                    let shell = egui::Rect::from_center_size(screen.center(), egui::vec2(w, h));
                    stage_view::draw_stage(ui, shell.shrink(1.0), state, stage_view::StageOpts { grid: false, safe: false, coords: false, show_subtitle_fallback: true });
                    if ui.interact(screen, ui.id().with("focus-close"), egui::Sense::click()).double_clicked() {
                        state.focus_preview = false;
                    }
                    widgets::draw_text(ui, screen, egui::Rect::from_min_max(egui::pos2(screen.left(), screen.bottom() - 26.0), screen.max), "完全预览 · 双击画面或按 Esc 退出 · Space 播放/暂停", 11.0, egui::Color32::from_rgb(180, 184, 190), egui::Align2::CENTER_CENTER);
                });
        }
        // AE 风格 FX Console 快捷特效面板（Ctrl+Space 呼出；演出模式重点使用，其它模式亦可用）
        {
            let fx_state = ctx.data(|d| d.get_temp::<crate::fx_console::FxConsoleState>(egui::Id::new("mw-fx-console-state"))).unwrap_or_default();
            let mut fx_state = fx_state;
            egui::CentralPanel::default().frame(egui::Frame::none()).show(&ctx, |ui| {
                crate::fx_console::draw_fx_console(ui, state, &theme.tokens, &mut fx_state);
            });
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-fx-console-state"), fx_state.clone()));
            mw_ui_core::stage_bridge::set_extra_occluded(state.modal.is_some() || state.ctx_menu.is_some() || state.show_search || fx_state.open);
        }
        mw_ui_core::stage_bridge::set_extra_occluded(state.modal.is_some() || state.ctx_menu.is_some() || state.show_search);
        Ok(())
    }
}

/// 处理从 WebView2 像素舞台子窗口回传的虚拟按键（当用户点击舞台导致键盘焦点在子窗口时保持全局快捷键一致）。
pub fn handle_virtual_key(ctx: &egui::Context, st: &mut AppState, key_name: &str, mods_s: &str) {
    let ctrl = mods_s.contains('c');
    let shift = mods_s.contains('s');
    let alt = mods_s.contains('a');
    if key_name == "Escape" {
        if crate::pro::pro_timeline::pro_tl_extra::close_any_open(ctx) { return; }
        if st.modal.is_some() {
            if matches!(st.modal, Some(Modal::Settings(_))) { st.outbox.push(mw_ui_core::state::AppCommand::SaveConfig); }
            st.modal = None;
        } else if st.focus_preview { st.focus_preview = false; }
        else if st.playing { st.playing = false; }
        return;
    }
    if st.modal.is_some() { return; }
    if key_name == "Tab" {
        if st.mode == Mode::Pro && crate::pro::open_tab_menu_ctx(ctx, st) { return; }
        if st.mode == Mode::Avg && crate::avg::open_tab_menu_ctx(ctx, st) { return; }
    }
    if crate::pro::pro_quick::menu_open(ctx) { return; }
    if ctrl && !alt && key_name == "E" { if st.has_project() { st.modal = Some(Modal::Export); } return; }
    if ctrl && !alt && key_name == "S" { if st.has_project() { st.save_project(); } return; }
    if ctrl && shift && key_name == "Z" { st.redo(); return; }
    if ctrl && !shift && key_name == "Z" { st.undo(); return; }
    if ctrl && !alt && key_name == "F" { if st.has_project() { st.show_search = !st.show_search; } return; }
    if ctrl && key_name == "K" {
        if st.mode == Mode::Pro && st.view == View::Workspace {
            crate::pro::pro_timeline::pro_tl_extra::split_at_playhead(st);
        }
        return;
    }
    if ctrl || alt { return; }
    match key_name {
        "Space" => st.playing = !st.playing,
        "F" if st.mode == Mode::Pro || st.focus_preview => st.focus_preview = !st.focus_preview,
        "G" if st.mode == Mode::Pro => st.grid_view = !st.grid_view,
        "Tab" if st.mode != Mode::Pro && st.mode != Mode::Avg => st.focus_preview = !st.focus_preview,
        "ArrowLeft" => st.playhead_frame = st.playhead_frame.saturating_sub(1),
        "ArrowRight" => st.playhead_frame = (st.playhead_frame + 1).min(st.duration_frames()),
        "ArrowUp" => { if st.selection_line > 0 { st.select_line(st.selection_line - 1); } },
        "ArrowDown" => { st.select_line(st.selection_line + 1); },
        _ => {}
    }
}

fn handle_keys(ctx: &egui::Context, st: &mut AppState, es: &mut EchoUi) {
    let in_input = ctx.wants_keyboard_input();

    // 命令面板唯一入口 Ctrl+Shift+P（输入框内也响应，用于从编辑中直达命令）
    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::P)) {
        if matches!(st.modal, Some(Modal::CommandPalette)) {
            st.modal = None;
        } else {
            st.modal = Some(Modal::CommandPalette);
            st.cmd_query.clear();
            es.cmd_sel = 0;
        }
        return;
    }

    // Esc：先关弹窗/菜单，再退出专注预览/停止播放
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        if crate::pro::pro_timeline::pro_tl_extra::close_any_open(&ctx) {
            return;
        }
        let fxc_open = ctx.data(|d| d.get_temp::<crate::fx_console::FxConsoleState>(egui::Id::new("mw-fx-console-state")).map(|f| f.open).unwrap_or(false));
        if fxc_open {
            ctx.data_mut(|d| {
                let mut f: crate::fx_console::FxConsoleState = d.get_temp(egui::Id::new("mw-fx-console-state")).unwrap_or_default();
                f.close();
                d.insert_temp(egui::Id::new("mw-fx-console-state"), f);
            });
            return;
        }
        if st.modal.is_some() {
            if matches!(st.modal, Some(Modal::Settings(_))) {
                st.outbox.push(mw_ui_core::state::AppCommand::SaveConfig);
            }
            st.modal = None;
        } else if ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-shell-layout-menu"))).unwrap_or(false) {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-shell-layout-menu"), false));
        } else if st.ctx_menu.is_some() {
            st.ctx_menu = None;
        } else if st.coach_active {
            st.coach_active = false;
            extras::clear_coach();
        } else if st.focus_preview {
            st.focus_preview = false;
        } else if st.playing {
            st.playing = false;
        }
        return;
    }

    // 弹窗期间只处理弹窗自身按键（命令面板在 dialogs 内处理）
    if st.modal.is_some() {
        return;
    }
    // 共享卡片快捷/右键菜单打开时，按键交给浮层（Esc 已在上方 close_any_open 处理）
    if crate::pro::pro_quick::menu_open(&ctx) {
        return;
    }

    // 保存：Ctrl+S（输入态也允许）
    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
        if st.has_project() {
            st.save_project();
        }
        return;
    }

    // 固定预览 Ctrl+Alt+E / 取消固定 Ctrl+Alt+Q（基线 R2-04：不与 Ctrl+E 导出撞车）
    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::ALT, Key::E)) {
        st.preview_pinned = true;
        st.toast(ToastLevel::Info, "已固定当前预览画面（Ctrl+Alt+Q 取消固定）");
        return;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::ALT, Key::Q)) {
        st.preview_pinned = false;
        st.toast(ToastLevel::Info, "已取消固定预览，恢复实时跟随");
        return;
    }
    // Ctrl+R 仅在编辑器输入焦点内重载工程（非输入态由外壳拦截，不触发全局重载）
    if in_input && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::R)) {
        if st.has_project() {
            let name = st.project_name.clone().unwrap_or_default();
            st.open_project(&name);
            st.toast(ToastLevel::Info, "已从工程重新载入剧本");
        }
        return;
    }
    // 导出 Ctrl+E（非输入态）
    if !in_input && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::E)) {
        if st.has_project() {
            st.modal = Some(Modal::Export);
        }
        return;
    }
    // 撤销 / 重做（非输入态；输入态交给文本框自身）
    if !in_input && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)) {
        st.redo();
        return;
    }
    if !in_input && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
        st.undo();
        return;
    }
    // 查找 Ctrl+F（仅有工程时；输入态不拦截）
    if !in_input && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
        if st.has_project() {
            st.show_search = !st.show_search;
        }
        return;
    }
    // Ctrl+K：只属于专业时间轴（切开）与演出台（合成设置），非专业模式不再兼容全局搜索
    let pro_ck = st.view == View::Workspace && st.mode == Mode::Pro;
    if !in_input && pro_ck && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
        match (st.view, st.mode) {
            (View::Workspace, Mode::Pro) => {
                crate::pro::pro_timeline::pro_tl_extra::split_at_playhead(st);
            }
            (View::Workspace, Mode::Composer) => {
                // 演出台模块内已通过 raw.events 监听 Ctrl+K 打开合成设置弹窗，这里不抢占提示
            }
            _ => {
                st.toast(ToastLevel::Info, "Ctrl+K 只在专业时间轴（切开片段）与演出台（合成设置）生效；全局搜索请用 Ctrl+Shift+P");
            }
        }
        return;
    }
    // 快捷键总表：? 或 F1（非输入态，按一次打开）
    if !in_input
        && (ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1))
            || ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Slash))
            || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Questionmark)))
    {
        st.modal = Some(Modal::Shortcuts);
        return;
    }
    if in_input {
        return;
    }

    // 1..5 切换五个主模式
    let mode_keys: [(Key, Mode); 5] = [
        (Key::Num1, Mode::Normal),
        (Key::Num2, Mode::Pro),
        (Key::Num3, Mode::Avg),
        (Key::Num4, Mode::Composer),
        (Key::Num5, Mode::Battle),
    ];
    for (key, mode) in mode_keys {
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
            if st.has_project() {
                st.switch_mode(mode);
            } else {
                st.toast(ToastLevel::Info, "请先打开或新建工程");
            }
            return;
        }
    }

    if st.view != View::Workspace || !st.has_project() {
        return;
    }



    // 空格：播放 / 暂停
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space)) {
        st.playing = !st.playing;
        return;
    }

    // 专业模式单键：F 专注预览 / G 网格 / V 选择 / C 剃刀 / S 吸附 / \ 适应
    if st.mode == Mode::Pro {
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F)) {
            st.focus_preview = !st.focus_preview;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::G)) {
            st.grid_view = !st.grid_view;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::V)) {
            st.tl_tool = mw_ui_core::state::TlTool::Select;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::C)) {
            st.tl_tool = mw_ui_core::state::TlTool::Razor;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::S)) {
            st.snap = !st.snap;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backslash)) {
            st.zoom_px_per_sec = 64.0;
            es.tl_scroll_s = 0.0;
        }
    }

    // 非专业模式 Tab 全屏舞台预览（AVG 下 Tab 由卡片快捷菜单/插入菜单接管）
    if st.mode != Mode::Pro && st.mode != Mode::Avg && !ctx.wants_keyboard_input()
        && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
        st.focus_preview = !st.focus_preview;
        return;
    }
    // 五种模式统一按 F 进入/退出全屏像素舞台预览（非输入态，文本输入框打字不拦截）
    if !ctx.wants_keyboard_input() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F)) {
        st.focus_preview = !st.focus_preview;
        return;
    }

    // 方向键：←/→ 1 帧，Shift 5 帧，Alt 5 秒（150 帧）；↑/↓ 上一句/下一句
    let total = st.duration_frames();
    if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowLeft)) {
        st.playhead_frame = st.playhead_frame.saturating_sub(150);
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowRight)) {
        st.playhead_frame = (st.playhead_frame + 150).min(total);
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::ArrowLeft)) {
        st.playhead_frame = st.playhead_frame.saturating_sub(5);
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::ArrowRight)) {
        st.playhead_frame = (st.playhead_frame + 5).min(total);
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) {
        st.playhead_frame = st.playhead_frame.saturating_sub(1);
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) {
        st.playhead_frame = (st.playhead_frame + 1).min(total);
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
        if st.selection_line > 0 {
            st.select_line(st.selection_line - 1);
        }
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
        if st.selection_line + 1 < st.line_count() {
            st.select_line(st.selection_line + 1);
        }
    }
}
