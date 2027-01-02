#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""摸工坊原生 UI 单源资产同步脚本（纯标准库 Python 3，离线可用）。

把 frontend/ 里会变的数据自动同步成 mw-ui-core/src/gen_assets/ 下的纯 Rust 静态常量。
用法：
    py -3 native-ui/tools/sync_from_web.py
    py -3 native-ui/tools/sync_from_web.py --check
    py -3 native-ui/tools/sync_from_web.py --frontend <dir> --out-dir <dir> --server http://127.0.0.1:8787

主线接入方式（在 native-ui/crates/mw-ui-core/src/lib.rs 加一行）：
    #[path = "gen_assets/mod.rs"] pub mod gen_assets;
"""

import argparse
import datetime
import hashlib
import json
import os
import re
import sys
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from xml.etree import ElementTree as ET

TOOL_DIR = Path(__file__).resolve().parent
DEFAULT_NATIVE_DIR = TOOL_DIR.parent
DEFAULT_REPO_ROOT = DEFAULT_NATIVE_DIR.parent
SCHEMA_VERSION = 1


def default_frontend_dir() -> Path:
    """选择最新的 Web 前端源目录：环境变量 > 同级「摸工坊-wt」（tauri2 最新代码）/ > 主工作区 frontend。"""
    env = os.environ.get("MW_WEB_FRONTEND", "").strip()
    if env:
        return Path(env)
    wt_frontend = DEFAULT_REPO_ROOT.parent / "摸工坊-wt" / "frontend"
    if (wt_frontend / "index.html").is_file():
        return wt_frontend
    return DEFAULT_REPO_ROOT / "frontend"


def sha256_text(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def read_text(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def rust_str(s: str) -> str:
    out = []
    for ch in s:
        if ch == "\\":
            out.append("\\\\")
        elif ch == '"':
            out.append('\\"')
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\r":
            out.append("\\r")
        elif ch == "\t":
            out.append("\\t")
        elif ord(ch) < 0x20:
            out.append(f"\\u{{{ord(ch):x}}}")
        else:
            out.append(ch)
    return '"' + "".join(out) + '"'


def rust_raw_str(s: str) -> str:
    hashes = ""
    while f'"{hashes}' in s:
        hashes += "#"
    return f'r{hashes}"{s}"{hashes}'


def write_if_changed(path: Path, content: str) -> bool:
    """写入内容，返回是否发生了变化（内容一致不动磁盘，保留 mtime）。"""
    if path.exists() and read_text(path) == content:
        return False
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(content, encoding="utf-8", newline="\n")
    os.replace(tmp, path)
    return True


# ============================ 1. SVG 图标表 ============================

def _num_text(v) -> str:
    f = float(v)
    return str(int(f)) if f == int(f) else f"{f:g}"


def _rect_d(x, y, w, h, rx) -> str:
    x, y, w, h, rx = float(x), float(y), float(w), float(h), float(rx)
    if rx <= 0:
        return f"M{_num_text(x)} {_num_text(y)}h{_num_text(w)}v{_num_text(h)}h-{_num_text(w)}Z"
    return (
        f"M{_num_text(x + rx)} {_num_text(y)}H{_num_text(x + w - rx)}"
        f"A{_num_text(rx)} {_num_text(rx)} 0 0 1 {_num_text(x + w)} {_num_text(y + rx)}"
        f"V{_num_text(y + h - rx)}A{_num_text(rx)} {_num_text(rx)} 0 0 1 {_num_text(x + w - rx)} {_num_text(y + h)}"
        f"H{_num_text(x + rx)}A{_num_text(rx)} {_num_text(rx)} 0 0 1 {_num_text(x)} {_num_text(y + h - rx)}"
        f"V{_num_text(y + rx)}A{_num_text(rx)} {_num_text(rx)} 0 0 1 {_num_text(x + rx)} {_num_text(y)}Z"
    )


def _circle_d(cx, cy, r) -> str:
    cx, cy, r = float(cx), float(cy), float(r)
    return (
        f"M{_num_text(cx - r)} {_num_text(cy)}"
        f"A{_num_text(r)} {_num_text(r)} 0 1 0 {_num_text(cx + r)} {_num_text(cy)}"
        f"A{_num_text(r)} {_num_text(r)} 0 1 0 {_num_text(cx - r)} {_num_text(cy)}Z"
    )


def _line_d(x1, y1, x2, y2) -> str:
    return f"M{_num_text(x1)} {_num_text(y1)}L{_num_text(x2)} {_num_text(y2)}"


def parse_icons(html_text: str):
    """解析所有 <symbol id="i-*">，输出与现有 icons_data.rs 一致的规则：
    所有几何路径收进 stroke_d，带非 none fill 的额外收进 fill_d（供双通道绘制）。"""
    pos = html_text.find("<symbol ")
    if pos < 0:
        raise RuntimeError("index.html 中未找到 <symbol> 图标")
    start = html_text.rfind("<svg", 0, pos)
    end = html_text.find("</svg>", pos)
    if start < 0 or end < 0:
        raise RuntimeError("index.html 中 <symbol> 所在的 <svg> 容器不完整")
    root = ET.fromstring(html_text[start:end + 6])
    icons = []
    for sym in root.iter():
        tag = sym.tag.split("}")[-1]
        sid = sym.attrib.get("id", "")
        if tag != "symbol" or not sid.startswith("i-"):
            continue
        name = sid[2:]
        vb_parts = re.split(r"[\s,]+", sym.attrib.get("viewBox", "0 0 24 24").strip())
        vb = float(vb_parts[2]) if len(vb_parts) >= 3 else 24.0
        fills, strokes, sws = [], [], []

        def walk(el, inh):
            st = dict(inh)
            for k in ("stroke", "stroke-width", "fill"):
                if k in el.attrib:
                    st[k] = el.attrib[k]
            t = el.tag.split("}")[-1]
            d = None
            if t == "path":
                d = re.sub(r"\s+", " ", el.attrib.get("d", "").strip())
            elif t == "rect":
                d = _rect_d(el.attrib.get("x", 0), el.attrib.get("y", 0),
                            el.attrib.get("width", 0), el.attrib.get("height", 0),
                            el.attrib.get("rx", el.attrib.get("ry", 0)))
            elif t == "circle":
                d = _circle_d(el.attrib.get("cx", 0), el.attrib.get("cy", 0), el.attrib.get("r", 0))
            elif t == "line":
                d = _line_d(el.attrib.get("x1", 0), el.attrib.get("y1", 0),
                            el.attrib.get("x2", 0), el.attrib.get("y2", 0))
            elif t == "polyline" or t == "polygon":
                pts = [p for p in re.split(r"[\s,]+", el.attrib.get("points", "").strip()) if p]
                pairs = [f"{_num_text(pts[i])} {_num_text(pts[i + 1])}" for i in range(0, len(pts) - 1, 2)]
                if pairs:
                    close = "Z" if t == "polygon" else ""
                    d = "M" + "L".join(pairs) + close
            if d:
                has_fill = st.get("fill", "none") not in ("none", "")
                strokes.append(d)
                if "stroke-width" in st:
                    try:
                        sws.append(float(st["stroke-width"]))
                    except ValueError:
                        pass
                if has_fill:
                    fills.append(d)
            for child in el:
                walk(child, st)

        inh = {"stroke": sym.attrib.get("stroke", "none"), "fill": sym.attrib.get("fill", "none")}
        if "stroke-width" in sym.attrib:
            inh["stroke-width"] = sym.attrib["stroke-width"]
        for child in sym:
            walk(child, inh)
        icons.append({
            "name": name,
            "vb": vb,
            "fill_d": ";".join(fills),
            "stroke_d": ";".join(strokes),
            "stroke_w": round(max(sws) if sws else 2.0, 2),
        })
    return icons


def compare_existing_icons(existing_text: str, icons) -> dict:
    pat = re.compile(
        r'SvgIconDef\s*\{\s*name:\s*"([^"]+)",\s*vb:\s*([0-9.]+),\s*'
        r'fill_d:\s*"([^"]*)",\s*stroke_d:\s*"([^"]*)",\s*stroke_w:\s*([0-9.]+)\s*\}'
    )
    old = {}
    for m in pat.finditer(existing_text):
        old[m.group(1)] = (float(m.group(2)), m.group(3), m.group(4), float(m.group(5)))
    new = {ic["name"]: (ic["vb"], ic["fill_d"], ic["stroke_d"], ic["stroke_w"]) for ic in icons}
    missing = [n for n in new if n not in old]
    extra = [n for n in old if n not in new]
    changed = [n for n in new if n in old and new[n] != old[n]]
    return {
        "existing_count": len(old),
        "web_count": len(new),
        "diff_count": len(missing) + len(extra) + len(changed),
        "missing_in_existing": missing,
        "extra_in_existing": extra,
        "content_changed": changed,
    }


def gen_icons_rs(icons) -> str:
    lines = [
        "//! 自动生成：来自 frontend/index.html 的 <symbol id=\"i-*\">（sync_from_web.py），请勿手改。",
        "",
        "#[derive(Clone, Copy, Debug, PartialEq)]",
        "pub struct SvgIconDef {",
        "    pub name: &'static str,",
        "    pub vb: f32,",
        "    pub fill_d: &'static str,",
        "    pub stroke_d: &'static str,",
        "    pub stroke_w: f32,",
        "}",
        "",
        "pub const ICONS: &[SvgIconDef] = &[",
    ]
    for ic in icons:
        lines.append(
            f'    SvgIconDef {{ name: {rust_str(ic["name"])}, vb: {ic["vb"]:.1f}, '
            f'fill_d: {rust_str(ic["fill_d"])}, stroke_d: {rust_str(ic["stroke_d"])}, '
            f'stroke_w: {ic["stroke_w"]:.2f} }},'
        )
    lines += [
        "];",
        "",
        "pub fn find_icon(name: &str) -> Option<&'static SvgIconDef> {",
        '    let key = name.strip_prefix("i-").unwrap_or(name);',
        "    ICONS.iter().find(|i| i.name == key)",
        "}",
        "",
    ]
    return "\n".join(lines)


# ============================ 2. 主题 token 表 ============================

def parse_css_vars(css_text: str, skin: str):
    clean = re.sub(r"/\*.*?\*/", "", css_text, flags=re.S)
    out = []
    seen = set()
    for m in re.finditer(r"([^{}]+)\{([^{}]*)\}", clean):
        selector = m.group(1).strip()
        body = m.group(2)
        if selector.startswith("@"):
            continue
        if '[data-theme="dark"]' in selector or "[data-theme='dark']" in selector:
            scheme = "dark"
        elif ":root" in selector:
            scheme = "light"
        else:
            continue
        for k, v in re.findall(r"(--[A-Za-z0-9_-]+)\s*:\s*([^;]+)", body):
            key = k.strip()
            val = re.sub(r"\s+", " ", v.strip())
            ident = (scheme, key)
            if ident in seen:
                for i, (s0, k0, _v0) in enumerate(out):
                    if s0 == scheme and k0 == key:
                        out[i] = (scheme, key, val)
                        break
            else:
                seen.add(ident)
                out.append((scheme, key, val))
    out.sort(key=lambda x: (0 if x[0] == "light" else 1, x[1]))
    return [(skin, s, k, v) for (s, k, v) in out]


def gen_tokens_rs(tokens) -> str:
    lines = [
        "//! 自动生成：来自 frontend/skins/{echo,macos,studio}/tokens.css（sync_from_web.py），请勿手改。",
        "//! 四元组：(skin, scheme, key, value)，例如 (\"echo\", \"light\", \"--bg-app\", \"#f0f0f0\")。",
        "",
        "pub const TOKEN_TABLE: &[(&str, &str, &str, &str)] = &[",
    ]
    for skin, scheme, key, val in tokens:
        lines.append(f"    ({rust_str(skin)}, {rust_str(scheme)}, {rust_str(key)}, {rust_str(val)}),")
    lines += [
        "];",
        "",
        "pub fn lookup_token(skin: &str, scheme: &str, key: &str) -> Option<&'static str> {",
        "    TOKEN_TABLE.iter().find(|&&(s, sc, k, _)| s == skin && sc == scheme && k == key).map(|&(_, _, _, v)| v)",
        "}",
        "",
        "pub fn scheme_tokens(skin: &str, scheme: &str) -> Vec<(&'static str, &'static str)> {",
        "    let mut out: Vec<(&'static str, &'static str)> = TOKEN_TABLE",
        "        .iter()",
        "        .filter(|&&(s, sc, _, _)| s == skin && sc == scheme)",
        "        .map(|&(_, _, k, v)| (k, v))",
        "        .collect();",
        "    // :root 里定义、dark 里未覆盖的变量在 CSS 中仍然继承 :root，这里补齐便于原生一次拿全。",
        "    if scheme != \"light\" {",
        "        for &(_, sc, k, v) in TOKEN_TABLE.iter().filter(|&&(s, sc, _, _)| s == skin && sc == \"light\") {",
        "            if sc == \"light\" && !out.iter().any(|(ek, _)| *ek == k) {",
        "                out.push((k, v));",
        "            }",
        "        }",
        "        out.sort_by(|a, b| a.0.cmp(b.0));",
        "    }",
        "    out",
        "}",
        "",
    ]
    return "\n".join(lines)


# ============================ 3a. JS 字面量解析与指令词典 ============================

class JsLiteralParser:
    """仅解析纯字面量（对象/数组/字符串/数字/布尔/null/标识符键），不执行任何 JS。"""

    def __init__(self, text: str):
        self.s = text
        self.i = 0

    def ws(self):
        n = len(self.s)
        while self.i < n:
            c = self.s[self.i]
            if c.isspace():
                self.i += 1
            elif self.s.startswith("//", self.i):
                nl = self.s.find("\n", self.i)
                self.i = n if nl < 0 else nl
            elif self.s.startswith("/*", self.i):
                ce = self.s.find("*/", self.i + 2)
                self.i = n if ce < 0 else ce + 2
            else:
                break

    def peek(self) -> str:
        self.ws()
        return self.s[self.i] if self.i < len(self.s) else ""

    def parse_string(self) -> str:
        q = self.s[self.i]
        self.i += 1
        out = []
        while self.i < len(self.s):
            ch = self.s[self.i]
            self.i += 1
            if ch == q:
                return "".join(out)
            if ch == "\\" and self.i < len(self.s):
                esc = self.s[self.i]
                self.i += 1
                mp = {"n": "\n", "r": "\r", "t": "\t", "b": "\b", "f": "\f", "v": "\v", "0": "\0"}
                if esc == "u" and self.i + 4 <= len(self.s):
                    try:
                        out.append(chr(int(self.s[self.i:self.i + 4], 16)))
                        self.i += 4
                        continue
                    except ValueError:
                        pass
                out.append(mp.get(esc, esc))
            else:
                out.append(ch)
        raise ValueError("JS 字符串未闭合")

    def parse_ident(self) -> str:
        self.ws()
        m = re.match(r"[A-Za-z_$][A-Za-z0-9_$-]*", self.s[self.i:])
        if not m:
            raise ValueError(f"无法解析标识符 @{self.i}: {self.s[self.i:self.i+20]!r}")
        self.i += len(m.group(0))
        return m.group(0)

    def parse_value(self):
        ch = self.peek()
        if ch in ("'", '"'):
            return self.parse_string()
        if ch == "{":
            self.i += 1
            obj = {}
            while True:
                if self.peek() == "}":
                    self.i += 1
                    return obj
                if self.peek() in ("'", '"'):
                    k = self.parse_string()
                else:
                    k = self.parse_ident()
                if self.peek() != ":":
                    raise ValueError(f"期望 ':'，位置 {self.i}")
                self.i += 1
                obj[k] = self.parse_value()
                if self.peek() == ",":
                    self.i += 1
                elif self.peek() == "}":
                    self.i += 1
                    return obj
                else:
                    raise ValueError(f"对象内期望 ',' 或 '}}'，位置 {self.i}")
        if ch == "[":
            self.i += 1
            arr = []
            while True:
                if self.peek() == "]":
                    self.i += 1
                    return arr
                arr.append(self.parse_value())
                if self.peek() == ",":
                    self.i += 1
                elif self.peek() == "]":
                    self.i += 1
                    return arr
                else:
                    raise ValueError(f"数组内期望 ',' 或 ']'，位置 {self.i}")
        m = re.match(r"-?\d+(?:\.\d+)?(?:e[+-]?\d+)?", self.s[self.i:], re.I)
        if m and (ch.isdigit() or ch == "-"):
            self.i += len(m.group(0))
            return float(m.group(0)) if "." in m.group(0) or "e" in m.group(0).lower() else int(m.group(0))
        ident = self.parse_ident()
        return {"true": True, "false": False, "null": None, "undefined": None}.get(ident, ident)


def extract_js_const(text: str, name: str):
    """找到 `const name = <expr>`，解析其后的字面量表达式，支持 `.map(...).concat([...])` 后缀。"""
    m = re.search(r"\bconst\s+" + re.escape(name) + r"\s*=\s*", text)
    if not m:
        raise ValueError(f"未找到 const {name}")
    rest = text[m.end():]
    return JsLiteralParser(rest).parse_value()


def parse_cmd_dicts(cmd_zh_text: str) -> dict:
    out = {}
    for name in ("tagName", "methodWord", "common", "music", "setting"):
        m = re.search(r"\bconst\s+" + name + r"\s*=\s*(?:dict\s*\()?\s*\{", cmd_zh_text)
        if not m:
            out[name] = {}
            continue
        brace = cmd_zh_text.index("{", m.start(), m.end())
        out[name] = JsLiteralParser(cmd_zh_text[brace:]).parse_value()
    return out


# v0.2.x 起 SYNTHETIC 目录下沉到 Rust 内核 show.synthetic（9 项），JS 只剩薄壳；
# 离线时用与 crates/kernel/src/features/perf/show/dispatch.rs::synthetic_defs 完全一致的内置表兜底。
BUILTIN_SYNTHETIC = [
    {"id": "weather.rain", "group": "misc", "name": "下雨", "doc": "天气天气状态", "timing": "persist", "defaultDur": 0, "synthetic": True,
     "macroParams": [{"key": "amount", "name": "强度", "type": "float", "min": 0, "max": 2, "step": 0.05, "default": "0.35"}], "params": []},
    {"id": "weather.snow", "group": "misc", "name": "下雪", "doc": "天气天气状态", "timing": "persist", "defaultDur": 0, "synthetic": True,
     "macroParams": [{"key": "amount", "name": "强度", "type": "float", "min": 0, "max": 2, "step": 0.05, "default": "0.35"}], "params": []},
    {"id": "weather.fog", "group": "misc", "name": "雾", "doc": "天气天气状态", "timing": "persist", "defaultDur": 0, "synthetic": True,
     "macroParams": [{"key": "amount", "name": "强度", "type": "float", "min": 0, "max": 2, "step": 0.05, "default": "0.35"}], "params": []},
    {"id": "weather.mist", "group": "misc", "name": "薄雾", "doc": "天气天气状态", "timing": "persist", "defaultDur": 0, "synthetic": True,
     "macroParams": [{"key": "amount", "name": "强度", "type": "float", "min": 0, "max": 2, "step": 0.05, "default": "0.35"}], "params": []},
    {"id": "weather.dust", "group": "misc", "name": "浮尘", "doc": "天气天气状态", "timing": "persist", "defaultDur": 0, "synthetic": True,
     "macroParams": [{"key": "amount", "name": "强度", "type": "float", "min": 0, "max": 2, "step": 0.05, "default": "0.35"}], "params": []},
    {"id": "weather.ember", "group": "misc", "name": "余烬", "doc": "天气天气状态", "timing": "persist", "defaultDur": 0, "synthetic": True,
     "macroParams": [{"key": "amount", "name": "强度", "type": "float", "min": 0, "max": 2, "step": 0.05, "default": "0.35"}], "params": []},
    {"id": "weather.clear", "group": "misc", "name": "清除天气", "doc": "恢复无天气", "timing": "instant", "defaultDur": 0, "synthetic": True, "macroParams": [], "params": []},
    {"id": "prop.show", "group": "misc", "name": "显示道具", "doc": "显示工程里的 Prop 或立绘素材", "timing": "instant", "defaultDur": 0, "synthetic": True,
     "macroParams": [], "params": [{"key": "name", "name": "名称", "type": "text", "default": ""}, {"key": "pos", "name": "位置", "type": "coords", "default": ""}]},
    {"id": "prop.clear", "group": "misc", "name": "清除道具", "doc": "清掉当前道具", "timing": "instant", "defaultDur": 0, "synthetic": True, "macroParams": [], "params": []},
]


def parse_synthetic(show_syntax_text: str) -> list:
    m = re.search(r"\bconst\s+SYNTHETIC\s*=\s*", show_syntax_text)
    if not m:
        return [dict(x) for x in BUILTIN_SYNTHETIC]
    rest = show_syntax_text[m.end():]
    p = JsLiteralParser(rest)
    pairs = p.parse_value()
    items = []
    if pairs and isinstance(pairs[0], list):
        for k, zh in pairs:
            items.append({
                "id": k, "group": "misc", "name": zh, "doc": "天气天气状态",
                "timing": "persist", "defaultDur": 0, "synthetic": True,
                "macroParams": [{"key": "amount", "name": "强度", "type": "float",
                                 "min": 0, "max": 2, "step": 0.05, "default": "0.35"}],
                "params": [],
            })
    cm = re.compile(r"\.\s*concat\s*\(").search(rest, p.i)
    if cm:
        extra = JsLiteralParser(rest[cm.end():]).parse_value()
        if isinstance(extra, list):
            items.extend(e for e in extra if isinstance(e, dict) and "id" in e)
    return items


def _fmt_param_default(v) -> str:
    if v is None:
        return ""
    if isinstance(v, bool):
        return "true" if v else "false"
    return str(v)


def gen_cmd_zh_rs(cmd_dicts: dict, synthetic: list) -> str:
    lines = [
        "//! 自动生成：来自 frontend/js/command-zh.js、show-syntax.js 与效果目录（sync_from_web.py）。",
        "",
        "pub const TAG_NAME: &[(&str, &str)] = &[",
    ]
    for k, v in cmd_dicts.get("tagName", {}).items():
        lines.append(f"    ({rust_str(k)}, {rust_str(v)}),")
    lines.append("];")
    for const_name, key in (("METHOD_WORD", "methodWord"), ("COMMON_PARAM", "common"),
                            ("MUSIC_WORD", "music"), ("SETTING_NAME", "setting")):
        lines.append("")
        lines.append(f"pub const {const_name}: &[(&str, &str)] = &[")
        for k, v in cmd_dicts.get(key, {}).items():
            lines.append(f"    ({rust_str(k)}, {rust_str(v)}),")
        lines.append("];")
    lines += [
        "",
        "/// 合成/补充效果条目：(id, group, name, timing, doc)",
        "pub const SYNTHETIC_EFFECTS: &[(&str, &str, &str, &str, &str)] = &[",
    ]
    for e in synthetic:
        lines.append(
            f"    ({rust_str(str(e.get('id', '')))}, {rust_str(str(e.get('group', 'misc')))}, "
            f"{rust_str(str(e.get('name', '')))}, {rust_str(str(e.get('timing', 'instant')))}, "
            f"{rust_str(str(e.get('doc', '')))}),"
        )
    lines += [
        "];",
        "",
        "/// 合成效果的参数表：(effect_id, param_key, name, type, default)",
        "pub const SYNTHETIC_PARAMS: &[(&str, &str, &str, &str, &str)] = &[",
    ]
    for e in synthetic:
        eid = str(e.get("id", ""))
        for group_key in ("macroParams", "params"):
            for p in e.get(group_key) or []:
                if not isinstance(p, dict):
                    continue
                lines.append(
                    f"    ({rust_str(eid)}, {rust_str(str(p.get('key', '')))}, "
                    f"{rust_str(str(p.get('name', '')))}, {rust_str(str(p.get('type', 'text')))}, "
                    f"{rust_str(_fmt_param_default(p.get('default')))}),"
                )
    lines += [
        "];",
        "",
        "pub fn lookup_zh(table: &'static [(&'static str, &'static str)], key: &str) -> Option<&'static str> {",
        "    table.iter().find(|&&(k, _)| k == key).map(|&(_, v)| v)",
        "}",
        "pub fn tag_name(key: &str) -> Option<&'static str> { lookup_zh(TAG_NAME, key) }",
        "pub fn method_word(key: &str) -> Option<&'static str> { lookup_zh(METHOD_WORD, key) }",
        "pub fn common_param(key: &str) -> Option<&'static str> { lookup_zh(COMMON_PARAM, key) }",
        "",
    ]
    return "\n".join(lines)


# ============================ 3b. 在线快照 / 效果目录 ============================

def http_json(url: str, body=None, timeout: float = 3.0):
    data = None
    headers = {"Accept": "application/json"}
    if body is not None:
        data = json.dumps(body, ensure_ascii=False).encode("utf-8")
        headers["Content-Type"] = "application/json"
    req = urllib.request.Request(url, data=data, headers=headers)
    # 本机回环不走系统代理，避免代理软件拦截 127.0.0.1
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    with opener.open(req, timeout=timeout) as resp:
        raw = resp.read()
    return json.loads(raw.decode("utf-8"))


def mcp_call(server: str, tool: str, args=None, timeout: float = 3.0):
    resp = http_json(
        server.rstrip("/") + "/api/mcp",
        {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
         "params": {"name": tool, "arguments": args or {}}},
        timeout=timeout,
    )
    result = resp.get("result") or {}
    if result.get("isError"):
        raise RuntimeError(f"MCP {tool} 返回 isError")
    sc = result.get("structuredContent")
    if isinstance(sc, dict):
        return sc
    return result


def fetch_live_assets(server: str, log):
    """在线拉取示例工程、编译快照与效果目录。任何失败都容错返回 None。"""
    info = {"server": server, "online": False, "sample": None, "compile": None, "perf_effects": None}
    try:
        health = http_json(server.rstrip("/") + "/api/health", timeout=2.0)
        info["online"] = bool(health.get("ok", True))
    except Exception as e:
        log(f"  [快照] 本地服务 {server} 不在线（{type(e).__name__}），保留已有离线快照/目录快照")
        return info
    try:
        s = http_json(server.rstrip("/") + "/api/sample", timeout=5.0)
        doc = s.get("doc") if isinstance(s, dict) else None
        if isinstance(doc, dict) and doc.get("rgl"):
            info["sample"] = doc
            log(f"  [快照] /api/sample 在线拉取成功（rgl {len(doc.get('rgl', ''))} 字符）")
    except Exception as e:
        log(f"  [快照] /api/sample 拉取失败（{e}），保留已有快照")
    if info["sample"] is not None:
        try:
            comp = http_json(server.rstrip("/") + "/api/compile",
                             {"doc": info["sample"], "editor": {"temporary": True}}, timeout=15.0)
            if isinstance(comp, dict) and comp.get("timeline"):
                comp = dict(comp)
                comp.pop("elapsedMs", None)  # 非确定性耗时，去掉以保证 --check 可重复
                info["compile"] = comp
                log("  [快照] /api/compile 在线拉取成功（已剔除 elapsedMs 保证确定性）")
        except Exception as e:
            log(f"  [快照] /api/compile 拉取失败（{e}），保留已有快照")
    try:
        pc = http_json(server.rstrip("/") + "/api/perf/catalog", timeout=5.0)
        eff = pc.get("effects") if isinstance(pc, dict) else None
        if isinstance(eff, list) and eff:
            info["perf_effects"] = eff
            log(f"  [快照] /api/perf/catalog 在线拉取成功（{len(eff)} 条效果）")
    except Exception as e:
        log(f"  [快照] /api/perf/catalog 拉取失败（{e}），回退本地 show_catalog.json")
    try:
        syn = http_json(server.rstrip("/") + "/api/rules", {"op": "show.synthetic"}, timeout=3.0)
        # 服务端 /api/rules 统一包成 {ok:true,value:...}；兼容直接数组的旧返回
        if isinstance(syn, dict) and syn.get("ok", True):
            syn = syn.get("value", syn)
        if isinstance(syn, list) and syn:
            info["synthetic"] = syn
            log(f"  [快照] /api/rules show.synthetic 在线拉取成功（{len(syn)} 条）")
    except Exception:
        pass
    return info


def parse_existing_effect_catalog(rs_path: Path) -> list:
    """从已生成的 effect_catalog.rs 读回目录，保证离线重跑/--check 与上次在线生成结果完全一致。"""
    if not rs_path.is_file():
        return []
    txt = read_text(rs_path)
    m1 = re.search(r"pub const EFFECT_CATALOG:[^=]*=\s*&\[(.*?)\];", txt, re.S)
    m2 = re.search(r"pub const EFFECT_FIELDS:[^=]*=\s*&\[(.*?)\];", txt, re.S)
    if not m1 or not m2:
        return []
    cat = []
    item_re = r'\("([^"]*)", "([^"]*)", "([^"]*)", "([^"]*)", (\d+)\)'
    field_re = r'\("([^"]*)", "([^"]*)", "([^"]*)", "([^"]*)"\)'
    for m in re.finditer(item_re, m1.group(1)):
        cat.append([m.group(1), m.group(2), m.group(3), m.group(4), int(m.group(5))])
    fields = {}
    for m in re.finditer(field_re, m2.group(1)):
        dec = lambda x: json.loads('"' + x + '"')
        fields.setdefault(dec(m.group(1)), []).append((dec(m.group(2)), dec(m.group(3)), dec(m.group(4))))
    out = []
    for eid, zh, group, timing, _n in cat:
        out.append((eid, zh, group, timing, fields.get(eid, [])))
    return out


def build_effects_compact(perf_effects, existing_show_catalog: Path, synthetic: list, existing_out_rs: Path = None):
    """在线有服务端目录时用最新目录；离线优先沿用上次生成的 effect_catalog.rs，保证 --check 跨离线/在线幂等。"""
    if not perf_effects and existing_out_rs is not None:
        prev = parse_existing_effect_catalog(existing_out_rs)
        if prev:
            return prev, "cache:existing effect_catalog.rs（离线复用上次生成结果）"
    src = perf_effects
    origin = "server:/api/perf/catalog"
    if not src and existing_show_catalog.exists():
        try:
            sc = json.loads(read_text(existing_show_catalog))
            src = sc.get("effects") or []
            origin = "local:src/show_catalog.json"
        except Exception:
            src = []
    out = []
    seen = set()
    for e in src or []:
        if not isinstance(e, dict) or not e.get("id"):
            continue
        eid = str(e["id"])
        if eid in seen:
            continue
        seen.add(eid)
        fields = []
        fsrc = e.get("fields")
        if isinstance(fsrc, list):
            for f in fsrc:
                if isinstance(f, dict) and f.get("key"):
                    fields.append((str(f.get("key")), str(f.get("name", "")), str(f.get("type", "text"))))
        else:
            for pk in ("macroParams", "params"):
                for f in e.get(pk) or []:
                    if isinstance(f, dict) and f.get("key"):
                        fields.append((str(f.get("key")), str(f.get("name", "")), str(f.get("type", "text"))))
        zh = str(e.get("zh") or e.get("name") or eid)
        out.append((eid, zh, str(e.get("group", "")), str(e.get("timing", "")), fields))
    for s in synthetic:
        eid = str(s.get("id", ""))
        if not eid or eid in seen:
            continue
        seen.add(eid)
        fields = []
        for pk in ("macroParams", "params"):
            for f in s.get(pk) or []:
                fields.append((str(f.get("key", "")), str(f.get("name", "")), str(f.get("type", "text"))))
        out.append((eid, str(s.get("name", eid)), str(s.get("group", "misc")), str(s.get("timing", "instant")), fields))
    return out, origin


def gen_effect_catalog_rs(effects) -> str:
    lines = [
        "//! 自动生成：效果目录精简表（sync_from_web.py），供原生指令补全/属性面板直接消费。",
        "//! EFFECT_FIELDS 为扁平参数表：(effect_id, field_key, field_name, field_type)。",
        "",
        "/// (id, 中文名, group, timing, 参数个数)",
        "pub const EFFECT_CATALOG: &[(&str, &str, &str, &str, usize)] = &[",
    ]
    for eid, zh, group, timing, fields in effects:
        lines.append(f"    ({rust_str(eid)}, {rust_str(zh)}, {rust_str(group)}, {rust_str(timing)}, {len(fields)}),")
    lines += [
        "];",
        "",
        "pub const EFFECT_FIELDS: &[(&str, &str, &str, &str)] = &[",
    ]
    for eid, _zh, _g, _t, fields in effects:
        for k, name, t in fields:
            lines.append(f"    ({rust_str(eid)}, {rust_str(k)}, {rust_str(name)}, {rust_str(t)}),")
    lines += [
        "];",
        "",
        "pub fn find_effect(id: &str) -> Option<&'static (&str, &str, &str, &str, usize)> {",
        "    EFFECT_CATALOG.iter().find(|e| e.0 == id)",
        "}",
        "",
        "pub fn effect_fields(id: &str) -> Vec<(&'static str, &'static str, &'static str)> {",
        "    EFFECT_FIELDS.iter().filter(|(e, _, _, _)| *e == id).map(|(_, k, n, t)| (*k, *n, *t)).collect()",
        "}",
        "",
    ]
    return "\n".join(lines)


# ============================ 4. 更新记录 ============================

def parse_changelog(changelog_json_text: str) -> dict:
    data = json.loads(changelog_json_text)
    versions = data.get("versions") or []
    entries = []
    for v in versions:
        vstr = str(v.get("version", ""))
        date = str(v.get("date", ""))
        title = str(v.get("title", ""))
        summary = str(v.get("summary", ""))
        current = bool(v.get("current", False))
        cats = {}
        bullets_total = 0
        for e in v.get("entries") or []:
            if not isinstance(e, dict):
                continue
            cat = str(e.get("category", ""))
            cats[cat] = cats.get(cat, 0) + 1
            for sec in e.get("sections") or []:
                for item in sec.get("items") or []:
                    bullets_total += len(item.get("bullets") or [])
        entries.append((vstr, date, title, summary, current, len(v.get("entries") or []), cats.get("feature", 0),
                        cats.get("fix", 0), cats.get("optimize", 0), bullets_total))
    return {
        "product": str(data.get("product", "摸工坊 MoWorkshop")),
        "latest_version": str(data.get("latestVersion", "")),
        "versions": entries,
    }


def gen_changelog_rs(cl: dict) -> str:
    lines = [
        "//! 自动生成：来自 frontend/guide/zh-CN/changelog.json（sync_from_web.py），请勿手改。",
        "",
        f'pub const PRODUCT_NAME: &str = {rust_str(cl["product"])};',
        f'pub const LATEST_VERSION: &str = {rust_str(cl["latest_version"])};',
        "",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub struct ChangelogEntry {",
        "    pub version: &'static str,",
        "    pub date: &'static str,",
        "    pub title: &'static str,",
        "    pub summary: &'static str,",
        "    pub current: bool,",
        "    pub entry_count: usize,",
        "    pub feature_count: usize,",
        "    pub fix_count: usize,",
        "    pub optimize_count: usize,",
        "    pub bullet_count: usize,",
        "}",
        "",
        f'pub const CHANGELOG_VERSION_COUNT: usize = {len(cl["versions"])};',
        "pub const CHANGELOG: &[ChangelogEntry] = &[",
    ]
    for v, d, t, s, cur, ec, fc, xc, oc, bc in cl["versions"]:
        lines.append(
            f"    ChangelogEntry {{ version: {rust_str(v)}, date: {rust_str(d)}, title: {rust_str(t)}, "
            f"summary: {rust_str(s)}, current: {'true' if cur else 'false'}, entry_count: {ec}, "
            f"feature_count: {fc}, fix_count: {xc}, optimize_count: {oc}, bullet_count: {bc} }},"
        )
    lines += ["];", ""]
    return "\n".join(lines)


def gen_echo_changelog_data_rs(changelog_json_text: str) -> str:
    """生成 mw-ui-echo/src/changelog_data.rs（完整总分结构与全部正文，供首页更新记录面板/阅读器使用）。"""
    data = json.loads(changelog_json_text)
    versions = data.get("versions") or []
    total_entries = sum(len(v.get("entries") or []) for v in versions)
    out = [
        "//! 更新记录静态数据：由 frontend/guide/zh-CN/changelog.json 生成，勿手改（数据与 Web 端同源）。",
        "#![allow(dead_code)]",
        "pub struct ChItem {",
        "    pub sub: &'static str,",
        "    pub bullets: &'static [&'static str],",
        "}",
        "pub struct ChSection {",
        "    pub heading: &'static str,",
        "    pub items: &'static [ChItem],",
        "}",
        "pub struct ChEntry {",
        "    pub category: &'static str,",
        "    pub short_title: &'static str,",
        "    pub sections: &'static [ChSection],",
        "}",
        "pub struct ChVersion {",
        "    pub version: &'static str,",
        "    pub date: &'static str,",
        "    pub current: bool,",
        "    pub title: &'static str,",
        "    pub summary: &'static str,",
        "    pub entries: &'static [ChEntry],",
        "}",
        f'pub const PRODUCT: &str = {rust_str(str(data.get("product", "摸工坊 MoWorkshop")))};',
        f'pub const LATEST_VERSION: &str = {rust_str(str(data.get("latestVersion", "")))};',
        f"pub const TOTAL_ENTRIES: usize = {total_entries};",
        "pub const VERSIONS: &[ChVersion] = &[",
    ]

    def rs_slice(items) -> str:
        if not items:
            return "&[]"
        return "&[" + ", ".join(rust_str(str(x)) for x in items) + "]"

    for vi, v in enumerate(versions):
        out.append("    ChVersion {")
        out.append(
            f"        version: {rust_str(str(v.get('version', '')))}, date: {rust_str(str(v.get('date', '')))}, "
            f"current: {'true' if (vi == 0 or v.get('current')) else 'false'},"
        )
        out.append(f"        title: {rust_str(str(v.get('title', '')))},")
        out.append(f"        summary: {rust_str(str(v.get('summary', ''))) },")
        out.append("        entries: &[")
        for e in v.get("entries") or []:
            out.append(
                f"            ChEntry {{ category: {rust_str(str(e.get('category', '')))}, "
                f"short_title: {rust_str(str(e.get('shortTitle', e.get('short_title', ''))))}, sections: &["
            )
            for sec in e.get("sections") or []:
                out.append(f"                ChSection {{ heading: {rust_str(str(sec.get('heading', '')))}, items: &[")
                for item in sec.get("items") or []:
                    out.append(
                        f"                    ChItem {{ sub: {rust_str(str(item.get('sub', '')))}, "
                        f"bullets: {rs_slice(item.get('bullets') or [])} }},"
                    )
                out.append("                ] },")
            out.append("            ] },")
        out.append("        ],")
        out.append("    },")
    out += ["];", ""]
    return "\n".join(out)


# ============================ 5. 快捷键表 ============================

# 内置核心保底表（与 native 的 shortcut.rs / 设计基线一致；source = "builtin"）
BUILTIN_SHORTCUTS = [
    ("Ctrl+Shift+P", "全局搜索 / 命令面板"),
    ("F1 / ?", "快捷键总表"),
    ("Ctrl+S", "保存工程"),
    ("Ctrl+E", "导出工程 / 视频"),
    ("Ctrl+Z", "撤销"),
    ("Ctrl+Shift+Z / Ctrl+Y", "重做"),
    ("Space", "播放 / 暂停"),
    ("← / →", "前后一帧"),
    ("Shift+← / Shift+→", "前后五帧"),
    ("Alt+← / Alt+→", "前后五秒"),
    ("1 / 2 / 3 / 4 / 5", "普通 / 专业 / AVG / 演出台 / 战斗模式"),
    ("Ctrl+F", "当前界面查找 / 搜索"),
    ("Ctrl+K", "时间轴：在播放头裁切片段"),
    ("Ctrl+Shift+K", "时间轴：多轨全切"),
    ("Alt+G", "轨道面板 / 快速定位轨道"),
    ("V / C", "选择工具 / 剃刀工具"),
    ("S", "开关时间轴吸附"),
    ("F", "专注预览"),
    ("Esc", "关闭弹窗 / 取消选择"),
]


def parse_core_shortcuts_from_rs(rs_text: str):
    pat = re.compile(
        r'ShortcutSpec\s*\{\s*id:\s*"([^"]+)",\s*keys:\s*"([^"]*)",\s*label:\s*"([^"]*)",\s*'
        r'scope:\s*"([^"]*)",\s*in_input:\s*(true|false)\s*\}'
    )
    return [(m.group(2), m.group(3), m.group(4), m.group(5) == "true") for m in pat.finditer(rs_text)]


def extract_shortcuts_from_main(main_js: str):
    """从 main.js 的 MW.Commands 注册表中正则提取 `{ id: '...', title: '...', ... keys: [...] }`。"""
    out = []
    seen = set()
    # 匹配对象片段：从 id: 到 keys: [...]（不含嵌套花括号）
    pat = re.compile(
        r"\{\s*id:\s*'([^']+)'\s*,\s*title:\s*(['\"])(.*?)\2(.*?)"
        r"keys:\s*\[([^\]]*)\]",
        re.S,
    )
    for m in pat.finditer(main_js):
        cid, _q, title, mid, kexpr = m.group(1), m.group(2), m.group(3), m.group(4), m.group(5)
        scope_m = re.search(r"scope:\s*'([^']*)'", mid)
        scope = scope_m.group(1) if scope_m else "global"
        keys = re.findall(r"'([^']+)'|\"([^\"]+)\"", kexpr)
        key_list = [(a or b) for a, b in keys]
        if not key_list:
            continue
        key_text = " / ".join(key_list)
        row = (key_text, title, scope)
        if row not in seen:
            seen.add(row)
            out.append(row)
    return out


def parse_dialog_shortcut_rows(dialogs_js: str):
    """解析 dialogs.js openShortcuts() 中 addRow('...', '...') 与 <tr><td>...kbd... 硬编码项。"""
    out = []
    for m in re.finditer(r"addRow\('([^']+)'\s*,\s*'([^']+)'\)", dialogs_js):
        out.append((m.group(1), m.group(2), "help"))
    pat_tr = re.compile(r'<tr><td><span class="kbd">(.*?)</span></td><td>(.*?)</td></tr>')
    for m in pat_tr.finditer(dialogs_js):
        k = re.sub(r"<[^>]+>", "", m.group(1)).strip()
        d = re.sub(r"<[^>]+>", "", m.group(2)).strip()
        if k and d:
            out.append((k, d, "help"))
    return out


def gen_shortcuts_rs(rows, sources: dict) -> str:
    lines = [
        "//! 自动生成 + 内置兜底：快捷键帮助表（sync_from_web.py），请勿手改。",
        "//! source 标明来源：main_js（命令注册表自动提取）/ dialogs_help（快捷键说明正则）/ catalog（服务端）/ builtin（内置兜底）。",
        "",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub struct ShortcutItem {",
        "    pub keys: &'static str,",
        "    pub label: &'static str,",
        "    pub scope: &'static str,",
        "    pub source: &'static str,",
        "}",
        "",
        f'pub const SHORTCUT_EXTRACT_STATS: &str = {rust_str(json.dumps(sources, ensure_ascii=False))};',
        "pub const SHORTCUT_ITEMS: &[ShortcutItem] = &[",
    ]
    for keys, label, scope, source in rows:
        lines.append(
            f"    ShortcutItem {{ keys: {rust_str(keys)}, label: {rust_str(label)}, "
            f"scope: {rust_str(scope)}, source: {rust_str(source)} }},"
        )
    lines += ["];", ""]
    return "\n".join(lines)


# ============================ 离线快照（JSON 放 generated/snapshots/，避免巨型 rs 字面量撑爆编译内存） ============================

def compact_json_text(obj) -> str:
    return json.dumps(obj, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n"


def prepare_snapshots(repo_root: Path, native_dir: Path, out_dir: Path, live: dict, log):
    snap_dir = native_dir / "generated" / "snapshots"
    src_core_sample = native_dir / "crates" / "mw-ui-core" / "src" / "sample_doc.json"
    src_core_comp = native_dir / "crates" / "mw-ui-core" / "src" / "sample_compile.json"
    sample_doc = live.get("sample")
    sample_comp = live.get("compile")
    if sample_doc is None:
        for cand in (snap_dir / "sample_doc.json", src_core_sample):
            if cand.is_file():
                obj = json.loads(read_text(cand))
                sample_doc = obj.get("doc", obj) if isinstance(obj, dict) else obj
                log(f"  [快照] 未在线拉取，复用已有示例工程：{cand}")
                break
    if sample_comp is None:
        for cand in (snap_dir / "sample_compile.json", src_core_comp):
            if cand.is_file():
                obj = json.loads(read_text(cand))
                if isinstance(obj, dict):
                    obj = dict(obj)
                    obj.pop("elapsedMs", None)
                sample_comp = obj
                log(f"  [快照] 未在线拉取，复用已有编译快照：{cand}")
                break

    snap_texts = {}
    if sample_doc is not None:
        snap_texts["sample_doc.json"] = compact_json_text(sample_doc)
    if sample_comp is not None:
        snap_texts["sample_compile.json"] = compact_json_text(sample_comp)

    def build_rs(kind: str, fname: str, txt: str) -> str:
        present = "true" if txt else "false"
        return "\n".join([
            f"//! 自动生成：{fname} 离线快照元信息（sync_from_web.py）。完整 JSON 在 native-ui/generated/snapshots/{fname}。",
            "",
            f"pub const {kind}_SNAPSHOT_PRESENT: bool = {present};",
            f'pub const {kind}_SNAPSHOT_REL_PATH: &str = "native-ui/generated/snapshots/{fname}";',
            f'pub const {kind}_SNAPSHOT_SHA256: &str = {rust_str(sha256_text(txt) if txt else "")};',
            "",
        ])

    files = {
        "sample_doc.rs": build_rs("SAMPLE_DOC", "sample_doc.json", snap_texts.get("sample_doc.json", "")),
        "sample_compile.rs": build_rs("SAMPLE_COMPILE", "sample_compile.json", snap_texts.get("sample_compile.json", "")),
    }
    meta = {
        "sample_present": "sample_doc.json" in snap_texts,
        "compile_present": "sample_compile.json" in snap_texts,
        "live_fetched": bool(live.get("online") and live.get("sample") is not None),
        "snapshots": {k: sha256_text(v) for k, v in snap_texts.items()},
    }
    return files, snap_texts, meta


# ============================ 汇总与入口 ============================

MOD_RS = """//! 自动生成的前端同源资产（由 native-ui/tools/sync_from_web.py 生成，请勿手改各子文件）。
//!
//! 本模块自包含，只使用 `std` 与 Rust 原生类型，不引用 crate 内部私有项，
//! 因此既可以由 `lib.rs` 通过 `#[path = "gen_assets/mod.rs"] pub mod gen_assets;` 引入，
//! 也可以在 `mw-ui-core/tests/` 中通过 `#[path = "../src/gen_assets/mod.rs"] mod gen_assets;` 独立编译验证。

pub mod changelog;
pub mod cmd_zh;
pub mod effect_catalog;
pub mod icons;
pub mod sample_compile;
pub mod sample_doc;
pub mod shortcuts;
pub mod tokens;
"""


def collect_all(frontend: Path, native_dir: Path, out_dir: Path, server: str, log):
    repo_root = frontend.parent  # 前端所在仓库根（-wt 或主工作区）
    index_html = read_text(frontend / "index.html")
    cmd_zh_js = read_text(frontend / "js" / "command-zh.js")
    show_syntax_js = read_text(frontend / "js" / "domain" / "show-syntax.js")
    main_js = read_text(frontend / "js" / "main.js")
    dialogs_path = frontend / "js" / "dialogs.js"
    dialogs_js = read_text(dialogs_path) if dialogs_path.is_file() else ""
    # v0.2.x 控制器拆分后快捷键总表迁入 features/dialogs/context-cmdk.js
    dialogs_split = frontend / "js" / "features" / "dialogs" / "context-cmdk.js"
    if dialogs_split.is_file():
        dialogs_js += "\n" + read_text(dialogs_split)
    changelog_text = read_text(frontend / "guide" / "zh-CN" / "changelog.json")

    sources_hash = {
        "frontend/index.html": sha256_text(index_html),
        "frontend/skins/echo/tokens.css": sha256_text(read_text(frontend / "skins" / "echo" / "tokens.css")),
        "frontend/js/command-zh.js": sha256_text(cmd_zh_js),
        "frontend/js/domain/show-syntax.js": sha256_text(show_syntax_js),
        "frontend/js/main.js": sha256_text(main_js),
        "frontend/guide/zh-CN/changelog.json": sha256_text(changelog_text),
        "native-ui/tools/sync_from_web.py": sha256_text(read_text(Path(__file__).resolve())),
    }
    tokens_all = []
    for skin in ("echo", "macos", "studio"):
        tp = frontend / "skins" / skin / "tokens.css"
        if tp.is_file():
            txt = read_text(tp)
            rel = f"frontend/skins/{skin}/tokens.css"
            sources_hash[rel] = sha256_text(txt)
            rows = parse_css_vars(txt, skin)
            tokens_all.extend(rows)
            log(f"  [token] {skin}: {len(rows)} 项（light/dark 分开统计）")
    if dialogs_js:
        sources_hash["frontend/js/dialogs.js"] = sha256_text(dialogs_js)
    if dialogs_split.is_file():
        sources_hash["frontend/js/features/dialogs/context-cmdk.js"] = sha256_text(read_text(dialogs_split))
    for extra_rel, p in (
        ("crates/kernel/src/lib.rs", repo_root / "crates" / "kernel" / "src" / "lib.rs"),
        ("native-ui/crates/mw-ui-core/src/shortcut.rs", native_dir / "crates" / "mw-ui-core" / "src" / "shortcut.rs"),
    ):
        if p.is_file():
            sources_hash[extra_rel] = sha256_text(read_text(p))

    log("[1/6] 解析 SVG 图标与主题 token…")
    icons = parse_icons(index_html)
    log(f"  [图标] index.html 提取到 {len(icons)} 个 i-* 图标")

    log("[2/6] 解析中文指令词典与 SYNTHETIC 效果…")
    cmd_dicts = parse_cmd_dicts(cmd_zh_js)
    synthetic = parse_synthetic(show_syntax_js)
    log(f"  [指令] tagName={len(cmd_dicts['tagName'])} methodWord={len(cmd_dicts['methodWord'])} "
        f"common={len(cmd_dicts['common'])} music={len(cmd_dicts['music'])} synthetic={len(synthetic)}")

    log("[3/6] 解析更新记录与快捷键…")
    cl = parse_changelog(changelog_text)
    sc_rows = []
    seen_sc = set()

    def push_sc(keys, label, scope, source):
        k = (str(keys).strip(), str(label).strip())
        if not k[0] or not k[1] or k in seen_sc:
            return
        seen_sc.add(k)
        sc_rows.append((k[0], k[1], scope, source))

    extracted_main = extract_shortcuts_from_main(main_js)
    extracted_dialogs = parse_dialog_shortcut_rows(dialogs_js)
    for keys, label, scope in extracted_main:
        push_sc(keys, label, scope, "main_js")
    for keys, label, scope in extracted_dialogs:
        push_sc(keys, label, scope, "dialogs_help")
    builtin_core_rs = native_dir / "crates" / "mw-ui-core" / "src" / "shortcut.rs"
    core_rs_count = 0
    if builtin_core_rs.is_file():
        for keys, label, scope, _in_input in parse_core_shortcuts_from_rs(read_text(builtin_core_rs)):
            push_sc(keys, label, scope, "core_shortcut_rs")
            core_rs_count += 1
    for keys, label in BUILTIN_SHORTCUTS:
        push_sc(keys, label, "global", "builtin")
    sc_sources = {
        "main_js": len(extracted_main),
        "dialogs_help": len(extracted_dialogs),
        "core_shortcut_rs": sum(1 for r in sc_rows if r[3] == "core_shortcut_rs"),
        "builtin": sum(1 for r in sc_rows if r[3] == "builtin"),
        "merged_total": len(sc_rows),
    }
    log(f"  [快捷键] 自动提取 main.js={len(extracted_main)}、dialogs.js={len(extracted_dialogs)}、原生权威表={core_rs_count}，合并去重后 {len(sc_rows)} 条")

    log("[4/6] 拉取在线快照与效果目录（不在线自动回退本地快照）…")
    live = fetch_live_assets(server, log)
    if isinstance(live.get("synthetic"), list) and live["synthetic"]:
        synthetic = live["synthetic"]
    perf_effects, fx_origin = build_effects_compact(
        live.get("perf_effects"),
        native_dir / "crates" / "mw-ui-core" / "src" / "show_catalog.json",
        synthetic,
        out_dir / "effect_catalog.rs",
    )
    log(f"  [效果目录] 来源 {fx_origin}，合并 SYNTHETIC 后共 {len(perf_effects)} 条")
    snap_rs, snap_texts, snap_meta = prepare_snapshots(repo_root, native_dir, out_dir, live, log)

    gen_files = {
        "icons.rs": gen_icons_rs(icons),
        "tokens.rs": gen_tokens_rs(tokens_all),
        "cmd_zh.rs": gen_cmd_zh_rs(cmd_dicts, synthetic),
        "effect_catalog.rs": gen_effect_catalog_rs(perf_effects),
        "changelog.rs": gen_changelog_rs(cl),
        "shortcuts.rs": gen_shortcuts_rs(sc_rows, sc_sources),
        "sample_doc.rs": snap_rs["sample_doc.rs"],
        "sample_compile.rs": snap_rs["sample_compile.rs"],
        "mod.rs": MOD_RS,
    }
    extra_files = {
        "changelog_data.rs": (native_dir / "crates" / "mw-ui-echo" / "src" / "changelog_data.rs",
                              gen_echo_changelog_data_rs(changelog_text)),
    }

    # 图标单一来源：生产直接消费 gen_assets/icons.rs（旧的 echo/icons_data.rs 已删除），
    # 这里对已生成文件做一次结构自检，--check 本身还会逐字节比对 gen_files["icons.rs"]。
    existing_icons_rs = out_dir / "icons.rs"
    icon_diff = compare_existing_icons(read_text(existing_icons_rs) if existing_icons_rs.is_file() else "", icons)

    counts = {
        "icons": len(icons),
        "tokens": len(tokens_all),
        "cmd_tag_name": len(cmd_dicts.get("tagName", {})),
        "cmd_method_word": len(cmd_dicts.get("methodWord", {})),
        "cmd_common": len(cmd_dicts.get("common", {})),
        "cmd_music": len(cmd_dicts.get("music", {})),
        "cmd_setting": len(cmd_dicts.get("setting", {})),
        "synthetic_effects": len(synthetic),
        "effect_catalog": len(perf_effects),
        "changelog_versions": len(cl["versions"]),
        "changelog_entries": sum(len(v.get("entries") or []) for v in json.loads(changelog_text).get("versions") or []),
        "shortcuts": len(sc_rows),
        "files_generated": len(gen_files) + len(extra_files),
    }

    sources_hash["native-ui/crates/mw-ui-core/src/show_catalog.json"] = (
        sha256_text(read_text(native_dir / "crates" / "mw-ui-core" / "src" / "show_catalog.json"))
        if (native_dir / "crates" / "mw-ui-core" / "src" / "show_catalog.json").is_file() else ""
    )

    # manifest 排除 generated_at / online 等易抖动字段以外不影响 --check：--check 只比对 .rs 与快照文件和 manifest 的确定性字段
    manifest = {
        "schema": SCHEMA_VERSION,
        "generated_at": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "frontend_dir": str(frontend.resolve()),
        "output_dir": str(out_dir.resolve()),
        "source_sha256": sources_hash,
        "asset_counts": counts,
        "icons_data_diff": icon_diff,
        "shortcuts_sources": sc_sources,
        "snapshots": snap_meta,
        "live_fetch": {"online": live.get("online", False), "effect_origin": fx_origin},
        "generated_files": sorted(list(gen_files.keys()) + ["mw-ui-echo/src/" + k for k in extra_files.keys()]),
        "consumer_integration": '#[path = "gen_assets/mod.rs"] pub mod gen_assets;',
        "sync_bridge_integration": '#[path = "sync_bridge.rs"] pub mod sync_bridge;',
    }
    return gen_files, snap_texts, extra_files, manifest


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description="摸工坊前端 → 原生 UI 资产单源同步工具（纯标准库）")
    parser.add_argument("--frontend", default=str(default_frontend_dir()),
                        help="Web 前端目录（默认优先同级 摸工坊-wt/frontend，其次主工作区 frontend/，可用 MW_WEB_FRONTEND 覆盖）")
    parser.add_argument("--out-dir", default=str(DEFAULT_NATIVE_DIR / "crates" / "mw-ui-core" / "src" / "gen_assets"),
                        help="Rust 生成目录（默认 native-ui/crates/mw-ui-core/src/gen_assets）")
    parser.add_argument("--native-dir", default=str(DEFAULT_NATIVE_DIR), help="native-ui 目录")
    parser.add_argument("--server", default=os.environ.get("MW_SYNC_SERVER", "http://127.0.0.1:8787"),
                        help="可选本地服务端地址，在线时拉取 /api/sample、/api/compile、/api/perf/catalog")
    parser.add_argument("--check", action="store_true", help="只检查是否与前端源文件一致，不写文件（供 CI 门禁）；有漂移时退出码为 1")
    parser.add_argument("--quiet", action="store_true", help="减少日志输出")
    args = parser.parse_args(argv)

    def log(msg):
        if not args.quiet:
            print(msg, flush=True)

    frontend = Path(args.frontend).resolve()
    out_dir = Path(args.out_dir).resolve()
    native_dir = Path(args.native_dir).resolve()
    if not (frontend / "index.html").is_file():
        print(f"[错误] 找不到前端入口 {frontend / 'index.html'}", file=sys.stderr)
        return 2

    log(f"[sync_from_web] frontend = {frontend}")
    log(f"[sync_from_web] out_dir  = {out_dir}")
    log(f"[sync_from_web] 模式     = {'--check（只读检查）' if args.check else '生成写入'}")

    gen_files, snap_texts, extra_files, manifest = collect_all(frontend, native_dir, out_dir, args.server, log)

    snap_dir = native_dir / "generated" / "snapshots"
    manifest_path = native_dir / "generated" / "manifest.json"

    stale = []
    if args.check:
        for name, content in gen_files.items():
            p = out_dir / name
            if not p.is_file() or read_text(p) != content:
                stale.append(str(p))
        for name, content in snap_texts.items():
            p = snap_dir / name
            if not p.is_file() or read_text(p) != content:
                stale.append(str(p))
        for _name, (p, content) in extra_files.items():
            if not p.is_file() or read_text(p) != content:
                stale.append(str(p))
        # manifest 只比对确定性字段（忽略 generated_at 与在线探测差异字段）
        if manifest_path.is_file():
            try:
                old_m = json.loads(read_text(manifest_path))
                for k in ("source_sha256", "asset_counts", "generated_files"):
                    if old_m.get(k) != manifest.get(k):
                        stale.append(str(manifest_path) + f"#{k}")
            except Exception:
                stale.append(str(manifest_path) + "(损坏)")
        else:
            stale.append(str(manifest_path))

        log("")
        log("[--check 报告]")
        log(f"  图标表：Web 提取 {manifest['asset_counts']['icons']} 个；现有 icons_data.rs {manifest['icons_data_diff']['existing_count']} 个，"
            f"与最新 index.html 差异数 = {manifest['icons_data_diff']['diff_count']}")
        if manifest["icons_data_diff"]["diff_count"]:
            log(f"  icons_data.rs 差异明细：{json.dumps(manifest['icons_data_diff'], ensure_ascii=False)}")
        log(f"  资产条目统计：{json.dumps(manifest['asset_counts'], ensure_ascii=False)}")
        if stale:
            print(f"[--check 未通过] 有 {len(stale)} 处与源文件不同步（请先运行 py -3 native-ui/tools/sync_from_web.py）：", file=sys.stderr)
            for s in stale[:30]:
                print("  - " + s, file=sys.stderr)
            return 1
        log("[--check 通过] gen_assets、快照与 manifest 均为最新。")
        return 0

    for name, content in gen_files.items():
        write_if_changed(out_dir / name, content)
    for _name, (p, content) in extra_files.items():
        write_if_changed(p, content)
    write_if_changed(snap_dir / ".keep", "generated snapshots directory\n")
    for name, content in snap_texts.items():
        write_if_changed(snap_dir / name, content)
    write_if_changed(manifest_path, json.dumps(manifest, ensure_ascii=False, indent=2, sort_keys=True) + "\n")

    log("")
    log("[同步完成] 报告摘要：")
    log(f"  1. 图标 ICONS：{manifest['asset_counts']['icons']} 个；对比现有 icons_data.rs："
        f"现有 {manifest['icons_data_diff']['existing_count']} 个，差异数 = {manifest['icons_data_diff']['diff_count']}"
        + ("（一致）" if manifest["icons_data_diff"]["diff_count"] == 0 else f" 明细 {json.dumps(manifest['icons_data_diff'], ensure_ascii=False)}"))
    log(f"  2. 主题 token TOKEN_TABLE：{manifest['asset_counts']['tokens']} 条（echo/macos/studio × light/dark）")
    log(f"  3. 中文指令词典：tagName={manifest['asset_counts']['cmd_tag_name']}，methodWord={manifest['asset_counts']['cmd_method_word']}，"
        f"common={manifest['asset_counts']['cmd_common']}，music={manifest['asset_counts']['cmd_music']}；"
        f"SYNTHETIC={manifest['asset_counts']['synthetic_effects']}；完整效果目录={manifest['asset_counts']['effect_catalog']} 条")
    log(f"  4. 更新记录 CHANGELOG：{manifest['asset_counts']['changelog_versions']} 个版本")
    log(f"  5. 快捷键 SHORTCUT_ITEMS：{manifest['asset_counts']['shortcuts']} 条（来源分布 {json.dumps(manifest['shortcuts_sources'], ensure_ascii=False)}）")
    log(f"  6. manifest.json 已写入 {manifest_path}")
    log(f"  快照在线更新：{'是' if manifest['snapshots']['live_fetched'] else '否（服务不在线或未拉到新数据，已保留本地快照）'}")
    log('  主线接入：在 mw-ui-core/src/lib.rs 加 `#[path = "gen_assets/mod.rs"] pub mod gen_assets;`')
    return 0


if __name__ == "__main__":
    sys.exit(main())
