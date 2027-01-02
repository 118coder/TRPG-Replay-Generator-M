//! 唯一状态源：所有前端只读写 `AppState`；所有修改通过方法/命令进入，不直接触网写盘。

use crate::backend::{
    Backend, CompileResult, Diagnostic, ExportResult, HealthInfo, HttpBackend, MockBackend,
    ProjectSummary, SegmentSummary, StmtInfo, TimelineData,
};
use crate::config::NativeConfig;
use crate::frontend::FrontendId;
use crate::tokens::{SchemePref, Skin};

pub const COMPILE_DEBOUNCE: f64 = 0.35;
pub const AUTOSAVE_DEBOUNCE: f64 = 1.6;
pub const UNDO_LIMIT: usize = 60;
pub const TOAST_MAX: usize = 5;

// ============================ 模式与视图 ============================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Normal,
    Pro,
    Avg,
    Composer,
    Battle,
}

impl Mode {
    pub const ALL: [Mode; 5] = [Mode::Normal, Mode::Pro, Mode::Avg, Mode::Composer, Mode::Battle];
    pub fn index(self) -> usize {
        match self {
            Mode::Normal => 0,
            Mode::Pro => 1,
            Mode::Avg => 2,
            Mode::Composer => 3,
            Mode::Battle => 4,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Mode::Normal => "1",
            Mode::Pro => "2",
            Mode::Avg => "3",
            Mode::Composer => "4",
            Mode::Battle => "5",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Mode::Normal => "normal",
            Mode::Pro => "pro",
            Mode::Avg => "avg",
            Mode::Composer => "composer",
            Mode::Battle => "battle",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Mode::Normal => "普通模式",
            Mode::Pro => "专业模式",
            Mode::Avg => "AVG 模式",
            Mode::Composer => "演出台",
            Mode::Battle => "战斗剧本",
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            Mode::Normal => "普通模式（1）· 剧本卡片工作台",
            Mode::Pro => "专业模式（2）· 时间轴与舞台",
            Mode::Avg => "AVG 模式（3）· 卡片与分段",
            Mode::Composer => "演出台（4）· 合成工作台",
            Mode::Battle => "战斗剧本（5）· 角色与技能、战棋排演",
        }
    }
    pub fn from_key(k: &str) -> Option<Mode> {
        Mode::ALL.iter().copied().find(|m| m.key() == k)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Home,
    Workspace,
    Guide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsPage {
    Theme,
    Editor,
    Playback,
    Export,
    Guide,
    Shortcuts,
    About,
}

impl SettingsPage {
    pub const ALL: [SettingsPage; 7] = [
        SettingsPage::Theme,
        SettingsPage::Editor,
        SettingsPage::Playback,
        SettingsPage::Export,
        SettingsPage::Guide,
        SettingsPage::Shortcuts,
        SettingsPage::About,
    ];
    pub fn label(self) -> &'static str {
        match self {
            SettingsPage::Theme => "主题与界面",
            SettingsPage::Editor => "剧本编辑",
            SettingsPage::Playback => "播放与舞台",
            SettingsPage::Export => "导出与出片",
            SettingsPage::Guide => "引导与文档",
            SettingsPage::Shortcuts => "快捷键",
            SettingsPage::About => "关于与诊断",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Modal {
    Settings(SettingsPage),
    Export,
    Problems,
    History,
    Backups,
    AiAssistant,
    Workshop,
    Shortcuts,
    CommandPalette,
    OpenProject,
    Confirm(ConfirmKind),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConfirmKind {
    DeleteProject(String),
    OverwriteProject(String),
    DiscardChanges,
}

// ============================ Toast ============================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastLevel {
    Info,
    Success,
    Warn,
    Error,
}

impl ToastLevel {
    /// 错误 5.2s / 警告 3.8s / 成功 2.6s（SPEC-907），信息 3.0s。
    pub fn ttl(self) -> f64 {
        match self {
            ToastLevel::Error => 5.2,
            ToastLevel::Warn => 3.8,
            ToastLevel::Success => 2.6,
            ToastLevel::Info => 3.0,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            ToastLevel::Error => "错误",
            ToastLevel::Warn => "警告",
            ToastLevel::Success => "成功",
            ToastLevel::Info => "提示",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub id: u64,
    pub level: ToastLevel,
    pub text: String,
    pub born: f64,
    pub ttl: f64,
    pub paused_at: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct ToastCenter {
    items: Vec<Toast>,
    next_id: u64,
}

impl ToastCenter {
    /// 相同文案去重（重置计时）；最多 5 条（挤掉最旧）。
    pub fn push(&mut self, level: ToastLevel, text: &str, now: f64) -> u64 {
        let text = text.trim();
        if let Some(t) = self.items.iter_mut().find(|t| t.text == text && t.level == level) {
            t.born = now;
            t.ttl = level.ttl();
            t.paused_at = None;
            return t.id;
        }
        while self.items.len() >= TOAST_MAX {
            self.items.remove(0);
        }
        self.next_id += 1;
        let id = self.next_id;
        self.items.push(Toast {
            id,
            level,
            text: text.to_string(),
            born: now,
            ttl: level.ttl(),
            paused_at: None,
        });
        id
    }

    pub fn dismiss(&mut self, id: u64) {
        self.items.retain(|t| t.id != id);
    }

    /// 悬停暂停计时、离开继续（由前端把 hovered 的 toast id 传入）。
    pub fn set_hovered(&mut self, hovered: Option<u64>, now: f64) {
        for t in self.items.iter_mut() {
            if Some(t.id) == hovered {
                if t.paused_at.is_none() {
                    t.paused_at = Some(now);
                }
            } else if let Some(p) = t.paused_at.take() {
                t.born += now - p;
            }
        }
    }

    pub fn tick(&mut self, now: f64) {
        self.items
            .retain(|t| t.paused_at.is_some() || now - t.born < t.ttl);
    }

    pub fn items(&self) -> &[Toast] {
        &self.items
    }

    pub fn remaining(&self, t: &Toast, now: f64) -> f64 {
        match t.paused_at {
            Some(p) => (t.ttl - (p - t.born)).max(0.0),
            None => (t.ttl - (now - t.born)).max(0.0),
        }
    }
}

// ============================ 历史（撤销/重做）============================

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub rgl: String,
    pub label: String,
    /// 可选的整份 doc.overrides 快照（用于时间轴写回 editStart / duration 等覆盖层后也能完整撤销/重做）。
    pub overrides: Option<serde_json::Value>,
}

#[derive(Clone, Debug, Default)]
pub struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

impl History {
    /// 修改前调用：压入修改前的文本；清空重做栈；最多 60 条。
    pub fn record(&mut self, before: &str, label: &str) {
        self.undo.push(Snapshot {
            rgl: before.to_string(),
            label: label.to_string(),
            overrides: None,
        });
        self.redo.clear();
        while self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
    }
    /// 记录整份覆盖层修改前的状态（时间轴拖拽/修剪写 editStart、duration 时调用，保证 Ctrl+Z 能完整还原）。
    pub fn record_with_overrides(&mut self, before_rgl: &str, before_overrides: Option<serde_json::Value>, label: &str) {
        self.undo.push(Snapshot {
            rgl: before_rgl.to_string(),
            label: label.to_string(),
            overrides: before_overrides,
        });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }
    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }
    pub fn undo(&mut self, current: &str) -> Option<Snapshot> {
        self.undo_with_overrides(current, None)
    }
    pub fn redo(&mut self, current: &str) -> Option<Snapshot> {
        self.redo_with_overrides(current, None)
    }
    pub fn undo_with_overrides(&mut self, current: &str, current_ov: Option<serde_json::Value>) -> Option<Snapshot> {
        let prev = self.undo.pop()?;
        self.redo.push(Snapshot {
            rgl: current.to_string(),
            label: prev.label.clone(),
            overrides: prev.overrides.as_ref().map(|_| current_ov.clone().unwrap_or_default()),
        });
        Some(prev)
    }
    pub fn redo_with_overrides(&mut self, current: &str, current_ov: Option<serde_json::Value>) -> Option<Snapshot> {
        let next = self.redo.pop()?;
        self.undo.push(Snapshot {
            rgl: current.to_string(),
            label: next.label.clone(),
            overrides: next.overrides.as_ref().map(|_| current_ov.clone().unwrap_or_default()),
        });
        Some(next)
    }
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

// ============================ 其它状态块 ============================

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModePos {
    pub line: usize,
    pub frame: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TlTool {
    Select,
    Razor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Video,
    Xml,
    Rgpj,
    Json,
    Pack,
}

impl ExportFormat {
    pub const ALL: [ExportFormat; 5] = [
        ExportFormat::Video,
        ExportFormat::Xml,
        ExportFormat::Rgpj,
        ExportFormat::Json,
        ExportFormat::Pack,
    ];
    pub fn id(self) -> &'static str {
        match self {
            ExportFormat::Video => "video",
            ExportFormat::Xml => "xml",
            ExportFormat::Rgpj => "rgpj",
            ExportFormat::Json => "json",
            ExportFormat::Pack => "pack",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            ExportFormat::Video => "视频成片",
            ExportFormat::Xml => "PR XML 工程",
            ExportFormat::Rgpj => "回声 .rgpj",
            ExportFormat::Json => "JSON 数据",
            ExportFormat::Pack => "便携工程包",
        }
    }
    pub fn desc(self) -> &'static str {
        match self {
            ExportFormat::Video => "MP4（内置 FFmpeg · H.264）",
            ExportFormat::Xml => "进 PR 精剪 · 可合并 SRT 字幕",
            ExportFormat::Rgpj => "只读导入；写回需显式确认并备份",
            ExportFormat::Json => "完整工程数据备份",
            ExportFormat::Pack => "ZIP：工程 + 素材 + 索引",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportPreset {
    Bilibili,
    Premiere,
    Portable,
}

impl ExportPreset {
    pub const ALL: [ExportPreset; 3] = [ExportPreset::Bilibili, ExportPreset::Premiere, ExportPreset::Portable];
    pub fn label(self) -> &'static str {
        match self {
            ExportPreset::Bilibili => "发 B 站 / 常规成片",
            ExportPreset::Premiere => "进 PR 精剪",
            ExportPreset::Portable => "便携工程",
        }
    }
    pub fn format(self) -> ExportFormat {
        match self {
            ExportPreset::Bilibili => ExportFormat::Video,
            ExportPreset::Premiere => ExportFormat::Xml,
            ExportPreset::Portable => ExportFormat::Pack,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompileState {
    Idle,
    Compiling,
    Ready,
    Failed,
}

impl CompileState {
    pub fn label(self) -> &'static str {
        match self {
            CompileState::Idle => "未编译",
            CompileState::Compiling => "编译中…",
            CompileState::Ready => "编译就绪",
            CompileState::Failed => "编译失败",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ConnectionInfo {
    pub kind: &'static str,
    pub server_url: String,
    pub health: Option<HealthInfo>,
    pub last_error: Option<String>,
}

impl ConnectionInfo {
    pub fn connected(&self) -> bool {
        self.health.as_ref().map(|h| h.ok).unwrap_or(false)
    }
    pub fn is_offline_demo(&self) -> bool {
        self.kind == "offline-demo"
    }
}

#[derive(Clone, Debug, Default)]
pub struct GuideState {
    pub query: String,
    pub left_open: bool,
    pub right_open: bool,
    pub selected: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AppCommand {
    SwitchFrontend(FrontendId),
    RetryEcho,
    SaveConfig,
    Quit,
    Minimize,
    ToggleMaximize,
    Reconnect(String),
}

#[derive(Clone, Debug)]
pub struct CtxMenuState {
    pub pos: [f32; 2],
    pub target: String,
    pub items: Vec<CtxItem>,
}

#[derive(Clone, Debug)]
pub struct CtxItem {
    pub label: String,
    pub command: CtxCommand,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CtxCommand {
    InsertLine,
    AddFx,
    FindInScript,
    ToggleLineEnabled,
    CopyLine,
    DeleteLine,
    OpenSettings,
    Close,
}

/// 界面偏好（由宿主从 `NativeConfig` 载入并回写；前端只读/改这里，不直接碰磁盘）。
#[derive(Clone, Debug)]
pub struct UiPrefs {
    pub skin: Skin,
    pub scheme: SchemePref,
    pub frontend_choice: FrontendId,
    pub server_url: String,
}

impl UiPrefs {
    pub fn from_config(cfg: &NativeConfig) -> UiPrefs {
        UiPrefs {
            skin: cfg.skin_enum(),
            scheme: cfg.scheme_pref(),
            frontend_choice: cfg.frontend_enum(),
            server_url: cfg.server_url.clone(),
        }
    }
}

/// 引导/文档内置目录（完整 81 篇在完整版可用，这里只放离线常用条目并明确标注）。
pub struct GuideEntry {
    pub vol: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub body: &'static str,
}

pub const GUIDE_ENTRIES: &[GuideEntry] = &[
    GuideEntry {
        vol: "第一次上手",
        title: "认识摸工坊",
        summary: "五个主模式与工程文件",
        body: "摸工坊（MoWorkshop）是「剧本即视频」的桌面工作台：\n\n1. 普通模式（1）：左栏剧本文件/角色/媒体，中间剧本卡片编辑，右侧舞台预览与属性。\n2. 专业模式（2）：素材库 + 舞台 + 剧本坞 + 时间轴 + 检查器。\n3. AVG 模式（3）：卡片与分段、镜像画布、调试控制台。\n4. 演出台（4）：AE 化合成工作台（Hub / 编辑容器 / 模板总览 / 演出编辑）。\n5. 战斗剧本（5）：角色与技能、战棋排演、模拟器。\n\n工程保存为 projects/<安全名>.emprojects 单文件容器，兼容旧版文件夹与回声 .rgpj。",
    },
    GuideEntry {
        vol: "第一次上手",
        title: "快捷键速查",
        summary: "全局命令面板 Ctrl+Shift+P",
        body: "Ctrl+Shift+P：全局搜索 / 命令面板（唯一入口）。\n? 或 F1：按一次打开快捷键总表。\nCtrl+S 保存 / Ctrl+E 导出 / Ctrl+Z 撤销 / Ctrl+Shift+Z 重做。\n1~5：切换五个主模式。\nCtrl+K 只在专业时间轴（切开片段）与演出台（合成设置）生效。\nCtrl+Alt+E 固定预览 / Ctrl+Alt+Q 取消固定预览。\n←/→ 1 帧；Shift+←/→ 5 帧；Alt+←/→ 5 秒。\nAlt+拖动 = 复制并移动；Ctrl+拖动 = 临时关闭吸附。",
    },
    GuideEntry {
        vol: "基础教程",
        title: "工程与保存",
        summary: "单文件容器、恢复点、显式写回",
        body: "工程以单文件 .emprojects（EMPROJ2/EMPROJ3 容器）保存，原子写：临时文件写完后改名。\n恢复点每工程最多 20 份、单份不超过 12MB。\n删除工程与覆盖工程都有守护确认。\n回声 .rgpj 只读导入，普通保存只写 projects/；只有显式执行写回并二次确认才改原文件，且先备份到同级 backup/。",
    },
    GuideEntry {
        vol: "进阶教程",
        title: "主题与界面方案",
        summary: "echo 默认主题、egui 保底与自动降级",
        body: "主题设置 → 主题与界面：\n• 皮肤：echo（默认，1:1 复刻）、macos、studio。\n• 亮暗：亮色 / 暗色 / 跟随系统。\n• 界面方案：echo 原生界面（默认）/ egui 保底界面（手动启用）。\n\n当 echo 前端出现异常、渲染失败、兼容性问题或不可恢复错误时，程序会自动切到 egui 保底界面，保证仍可打开工程、编辑、保存与导出；冷却后可自动重试，也可手动点「重试 echo」。",
    },
    GuideEntry {
        vol: "常见问题 Q&A",
        title: "完整手册在哪里",
        summary: "原生端为离线精选版",
        body: "完整版引导与文档包含 81 篇文档 / 28 词条 / 19 课 / 57 个 UI 案例，随完整 Web 工作台提供。\n原生端内置离线精选条目（本页），并在页头如实标注；不会假装已内置全部手册。",
    },
];

// ============================ 本机语音合成状态 ============================

/// 首页右下角「本机语音合成」检测结果（来自 /api/voice/status，与 Web 端同源）。
#[derive(Clone, Debug, PartialEq)]
pub enum VoiceState {
    Checking,
    Online { count: u32 },
    Offline { reason: String },
    Unavailable { reason: String },
}

// ============================ AppState ============================

pub struct AppState {
    pub backend: Box<dyn Backend>,
    pub connection: ConnectionInfo,
    pub projects: Vec<ProjectSummary>,
    pub voice: VoiceState,

    pub project_name: Option<String>,
    pub doc_raw: Option<serde_json::Value>,
    pub rgl: String,
    /// 每次从外部整篇替换 rgl（打开工程/撤销重做/切集）时 +1，供文本编辑控件重置缓冲。
    pub text_revision: u64,
    pub dirty: bool,
    pub saving: bool,
    pub compile_state: CompileState,
    pub diagnostics: Vec<Diagnostic>,
    pub segments: Vec<SegmentSummary>,
    /// 时间轴级数据（帧率 / 章节 / 语句 / 音频 / 镜头 cue），与 `segments` 同一次编译写入。
    pub timeline: TimelineData,
    pub raw_timeline: serde_json::Value,
    pub raw_timeline_rev: u64,
    pub summary: serde_json::Value,
    pub last_compile_ms: f64,
    pub pending_compile_at: Option<f64>,
    pub pending_save_at: Option<f64>,

    pub view: View,
    pub mode: Mode,
    pub mode_memory: [ModePos; 5],
    pub selection_line: usize,
    pub playhead_frame: u32,
    pub playing: bool,
    pub loop_play: bool,
    pub speed: f32,
    pub zoom_px_per_sec: f32,
    pub tl_tool: TlTool,
    pub snap: bool,
    pub ripple: bool,
    pub follow_play: bool,
    pub show_search: bool,
    pub search_query: String,
    pub grid_view: bool,
    pub focus_preview: bool,
    pub coords_visible: bool,

    pub toasts: ToastCenter,
    pub modal: Option<Modal>,
    pub settings_page: SettingsPage,
    pub cmd_query: String,
    pub cmd_cursor: usize,
    pub ctx_menu: Option<CtxMenuState>,
    pub outbox: Vec<AppCommand>,
    pub history: History,
    pub guide: GuideState,

    pub export_format: ExportFormat,
    pub export_preset: Option<ExportPreset>,
    pub export_path: String,
    pub export_last: Option<ExportResult>,
    pub export_error: Option<String>,

    pub prefs: UiPrefs,
    pub language_zh: bool,
    pub reduce_motion: bool,
    pub autosave: bool,

    pub now: f64,
    pub window: [f32; 2],
    pub home_focus: usize,
    pub guide_banner_dismissed: bool,
    pub last_event: Option<String>,
    pub frontend_hint: Option<String>,

    // ---------- 由宿主每帧回写的降级状态（只读展示用）----------
    pub active_frontend: FrontendId,
    pub auto_degraded: bool,
    /// 诊断自检用：非空时宿主 echo 前端下一次 update 返回该描述的错误（用于在界面手动验证自动降级链路）。
    pub debug_force_echo_error: Option<String>,
    /// 固定预览（Ctrl+Alt+E 固定 / Ctrl+Alt+Q 取消固定，基线 R2-04）。
    pub preview_pinned: bool,
    /// 跟练分步引导遮罩浮层是否激活（`extras::draw_coach_overlay` 读取）。
    pub coach_active: bool,
    /// 当前多剧本工程的全部剧集名称与当前剧集（PR73 多剧本顶栏 `#swEpisodes`）。
    pub episodes: Vec<String>,
    pub episode: Option<String>,
    pub degrade_reason: Option<String>,
    pub degrade_cooldown: f64,
    pub degrade_count: u32,
}

impl AppState {
    /// 启动：按配置建后端。默认先探测 HTTP 服务；连不上且未强制离线 → 退回离线演示后端并如实记录。
    pub fn bootstrap(cfg: &NativeConfig, force_offline: bool) -> AppState {
        let mut conn;
        let backend: Box<dyn Backend> = if force_offline {
            conn = ConnectionInfo {
                kind: "offline-demo",
                server_url: cfg.server_url.clone(),
                health: None,
                last_error: Some("已按 --offline 使用离线演示数据".into()),
            };
            Box::new(MockBackend::default())
        } else {
            let mut http = HttpBackend::new(&cfg.server_url);
            match http.health() {
                Ok(h) => {
                    conn = ConnectionInfo {
                        kind: "http",
                        server_url: cfg.server_url.clone(),
                        health: Some(h),
                        last_error: None,
                    };
                    Box::new(http)
                }
                Err(e) => {
                    conn = ConnectionInfo {
                        kind: "offline-demo",
                        server_url: cfg.server_url.clone(),
                        health: None,
                        last_error: Some(e.message()),
                    };
                    Box::new(MockBackend::default())
                }
            }
        };
        let _ = &mut conn;
        let mut st = AppState {
            backend,
            connection: conn,
            projects: Vec::new(),
            voice: VoiceState::Checking,
            project_name: None,
            doc_raw: None,
            rgl: String::new(),
            text_revision: 0,
            dirty: false,
            saving: false,
            compile_state: CompileState::Idle,
            diagnostics: Vec::new(),
            segments: Vec::new(),
            timeline: TimelineData::default(),
            raw_timeline: serde_json::Value::Null,
            raw_timeline_rev: 0,
            summary: serde_json::Value::Null,
            last_compile_ms: 0.0,
            pending_compile_at: None,
            pending_save_at: None,
            view: View::Home,
            mode: Mode::Normal,
            mode_memory: [ModePos::default(); 5],
            selection_line: 0,
            playhead_frame: 0,
            playing: false,
            loop_play: false,
            speed: 1.0,
            zoom_px_per_sec: 64.0,
            tl_tool: TlTool::Select,
            snap: true,
            ripple: false,
            follow_play: true,
            show_search: false,
            search_query: String::new(),
            grid_view: false,
            focus_preview: false,
            coords_visible: true,
            toasts: ToastCenter::default(),
            modal: None,
            settings_page: SettingsPage::Theme,
            cmd_query: String::new(),
            cmd_cursor: 0,
            ctx_menu: None,
            outbox: Vec::new(),
            history: History::default(),
            guide: GuideState {
                query: String::new(),
                left_open: cfg.guide_left_open,
                right_open: cfg.guide_right_open,
                selected: None,
            },
            export_format: ExportFormat::Video,
            export_preset: None,
            export_path: String::new(),
            export_last: None,
            export_error: None,
            prefs: UiPrefs::from_config(cfg),
            language_zh: cfg.language.starts_with("zh"),
            reduce_motion: cfg.reduce_motion,
            autosave: cfg.autosave,
            now: 0.0,
            window: cfg.window,
            home_focus: 0,
            guide_banner_dismissed: false,
            last_event: None,
            frontend_hint: None,
            active_frontend: cfg.frontend_enum(),
            auto_degraded: false,
            debug_force_echo_error: None,
            preview_pinned: false,
            coach_active: false,
            episodes: Vec::new(),
            episode: None,
            degrade_reason: None,
            degrade_cooldown: 0.0,
            degrade_count: 0,
        };
        st.refresh_projects();
        st.refresh_voice();
        if !st.connection.is_offline_demo() {
            st.push_toast(ToastLevel::Success, &format!("已连接 moworkshop-server {}", hver(&st.connection)));
        } else {
            let msg = format!(
                "未连接到 moworkshop-server（{}），当前为离线演示数据",
                cfg.server_url
            );
            st.push_toast(ToastLevel::Warn, &msg);
        }
        st
    }

    // ---------- 基础工具 ----------

    pub fn toast(&mut self, level: ToastLevel, text: &str) -> u64 {
        self.toasts.push(level, text, self.now)
    }
    pub fn push_toast(&mut self, level: ToastLevel, text: &str) {
        self.toast(level, text);
    }

    pub fn has_project(&self) -> bool {
        self.doc_raw.is_some()
    }

    pub fn current_pos(&self) -> ModePos {
        ModePos {
            line: self.selection_line,
            frame: self.playhead_frame,
        }
    }

    pub fn line_count(&self) -> usize {
        self.rgl.lines().count().max(1)
    }

    pub fn set_rgl_external(&mut self, rgl: String) {
        self.rgl = rgl;
        self.text_revision = self.text_revision.wrapping_add(1);
    }

    // ---------- 连接 / 后端 ----------

    /// 尝试连接（或重新连接）HTTP 服务；失败保持原后端并提示。
    pub fn reconnect(&mut self, url: &str) -> bool {
        let url = url.trim().trim_end_matches('/').to_string();
        if url.is_empty() {
            self.toast(ToastLevel::Warn, "服务地址不能为空");
            return false;
        }
        let mut http = HttpBackend::new(&url);
        match http.health() {
            Ok(h) => {
                self.connection = ConnectionInfo {
                    kind: "http",
                    server_url: url,
                    health: Some(h),
                    last_error: None,
                };
                self.backend = Box::new(http);
                self.refresh_projects();
                self.toast(ToastLevel::Success, &format!("已连接 moworkshop-server {}", hver(&self.connection)));
                true
            }
            Err(e) => {
                self.connection.last_error = Some(e.message());
                self.toast(ToastLevel::Error, &format!("连接失败：{}", e.message()));
                false
            }
        }
    }

    pub fn refresh_projects(&mut self) {
        match self.backend.list_projects() {
            Ok(list) => self.projects = list,
            Err(e) => {
                if !self.connection.is_offline_demo() {
                    self.toast(ToastLevel::Error, &format!("读取工程列表失败：{}", e.message()));
                }
            }
        }
    }

    /// 重新检测本机语音合成（首页“点击重新检测”）。
    pub fn refresh_voice(&mut self) {
        self.voice = VoiceState::Checking;
        match self.backend.voice_status() {
            Ok(v) => {
                let state = v["state"].as_str().unwrap_or("");
                let reason = v["reason"].as_str().unwrap_or("").to_string();
                self.voice = match state {
                    "online" => VoiceState::Online { count: v["count"].as_u64().unwrap_or(0) as u32 },
                    "offline" => VoiceState::Offline { reason },
                    _ => VoiceState::Unavailable {
                        reason: if reason.is_empty() { "暂时无法读取系统音源".into() } else { reason },
                    },
                };
            }
            Err(e) => self.voice = VoiceState::Unavailable { reason: e.message() },
        }
    }

    // ---------- 工程操作 ----------

    pub fn open_project(&mut self, name: &str) {
        match self.backend.load_project(name) {
            Ok(p) => {
                let rgl = p.rgl.clone();
                self.project_name = Some(if p.name.is_empty() { name.to_string() } else { p.name.clone() });
                self.doc_raw = Some(p.doc);
                self.set_rgl_external(rgl);
                self.history.clear();
                self.dirty = false;
                self.saving = false;
                self.episodes = p.episodes.clone();
                self.episode = p.episode.clone();
                self.selection_line = 0;
                self.playhead_frame = 0;
                self.mode_memory = [ModePos::default(); 5];
                self.mode = Mode::Normal;
                self.view = View::Workspace;
                self.modal = None;
                self.export_last = None;
                self.toast(ToastLevel::Success, &format!("已打开工程「{name}」"));
                self.compile_now();
            }
            Err(e) => {
                self.toast(ToastLevel::Error, &format!("打开工程失败：{}", e.message()));
            }
        }
    }

    /// 打开外部 .rgpj（只读导入）：成功与打开工程同样进入普通模式。
    pub fn open_rgpj(&mut self, path: &str) {
        let path = path.trim();
        if path.is_empty() {
            self.toast(ToastLevel::Warn, "请输入 .rgpj 文件路径");
            return;
        }
        match self.backend.open_rgpj(path) {
            Ok(p) => {
                let rgl = p.rgl.clone();
                self.project_name = Some(if p.name.is_empty() { path.to_string() } else { p.name.clone() });
                self.doc_raw = Some(p.doc);
                self.set_rgl_external(rgl);
                self.history.clear();
                self.dirty = false;
                self.saving = false;
                self.selection_line = 0;
                self.playhead_frame = 0;
                self.mode_memory = [ModePos::default(); 5];
                self.mode = Mode::Normal;
                self.view = View::Workspace;
                self.modal = None;
                self.export_last = None;
                self.toast(ToastLevel::Success, "已打开回声工程（只读导入；保存只写 projects/）");
                self.compile_now();
            }
            Err(e) => {
                self.toast(ToastLevel::Error, &format!("打开 .rgpj 失败：{}", e.message()));
            }
        }
    }

    /// 删除单文件工程（调用方须已经过 Confirm 守护确认）。
    pub fn delete_project(&mut self, name: &str) {
        match self.backend.delete_project(name) {
            Ok(()) => {
                self.toast(ToastLevel::Success, &format!("已删除工程「{name}」"));
                if self.project_name.as_deref() == Some(name) {
                    self.project_name = None;
                    self.doc_raw = None;
                    self.set_rgl_external(String::new());
                    self.dirty = false;
                    self.segments.clear();
                    self.diagnostics.clear();
                    self.compile_state = CompileState::Idle;
                    self.view = View::Home;
                }
                self.refresh_projects();
            }
            Err(e) => {
                self.toast(ToastLevel::Error, &format!("删除失败：{}", e.message()));
            }
        }
    }

    pub fn new_blank_project(&mut self) {
        let rgl = "# 新建空白工程\n# 在下方写第一句台词，或从对话稿导入\n[旁白] 第一句台词\n".to_string();
        self.project_name = Some("未命名工程".to_string());
        self.doc_raw = Some(serde_json::json!({ "rgl": rgl, "media": "", "chars": "" }));
        self.set_rgl_external(rgl);
        self.history.clear();
        self.dirty = true;
        self.selection_line = 0;
        self.playhead_frame = 0;
        self.mode_memory = [ModePos::default(); 5];
        self.mode = Mode::Normal;
        self.view = View::Workspace;
        self.modal = None;
        self.compile_state = CompileState::Idle;
        self.diagnostics.clear();
        self.segments.clear();
        self.toast(ToastLevel::Info, "已新建空白工程（尚未保存）");
        self.compile_now();
    }

    /// 编译：始终显式携带整份 doc（不依赖服务端 app.last 快照）。
    pub fn compile_now(&mut self) {
        let Some(doc) = self.doc_raw.clone() else { return };
        self.compile_state = CompileState::Compiling;
        self.pending_compile_at = None;
        match self.backend.compile(&doc) {
            Ok(CompileResult { ok: _, diagnostics, segments, timeline, raw_timeline, summary, elapsed_ms }) => {
                self.raw_timeline_rev = self.raw_timeline_rev.wrapping_add(1);
                self.raw_timeline = raw_timeline;
                self.diagnostics = diagnostics;
                self.segments = segments;
                self.timeline = timeline;
                self.summary = summary;
                self.last_compile_ms = elapsed_ms;
                self.compile_state = if self.diagnostics.iter().any(|d| d.severity == "error") {
                    CompileState::Failed
                } else {
                    CompileState::Ready
                };
                if self.selection_line + 1 > self.line_count() {
                    self.selection_line = 0;
                }
            }
            Err(e) => {
                self.compile_state = CompileState::Failed;
                self.toast(ToastLevel::Error, &format!("编译失败：{}", e.message()));
            }
        }
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.pending_compile_at = Some(self.now + COMPILE_DEBOUNCE);
        if self.autosave {
            self.pending_save_at = Some(self.now + AUTOSAVE_DEBOUNCE);
        }
    }

    /// 编辑剧本：记入历史 → 更新 doc.rgl → 标脏并排队编译/自动保存。
    pub fn set_script(&mut self, new_rgl: String, label: &str, record_history: bool) {
        if self.doc_raw.is_none() {
            return;
        }
        if new_rgl == self.rgl {
            return;
        }
        if record_history {
            let before = self.rgl.clone();
            self.history.record(&before, label);
        }
        self.rgl = new_rgl;
        if let Some(doc) = self.doc_raw.as_mut() {
            if let Some(obj) = doc.as_object_mut() {
                obj.insert("rgl".into(), serde_json::Value::String(self.rgl.clone()));
            } else {
                *doc = serde_json::json!({ "rgl": self.rgl });
            }
        }
        self.mark_dirty();
    }

    pub fn save_project(&mut self) {
        let Some(name) = self.project_name.clone() else {
            self.toast(ToastLevel::Warn, "没有可保存的工程");
            return;
        };
        let Some(doc) = self.doc_raw.clone() else { return };
        if self.saving {
            return;
        }
        self.saving = true;
        self.pending_save_at = None;
        let result = self.backend.save_project(&name, &doc);
        self.saving = false;
        match result {
            Ok(v) => {
                self.dirty = false;
                let saved_name = v["name"].as_str().map(str::to_string).unwrap_or(name.clone());
                self.project_name = Some(saved_name.clone());
                self.toast(ToastLevel::Success, &format!("已保存「{saved_name}」"));
            }
            Err(e) => {
                self.toast(ToastLevel::Error, &format!("保存失败：{}", e.message()));
            }
        }
    }

    /// 原子修改 `doc.overrides`（可一次改多行 editStart / duration），压入可撤销历史并立即重新编译（不插任何 RGL 行）。
    pub fn patch_overrides_and_recompile<F: FnOnce(&mut serde_json::Value)>(&mut self, label: &str, f: F) {
        if self.doc_raw.is_none() {
            self.toast(ToastLevel::Warn, "请先打开工程后再编辑时间轴");
            return;
        }
        let before_rgl = self.rgl.clone();
        let before_ov = self.doc_raw.as_ref().and_then(|d| d.get("overrides").cloned());
        if let Some(doc) = self.doc_raw.as_mut() {
            if !doc.get("overrides").map(|o| o.is_object()).unwrap_or(false) {
                doc["overrides"] = serde_json::json!({ "lines": {} });
            }
            f(&mut doc["overrides"]);
        }
        self.history.record_with_overrides(&before_rgl, before_ov, label);
        self.mark_dirty();
        self.compile_now();
    }

    pub fn undo(&mut self) {
        let cur = self.rgl.clone();
        let cur_ov = self.doc_raw.as_ref().and_then(|d| d.get("overrides").cloned());
        if let Some(s) = self.history.undo_with_overrides(&cur, cur_ov) {
            self.set_rgl_external(s.rgl);
            if let Some(doc) = self.doc_raw.as_mut() {
                if let Some(obj) = doc.as_object_mut() {
                    obj.insert("rgl".into(), serde_json::Value::String(self.rgl.clone()));
                    if let Some(ov) = s.overrides {
                        obj.insert("overrides".into(), ov);
                    }
                }
            }
            self.mark_dirty();
            self.compile_now();
            self.toast(ToastLevel::Info, &format!("已撤销：{}", s.label));
        } else {
            self.toast(ToastLevel::Info, "没有可撤销的操作");
        }
    }

    pub fn redo(&mut self) {
        let cur = self.rgl.clone();
        let cur_ov = self.doc_raw.as_ref().and_then(|d| d.get("overrides").cloned());
        if let Some(s) = self.history.redo_with_overrides(&cur, cur_ov) {
            self.set_rgl_external(s.rgl);
            if let Some(doc) = self.doc_raw.as_mut() {
                if let Some(obj) = doc.as_object_mut() {
                    obj.insert("rgl".into(), serde_json::Value::String(self.rgl.clone()));
                    if let Some(ov) = s.overrides {
                        obj.insert("overrides".into(), ov);
                    }
                }
            }
            self.mark_dirty();
            self.compile_now();
            self.toast(ToastLevel::Info, &format!("已重做：{}", s.label));
        } else {
            self.toast(ToastLevel::Info, "没有可重做的操作");
        }
    }

    pub fn export_selected(&mut self, format: ExportFormat) {
        let Some(doc) = self.doc_raw.clone() else {
            self.toast(ToastLevel::Warn, "请先打开或新建工程");
            return;
        };
        match self.backend.export(&doc, format.id()) {
            Ok(res) => {
                let msg = if res.filename.is_empty() {
                    format!("已导出 {}（{} 字节）", format.title(), res.bytes)
                } else {
                    format!("已导出 {}：{}（{} 字节）", format.title(), res.filename, res.bytes)
                };
                self.export_last = Some(res);
                self.export_error = None;
                self.toast(ToastLevel::Success, &msg);
            }
            Err(e) => {
                self.export_error = Some(e.message());
                self.toast(ToastLevel::Error, &format!("导出失败：{}", e.message()));
            }
        }
    }

    // ---------- 导航/模式 ----------

    pub fn go_home(&mut self) {
        self.pending_save_at = None;
        self.modal = None;
        self.view = View::Home;
        self.playing = false;
        self.refresh_projects();
        self.refresh_voice();
    }

    /// 切换多剧本工程的当前剧集（保留在同一工程中，重新加载该剧集文档并编译）。
    pub fn switch_episode(&mut self, ep: &str) {
        let Some(name) = self.project_name.clone() else { return };
        if self.episode.as_deref() == Some(ep) {
            return;
        }
        match self.backend.load_project_episode(&name, ep) {
            Ok(p) => {
                let rgl = p.rgl.clone();
                self.doc_raw = Some(p.doc);
                self.episode = p.episode.clone().or_else(|| Some(ep.to_string()));
                self.episodes = p.episodes.clone();
                self.set_rgl_external(rgl);
                self.history.clear();
                self.dirty = false;
                self.selection_line = 0;
                self.playhead_frame = 0;
                self.mode_memory = [ModePos::default(); 5];
                self.modal = None;
                self.compile_now();
                self.toast(ToastLevel::Success, &format!("已切换到剧本「{ep}」"));
            }
            Err(e) => {
                self.toast(ToastLevel::Error, &format!("切换剧集失败：{}", e.message()));
            }
        }
    }

    /// 真实导入本地素材文件：通过 `/api/media/upload` 上传二进制，生成 `media` 定义行追加到 `doc.media` 并编译标脏。
    pub fn open_import_picker(&mut self, files: Vec<String>) {
        if self.doc_raw.is_none() {
            self.toast(ToastLevel::Info, "请先打开工程后再导入素材");
            return;
        }
        let mut ok_count = 0usize;
        let mut new_lines: Vec<String> = Vec::new();
        for f in &files {
            let p = std::path::Path::new(f);
            let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("asset").to_string();
            let Ok(bytes) = std::fs::read(p) else {
                self.toast(ToastLevel::Warn, &format!("读取文件失败：{fname}"));
                continue;
            };
            match self.backend.upload_media(&fname, bytes) {
                Ok(v) => {
                    let path = v.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    if path.is_empty() { continue; }
                    let stem: String = p.file_stem().and_then(|s| s.to_str()).unwrap_or("素材").chars().take(16).collect();
                    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                    let base = stem.replace(" ", "_");
                    let cur_media = self.doc_raw.as_ref().and_then(|d| d.get("media")).and_then(|m| m.as_str()).unwrap_or("").to_string();
                    let mut unique = base.clone();
                    let mut n = 2;
                    while cur_media.lines().any(|l| l.split_whitespace().next() == Some(unique.as_str())) || new_lines.iter().any(|l: &String| l.split_whitespace().next() == Some(unique.as_str())) {
                        unique = format!("{}{}", base, n);
                        n += 1;
                    }
                    let line = if matches!(ext.as_str(), "wav" | "mp3" | "ogg" | "flac") {
                        format!("{} = Audio(filepath='{}')", unique, path)
                    } else if matches!(ext.as_str(), "ttf" | "otf" | "woff2") {
                        format!("{} = Text(filepath='{}')", unique, path)
                    } else {
                        format!("{} = Background(filepath='{}')", unique, path)
                    };
                    new_lines.push(line);
                    ok_count += 1;
                }
                Err(e) => {
                    self.toast(ToastLevel::Warn, &format!("{fname} 导入失败：{}", e.message()));
                }
            }
        }
        if !new_lines.is_empty() {
            let before_rgl = self.rgl.clone();
            if let Some(doc) = self.doc_raw.as_mut() {
                let old_m = doc.get("media").and_then(|m| m.as_str()).unwrap_or("").to_string();
                let mut merged = old_m;
                if !merged.is_empty() && !merged.ends_with(char::from(10)) { merged.push(char::from(10)); }
                let sep = char::from(10).to_string();
                merged.push_str(&new_lines.join(&sep));
                merged.push(char::from(10));
                doc["media"] = serde_json::Value::String(merged);
            }
            self.history.record(&before_rgl, "导入素材");
            self.mark_dirty();
            self.compile_now();
            self.toast(ToastLevel::Success, &format!("已导入 {ok_count} 个素材并写入媒体库（Ctrl+Z 可撤销）"));
        }
    }
    pub fn open_guide(&mut self) {
        self.modal = None;
        self.view = View::Guide;
        self.playing = false;
    }

    pub fn switch_mode(&mut self, mode: Mode) {
        // 各模式各记自己的行与帧（MW.ModeMemory）
        let idx = self.mode.index();
        self.mode_memory[idx] = self.current_pos();
        self.mode = mode;
        let mem = self.mode_memory[mode.index()];
        self.selection_line = mem.line;
        self.playhead_frame = mem.frame;
        if self.view != View::Workspace {
            self.view = View::Workspace;
        }
        self.modal = None;
    }

    pub fn select_line(&mut self, line: usize) {
        self.selection_line = line;
        // 播放头落到该行起始帧（优先语句表，其次画面段；Web 端用同一口径）。
        let f = self.fps();
        let stmt = self.stmt_of_line(line + 1).map(|s| s.start);
        let seg = self.segment_of_line(line + 1).map(|s| s.start_frame);
        if let Some(start) = stmt.or(seg) {
            self.playhead_frame = start;
        }
        let _ = f;
    }

    /// 时间轴帧率（编译结果缺省时回退 30）。
    pub fn fps(&self) -> f64 {
        self.timeline.fps_or()
    }

    /// 总帧数：优先 `timeline.totalFrames`，否则取最后一段结束帧。
    pub fn duration_frames(&self) -> u32 {
        if self.timeline.total_frames > 0 {
            return self.timeline.total_frames;
        }
        self.segments.last().map(|s| s.end_frame).unwrap_or(300).max(1)
    }

    /// Web `MW.stmtOfLine(line)`：按 1 起行号查语句排程。
    pub fn stmt_of_line(&self, line_1based: usize) -> Option<&StmtInfo> {
        if line_1based == 0 {
            return None;
        }
        self.timeline.stmts.get(line_1based - 1).filter(|s| s.line == line_1based)
            .or_else(|| self.timeline.stmts.iter().find(|s| s.line == line_1based))
    }

    /// Web `MW.segmentOfLine(line)`：同一行多个段时取「有帧者优先」。
    pub fn segment_of_line(&self, line_1based: usize) -> Option<&SegmentSummary> {
        let mut best: Option<&SegmentSummary> = None;
        for s in self.segments.iter().filter(|s| s.line == line_1based) {
            match best {
                None => best = Some(s),
                Some(prev) if prev.frames == 0 && s.frames > 0 => best = Some(s),
                _ => {}
            }
        }
        best
    }

    /// Web `MW.segmentForScriptLine(line)`：精确命中优先，空白/注释行回退到最近的上一条有效段。
    pub fn segment_for_script_line(&self, line_1based: usize) -> Option<&SegmentSummary> {
        if let Some(exact) = self.segment_of_line(line_1based) {
            if exact.frames > 0 || exact.has_scene {
                return Some(exact);
            }
        }
        let mut best: Option<&SegmentSummary> = None;
        for s in &self.segments {
            if s.line <= line_1based && (s.frames > 0 || best.is_none()) {
                best = Some(s);
            }
        }
        best.or_else(|| self.segments.first())
    }

    /// 播放头所在帧对应的画面段（Web `MW.segAt(frame)`）。
    pub fn seg_at(&self, frame: u32) -> Option<&SegmentSummary> {
        let mut last: Option<&SegmentSummary> = None;
        let mut first_real: Option<&SegmentSummary> = None;
        for s in self.segments.iter().filter(|s| s.frames > 0) {
            if first_real.is_none() {
                first_real = Some(s);
            }
            if s.start_frame <= frame {
                last = Some(s);
            } else {
                break;
            }
        }
        last.or(first_real)
    }

    /// 卡片/剧本用：某一行在时间轴上的段（Web `stmtOfLine(line) || segmentOfLine(line)`）。
    pub fn seg_card_of_line(&self, line_1based: usize) -> Option<&SegmentSummary> {
        let stmt = self.stmt_of_line(line_1based);
        let seg = self.segment_of_line(line_1based);
        match (seg, stmt) {
            (Some(s), _) => Some(s),
            (None, Some(st)) => self.segments.iter().find(|s| s.line == st.line && s.frames > 0),
            _ => None,
        }
    }

    pub fn current_segment(&self) -> Option<&SegmentSummary> {
        self.segment_of_line(self.selection_line + 1)
    }

    /// 当前选中行的原始文本（1 起行号；越界返回空串）。
    pub fn line_text(&self, line_1based: usize) -> &str {
        if line_1based == 0 {
            return "";
        }
        self.rgl.split('\n').nth(line_1based - 1).unwrap_or("")
    }

    // ---------- 每帧推进 ----------

    pub fn tick(&mut self, now: f64) {
        self.now = now;
        self.toasts.tick(now);
        if let Some(at) = self.pending_compile_at {
            if now >= at {
                self.compile_now();
            }
        }
        if let Some(at) = self.pending_save_at {
            if now >= at && self.dirty && !self.saving && self.has_project() {
                if self.connection.connected() {
                    self.save_project();
                } else {
                    self.pending_save_at = None;
                }
            }
        }
        if self.playing {
            let total = self.duration_frames();
            let adv = (30.0 * (1.0 / 60.0) * self.speed).max(1.0) as u32;
            let next = self.playhead_frame.saturating_add(adv);
            if next >= total {
                if self.loop_play {
                    self.playhead_frame = 0;
                } else {
                    self.playhead_frame = total;
                    self.playing = false;
                }
            } else {
                self.playhead_frame = next;
            }
        }
    }
}

fn hver(c: &ConnectionInfo) -> String {
    match &c.health {
        Some(h) if !h.version.is_empty() => format!("v{}", h.version),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> AppState {
        let cfg = NativeConfig::default();
        let mut s = AppState::bootstrap(&cfg, true);
        s.now = 100.0;
        s
    }

    #[test]
    fn toast_rules_dedup_cap_and_ttl() {
        let mut c = ToastCenter::default();
        c.push(ToastLevel::Error, "保存失败", 0.0);
        c.push(ToastLevel::Error, "保存失败", 1.0);
        assert_eq!(c.items().len(), 1, "相同文案去重");
        assert!((c.items()[0].born - 1.0).abs() < 1e-9, "去重后重新计时");
        assert_eq!(ToastLevel::Error.ttl(), 5.2);
        assert_eq!(ToastLevel::Warn.ttl(), 3.8);
        assert_eq!(ToastLevel::Success.ttl(), 2.6);
        for i in 0..8 {
            c.push(ToastLevel::Info, &format!("消息 {i}"), 2.0);
        }
        assert_eq!(c.items().len(), 5, "最多 5 条");
        assert_eq!(c.items()[0].text, "消息 3");
        // 过期清理
        c.tick(2.0 + 3.01);
        assert!(c.items().is_empty());
    }

    #[test]
    fn toast_hover_pauses_timer() {
        let mut c = ToastCenter::default();
        let id = c.push(ToastLevel::Success, "已保存", 0.0);
        c.set_hovered(Some(id), 2.0);
        c.tick(10.0);
        assert_eq!(c.items().len(), 1, "悬停期间不消失");
        c.set_hovered(None, 10.0);
        c.tick(10.5);
        assert_eq!(c.items().len(), 1);
        // 悬停时剩余 0.6s，10.0 离开后继续计时；10.5 时剩 0.1s
        assert!((c.remaining(&c.items()[0], 10.5) - 0.1).abs() < 1e-6);
        c.tick(10.61);
        assert!(c.items().is_empty());
    }

    #[test]
    fn history_limits_and_redo() {
        let mut h = History::default();
        h.record("a", "编辑");
        h.record("b", "编辑2");
        assert_eq!(h.undo_len(), 2);
        let s = h.undo("c").unwrap();
        assert_eq!(s.rgl, "b");
        assert_eq!(h.redo_len(), 1);
        let r = h.redo("b").unwrap();
        assert_eq!(r.rgl, "c");
        for i in 0..80 {
            h.record(&format!("x{i}"), "批量");
        }
        assert_eq!(h.undo_len(), UNDO_LIMIT);
        // 新的编辑清空重做
        h.record("y", "编辑");
        assert!(!h.can_redo());
    }

    #[test]
    fn mode_memory_is_per_mode() {
        let mut s = state();
        s.open_project("示例·雪夜旧宅");
        assert_eq!(s.view, View::Workspace);
        s.selection_line = 2;
        s.playhead_frame = 90;
        s.switch_mode(Mode::Pro);
        // 专业模式初始位置独立，不受普通模式影响
        assert_eq!(s.selection_line, 0);
        assert_eq!(s.playhead_frame, 0);
        s.playhead_frame = 10;
        s.switch_mode(Mode::Normal);
        assert_eq!(s.selection_line, 2);
        assert_eq!(s.playhead_frame, 90);
        s.switch_mode(Mode::Pro);
        assert_eq!(s.playhead_frame, 10);
    }

    #[test]
    fn edit_marks_dirty_and_compiles_after_debounce() {
        let mut s = state();
        s.open_project("示例·雪夜旧宅");
        s.now = 100.0;
        let before = s.rgl.clone();
        s.set_script(format!("{before}[我] 新加一句\n"), "加台词", true);
        assert!(s.dirty);
        assert!(s.pending_compile_at.is_some());
        assert!(s.history.can_undo());
        let segs_before = s.segments.len();
        s.tick(100.0 + COMPILE_DEBOUNCE + 0.01);
        assert!(s.segments.len() > segs_before, "防抖到期后应重新编译");
        // 撤销恢复原文
        s.undo();
        assert_eq!(s.rgl, before);
    }

    #[test]
    fn offline_demo_cannot_save_and_says_why() {
        let mut s = state();
        s.open_project("示例·雪夜旧宅");
        assert!(!s.dirty, "刚打开时是干净的");
        let before = s.rgl.clone();
        s.set_script(format!("{before}\n[角色] 离线编辑一句"), "编辑", true);
        assert!(s.dirty, "编辑后应标脏");
        s.save_project();
        assert!(s.dirty, "离线演示保存失败后不能标为已保存");
        assert!(s.rgl.contains("离线编辑一句"), "保存失败不能回滚或丢弃用户编辑");
        let last = s.toasts.items().last().unwrap();
        assert_eq!(last.level, ToastLevel::Error);
        assert!(last.text.contains("保存失败"));
    }

    #[test]
    fn five_modes_have_unique_shortcuts() {
        let keys: Vec<_> = Mode::ALL.iter().map(|m| m.key()).collect();
        assert_eq!(keys, ["1", "2", "3", "4", "5"]);
        for (i, m) in Mode::ALL.iter().enumerate() {
            assert_eq!(m.index(), i);
            assert_eq!(Mode::from_key(m.key()), Some(*m));
        }
    }

    #[test]
    fn settings_has_seven_pages_and_export_five_cards() {
        assert_eq!(SettingsPage::ALL.len(), 7);
        assert_eq!(ExportFormat::ALL.len(), 5);
        assert_eq!(ExportPreset::ALL.len(), 3);
        assert_eq!(ExportPreset::Bilibili.format(), ExportFormat::Video);
        assert_eq!(ExportPreset::Premiere.format(), ExportFormat::Xml);
        assert_eq!(ExportPreset::Portable.format(), ExportFormat::Pack);
    }
}

#[cfg(test)]
mod degrade_flow_extra_tests {
    #[test]
    fn debug_force_echo_error_field_defaults_none_and_is_consumable() {
        let cfg = crate::config::NativeConfig::default();
        let mut s = crate::state::AppState::bootstrap(&cfg, true);
        assert!(s.debug_force_echo_error.is_none());
        s.debug_force_echo_error = Some("self-check".into());
        let taken = s.debug_force_echo_error.take();
        assert_eq!(taken.as_deref(), Some("self-check"));
        assert!(s.debug_force_echo_error.is_none());
    }

    #[test]
    fn unrecoverable_frontend_error_switches_to_egui_immediately() {
        use crate::degrade::DegradeController;
        use crate::frontend::{FrontendError, FrontendId};
        let mut ctl = DegradeController::with_defaults(FrontendId::Echo);
        assert_eq!(ctl.active(), FrontendId::Echo);
        let err = FrontendError::unrecoverable("模拟不可恢复错误");
        assert!(ctl.on_error(&err, 10.0), "不可恢复错误应一次立即切换到 egui");
        assert_eq!(ctl.active(), FrontendId::Egui);
        assert!(ctl.auto_degraded());
        // 手动重试 echo
        assert!(ctl.retry_echo(11.0));
        assert_eq!(ctl.active(), FrontendId::Echo);
    }
}

#[cfg(test)]
mod episode_switch_tests {
    #[test]
    fn multi_episode_fields_default_empty_and_switch_guarded() {
        let cfg = crate::config::NativeConfig::default();
        let mut s = crate::state::AppState::bootstrap(&cfg, true);
        assert!(s.episodes.is_empty());
        assert!(s.episode.is_none());
        // 未打开工程时切换剧集安全不动作
        s.switch_episode("第二集");
        assert!(!s.has_project());
        // 单剧集工程 ep 等于当前时不重复触发
        s.episodes = vec!["第一集".to_string()];
        s.episode = Some("第一集".to_string());
        s.switch_episode("第一集");
        assert_eq!(s.episodes.len(), 1);
    }
}

#[cfg(test)]
mod overrides_undo_tests {
    use super::*;

    #[test]
    fn patch_overrides_undo_and_redo_restores_snapshot() {
        let cfg = crate::config::NativeConfig::default();
        let mut s = AppState::bootstrap(&cfg, true);
        s.open_project("示例·雪夜旧宅");
        let orig_line7_start = s.stmt_of_line(7).map(|x| x.start);
        s.patch_overrides_and_recompile("顺延移动", |ov| {
            ov["lines"]["7"]["editStart"] = serde_json::json!(305);
        });
        assert_eq!(s.doc_raw.as_ref().unwrap()["overrides"]["lines"]["7"]["editStart"], serde_json::json!(305));
        assert_eq!(s.stmt_of_line(7).map(|x| x.start), Some(305), "editStart=305 应让第 7 句精确移到 305 帧");
        assert_eq!(s.rgl.split(char::from(10)).count(), mw_ui_core_lines(&s), "RGL 行数必须保持不变");
        s.undo();
        assert_eq!(s.stmt_of_line(7).map(|x| x.start), orig_line7_start, "撤销后第 7 句必须回到原起点");
        s.redo();
        assert_eq!(s.stmt_of_line(7).map(|x| x.start), Some(305), "重做后第 7 句又回到 305");
    }

    fn mw_ui_core_lines(s: &AppState) -> usize {
        s.rgl.split('\n').count()
    }
}
