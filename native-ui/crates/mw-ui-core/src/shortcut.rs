//! 权威快捷键表（《02-设计系统与窗口布局基线》§8 / SPEC-911 / R2-01）。
//! 仅作为帮助弹窗展示与回归校验的唯一事实来源；实际派发在各前端里按同一份表实现。

#[derive(Clone, Copy, Debug)]
pub struct ShortcutSpec {
    pub id: &'static str,
    pub keys: &'static str,
    pub label: &'static str,
    /// global / editor / pro / composer / avg / battle / guide
    pub scope: &'static str,
    /// 焦点在输入框（或 IME 组词）时是否也生效
    pub in_input: bool,
}

pub const SHORTCUTS: &[ShortcutSpec] = &[
    ShortcutSpec { id: "command_palette", keys: "Ctrl+Shift+P", label: "全局搜索 / 命令面板", scope: "global", in_input: false },
    ShortcutSpec { id: "help", keys: "? / F1", label: "快捷键总表（按一次打开）", scope: "global", in_input: false },
    ShortcutSpec { id: "save", keys: "Ctrl+S", label: "保存工程", scope: "global", in_input: true },
    ShortcutSpec { id: "export", keys: "Ctrl+E", label: "导出", scope: "global", in_input: false },
    ShortcutSpec { id: "undo", keys: "Ctrl+Z", label: "撤销", scope: "global", in_input: false },
    ShortcutSpec { id: "redo", keys: "Ctrl+Shift+Z", label: "重做", scope: "global", in_input: false },
    ShortcutSpec { id: "mode_normal", keys: "1", label: "普通模式", scope: "global", in_input: false },
    ShortcutSpec { id: "mode_pro", keys: "2", label: "专业模式", scope: "global", in_input: false },
    ShortcutSpec { id: "mode_avg", keys: "3", label: "AVG 模式", scope: "global", in_input: false },
    ShortcutSpec { id: "mode_composer", keys: "4", label: "演出台", scope: "global", in_input: false },
    ShortcutSpec { id: "mode_battle", keys: "5", label: "战斗剧本", scope: "global", in_input: false },
    ShortcutSpec { id: "play", keys: "Space", label: "播放 / 暂停", scope: "workspace", in_input: false },
    ShortcutSpec { id: "frame_prev", keys: "←", label: "上一帧", scope: "workspace", in_input: false },
    ShortcutSpec { id: "frame_next", keys: "→", label: "下一帧", scope: "workspace", in_input: false },
    ShortcutSpec { id: "frame_back_5", keys: "Shift+←", label: "退 5 帧", scope: "workspace", in_input: false },
    ShortcutSpec { id: "frame_fwd_5", keys: "Shift+→", label: "进 5 帧", scope: "workspace", in_input: false },
    ShortcutSpec { id: "seek_back_5s", keys: "Alt+← / Alt+→", label: "前后 5 秒", scope: "workspace", in_input: false },
    ShortcutSpec { id: "find", keys: "Ctrl+F", label: "剧本编辑器查找（其余上下文才是全局搜索）", scope: "editor", in_input: true },
    ShortcutSpec { id: "reload_from_project", keys: "Ctrl+R", label: "从工程重新载入（仅剧本编辑器内）", scope: "editor", in_input: true },
    ShortcutSpec { id: "pin_preview", keys: "Ctrl+Alt+E", label: "固定预览", scope: "global", in_input: false },
    ShortcutSpec { id: "unpin_preview", keys: "Ctrl+Alt+Q", label: "取消固定预览", scope: "global", in_input: false },
    ShortcutSpec { id: "pro_split", keys: "Ctrl+K", label: "切开片段（仅专业时间轴）", scope: "pro", in_input: false },
    ShortcutSpec { id: "composer_settings", keys: "Ctrl+K", label: "合成设置（仅演出台）", scope: "composer", in_input: false },
    ShortcutSpec { id: "pro_focus_preview", keys: "F", label: "专注预览", scope: "pro", in_input: false },
    ShortcutSpec { id: "pro_grid", keys: "G", label: "网格", scope: "pro", in_input: false },
    ShortcutSpec { id: "tl_select", keys: "V", label: "选择工具", scope: "pro", in_input: false },
    ShortcutSpec { id: "tl_razor", keys: "C", label: "剃刀工具", scope: "pro", in_input: false },
    ShortcutSpec { id: "tl_snap", keys: "S", label: "吸附开关", scope: "pro", in_input: false },
    ShortcutSpec { id: "tl_fit", keys: "\\", label: "适应窗口", scope: "pro", in_input: false },
    ShortcutSpec { id: "tl_ripple_del", keys: "Shift+Delete", label: "波纹删除", scope: "pro", in_input: false },
    ShortcutSpec { id: "tl_force_split", keys: "Ctrl+Shift+K", label: "强切多轨", scope: "pro", in_input: false },
    ShortcutSpec { id: "tl_track", keys: "Alt+G", label: "轨道面板", scope: "pro", in_input: false },
    ShortcutSpec { id: "avg_loop_view", keys: "Alt+M", label: "AVG 循环视图", scope: "avg", in_input: false },
    ShortcutSpec { id: "avg_search", keys: "Ctrl+F", label: "AVG 搜索", scope: "avg", in_input: false },
    ShortcutSpec { id: "ctx_alt_drag", keys: "Alt+拖动", label: "复制并移动", scope: "workspace", in_input: false },
    ShortcutSpec { id: "drag_no_snap", keys: "Ctrl+拖动", label: "临时关闭吸附", scope: "workspace", in_input: false },
];

pub fn find(id: &str) -> Option<&'static ShortcutSpec> {
    SHORTCUTS.iter().find(|s| s.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmd_palette_is_unique_global_entry() {
        let hits: Vec<_> = SHORTCUTS.iter().filter(|s| s.keys.contains("Ctrl+Shift+P")).collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "command_palette");
        // Ctrl+K 不再作为全局搜索
        for s in SHORTCUTS.iter().filter(|s| s.keys == "Ctrl+K") {
            assert!(s.scope == "pro" || s.scope == "composer", "Ctrl+K 只能属于专业时间轴/演出台: {}", s.id);
        }
    }

    #[test]
    fn key_contracts_not_regressed() {
        assert_eq!(find("frame_back_5").unwrap().keys, "Shift+←");
        assert_eq!(find("drag_no_snap").unwrap().keys, "Ctrl+拖动");
        assert_eq!(find("pin_preview").unwrap().keys, "Ctrl+Alt+E");
        assert_eq!(find("avg_loop_view").unwrap().keys, "Alt+M");
        assert_eq!(find("help").unwrap().keys, "? / F1");
        // 五模式快捷键 1..5 齐全
        for k in ["mode_normal", "mode_pro", "mode_avg", "mode_composer", "mode_battle"] {
            assert!(find(k).is_some(), "缺少 {k}");
        }
    }
}
