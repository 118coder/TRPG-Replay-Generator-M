//! 自动生成：来自 frontend/js/command-zh.js、show-syntax.js 与效果目录（sync_from_web.py）。

pub const TAG_NAME: &[(&str, &str)] = &[
    ("cine", "光影卷"),
    ("compose", "演出模板"),
    ("interactive", "互动"),
    ("particle", "粒子"),
    ("fx", "特效"),
    ("camera", "镜头"),
    ("act", "立绘动作"),
    ("transition", "转场"),
    ("curtain", "幕布"),
    ("title", "标题"),
    ("video", "视频"),
    ("at", "定时"),
    ("perf", "演出段"),
    ("weather", "天气"),
    ("prop", "道具"),
    ("background", "背景"),
    ("animation", "立绘"),
    ("bubble", "气泡"),
    ("BGM", "背景音乐"),
    ("bgm", "背景音乐"),
    ("set", "设置"),
    ("table", "角色表"),
    ("move", "移动"),
    ("clear", "清空聊天窗"),
    ("hitpoint", "血量"),
    ("dice", "骰子"),
    ("wait", "等待"),
];

pub const METHOD_WORD: &[(&str, &str)] = &[
    ("replace", "直接替换"),
    ("delay", "延迟替换"),
    ("cross", "交叉溶解"),
    ("black", "黑场"),
    ("white", "白场"),
    ("push", "推入"),
    ("cover", "覆盖"),
    ("pass", "滑动"),
    ("leap", "跃入"),
    ("static", "静止"),
    ("circular", "环绕"),
    ("shake", "震动"),
    ("shake8", "震屏"),
    ("fade", "淡出"),
    ("slide", "滑出"),
    ("slidefade", "滑出淡出"),
    ("up", "向上"),
    ("down", "向下"),
    ("left", "向左"),
    ("right", "向右"),
    ("major", "大幅"),
    ("minor", "小幅"),
    ("entire", "全幅"),
    ("in", "入场"),
    ("out", "离场"),
    ("both", "进出"),
    ("all", "全部显示"),
    ("w2w", "逐字"),
    ("l2l", "逐行"),
    ("run", "滚动"),
    ("default", "默认"),
];

pub const COMMON_PARAM: &[(&str, &str)] = &[
    ("at", "开始时间"),
    ("hold", "持续帧数"),
    ("track", "轨道"),
    ("dur", "时长"),
    ("frames", "帧数"),
    ("bg", "后台播放"),
];

pub const MUSIC_WORD: &[(&str, &str)] = &[
    ("stop", "停止播放"),
];

pub const SETTING_NAME: &[(&str, &str)] = &[
    ("am_method_default", "默认立绘切换"),
    ("bb_method_default", "默认气泡切换"),
    ("bg_method_default", "默认背景切换"),
    ("tx_method_default", "默认文字效果"),
    ("speech_speed", "语速"),
    ("asterisk_pause", "句间停顿"),
    ("inline_method_apply", "行内效果对象"),
    ("method_protocol", "停用默认切换条件"),
    ("secondary_alpha", "非发言角色透明度"),
    ("secondary_brightness", "非发言角色亮度"),
    ("am_dur_default", "立绘切换时长"),
    ("bb_dur_default", "气泡切换时长"),
    ("bg_dur_default", "背景切换时长"),
    ("tx_dur_default", "文字效果时长"),
    ("formula", "动画曲线"),
    ("dialog_mode", "对话模式"),
    ("interactive_mode", "互动模式"),
    ("mirror_left", "左侧镜像"),
    ("mirror_right", "右侧镜像"),
    ("major_side", "主角侧"),
    ("host_char", "主角角色"),
    ("interactive_host", "互动主角"),
    ("weaken_type", "弱化方式"),
    ("interactive_weaken", "互动弱化"),
    ("weaken_rate", "弱化幅度"),
    ("portrait_in", "入场时长"),
    ("portrait_out", "退场时长"),
    ("portrait_dist", "入场距离"),
    ("interactive_exit_method_default", "默认互动退场"),
    ("seat_system", "同场席位制"),
    ("same_seat", "同场席位制"),
    ("interactive_seats", "同场席位制"),
    ("seat_layout", "站位阵型"),
    ("layout", "站位阵型"),
    ("interactive_layout", "站位阵型"),
];

/// 合成/补充效果条目：(id, group, name, timing, doc)
pub const SYNTHETIC_EFFECTS: &[(&str, &str, &str, &str, &str)] = &[
    ("weather.rain", "misc", "下雨", "persist", "天气天气状态"),
    ("weather.snow", "misc", "下雪", "persist", "天气天气状态"),
    ("weather.fog", "misc", "雾", "persist", "天气天气状态"),
    ("weather.mist", "misc", "薄雾", "persist", "天气天气状态"),
    ("weather.dust", "misc", "浮尘", "persist", "天气天气状态"),
    ("weather.ember", "misc", "余烬", "persist", "天气天气状态"),
    ("weather.clear", "misc", "清除天气", "instant", "恢复无天气"),
    ("prop.show", "misc", "显示道具", "instant", "显示工程里的 Prop 或立绘素材"),
    ("prop.clear", "misc", "清除道具", "instant", "清掉当前道具"),
];

/// 合成效果的参数表：(effect_id, param_key, name, type, default)
pub const SYNTHETIC_PARAMS: &[(&str, &str, &str, &str, &str)] = &[
    ("weather.rain", "amount", "强度", "float", "0.35"),
    ("weather.snow", "amount", "强度", "float", "0.35"),
    ("weather.fog", "amount", "强度", "float", "0.35"),
    ("weather.mist", "amount", "强度", "float", "0.35"),
    ("weather.dust", "amount", "强度", "float", "0.35"),
    ("weather.ember", "amount", "强度", "float", "0.35"),
    ("prop.show", "name", "名称", "text", ""),
    ("prop.show", "pos", "位置", "coords", ""),
];

pub fn lookup_zh(table: &'static [(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|&&(k, _)| k == key).map(|&(_, v)| v)
}
pub fn tag_name(key: &str) -> Option<&'static str> { lookup_zh(TAG_NAME, key) }
pub fn method_word(key: &str) -> Option<&'static str> { lookup_zh(METHOD_WORD, key) }
pub fn common_param(key: &str) -> Option<&'static str> { lookup_zh(COMMON_PARAM, key) }
