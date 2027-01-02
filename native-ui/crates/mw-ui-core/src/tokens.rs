//! 语义 token 槽位（对齐《02-设计系统与窗口布局基线》§1）。
//! 组件内禁止写死颜色/字号，只能从 `Theme::t()` 取值。

use egui::Color32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin {
    Echo,
    Macos,
    Studio,
}

impl Skin {
    pub fn id(self) -> &'static str {
        match self {
            Skin::Echo => "echo",
            Skin::Macos => "macos",
            Skin::Studio => "studio",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Skin::Echo => "回声工坊主题",
            Skin::Macos => "macOS · AppKit 原生质感",
            Skin::Studio => "剪辑台 · Adobe Spectrum 质感",
        }
    }
    pub fn is_echo(self) -> bool {
        matches!(self, Skin::Echo)
    }
    pub fn is_macos(self) -> bool {
        matches!(self, Skin::Macos)
    }
    pub fn is_studio(self) -> bool {
        matches!(self, Skin::Studio)
    }
    pub fn parse(s: &str) -> Option<Skin> {
        match s.trim().to_ascii_lowercase().as_str() {
            "echo" => Some(Skin::Echo),
            "macos" => Some(Skin::Macos),
            "studio" => Some(Skin::Studio),
            _ => None,
        }
    }
    pub const ALL: [Skin; 3] = [Skin::Echo, Skin::Macos, Skin::Studio];
}

/// 亮暗偏好（auto 跟随系统）。落盘时用 `PrefScheme`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchemePref {
    Light,
    Dark,
    Auto,
}

impl SchemePref {
    pub fn parse(s: &str) -> Option<SchemePref> {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => Some(SchemePref::Light),
            "dark" => Some(SchemePref::Dark),
            "auto" | "system" => Some(SchemePref::Auto),
            _ => None,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            SchemePref::Light => "light",
            SchemePref::Dark => "dark",
            SchemePref::Auto => "auto",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            SchemePref::Light => "亮色",
            SchemePref::Dark => "暗色",
            SchemePref::Auto => "跟随系统",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub color: Color32,
}

impl Shadow {
    pub const NONE: Shadow = Shadow {
        dx: 0.0,
        dy: 0.0,
        blur: 0.0,
        color: Color32::TRANSPARENT,
    };
    pub const fn is_none(&self) -> bool {
        self.color.a() == 0 || (self.dx == 0.0 && self.dy == 0.0 && self.blur == 0.0)
    }
}

/// 全量语义 token。亮/暗两套必须全字段赋值（由 `theme::tests` 校验）。
#[derive(Clone, Debug, PartialEq)]
pub struct Tokens {
    // ---------- 皮肤标识（v3：供组件按皮肤分支绘制原生质感）----------
    pub skin: Skin,
    /// 是否暗色主题（等价于 scheme == Dark，避免各组件反复比较亮度）。
    pub dark: bool,
    // ---------- v3 原生控件 / 材质槽（来源 tokens.css 的 --mac-* / --pr-* / --ec-*）----------
    /// 面板头底色（mac: --mac-panel-head；studio: --pr-panel-head；echo: bg-sunken）
    pub panel_head: Color32,
    /// 侧栏/设置导航底色（mac: --mac-sidebar-solid；studio: --pr-bar；echo: bg-surface）
    pub sidebar_bg: Color32,
    /// 输入框底/描边/悬停描边（mac 白底细边、studio 暗内凹、echo 白底）
    pub field_bg: Color32,
    pub field_border: Color32,
    pub field_hover: Color32,
    /// 开关（mac 系统绿）、关闭底色、滑块圆钮
    pub switch_on: Color32,
    pub switch_off: Color32,
    pub knob: Color32,
    /// 列表选中行（mac Finder 实心系统蓝→柔和蓝底蓝字；studio 淡蓝底）
    pub row_sel_bg: Color32,
    pub row_sel_ink: Color32,
    /// 分段控件槽底 / 激活块 / 激活字（mac 圆角矩形滑槽 + 白色滑块）
    pub seg_bg: Color32,
    pub seg_thumb: Color32,
    pub seg_active_fg: Color32,
    /// 深色监看外框（mac QuickTime / studio PR 监看条亮暗一致）
    pub monitor_bg: Color32,
    pub monitor_bar: Color32,
    pub monitor_bar2: Color32,
    pub monitor_fg: Color32,
    pub monitor_muted: Color32,
    pub monitor_blue: Color32,
    pub monitor_line: Color32,
    pub monitor_btn: Color32,
    pub monitor_btn_hover: Color32,
    /// 左侧图标栏右边界线（studio 1px 暗缝；echo 无边界）
    pub rail_border: Color32,
    /// 顶栏 / 状态栏底色（studio: --pr-bar / --pr-status-bg；echo: bg-raised；mac 走毛玻璃）
    pub topbar_bg: Color32,
    pub status_bg: Color32,
    /// 顶高光（实心主按钮顶部）
    pub highlight: Color32,
    /// 固定警示横幅（红底白字红框 / 绿底白字，不随亮暗主题变浅）
    pub danger_banner_bg: Color32,
    pub danger_banner_hover: Color32,
    pub danger_banner_line: Color32,
    pub danger_banner_ink: Color32,
    pub ok_banner_bg: Color32,
    pub ok_banner_line: Color32,
    // ---------- 表面 ----------
    pub bg_app: Color32,
    pub bg_surface: Color32,
    pub bg_sunken: Color32,
    pub bg_raised: Color32,
    pub bg_rail: Color32,
    pub fg_rail: Color32,
    pub fg_rail_active: Color32,
    pub rail_hover: Color32,
    pub rail_active_bg: Color32,
    pub bg_inverse: Color32,
    pub fg_inverse: Color32,
    pub home_bg: Color32,
    pub home_sheet: Color32,
    pub home_tile: Color32,
    pub home_tile_hover: Color32,
    pub home_fg: Color32,
    pub grid_bg: Color32,
    // ---------- 文字 ----------
    pub fg1: Color32,
    pub fg2: Color32,
    pub fg3: Color32,
    pub fg_disabled: Color32,
    pub fg_on_accent: Color32,
    // ---------- 强调色 ----------
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_press: Color32,
    pub accent_ink: Color32,
    pub accent_soft: Color32,
    pub accent_line: Color32,
    pub accent2: Color32,
    // ---------- 状态色 ----------
    pub ok: Color32,
    pub ok_soft: Color32,
    pub ok_ink: Color32,
    pub warn: Color32,
    pub warn_soft: Color32,
    pub warn_ink: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub danger_ink: Color32,
    pub info: Color32,
    pub info_soft: Color32,
    pub info_ink: Color32,
    // ---------- 可交互控件色（echo 原生色槽）----------
    pub solid: Color32,
    pub solid_hover: Color32,
    pub solid_press: Color32,
    pub danger_solid: Color32,
    pub danger_solid_hover: Color32,
    pub danger_solid_press: Color32,
    pub btn: Color32,
    pub btn_fg: Color32,
    pub btn_edge: Color32,
    pub btn_edge_hover: Color32,
    pub btn_hover: Color32,
    pub btn_press: Color32,
    pub outline: Color32,
    // ---------- 线条 / 交互罩 ----------
    pub line1: Color32,
    pub line2: Color32,
    pub hover: Color32,
    pub press: Color32,
    pub selected: Color32,
    pub focus: Color32,
    pub selection: Color32,
    pub scrim: Color32,
    // ---------- 提示 / 播放 ----------
    pub tip_bg: Color32,
    pub tip_fg: Color32,
    pub playhead: Color32,
    pub wave: Color32,
    // ---------- 12 类语义色：dialog/narration/scene/perf/logic/music/sfx/bg/fx/title/dice/note ----------
    pub kind: [Color32; 12],
    // ---------- 形状 / 间距 / 字号 / 动效 / 阴影 ----------
    pub radius: [f32; 5],
    pub space: [f32; 6],
    pub fs: [f32; 6],
    pub lh_tight: f32,
    pub lh: f32,
    pub dur: [f32; 3],
    pub shadows: [Shadow; 3],
    // ---------- 外壳尺寸 ----------
    pub top_h: f32,
    pub rail_w: f32,
    pub status_h: f32,
    pub bar_h: f32,
    pub bar_h_lg: f32,
    pub ctl_h: f32,
    pub ctl_h_sm: f32,
    pub ctl_h_lg: f32,
}

impl Tokens {
    /// 圆角 r-1..r-5（下标 0..4）。
    pub fn r(&self, i: usize) -> f32 {
        self.radius[i.min(4)]
    }
    /// 字号 fs-1..fs-6（下标 0..5）。
    pub fn f(&self, i: usize) -> f32 {
        self.fs[i.min(5)]
    }
    /// 间距 space-1..space-6（下标 0..5）。
    pub fn sp(&self, i: usize) -> f32 {
        self.space[i.min(5)]
    }
}

pub fn hex(v: u32) -> Color32 {
    Color32::from_rgb(((v >> 16) & 0xff) as u8, ((v >> 8) & 0xff) as u8, (v & 0xff) as u8)
}

/// 带 alpha 的 #RRGGBBAA（alpha 0..255）。
pub fn hex_a(v: u32, a: u8) -> Color32 {
    let c = hex(v);
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// `color-mix(in srgb, fg p%, bg)`：p 为 fg 的百分比（0..=100）。
pub fn mix(fg: Color32, bg: Color32, p: f32) -> Color32 {
    let t = (p / 100.0).clamp(0.0, 1.0);
    let l = |a: u8, b: u8| (a as f32 * t + b as f32 * (1.0 - t)).round() as u8;
    Color32::from_rgba_unmultiplied(
        l(fg.r(), bg.r()),
        l(fg.g(), bg.g()),
        l(fg.b(), bg.b()),
        l(fg.a(), bg.a()),
    )
}

/// `color-mix(in srgb, c p%, transparent)`：同色降低不透明度。
pub fn alpha(c: Color32, p: f32) -> Color32 {
    let a = (c.a() as f32 * (p / 100.0)).clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// 相对亮度与 WCAG 对比度（验收单测用）。
pub fn luminance(c: Color32) -> f32 {
    fn ch(v: u8) -> f32 {
        let s = v as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}
