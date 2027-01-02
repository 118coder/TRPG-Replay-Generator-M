//! 动效契约：echo 默认 90/150/240ms（基线 §1），缓动 ease-out / spring / in-out。

use crate::tokens::Tokens;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Easing {
    Out,
    Spring,
    InOut,
}

pub fn ease(kind: Easing, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match kind {
        Easing::Out => 1.0 - (1.0 - t).powi(3),
        Easing::InOut => {
            if t < 0.5 {
                4.0 * t * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
            }
        }
        Easing::Spring => {
            if t >= 1.0 {
                1.0
            } else {
                1.0 - (-6.0 * t).exp() * (t * 9.0).cos()
            }
        }
    }
}

/// 由当前 token 的 dur[3] 换算秒数：fast=90ms / normal=150ms / slow=240ms（echo 重定值），
/// 其它皮肤沿用其 token 中的 dur。
pub fn durations(t: &Tokens) -> [f32; 3] {
    t.dur
}

pub fn progress(elapsed: f32, duration: f32) -> f32 {
    if duration <= 0.0 {
        1.0
    } else {
        (elapsed / duration).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_endpoints() {
        for k in [Easing::Out, Easing::Spring, Easing::InOut] {
            assert!((ease(k, 0.0) - 0.0).abs() < 1e-4);
            assert!((ease(k, 1.0) - 1.0).abs() < 1e-4);
        }
        assert!(ease(Easing::Out, 0.5) > 0.5);
    }

    #[test]
    fn echo_duration_contract() {
        let d = durations(&crate::echo_tokens::echo_light());
        assert_eq!(d, [0.07, 0.12, 0.18]);
        // 动效契约 90/150/240ms 以界面动画档位暴露
        assert_eq!(crate::motion::CONTRACT_MS, [90.0, 150.0, 240.0]);
    }
}

/// 《02-设计系统与窗口布局基线》§1 的 echo 动效契约（毫秒）。
pub const CONTRACT_MS: [f32; 3] = [90.0, 150.0, 240.0];
