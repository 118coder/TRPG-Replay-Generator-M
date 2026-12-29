//! 幕布：黑场、眼帘与舞台幕的开合。

use super::*;

pub(super) fn defs() -> Vec<EffectDef> {
    let mut v: Vec<EffectDef> = vec![];
    let d = |v: &mut Vec<EffectDef>, x: EffectDef| v.push(x);

    // ---- 幕布 ----
    let curtain = |kind: &str, name: &str, doc: &str, default_dur: u32, extra: Vec<ParamDef>| {
        let mut m = vec![
            pe(
                "mode",
                "方式",
                MODES,
                if kind == "blink" { "eye" } else { "full" },
                "幕布从哪个方向合过来",
            ),
            color("颜色", "#000000", "幕布的颜色"),
        ];
        m.push(dur(default_dur));
        if kind == "blink" {
            m.push(p("soft", "柔边（像素）", "float", 0.0, 200.0, 1.0, "0", "眼帘边缘的模糊过渡，0 = 自动"));
        }
        def(
            &format!("curtain.{}", kind),
            "curtain",
            "curtain",
            kind,
            name,
            doc,
            "timed",
            default_dur,
            m,
            extra,
        )
    };
    d(
        &mut v,
        curtain(
            "close",
            "幕布合上",
            "画面被遮住，一直停到幕布打开",
            24,
            vec![p(
                "size",
                "黑边",
                "int",
                0.0,
                400.0,
                2.0,
                "0",
                "以后打开时在边上留多少黑边",
            )],
        ),
    );
    d(
        &mut v,
        curtain("open", "幕布打开", "遮着的幕布拉开，画面回来", 24, vec![]),
    );
    d(
        &mut v,
        curtain(
            "closeopen",
            "合上再打开",
            "幕布合上、停一下、再打开——换场最常用",
            24,
            vec![p(
                "hold",
                "停留",
                "int",
                0.0,
                600.0,
                1.0,
                "12",
                "合着不动多久（帧）",
            )],
        ),
    );
    d(
        &mut v,
        curtain(
            "blink",
            "眨眼",
            "像眨眼一样闭一下再睁开，表示回神、切换意识",
            8,
            vec![p(
                "hold",
                "停留",
                "int",
                0.0,
                300.0,
                1.0,
                "6",
                "闭着不动多久（帧）",
            )],
        ),
    );
    let preset_curtain = |kind: &str, name: &str, doc: &str, default_mode: &str, default_col: &str, default_dur: u32, extra: Vec<ParamDef>| {
        let m = vec![
            pe("mode", "方式", MODES, default_mode, "幕布从哪个方向合过来"),
            color("颜色", default_col, "幕布的颜色"),
            dur(default_dur),
        ];
        def(&format!("curtain.{}", kind), "curtain", "curtain", kind, name, doc, "timed", default_dur, m, extra)
    };
    d(
        &mut v,
        preset_curtain("iris_close", "圆孔闭幕", "电影式圆形光孔收束至中央黑场，适合章回落幕", "iris", "#000000", 28, vec![]),
    );
    d(
        &mut v,
        preset_curtain("diamond_close", "菱形闭幕", "锐利菱形光窗向中心收拢闭幕，适合戏剧定格", "diamond", "#08090f", 24, vec![]),
    );
    d(
        &mut v,
        preset_curtain(
            "shutter_snap",
            "快门合拍",
            "八瓣机械快门旋转闭合再开启，适合取证拍照与记忆定格",
            "shutter",
            "#0b0d14",
            10,
            vec![p("hold", "停留", "int", 0.0, 180.0, 1.0, "4", "合着不动多久（帧）")],
        ),
    );
    d(
        &mut v,
        preset_curtain("velvet_drop", "剧场帷幕", "带褶皱与金边镶饰的红绒舞台帷幕自两侧合拢", "velvet", "#5e1224", 36, vec![]),
    );
    d(
        &mut v,
        preset_curtain("split_diag", "斜裂闭幕", "利落对角刀锋切幕向中心合拢，适合悬疑切镜", "diag", "#0a0c12", 22, vec![]),
    );
    d(
        &mut v,
        preset_curtain("blinds_shut", "百叶闭合", "十道横向百叶窗帘同步翻转闭合，适合侦探与审讯", "blinds", "#0d1016", 26, vec![]),
    );
    d(
        &mut v,
        preset_curtain("barn_door", "双扉推合", "带柔光边缘缝隙的电影双扉推门闭幕", "barndoor", "#08090e", 28, vec![]),
    );
    d(
        &mut v,
        preset_curtain("heart_iris", "心形闭幕", "复古动画风格心形光孔收束闭幕，适合浪漫与喜剧结尾", "heart", "#180a14", 30, vec![]),
    );
    v
}
