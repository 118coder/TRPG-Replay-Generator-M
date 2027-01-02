//! 普通模式媒体 / 角色 / 素材找回的纯文本写回逻辑（由 normal.rs 引入并调用，纯函数方便单测）。
//! 与 Web `frontend/js/domain/media-codec.js` 的 `MEDIA_DEFAULTS` 与 `ser()` 序列化规则保持一致。

/// ser()：None / 数组 / 元组 / True / False / 数字 / 单引号字符串 / $引用。
pub fn ser_value(v: &str) -> String {
    let s = v.trim();
    if s == "None" || s.is_empty() {
        return "None".to_string();
    }
    if s == "True" || s == "False" || s.starts_with('$') {
        return s.to_string();
    }
    if (s.starts_with('(') && s.ends_with(')')) || (s.starts_with('[') && s.ends_with(']')) {
        return s.to_string();
    }
    if s.parse::<f64>().is_ok() {
        return s.to_string();
    }
    if s.starts_with('\'') && s.ends_with('\'') {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', "\\'"))
}

/// 生成指定媒体类型的一条定义行（严格对齐官方 `MEDIA_DEFAULTS` 参数模板）。
/// `existing_lines` 用于取样本 `filepath` / `fontfile` / `$引用` 和避免重名。
pub fn make_media_line(kind: &str, existing_media: &str, filepath: Option<&str>) -> (String, String) {
    let taken: Vec<String> = existing_media
        .lines()
        .filter_map(|l| l.split_once('=').map(|(k, _)| k.trim().trim_matches('\'').to_string()))
        .collect();
    let base = match kind {
        "Pos" => "固定点",
        "FreePos" => "自由点",
        "PosGrid" => "点网格",
        "BezierCurve" => "曲线",
        "Text" => "字体",
        "StrokeText" => "描边字体",
        "RichText" => "富文本",
        "HPLabel" => "血条标签",
        "Bubble" => "气泡",
        "Balloon" => "气球",
        "DynamicBubble" => "动态气泡",
        "ChatWindow" => "聊天窗",
        "Animation" => "立绘",
        "Sprite" => "简易精灵立绘",
        "Background" => "背景",
        "Audio" => "音效",
        "BGM" => "背景音乐",
        _ => kind,
    };
    // 名称：Web uniqueMediaName = 新建<类别>，重名加 _new（同时保证不与数字后缀冲突时更易读：新建<类别>、新建<类别>2…）
    let first_candidate = format!("新建{base}");
    let name = if !taken.contains(&first_candidate) {
        first_candidate
    } else {
        let mut n = 2usize;
        loop {
            let cand = format!("新建{base}{n}");
            if !taken.contains(&cand) {
                break cand;
            }
            n += 1;
        }
    };

    // samplePath(type)：取同类型第一个非 black/white 的 filepath
    let sample_path_for = |ty: &str| -> String {
        for l in existing_media.lines() {
            if let Some((lhs, rhs)) = l.split_once('=') {
                let _ = lhs;
                let rhs_t = rhs.trim();
                let prefix = format!("{ty}(");
                if rhs_t.starts_with(&prefix) {
                    if let Some(fp) = extract_kwarg(rhs_t, "filepath") {
                        if !fp.is_empty() && fp != "black" && fp != "white" {
                            return fp;
                        }
                    }
                }
            }
        }
        String::new()
    };
    let sample_font = || -> String {
        for l in existing_media.lines() {
            if let Some((_, rhs)) = l.split_once('=') {
                if let Some(ff) = extract_kwarg(rhs, "fontfile") {
                    if !ff.is_empty() {
                        return ff;
                    }
                }
            }
        }
        "./assets/SourceHanSansCN-Regular.otf".to_string()
    };
    let sample_ref = |ty: &str| -> Option<String> {
        for l in existing_media.lines() {
            if let Some((lhs, rhs)) = l.split_once('=') {
                if rhs.trim().starts_with(&format!("{ty}(")) {
                    return Some(format!("${}", lhs.trim()));
                }
            }
        }
        None
    };

    if kind == "Pos" || kind == "FreePos" {
        return (name.clone(), format!("{name} = {kind}(100,100)"));
    }

    // (key, raw_value_already_serialized, is_filepath, is_fontfile)
    let raw_defs: Vec<(&str, String)> = match kind {
        "PosGrid" => vec![("pos", "(100,100)".into()), ("end", "(300,300)".into()), ("x_step", "2".into()), ("y_step", "2".into())],
        "BezierCurve" => vec![
            ("pos", "(100,100)".into()),
            ("control_left", "[(100,100)]".into()),
            ("control_right", "[(-100,-100)]".into()),
            ("anchor", "[(400,400)]".into()),
            ("frame_point", "(30)".into()),
            ("speed_formula", "'linear'".into()),
        ],
        "Text" => vec![
            ("fontfile", format!("'{}'", sample_font())),
            ("fontsize", "40".into()),
            ("color", "(0,0,0,255)".into()),
            ("line_limit", "20".into()),
            ("label_color", "'Lavender'".into()),
        ],
        "StrokeText" => vec![
            ("fontfile", format!("'{}'", sample_font())),
            ("fontsize", "40".into()),
            ("color", "(0,0,0,255)".into()),
            ("line_limit", "20".into()),
            ("edge_color", "(255,255,255,255)".into()),
            ("edge_width", "1".into()),
            ("projection", "'C'".into()),
            ("label_color", "'Lavender'".into()),
        ],
        "RichText" => vec![
            ("fontfile", format!("'{}'", sample_font())),
            ("fontsize", "40".into()),
            ("color", "(0,0,0,255)".into()),
            ("line_limit", "20".into()),
            ("scale", "1".into()),
            ("sub_key", "[Key1]".into()),
            ("sub_icon", "['@/icon_sample.png']".into()),
            ("label_color", "'Lavender'".into()),
        ],
        "HPLabel" => vec![
            ("fontfile", format!("'{}'", sample_font())),
            ("fontsize", "40".into()),
            ("color", "(0,0,0,255)".into()),
            ("marker", "'A/B'".into()),
            ("fg_path", format!("'{}'", sample_path_for("Background"))),
            ("bg_path", format!("'{}'", sample_path_for("Background"))),
            ("align", "'left'".into()),
            ("width", "0".into()),
            ("repeat", "2".into()),
            ("label_color", "'Lavender'".into()),
        ],
        "Bubble" => bubble_defaults(false),
        "Balloon" => bubble_defaults(true),
        "DynamicBubble" => vec![
            ("filepath", "None".into()), ("scale", "1".into()), ("Main_Text", "None".into()), ("Header_Text", "None".into()),
            ("pos", "(0,0)".into()), ("mt_pos", "(100,100)".into()), ("mt_end", "(200,200)".into()),
            ("ht_pos", "(0,0)".into()), ("ht_target", "'Name'".into()), ("fill_mode", "'stretch'".into()),
            ("fit_axis", "'free'".into()), ("line_distance", "1.5".into()), ("label_color", "'Lavender'".into()),
        ],
        "ChatWindow" => vec![
            ("filepath", "None".into()), ("scale", "1".into()), ("sub_key", "[Key1]".into()),
            ("sub_Bubble", bubble_ref_list(existing_media)), ("sub_Anime", "[None]".into()), ("sub_align", "['left']".into()),
            ("pos", "(0,0)".into()), ("sub_pos", "(100,100)".into()), ("sub_end", "(200,200)".into()),
            ("am_left", "50".into()), ("am_right", "250".into()), ("sub_distance", "0".into()), ("label_color", "'Lavender'".into()),
        ],
        "Background" => vec![("filepath", format!("'{}'", filepath.unwrap_or("black"))), ("scale", "1".into()), ("pos", "(0,0)".into()), ("label_color", "'Lavender'".into())],
        "Animation" => vec![
            ("filepath", format!("'{}'", filepath.map(|s| s.to_string()).unwrap_or_else(|| sample_path_for("Animation")))),
            ("scale", "1".into()), ("pos", "(100,100)".into()), ("tick", "1".into()), ("loop", "True".into()), ("label_color", "'Lavender'".into()),
        ],
        "Sprite" => vec![
            ("filepath", format!("'{}'", filepath.map(|s| s.to_string()).unwrap_or_else(|| sample_path_for("Animation")))),
            ("eyepath", "None".into()), ("mouthpath", "None".into()), ("scale", "1".into()), ("pos", "(100,100)".into()),
            ("tick", "1".into()), ("blink_mean", "4".into()), ("blink_std", "1".into()), ("label_color", "'Lavender'".into()),
        ],
        "Audio" => vec![("filepath", format!("'{}'", filepath.map(|s| s.to_string()).unwrap_or_else(|| sample_path_for("Audio")))), ("volume", "100".into()), ("label_color", "'Caribbean'".into())],
        "BGM" => vec![("filepath", format!("'{}'", filepath.map(|s| s.to_string()).unwrap_or_else(|| sample_path_for("BGM")))), ("volume", "100".into()), ("loop", "True".into()), ("label_color", "'Caribbean'".into())],
        _ => vec![("filepath", format!("'{}'", filepath.unwrap_or(""))), ("pos", "(100,100)".into()), ("label_color", "'Lavender'".into())],
    };

    let mut pairs: Vec<String> = Vec::new();
    for (k, mut v) in raw_defs {
        if k == "filepath" {
            if let Some(fp) = filepath {
                if !fp.is_empty() {
                    v = ser_value(fp);
                }
            }
        }
        if k == "Main_Text" || (k == "Header_Text" && kind == "Bubble") || (k == "Header_Text" && kind == "DynamicBubble") {
            if let Some(r) = sample_ref("Text") {
                v = r; // ser('$x') → 不带 $；保留 $ 引用格式为直接写引用名
            }
        }
        pairs.push(format!("{k}={v}"));
    }
    (name.clone(), format!("{name} = {kind}({})", pairs.join(",")))
}

fn bubble_defaults(balloon: bool) -> Vec<(&'static str, String)> {
    if balloon {
        vec![
            ("filepath", "None".into()), ("scale", "1".into()), ("Main_Text", "None".into()), ("Header_Text", "[None]".into()),
            ("pos", "(0,0)".into()), ("mt_pos", "(100,100)".into()), ("mt_rotate", "0".into()), ("ht_pos", "[(0,0)]".into()),
            ("ht_rotate", "[0]".into()), ("ht_target", "['Name']".into()), ("align", "'left'".into()), ("vertical_align", "'top'".into()),
            ("head_align", "['left']".into()), ("line_distance", "1.5".into()), ("line_num_est", "4".into()), ("label_color", "'Lavender'".into()),
        ]
    } else {
        vec![
            ("filepath", "None".into()), ("scale", "1".into()), ("Main_Text", "None".into()), ("Header_Text", "None".into()),
            ("pos", "(0,0)".into()), ("mt_pos", "(100,100)".into()), ("mt_rotate", "0".into()), ("ht_pos", "(0,0)".into()),
            ("ht_rotate", "0".into()), ("ht_target", "'Name'".into()), ("align", "'left'".into()), ("vertical_align", "'top'".into()),
            ("head_align", "'left'".into()), ("line_distance", "1.5".into()), ("line_num_est", "4".into()), ("label_color", "'Lavender'".into()),
        ]
    }
}

fn bubble_ref_list(existing: &str) -> String {
    for l in existing.lines() {
        if let Some((lhs, rhs)) = l.split_once('=') {
            if rhs.trim().starts_with("Bubble(") {
                return format!("['{}']", lhs.trim());
            }
        }
    }
    "[None]".to_string()
}

fn extract_kwarg(rhs: &str, key: &str) -> Option<String> {
    let open = rhs.find('(')?;
    let close = rhs.rfind(')')?;
    if open >= close {
        return None;
    }
    let body = &rhs[open + 1..close];
    let mut depth = 0i32;
    let mut quote = false;
    let mut start = 0usize;
    let bytes = body.as_bytes();
    let mut i = 0usize;
    while i <= body.len() {
        let end_part = i == body.len();
        let ch = if end_part { ',' } else { bytes[i] as char };
        if ch == '\'' {
            quote = !quote;
        } else if !quote {
            if ch == '(' || ch == '[' {
                depth += 1;
            } else if ch == ')' || ch == ']' {
                depth -= 1;
            } else if ch == ',' && depth == 0 {
                let part = body[start..i].trim();
                if let Some(eq) = part.find('=') {
                    let k = part[..eq].trim();
                    if k == key {
                        return Some(part[eq + 1..].trim().trim_matches('\'').to_string());
                    }
                }
                start = i + 1;
            }
        }
        i += 1;
    }
    None
}

/// 在 `doc.media` 末尾追加一条新定义（保留原段落注释，尾部自动换行）。返回 `(新 media 文本, 新名称)`。
pub fn append_media_line(existing: &str, kind: &str) -> (String, String) {
    let (name, line) = make_media_line(kind, existing, None);
    debug_assert!(line.starts_with(&format!("{name} = ")), "make_media_line 返回顺序异常: name={name}, line={line}");
    let trimmed = existing.trim_end();
    let next = if trimmed.is_empty() { format!("{line}\n") } else { format!("{trimmed}\n{line}\n") };
    (next, name)
}

/// 向 `doc.chars` TSV 追加一行新角色（默认差分 default、立绘 bai、气泡 bubble_left、代表色取自调色板）。
pub fn append_char_row(tsv: &str, wanted_name: Option<&str>) -> (String, String) {
    const HEADER: &str = "Name\tSubtype\tAnimation\tBubble\tVoice\tSpeechRate\tPitchRate\tHeader\tHitPoint";
    let trimmed = tsv.trim_end();
    let mut header = HEADER.to_string();
    let mut body_lines: Vec<&str> = Vec::new();
    for (i, l) in trimmed.lines().enumerate() {
        if l.trim().is_empty() {
            continue;
        }
        if i == 0 && l.to_lowercase().contains("name") {
            header = l.trim_end_matches('\r').to_string();
        } else {
            body_lines.push(l);
        }
    }
    let base = wanted_name.map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or("新角色");
    let mut name = base.to_string();
    let mut n = 2usize;
    while body_lines.iter().any(|l| l.split('\t').next().unwrap_or("").trim() == name) {
        name = format!("{base} {n}");
        n += 1;
    }
    let cols: Vec<&str> = header.split('\t').collect();
    let row: Vec<String> = cols.iter().map(|h| match *h {
        "Name" => name.clone(),
        "Subtype" => "default".into(),
        "Animation" => "bai".into(),
        "Bubble" => "bubble_left".into(),
        "Voice" => "NA".into(),
        "SpeechRate" => "220".into(),
        "PitchRate" => "0".into(),
        "Header" => name.clone(),
        _ => "NA".into(),
    }).collect();
    let mut out = String::new();
    out.push_str(&header);
    out.push('\n');
    for l in &body_lines {
        out.push_str(l);
        out.push('\n');
    }
    out.push_str(&row.join("\t"));
    out.push('\n');
    (out, name)
}

/// 新建一个剧本页（向 rgl 追加 `#s 新剧本 N` + 一行占位旁白），返回 `(新 rgl, 页签名)`。
pub fn append_episode_to_rgl(rgl: &str, hint_name: Option<&str>) -> (String, String) {
    let taken: Vec<String> = rgl
        .lines()
        .filter_map(|l| l.trim().strip_prefix("#s ").map(|s| s.trim().to_string()))
        .collect();
    let base = hint_name.filter(|s| !s.trim().is_empty()).unwrap_or("新剧本");
    let mut name = base.trim().to_string();
    let mut n = 2usize;
    while taken.iter().any(|t| t == &name) {
        name = format!("{base} {n}");
        n += 1;
    }
    let trimmed = rgl.trim_end();
    let new_rgl = if trimmed.is_empty() {
        format!("#s {name}\n[旁白]:新剧本「{name}」的第一句台词。\n")
    } else {
        format!("{trimmed}\n#s {name}\n[旁白]:新剧本「{name}」的第一句台词。\n")
    };
    (new_rgl, name)
}

#[derive(Clone, Debug, PartialEq)]
pub struct MissingAsset {
    pub kind: String, // Animation / Background / Audio
    pub name: String,
    pub suggested_path: String,
}

/// 扫描 RGL 引用的 `<animation>:X` / `<背景>:Y` / `<BGM>:Z` / `{音效}` 与角色 `Animation` 列，
/// 找出在 `doc.media` 中未定义的素材名（按类型给出建议定义模板）。
pub fn scan_missing_assets(rgl: &str, media_text: &str) -> Vec<MissingAsset> {
    let mut known: Vec<String> = Vec::new();
    for l in media_text.lines() {
        if let Some((lhs, _)) = l.split_once('=') {
            known.push(lhs.trim().trim_matches('\'').to_string());
        }
    }
    let mut found: Vec<MissingAsset> = Vec::new();
    let push = |kind: &str, raw: &str, found: &mut Vec<MissingAsset>| {
        let n = raw.trim();
        if n.is_empty() || matches!(n, "stop" | "NA" | "none" | "None" | "停止" | "black" | "white") {
            return;
        }
        let clean = n.split(',').next().unwrap_or(n).trim();
        if clean.is_empty() || clean.contains('(') || known.contains(&clean.to_string()) {
            return;
        }
        if found.iter().any(|m: &MissingAsset| m.name == clean && m.kind == kind) {
            return;
        }
        let suggested = match kind {
            "Background" => format!("{clean} = Background(filepath='{clean}',pos=(0,0),label='{clean}')"),
            "BGM" => format!("{clean} = BGM(filepath='{clean}',volume=0.6)"),
            "Audio" => format!("{clean} = Audio(filepath='{clean}')"),
            _ => format!("{clean} = Animation(filepath='{clean}',pos=(438,1080),height=1010,scale=1.0,anchor='bottom')"),
        };
        let _ = suggested;
        found.push(MissingAsset { kind: kind.to_string(), name: clean.to_string(), suggested_path: suggested });
    };
    let mut brace_tag = String::new();
    let mut in_brace = false;
    for raw_line in rgl.lines() {
        let line = raw_line.trim();
        if line.starts_with('#') {
            continue;
        }
        // 标签 <tag...>:value
        if line.starts_with('<') {
            if let Some(gt) = line.find('>') {
                let tag_head = line[1..gt].to_string();
                let tag = tag_head.split('<').next().unwrap_or("").split('>').next().unwrap_or("");
                let rest = line[gt + 1..].trim_start();
                let val = rest.strip_prefix(':').unwrap_or("");
                let val_first = val.split('{').next().unwrap_or(val).split('<').next().unwrap_or("").trim();
                if tag == "animation" || tag == "Animation" || tag.starts_with("animation:") || tag == "立绘" {
                    for part in val_first.split(',') {
                        push("Animation", part, &mut found);
                    }
                } else if tag == "background" || tag == "bg" || tag == "背景" {
                    push("Background", val_first, &mut found);
                } else if tag.eq_ignore_ascii_case("bgm") || tag == "背景音乐" || tag == "音乐" {
                    push("BGM", val_first, &mut found);
                } else if tag.eq_ignore_ascii_case("sound") || tag == "音效" {
                    push("Audio", val_first, &mut found);
                }
                let _ = tag_head;
            }
        }
        // 花括号音效 {音效_门;10}
        for ch in line.chars() {
            if ch == '{' {
                in_brace = true;
                brace_tag.clear();
            } else if ch == '}' && in_brace {
                in_brace = false;
                for item in brace_tag.split(',') {
                    let nm = item.split(';').next().unwrap_or("").trim();
                    push("Audio", nm, &mut found);
                }
            } else if in_brace {
                brace_tag.push(ch);
            }
        }
    }
    found
}

/// 把找回素材生成定义追加进 `doc.media`，返回 `(新 media, 追加数量)`。
pub fn restore_missing_assets(rgl: &str, media_text: &str, kinds_filter: Option<&str>) -> (String, usize) {
    let missing = scan_missing_assets(rgl, media_text);
    let mut next = media_text.trim_end().to_string();
    let mut count = 0usize;
    for m in &missing {
        if let Some(kf) = kinds_filter {
            if m.kind != kf {
                continue;
            }
        }
        if !next.is_empty() {
            next.push('\n');
        }
        next.push_str(&m.suggested_path);
        count += 1;
    }
    if count > 0 {
        next.push('\n');
    }
    (next, count)
}

// ============================ 角色差分 TSV 行操作 ============================

fn split_chars_lines(tsv: &str) -> (String, Vec<String>) {
    let mut header = "Name\tSubtype\tAnimation\tBubble\tVoice\tSpeechRate\tPitchRate\tHeader\tHitPoint".to_string();
    let mut body = Vec::new();
    for (i, raw) in tsv.replace('\r', "").lines().enumerate() {
        if raw.trim().is_empty() {
            continue;
        }
        if i == 0 && raw.to_lowercase().contains("name") {
            header = raw.to_string();
        } else {
            body.push(raw.to_string());
        }
    }
    (header, body)
}

fn row_matches(cols: &[&str], cname: &str, diff: &str) -> bool {
    cols.first().copied().unwrap_or("").trim() == cname
        && cols.get(1).copied().unwrap_or("").trim().eq(diff) || (diff == "default" && cols.get(1).map(|s| s.trim().is_empty()).unwrap_or(false) && cols.first().copied().unwrap_or("").trim() == cname)
}

/// 把一个角色的差分列表按目标顺序重排（`order` 为 Subtype 列表），写回 TSV。
pub fn reorder_char_diffs(tsv: &str, cname: &str, order: &[String]) -> String {
    let (header, body) = split_chars_lines(tsv);
    let mut out: Vec<String> = Vec::new();
    let mut moved: Vec<String> = Vec::new();
    for l in &body {
        let cols: Vec<&str> = l.split('\t').collect();
        if cols.first().copied().unwrap_or("").trim() == cname {
            moved.push(l.clone());
        } else {
            out.push(l.clone());
        }
    }
    let mut sorted: Vec<String> = Vec::new();
    for d in order {
        if let Some(pos) = moved.iter().position(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            c.get(1).copied().unwrap_or("").trim() == d.as_str()
        }) {
            sorted.push(moved.remove(pos));
        }
    }
    sorted.extend(moved);
    out.extend(sorted);
    format!("{}\n{}\n", header, out.join("\n"))
}

/// 提取某角色指定差分的完整 TSV 行文本（供复制到剪贴板）。
pub fn copy_diff_rows(tsv: &str, cname: &str, diffs: &[String]) -> String {
    let (_, body) = split_chars_lines(tsv);
    let mut lines = Vec::new();
    for d in diffs {
        for l in &body {
            let cols: Vec<&str> = l.split('\t').collect();
            if row_matches(&cols, cname, d) {
                lines.push(l.clone());
                break;
            }
        }
    }
    lines.join("\n")
}

/// 把剪贴板里的角色行粘贴到指定角色名下（可指定差分名后缀），返回 `(新 TSV, 新增差分名)`。
pub fn paste_diff_rows(tsv: &str, cname: &str, clipboard: &str) -> (String, String) {
    let (header, mut body) = split_chars_lines(tsv);
    let mut added = Vec::new();
    for raw in clipboard.lines() {
        if raw.trim().is_empty() || raw.to_lowercase().starts_with("name\t") {
            continue;
        }
        let mut cols: Vec<String> = raw.split('\t').map(|s| s.to_string()).collect();
        while cols.len() < 2 {
            cols.push("default".to_string());
        }
        cols[0] = cname.to_string();
        let mut sub = if cols[1].trim().is_empty() { "default".to_string() } else { cols[1].trim().to_string() };
        let exists = |s: &str, body: &[String]| body.iter().any(|l| row_matches(&l.split('\t').collect::<Vec<_>>(), cname, s));
        if exists(&sub, &body) {
            let mut k = 2usize;
            loop {
                let cand = format!("{sub}_{k}");
                if !exists(&cand, &body) {
                    sub = cand;
                    break;
                }
                k += 1;
            }
        }
        cols[1] = sub.clone();
        body.push(cols.join("\t"));
        added.push(sub);
    }
    let next = format!("{}\n{}\n", header, body.join("\n"));
    (next, added.last().cloned().unwrap_or_default())
}

/// 新增一个差分行（克隆现有角色差分或新建默认行）。
pub fn add_char_diff_row(tsv: &str, cname: &str, wanted_diff: &str) -> (String, String) {
    let (header, body) = split_chars_lines(tsv);
    let base = if wanted_diff.trim().is_empty() { "新建差分" } else { wanted_diff.trim() };
    let exists = |s: &str| body.iter().any(|l| row_matches(&l.split('\t').collect::<Vec<_>>(), cname, s));
    let mut sub = base.to_string();
    let mut k = 2usize;
    while exists(&sub) {
        sub = format!("{base}_{k}");
        k += 1;
    }
    let cols: Vec<&str> = header.split('\t').collect();
    let template = body.iter().find(|l| l.split('\t').next().unwrap_or("").trim() == cname).cloned();
    let row: Vec<String> = cols.iter().enumerate().map(|(i, h)| {
        if *h == "Name" {
            cname.to_string()
        } else if *h == "Subtype" || i == 1 {
            sub.clone()
        } else if let Some(t) = &template {
            t.split('\t').nth(i).unwrap_or("NA").to_string()
        } else {
            match *h {
                "Bubble" => "bubble_left".into(),
                "SpeechRate" => "220".into(),
                _ => "NA".into(),
            }
        }
    }).collect();
    let next = format!("{}\n{}\n", header, {
        let mut all = body.clone();
        all.push(row.join("\t"));
        all.join("\n")
    });
    (next, sub)
}
