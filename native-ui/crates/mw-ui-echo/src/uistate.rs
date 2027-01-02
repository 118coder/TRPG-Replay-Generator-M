//! echo 前端的瞬态界面状态（不落盘、不进工程文件）。

use crate::model::{CharGroup, MediaItem};
use mw_ui_core::state::View;

pub struct EchoUi {
    /// 普通模式剧本区：卡片模式 / 源码模式
    pub code_mode: bool,
    pub left_open: [bool; 3],
    pub scroll_to_line: Option<usize>,
    /// 源码编辑缓冲（与 AppState.rgl 同步；避免每帧覆盖光标）
    pub rgl_buf: String,
    pub rgl_buf_rev: u64,
    pub text_session: bool,
    /// 演出台当前页签：0 首页Hub / 1 编辑容器 / 2 模板总览 / 3 演出编辑
    pub composer_tab: usize,
    pub composer_right_open: bool,
    /// AVG 视图：0 卡片 / 1 分段 / 2 时间轴+调试
    pub avg_view: usize,
    /// 战斗页签：0 编辑器 / 1 模拟器 / 2 布阵
    pub battle_tab: usize,
    pub battle_selected: i32,
    /// 布阵演示：4 个示例单位的格子坐标 [col, row]（仅会话内）
    pub battle_units: [[i32; 2]; 4],
    pub battle_log: Vec<String>,
    /// 专业模式检查器展开
    pub inspector_open: bool,
    pub lib_tab: usize,
    /// 时间轴水平滚动（秒）
    pub tl_scroll_s: f32,
    /// 演出台工具条工具：V/H/Z/W/Y/G
    pub comp_tool: usize,
    /// Toast 悬停
    pub toast_hover: Option<u64>,
    /// 命令面板光标
    pub cmd_sel: usize,
    /// 打开工程弹窗输入
    pub open_path: String,
    /// 设置页服务地址草稿
    pub settings_url_buf: String,
    pub settings_url_rev: u64,
    /// 右键菜单打开时间（防同帧关闭）
    pub ctx_opened_at: f64,
    pub last_view: View,
    pub last_rev: u64,
    pub frames: u64,
    /// 连续“视口异常”帧数（自检用）
    pub bad_viewport_frames: u32,
    pub guide_vol: usize,
    /// 命令面板输入缓冲（与 st.cmd_query 同步）
    pub cmd_query_buf: String,
    pub last_modal: bool,
    /// 首页左侧更新记录面板展开
    pub home_rail_open: bool,
    /// 首页「清除历史」：仅隐藏最近项目显示（不删除工程）
    pub home_recent_cleared: bool,
    pub home_recent_scroll: f32,
    pub home_rail_scroll: f32,
    /// 正在阅读的更新记录条目 (版本下标, 条目下标)
    pub changelog_selected: Option<(usize, usize)>,
    pub changelog_scroll: f32,

    // ---------- 回声普通工作台（复刻 #echoNormal）----------
    /// 已解析的媒体 / 角色（按源文本缓存，文档变化才重解析）
    pub wb_media_src: String,
    pub wb_media: Vec<MediaItem>,
    pub wb_chars_src: String,
    pub wb_chars: Vec<CharGroup>,
    pub wb_colors_src: String,
    /// 角色代表色（来自编译摘要 summary.characters）
    pub wb_colors: std::collections::HashMap<String, u32>,
    /// 打开的页签（"media-Pos" / "media-Bubble" / "char-小白" / "script-当前剧本"）
    pub wb_tabs: Vec<String>,
    pub wb_active: String,
    /// 当前选中的媒体名（空 = 未选）
    pub wb_sel: String,
    /// 搜索框与筛选（类型值，空 = 全部）
    pub wb_q: String,
    pub wb_filter: String,
    pub wb_filter_open: bool,
    pub wb_color_open: bool,
    /// 左栏三段折叠状态 [媒体库, 角色配置, 剧本文件]
    pub wb_fold: [bool; 3],
    pub wb_left_scroll: f32,
    pub wb_grid_scroll: f32,
    pub wb_props_scroll: f32,
    /// 属性行内联编辑（媒体名）
    pub wb_renaming: bool,
    pub wb_rename_buf: String,
    /// 画布点选位置模式（「位置」行的「选择」）
    pub wb_pick_pos: bool,
    /// 上次打开页签时的项目名（切换工程要重置页签）
    pub wb_project: Option<String>,
    /// 素材目录是否已查找
    pub assets: crate::assets::Assets,

    // ---------- 战斗剧本 · 工程数据库（复刻 #btDatabase）----------
    /// 0 角色卡 / 1 技能卡
    pub bt_tab: usize,
    pub bt_find: String,
    /// 选中的卡片下标（抽屉打开时高亮）
    pub bt_sel: Option<usize>,
    pub bt_drawer: bool,
    pub bt_scroll: f32,

    // ---------- AVG 模式（复刻 #avgStudio）----------
    /// 0 卡片 / 1 源码
    pub avg_viewseg: usize,
    pub avg_search: String,
    pub avg_follow: bool,
    /// 选中的片段下标（fragments 数组）；None = 默认第一幕开场片段
    pub avg_fr: Option<usize>,
    pub avg_scroll: f32,
    pub avg_tree_scroll: f32,
    /// 打开的片段页签（片段下标列表，默认只有开场）
    pub avg_tabs: Vec<usize>,
    /// 选中的卡片（块）在片段内的下标
    pub avg_blk: Option<usize>,
    /// 检查器指令编辑缓冲
    pub avg_insp_buf: String,
    pub avg_insp_line: usize,
    pub avg_insp_rev: u64,
    /// 复制属性 / 粘贴属性 的会话内剪贴板
    pub avg_clip: String,

    // ---------- 演出台首页（复刻 #cmHead + .cm-hub）----------
    /// 当前标题输入缓冲
    pub stage_title_buf: String,
    pub stage_title_rev: u64,
    pub stage_duration_buf: String,
    pub stage_more_open: bool,
}

impl Default for EchoUi {
    fn default() -> Self {
        EchoUi {
            code_mode: false,
            left_open: [true, true, true],
            scroll_to_line: None,
            rgl_buf: String::new(),
            rgl_buf_rev: u64::MAX,
            text_session: false,
            composer_tab: 0,
            composer_right_open: true,
            avg_view: 0,
            battle_tab: 0,
            battle_selected: -1,
            battle_units: [[1, 4], [2, 5], [5, 1], [6, 2]],
            battle_log: Vec::new(),
            inspector_open: true,
            lib_tab: 0,
            tl_scroll_s: 0.0,
            comp_tool: 0,
            toast_hover: None,
            cmd_sel: 0,
            open_path: String::new(),
            settings_url_buf: String::new(),
            settings_url_rev: u64::MAX,
            ctx_opened_at: -10.0,
            last_view: View::Home,
            last_rev: u64::MAX,
            frames: 0,
            bad_viewport_frames: 0,
            guide_vol: 0,
            cmd_query_buf: String::new(),
            last_modal: false,
            home_rail_open: false,
            home_recent_cleared: false,
            home_recent_scroll: 0.0,
            home_rail_scroll: 0.0,
            changelog_selected: None,
            changelog_scroll: 0.0,
            wb_media_src: String::new(),
            wb_media: Vec::new(),
            wb_chars_src: String::new(),
            wb_chars: Vec::new(),
            wb_colors_src: String::new(),
            wb_colors: std::collections::HashMap::new(),
            wb_tabs: Vec::new(),
            wb_active: String::new(),
            wb_sel: String::new(),
            wb_q: String::new(),
            wb_filter: String::new(),
            wb_filter_open: false,
            wb_color_open: false,
            wb_fold: [false, false, false],
            wb_left_scroll: 0.0,
            wb_grid_scroll: 0.0,
            wb_props_scroll: 0.0,
            wb_renaming: false,
            wb_rename_buf: String::new(),
            wb_pick_pos: false,
            wb_project: None,
            assets: Default::default(),
            bt_tab: 0,
            bt_find: String::new(),
            bt_sel: None,
            bt_drawer: false,
            bt_scroll: 0.0,
            avg_viewseg: 0,
            avg_search: String::new(),
            avg_follow: true,
            avg_fr: None,
            avg_scroll: 0.0,
            avg_tree_scroll: 0.0,
            avg_tabs: Vec::new(),
            avg_blk: None,
            avg_insp_buf: String::new(),
            avg_insp_line: 0,
            avg_insp_rev: u64::MAX,
            avg_clip: String::new(),
            stage_title_buf: String::new(),
            stage_title_rev: u64::MAX,
            stage_duration_buf: String::new(),
            stage_more_open: false,
        }
    }
}

impl EchoUi {
    /// 与外部状态同步（文本缓冲、设置草稿、视图切换清理）。
    pub fn sync(&mut self, st: &mw_ui_core::state::AppState) {
        if self.last_view != st.view {
            self.last_view = st.view;
            self.scroll_to_line = None;
        }
        if self.rgl_buf_rev != st.text_revision {
            self.rgl_buf = st.rgl.clone();
            self.rgl_buf_rev = st.text_revision;
            self.text_session = false;
        }
        let modal_now = st.modal.is_some();
        if modal_now != self.last_modal {
            self.last_modal = modal_now;
            if modal_now {
                self.cmd_query_buf.clear();
                self.cmd_sel = 0;
            }
        }
    }
}
