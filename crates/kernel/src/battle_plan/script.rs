//! Human-editable action list. Never evaluate source code. All languages feed
//! the same replay validator; the board and card catalog belong to the caller.
use super::*;
use std::collections::{BTreeMap, VecDeque};

// Internal key, simplified Chinese, Japanese, traditional Chinese and Korean. English
// keywords are also stable machine keys, including when mixing languages.
const KO: usize = 4;
const WORDS: &[[&str; 5]] = &[
    ["map", "地图", "マップ", "地圖", "지도"],
    ["rotate", "旋转", "回転", "旋轉", "회전"],
    ["shoulder", "越肩", "肩越し", "越肩", "어깨너머"],
    ["first", "第一人称", "一人称", "第一人稱", "1인칭"],
    ["third", "第三人称", "三人称", "第三人稱", "3인칭"],
    ["move", "移动", "移動", "移動", "이동"],
    ["say", "对白", "台詞", "對白", "대사"],
    ["attack", "攻击", "攻撃", "攻擊", "공격"],
    ["interact", "互动", "交流", "互動", "상호작용"],
    ["round", "回合", "ターン", "回合", "턴"],
    ["seconds", "秒", "秒", "秒", "초"],
    ["shot", "镜头", "カメラ", "鏡頭", "카메라"],
    ["push", "推进", "追従", "推進", "줌인"],
    ["orbit", "环绕", "旋回", "環繞", "선회"],
    ["wide", "全景", "全景", "全景", "전경"],
    ["nod", "点头", "頷く", "點頭", "끄덕이기"],
    ["bow", "鞠躬", "お辞儀", "鞠躬", "인사"],
    ["cheer", "欢呼", "歓声", "歡呼", "환호"],
    ["legacy", "旧版", "旧式", "舊版", "구버전"],
    ["id", "编号", "番号", "編號", "번호"],
];
fn word(s: &str) -> Result<&'static str> {
    let s = s.trim();
    if matches!(s, "说话" | "說話" | "セリフ" | "台词" | "台詞") {
        return Ok("say");
    }
    if matches!(s, "交流" | "やりとり") {
        return Ok("interact");
    }
    match s {
        "맵" => return Ok("map"),
        "어깨 너머" | "오버숄더" => return Ok("shoulder"),
        "라운드" => return Ok("round"),
        "대화" => return Ok("say"),
        "고개 끄덕이기" => return Ok("nod"),
        _ => {}
    }
    WORDS
        .iter()
        .find(|row| row.iter().any(|v| v.eq_ignore_ascii_case(s)))
        .map(|row| row[0])
        .ok_or_else(|| format!("未知指令或参数「{s}」"))
}
fn local(key: &str, lang: usize) -> &str {
    WORDS.iter().find(|r| r[0] == key).map_or(key, |r| r[lang])
}
// JSON strings protect all delimiters, including the closing bracket, inside
// dialogue and in names. Split only on unquoted field separators.
fn split<'a>(s: &'a str, marks: &str) -> Result<Vec<&'a str>> {
    let (mut quoted, mut escaped, mut start) = (false, false, 0);
    let mut v = Vec::new();
    for (i, c) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if quoted && c == '\\' {
            escaped = true;
            continue;
        }
        if c == '"' {
            quoted = !quoted;
            continue;
        }
        if !quoted && marks.contains(c) {
            v.push(s[start..i].trim());
            start = i + c.len_utf8();
        }
    }
    if quoted {
        return Err("双引号没有闭合".into());
    }
    v.push(s[start..].trim());
    Ok(v)
}
fn pair<'a>(s: &'a str, sep: &str) -> Result<(&'a str, &'a str)> {
    let fields = split(s, sep)?;
    if fields.len() != 2 || fields.contains(&"") {
        return Err("格式应为【角色:指令=内容】。含分隔符的台词请用英文双引号包住".into());
    }
    Ok((fields[0], fields[1]))
}
fn unquote(s: &str) -> Result<String> {
    if s.contains('"') {
        serde_json::from_str(s).map_err(|_| "请检查双引号和转义符".into())
    } else {
        Ok(s.to_owned())
    }
}
struct Names<'a>(Vec<(u32, &'a str)>);
impl Names<'_> {
    fn resolve(&self, token: &str) -> Result<u32> {
        let text = unquote(token)?;
        let mut it = self.0.iter().filter(|(id, name)| {
            if let Some(raw) = token.strip_prefix('#') {
                raw.parse::<u32>() == Ok(*id)
            } else {
                *name == text
            }
        });
        let found = it
            .next()
            .ok_or_else(|| format!("没有找到「{text}」，请检查卡片名称或编号"))?;
        if it.next().is_some() {
            return Err(format!("「{text}」有重名卡片，请用 #编号 指定"));
        }
        Ok(found.0)
    }
    fn label(&self, id: u32) -> String {
        let Some((_, s)) = self.0.iter().find(|i| i.0 == id) else {
            return format!("#{id}");
        };
        if self.0.iter().filter(|i| i.1 == *s).count() > 1 {
            return format!("#{id}");
        }
        if s.trim() != *s
            || s.contains([
                '#', ';', '；', ':', '：', '=', '＝', ',', '，', '"', '【', '】', '[', ']',
            ])
        {
            return json!(s).to_string();
        }
        s.to_string()
    }
}
fn coordinate(s: &str, board: &Board) -> Result<Tile> {
    let err = || {
        format!(
            "请用 (列,行)，左上角是 (1,1)，右下角是 ({},{})",
            board.cols, board.rows
        )
    };
    let s = s
        .strip_prefix(['(', '（'])
        .and_then(|s| s.strip_suffix([')', '）']))
        .ok_or_else(err)?;
    let (x, z) = s.split_once([',', '，']).ok_or_else(err)?;
    let x = x.trim().parse::<i16>().map_err(|_| err())?;
    let z = z.trim().parse::<i16>().map_err(|_| err())?;
    if !(1..=board.cols).contains(&x) || !(1..=board.rows).contains(&z) {
        return Err(err());
    }
    Ok([x - 4, z - 3])
}
// Walk to each waypoint in order. Expand short notation into concrete cells
// now, not during playback. Equal routes always use the same neighbour order.
fn route(map: &Board, start: Tile, occupied: &[Tile], text: &str) -> Result<Vec<Tile>> {
    let mut path = vec![];
    let mut from = start;
    for point in text.split(['>', '→', '＞']) {
        let to = coordinate(point.trim(), map)?;
        if to == from {
            return Err("角色已经在这个格子了".into());
        }
        if occupied.contains(&to) {
            return Err(format!("目标格 {point} 已有角色"));
        }
        let mut queue = VecDeque::from([from]);
        let mut parent = BTreeMap::from([(from, from)]);
        while let Some(p) = queue.pop_front() {
            if p == to {
                break;
            }
            for cell in map.neighbours(p, occupied) {
                if let std::collections::btree_map::Entry::Vacant(e) = parent.entry(cell) {
                    e.insert(p);
                    queue.push_back(cell);
                }
            }
        }
        let mut p = to;
        let index = path.len();
        while p != from {
            path.push(p);
            p = *parent.get(&p).ok_or("路线被挡住，找不到可走的路")?;
            if path.len() > map.step_limit() {
                return Err(format!("一次最多走 {} 格，请分两行写", map.step_limit()));
            }
        }
        path[index..].reverse();
        from = to;
    }
    Ok(path)
}
struct Reader<'a> {
    log: &'a Log,
    active: &'a [usize],
    tiles: Vec<Tile>,
    cast: Names<'a>,
    skills: Names<'a>,
    round: u32,
}
impl Reader<'_> {
    fn read(&mut self, line: &str) -> Result<Value> {
        let body = line
            .strip_prefix('【')
            .and_then(|s| s.strip_suffix('】'))
            .or_else(|| line.strip_prefix('[').and_then(|s| s.strip_suffix(']')))
            .ok_or("请用【角色:指令=内容】或 [Name:command=value]")?;
        let fields = split(body, ";；")?;
        let (who, cmd) = pair(fields[0], ":：")?;
        let (key, arg) = pair(cmd, "=＝")?;
        let command = word(key)?;
        let (actor, i) = if command == "rotate" {
            if word(who) != Ok("map") {
                return Err("请使用【地图:旋转=90】".into());
            }
            (0, 0)
        } else {
            let actor = self.cast.resolve(who)?;
            let i = self
                .active
                .iter()
                .copied()
                .find(|&i| self.log.cast[i].id == actor)
                .ok_or("行动角色未上场")?;
            (actor, i)
        };
        let mut m =
            json!({"actor":actor,"target":actor,"round":self.round,"shot":"push","ms":1800});
        match command {
            "rotate" => {
                let degrees = arg
                    .trim_end_matches('°')
                    .trim()
                    .parse::<i16>()
                    .map_err(|_| "地图旋转请填 -360 到 360 的非零整数")?;
                m["kind"] = json!("rotate");
                m["degrees"] = json!(degrees);
                m["shot"] = json!("wide");
                m["ms"] = json!(1500);
            }
            "move" => {
                let taken = self
                    .active
                    .iter()
                    .filter(|&&j| j != i)
                    .map(|&j| self.tiles[j])
                    .collect::<Vec<_>>();
                let steps = route(&self.log.map, self.tiles[i], &taken, arg)?;
                self.tiles[i] = *steps.last().ok_or("请指定目的格")?;
                m["kind"] = json!("walk");
                m["ms"] = json!((steps.len() * 420).clamp(600, 8000));
                m["path"] = json!(steps);
            }
            "say" => {
                m["kind"] = json!("say");
                m["text"] = json!(unquote(arg)?);
                m["ms"] = json!(2400);
            }
            "attack" => {
                let parts = split(arg, ",，")?;
                let [target, skill, amount] = parts.as_slice() else {
                    return Err("攻击=目标,技能,伤害（负数回血）".into());
                };
                m["kind"] = json!("attack");
                m["target"] = json!(self.cast.resolve(target)?);
                m["skill"] = json!(self.skills.resolve(skill)?);
                m["amount"] = json!(amount.parse::<i32>().map_err(|_| "伤害必须是整数")?);
            }
            "interact" => {
                let (target, gesture) = pair(arg, ",，")?;
                m["target"] = json!(self.cast.resolve(target)?);
                m["gesture"] = json!(word(gesture)?);
                m["kind"] = json!("interact");
                m["ms"] = json!(1200);
            }
            _ => return Err("可用行动：移动、对白、攻击、互动、地图旋转".into()),
        }
        let mut seen = BTreeSet::new();
        for field in &fields[1..] {
            let (k, v) = pair(field, "=＝")?;
            let key = word(k)?;
            if !seen.insert(key) {
                return Err(format!("重复参数：{k}"));
            }
            match key {
                "round" | "id" => {
                    let n = v
                        .parse::<u32>()
                        .ok()
                        .filter(|&v| v > 0 && v < u32::MAX)
                        .ok_or("回合和编号需要正整数")?;
                    m[key] = json!(n);
                    if key == "round" {
                        self.round = n;
                    }
                }
                "seconds" => {
                    let t = v.parse::<f64>().map_err(|_| "请用秒数填写时长")?;
                    if !t.is_finite()
                        || !(0.6..=if m["kind"] == "say" { 60. } else { 8. }).contains(&t)
                    {
                        return Err("时长可填 0.6–8 秒，对白最长 60 秒".into());
                    }
                    m["ms"] = json!((t * 1000.).round() as u32);
                }
                "shot" => {
                    let shot = word(v)?;
                    if !matches!(
                        shot,
                        "wide" | "orbit" | "push" | "shoulder" | "first" | "third"
                    ) {
                        return Err("镜头可用推进、环绕、全景、越肩、第一人称、第三人称".into());
                    }
                    m["shot"] = json!(shot);
                }
                "legacy" if v == "1" && m["kind"] == "attack" => m["legacy"] = json!(true),
                _ => return Err(format!("不支持参数 {k}={v}")),
            }
        }
        Ok(m)
    }
    fn format(&self, m: &Value, lang: usize) -> String {
        let label = |key: &str| local(key, lang).to_string();
        let id = |k: &str| m[k].as_u64().unwrap_or(0) as u32;
        let target = self.cast.label(id("target"));
        let (cmd, arg, ms) = match m["kind"].as_str() {
            Some("rotate") => ("rotate", m["degrees"].to_string(), 1500),
            Some("say") => ("say", m["text"].to_string(), 2400),
            Some("walk") => {
                let path = m["path"].as_array().expect("validated route");
                (
                    "move",
                    path.iter()
                        .map(|p| {
                            format!(
                                "({},{})",
                                p[0].as_i64().unwrap_or(0) + 4,
                                p[1].as_i64().unwrap_or(0) + 3
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(">"),
                    (path.len() as u32 * 420).clamp(600, 8000),
                )
            }
            Some("interact") => (
                "interact",
                format!("{target},{}", label(m["gesture"].as_str().unwrap_or("nod"))),
                1200,
            ),
            _ => (
                "attack",
                format!(
                    "{target},{},{}",
                    self.skills.label(id("skill")),
                    m["amount"].as_i64().unwrap_or(0)
                ),
                1800,
            ),
        };
        let who = if cmd == "rotate" {
            label("map")
        } else {
            self.cast.label(id("actor"))
        };
        let mut s = format!("{who}:{}={arg}", label(cmd));
        for (k, v) in [
            ("round", id("round").to_string()),
            ("seconds", (f64::from(id("ms")) / 1000.).to_string()),
            ("shot", label(m["shot"].as_str().unwrap_or("push"))),
            ("legacy", "1".to_string()),
            ("id", id("id").to_string()),
        ] {
            if (k == "round" && id("round") == 1)
                || (k == "seconds" && id("ms") == ms)
                || (k == "shot" && (cmd == "rotate" || m["shot"] == "push"))
                || (k == "legacy" && m["legacy"] != true)
            {
                continue;
            }
            s.push_str(&format!(";{}={v}", label(k)));
        }
        if matches!(lang, 0 | KO) {
            format!("[{s}]")
        } else {
            format!("【{s}】")
        }
    }
}
pub(super) fn dispatch(r: &Value) -> Result<Value> {
    let lang = match r["lang"].as_str() {
        Some("en") => 0,
        Some("ja") => 2,
        Some("zh-Hant") => 3,
        Some(tag)
            if tag
                .split(['-', '_'])
                .next()
                .is_some_and(|v| v.eq_ignore_ascii_case("ko")) =>
        {
            KO
        }
        _ => 1,
    };
    let fail = |n: usize, msg: &str| {
        let reason = msg.split_once(" 步：").map_or(msg, |pair| pair.1);
        if lang == KO {
            let hint = match reason {
                s if s.starts_with("请用 (列") => "좌표는 왼쪽 위 (1,1)부터 (열,행) 순서로 지도 안에 입력하세요.",
                s if s.starts_with("目标格") => "다른 캐릭터가 있는 칸입니다. 빈칸을 선택하세요.",
                s if s.starts_with("角色已经") => "이미 이 칸에 있습니다. 다른 칸을 선택하세요.",
                s if s.contains("路线") || s.contains("格子") || s.starts_with("一次最多") => "이동할 수 있는 칸을 선택하거나 경로를 나누세요.",
                s if s.contains("旋转") => "지도 회전은 0을 제외한 -360~360 사이의 정수로 입력하세요. 예: [지도:회전=90]",
                s if s.starts_with("镜头") => "카메라: 줌인, 선회, 전경, 어깨너머, 1인칭, 3인칭 중에서 선택하세요.",
                s if s.contains("重名") => "이름이 같은 카드가 있습니다. #번호로 지정하세요.",
                s if s.contains("没有找到") || s.contains("未上场") => "출전 캐릭터와 카드 이름 또는 #번호를 확인하세요.",
                s if s.contains("技能卡") => "캐릭터 카드에서 사용할 스킬을 먼저 선택하세요.",
                s if s.contains("编号重复") => "번호가 중복됩니다. 복사한 줄에서 번호를 지우세요.",
                s if s.contains("回合不能倒退") => "턴을 이전보다 작게 지정할 수 없습니다. 턴, 시간, 피해량을 확인하세요.",
                s if s.contains("回合") => "턴과 번호는 양의 정수로 입력하세요.",
                s if s.contains("秒") => "시간은 0.6~8초로 입력하세요. 대사는 최대 60초입니다.",
                s if s.contains("伤害") => "공격=대상,스킬,피해량 형식으로 입력하세요. 피해량은 정수이며 음수는 회복입니다.",
                s if s.contains("互动") => "다른 캐릭터와 동작(끄덕이기, 인사, 환호)을 지정하세요.",
                s if s.contains("单句对白") => "대사는 한 줄에 1~120자로 입력하세요.",
                s if s.contains("4096") => "행동은 최대 160개, 한 줄은 최대 4096바이트입니다.",
                s if s.contains("10 分钟") => "전투가 10분을 초과합니다. 두 부분으로 나누세요.",
                _ => "명령어, 매개변수와 따옴표를 확인하세요. 예: [#1:대사=\"안녕!\"]",
            };
            return format!("{n}행: {hint}");
        }
        let hint = if reason.starts_with("请用 (列") {
            [
                "Use (column,row) inside the grid, starting at (1,1).",
                "座標は左上の (1,1) から (列,行) で指定してください。",
                "座標由左上角 (1,1) 起，先列後行。",
            ]
        } else if reason.contains("格") || reason.contains("路线") {
            [
                "Choose a reachable empty cell or split the route.",
                "移動できる空きマスを選ぶか、経路を分割してください。",
                "請選可到達的空格，或分段移動。",
            ]
        } else if reason.contains("未上场")
            || reason.contains("没有找到")
            || reason.contains("重名")
            || reason.contains("技能卡")
        {
            [
                "Check the lineup, names, #IDs and equipped skills.",
                "出撃メンバー、名前、#番号と所持スキルを確認してください。",
                "請檢查上場名單、名稱、#編號和持有技能。",
            ]
        } else if reason.contains("编号重复") {
            [
                "Duplicate ID. Remove the ID from copied lines.",
                "番号が重複しています。コピーした行の番号を削除してください。",
                "編號重複，複製指令時可去掉編號。",
            ]
        } else if reason.contains("回合") || reason.contains("秒") || reason.contains("伤害") {
            [
                "Check the round, duration and integer damage.",
                "ターン、秒数とダメージの整数値を確認してください。",
                "請檢查回合、秒數和傷害整數值。",
            ]
        } else {
            [
                "Check the action, arguments and quotes. Example: [#1:say=\"Hi!\"]",
                "指令、引数、引用符を確認してください。例：【#1:台詞=\"こんにちは\"】",
                "請檢查指令、參數和引號。例：【#1:對白=\"你好\"】",
            ]
        };
        match lang {
            0 => format!("Line {n}: {} ({reason})", hint[0]),
            2 => format!("{n} 行目：{} ({reason})", hint[1]),
            3 => format!("第 {n} 行：{} ({reason})", hint[2]),
            _ => format!("第 {n} 行：{reason}"),
        }
    };
    let base = parse(&r["log"])?;
    let log = &base.log;
    let mut reader = Reader {
        log,
        active: &base.active,
        tiles: log.cast.iter().map(|a| [a.x, a.z]).collect(),
        cast: Names(log.cast.iter().map(|a| (a.id, a.name.as_str())).collect()),
        skills: Names(log.skills.iter().map(|k| (k.id, k.name.as_str())).collect()),
        round: 1,
    };
    let mut moves = Vec::new();
    if let Some(source) = r["text"].as_str() {
        if source.len() > 256 * 1024 {
            return Err(if lang == KO {
                "전투 스크립트가 256 KB를 초과합니다."
            } else {
                "战斗脚本超过 256 KB"
            }
            .into());
        }
        let mut lines = Vec::new();
        let mut ids = BTreeSet::new();
        for (i, line) in source.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            if moves.len() >= MAX_ACTIONS || line.len() > 4096 {
                return Err(fail(i + 1, "最多 160 条行动，每行不超过 4096 字节"));
            }
            let m = reader.read(line).map_err(|e| fail(i + 1, &e))?;
            if let Some(id) = m["id"].as_u64() {
                if !ids.insert(id) {
                    return Err(fail(i + 1, "编号重复。复制指令时可去掉编号"));
                }
            }
            moves.push(m);
            lines.push(i + 1);
        }
        let mut next = 1;
        for m in &mut moves {
            if m["id"].is_null() {
                while ids.contains(&next) {
                    next += 1
                }
                m["id"] = json!(next);
                next += 1;
            }
        }
        let mut copy = r["log"].clone();
        copy["moves"] = json!(moves);
        if let Err(e) = validate(&copy) {
            let n = e
                .strip_prefix("第 ")
                .and_then(|s| s.split_once(" 步："))
                .and_then(|(n, _)| n.parse::<usize>().ok())
                .unwrap_or(moves.len());
            return Err(fail(
                lines.get(n.saturating_sub(1)).copied().unwrap_or(1),
                &e,
            ));
        }
    } else {
        moves = r["log"]["moves"]
            .as_array()
            .ok_or("请提供战斗记录")?
            .clone();
    }
    let text = moves
        .iter()
        .map(|m| reader.format(m, lang))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(
        json!({"text":text,"moves":moves,"actors":reader.cast.0.iter().map(|x|reader.cast.label(x.0)).collect::<Vec<_>>(),"skills":reader.skills.0.iter().map(|x|reader.skills.label(x.0)).collect::<Vec<_>>()}),
    )
}
