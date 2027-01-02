//! egui 保底前端（安全模式）：全部使用 egui 标准控件 + 主题派生的 Visuals，最小依赖、最稳。
//! 可在主题设置中手动启用；echo 异常/渲染失败/兼容性问题/不可恢复错误时由宿主自动切到这里。
//! 保底范围：连接/打开/新建工程、脚本编辑（多行文本）、编译信息、保存、导出、撤销重做、主题与前端切换。

use egui::{Align, Color32, Layout, RichText};
use mw_ui_core::backend::ProjectSummary;
use mw_ui_core::frontend::{Frontend, FrontendError, FrontendId, FrontendProbe, UiEnv};
use mw_ui_core::state::{AppCommand, AppState, ExportFormat, ToastLevel};
use mw_ui_core::tokens::{SchemePref, Skin};
use mw_ui_core::theme::Theme;

pub struct EguiFrontend {
    buf: String,
    rev: u64,
    first_edit: bool,
    export_fmt: ExportFormat,
    palette_open: bool,
    help_open: bool,
}

impl Default for EguiFrontend {
    fn default() -> Self {
        EguiFrontend {
            buf: String::new(),
            rev: u64::MAX,
            first_edit: false,
            export_fmt: ExportFormat::Rgpj,
            palette_open: false,
            help_open: false,
        }
    }
}

impl EguiFrontend {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Frontend for EguiFrontend {
    fn id(&self) -> FrontendId {
        FrontendId::Egui
    }
    fn title(&self) -> &'static str {
        "egui 保底界面"
    }
    fn self_check(&mut self, probe: &FrontendProbe) -> Result<(), FrontendError> {
        if !probe.pixels_per_point.is_finite() || probe.pixels_per_point <= 0.1 {
            return Err(FrontendError::compat("DPI 缩放异常"));
        }
        Ok(())
    }

    fn update(&mut self, env: &mut UiEnv<'_>) -> Result<(), FrontendError> {
        let ctx: egui::Context = (*env.ctx).clone();
        let theme: &Theme = env.theme;
        let st: &mut AppState = &mut *env.state;
        let t = &theme.tokens;

        // 应用主题派生视觉与字号/间距
        ctx.set_visuals(theme.egui_visuals.clone());
        ctx.style_mut(|s| {
            s.spacing.item_spacing = egui::vec2(8.0, 6.0);
            s.spacing.button_padding = egui::vec2(9.0, 4.0);
            s.spacing.interact_size.y = t.ctl_h;
            s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(t.f(3)));
            s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(t.f(2)));
            s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(t.f(1)));
            s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(t.f(5)));
            s.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(t.f(3)));
        });

        if self.rev != st.text_revision {
            self.buf = st.rgl.clone();
            self.rev = st.text_revision;
            self.first_edit = false;
        }

        // 保底快捷键：Ctrl+S 保存 / Ctrl+E 导出 / 1..5 切模式（非输入态）/ Space 播放暂停 / ←→ 步进帧 / Esc 停止播放
        let in_input = ctx.wants_keyboard_input();
        // Ctrl+Shift+P：保底界面打开/关闭内置简易操作窗（用 egui::Window 绘制）
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::P)) {
            self.palette_open = !self.palette_open;
        }
        if !in_input && (ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F1)) || ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::Slash))) {
            self.help_open = !self.help_open;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            if st.has_project() {
                st.save_project();
            }
        }
        if !in_input {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::E)) && st.has_project() {
                st.export_selected(self.export_fmt);
            }
            use mw_ui_core::state::Mode;
            for (key, m) in [(egui::Key::Num1, Mode::Normal), (egui::Key::Num2, Mode::Pro), (egui::Key::Num3, Mode::Avg), (egui::Key::Num4, Mode::Composer), (egui::Key::Num5, Mode::Battle)] {
                if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) && st.has_project() {
                    st.switch_mode(m);
                }
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) && st.has_project() {
                st.playing = !st.playing;
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)) && st.has_project() {
                st.playhead_frame = (st.playhead_frame + 1).min(st.duration_frames());
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft)) && st.has_project() {
                st.playhead_frame = st.playhead_frame.saturating_sub(1);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                st.playing = false;
            }
        }

        // ---------- 顶栏 ----------
        egui::TopBottomPanel::top("egui_top")
            .frame(egui::Frame::none().fill(t.bg_raised).inner_margin(egui::Margin::symmetric(12.0, 6.0)).stroke(egui::Stroke::new(1.0, t.line1)))
            .show(&ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("摸工坊 · egui 保底界面").strong().size(t.f(4)));
                    ui.separator();
                    ui.label(RichText::new(format!("皮肤 {} · {}", theme.skin.label(), match theme.scheme { mw_ui_core::Scheme::Light => "亮色", mw_ui_core::Scheme::Dark => "暗色" })).size(t.f(2)).color(t.fg2));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("重试 echo 前端").clicked() {
                            st.outbox.push(AppCommand::RetryEcho);
                            st.toast(ToastLevel::Info, "正在重试 echo 前端…");
                        }
                        if ui.button("切回 echo 原生界面").clicked() {
                            st.outbox.push(AppCommand::SwitchFrontend(FrontendId::Echo));
                        }
                    });
                });
            });

        // ---------- 降级 / 手动状态横幅 ----------
        if st.auto_degraded || st.active_frontend == FrontendId::Egui {
            let (bg, fg, text) = if st.auto_degraded {
                (
                    t.warn_soft,
                    t.warn_ink,
                    format!(
                        "已自动切换到 egui 保底界面：{}（冷却 {:.0}s 后可自动重试 echo；连续失败会退避，最长 300s）",
                        st.degrade_reason.clone().unwrap_or_else(|| "界面异常".into()),
                        st.degrade_cooldown.max(0.0)
                    ),
                )
            } else {
                (t.accent_soft, t.accent_ink, "当前为手动启用的 egui 保底界面（主题设置中可随时切回 echo 原生界面）".to_string())
            };
            egui::TopBottomPanel::top("egui_banner")
                .frame(egui::Frame::none().fill(bg).inner_margin(egui::Margin::symmetric(12.0, 6.0)))
                .show(&ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(text).color(fg).size(t.f(2)));
                        if st.auto_degraded {
                            if ui.button("立即重试 echo").clicked() {
                                st.outbox.push(AppCommand::RetryEcho);
                            }
                        }
                    });
                });
        }

        // ---------- 底部状态栏 ----------
        egui::TopBottomPanel::bottom("egui_status")
            .frame(egui::Frame::none().fill(t.bg_raised).inner_margin(egui::Margin::symmetric(10.0, 3.0)).stroke(egui::Stroke::new(1.0, t.line1)))
            .show(&ctx, |ui| {
                ui.horizontal(|ui| {
                    let conn = if st.connection.is_offline_demo() {
                        format!("离线演示 · 未连接 {}", st.connection.server_url)
                    } else if let Some(h) = &st.connection.health {
                        format!("已连接 moworkshop-server v{}", h.version)
                    } else {
                        "未连接".to_string()
                    };
                    ui.label(RichText::new(conn).size(t.f(1)).color(t.fg2));
                    ui.separator();
                    ui.label(RichText::new(if st.has_project() { format!("{} · {} 行 · {}", st.project_name.clone().unwrap_or_default(), st.rgl.lines().count(), st.compile_state.label()) } else { "未打开工程".into() }).size(t.f(1)).color(t.fg2));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new("egui 保底：可切五模式 / 编辑编译 / 播放控制 / 导出 · Ctrl+Shift+P 在 echo 可用").size(t.f(1)).color(t.fg3));
                    });
                });
            });

        // ---------- 左侧：工程 + 主题设置 ----------
        egui::SidePanel::left("egui_side")
            .resizable(true)
            .default_width(292.0)
            .frame(egui::Frame::none().fill(t.bg_surface).inner_margin(egui::Margin::symmetric(10.0, 8.0)).stroke(egui::Stroke::new(1.0, t.line1)))
            .show(&ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.label(RichText::new("连接").strong());
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut st.prefs.server_url).desired_width(150.0).hint_text("http://127.0.0.1:8787"));
                        if ui.button("重连").clicked() {
                            let url = st.prefs.server_url.clone();
                            st.outbox.push(AppCommand::Reconnect(url));
                            st.outbox.push(AppCommand::SaveConfig);
                        }
                    });
                    if let Some(h) = &st.connection.health {
                        let v = if h.version.is_empty() { String::new() } else { format!(" v{}", h.version) };
                        ui.label(RichText::new(format!("后端：{} · {}{}", st.connection.kind, h.app, v)).size(t.f(1)).color(t.ok_ink));
                    } else {
                        ui.label(RichText::new(format!("后端：{}（离线演示数据）", st.connection.kind)).size(t.f(1)).color(t.warn_ink));
                    }
                    ui.add_space(6.0);
                    ui.separator();

                    ui.label(RichText::new("工程").strong());
                    ui.horizontal(|ui| {
                        if ui.button("刷新").clicked() {
                            st.refresh_projects();
                        }
                        if ui.button("新建空白工程").clicked() {
                            st.new_blank_project();
                        }
                    });
                    let projects: Vec<ProjectSummary> = st.projects.clone();
                    let mut open: Option<String> = None;
                    egui::ScrollArea::vertical().id_source("egui_projects").max_height(170.0).auto_shrink([false, false]).show(ui, |ui| {
                        for p in &projects {
                            let selected = st.project_name.as_deref() == Some(p.name.as_str());
                            let label = format!("{}  [{}]", p.name, p.format);
                            if ui.selectable_label(selected, label).clicked() {
                                open = Some(p.name.clone());
                            }
                        }
                    });
                    if let Some(name) = open {
                        st.open_project(&name);
                    }
                    ui.add_space(6.0);
                    ui.separator();

                    // 主题设置（皮肤 / 亮暗 / 界面方案）
                    ui.label(RichText::new("主题设置").strong());
                    ui.horizontal(|ui| {
                        ui.label("皮肤");
                        egui::ComboBox::from_id_source("egui_skin_combo")
                            .selected_text(st.prefs.skin.label())
                            .show_ui(ui, |ui| {
                                for skin in Skin::ALL {
                                    if ui.selectable_label(st.prefs.skin == skin, skin.label()).clicked() && st.prefs.skin != skin {
                                        st.prefs.skin = skin;
                                        st.outbox.push(AppCommand::SaveConfig);
                                        st.toast(ToastLevel::Info, &format!("已切换皮肤：{}", skin.label()));
                                    }
                                }
                            });
                    });
                    ui.horizontal(|ui| {
                        for pref in [SchemePref::Light, SchemePref::Dark, SchemePref::Auto] {
                            let selected = st.prefs.scheme == pref;
                            if ui.selectable_label(selected, pref.label()).clicked() && !selected {
                                st.prefs.scheme = pref;
                                st.outbox.push(AppCommand::SaveConfig);
                                st.toast(ToastLevel::Info, &format!("亮暗模式：{}", pref.label()));
                            }
                        }
                    });
                    if let Some(note) = &theme.degrade_note {
                        ui.label(RichText::new(note).size(t.f(1)).color(t.warn_ink));
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new("界面方案").strong());
                    ui.horizontal(|ui| {
                        if ui.selectable_label(st.prefs.frontend_choice == FrontendId::Echo, "echo 原生界面（默认）").clicked() && st.prefs.frontend_choice != FrontendId::Echo {
                            st.prefs.frontend_choice = FrontendId::Echo;
                            st.outbox.push(AppCommand::SwitchFrontend(FrontendId::Echo));
                            st.outbox.push(AppCommand::SaveConfig);
                        }
                        if ui.selectable_label(st.prefs.frontend_choice == FrontendId::Egui, "egui 保底").clicked() && st.prefs.frontend_choice != FrontendId::Egui {
                            st.prefs.frontend_choice = FrontendId::Egui;
                            st.outbox.push(AppCommand::SwitchFrontend(FrontendId::Egui));
                            st.outbox.push(AppCommand::SaveConfig);
                        }
                    });
                    if st.auto_degraded {
                        ui.label(RichText::new(format!("自动降级 {} 次 · 冷却 {:.0}s", st.degrade_count, st.degrade_cooldown.max(0.0))).size(t.f(1)).color(t.warn_ink));
                    } else {
                        ui.label(RichText::new(format!("运行正常 · 累计自动降级 {} 次", st.degrade_count)).size(t.f(1)).color(t.fg3));
                    }
                    ui.add_space(6.0);
                    ui.separator();
                    ui.label(RichText::new("egui 保底说明").strong());
                    ui.label(RichText::new("安全模式只保留最小可用闭环：打开/新建、脚本编辑、编译诊断、保存、导出、撤销重做。五模式页面、舞台、时间轴、演出台与引导请使用 echo 原生界面（或完整版）。").size(t.f(1)).color(t.fg3));
                });
            });

        // ---------- 中央：脚本编辑 + 编译 + 导出 ----------
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(t.bg_app).inner_margin(egui::Margin::symmetric(12.0, 8.0)))
            .show(&ctx, |ui| {
                if !st.has_project() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(60.0);
                        ui.label(RichText::new("egui 保底界面").size(t.f(5)).strong());
                        ui.add_space(6.0);
                        ui.label(RichText::new("请从左侧选择工程并打开，或点击「新建空白工程」。").color(t.fg2));
                        ui.add_space(6.0);
                        ui.label(RichText::new("若刚从 echo 自动降级，可点顶部「立即重试 echo」恢复完整原生界面。").size(t.f(2)).color(t.fg3));
                    });
                    return;
                }
                // 工具栏
                ui.horizontal(|ui| {
                    if ui.button("编译").clicked() {
                        st.compile_now();
                    }
                    if ui.button("保存").clicked() {
                        st.save_project();
                    }
                    if ui.add_enabled(st.history.can_undo(), egui::Button::new("撤销")).clicked() {
                        st.undo();
                    }
                    if ui.add_enabled(st.history.can_redo(), egui::Button::new("重做")).clicked() {
                        st.redo();
                    }
                    ui.separator();
                    egui::ComboBox::from_id_source("egui_export_fmt")
                        .selected_text(self.export_fmt.title())
                        .show_ui(ui, |ui| {
                            for f in ExportFormat::ALL {
                                ui.selectable_value(&mut self.export_fmt, f, f.title());
                            }
                        });
                    if ui.button("导出").clicked() {
                        st.export_selected(self.export_fmt);
                    }
                    ui.separator();
                    let dirty = if st.dirty { "● 有未保存修改" } else { "已保存" };
                    ui.label(RichText::new(format!("{} · {} · {}", dirty, st.compile_state.label(), if st.last_compile_ms > 0.0 { format!("{:.0}ms", st.last_compile_ms) } else { "-".into() })).size(t.f(1)).color(if st.dirty { t.warn_ink } else { t.fg2 }));
                });
                ui.separator();
                ui.horizontal(|ui| {
                    use mw_ui_core::state::Mode;
                    ui.label(RichText::new("模式：").size(t.f(2)).color(t.fg2));
                    for m in [Mode::Normal, Mode::Pro, Mode::Avg, Mode::Composer, Mode::Battle] {
                        if ui.selectable_label(st.mode == m, m.label()).clicked() {
                            st.switch_mode(m);
                        }
                    }
                    ui.separator();
                    if ui.button(if st.playing { "暂停" } else { "播放" }).clicked() {
                        st.playing = !st.playing;
                    }
                    if ui.button("上一句").clicked() && st.selection_line > 0 {
                        st.select_line(st.selection_line - 1);
                    }
                    if ui.button("下一句").clicked() {
                        st.select_line(st.selection_line + 1);
                    }
                    let fps = st.fps();
                    ui.label(RichText::new(format!("帧 {} / {}（{:.2}s）", st.playhead_frame, st.duration_frames(), st.playhead_frame as f64 / fps.max(1.0))).size(t.f(1)).color(t.fg2));
                    if st.seg_at(st.playhead_frame).is_some() {
                        if let Some(seg) = st.seg_at(st.playhead_frame) {
                            ui.label(RichText::new(format!("当前画面段：第 {} 行 {}", seg.line, seg.label)).size(t.f(1)).color(t.accent_ink));
                        }
                    }
                });
                ui.separator();

                // 编辑区与右侧编译结果
                let avail = ui.available_size();
                let editor_w = (avail.x * 0.56).max(240.0);
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(egui::vec2(editor_w, avail.y), Layout::top_down(Align::Min), |ui| {
                        ui.label(RichText::new("剧本原文（rgl）· 直接编辑后 0.35s 自动编译 / 1.6s 自动保存").size(t.f(1)).color(t.fg3));
                        let resp = ui.add(
                            egui::TextEdit::multiline(&mut self.buf)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY)
                                .desired_rows(24)
                                .code_editor(),
                        );
                        if resp.changed() {
                            let rec = !self.first_edit;
                            self.first_edit = true;
                            st.set_script(self.buf.clone(), "编辑剧本", rec);
                        }
                        if resp.lost_focus() {
                            self.first_edit = false;
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.label(RichText::new(format!("编译结果 · {} 句 · 诊断 {} 条", st.segments.len(), st.diagnostics.len())).strong());
                        if !st.diagnostics.is_empty() {
                            ui.label(RichText::new("诊断").size(t.f(2)).color(t.danger_ink));
                            egui::ScrollArea::vertical().id_source("egui_diags").max_height(110.0).auto_shrink([false, false]).show(ui, |ui| {
                                for d in &st.diagnostics {
                                    let color = if d.severity == "error" { t.danger_ink } else { t.warn_ink };
                                    ui.label(RichText::new(format!("第{}行 [{}] {}", d.line, d.severity, d.message)).size(t.f(1)).color(color));
                                }
                            });
                        }
                        ui.separator();
                        ui.label(RichText::new("时间轴片段（只读）").strong());
                        egui::ScrollArea::vertical().id_source("egui_segs").auto_shrink([false, false]).show(ui, |ui| {
                            egui::Grid::new("egui_segs_grid").striped(true).num_columns(4).show(ui, |ui| {
                                ui.label(RichText::new("句").strong());
                                ui.label(RichText::new("类型").strong());
                                ui.label(RichText::new("标签").strong());
                                ui.label(RichText::new("起止/帧").strong());
                                ui.end_row();
                                let segs: Vec<(usize, String, String, u32, u32)> = st.segments.iter().take(400)
                                    .map(|s| (s.line, s.kind.clone(), s.label.clone(), s.start_frame, s.frames)).collect();
                                for (line, kind, label, start_f, frames) in segs {
                                    let sel = st.selection_line + 1 == line;
                                    if ui.selectable_label(sel, format!("{}", line)).clicked() {
                                        st.select_line(line - 1);
                                    }
                                    ui.label(if kind.is_empty() { "-" } else { &kind });
                                    let label_short: String = if label.is_empty() { "-".into() } else { label.chars().take(28).collect() };
                                    ui.label(label_short);
                                    ui.label(format!("{} · {:.1}s", line, frames as f64 / st.fps().max(1.0)));
                                    let _ = start_f;
                                    ui.end_row();
                                }
                            });
                        });
                    });
                });
            });

        // ---------- 保底命令面板（Ctrl+Shift+P）与快捷键说明（F1/?） ----------
        if self.palette_open {
            let mut open = self.palette_open;
            egui::Window::new("命令面板（保底）")
                .open(&mut open)
                .resizable(false)
                .collapsible(false)
                .show(&ctx, |ui| {
                    let mut action: Option<&str> = None;
                    ui.label("选择要执行的命令（Esc 关闭）：");
                    if ui.button("打开/切换到普通模式").clicked() { action = Some("mode1"); }
                    if ui.button("切换到专业模式").clicked() { action = Some("mode2"); }
                    if ui.button("切换到 AVG 模式").clicked() { action = Some("mode3"); }
                    if ui.button("切换到演出台").clicked() { action = Some("mode4"); }
                    if ui.button("切换到战斗剧本").clicked() { action = Some("mode5"); }
                    ui.separator();
                    if ui.button("保存工程 (Ctrl+S)").clicked() { action = Some("save"); }
                    if ui.button("立即编译").clicked() { action = Some("compile"); }
                    if ui.button("撤销 / 重做").clicked() { action = Some("undo"); }
                    if ui.button("返回 echo 原生界面").clicked() { action = Some("echo"); }
                    if ui.button("手动保持 egui 保底界面").clicked() { action = Some("keep-egui"); }
                    match action {
                        Some("mode1") => { st.switch_mode(mw_ui_core::state::Mode::Normal); self.palette_open = false; }
                        Some("mode2") => { st.switch_mode(mw_ui_core::state::Mode::Pro); self.palette_open = false; }
                        Some("mode3") => { st.switch_mode(mw_ui_core::state::Mode::Avg); self.palette_open = false; }
                        Some("mode4") => { st.switch_mode(mw_ui_core::state::Mode::Composer); self.palette_open = false; }
                        Some("mode5") => { st.switch_mode(mw_ui_core::state::Mode::Battle); self.palette_open = false; }
                        Some("save") => { st.save_project(); self.palette_open = false; }
                        Some("compile") => { st.compile_now(); self.palette_open = false; }
                        Some("undo") => { st.undo(); self.palette_open = false; }
                        Some("echo") => { st.outbox.push(AppCommand::SwitchFrontend(FrontendId::Echo)); self.palette_open = false; }
                        Some("keep-egui") => { st.outbox.push(AppCommand::SwitchFrontend(FrontendId::Egui)); self.palette_open = false; }
                        _ => {}
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        self.palette_open = false;
                    }
                });
            self.palette_open = self.palette_open && open;
        }
        if self.help_open {
            let mut open = self.help_open;
            egui::Window::new("快捷键速查（保底）").open(&mut open).resizable(false).show(&ctx, |ui| {
                ui.label("Ctrl+S 保存 · Ctrl+E 导出");
                ui.label("Ctrl+Shift+P 命令面板");
                ui.label("1..5 切换五种编辑模式");
                ui.label("Space 播放/暂停 · ←/→ 单帧步进 · Esc 停止播放");
                ui.label("顶部「切回 echo 原生界面」可恢复完整界面");
            });
            self.help_open = open;
        }

        // ---------- Toast（简化为底部文字提示） ----------
        let toasts: Vec<String> = st.toasts.items().iter().rev().take(3).map(|tst| format!("[{}] {}", tst.level.label(), tst.text)).collect();
        if !toasts.is_empty() {
            egui::TopBottomPanel::bottom("egui_toasts")
                .frame(egui::Frame::none().fill(t.tip_bg).inner_margin(egui::Margin::symmetric(10.0, 4.0)))
                .show(&ctx, |ui| {
                    for line in toasts {
                        ui.label(RichText::new(line).size(t.f(2)).color(Color32::from_rgb(0xf0, 0xf0, 0xf0)));
                    }
                });
        }
        let _ = ToastLevel::Info;
        Ok(())
    }
}
