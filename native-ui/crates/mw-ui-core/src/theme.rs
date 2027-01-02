//! 主题：皮肤 × 亮暗 → Theme。首帧前定主题（避免闪烁）。

use crate::echo_tokens::build_tokens;
use crate::tokens::{Scheme, SchemePref, Skin, Tokens};

#[derive(Clone, Debug)]
pub struct Theme {
    pub skin: Skin,
    pub scheme: Scheme,
    pub tokens: Tokens,
    /// 该皮肤在原生端是降级实现时的说明（用于界面诚实标注）。
    pub degrade_note: Option<String>,
    /// 由主题派生的 egui 原生控件视觉（内置控件的保底外观）。
    pub egui_visuals: egui::Visuals,
}

/// 读取系统亮暗偏好：Windows 读注册表 AppsUseLightTheme；可用 `MW_NATIVE_SCHEME=dark|light` 覆盖（无头测试）。
pub fn system_scheme() -> Scheme {
    if let Ok(v) = std::env::var("MW_NATIVE_SCHEME") {
        if v.eq_ignore_ascii_case("dark") {
            return Scheme::Dark;
        }
        if v.eq_ignore_ascii_case("light") {
            return Scheme::Light;
        }
    }
    #[cfg(windows)]
    {
        use std::process::Command;
        // 不新增 winreg 依赖，直接调用系统自带 reg.exe；失败则回退亮色。
        if let Ok(out) = Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "AppsUseLightTheme",
            ])
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                // 输出行形如：`    AppsUseLightTheme    REG_DWORD    0x0`
                if let Some(pos) = text.find("AppsUseLightTheme") {
                    let tail = &text[pos..];
                    if tail.contains("0x0") {
                        return Scheme::Dark;
                    }
                    if tail.contains("0x1") {
                        return Scheme::Light;
                    }
                }
            }
        }
    }
    Scheme::Light
}

pub fn resolve_scheme(pref: SchemePref) -> Scheme {
    match pref {
        SchemePref::Light => Scheme::Light,
        SchemePref::Dark => Scheme::Dark,
        SchemePref::Auto => system_scheme(),
    }
}

impl Theme {
    pub fn resolve(skin: Skin, pref: SchemePref) -> Theme {
        let scheme = resolve_scheme(pref);
        Theme::from_scheme(skin, scheme)
    }

    pub fn from_scheme(skin: Skin, scheme: Scheme) -> Theme {
        let tokens = build_tokens(skin, scheme);
        let degrade_note = match skin {
            Skin::Echo => None,
            Skin::Macos => None,
            Skin::Studio => None,
        };
        let egui_visuals = build_visuals(&tokens, scheme);
        Theme {
            skin,
            scheme,
            tokens,
            degrade_note,
            egui_visuals,
        }
    }

    pub fn t(&self) -> &Tokens {
        &self.tokens
    }

    /// 亮暗切换（保持当前皮肤）。
    pub fn with_scheme(&self, scheme: Scheme) -> Theme {
        Theme::from_scheme(self.skin, scheme)
    }
}

/// 把 token 映射到 egui 内置控件视觉，使保底控件与各皮肤保持同一配色。
pub fn build_visuals(t: &Tokens, scheme: Scheme) -> egui::Visuals {
    let mut v = match scheme {
        Scheme::Light => egui::Visuals::light(),
        Scheme::Dark => egui::Visuals::dark(),
    };
    let r2 = egui::Rounding::same(t.r(1));
    let r3 = egui::Rounding::same(t.r(2));
    let edge = egui::Stroke::new(1.0, t.line2);
    let edge_hover = egui::Stroke::new(1.0, t.btn_edge_hover);

    v.dark_mode = scheme == Scheme::Dark;
    v.override_text_color = Some(t.fg1);
    v.panel_fill = t.bg_app;
    v.window_fill = t.bg_raised;
    v.window_stroke = egui::Stroke::new(1.0, t.line1);
    v.window_rounding = egui::Rounding::same(t.r(4));
    v.extreme_bg_color = t.field_bg;
    v.faint_bg_color = t.bg_sunken;
    v.code_bg_color = t.bg_sunken;
    v.hyperlink_color = t.accent_ink;
    v.warn_fg_color = t.warn_ink;
    v.error_fg_color = t.danger_ink;
    v.selection.bg_fill = t.selection;
    v.selection.stroke = egui::Stroke::new(1.0, t.accent2);
    v.widgets.noninteractive.bg_fill = t.bg_surface;
    v.widgets.noninteractive.weak_bg_fill = t.bg_surface;
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, t.line1);
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, t.fg1);
    v.widgets.noninteractive.rounding = egui::Rounding::same(t.r(2));

    // 控件默认态用于 egui 内置控件兜底：按钮底/描边按皮肤 v3 槽（mac 推式白钮、studio 平面灰按钮）
    v.widgets.inactive.bg_fill = t.btn;
    v.widgets.inactive.weak_bg_fill = t.btn;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, t.btn_edge);
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, t.btn_fg);
    v.widgets.inactive.rounding = r2;
    v.widgets.inactive.expansion = 0.0;

    v.widgets.hovered.bg_fill = t.btn_hover;
    v.widgets.hovered.weak_bg_fill = t.btn_hover;
    v.widgets.hovered.bg_stroke = edge_hover;
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, t.fg1);
    v.widgets.hovered.rounding = r2;
    v.widgets.hovered.expansion = 0.0;

    v.widgets.active.bg_fill = t.btn_press;
    v.widgets.active.weak_bg_fill = t.btn_press;
    v.widgets.active.bg_stroke = edge_hover;
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0, t.fg1);
    v.widgets.active.rounding = r2;
    v.widgets.active.expansion = 0.0;

    v.widgets.open.bg_fill = t.hover;
    v.widgets.open.weak_bg_fill = t.hover;
    v.widgets.open.bg_stroke = edge_hover;
    v.widgets.open.fg_stroke = egui::Stroke::new(1.0, t.fg1);
    v.widgets.open.rounding = r3;
    v.widgets.open.expansion = 0.0;

    v.window_shadow = egui::epaint::Shadow {
        offset: egui::vec2(t.shadows[2].dx, t.shadows[2].dy),
        blur: t.shadows[2].blur,
        spread: 0.0,
        color: t.shadows[2].color,
    };
    v.popup_shadow = egui::epaint::Shadow {
        offset: egui::vec2(t.shadows[1].dx, t.shadows[1].dy),
        blur: t.shadows[1].blur,
        spread: 0.0,
        color: t.shadows[1].color,
    };
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::{contrast_ratio, Scheme, Skin};

    #[test]
    fn echo_values_match_baseline() {
        let t = crate::echo_tokens::echo_light();
        assert_eq!(t.top_h, 40.0);
        assert_eq!(t.rail_w, 50.0);
        assert_eq!(t.status_h, 24.0);
        assert_eq!(t.ctl_h, 26.0);
        assert_eq!(t.radius, [0.0, 2.0, 2.0, 2.0, 3.0]);
        assert_eq!(t.dur, [0.07, 0.12, 0.18]);
        assert_eq!(t.fs[0], 11.0);
        assert_eq!(t.bg_app, egui::Color32::from_rgb(0xf0, 0xf0, 0xf0));
        assert_eq!(t.fg1, egui::Color32::from_rgb(0x3b, 0x3b, 0x3b));
        assert_eq!(t.solid, egui::Color32::from_rgb(0x10, 0x78, 0xa1));
    }

    #[test]
    fn echo_dark_line_is_neutral() {
        let t = crate::echo_tokens::echo_dark();
        assert_eq!(t.line1, egui::Color32::from_rgb(0x4e, 0x4d, 0x52));
        assert_eq!(t.accent, egui::Color32::from_rgb(0x83, 0x52, 0xa4));
    }

    #[test]
    fn all_skins_build_and_have_min_font_size() {
        for skin in Skin::ALL {
            for scheme in [Scheme::Light, Scheme::Dark] {
                let th = Theme::from_scheme(skin, scheme);
                assert!(th.t().fs[0] >= 11.0, "{skin:?} 最小字号不得小于 11px");
                assert!(th.t().ctl_h >= 23.0);
                // 关键正文对比度 ≥ 4.5:1
                let c1 = contrast_ratio(th.t().fg1, th.t().bg_raised);
                assert!(c1 >= 4.5, "{skin:?}/{scheme:?} fg1 对 bg_raised 对比度 {c1:.2}");
            }
        }
    }

    #[test]
    fn solid_button_text_contrast_meets_aa() {
        for scheme in [Scheme::Light, Scheme::Dark] {
            let t = build_tokens(Skin::Echo, scheme);
            let c = contrast_ratio(t.fg_on_accent, t.solid);
            assert!(c >= 4.5, "echo {scheme:?} 实心按钮白字对比度 {c:.2}");
        }
    }

    #[test]
    fn studio_v3_shell_metrics_and_spectrum_accent() {
        let t = build_tokens(Skin::Studio, Scheme::Light);
        // v3：38px 紧凑顶栏 / 44px 深石墨图标轨 / 22px 状态栏 / 25px 控件 / 2px 圆角
        assert_eq!((t.top_h, t.rail_w, t.status_h, t.ctl_h), (38.0, 44.0, 22.0, 25.0));
        assert_eq!(t.radius, [2.0, 3.0, 4.0, 4.0, 6.0]);
        assert_eq!(t.accent, egui::Color32::from_rgb(0x3b, 0x63, 0xfb));
        // 深石墨图标轨亮暗主题一致
        assert_eq!(t.bg_rail, egui::Color32::from_rgb(0x1b, 0x1b, 0x1b));
        let td = build_tokens(Skin::Studio, Scheme::Dark);
        assert_eq!(td.accent, egui::Color32::from_rgb(0x3b, 0x63, 0xfb));
        assert_eq!(td.bg_rail, egui::Color32::from_rgb(0x18, 0x18, 0x18));
        let th = Theme::from_scheme(Skin::Studio, Scheme::Light);
        assert!(th.degrade_note.is_none(), "studio v3 外壳与组件覆盖已实现");
    }

    #[test]
    fn macos_v3_radius_and_accent() {
        let th = Theme::from_scheme(Skin::Macos, Scheme::Light);
        assert_eq!(th.t().radius, [4.0, 6.0, 6.0, 8.0, 12.0]);
        assert_eq!(th.t().top_h, 38.0);
        assert_eq!(th.t().rail_w, 50.0);
        assert_eq!(th.t().accent, egui::Color32::from_rgb(0x00, 0x6e, 0xe6));
        assert_eq!(th.t().switch_on, egui::Color32::from_rgb(0x34, 0xc7, 0x59));
        let dark = Theme::from_scheme(Skin::Macos, Scheme::Dark);
        assert_eq!(dark.t().switch_on, egui::Color32::from_rgb(0x30, 0xd1, 0x58));
        assert!(th.degrade_note.is_none());
    }
}
