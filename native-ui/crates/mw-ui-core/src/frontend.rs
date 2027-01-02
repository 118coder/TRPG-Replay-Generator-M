//! 前端抽象层：echo（默认，一比一复刻）与 egui（保底）都实现 `Frontend`。
//! 宿主只依赖本 trait，不依赖任何具体前端的内部实现——便于后续替换渲染栈。

use crate::state::AppState;
use crate::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FrontendId {
    Echo,
    Egui,
}

impl FrontendId {
    pub fn id(self) -> &'static str {
        match self {
            FrontendId::Echo => "echo",
            FrontendId::Egui => "egui",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            FrontendId::Echo => "echo 原生界面（默认）",
            FrontendId::Egui => "egui 保底界面",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            FrontendId::Echo => "echo",
            FrontendId::Egui => "egui",
        }
    }
    pub fn parse(s: &str) -> Option<FrontendId> {
        match s.trim().to_ascii_lowercase().as_str() {
            "echo" => Some(FrontendId::Echo),
            "egui" => Some(FrontendId::Egui),
            _ => None,
        }
    }
    pub fn other(self) -> FrontendId {
        match self {
            FrontendId::Echo => FrontendId::Egui,
            FrontendId::Egui => FrontendId::Echo,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrontendErrorKind {
    /// update 内发生 panic（宿主 catch_unwind 捕获）
    Panic,
    /// 启动自检失败（token/字体/DPI 等不满足）
    SelfCheck,
    /// 单帧渲染失败（可恢复错误，累计触发降级）
    Render,
    /// 兼容性问题（渲染后端/DPI/字体环境不满足）
    Compat,
    /// 不可恢复错误，立即降级
    Unrecoverable,
}

impl FrontendErrorKind {
    pub fn label(self) -> &'static str {
        match self {
            FrontendErrorKind::Panic => "界面线程异常",
            FrontendErrorKind::SelfCheck => "启动自检失败",
            FrontendErrorKind::Render => "渲染失败",
            FrontendErrorKind::Compat => "兼容性问题",
            FrontendErrorKind::Unrecoverable => "不可恢复错误",
        }
    }
}

#[derive(Clone, Debug)]
pub struct FrontendError {
    pub kind: FrontendErrorKind,
    pub detail: String,
}

impl FrontendError {
    pub fn new(kind: FrontendErrorKind, detail: impl Into<String>) -> Self {
        FrontendError {
            kind,
            detail: detail.into(),
        }
    }
    pub fn panic(detail: impl Into<String>) -> Self {
        Self::new(FrontendErrorKind::Panic, detail)
    }
    pub fn self_check(detail: impl Into<String>) -> Self {
        Self::new(FrontendErrorKind::SelfCheck, detail)
    }
    pub fn render(detail: impl Into<String>) -> Self {
        Self::new(FrontendErrorKind::Render, detail)
    }
    pub fn compat(detail: impl Into<String>) -> Self {
        Self::new(FrontendErrorKind::Compat, detail)
    }
    pub fn unrecoverable(detail: impl Into<String>) -> Self {
        Self::new(FrontendErrorKind::Unrecoverable, detail)
    }
    /// 是否立即降级（不等累计阈值）。
    pub fn immediate(&self) -> bool {
        matches!(
            self.kind,
            FrontendErrorKind::Panic
                | FrontendErrorKind::SelfCheck
                | FrontendErrorKind::Compat
                | FrontendErrorKind::Unrecoverable
        )
    }
    pub fn describe(&self) -> String {
        format!("{}：{}", self.kind.label(), self.detail)
    }
}

/// 宿主提供的环境探测结果（与具体前端无关）。
#[derive(Clone, Debug)]
pub struct FrontendProbe {
    pub cjk_font: bool,
    pub pixels_per_point: f32,
    pub viewport: [f32; 2],
    pub renderer: String,
}

/// 前端每帧拿到的上下文：只读主题 + 可写状态 + egui 上下文。前端不得直接触网/写盘。
pub struct UiEnv<'a> {
    pub ctx: &'a egui::Context,
    pub state: &'a mut AppState,
    pub theme: &'a Theme,
}

impl<'a> UiEnv<'a> {
    pub fn new(ctx: &'a egui::Context, state: &'a mut AppState, theme: &'a Theme) -> Self {
        UiEnv { ctx, state, theme }
    }
}

pub trait Frontend {
    fn id(&self) -> FrontendId;
    fn title(&self) -> &'static str;
    /// 启动/重试前自检；默认通过。
    fn self_check(&mut self, _probe: &FrontendProbe) -> Result<(), FrontendError> {
        Ok(())
    }
    /// 绘制一帧并处理交互。返回 Err 表示本帧前端自身出错（不是业务/网络错误）。
    fn update(&mut self, env: &mut UiEnv<'_>) -> Result<(), FrontendError>;
}
