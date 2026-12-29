//! 氛围：一键套用的组合画面预设。

use super::*;

pub(super) fn defs() -> Vec<EffectDef> {
    let mut v: Vec<EffectDef> = vec![];
    let d = |v: &mut Vec<EffectDef>, x: EffectDef| v.push(x);

    // ---- 氛围（一键套用的组合画面） ----
    d(
        &mut v,
        mood("memory", "回忆", "泛黄柔光，边缘压暗，像隔着时间看过去"),
    );
    d(
        &mut v,
        mood("dream", "梦境", "过曝的柔光和轻雾，颜色淡淡的"),
    );
    d(&mut v, mood("tense", "紧张", "冷调、强暗角，带一点集中线"));
    d(&mut v, mood("horror", "恐怖", "脏旧胶片、重暗角、扫描线"));
    d(
        &mut v,
        mood("retro", "复古胶片", "颗粒划痕、泛黄、宽银幕黑边"),
    );
    d(
        &mut v,
        mood("cyber", "霓虹信号", "色差、扫描线和冷艳的高光"),
    );
    d(
        &mut v,
        mood("sanloss", "掉SAN", "强色差、扫描干扰与阴森暗角，表现精神受创"),
    );
    d(
        &mut v,
        mood("crimson", "绯红战意", "暖红高反差、集中线与重暗角，拉满战斗张力"),
    );
    d(
        &mut v,
        mood("celestial", "圣洁微光", "柔和泛光与斜射丁达尔光束，适合神迹与告白"),
    );
    d(
        &mut v,
        mood("abyss", "深海寒渊", "冷暗低饱和、轻微柔焦与压迫暗角"),
    );
    d(
        &mut v,
        mood("sunset", "落日余晖", "暖金余晖泛光、斜射日光与轻柔暗角，适合黄昏告别"),
    );
    d(
        &mut v,
        mood("moonlit", "月色清辉", "清冷月蓝雾霭与柔光，适合夜谈、神社与独白"),
    );
    d(
        &mut v,
        mood("toxic", "瘴气毒雾", "阴森毒雾柔焦、胶片颗粒、色差与重暗角，适合瘟疫密室"),
    );
    d(
        &mut v,
        mood("nostalgia", "琥珀旧梦", "深暖琥珀泛光、胶片颗粒与宽银幕黑边，适合长篇回忆"),
    );
    d(
        &mut v,
        mood("cyberpunk", "赛博霓虹", "强色差、密集扫描线与迷离高光，适合都市潜入与黑客"),
    );
    d(
        &mut v,
        mood("winter", "凛冬寒霜", "冰冷雪白低饱和柔光与微弱暗角，适合雪夜独行"),
    );
    d(
        &mut v,
        mood("golden", "黄金时刻", "饱满暖金斜光与柔焦泛光，适合凯旋、重逢与告白"),
    );
    d(
        &mut v,
        mood("horror_bw", "默片惊魂", "高反差黑白胶片颗粒划痕与重度暗角，适合老式怪谈"),
    );
    v
}
