//! RGL 剧本的轻量解析（与 Web 的 `#s` 章 / `<background>` 分段 / `parseLine` 分类同口径）。
//! 供 AVG（#avgStudio）与专业模式（#workspace）等原生页面共用，不修改任何数据。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Note,
    Scene,
    Perf,
    Narration,
    Dialog,
}

impl BlockKind {
    pub fn label(self) -> &'static str {
        match self {
            BlockKind::Note => "备注",
            BlockKind::Scene => "场景",
            BlockKind::Perf => "演出",
            BlockKind::Narration => "旁白",
            BlockKind::Dialog => "对白",
        }
    }
    pub fn colors(self) -> (u32, u32) {
        match self {
            BlockKind::Note => mw_ui_core::cardmodel::CardKind::Note.colors(),
            BlockKind::Scene => mw_ui_core::cardmodel::CardKind::Scene.colors(),
            BlockKind::Perf => mw_ui_core::cardmodel::CardKind::Perf.colors(),
            BlockKind::Narration => mw_ui_core::cardmodel::CardKind::Narration.colors(),
            BlockKind::Dialog => mw_ui_core::cardmodel::CardKind::Dialog.colors(),
        }
    }
    pub fn css(self) -> &'static str {
        match self {
            BlockKind::Note => "note",
            BlockKind::Scene => "scene",
            BlockKind::Perf => "perf",
            BlockKind::Narration => "narration",
            BlockKind::Dialog => "dialog",
        }
    }
}

#[derive(Clone, Debug)]
pub struct RglBlock {
    /// 1 起始行号
    pub line: usize,
    pub raw: String,
    pub kind: BlockKind,
    pub title: String,
    /// 说话人（对白/旁白）或参数（命令）
    pub speaker: String,
    /// 纯文本正文（已去标记/音效/富文本标签）
    pub text: String,
    /// 命令参数（`<cmd>:arg` 的 arg，或对白后半段原样）
    pub arg: String,
}

#[derive(Clone, Debug)]
pub struct RglChapter {
    pub title: String,
    /// 1 起始行（含）
    pub start: usize,
    /// 1 结束行（含）
    pub end: usize,
}

#[derive(Clone, Debug)]
pub struct RglFragment {
    pub chapter: usize,
    pub title: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, Default)]
pub struct RglDoc {
    pub lines: Vec<String>,
    pub chapters: Vec<RglChapter>,
    pub fragments: Vec<RglFragment>,
    /// 按行号索引的块（与 lines 等长；空行为 None）
    pub blocks: Vec<Option<RglBlock>>,
}

impl RglDoc {
    pub fn parse(rgl: &str) -> RglDoc {
        let lines: Vec<String> = rgl.split('\n').map(|s| s.to_string()).collect();
        let n = lines.len();
        let mut chapters: Vec<RglChapter> = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            let t = l.trim();
            if let Some(rest) = t.strip_prefix("#s ") {
                chapters.push(RglChapter { title: rest.trim().to_string(), start: i + 1, end: n });
            } else if t == "#s" {
                chapters.push(RglChapter { title: format!("剧本 {}", chapters.len() + 1), start: i + 1, end: n });
            }
        }
        if let Some(first) = chapters.first_mut() {
            if first.start > 1 {
                first.start = 1;
            }
        }
        for i in 0..chapters.len() {
            let next_start = chapters.get(i + 1).map(|c| c.start);
            if let Some(ns) = next_start {
                chapters[i].end = ns.saturating_sub(1);
            }
        }
        // 片段：每次切背景（非同景重铺）新起一段，`# mw-fragment` 手动起段
        fn push_frag(fragments: &mut Vec<RglFragment>, chapter: usize, count: &mut usize, title: &str, start: usize, end: usize) {
            *count += 1;
            let t = if !title.is_empty() {
                title.to_string()
            } else if *count == 1 {
                "开场".to_string()
            } else {
                format!("片段 {}", *count)
            };
            fragments.push(RglFragment { chapter, title: t, start, end });
        }
        let mut fragments: Vec<RglFragment> = Vec::new();
        for (ci, ch) in chapters.iter().enumerate() {
            let mut start = ch.start;
            let mut title = String::new();
            let mut count = 0usize;
            let mut content = false;
            let mut manual = false;
            let mut last_bg = String::new();
            for ln in ch.start..=ch.end {
                let raw = lines.get(ln - 1).map(|s| s.trim()).unwrap_or("");
                if raw.is_empty() {
                    continue;
                }
                let lower = raw.to_lowercase();
                let marker = lower.starts_with("# mw-fragment");
                let marker_title = raw.trim_start_matches('#').trim().trim_start_matches("mw-fragment").trim().to_string();
                let scene = raw.starts_with("<background>") || raw.starts_with("<background><");
                let scene_target = if scene {
                    raw.split_once(':').map(|(_, t)| t.trim().to_lowercase()).unwrap_or_default()
                } else {
                    String::new()
                };
                let same_scene = scene && content && !scene_target.is_empty() && scene_target == last_bg;
                if marker || (scene && !same_scene) {
                    if content {
                        push_frag(&mut fragments, ci, &mut count, &title, start, ln - 1);
                        start = ln;
                        title.clear();
                        manual = false;
                        content = false;
                        last_bg.clear();
                    }
                    if marker {
                        manual = true;
                        if !marker_title.is_empty() {
                            title = marker_title;
                        }
                        continue;
                    }
                    if !manual || title.is_empty() {
                        title = scene_title(&scene_target);
                    }
                    last_bg = scene_target;
                } else if same_scene {
                    last_bg = scene_target;
                    content = true;
                }
                if !scene && !raw.starts_with('#') {
                    content = true;
                }
            }
            if content || count == 0 {
                push_frag(&mut fragments, ci, &mut count, &title, start, ch.end);
            } else if let Some(last) = fragments.last_mut() {
                last.end = ch.end;
            }
        }
        let mut blocks = vec![None; n];
        for (i, l) in lines.iter().enumerate() {
            if is_avg_filtered_line(l) {
                continue;
            }
            blocks[i] = Some(classify(i + 1, l.trim()));
        }
        RglDoc { lines, chapters, fragments, blocks }
    }

    pub fn block(&self, line: usize) -> Option<&RglBlock> {
        if line == 0 || line > self.blocks.len() {
            return None;
        }
        self.blocks[line - 1].as_ref()
    }

    /// 片段覆盖的块（按行号升序）
    pub fn fragment_blocks(&self, frag: &RglFragment) -> Vec<RglBlock> {
        let mut v = Vec::new();
        for ln in frag.start..=frag.end {
            if let Some(Some(b)) = self.blocks.get(ln - 1) {
                v.push(b.clone());
            }
        }
        v
    }

    /// 某行所属章标题
    pub fn chapter_of(&self, line: usize) -> Option<&RglChapter> {
        self.chapters.iter().find(|c| line >= c.start && line <= c.end)
    }
}

/// 场景中文名（优先示例工程背景表的常用叫法，其余回退到 bg 名）。
pub fn scene_title(target: &str) -> String {
    let t = target.trim().trim_matches('\'').to_lowercase();
    match t.as_str() {
        "bg_street" => "雪夜街道".into(),
        "bg_hall" => "宅邸大厅".into(),
        "bg_study" => "书房".into(),
        "bg_window" => "窗前".into(),
        "" => "场景".into(),
        other => other.trim_start_matches("bg_").to_string(),
    }
}

fn perf_title(cmd: &str, arg: &str) -> String {
    let cmd = cmd.trim_start_matches('<').trim_end_matches('>');
    // 去掉属性段 <background><cross=24> 之类
    let head = cmd.split('<').next().unwrap_or(cmd).trim();
    if let Some(rest) = head.strip_prefix("fx:") {
        let name = rest.to_string();
        return match name.as_str() {
            "text.title" => "标题".into(),
            "weather.snow" => "下雪".into(),
            "weather.rain" => "下雨".into(),
            "weather.clear" => "天气转晴".into(),
            "camera.push" => "推镜".into(),
            "camera.reset" => "镜头复位".into(),
            "fx.flash" => "闪光".into(),
            "fx.vignette" => "暗角".into(),
            "prop.show" => "显示道具".into(),
            "prop.clear" => "清除道具".into(),
            _ => "特效".into(),
        };
    }
    match head {
        "background" => "切换背景".into(),
        "BGM" => "背景音乐".into(),
        "dice" => "检定".into(),
        "wait" => "等待".into(),
        "fx" => "特效".into(),
        _ => {
            let g = arg.trim();
            if g.is_empty() {
                head.to_string()
            } else {
                head.to_string()
            }
        }
    }
}

/// 与 Web avg-studio `segs.filter(...)` 同口径：排除 `<AVG分段>` 与 `# mw-pos/track/dialog/fragment`。
pub fn is_avg_filtered_line(raw: &str) -> bool {
    let t = raw.trim();
    let lower = t.to_lowercase();
    if lower.starts_with("<avg分段") || lower.starts_with("〈avg分段") {
        return true;
    }
    if t.starts_with('#') {
        let rest = t.trim_start_matches('#').trim().to_lowercase();
        if rest.starts_with("mw-pos:") || rest.starts_with("mw-track:") || rest.starts_with("mw-dialog:") || rest.starts_with("mw-fragment") {
            return true;
        }
    }
    false
}

fn classify(line: usize, raw: &str) -> RglBlock {
    let cm = mw_ui_core::cardmodel::build_card(line, raw, None, None);
    use mw_ui_core::cardmodel::{CardKind, Parsed};
    let kind = match cm.kind {
        CardKind::Dialog => BlockKind::Dialog,
        CardKind::Narration => BlockKind::Narration,
        CardKind::Scene => BlockKind::Scene,
        CardKind::Perf | CardKind::Extend => BlockKind::Perf,
        _ => BlockKind::Note,
    };
    let speaker = cm.speaker.clone();
    let text = if cm.is_dialog { cm.text.clone() } else { cm.text.clone() };
    let arg = match &cm.parsed {
        Parsed::Dialog { text: t, .. } => mw_ui_core::cardmodel::plain_text(t),
        _ => cm.arg.clone(),
    };
    RglBlock {
        line,
        raw: raw.to_string(),
        kind,
        title: cm.title.clone(),
        speaker,
        text,
        arg,
    }
}

/// 纯文本正文（与 ScriptCard.bodyHTML 的正文文本一致）。
pub fn plain_text(s: &str) -> String {
    mw_ui_core::cardmodel::plain_text(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> String {
        mw_ui_core::sample::sample_doc()["rgl"].as_str().unwrap_or("").to_string()
    }

    #[test]
    fn chapters_and_fragments_match_web() {
        let d = RglDoc::parse(&sample());
        assert_eq!(d.chapters.len(), 2);
        assert_eq!(d.chapters[0].title, "第一幕 · 雪夜来访");
        assert_eq!(d.fragments.len(), 6, "第一幕 5 段 + 第二幕 1 段");
        let titles: Vec<&str> = d.fragments.iter().map(|f| f.title.as_str()).collect();
        assert_eq!(titles, vec!["开场", "雪夜街道", "宅邸大厅", "书房", "窗前", "书房"]);
        // 与 Web avg-studio.js 片段划分同口径：第二幕 38..54 行里非空行共 16 行（行 54 为空行）。
        let counts: Vec<usize> = d.fragments.iter().map(|f| d.fragment_blocks(f).len()).collect();
        assert_eq!(counts, vec![2, 8, 8, 14, 5, 17]);
    }

    #[test]
    fn classify_kinds() {
        let d = RglDoc::parse(&sample());
        assert_eq!(d.block(1).unwrap().kind, BlockKind::Note);
        assert_eq!(d.block(1).unwrap().title, "备注");
        assert_eq!(d.block(2).unwrap().kind, BlockKind::Perf);
        assert_eq!(d.block(2).unwrap().title, "标题");
        assert_eq!(d.block(3).unwrap().kind, BlockKind::Scene);
        assert_eq!(d.block(3).unwrap().title, "切换背景");
        assert_eq!(d.block(4).unwrap().title, "背景音乐");
        assert_eq!(d.block(6).unwrap().kind, BlockKind::Narration);
        assert_eq!(d.block(6).unwrap().title, "KP");
        assert_eq!(d.block(8).unwrap().kind, BlockKind::Dialog);
        assert_eq!(d.block(8).unwrap().text, "……门是虚掩的。");
    }
}
