//! 三套皮肤 token 构建：echo 亮/暗全量；macos / studio 做「配色+圆角+外壳尺寸」降级并标注。

use crate::tokens::{alpha, hex, hex_a, mix, Scheme, Shadow, Skin, Tokens};

/// echo 亮色（1222 第十八轮重定后新值；来源 frontend/skins/echo/tokens.css）。
pub fn echo_light() -> Tokens {
    let accent = hex(0x158cba);
    let raised = hex(0xffffff);
    let ok = hex(0x1d7021);
    let warn = hex(0xff851b);
    let danger = hex(0xff4136);
    let info = hex(0x158cba);
    Tokens {
        bg_app: hex(0xf0f0f0),
        bg_surface: hex(0xf0f0f0),
        bg_sunken: hex(0xe6e6e6),
        bg_raised: raised,
        bg_rail: hex(0x555555),
        fg_rail: hex(0xf5f5f5),
        fg_rail_active: hex(0xffffff),
        rail_hover: hex_a(0xffffff, 0x24),
        rail_active_bg: hex(0x434343),
        bg_inverse: hex(0x333333),
        fg_inverse: hex(0xeeeeee),
        home_bg: hex(0xf4f4f4),
        home_sheet: hex(0xffffff),
        home_tile: hex(0xe6e6e6),
        home_tile_hover: hex(0xdcdcdc),
        home_fg: hex(0x444444),
        grid_bg: hex(0xe9e9e9),

        fg1: hex(0x3b3b3b),
        fg2: hex(0x555555),
        fg3: hex(0x606060),
        fg_disabled: hex(0x919191),
        fg_on_accent: hex(0xffffff),

        accent,
        accent_hover: hex(0x11769d),
        accent_press: hex(0x0e5f80),
        accent_ink: hex(0x0e5f80),
        accent_soft: hex(0xe2f2f8),
        accent_line: alpha(accent, 46.0),
        accent2: hex(0x5555cc),

        ok,
        ok_soft: mix(ok, raised, 12.0),
        ok_ink: ok,
        warn,
        warn_soft: mix(warn, raised, 14.0),
        warn_ink: hex(0x8f4700),
        danger,
        danger_soft: mix(danger, raised, 10.0),
        danger_ink: hex(0xc60000),
        info,
        info_soft: mix(info, raised, 12.0),
        info_ink: hex(0x0e5f80),

        solid: hex(0x1078a1),
        solid_hover: hex(0x0d688c),
        solid_press: hex(0x0b5877),
        danger_solid: hex(0xcc0000),
        danger_solid_hover: hex(0xa80000),
        danger_solid_press: hex(0x8c0000),
        btn: hex(0xf0f0f0),
        btn_fg: hex(0x3b3b3b),
        btn_edge: hex(0xced4da),
        btn_edge_hover: hex(0x8d969f),
        btn_hover: hex(0xe5e5e5),
        btn_press: hex(0xd8d8d8),
        outline: hex(0x919191),

        line1: hex(0xced4da),
        line2: hex(0xbfc6cd),
        hover: hex(0xe5e5e5),
        press: hex(0xd8d8d8),
        selected: hex(0xe5e5e5),
        focus: alpha(accent, 45.0),
        selection: alpha(accent, 22.0),
        scrim: hex_a(0x000000, 0x59),

        tip_bg: hex(0x444444),
        tip_fg: hex(0xffffff),
        playhead: hex(0xff4136),
        wave: accent,

        kind: [
            hex(0x729acc),
            hex(0xa690e0),
            hex(0xe60074),
            hex(0xeda63b),
            hex(0x51b858),
            hex(0x970097),
            hex(0x008080),
            hex(0x29d698),
            hex(0x2fbfde),
            hex(0xe2e264),
            hex(0xf76fa4),
            hex(0xbfbfbf),
        ],

        radius: [0.0, 2.0, 2.0, 2.0, 3.0],
        space: [2.0, 4.0, 6.0, 8.0, 12.0, 16.0],
        fs: [11.0, 12.0, 13.0, 14.0, 18.0, 24.0],
        lh_tight: 1.25,
        lh: 1.45,
        dur: [0.07, 0.12, 0.18],
        shadows: [
            Shadow::NONE,
            Shadow {
                dx: 0.0,
                dy: 2.0,
                blur: 8.0,
                color: hex_a(0x000000, 0x24),
            },
            Shadow {
                dx: 0.0,
                dy: 6.0,
                blur: 20.0,
                color: hex_a(0x000000, 0x33),
            },
        ],

        top_h: 40.0,
        rail_w: 50.0,
        status_h: 24.0,
        bar_h: 32.0,
        bar_h_lg: 40.0,
        ctl_h: 26.0,
        ctl_h_sm: 23.0,
        ctl_h_lg: 30.0,
    }
}

/// echo 暗色（来源 tokens.css `:root[data-theme="dark"]`）。
pub fn echo_dark() -> Tokens {
    let accent = hex(0x8352a4);
    let base = hex(0x262626);
    let ok = mix(hex(0x51b858), hex(0xffffff), 80.0);
    let warn = hex(0x5171b0);
    let danger = hex(0xc02828);
    let mut t = echo_light();
    t.bg_app = hex(0x333333);
    t.bg_surface = hex(0x3e3d40);
    t.bg_sunken = base;
    t.bg_raised = hex(0x333333);
    t.bg_rail = hex(0x252426);
    t.fg_rail = hex(0xe0e0e0);
    t.fg_rail_active = hex(0xffffff);
    t.rail_hover = hex_a(0xffffff, 0x1f);
    t.rail_active_bg = hex(0x3b393e);
    t.bg_inverse = hex(0x1a1a1a);
    t.fg_inverse = hex(0xeeeeee);
    t.home_bg = base;
    t.home_sheet = hex(0x333333);
    t.home_tile = hex(0x3e3d40);
    t.home_tile_hover = hex(0x4a484e);
    t.home_fg = hex(0xeeeeee);
    t.grid_bg = hex(0x2b2a2d);

    t.fg1 = hex(0xeeeeee);
    t.fg2 = hex(0xcccccc);
    t.fg3 = hex(0xaaaaaa);
    t.fg_disabled = hex(0x737980);
    t.fg_on_accent = hex(0xffffff);

    t.accent = accent;
    t.accent_hover = hex(0x9663b8);
    t.accent_press = hex(0xad6cd9);
    t.accent_ink = hex(0xd4a6f2);
    t.accent_soft = mix(accent, base, 18.0);
    t.accent_line = alpha(accent, 48.0);
    t.accent2 = hex(0xaaaaff);

    t.ok = ok;
    t.ok_soft = mix(ok, base, 14.0);
    t.ok_ink = ok;
    t.warn = warn;
    t.warn_soft = mix(warn, base, 18.0);
    t.warn_ink = hex(0x9ab6eb);
    t.danger = danger;
    t.danger_soft = mix(danger, base, 20.0);
    t.danger_ink = hex(0xff8a8a);
    t.info = accent;
    t.info_soft = t.accent_soft;
    t.info_ink = t.accent_ink;

    t.solid = hex(0x8352a4);
    t.solid_hover = hex(0x734592);
    t.solid_press = hex(0x63397f);
    t.danger_solid = hex(0xc02828);
    t.danger_solid_hover = hex(0xa62020);
    t.danger_solid_press = hex(0x8d1a1a);
    t.btn = hex(0x3e3d40);
    t.btn_fg = hex(0xeeeeee);
    t.btn_edge = hex(0x686b70);
    t.btn_edge_hover = hex(0x9aa0a6);
    t.btn_hover = hex(0x2b4155);
    t.btn_press = hex(0x355068);
    t.outline = hex(0x737980);

    t.line1 = hex(0x4e4d52);
    t.line2 = hex(0x737980);
    t.hover = hex(0x2b4155);
    t.press = hex(0x355068);
    t.selected = hex(0x2b4155);
    t.focus = alpha(hex(0xad6cd9), 60.0);
    t.selection = alpha(hex(0xad6cd9), 35.0);
    t.scrim = hex_a(0x000000, 0x73);

    t.tip_bg = hex(0x222222);
    t.tip_fg = hex(0xffffff);
    t.playhead = hex(0xff4136);
    t.wave = accent;

    t.shadows[1] = Shadow {
        dx: 0.0,
        dy: 2.0,
        blur: 8.0,
        color: hex_a(0x000000, 0x55),
    };
    t.shadows[2] = Shadow {
        dx: 0.0,
        dy: 6.0,
        blur: 20.0,
        color: hex_a(0x000000, 0x80),
    };
    t
}

/// macos：仅配色 + 圆角降级（不承诺毛玻璃/布局覆盖）。
pub fn macos(scheme: Scheme) -> Tokens {
    let mut t = match scheme {
        Scheme::Light => echo_light(),
        Scheme::Dark => echo_dark(),
    };
    t.radius = [5.0, 7.0, 9.0, 13.0, 18.0];
    match scheme {
        Scheme::Light => {
            t.bg_app = hex(0xf2f2f6);
            t.bg_surface = hex(0xffffff);
            t.bg_sunken = hex(0xe9e9ef);
            t.bg_raised = hex(0xffffff);
            t.bg_rail = hex(0xe7e8ee);
            t.fg_rail = hex(0x1d1d1f);
            t.fg_rail_active = hex(0xffffff);
            t.rail_hover = hex_a(0x000000, 0x10);
            t.rail_active_bg = hex(0x0064d2);
            t.bg_inverse = hex(0x1d1d1f);
            t.fg_inverse = hex(0xf5f5f7);
            t.home_bg = hex(0xf2f2f6);
            t.home_sheet = hex(0xffffff);
            t.home_tile = hex(0xe9e9ef);
            t.home_tile_hover = hex(0xdedee6);
            t.home_fg = hex(0x1d1d1f);
            t.grid_bg = hex(0xececf2);
            t.fg1 = hex(0x1d1d1f);
            t.fg2 = hex(0x48484d);
            t.fg3 = hex(0x636369);
            t.fg_disabled = hex(0x9a9aa1);
            t.accent = hex(0x0064d2);
            t.accent_hover = hex(0x0055b8);
            t.accent_press = hex(0x004499);
            t.accent_ink = hex(0x0050ad);
            t.solid = hex(0x0064d2);
            t.solid_hover = hex(0x0055b8);
            t.solid_press = hex(0x004499);
            t.line1 = hex(0xdcdce2);
            t.line2 = hex(0xc6c6cf);
            t.playhead = hex(0xff3b30);
        }
        Scheme::Dark => {
            t.bg_app = hex(0x151518);
            t.bg_surface = hex(0x222226);
            t.bg_sunken = hex(0x19191d);
            t.bg_raised = hex(0x2b2b30);
            t.bg_rail = hex(0x1c1c20);
            t.fg_rail = hex(0xd1d1d6);
            t.fg_rail_active = hex(0xffffff);
            t.rail_hover = hex_a(0xffffff, 0x14);
            t.rail_active_bg = hex(0x0064d2);
            t.home_bg = hex(0x151518);
            t.home_sheet = hex(0x222226);
            t.home_tile = hex(0x2b2b30);
            t.home_tile_hover = hex(0x35353b);
            t.home_fg = hex(0xf5f5f7);
            t.grid_bg = hex(0x19191d);
            t.fg1 = hex(0xf5f5f7);
            t.fg2 = hex(0xd1d1d6);
            t.fg3 = hex(0xa8a8b0);
            t.accent = hex(0x0064d2);
            t.accent_hover = hex(0x0a74e6);
            t.accent_press = hex(0x004ea8);
            t.accent_ink = hex(0x4da3ff);
            t.solid = hex(0x0064d2);
            t.solid_hover = hex(0x0a74e6);
            t.solid_press = hex(0x004ea8);
            t.line1 = hex(0x3a3a40);
            t.line2 = hex(0x4a4a52);
            t.playhead = hex(0xff453a);
        }
    }
    t
}

/// studio：配色 + 圆角 + 外壳尺寸降级（layout 覆盖未实现，界面须标注）。
pub fn studio(scheme: Scheme) -> Tokens {
    let mut t = match scheme {
        Scheme::Light => echo_light(),
        Scheme::Dark => echo_dark(),
    };
    t.top_h = 48.0;
    t.status_h = 25.0;
    t.rail_w = 48.0;
    t.bar_h = 34.0;
    t.bar_h_lg = 42.0;
    t.ctl_h = 28.0;
    t.ctl_h_sm = 24.0;
    t.ctl_h_lg = 32.0;
    t.radius = [1.0, 2.0, 2.0, 3.0, 4.0];
    match scheme {
        Scheme::Light => {
            t.bg_app = hex(0xd4d4d4);
            t.bg_surface = hex(0xe9e9e9);
            t.bg_sunken = hex(0xdedede);
            t.bg_raised = hex(0xf4f4f4);
            t.bg_rail = hex(0xd8d8d8);
            t.fg_rail = hex(0x1f1f1f);
            t.fg_rail_active = hex(0xffffff);
            t.rail_active_bg = hex(0x1473e6);
            t.fg1 = hex(0x1f1f1f);
            t.fg2 = hex(0x3d3d3d);
            t.fg3 = hex(0x5a5a5a);
            t.accent = hex(0x1473e6);
            t.accent_hover = hex(0x0d66d0);
            t.accent_press = hex(0x0b58b8);
            t.accent_ink = hex(0x0a55b0);
            t.accent_soft = hex(0xd3e4fb);
            t.accent_line = hex(0x6fa8ee);
            t.solid = hex(0x1473e6);
            t.solid_hover = hex(0x0d66d0);
            t.solid_press = hex(0x0b58b8);
            t.line1 = hex(0xc2c2c2);
            t.line2 = hex(0xa9a9a9);
            t.playhead = hex(0xd7373f);
            t.home_bg = hex(0xe9e9e9);
            t.home_sheet = hex(0xf4f4f4);
            t.home_tile = hex(0xdedede);
            t.home_tile_hover = hex(0xd0d0d0);
            t.home_fg = hex(0x1f1f1f);
        }
        Scheme::Dark => {
            t.bg_app = hex(0x0c0c0c);
            t.bg_surface = hex(0x232323);
            t.bg_sunken = hex(0x1b1b1b);
            t.bg_raised = hex(0x2e2e2e);
            t.bg_rail = hex(0x1b1b1b);
            t.fg_rail = hex(0xc4c4c4);
            t.fg_rail_active = hex(0xffffff);
            t.fg1 = hex(0xe6e6e6);
            t.fg2 = hex(0xc4c4c4);
            t.fg3 = hex(0x9a9a9a);
            t.accent = hex(0x1473e6);
            t.accent_hover = hex(0x2680eb);
            t.accent_press = hex(0x0d66d0);
            t.accent_ink = hex(0x9cc8ff);
            t.accent_soft = hex(0x1a3350);
            t.accent_line = hex(0x3d79bd);
            t.solid = hex(0x1473e6);
            t.solid_hover = hex(0x2680eb);
            t.solid_press = hex(0x0d66d0);
            t.line1 = hex(0x383838);
            t.line2 = hex(0x4a4a4a);
            t.playhead = hex(0xff6068);
            t.home_bg = hex(0x1b1b1b);
            t.home_sheet = hex(0x232323);
            t.home_tile = hex(0x2e2e2e);
            t.home_tile_hover = hex(0x3a3a3a);
            t.home_fg = hex(0xe6e6e6);
        }
    }
    t
}

pub fn build_tokens(skin: Skin, scheme: Scheme) -> Tokens {
    match (skin, scheme) {
        (Skin::Echo, Scheme::Light) => echo_light(),
        (Skin::Echo, Scheme::Dark) => echo_dark(),
        (Skin::Macos, s) => macos(s),
        (Skin::Studio, s) => studio(s),
    }
}
