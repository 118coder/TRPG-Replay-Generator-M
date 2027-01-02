//! AVG 插入菜单数据（8 大分类 · 46 项）与页签栏「转场 / 短片 / 遮幅」真实插入逻辑。
//! 所有 `text` 均为内核真实支持、经 `/api/compile` 验证零错误的英文 RGL 语法（卡片显示经 `showzh` 自动转中文）。

pub struct InsertItem {
    pub name: &'static str,
    pub hint: &'static str,
    pub text: &'static str,
}

pub struct InsertCat {
    pub name: &'static str,
    pub items: &'static [InsertItem],
}

pub const INSERT_CATS: &[InsertCat] = &[
    InsertCat { name: "台词与角色", items: &[
        InsertItem { name: "对白", hint: "角色台词；{音效} 写在句尾", text: "[%SP%]:在这里写台词。" },
        InsertItem { name: "旁白", hint: "无角色的叙述（KP）", text: "[KP]:在这里写旁白。" },
        InsertItem { name: "多角色同屏", hint: "两名角色同框发言", text: "[%SP%,%SP2%]:我们一起进屋。" },
        InsertItem { name: "带差分台词", hint: "指定立绘差分（角色.差分）", text: "[%SP%.生气]:别碰那扇门。" },
        InsertItem { name: "音效台词", hint: "句尾附 {音效;延迟帧}", text: "[KP]:门轴发出一声轻响。{%SFX%;6}" },
    ] },
    InsertCat { name: "场景与画面", items: &[
        InsertItem { name: "切换背景", hint: "24 帧叠化切换背景", text: "<background><cross=24>:%BG%" },
        InsertItem { name: "放置立绘", hint: "放置常驻立绘到舞台", text: "<animation><cross=10>:%ANIM%" },
        InsertItem { name: "放置气泡", hint: "弹出气泡文本框", text: "<bubble>:%BUBBLE%(\"\",\"旧宅门口\")" },
        InsertItem { name: "切镜/清场", hint: "清空当前聊天窗内容", text: "<clear>:聊天窗" },
        InsertItem { name: "全屏文字标题", hint: "全屏文字标题演出", text: "<fx:text.title>:time=(0,90),text=第一幕 · 抵达" },
    ] },
    InsertCat { name: "演出与镜头", items: &[
        InsertItem { name: "推镜", hint: "30 帧镜头推近", text: "<fx:camera.push>:time=(0,30),amount=(1.2,1.2)" },
        InsertItem { name: "拉镜", hint: "30 帧镜头拉远", text: "<fx:camera.zoomout>:time=(0,30),amount=(0.85,0.85)" },
        InsertItem { name: "摇镜", hint: "镜头横向平移", text: "<fx:camera.pan>:time=(0,45),x=(0,60)" },
        InsertItem { name: "震屏", hint: "冲击/重击震屏", text: "<fx:fx.shake>:time=(0,24),strength=(16,16)" },
        InsertItem { name: "闪白", hint: "回忆切入、雷光闪白", text: "<fx:fx.flash>:time=(0,24),amount=(0.9,0.9)" },
        InsertItem { name: "暗角", hint: "画面四周压暗暗角", text: "<fx:fx.vignette>:amount=(0.45,0.45)" },
        InsertItem { name: "老电影", hint: "老电影胶片颗粒滤镜", text: "<fx:fx.film>:amount=(0.6,0.6)" },
        InsertItem { name: "转场叠化", hint: "转场叠化过渡", text: "<fx:trans.dissolve>:time=(0,24)" },
    ] },
    InsertCat { name: "天气与氛围", items: &[
        InsertItem { name: "下雨", hint: "持续下雨，用清除天气结束", text: "<fx:weather.rain>:amount=(0.35,0.35)" },
        InsertItem { name: "下雪", hint: "持续下雪", text: "<fx:weather.snow>:amount=(0.35,0.35)" },
        InsertItem { name: "雾", hint: "浓雾氛围", text: "<fx:weather.fog>:amount=(0.35,0.35)" },
        InsertItem { name: "浮尘", hint: "空气浮尘颗粒", text: "<fx:weather.dust>:amount=(0.35,0.35)" },
        InsertItem { name: "清除天气", hint: "恢复无天气状态", text: "<fx:weather.clear>:" },
        InsertItem { name: "光影滤镜", hint: "暖色光影滤镜", text: "<fx:fx.grade>:grade=warm" },
    ] },
    InsertCat { name: "声音与音乐", items: &[
        InsertItem { name: "背景音乐 BGM", hint: "播放背景音乐", text: "<BGM>:%BGM%" },
        InsertItem { name: "停止音乐", hint: "停止当前背景音乐", text: "<BGM>:stop" },
        InsertItem { name: "音效", hint: "叠加一次音效播放", text: "<fx:layer.audio>:time=(0,60),src=%SFX%" },
        InsertItem { name: "配音延迟", hint: "音乐淡入与停顿留白（配音延迟可用句尾 {音效;帧}）", text: "<fx:fx.bgm.fade>:time=(0,45),mode=in" },
    ] },
    InsertCat { name: "逻辑与流程", items: &[
        InsertItem { name: "条件分支 if", hint: "内核按剧本顺序线性推进，分支以注释标记分段（配合编号跳转）", text: "# 分支：若满足条件，走右侧台词" },
        InsertItem { name: "变量设置 set", hint: "设置语速等全局参数", text: "<set:speech_speed>:220" },
        InsertItem { name: "等待 wait", hint: "停顿 30 帧（1 秒）", text: "<wait>:30" },
        InsertItem { name: "跳转标签", hint: "用 <at> 定时排程到指定帧区间", text: "<at>:time=(0,30),track=1" },
        InsertItem { name: "骰子检定", hint: "名称、面数、目标、出目", text: "<dice>:(侦查,100,50,17)" },
        InsertItem { name: "血量变化", hint: "角色、上限、起点、终点", text: "<hitpoint>:(%SP%,10,10,7)" },
    ] },
    InsertCat { name: "互动与分支", items: &[
        InsertItem { name: "互动选择", hint: "开启角色轮流发言互动", text: "<interactive:turn>:on" },
        InsertItem { name: "立绘动作", hint: "当前说话角色点头动作", text: "<fx:act.nod>:time=(0,24),strength=(1,1)" },
        InsertItem { name: "双人交替", hint: "双人交替发言与弱化设置", text: "<interactive:turn:settings>:weaken=dim,back=45,down=30" },
        InsertItem { name: "主角模式", hint: "主角常驻、配角交替", text: "<interactive:host>:host=%SP%,major=left,weaken=blur" },
        InsertItem { name: "互动退出", hint: "立绘滑出并退出互动模式", text: "<interactive:clear>:" },
    ] },
    InsertCat { name: "演出与模板", items: &[
        InsertItem { name: "演出模板 compose", hint: "插入演出模板组合", text: "<compose>:name=新模板,time=(0,90),data={\"版本\":2,\"帧率\":30,\"图层\":[]}" },
        InsertItem { name: "演出段 at", hint: "并行演出段起止标记", text: "<perf>:start,name=新演出\n<wait>:30\n<perf>:end" },
        InsertItem { name: "自由编排 perf", hint: "轨道 1 并行闪白编排", text: "<at>:time=(0,60),track=1\n<fx:fx.flash>:time=(0,24)" },
        InsertItem { name: "幕布 curtain", hint: "黑场幕布合上", text: "<fx:curtain.close>:time=(0,24),mode=full" },
        InsertItem { name: "视频 video", hint: "整屏播放内置短片", text: "<fx:video.play>:time=(0,150),src=@builtin/impact.webm" },
        InsertItem { name: "加备注", hint: "仅作者可见的备注", text: "# 备注：在这里记录导演说明" },
        InsertItem { name: "分段标记", hint: "新起一个 AVG 片段", text: "# mw-fragment 新片段" },
    ] },
];

pub fn total_items() -> usize {
    INSERT_CATS.iter().map(|c| c.items.len()).sum()
}

use mw_ui_core::state::AppState;

/// 从工程 media 文本里解析指定类型（如 Background / BGM / Animation / Audio / Bubble）的素材名列表。
pub fn media_by_kind(st: &AppState, kind: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let media = st.doc_raw.as_ref().and_then(|d| d.get("media")).and_then(|v| v.as_str()).unwrap_or("");
    for line in media.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some((lhs, rhs)) = t.split_once('=') {
            if rhs.trim_start().starts_with(&format!("{}(", kind)) {
                let name = lhs.trim().to_string();
                if !name.is_empty() && !out.contains(&name) {
                    out.push(name);
                }
            }
        }
    }
    out
}

fn unique_char_names(st: &AppState) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(s) = st.summary.get("characters").and_then(|v| v.as_array()) {
        for c in s {
            if let Some(n) = c.get("name").and_then(|v| v.as_str()) {
                let n = n.trim();
                if !n.is_empty() && !out.iter().any(|x| x == n) {
                    out.push(n.to_string());
                }
            }
        }
    }
    if let Some(chs) = st.doc_raw.as_ref().and_then(|d| d.get("chars")).and_then(|v| v.as_str()) {
        for line in chs.lines().skip(1) {
            let n = line.split('\t').next().unwrap_or("").trim();
            if !n.is_empty() && !out.iter().any(|x| x == n) {
                out.push(n.to_string());
            }
        }
    }
    if out.is_empty() {
        out.push("小白".into());
    }
    out
}

fn recent_speakers(st: &AppState, before_line1: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let lines: Vec<&str> = st.rgl.split('\n').collect();
    for i in (0..before_line1.min(lines.len())).rev() {
        let t = lines[i].trim();
        if let Some(rest) = t.strip_prefix('[') {
            if let Some(end) = rest.find(']') {
                let first = rest[..end].split(',').next().unwrap_or("").trim();
                let name = first.split('.').next().unwrap_or(first).trim();
                if !name.is_empty() && name != "KP" && name != "旁白" && !out.iter().any(|x| x == name) {
                    out.push(name.to_string());
                }
            }
        }
    }
    out
}

/// 把插入模板里的 `%SP%` 等占位符替换为当前工程可用的角色与素材名。
pub fn expand_template(st: &AppState, after_line1: usize, template: &str) -> String {
    let chars = unique_char_names(st);
    let rec = recent_speakers(st, after_line1);
    let sp1 = rec.first().or_else(|| chars.first()).cloned().unwrap_or_else(|| "小白".into());
    let sp2 = chars.iter().find(|n| **n != sp1).cloned().unwrap_or_else(|| sp1.clone());
    let pick = |v: Vec<String>, def: &str| v.into_iter().next().unwrap_or_else(|| def.to_string());
    let bg = pick(media_by_kind(st, "Background"), "black");
    let bgm = pick(media_by_kind(st, "BGM"), "stop");
    let anim = pick(media_by_kind(st, "Animation"), "NA");
    let bubble = pick(media_by_kind(st, "Bubble"), "NA");
    let sfx = pick(media_by_kind(st, "Audio"), "");
    let sfx_line = if sfx.is_empty() {
        template_line_without_sfx(template)
    } else {
        template.to_string()
    };
    sfx_line
        .replace("%SP2%", &sp2)
        .replace("%SP%", &sp1)
        .replace("%SFX%", &sfx)
        .replace("%BGM%", &bgm)
        .replace("%ANIM%", &anim)
        .replace("%BUBBLE%", &bubble)
        .replace("%BG%", &bg)
}

fn template_line_without_sfx(t: &str) -> String {
    t.replace("{%SFX%;6}", "")
}

/// 在第 `after_line1` 行（1-based）之后插入 `text`（可多行），写回并立即重新编译、选中插入块首行。
/// 返回插入内容第一行的 1-based 行号。
pub fn insert_after(st: &mut AppState, after_line1: usize, text: &str, label: &str) -> usize {
    let mut lines: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
    if lines.len() == 1 && lines[0].is_empty() {
        lines.clear();
    }
    let idx = after_line1.min(lines.len());
    let new_rows: Vec<String> = text.split('\n').map(str::to_string).collect();
    let new_line1 = idx + 1;
    for (off, r) in new_rows.into_iter().enumerate() {
        lines.insert(idx + off, r);
    }
    st.set_script(lines.join("\n"), label, true);
    st.selection_line = (new_line1 - 1).min(st.line_count().saturating_sub(1));
    st.compile_now();
    new_line1
}

/// 替换 1-based `line` 行文本并立即重新编译。
pub fn replace_line(st: &mut AppState, line: usize, new_raw: &str, label: &str) -> bool {
    if line == 0 {
        return false;
    }
    let mut lines: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
    if line > lines.len() || lines[line - 1] == new_raw {
        return false;
    }
    lines[line - 1] = new_raw.to_string();
    st.set_script(lines.join("\n"), label, true);
    st.compile_now();
    true
}

/// 交换上下两条卡片行（1-based），返回被移动行的新行号（未移动返回 None）。
pub fn move_block_lines(st: &mut AppState, cur_line: usize, target_line: usize) -> Option<usize> {
    if cur_line == 0 || target_line == 0 || cur_line == target_line {
        return None;
    }
    let mut lines: Vec<String> = st.rgl.split('\n').map(str::to_string).collect();
    if cur_line > lines.len() || target_line > lines.len() {
        return None;
    }
    lines.swap(cur_line - 1, target_line - 1);
    st.set_script(lines.join("\n"), "移动卡片", true);
    st.selection_line = target_line - 1;
    st.compile_now();
    Some(target_line)
}
