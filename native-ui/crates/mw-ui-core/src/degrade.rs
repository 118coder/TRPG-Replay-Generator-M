//! 自动降级控制器：echo 默认 → 异常/渲染失败/兼容性问题/不可恢复错误时自动切到 egui 保底。
//! 纯状态机，不依赖 egui/宿主，方便单测；宿主每帧把 `FrontendError` 与帧耗时喂给它。

use crate::frontend::{FrontendError, FrontendErrorKind, FrontendId};

#[derive(Clone, Debug)]
pub struct DegradePolicy {
    /// 连续可恢复渲染错误达到阈值 → 降级
    pub max_consecutive_render_errors: u32,
    /// 滑动窗口内可恢复渲染错误总数达到阈值 → 降级
    pub max_errors_in_window: u32,
    pub window_secs: f64,
    /// 首次自动降级后的冷却时间（秒）；连续失败按 2 倍退避
    pub base_cooldown_secs: f64,
    pub max_cooldown_secs: f64,
}

impl Default for DegradePolicy {
    fn default() -> Self {
        DegradePolicy {
            max_consecutive_render_errors: 3,
            max_errors_in_window: 5,
            window_secs: 60.0,
            base_cooldown_secs: 30.0,
            max_cooldown_secs: 300.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DegradeEvent {
    pub at: f64,
    pub from: FrontendId,
    pub to: FrontendId,
    pub kind: FrontendErrorKind,
    pub detail: String,
    pub automatic: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DegradeStatus {
    pub active: FrontendId,
    /// 用户手动选择的前端（echo 默认 / egui 手动启用）
    pub preferred: FrontendId,
    /// 当前是否处于「自动降级」状态
    pub auto_degraded: bool,
    pub reason: Option<String>,
    pub last_error_kind: Option<FrontendErrorKind>,
    /// 已自动降级时：距离允许自动重试 echo 的剩余秒数（0 表示可重试）
    pub cooldown_remaining: f64,
    pub consecutive_errors: u32,
    pub recent_errors: u32,
    pub panic_count: u32,
    pub degrade_count: u32,
}

#[derive(Clone, Debug)]
pub struct DegradeController {
    policy: DegradePolicy,
    preferred: FrontendId,
    active: FrontendId,
    auto_degraded: bool,
    reason: Option<String>,
    last_error_kind: Option<FrontendErrorKind>,
    consecutive_errors: u32,
    recent_errors: Vec<f64>,
    panic_count: u32,
    degrade_count: u32,
    cooldown_until: f64,
    next_cooldown: f64,
    events: Vec<DegradeEvent>,
}

impl DegradeController {
    /// 默认：echo 默认，除非用户在主题设置里手动选了 egui。
    pub fn new(preferred: FrontendId, policy: DegradePolicy) -> Self {
        let p = policy.base_cooldown_secs.clamp(1.0, policy.max_cooldown_secs);
        DegradeController {
            policy,
            preferred,
            active: preferred,
            auto_degraded: false,
            reason: None,
            last_error_kind: None,
            consecutive_errors: 0,
            recent_errors: Vec::new(),
            panic_count: 0,
            degrade_count: 0,
            cooldown_until: 0.0,
            next_cooldown: p,
            events: Vec::new(),
        }
    }

    pub fn with_defaults(preferred: FrontendId) -> Self {
        Self::new(preferred, DegradePolicy::default())
    }

    pub fn policy(&self) -> &DegradePolicy {
        &self.policy
    }

    pub fn active(&self) -> FrontendId {
        self.active
    }

    pub fn preferred(&self) -> FrontendId {
        self.preferred
    }

    pub fn auto_degraded(&self) -> bool {
        self.auto_degraded
    }

    pub fn events(&self) -> &[DegradeEvent] {
        &self.events
    }

    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    fn prune(&mut self, now: f64) {
        let window = self.policy.window_secs;
        self.recent_errors.retain(|t| now - *t <= window);
    }

    /// 一帧成功完成（且耗时在预算内）。连续错误计数清零。
    pub fn on_frame_ok(&mut self) {
        self.consecutive_errors = 0;
    }

    /// 前端报告一个错误。返回 true 表示本次触发了切到 egui。
    pub fn on_error(&mut self, err: &FrontendError, now: f64) -> bool {
        if self.active != FrontendId::Echo {
            return false;
        }
        self.last_error_kind = Some(err.kind);
        if err.kind == FrontendErrorKind::Panic {
            self.panic_count += 1;
        }
        let trigger = if err.immediate() {
            true
        } else {
            self.consecutive_errors += 1;
            self.recent_errors.push(now);
            self.prune(now);
            self.consecutive_errors >= self.policy.max_consecutive_render_errors
                || self.recent_errors.len() as u32 >= self.policy.max_errors_in_window
        };
        if trigger {
            self.degrade(err.kind, &err.detail, now);
            return true;
        }
        false
    }

    /// 触发自动降级：active → egui，记录原因与冷却。
    fn degrade(&mut self, kind: FrontendErrorKind, detail: &str, now: f64) {
        let from = self.active;
        self.active = FrontendId::Egui;
        self.auto_degraded = true;
        self.reason = Some(format!("{}：{}", kind.label(), detail));
        self.consecutive_errors = 0;
        self.recent_errors.clear();
        self.degrade_count += 1;
        self.cooldown_until = now + self.next_cooldown;
        self.next_cooldown = (self.next_cooldown * 2.0).min(self.policy.max_cooldown_secs);
        self.events.push(DegradeEvent {
            at: now,
            from,
            to: FrontendId::Egui,
            kind,
            detail: detail.to_string(),
            automatic: true,
        });
    }

    /// 用户在主题设置里手动选择前端。手动选 egui 时不再自动回 echo。
    pub fn manual_select(&mut self, id: FrontendId, now: f64) -> bool {
        if self.preferred == id && self.active == id && !self.auto_degraded {
            return false;
        }
        let from = self.active;
        self.preferred = id;
        self.active = id;
        self.auto_degraded = false;
        self.reason = None;
        self.last_error_kind = None;
        self.consecutive_errors = 0;
        self.recent_errors.clear();
        // 手动切回 echo 视为一次全新尝试，退避归零
        self.next_cooldown = self
            .policy
            .base_cooldown_secs
            .clamp(1.0, self.policy.max_cooldown_secs);
        self.cooldown_until = 0.0;
        if from != id {
            self.events.push(DegradeEvent {
                at: now,
                from,
                to: id,
                kind: FrontendErrorKind::SelfCheck,
                detail: "用户手动切换界面方案".to_string(),
                automatic: false,
            });
        }
        true
    }

    /// 自动降级且冷却到期：允许自动重试 echo（宿主此时用全新实例 + 自检）。
    pub fn try_recover(&mut self, now: f64) -> bool {
        if self.preferred != FrontendId::Echo || !self.auto_degraded || self.active != FrontendId::Egui {
            return false;
        }
        if now < self.cooldown_until {
            return false;
        }
        let from = self.active;
        self.active = FrontendId::Echo;
        self.auto_degraded = false;
        self.reason = None;
        self.consecutive_errors = 0;
        self.recent_errors.clear();
        self.cooldown_until = 0.0;
        self.events.push(DegradeEvent {
            at: now,
            from,
            to: FrontendId::Echo,
            kind: FrontendErrorKind::SelfCheck,
            detail: "冷却到期，自动重试 echo 前端".to_string(),
            automatic: true,
        });
        true
    }

    /// 用户点击「重试 echo」（或从 egui 保底界面点「切回 echo」）：立即重试并重置退避。
    pub fn retry_echo(&mut self, now: f64) -> bool {
        if self.active == FrontendId::Echo {
            return false;
        }
        self.preferred = FrontendId::Echo;
        self.active = FrontendId::Echo;
        self.auto_degraded = false;
        self.reason = None;
        self.last_error_kind = None;
        self.consecutive_errors = 0;
        self.recent_errors.clear();
        self.next_cooldown = self
            .policy
            .base_cooldown_secs
            .clamp(1.0, self.policy.max_cooldown_secs);
        self.cooldown_until = 0.0;
        self.events.push(DegradeEvent {
            at: now,
            from: FrontendId::Egui,
            to: FrontendId::Echo,
            kind: FrontendErrorKind::SelfCheck,
            detail: "用户手动重试 echo 前端".to_string(),
            automatic: false,
        });
        true
    }

    pub fn status(&self, now: f64) -> DegradeStatus {
        DegradeStatus {
            active: self.active,
            preferred: self.preferred,
            auto_degraded: self.auto_degraded,
            reason: self.reason.clone(),
            last_error_kind: self.last_error_kind,
            cooldown_remaining: if self.auto_degraded {
                (self.cooldown_until - now).max(0.0)
            } else {
                0.0
            },
            consecutive_errors: self.consecutive_errors,
            recent_errors: self.recent_errors.len() as u32,
            panic_count: self.panic_count,
            degrade_count: self.degrade_count,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_echo() {
        let c = DegradeController::with_defaults(FrontendId::Echo);
        assert_eq!(c.active(), FrontendId::Echo);
        assert!(!c.auto_degraded());
    }

    #[test]
    fn manual_egui_is_respected() {
        let mut c = DegradeController::with_defaults(FrontendId::Egui);
        assert_eq!(c.active(), FrontendId::Egui);
        assert_eq!(c.preferred(), FrontendId::Egui);
        // 手动选了 egui 后不会自动回 echo
        assert!(!c.try_recover(1_000.0));
        assert!(c.events().is_empty());
    }

    #[test]
    fn panic_switches_immediately_and_never_auto_returns_early() {
        let mut c = DegradeController::with_defaults(FrontendId::Echo);
        let switched = c.on_error(&FrontendError::panic("index out of bounds"), 10.0);
        assert!(switched);
        assert_eq!(c.active(), FrontendId::Egui);
        assert!(c.auto_degraded());
        assert!(c.reason().unwrap().contains("界面线程异常"));
        let st = c.status(20.0);
        assert!((st.cooldown_remaining - 20.0).abs() < 1e-6, "首次冷却 30s，10s 时剩 20s");
        // 冷却未到不可自动恢复
        assert!(!c.try_recover(39.9));
        // 冷却到期自动重试 echo
        assert!(c.try_recover(40.0));
        assert_eq!(c.active(), FrontendId::Echo);
        assert!(!c.auto_degraded());
    }

    #[test]
    fn recoverable_render_errors_need_threshold() {
        let mut c = DegradeController::with_defaults(FrontendId::Echo);
        let e = FrontendError::render("paint failed");
        assert!(!c.on_error(&e, 1.0));
        assert!(!c.on_error(&e, 1.1));
        assert_eq!(c.active(), FrontendId::Echo);
        c.on_frame_ok();
        // 连续计数被清零，需重新累计（阈值 3 次连续可恢复错误）
        assert!(!c.on_error(&e, 2.0));
        assert!(!c.on_error(&e, 2.1));
        // 第 3 次连续错误 → 降级
        assert!(c.on_error(&e, 2.2));
        assert_eq!(c.active(), FrontendId::Egui);
    }

    #[test]
    fn window_threshold_handles_intermittent_errors() {
        let mut c = DegradeController::with_defaults(FrontendId::Echo);
        let e = FrontendError::render("bad frame");
        // 交替 成功/失败，连续计数不触发，但 60s 窗口内累计 5 次触发
        for i in 0..4 {
            assert!(!c.on_error(&e, i as f64 * 2.0));
            c.on_frame_ok();
        }
        assert_eq!(c.active(), FrontendId::Echo, "窗口内 4 次未达 5 次阈值");
        // 第 5 次（60s 窗口内）→ 降级
        assert!(c.on_error(&e, 8.0));
        assert_eq!(c.active(), FrontendId::Egui);
        // 窗口过期的不计入
        let mut c2 = DegradeController::with_defaults(FrontendId::Echo);
        for i in 0..4 {
            assert!(!c2.on_error(&e, i as f64 * 100.0));
            c2.on_frame_ok();
        }
        assert!(!c2.on_error(&e, 500.0), "窗口外旧错误已淘汰");
        assert_eq!(c2.active(), FrontendId::Echo);
    }

    #[test]
    fn compat_and_unrecoverable_switch_immediately() {
        for e in [FrontendError::compat("no glow context"), FrontendError::unrecoverable("state poisoned"), FrontendError::self_check("tokens incomplete")] {
            let mut c = DegradeController::with_defaults(FrontendId::Echo);
            assert!(c.on_error(&e, 0.0), "{} 应立即降级", e.kind.label());
            assert_eq!(c.active(), FrontendId::Egui);
        }
    }

    #[test]
    fn backoff_doubles_and_caps() {
        let mut c = DegradeController::with_defaults(FrontendId::Echo);
        let e = FrontendError::unrecoverable("boom");
        let cd = |c: &DegradeController, now: f64| c.status(now).cooldown_remaining;
        // 第 1 次降级：冷却 30s
        c.on_error(&e, 0.0);
        assert!((cd(&c, 0.0) - 30.0).abs() < 1e-6);
        assert!(!c.try_recover(29.9));
        assert!(c.try_recover(30.0));
        // 第 2 次降级：冷却 60s
        c.on_error(&e, 30.0);
        assert!((cd(&c, 30.0) - 60.0).abs() < 1e-6);
        assert!(!c.try_recover(89.9));
        assert!(c.try_recover(90.0));
        // 第 3 次降级：冷却 120s
        c.on_error(&e, 90.0);
        assert!((cd(&c, 90.0) - 120.0).abs() < 1e-6);
        assert!(!c.try_recover(209.9));
        assert!(c.try_recover(210.0));
        // 第 4 次降级：冷却 240s
        c.on_error(&e, 210.0);
        assert!((cd(&c, 210.0) - 240.0).abs() < 1e-6);
        assert!(!c.try_recover(449.9));
        assert!(c.try_recover(450.0));
        // 第 5 次起封顶 300s，不再增长
        c.on_error(&e, 450.0);
        assert!((cd(&c, 450.0) - 300.0).abs() < 1e-6);
        assert!(!c.try_recover(749.9));
        assert!(c.try_recover(750.0));
        c.on_error(&e, 750.0);
        assert!((cd(&c, 750.0) - 300.0).abs() < 1e-6, "退避封顶 max_cooldown_secs");
        // retry_echo 重置退避为初始值
        assert!(c.retry_echo(800.0));
        c.on_error(&e, 800.0);
        assert!((cd(&c, 800.0) - 30.0).abs() < 1e-6);
    }

    #[test]
    fn manual_select_and_retry_reset_state() {
        let mut c = DegradeController::with_defaults(FrontendId::Echo);
        assert!(c.manual_select(FrontendId::Egui, 1.0));
        assert_eq!(c.preferred(), FrontendId::Egui);
        assert!(!c.auto_degraded());
        assert!(!c.manual_select(FrontendId::Egui, 2.0), "重复选择不产生事件");
        assert!(c.manual_select(FrontendId::Echo, 3.0));
        assert_eq!(c.active(), FrontendId::Echo);

        c.on_error(&FrontendError::panic("x"), 4.0);
        assert!(c.auto_degraded());
        assert!(c.retry_echo(5.0));
        assert_eq!(c.active(), FrontendId::Echo);
        assert_eq!(c.preferred(), FrontendId::Echo);
        assert!(!c.auto_degraded());
        assert!(c.reason().is_none());
    }

    #[test]
    fn error_while_on_egui_is_ignored() {
        let mut c = DegradeController::with_defaults(FrontendId::Echo);
        c.on_error(&FrontendError::panic("x"), 0.0);
        assert!(!c.on_error(&FrontendError::panic("y"), 1.0));
        assert_eq!(c.events().len(), 1);
        assert_eq!(c.status(1.0).panic_count, 1);
    }
}
