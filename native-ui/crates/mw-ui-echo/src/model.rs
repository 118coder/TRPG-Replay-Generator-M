//! 回声普通工作台的数据模型：解析工程文档里的 `media` 文本与 `chars` TSV。
//! 只做纯解析，不涉及绘制与状态。

use egui::Color32;

/// 一条媒体定义（`名称 = 类型(参数…)`）。
#[derive(Clone, Debug, Default)]
pub struct MediaItem {
    pub name: String,
    pub kind: String,
    pub args: Vec<(String, String)>,
}

impl MediaItem {
    pub fn arg(&self, key: &str) -> Option<&str> {
        self.args.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
    /// 位置参数 `pos=(x,y)`。
    pub fn pos(&self) -> Option<(f32, f32)> {
        let v = self.arg("pos")?;
        parse_tuple2(v)
    }
    pub fn num(&self, key: &str) -> Option<f32> {
        self.arg(key).and_then(|v| v.trim().trim_matches('\'').parse::<f32>().ok())
    }
}

fn parse_tuple2(v: &str) -> Option<(f32, f32)> {
    let t = v.trim().trim_start_matches('(').trim_end_matches(')');
    let mut it = t.split(',');
    let x = it.next()?.trim().parse::<f32>().ok()?;
    let y = it.next()?.trim().parse::<f32>().ok()?;
    Some((x, y))
}

/// 解析 `media` 文本段落 → 媒体列表（保持书写顺序）。
pub fn parse_media(text: &str) -> Vec<MediaItem> {
    let mut out = Vec::new();
    for raw in text.replace('\r', "").split('\n') {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some(eq) = line.find('=') else { continue };
        let name = line[..eq].trim().trim_matches('\'');
        if name.is_empty() {
            continue;
        }
        let rhs = line[eq + 1..].trim();
        let Some(open) = rhs.find('(') else { continue };
        let kind = rhs[..open].trim().to_string();
        let body = rhs[open + 1..].trim_end().trim_end_matches(')');
        let mut args = Vec::new();
        for part in split_top_level(body) {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            if let Some(eq2) = part.find('=') {
                let k = part[..eq2].trim().to_string();
                let v = part[eq2 + 1..].trim().trim_matches('\'').to_string();
                args.push((k, v));
            }
        }
        out.push(MediaItem { name: name.to_string(), kind, args });
    }
    out
}

/// 按顶层逗号切分，不切括号/引号内部。
fn split_top_level(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote = false;
    for ch in s.chars() {
        match ch {
            '\'' => {
                quote = !quote;
                cur.push(ch);
            }
            '(' | '[' if !quote => {
                depth += 1;
                cur.push(ch);
            }
            ')' | ']' if !quote => {
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 && !quote => {
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// 角色分组（同名角色合并为「角色 + 差分」）。
#[derive(Clone, Debug, Default)]
pub struct CharGroup {
    pub name: String,
    pub diffs: Vec<String>,
    pub color: Option<Color32>,
}

/// 解析 `chars` TSV 文本 → 角色分组（保持首列出现顺序）。
pub fn parse_chars(tsv: &str) -> Vec<CharGroup> {
    let mut groups: Vec<CharGroup> = Vec::new();
    for raw in tsv.replace('\r', "").split('\n').skip(1) {
        let line = raw.trim_end_matches('\n');
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let name = cols.first().copied().unwrap_or("").trim();
        if name.is_empty() {
            continue;
        }
        let sub = cols.get(1).copied().unwrap_or("").trim();
        let sub = if sub.is_empty() { "default" } else { sub };
        match groups.iter_mut().find(|g| g.name == name) {
            Some(g) => {
                if !g.diffs.iter().any(|d| d == sub) {
                    g.diffs.push(sub.to_string());
                }
            }
            None => groups.push(CharGroup {
                name: name.to_string(),
                diffs: vec![sub.to_string()],
                color: None,
            }),
        }
    }
    groups
}

pub fn parse_hex(s: &str) -> Option<Color32> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

// ---------------------------- 官方媒体元数据（echo-normal.js TYPE_META / EDITORS） ----------------------------

pub struct EditorDef {
    pub key: &'static str,
    pub label: &'static str,
    pub zh: &'static str,
    pub types: &'static [&'static str],
}

pub const EDITORS: [EditorDef; 7] = [
    EditorDef { key: "Pos", label: "位置", zh: "位置", types: &["Pos", "FreePos", "PosGrid", "BezierCurve"] },
    EditorDef { key: "Text", label: "字体", zh: "字体", types: &["Text", "RichText", "StrokeText", "HPLabel"] },
    EditorDef { key: "Bubble", label: "气泡", zh: "气泡", types: &["Bubble", "Balloon", "DynamicBubble", "ChatWindow"] },
    EditorDef { key: "Animation", label: "立绘", zh: "立绘", types: &["Animation", "Sprite", "GroupedAnimation", "BuiltInAnimation"] },
    EditorDef { key: "Background", label: "背景", zh: "背景", types: &["Background"] },
    EditorDef { key: "Audio", label: "音频", zh: "音频", types: &["Audio", "BGM"] },
    EditorDef { key: "Video", label: "视频", zh: "视频", types: &[] },
];

pub fn editor(key: &str) -> Option<&'static EditorDef> {
    EDITORS.iter().find(|e| e.key == key)
}

/// 媒体类型 → 类别识别色（TYPE_META[type].color）。
pub fn type_color(kind: &str) -> Color32 {
    match kind {
        "Pos" | "FreePos" | "PosGrid" | "BezierCurve" | "Bubble" | "Balloon" | "DynamicBubble"
        | "ChatWindow" | "Animation" | "Sprite" | "GroupedAnimation" | "BuiltInAnimation"
        | "Background" => Color32::from_rgb(0xd4, 0x52, 0x9c),
        "Text" | "RichText" | "StrokeText" | "HPLabel" => Color32::from_rgb(0x7a, 0x5c, 0xc0),
        "Audio" | "BGM" => Color32::from_rgb(0x2f, 0xa3, 0x6b),
        _ => Color32::from_rgb(0xd4, 0x52, 0x9c),
    }
}

/// 卡片类型徽章文案（CARD_KIND_LABEL）。
pub fn card_kind_label(kind: &str) -> &'static str {
    match kind {
        "Pos" => "固定点",
        "FreePos" => "自由点",
        "PosGrid" => "点网格",
        "BezierCurve" => "贝塞尔曲线",
        "Text" => "字体",
        "RichText" => "富文本",
        "StrokeText" => "描边字体",
        "HPLabel" => "血条标签",
        "Bubble" => "气泡",
        "Balloon" => "气球",
        "DynamicBubble" => "动态气泡",
        "ChatWindow" => "聊天窗",
        "Animation" => "普通立绘",
        "Sprite" => "简易精灵立绘",
        "GroupedAnimation" => "组合立绘",
        "BuiltInAnimation" => "内置动画",
        "Background" => "背景",
        "Audio" => "音效",
        "BGM" => "背景音乐",
        "Video" => "视频",
        _ => "",
    }
}

/// 工具栏筛选下拉选项（「全部」之外的部分）。
pub fn filter_options(editor_key: &str) -> Vec<(&'static str, &'static str)> {
    match editor_key {
        "Pos" => vec![("Pos", "固定点"), ("FreePos", "自由点"), ("PosGrid", "点网格"), ("BezierCurve", "曲线")],
        "Text" => vec![("Text", "字体"), ("StrokeText", "描边字体"), ("RichText", "富文本"), ("HPLabel", "血条标签")],
        "Bubble" => vec![("Bubble", "气泡"), ("Balloon", "气球"), ("DynamicBubble", "动态气泡"), ("ChatWindow", "聊天窗")],
        "Animation" => vec![("Animation", "立绘"), ("Sprite", "简易精灵立绘"), ("GroupedAnimation", "组合立绘"), ("BuiltInAnimation", "内置动画")],
        "Background" => vec![("Background", "背景")],
        "Audio" => vec![("BGM", "背景音乐"), ("Audio", "音效")],
        _ => Vec::new(),
    }
}

/// 底部新增按钮（NEW_BUTTONS）。
pub fn new_buttons(editor_key: &str) -> Vec<(&'static str, &'static str)> {
    match editor_key {
        "Pos" => vec![("Pos", "固定点"), ("FreePos", "自由点"), ("PosGrid", "点网格"), ("BezierCurve", "曲线")],
        "Text" => vec![("Text", "字体"), ("StrokeText", "描边字体"), ("RichText", "富文本"), ("HPLabel", "血条标签")],
        "Bubble" => vec![("Bubble", "气泡"), ("Balloon", "气球"), ("DynamicBubble", "动态气泡"), ("ChatWindow", "聊天窗")],
        "Animation" => vec![("Animation", "立绘"), ("Sprite", "简易精灵立绘"), ("Spine", "Spine立绘"), ("Live2D", "Live2D立绘")],
        "Background" => vec![("Background", "背景")],
        "Audio" => vec![("Audio", "音效"), ("BGM", "背景音乐")],
        _ => Vec::new(),
    }
}

/// 标色 16 色（echo 工坊标签色，顺序与 Web 下拉一致）。
pub const LABEL_COLORS: [(&str, &str, &str, u32); 16] = [
    ("Violet", "紫罗兰紫", "#a690e0", 0xa690e0),
    ("Iris", "鸢尾花蓝", "#729acc", 0x729acc),
    ("Caribbean", "加勒比海绿", "#29d698", 0x29d698),
    ("Lavender", "薰衣草粉", "#e384e3", 0xe384e3),
    ("Cerulean", "天青蓝", "#2fbfde", 0x2fbfde),
    ("Forest", "森林绿", "#51b858", 0x51b858),
    ("Rose", "玫瑰粉", "#f76fa4", 0xf76fa4),
    ("Mango", "芒果橙", "#eda63b", 0xeda63b),
    ("Purple", "深紫", "#970097", 0x970097),
    ("Blue", "纯蓝", "#3c3cff", 0x3c3cff),
    ("Teal", "蓝绿", "#008080", 0x008080),
    ("Magenta", "品红", "#e732e7", 0xe732e7),
    ("Tan", "棕褐", "#cec195", 0xcec195),
    ("Green", "深绿", "#1d7021", 0x1d7021),
    ("Brown", "褐棕", "#8b4513", 0x8b4513),
    ("Yellow", "明黄", "#e2e264", 0xe2e264),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sample_media_into_expected_groups() {
        let d = mw_ui_core::sample::sample_doc();
        let list = parse_media(d["media"].as_str().unwrap());
        assert_eq!(list.len(), 20);
        let left = list.iter().find(|m| m.name == "左位").unwrap();
        assert_eq!(left.kind, "FreePos");
        // FreePos 的位置是未命名的两个参数，属性面板按 Web 显示「（未设置）」
        assert_eq!(left.pos(), None);
        let b = list.iter().find(|m| m.name == "bubble_left").unwrap();
        assert_eq!(b.kind, "Bubble");
        assert_eq!(b.arg("fill"), Some("#F6F0E2"));
        assert_eq!(b.arg("pos"), Some("(96,690)"));
        for ed in EDITORS.iter() {
            let n = list.iter().filter(|m| ed.types.contains(&m.kind.as_str())).count();
            match ed.key {
                "Pos" => assert_eq!(n, 2),
                "Text" => assert_eq!(n, 0),
                "Bubble" => assert_eq!(n, 3),
                "Animation" => assert_eq!(n, 5),
                "Background" => assert_eq!(n, 5),
                "Audio" => assert_eq!(n, 5),
                "Video" => assert_eq!(n, 0),
                _ => {}
            }
        }
    }

    #[test]
    fn parses_sample_chars_into_groups() {
        let d = mw_ui_core::sample::sample_doc();
        let g = parse_chars(d["chars"].as_str().unwrap());
        let names: Vec<&str> = g.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, vec!["KP", "小白", "小黑", "老管家"]);
        assert_eq!(g[0].diffs.len(), 1);
        assert_eq!(g[1].diffs.len(), 6);
        assert_eq!(g[2].diffs.len(), 6);
        assert_eq!(g[3].diffs.len(), 1);
    }
}
