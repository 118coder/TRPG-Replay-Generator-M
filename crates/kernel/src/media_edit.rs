//! 编辑器用的媒体定义 / 角色表 op：JSON 进出，`start/end` 相对传入 `text` 开头按 UTF-16 计数，
//! 前端 `text.slice(start,end)` 可直接用。解析复用 `media.rs` 同一套分词与取值，与内核编译一份真值。
use crate::error::Diagnostics;
use crate::media;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::OnceLock;

type R = Result<Value, String>;

fn cached(slot: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    slot.get_or_init(|| Regex::new(pattern).unwrap())
}
fn re_name_line() -> &'static Regex {
    static S: OnceLock<Regex> = OnceLock::new();
    cached(&S, r"^([^=]+?)\s*=")
}
fn re_type_def() -> &'static Regex {
    static S: OnceLock<Regex> = OnceLock::new();
    cached(&S, r"=\s*([A-Za-z_][A-Za-z0-9_]*)\s*\(")
}
fn re_pos_body() -> &'static Regex {
    static S: OnceLock<Regex> = OnceLock::new();
    cached(&S, r"=\s*[A-Za-z_][A-Za-z0-9_]*\s*\([^)]*\)")
}
fn re_type_tail() -> &'static Regex {
    static S: OnceLock<Regex> = OnceLock::new();
    cached(&S, r",\s*type\s*=\s*'[^']*'")
}
fn re_type_head() -> &'static Regex {
    static S: OnceLock<Regex> = OnceLock::new();
    cached(&S, r"type\s*=\s*'[^']*'\s*,\s*")
}

fn text_of<'a>(v: &'a Value, k: &str, d: &'a str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or(d)
}
/// 与 JS `String.trim()` 一致：Rust 不把 BOM 当空白，这里额外剥掉。
fn js_trim(s: &str) -> &str {
    let t = s.trim();
    t.strip_prefix('\u{feff}').unwrap_or(t).trim()
}
/// JS `String(x)`：null/undefined → ''，数组 join 时元素也按此规则。
fn js_string(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

// ---------------- 默认值表 ----------------

/// 官方 `ScriptParser.type_keyword_default` 顺序照抄；内核与前端的唯一来源。
fn defaults() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| {
        json!({
            "Pos": [["pos", [100, 100]]],
            "FreePos": [["pos", [100, 100]]],
            "PosGrid": [["pos", [100, 100]], ["end", [300, 300]], ["x_step", 2], ["y_step", 2]],
            "BezierCurve": [["pos", [100, 100]], ["control_left", [[100, 100]]], ["control_right", [[-100, -100]]], ["anchor", [[400, 400]]], ["frame_point", [30]], ["speed_formula", ["linear"]]],
            "Text": [["fontfile", ""], ["fontsize", 40], ["color", [0, 0, 0, 255]], ["line_limit", 20], ["label_color", "Lavender"]],
            "StrokeText": [["fontfile", ""], ["fontsize", 40], ["color", [0, 0, 0, 255]], ["line_limit", 20], ["edge_color", [255, 255, 255, 255]], ["edge_width", 1], ["projection", "C"], ["label_color", "Lavender"]],
            "RichText": [["fontfile", ""], ["fontsize", 40], ["color", [0, 0, 0, 255]], ["line_limit", 20], ["scale", 1], ["sub_key", ["Key1"]], ["sub_icon", ["@/icon_sample.png"]], ["label_color", "Lavender"]],
            "HPLabel": [["fontfile", ""], ["fontsize", 40], ["color", [0, 0, 0, 255]], ["marker", "A/B"], ["fg_path", ""], ["bg_path", ""], ["align", "left"], ["width", 0], ["repeat", 2], ["label_color", "Lavender"]],
            "Bubble": [["filepath", null], ["scale", 1], ["Main_Text", null], ["Header_Text", null], ["pos", [0, 0]], ["mt_pos", [100, 100]], ["mt_rotate", 0], ["ht_pos", [0, 0]], ["ht_rotate", 0], ["ht_target", "Name"], ["align", "left"], ["vertical_align", "top"], ["head_align", "left"], ["line_distance", 1.5], ["line_num_est", 4], ["label_color", "Lavender"]],
            "Balloon": [["filepath", null], ["scale", 1], ["Main_Text", null], ["Header_Text", [null]], ["pos", [0, 0]], ["mt_pos", [100, 100]], ["mt_rotate", 0], ["ht_pos", [[0, 0]]], ["ht_rotate", [0]], ["ht_target", ["Name"]], ["align", "left"], ["vertical_align", "top"], ["head_align", ["left"]], ["line_distance", 1.5], ["line_num_est", 4], ["label_color", "Lavender"]],
            "DynamicBubble": [["filepath", null], ["scale", 1], ["Main_Text", null], ["Header_Text", null], ["pos", [0, 0]], ["mt_pos", [100, 100]], ["mt_end", [200, 200]], ["ht_pos", [0, 0]], ["ht_target", "Name"], ["fill_mode", "stretch"], ["fit_axis", "free"], ["line_distance", 1.5], ["label_color", "Lavender"]],
            "ChatWindow": [["filepath", null], ["scale", 1], ["sub_key", ["Key1"]], ["sub_Bubble", [null]], ["sub_Anime", [null]], ["sub_align", ["left"]], ["pos", [0, 0]], ["sub_pos", [100, 100]], ["sub_end", [200, 200]], ["am_left", 50], ["am_right", 250], ["sub_distance", 0], ["label_color", "Lavender"]],
            "Background": [["filepath", "black"], ["scale", 1], ["pos", [0, 0]], ["label_color", "Lavender"]],
            "Animation": [["filepath", ""], ["scale", 1], ["pos", [100, 100]], ["tick", 1], ["loop", true], ["label_color", "Lavender"]],
            "Sprite": [["filepath", ""], ["eyepath", null], ["mouthpath", null], ["scale", 1], ["pos", [100, 100]], ["tick", 1], ["blink_mean", 4], ["blink_std", 1], ["label_color", "Lavender"]],
            "Audio": [["filepath", ""], ["volume", 100], ["label_color", "Caribbean"]],
            "BGM": [["filepath", ""], ["volume", 100], ["loop", true], ["label_color", "Caribbean"]],
        })
    })
}

// ---------------- 媒体定义 ----------------

/// 解析一行媒体定义为 op 结果里的 `def`；`raw_line` 是 `text` 中第 `line` 行的原文切片，
/// `line_u16` 是该行起点的 UTF-16 偏移。
fn def_of_line(
    raw_line: &str,
    line: usize,
    line_u16: usize,
    diag: &mut Diagnostics,
) -> Option<Value> {
    let t = js_trim(raw_line);
    let cap = media::re_def().captures(t)?;
    let name = cap.get(1)?.as_str();
    let media_type = cap.get(2)?.as_str();
    let body = cap.get(3)?.as_str();
    let view = media::scan_args(media_type, body, diag, line + 1, 0);
    let args: Vec<Value> = view
        .items
        .iter()
        .map(|it| {
            // 原文切片与 raw_line 同缓冲区，按指针差算字节偏移再折成 UTF-16
            let off = it.raw.as_ptr() as usize - raw_line.as_ptr() as usize;
            let start = line_u16 + raw_line[..off].encode_utf16().count();
            json!({
                "key": it.key,
                "raw": it.raw,
                "start": start,
                "end": start + it.raw.encode_utf16().count(),
                "value": it.value,
            })
        })
        .collect();
    Some(json!({
        "name": name,
        "type": media_type,
        "line": line,
        "args": args,
        "named": view.named,
    }))
}

fn parse_defs(text: &str) -> Value {
    let mut defs = vec![];
    let mut bad = vec![];
    let mut diag = Diagnostics::default();
    let mut line_u16 = 0usize;
    for (i, raw) in text.split('\n').enumerate() {
        let t = js_trim(raw);
        if !t.is_empty() && !t.starts_with('#') {
            match def_of_line(raw, i, line_u16, &mut diag) {
                Some(d) => defs.push(d),
                None => bad.push(json!({"line": i, "text": t})),
            }
        }
        line_u16 += raw.encode_utf16().count() + 1;
    }
    json!({ "defs": defs, "bad": bad, "defaults": defaults() })
}

/// 与前端原 `ser` 一致：null→None；纯数字数组→(a,b) 否则 [a,b]；bool→True/False；
/// 数字 roundTo 3 位；'$x'→x；'NA' 带引号；其它字符串单引号包裹并转义 \'；嵌套实例按内核 value_export。
fn ser(v: &Value) -> String {
    match v {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(n) => num_str(n),
        Value::String(s) => {
            if let Some(rest) = s.strip_prefix('$') {
                rest.to_string()
            } else if s == "NA" {
                "'NA'".into()
            } else {
                format!("'{}'", s.replace('\'', "\\'"))
            }
        }
        Value::Array(a) => {
            let nums = !a.is_empty() && a.iter().all(Value::is_number);
            let items: Vec<String> = a.iter().map(ser).collect();
            if nums {
                format!("({})", items.join(","))
            } else {
                format!("[{}]", items.join(","))
            }
        }
        Value::Object(_) => media::value_to_string(v),
    }
}

fn num_str(n: &serde_json::Number) -> String {
    if let Some(i) = n.as_i64() {
        return i.to_string();
    }
    if let Some(u) = n.as_u64() {
        return u.to_string();
    }
    // JS `Math.round(x*1000)/1000`
    let r = (n.as_f64().unwrap_or(0.0) * 1000.0 + 0.5).floor() / 1000.0;
    format!("{}", r)
}

/// 与前端 `argRange` 同义：行内首个 '(' 到最后一个 ')' 为实参体，返回 key 最后一次出现的 raw 字节区间。
fn arg_range(line: &str, key: &str) -> Option<(usize, usize)> {
    let open = line.find('(')?;
    let close = line.rfind(')')?;
    let body = if close > open { &line[open + 1..close] } else { "" };
    let media_type = line[..open].rsplit('=').next().unwrap_or("").trim();
    let mut diag = Diagnostics::default();
    let view = media::scan_args(media_type, body, &mut diag, 0, 0);
    let it = view.items.iter().rev().find(|it| it.key == Some(key))?;
    let start = it.raw.as_ptr() as usize - line.as_ptr() as usize;
    Some((start, start + it.raw.len()))
}

/// 原版不接受 `type='X'` 冗余参数：删掉（含相邻逗号），顺序与规则照抄前端正则。
fn strip_type_arg(line: &str) -> String {
    let s = re_type_tail().replace_all(line, |_: &regex::Captures| "");
    re_type_head().replace_all(s.as_ref(), |_: &regex::Captures| "").into_owned()
}

fn patch_arg(r: &Value) -> R {
    let text = text_of(r, "text", "");
    let name = text_of(r, "name", "");
    let key = r.get("key").and_then(Value::as_str).filter(|k| !k.is_empty());
    let value = r.get("value").unwrap_or(&Value::Null);
    let new_type = r.get("type").and_then(Value::as_str).filter(|t| !t.is_empty());
    let lines: Vec<&str> = text.split('\n').collect();
    let hit = lines.iter().position(|l| {
        re_name_line()
            .captures(l)
            .is_some_and(|c| js_trim(&c[1]) == name)
    });
    let Some(hit) = hit else {
        return Ok(json!({ "text": text, "def": null }));
    };
    let mut line = lines[hit].to_string();
    if let Some(t) = new_type {
        line = re_type_def()
            .replacen(&line, 1, |_: &regex::Captures| format!("= {}(", t))
            .into_owned();
        line = strip_type_arg(&line);
    }
    let mtype = re_type_def()
        .captures(&line)
        .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
        .unwrap_or_default();
    let finish = |line: String| {
        let mut out = lines.clone();
        out[hit] = line.as_str();
        let text = out.join("\n");
        let line_u16: usize = lines[..hit].iter().map(|l| l.encode_utf16().count() + 1).sum();
        let mut diag = Diagnostics::default();
        let def = def_of_line(line.as_str(), hit, line_u16, &mut diag);
        json!({ "text": text, "def": def })
    };
    // Pos/FreePos 原版只接受位置参数：FreePos(988,121)，不能写 pos=(...)
    if let Some(k) = &key {
        if mtype == "Pos" || mtype == "FreePos" {
            if *k == "pos" && !value.is_null() {
                let args = match value {
                    Value::Array(a) => a.iter().map(js_string).collect::<Vec<_>>().join(","),
                    other => js_string(other),
                };
                line = re_pos_body()
                    .replacen(&line, 1, |_: &regex::Captures| format!("= {}({})", mtype, args))
                    .into_owned();
            }
            return Ok(finish(line));
        }
    }
    if !line.contains('(') || !line.contains(')') {
        // 不是媒体定义行（没有括号）：原样返回，不追加
        return Ok(json!({ "text": text, "def": null }));
    }
    if let Some(k) = &key {
        match arg_range(&line, k) {
            Some((s, e)) => line = format!("{}{}{}", &line[..s], ser(value), &line[e..]),
            None => {
                // 在最后一个 ')' 前追加 `,key=ser(value)`；已有尾逗号则不重复加
                let close = line.rfind(')').unwrap();
                let pre = line[..close].trim_end().to_string();
                let comma = if pre.ends_with(',') { "" } else { "," };
                line = format!("{}{}{}={}{}", pre, comma, k, ser(value), &line[close..]);
            }
        }
    }
    // 渐进规范化：任何一次编辑都顺手清掉原版不支持的 type='X' 冗余参数
    line = strip_type_arg(&line);
    Ok(finish(line))
}

// ---------------- 角色表 ----------------

const STD: &[(&str, &str)] = &[
    ("Name", "init"),
    ("Subtype", "init"),
    ("Animation", "NA"),
    ("Bubble", "NA"),
    ("Voice", "NA"),
    ("SpeechRate", "0"),
    ("PitchRate", "0"),
];
fn std_default(col: &str) -> &'static str {
    STD.iter().find(|(c, _)| *c == col).map(|(_, d)| *d).unwrap_or("init")
}

struct Line {
    cells: Vec<String>,
    cr: bool,
    blank: bool,
}
impl Line {
    fn parse(l: &str) -> Self {
        let core = l.strip_suffix('\r').unwrap_or(l);
        let core = core.strip_prefix('\u{feff}').unwrap_or(core);
        Line {
            cells: core.split('\t').map(str::to_owned).collect(),
            cr: l.ends_with('\r'),
            blank: core.trim().is_empty(),
        }
    }
    fn render(&self) -> String {
        let mut s = self.cells.join("\t");
        if self.cr {
            s.push('\r');
        }
        s
    }
}

/// 单行匹配：Name 精确匹配，Subtype 空串按 'default'；whole 只看 Name。
fn row_matches(cells: &[String], ni: usize, si: usize, name: &str, subtype: Option<&str>, whole: bool) -> bool {
    let cell = |i: usize| cells.get(i).map(String::as_str).unwrap_or("");
    if cell(ni) != name {
        return false;
    }
    if whole {
        return true;
    }
    let sub = cell(si);
    let sub = if sub.is_empty() { "default" } else { sub };
    sub == subtype.filter(|s| !s.is_empty()).unwrap_or("default")
}

struct Tsv {
    lines: Vec<Line>,
    head: Option<usize>,
    columns: Vec<String>,
}
impl Tsv {
    fn parse(text: &str) -> Self {
        let lines: Vec<Line> = text.split('\n').map(Line::parse).collect();
        let head = lines.iter().position(|l| !l.blank);
        let columns = head
            .map(|h| lines[h].cells.iter().map(|c| c.trim().to_string()).collect())
            .unwrap_or_else(|| STD.iter().map(|(c, _)| c.to_string()).collect());
        Tsv { lines, head, columns }
    }
    fn render(&self) -> String {
        self.lines.iter().map(Line::render).collect::<Vec<_>>().join("\n")
    }
    /// 表头之后的非空行
    fn data_rows(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.lines.len()).filter(move |&i| self.head.is_some_and(|h| i > h) && !self.lines[i].blank)
    }
    fn col(&self, name: &str, fallback: usize) -> usize {
        self.columns.iter().position(|c| c == name).unwrap_or(fallback)
    }
    fn cell(&self, i: usize, col: usize) -> &str {
        self.lines[i].cells.get(col).map(String::as_str).unwrap_or("")
    }
    /// 与前端一致：Name 精确匹配，Subtype 空串按 'default'；whole 只看 Name
    fn matches(&self, i: usize, name: &str, subtype: Option<&str>, whole: bool) -> bool {
        row_matches(&self.lines[i].cells, self.col("Name", 0), self.col("Subtype", 1), name, subtype, whole)
    }
    /// 表头缺标准列时按 ensureCharHead 补齐（Animation/Bubble/Voice→NA，SpeechRate/PitchRate→0，其它→init）
    fn ensure_std(&mut self) {
        if self.head.is_none() {
            self.lines[0] = Line {
                cells: STD.iter().map(|(c, _)| c.to_string()).collect(),
                cr: false,
                blank: false,
            };
            self.head = Some(0);
            self.columns = STD.iter().map(|(c, _)| c.to_string()).collect();
        }
        let h = self.head.unwrap_or(0);
        for &(col, def) in STD {
            if self.columns.iter().any(|c| c == col) {
                continue;
            }
            self.columns.push(col.to_string());
            self.pad_rows(self.columns.len(), def);
        }
        self.lines[h].cells = self.columns.clone();
    }
    /// 每个数据行补到 n 列，新列填 fill
    fn pad_rows(&mut self, n: usize, fill: &str) {
        let head = self.head.unwrap_or(0);
        for i in 0..self.lines.len() {
            if i <= head || self.lines[i].blank {
                continue;
            }
            let row = &mut self.lines[i].cells;
            while row.len() < n - 1 {
                row.push(String::new());
            }
            row.push(fill.to_string());
        }
    }
    fn add_column(&mut self, name: &str, fill: &str) {
        self.columns.push(name.to_string());
        self.pad_rows(self.columns.len(), fill);
        self.lines[self.head.unwrap_or(0)].cells = self.columns.clone();
    }
}

fn chars_parse(text: &str) -> Value {
    let t = Tsv::parse(text);
    let (ni, si) = (t.col("Name", 0), t.col("Subtype", 1));
    let rows: Vec<Value> = t
        .data_rows()
        .map(|i| {
            let cells: Map<String, Value> = t
                .columns
                .iter()
                .enumerate()
                .map(|(j, c)| (c.clone(), json!(t.cell(i, j))))
                .collect();
            let sub = t.cell(i, si);
            json!({
                "cells": cells,
                "line": i,
                "name": t.cell(i, ni),
                "subtype": if sub.is_empty() { "default" } else { sub },
            })
        })
        .collect();
    match t.head {
        Some(_) => json!({ "columns": t.columns, "rows": rows, "ok": true }),
        None => json!({ "columns": t.columns, "rows": [], "ok": false, "error": "角色表为空" }),
    }
}

fn chars_patch_cell(r: &Value) -> Value {
    let text = text_of(r, "text", "");
    let name = text_of(r, "name", "");
    let subtype = r.get("subtype").and_then(Value::as_str);
    let key = text_of(r, "key", "");
    let value = r.get("value").unwrap_or(&Value::Null);
    let mut t = Tsv::parse(text);
    t.ensure_std();
    if !t.columns.iter().any(|c| c == key) {
        t.add_column(key, "");
    }
    let ci = t.columns.iter().position(|c| c == key).unwrap_or(usize::MAX);
    let Some(ri) = t.data_rows().find(|&i| t.matches(i, name, subtype, false)) else {
        return json!({ "text": text, "ok": false });
    };
    let row = &mut t.lines[ri].cells;
    while row.len() < t.columns.len() {
        row.push(String::new());
    }
    row[ci] = if value.is_null() { String::new() } else { js_string(value) };
    json!({ "text": t.render(), "ok": true })
}

fn chars_add_row(r: &Value) -> Value {
    let name = text_of(r, "name", "");
    let subtype = r
        .get("subtype")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or("default");
    let over = r.get("cells").and_then(Value::as_object);
    let mut t = Tsv::parse(text_of(r, "text", ""));
    t.ensure_std();
    let cells: Vec<String> = t
        .columns
        .iter()
        .map(|c| {
            if c == "Name" {
                return name.to_string();
            }
            if c == "Subtype" {
                return subtype.to_string();
            }
            match over.and_then(|m| m.get(c)).filter(|v| !v.is_null()) {
                Some(v) => js_string(v),
                None => std_default(c).to_string(),
            }
        })
        .collect();
    t.lines.push(Line {
        cells,
        cr: false,
        blank: false,
    });
    json!({ "text": t.render(), "ok": true, "subtype": subtype })
}

fn chars_delete_rows(r: &Value) -> Value {
    let text = text_of(r, "text", "");
    let name = text_of(r, "name", "");
    let subtype = r.get("subtype").and_then(Value::as_str);
    let whole = r.get("whole").and_then(Value::as_bool).unwrap_or(false);
    let mut t = Tsv::parse(text);
    let before = t.lines.len();
    let (head, ni, si) = (t.head, t.col("Name", 0), t.col("Subtype", 1));
    let mut idx = 0usize;
    t.lines.retain(|l| {
        let i = idx;
        idx += 1;
        !(head.is_some_and(|h| i > h) && !l.blank && row_matches(&l.cells, ni, si, name, subtype, whole))
    });
    let ok = t.lines.len() < before;
    json!({ "text": if ok { t.render() } else { text.to_string() }, "ok": ok })
}

fn chars_add_column(r: &Value) -> Value {
    let text = text_of(r, "text", "");
    let name = text_of(r, "name", "").trim();
    let fail = |error: &str| json!({ "text": text, "ok": false, "error": error });
    if name.is_empty() {
        return fail("请输入自定义列名");
    }
    if name.contains(['\t', '\r', '\n']) {
        return fail("列名不能包含制表符或换行");
    }
    let mut t = Tsv::parse(text);
    if t.head.is_none() {
        return fail("角色表为空");
    }
    if STD.iter().any(|(c, _)| *c == name) || t.columns.iter().any(|c| c == name) {
        return fail("这个列名已经使用过了！");
    }
    t.add_column(name, "init");
    json!({ "text": t.render(), "ok": true })
}

fn chars_delete_column(r: &Value) -> Value {
    let text = text_of(r, "text", "");
    let name = text_of(r, "name", "").trim();
    let fail = |error: &str| json!({ "text": text, "ok": false, "error": error });
    if STD.iter().any(|(c, _)| *c == name) {
        return fail("固定列不能删除");
    }
    let mut t = Tsv::parse(text);
    let Some(h) = t.head else {
        return fail("角色表为空");
    };
    let Some(ci) = t.columns.iter().position(|c| c == name) else {
        return fail("没有这个自定义列");
    };
    t.columns.remove(ci);
    t.lines[h].cells = t.columns.clone();
    let rows: Vec<usize> = t.data_rows().collect();
    for i in rows {
        if ci < t.lines[i].cells.len() {
            t.lines[i].cells.remove(ci);
        }
    }
    json!({ "text": t.render(), "ok": true })
}

/// `chars.ensureHead`：补齐标准列并给已有行补默认值（动画/气泡/声音→NA，语速/音调→0，其它→init）。
/// 行数组与表头由调用方传入/接收，原值（含空串与不规则列数）保持不动。
fn chars_ensure_head(r: &Value) -> Value {
    let mut lines: Vec<String> = match r.get("lines").and_then(Value::as_array) {
        Some(arr) => arr.iter().map(js_string).collect(),
        None => text_of(r, "text", "")
            .split('\n')
            .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
            .filter(|l| !l.is_empty())
            .collect(),
    };
    if lines.is_empty() {
        lines.push(STD.iter().map(|(c, _)| *c).collect::<Vec<_>>().join("\t"));
    }
    let mut head: Vec<String> = lines[0].split('\t').map(|h| h.trim().to_string()).collect();
    for &(col, def) in STD {
        if head.iter().any(|h| h == col) {
            continue;
        }
        head.push(col.to_string());
        for line in lines.iter_mut().skip(1) {
            let mut cells: Vec<String> = line.split('\t').map(str::to_string).collect();
            while cells.len() < head.len() - 1 {
                cells.push(String::new());
            }
            cells.push(def.to_string());
            *line = cells.join("\t");
        }
    }
    lines[0] = head.join("\t");
    json!({ "lines": lines, "head": head })
}

/// `media.*` / `chars.*` op：与其它规则 op 同一套 JSON 协议，服务端与 WASM 共用。
pub fn dispatch(op: &str, r: &serde_json::Value) -> Result<serde_json::Value, String> {
    match op {
        "media.parseDefs" => Ok(parse_defs(text_of(r, "text", ""))),
        "media.defaults" => Ok(match r.get("type").and_then(Value::as_str) {
            Some(t) => defaults().get(t).cloned().unwrap_or_else(|| json!([])),
            None => defaults().clone(),
        }),
        "media.ser" => Ok(Value::String(ser(r.get("value").unwrap_or(&Value::Null)))),
        "media.patchArg" => patch_arg(r),
        "chars.parse" => Ok(chars_parse(text_of(r, "text", ""))),
        "chars.patchCell" => Ok(chars_patch_cell(r)),
        "chars.addRow" => Ok(chars_add_row(r)),
        "chars.deleteRows" => Ok(chars_delete_rows(r)),
        "chars.addColumn" => Ok(chars_add_column(r)),
        "chars.deleteColumn" => Ok(chars_delete_column(r)),
        "chars.ensureHead" => Ok(chars_ensure_head(r)),
        _ => Err("不支持的内核规则操作".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(op: &str, r: Value) -> Value {
        dispatch(op, &r).unwrap()
    }
    /// 按 UTF-16 偏移切片（等价 JS `text.slice(start,end)`）
    fn u16_slice(text: &str, start: usize, end: usize) -> String {
        String::from_utf16(&text.encode_utf16().skip(start).take(end - start).collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn parse_defs_utf16_offsets_survive_cjk_and_emoji() {
        let text = "\u{feff}# 背景😀 = Background('忽略.png')\n背景😀 = Background(filepath='图😀片,1.png', scale=1.5,Main_Text=$文本A)\n";
        let v = call("media.parseDefs", json!({ "text": text }));
        let defs = v["defs"].as_array().unwrap();
        assert_eq!(defs.len(), 1);
        assert_eq!(defs[0]["name"], "背景😀");
        assert_eq!(defs[0]["line"], 1);
        let args = defs[0]["args"].as_array().unwrap();
        assert_eq!(args.len(), 3);
        for a in args {
            let (s, e) = (a["start"].as_u64().unwrap() as usize, a["end"].as_u64().unwrap() as usize);
            assert_eq!(u16_slice(text, s, e), a["raw"].as_str().unwrap());
        }
        assert_eq!(args[0]["raw"], "'图😀片,1.png'");
        assert_eq!(args[0]["value"], "图😀片,1.png");
        assert_eq!(args[1]["key"], "scale");
        assert_eq!(args[1]["value"], 1.5);
        assert_eq!(args[2]["key"], "Main_Text");
        assert_eq!(args[2]["value"], "$文本A");
        assert_eq!(defs[0]["named"]["filepath"], "图😀片,1.png");
        // 解析不了的行不静默丢
        let bad = call("media.parseDefs", json!({ "text": "\n我的 背景 = Background(filepath='a')\n点 = 点[0,1]\n" }));
        let bad_lines: Vec<(u64, &str)> = bad["bad"].as_array().unwrap().iter().map(|b| (b["line"].as_u64().unwrap(), b["text"].as_str().unwrap())).collect();
        assert_eq!(bad_lines, [(1, "我的 背景 = Background(filepath='a')"), (2, "点 = 点[0,1]")]);
        assert!(bad["defs"].as_array().unwrap().is_empty());
    }

    #[test]
    fn positional_args_map_by_type_keyword_position() {
        let v = call("media.parseDefs", json!({ "text": "bg = Background('a.png', 1, (0,0), pos=(9,9))\n点 = FreePos(988,121)\n" }));
        let defs = v["defs"].as_array().unwrap();
        let keys: Vec<Option<&str>> = defs[0]["args"].as_array().unwrap().iter().map(|a| a["key"].as_str()).collect();
        assert_eq!(keys, [Some("filepath"), Some("scale"), Some("pos"), Some("pos")]);
        assert_eq!(defs[0]["named"]["filepath"], "a.png");
        assert_eq!(defs[0]["named"]["pos"], json!([9, 9]), "同名 key 以后出现为准");
        let pos_keys: Vec<Option<&str>> = defs[1]["args"].as_array().unwrap().iter().map(|a| a["key"].as_str()).collect();
        assert_eq!(pos_keys, [None, None], "Pos/FreePos 位置参数 key 为 null");
        assert_eq!(defs[1]["named"]["pos"], json!([988, 121]));
    }

    #[test]
    fn patch_arg_replaces_appends_and_normalizes() {
        let text = "bg = Background( filepath='a.png' ,scale=1,pos=(0,0))\n点 = FreePos(988,121)\n泡 = Bubble(filepath='x',type='Bubble',scale=2)\n";
        let r = call("media.patchArg", json!({ "text": text, "name": "bg", "key": "filepath", "value": "b.png" }));
        assert_eq!(r["text"], "bg = Background( filepath='b.png' ,scale=1,pos=(0,0))\n点 = FreePos(988,121)\n泡 = Bubble(filepath='x',type='Bubble',scale=2)\n");
        assert_eq!(r["def"]["named"]["filepath"], "b.png");
        let r = call("media.patchArg", json!({ "text": r["text"], "name": "bg", "key": "label_color", "value": "Rose" }));
        assert_eq!(r["text"].as_str().unwrap().lines().next(), Some("bg = Background( filepath='b.png' ,scale=1,pos=(0,0),label_color='Rose')"));
        let r = call("media.patchArg", json!({ "text": "bg = Background(filepath='a',)", "name": "bg", "key": "scale", "value": 1 }));
        assert_eq!(r["text"], "bg = Background(filepath='a',scale=1)", "已有尾逗号不重复加");
        // Pos/FreePos 只写位置参数；其它 key 原样
        let r = call("media.patchArg", json!({ "text": text, "name": "点", "key": "pos", "value": [1, 2] }));
        assert_eq!(r["text"].as_str().unwrap().lines().nth(1), Some("点 = FreePos(1,2)"));
        let r = call("media.patchArg", json!({ "text": text, "name": "点", "key": "scale", "value": 2 }));
        assert_eq!(r["text"], text);
        // 顺手清掉 type='X'；传 type 改类型名
        let r = call("media.patchArg", json!({ "text": text, "name": "泡", "key": "scale", "value": 3 }));
        assert_eq!(r["text"].as_str().unwrap().lines().nth(2), Some("泡 = Bubble(filepath='x',scale=3)"));
        let r = call("media.patchArg", json!({ "text": "泡 = Bubble(filepath='x',type='Bubble')", "name": "泡", "key": null, "value": null, "type": "DynamicBubble" }));
        assert_eq!(r["text"], "泡 = DynamicBubble(filepath='x')");
        // 找不到 name 行：def 为 null、text 原样
        let r = call("media.patchArg", json!({ "text": text, "name": "不存在", "key": "scale", "value": 1 }));
        assert!(r["def"].is_null());
        assert_eq!(r["text"], text);
    }

    #[test]
    fn ser_matches_frontend_rules() {
        let s = |v: Value| call("media.ser", json!({ "value": v })).as_str().unwrap().to_string();
        assert_eq!(s(Value::Null), "None");
        assert_eq!(s(json!(true)), "True");
        assert_eq!(s(json!(false)), "False");
        assert_eq!(s(json!(1.23456)), "1.235");
        assert_eq!(s(json!(100)), "100");
        assert_eq!(s(json!("$Foo")), "Foo");
        assert_eq!(s(json!("NA")), "'NA'");
        assert_eq!(s(json!("it's")), "'it\\'s'");
        assert_eq!(s(json!("left")), "'left'");
        assert_eq!(s(json!([1, 2, 3])), "(1,2,3)");
        assert_eq!(s(json!(["a", 1])), "['a',1]");
        assert_eq!(s(json!([[100, 100]])), "[(100,100)]");
        assert_eq!(s(json!([null])), "[None]");
        assert_eq!(s(json!([])), "[]");
        assert_eq!(s(json!({"type": "Text", "fontsize": 42})), "Text(fontsize=42)");
    }

    #[test]
    fn defaults_table_is_complete_and_ordered() {
        let all = call("media.defaults", json!({}));
        let keys: Vec<&str> = all.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        assert_eq!(keys, ["Pos", "FreePos", "PosGrid", "BezierCurve", "Text", "StrokeText", "RichText", "HPLabel", "Bubble", "Balloon", "DynamicBubble", "ChatWindow", "Background", "Animation", "Sprite", "Audio", "BGM"]);
        assert_eq!(all["Bubble"].as_array().unwrap().len(), 16);
        assert_eq!(all["Bubble"][0], json!(["filepath", null]));
        assert_eq!(all["Bubble"][13], json!(["line_distance", 1.5]));
        assert_eq!(all["Animation"][4], json!(["loop", true]));
        assert_eq!(call("media.defaults", json!({ "type": "BGM" })), json!([["filepath", ""], ["volume", 100], ["loop", true], ["label_color", "Caribbean"]]));
        assert_eq!(call("media.defaults", json!({ "type": "Video" })), json!([]));
        assert_eq!(call("media.parseDefs", json!({ "text": "" }))["defaults"], all);
    }

    #[test]
    fn chars_parse_keeps_cells_verbatim_and_finds_columns_by_header() {
        let v = call("chars.parse", json!({ "text": "Subtype\tAnimation\tName\n害怕\t 立绘A \t小白\n小白\n" }));
        assert_eq!(v["columns"], json!(["Subtype", "Animation", "Name"]));
        assert_eq!(v["ok"], true);
        let rows = v["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["line"], 1);
        assert_eq!(rows[0]["name"], "小白");
        assert_eq!(rows[0]["subtype"], "害怕");
        assert_eq!(rows[0]["cells"]["Animation"], " 立绘A ");
        assert_eq!(rows[1]["name"], "", "短行缺的 Name 补空串");
        let empty = call("chars.parse", json!({ "text": "\n" }));
        assert_eq!(empty["ok"], false);
        assert_eq!(empty["columns"].as_array().unwrap().len(), 7);
    }

    #[test]
    fn patch_cell_adds_column_and_fills_blanks() {
        let text = "Name\tSubtype\tAnimation\n小白\tdefault\tbai";
        let r = call("chars.patchCell", json!({ "text": text, "name": "小白", "subtype": "default", "key": "Voice", "value": "Aliyun::x" }));
        assert_eq!(r["ok"], true);
        assert_eq!(r["text"], "Name\tSubtype\tAnimation\tBubble\tVoice\tSpeechRate\tPitchRate\n小白\tdefault\tbai\tNA\tAliyun::x\t0\t0", "缺的标准列按 NA/0 补齐");
        let r = call("chars.patchCell", json!({ "text": text, "name": "小白", "subtype": "default", "key": "阵营", "value": "红方" }));
        assert_eq!(r["text"], "Name\tSubtype\tAnimation\tBubble\tVoice\tSpeechRate\tPitchRate\t阵营\n小白\tdefault\tbai\tNA\tNA\t0\t0\t红方");
        let r = call("chars.patchCell", json!({ "text": text, "name": "小白", "subtype": "default", "key": "阵营", "value": null }));
        assert_eq!(r["text"], "Name\tSubtype\tAnimation\tBubble\tVoice\tSpeechRate\tPitchRate\t阵营\n小白\tdefault\tbai\tNA\tNA\t0\t0\t");
        let r = call("chars.patchCell", json!({ "text": text, "name": "不存在", "subtype": null, "key": "Animation", "value": "x" }));
        assert_eq!(r["ok"], false);
        assert_eq!(r["text"], text);
        // 空 Subtype 单元格按 default 匹配
        let r = call("chars.patchCell", json!({ "text": "Name\tSubtype\n小白\t\n", "name": "小白", "subtype": "default", "key": "Subtype", "value": "笑" }));
        assert_eq!(r["text"], "Name\tSubtype\tAnimation\tBubble\tVoice\tSpeechRate\tPitchRate\n小白\t笑\tNA\tNA\tNA\t0\t0\n", "尾随换行如实保留");
    }

    #[test]
    fn add_row_fills_standard_defaults_and_cells_override() {
        let text = "Name\tSubtype\tAnimation\tBubble\tVoice\tSpeechRate\tPitchRate\t阵营\n小白\tdefault\tbai\tNA\tNA\t0\t0\t红";
        let r = call("chars.addRow", json!({ "text": text, "name": "小黑", "subtype": "害怕", "cells": { "Animation": "hei", "阵营": "蓝" } }));
        assert_eq!(r["ok"], true);
        assert_eq!(r["subtype"], "害怕");
        assert_eq!(r["text"], format!("{}\n小黑\t害怕\thei\tNA\tNA\t0\t0\t蓝", text));
        let r = call("chars.addRow", json!({ "text": "Name\tSubtype\n小白\tdefault", "name": "小黑" }));
        assert_eq!(r["subtype"], "default");
        assert_eq!(r["text"], "Name\tSubtype\tAnimation\tBubble\tVoice\tSpeechRate\tPitchRate\n小白\tdefault\tNA\tNA\tNA\t0\t0\n小黑\tdefault\tNA\tNA\tNA\t0\t0");
    }

    #[test]
    fn delete_rows_single_and_whole_character() {
        let text = "Name\tSubtype\n小白\tdefault\n小白\t害怕\n小黑\tdefault\n";
        let r = call("chars.deleteRows", json!({ "text": text, "name": "小白", "subtype": "害怕" }));
        assert_eq!(r["ok"], true);
        assert_eq!(r["text"], "Name\tSubtype\n小白\tdefault\n小黑\tdefault\n");
        let r = call("chars.deleteRows", json!({ "text": text, "name": "小白", "whole": true }));
        assert_eq!(r["text"], "Name\tSubtype\n小黑\tdefault\n");
        let r = call("chars.deleteRows", json!({ "text": text, "name": "不存在", "whole": true }));
        assert_eq!(r["ok"], false);
        assert_eq!(r["text"], text);
    }

    #[test]
    fn add_and_delete_custom_column_error_branches() {
        let text = "Name\tSubtype\tAnimation\n小白\tdefault\tbai";
        let r = call("chars.addColumn", json!({ "text": text, "name": "阵营" }));
        assert_eq!(r["ok"], true);
        assert_eq!(r["text"], "Name\tSubtype\tAnimation\t阵营\n小白\tdefault\tbai\tinit");
        for (name, error) in [("Animation", "这个列名已经使用过了！"), ("Name", "这个列名已经使用过了！"), ("Subtype", "这个列名已经使用过了！"), ("", "请输入自定义列名"), ("a\tb", "列名不能包含制表符或换行")] {
            let r = call("chars.addColumn", json!({ "text": text, "name": name }));
            assert_eq!(r["ok"], false, "{name}");
            assert_eq!(r["error"], error);
            assert_eq!(r["text"], text);
        }
        let r = call("chars.addColumn", json!({ "text": text, "name": " Animation " }));
        assert_eq!(r["ok"], false, "已存在（trim 后）");
        let r = call("chars.addColumn", json!({ "text": "", "name": "阵营" }));
        assert_eq!(r["error"], "角色表为空");
        let with = "Name\t Subtype\tAnimation\t阵营\n小白\tdefault\tbai\t红";
        let r = call("chars.deleteColumn", json!({ "text": with, "name": "阵营" }));
        assert_eq!(r["ok"], true);
        assert_eq!(r["text"], "Name\tSubtype\tAnimation\n小白\tdefault\tbai");
        for (name, error) in [("Animation", "固定列不能删除"), ("没有", "没有这个自定义列")] {
            let r = call("chars.deleteColumn", json!({ "text": with, "name": name }));
            assert_eq!((r["ok"].as_bool().unwrap(), r["error"].as_str().unwrap()), (false, error));
        }
        assert_eq!(call("chars.deleteColumn", json!({ "text": "", "name": "x" }))["error"], "角色表为空");
        assert!(dispatch("chars.nope", &json!({})).is_err());
    }

    #[test]
    fn ensure_head_fills_standard_columns_and_defaults() {
        let r = call("chars.ensureHead", json!({ "lines": [] }));
        assert_eq!(r["lines"][0], "Name\tSubtype\tAnimation\tBubble\tVoice\tSpeechRate\tPitchRate");
        assert_eq!(r["head"].as_array().unwrap().len(), 7);
        let r = call("chars.ensureHead", json!({ "lines": ["Name\tAnimation", "小白\tbai"] }));
        assert_eq!(r["lines"][0], "Name\tAnimation\tSubtype\tBubble\tVoice\tSpeechRate\tPitchRate");
        assert_eq!(r["lines"][1], "小白\tbai\tinit\tNA\tNA\t0\t0", "已有列保留，新列按标准默认值补到行尾");
        // 短行先补空串再追加默认值；自定义列保留
        let r = call("chars.ensureHead", json!({ "lines": ["Name\tSubtype\t阵营", "小白", "小黑\t害怕\t红"] }));
        assert_eq!(r["lines"][0], "Name\tSubtype\t阵营\tAnimation\tBubble\tVoice\tSpeechRate\tPitchRate");
        assert_eq!(r["lines"][1], "小白\t\t\tNA\tNA\tNA\t0\t0");
        assert_eq!(r["lines"][2], "小黑\t害怕\t红\tNA\tNA\tNA\t0\t0");
    }
}
