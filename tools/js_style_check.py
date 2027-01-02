#!/usr/bin/env python3
"""前端 JS 轻量风格门禁（纯标准库，零依赖）。

检查项（低误报、可自动修复）：
  - 制表符缩进 / 行尾空白 / 缺文件尾换行 / UTF-8 BOM
  - 缺少 `'use strict';`（纯数据文件白名单除外）
  - 代码层 `var` 声明（统一 const/let）
  - 代码层双引号字符串字面量（模板字符串里的 HTML 属性不在此列；含单引号且不含双引号的串允许双引号）
  - 非 null/undefined 的宽松相等 `==` / `!=`（统一 `===` / `!==`）
  - 危险的恒等 HTML 转义降级 `esc/safe = ... => String(... == null ? '' : ...)`（统一 `MW.esc || MW.Shared.esc`）

用法：py -3 -B tools/js_style_check.py [--list] [文件...]
"""
from __future__ import annotations
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
JS_ROOT = ROOT / 'frontend' / 'js'

# 纯数据 / 生成文件：保留生成时的双引号与紧凑格式。
DATA_FILES = {'voices.js'}


def iter_files(args):
    if args:
        for a in args:
            p = Path(a)
            if not p.is_absolute():
                p = ROOT / p
            yield p
        return
    for p in sorted(JS_ROOT.rglob('*.js')):
        if 'vendor' in p.parts:
            continue
        yield p


def is_ident(c: str) -> bool:
    return c.isalnum() or c in '_$' or ord(c) > 127


class Scanner:
    """只识别注释 / 字符串 / 模板 / 正则边界的轻量词法扫描。"""

    def __init__(self, text: str):
        self.t = text
        self.n = len(text)
        self.i = 0
        self.line = 1
        self.doubles: list[tuple[int, str]] = []
        self.vars: list[tuple[int, str]] = []
        self.loose_eq: list[tuple[int, str]] = []
        self.prev = ''
        self.last_word = ''

    def adv(self, k: int = 1):
        chunk = self.t[self.i:self.i + k]
        self.line += chunk.count('\n')
        self.i += k

    def skip_space(self):
        while self.i < self.n and self.t[self.i] in ' \t\r\n':
            if self.t[self.i] == '\n':
                self.line += 1
            elif self.t[self.i] in ' \t\r':
                pass
            self.i += 1

    def skip_line_comment(self):
        j = self.t.find('\n', self.i)
        self.i = self.n if j < 0 else j

    def skip_block_comment(self):
        j = self.t.find('*/', self.i + 2)
        end = self.n if j < 0 else j + 2
        self.line += self.t.count('\n', self.i, end)
        self.i = end

    def skip_string(self, quote: str, record: bool, start_line: int | None = None):
        i = self.i + 1
        while i < self.n:
            c = self.t[i]
            if c == '\\':
                if i + 1 < self.n and self.t[i + 1] == '\n':
                    self.line += 1
                i += 2
                continue
            if c == quote:
                break
            if c == '\n':
                self.line += 1
            i += 1
        end = min(i + 1, self.n)
        if record and quote == '"':
            raw = self.t[self.i:end]
            inner = raw[1:-1] if len(raw) >= 2 and raw.endswith('"') else raw[1:]
            # 允许：内容含单引号且不含未转义双引号（如 "it's" / "'"），避免为了单引号反而要转义。
            unescaped_dq = any(inner[k] == '"' and (k == 0 or inner[k - 1] != '\\') for k in range(len(inner)))
            allow = ("'" in inner) and not unescaped_dq
            if not allow:
                self.doubles.append((start_line or self.line, raw[:40].replace('\n', '\\n')))
        self.i = end

    def skip_template(self):
        i = self.i + 1
        while i < self.n:
            c = self.t[i]
            if c == '\\':
                if i + 1 < self.n and self.t[i + 1] == '\n':
                    self.line += 1
                i += 2
                continue
            if c == '`':
                i += 1
                break
            if c == '\n':
                self.line += 1
                i += 1
                continue
            if c == '$' and i + 1 < self.n and self.t[i + 1] == '{':
                self.i = i + 2
                self.skip_expr_braces()
                i = self.i
                continue
            i += 1
        self.i = i
        self.prev, self.last_word = 'str', ''

    def skip_expr_braces(self):
        """位于模板 ${ 之后；扫描到匹配的 } 为止，记录其中的代码层字符串与 var。"""
        depth = 1
        while self.i < self.n and depth > 0:
            c = self.t[self.i]
            if c == '\n':
                self.line += 1
                self.i += 1
                continue
            if c in ' \t\r':
                self.i += 1
                continue
            if c == '/' and self.i + 1 < self.n and self.t[self.i + 1] == '/':
                self.skip_line_comment()
                continue
            if c == '/' and self.i + 1 < self.n and self.t[self.i + 1] == '*':
                self.skip_block_comment()
                continue
            if c in ('"', "'"):
                self.skip_string(c, record=True)
                self.prev, self.last_word = 'str', ''
                continue
            if c == '`':
                self.skip_template()
                continue
            if c == '/':
                can_regex = self.prev in '' or self.prev in '([{,;:=!?&|+-*%^~<>'
                if self.last_word in ('return', 'typeof', 'case', 'in', 'of', 'new', 'delete', 'void', 'throw', 'else', 'do'):
                    can_regex = True
                if can_regex:
                    j = self.i + 1
                    in_class = False
                    while j < self.n:
                        ch = self.t[j]
                        if ch == '\\':
                            j += 2
                            continue
                        if ch == '[':
                            in_class = True
                        elif ch == ']':
                            in_class = False
                        elif ch == '/' and not in_class:
                            break
                        elif ch == '\n':
                            break
                        j += 1
                    self.i = min(j + 1, self.n)
                    while self.i < self.n and is_ident(self.t[self.i]):
                        self.i += 1
                    self.prev, self.last_word = 'regex', ''
                    continue
            if c == '{':
                depth += 1
                self.i += 1
                continue
            if c == '}':
                depth -= 1
                self.i += 1
                continue
            if is_ident(c):
                j = self.i
                while j < self.n and is_ident(self.t[j]):
                    j += 1
                word = self.t[self.i:j]
                if word == 'var':
                    k = j
                    while k < self.n and self.t[k] in ' \t\r\n':
                        k += 1
                    if k < self.n and (is_ident(self.t[k]) or self.t[k] in '[{'):
                        self.vars.append((self.line, self.t[self.i:min(j + 24, self.n)].split('\n')[0]))
                self.prev, self.last_word = 'a', word
                self.i = j
                continue
            if c in ('=', '!') and self.i + 1 < self.n and self.t[self.i + 1] == '=':
                if self.i + 2 < self.n and self.t[self.i + 2] == '=':
                    self.i += 3
                else:
                    tail = self.t[self.i + 2:self.i + 24].lstrip()
                    head = self.t[max(0, self.i - 16):self.i].rstrip()
                    is_nullish = (
                        tail.startswith('null') or tail.startswith('undefined')
                        or head.endswith('null') or head.endswith('undefined')
                    )
                    if not is_nullish:
                        self.loose_eq.append((self.line, self.t[max(0, self.i - 10):min(self.i + 14, self.n)].replace('\n', ' ')))
                    self.i += 2
                self.prev, self.last_word = 'op', ''
                continue
            self.prev = c
            self.last_word = ''
            self.i += 1

    def run(self):
        t, n = self.t, self.n
        while self.i < n:
            c = t[self.i]
            if c == '\n':
                self.line += 1
                self.i += 1
                continue
            if c in ' \t\r':
                self.i += 1
                continue
            if c == '/' and self.i + 1 < n and t[self.i + 1] == '/':
                self.skip_line_comment()
                continue
            if c == '/' and self.i + 1 < n and t[self.i + 1] == '*':
                self.skip_block_comment()
                continue
            if c in ('"', "'"):
                self.skip_string(c, record=True)
                self.prev, self.last_word = 'str', ''
                continue
            if c == '`':
                self.skip_template()
                continue
            if c == '/':
                can_regex = self.prev in '' or self.prev in '([{,;:=!?&|+-*%^~<>'
                if self.last_word in ('return', 'typeof', 'case', 'in', 'of', 'new', 'delete', 'void', 'throw', 'else', 'do'):
                    can_regex = True
                if can_regex:
                    j = self.i + 1
                    in_class = False
                    while j < n:
                        ch = t[j]
                        if ch == '\\':
                            j += 2
                            continue
                        if ch == '[':
                            in_class = True
                        elif ch == ']':
                            in_class = False
                        elif ch == '/' and not in_class:
                            break
                        elif ch == '\n':
                            break
                        j += 1
                    self.i = min(j + 1, n)
                    while self.i < n and is_ident(t[self.i]):
                        self.i += 1
                    self.prev, self.last_word = 'regex', ''
                    continue
            if is_ident(c):
                j = self.i
                while j < n and is_ident(t[j]):
                    j += 1
                word = t[self.i:j]
                if word == 'var':
                    k = j
                    while k < n and t[k] in ' \t\r\n':
                        k += 1
                    if k < n and (is_ident(t[k]) or t[k] in '[{'):
                        self.vars.append((self.line, t[self.i:min(j + 24, n)].split('\n')[0]))
                self.last_word = word
                self.prev = 'a'
                self.i = j
                continue
            if c in ('=', '!') and self.i + 1 < n and t[self.i + 1] == '=':
                if self.i + 2 < n and t[self.i + 2] == '=':
                    self.i += 3
                else:
                    tail = t[self.i + 2:self.i + 24].lstrip()
                    head = t[max(0, self.i - 16):self.i].rstrip()
                    is_nullish = (
                        tail.startswith('null') or tail.startswith('undefined')
                        or head.endswith('null') or head.endswith('undefined')
                    )
                    if not is_nullish:
                        self.loose_eq.append((self.line, t[max(0, self.i - 10):min(self.i + 14, n)].replace('\n', ' ')))
                    self.i += 2
                self.last_word = ''
                self.prev = 'op'
                continue
            self.last_word = ''
            self.prev = c
            self.i += 1
        return self.doubles, self.vars, self.loose_eq


def check_file(p: Path):
    errs = []
    rel = p.relative_to(ROOT).as_posix()
    try:
        raw = p.read_bytes()
        text = raw.decode('utf-8')
    except Exception as e:  # noqa: BLE001
        return [f'{rel}: 无法读取 UTF-8（{e}）']
    if raw.startswith(b'\xef\xbb\xbf'):
        errs.append(f'{rel}:1: 含 UTF-8 BOM')
    text = text.replace('\r\n', '\n').replace('\r', '\n')
    if text and not text.endswith('\n'):
        errs.append(f'{rel}: 文件尾缺少换行')
    lines = text.split('\n')
    for no, l in enumerate(lines, 1):
        if l.endswith(' ') or l.endswith('\t'):
            errs.append(f'{rel}:{no}: 行尾空白')
        if l.startswith('\t'):
            errs.append(f'{rel}:{no}: 使用制表符缩进')
    name = p.name
    if "'use strict'" not in text and p.suffix == '.js':
        errs.append(f"{rel}: 缺少 'use strict';")
    if name not in DATA_FILES:
        doubles, vars_, loose_eq = Scanner(text).run()
        for no, snippet in doubles:
            errs.append(f'{rel}:{no}: 双引号字符串字面量，请改单引号 {snippet!r}')
        for no, snippet in vars_:
            errs.append(f'{rel}:{no}: 使用了 var，请改 const/let {snippet!r}')
        for no, snippet in loose_eq:
            errs.append(f'{rel}:{no}: 非 null/undefined 的宽松相等 ==/!=，请改 ===/!== {snippet!r}')
        for no, l in enumerate(lines, 1):
            if ('const esc' in l or 'const safe' in l) and 'String(' in l and 'replace(' not in l and 'MW.esc' not in l and 'MW.Shared.esc' not in l and 'ctx.esc' not in l and 'esc ||' not in l:
                errs.append(f'{rel}:{no}: 疑似未转义的恒等 esc/safe 回退')
            elif ('const esc' in l or 'const safe' in l) and '=> String(' in l and 'replace(' not in l and 'MW.esc' not in l and 'MW.Shared.esc' not in l:
                errs.append(f'{rel}:{no}: 疑似恒等 esc/safe 回退，请改用 MW.esc || MW.Shared.esc')
    return errs


def main(argv):
    args = [a for a in argv if not a.startswith('-')]
    files = list(iter_files(args))
    errs = []
    for p in files:
        if p.is_file():
            errs.extend(check_file(p))
    if '--list' in argv:
        print(f'扫描 {len(files)} 个 JS 文件，{len(errs)} 处问题')
    for e in errs[:400]:
        print(e)
    if len(errs) > 400:
        print(f'… 其余 {len(errs) - 400} 处省略')
    if not errs:
        print(f'PASS js_style_check：{len(files)} 个文件')
        return 0
    return 1


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
