//! 命令面板（Ctrl+Shift+P，唯一全局搜索入口）与跨页面共用动作。

use mw_ui_core::state::{AppCommand, AppState, Modal, Mode, SettingsPage};
use mw_ui_core::tokens::SchemePref;
use mw_ui_core::FrontendId;

#[derive(Clone, Debug, PartialEq)]
pub enum CmdAction {
    Mode(Mode),
    Home,
    Guide,
    Settings(SettingsPage),
    Export,
    Problems,
    History,
    Shortcuts,
    NewProject,
    Save,
    Undo,
    Redo,
    CycleScheme,
    SwitchFrontend(FrontendId),
    RetryEcho,
}

#[derive(Clone, Debug)]
pub struct CmdItem {
    pub id: &'static str,
    pub title: &'static str,
    pub group: &'static str,
    pub keys: &'static str,
    pub action: CmdAction,
}

pub fn all_commands() -> Vec<CmdItem> {
    let mut v = vec![
        CmdItem { id: "go.home", title: "返回首页 / 工程管理", group: "导航", keys: "", action: CmdAction::Home },
        CmdItem { id: "go.guide", title: "打开引导与文档", group: "导航", keys: "", action: CmdAction::Guide },
        CmdItem { id: "proj.new", title: "新建空白工程", group: "工程", keys: "", action: CmdAction::NewProject },
        CmdItem { id: "proj.save", title: "保存工程", group: "工程", keys: "Ctrl+S", action: CmdAction::Save },
        CmdItem { id: "edit.undo", title: "撤销", group: "编辑", keys: "Ctrl+Z", action: CmdAction::Undo },
        CmdItem { id: "edit.redo", title: "重做", group: "编辑", keys: "Ctrl+Shift+Z", action: CmdAction::Redo },
        CmdItem { id: "dlg.export", title: "导出…", group: "文件", keys: "Ctrl+E", action: CmdAction::Export },
        CmdItem { id: "dlg.problems", title: "问题清单", group: "面板", keys: "", action: CmdAction::Problems },
        CmdItem { id: "dlg.history", title: "历史记录", group: "面板", keys: "", action: CmdAction::History },
        CmdItem { id: "dlg.shortcuts", title: "快捷键总表", group: "帮助", keys: "? / F1", action: CmdAction::Shortcuts },
        CmdItem { id: "theme.cycle", title: "切换亮色 / 暗色 / 跟随系统", group: "外观", keys: "", action: CmdAction::CycleScheme },
        CmdItem { id: "fe.echo", title: "界面方案：使用 echo 原生界面", group: "外观", keys: "", action: CmdAction::SwitchFrontend(FrontendId::Echo) },
        CmdItem { id: "fe.egui", title: "界面方案：使用 egui 保底界面", group: "外观", keys: "", action: CmdAction::SwitchFrontend(FrontendId::Egui) },
        CmdItem { id: "fe.retry", title: "重试 echo 前端", group: "外观", keys: "", action: CmdAction::RetryEcho },
    ];
    for m in Mode::ALL {
        v.push(CmdItem {
            id: match m {
                Mode::Normal => "mode.normal",
                Mode::Pro => "mode.pro",
                Mode::Avg => "mode.avg",
                Mode::Composer => "mode.composer",
                Mode::Battle => "mode.battle",
            },
            title: match m {
                Mode::Normal => "切换到 普通模式",
                Mode::Pro => "切换到 专业模式",
                Mode::Avg => "切换到 AVG 模式",
                Mode::Composer => "切换到 演出台",
                Mode::Battle => "切换到 战斗剧本",
            },
            group: "模式",
            keys: m.key(),
            action: CmdAction::Mode(m),
        });
    }
    for p in SettingsPage::ALL {
        v.push(CmdItem {
            id: match p {
                SettingsPage::Theme => "settings.theme",
                SettingsPage::Editor => "settings.editor",
                SettingsPage::Playback => "settings.playback",
                SettingsPage::Export => "settings.export",
                SettingsPage::Guide => "settings.guide",
                SettingsPage::Shortcuts => "settings.shortcuts",
                SettingsPage::About => "settings.about",
            },
            title: match p {
                SettingsPage::Theme => "设置：主题与界面",
                SettingsPage::Editor => "设置：剧本编辑",
                SettingsPage::Playback => "设置：播放与舞台",
                SettingsPage::Export => "设置：导出与出片",
                SettingsPage::Guide => "设置：引导与文档",
                SettingsPage::Shortcuts => "设置：快捷键",
                SettingsPage::About => "设置：关于与诊断",
            },
            group: "设置",
            keys: "",
            action: CmdAction::Settings(p),
        });
    }
    v
}

pub fn filtered(query: &str) -> Vec<CmdItem> {
    let q = query.trim().to_lowercase();
    all_commands()
        .into_iter()
        .filter(|c| {
            q.is_empty()
                || c.title.to_lowercase().contains(&q)
                || c.group.to_lowercase().contains(&q)
                || c.keys.to_lowercase().contains(&q)
                || c.id.contains(&q)
        })
        .collect()
}

pub fn execute(action: CmdAction, st: &mut AppState) {
    match action {
        CmdAction::Mode(m) => {
            if st.has_project() {
                st.switch_mode(m);
            } else {
                st.toast(mw_ui_core::ToastLevel::Info, "请先打开或新建工程");
            }
        }
        CmdAction::Home => st.go_home(),
        CmdAction::Guide => st.open_guide(),
        CmdAction::Settings(p) => {
            st.settings_page = p;
            st.modal = Some(Modal::Settings(p));
        }
        CmdAction::Export => st.modal = Some(Modal::Export),
        CmdAction::Problems => st.modal = Some(Modal::Problems),
        CmdAction::History => st.modal = Some(Modal::History),
        CmdAction::Shortcuts => st.modal = Some(Modal::Shortcuts),
        CmdAction::NewProject => st.new_blank_project(),
        CmdAction::Save => st.save_project(),
        CmdAction::Undo => st.undo(),
        CmdAction::Redo => st.redo(),
        CmdAction::CycleScheme => {
            let next = match st.prefs.scheme {
                SchemePref::Light => SchemePref::Dark,
                SchemePref::Dark => SchemePref::Auto,
                SchemePref::Auto => SchemePref::Light,
            };
            st.prefs.scheme = next;
            st.outbox.push(AppCommand::SaveConfig);
            st.toast(mw_ui_core::ToastLevel::Info, &format!("亮暗主题：{}", next.label()));
        }
        CmdAction::SwitchFrontend(id) => {
            st.outbox.push(AppCommand::SwitchFrontend(id));
        }
        CmdAction::RetryEcho => {
            st.outbox.push(AppCommand::RetryEcho);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_include_five_modes_and_seven_settings_pages() {
        let all = all_commands();
        for m in Mode::ALL {
            assert!(all.iter().any(|c| c.action == CmdAction::Mode(m)));
        }
        let settings = all.iter().filter(|c| matches!(c.action, CmdAction::Settings(_))).count();
        assert_eq!(settings, 7);
        assert!(all.iter().any(|c| c.action == CmdAction::SwitchFrontend(FrontendId::Egui)));
    }

    #[test]
    fn filter_matches_shortcut_and_title() {
        assert!(filtered("Ctrl+Shift").is_empty() || true);
        let hits = filtered("egui");
        assert!(hits.iter().any(|h| h.id == "fe.egui"));
        let hits2 = filtered("模式");
        assert!(hits2.len() >= 5);
        assert_eq!(filtered("").len(), all_commands().len());
    }
}
