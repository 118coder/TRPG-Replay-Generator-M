"""守护 `rules::revision()` 的哈希清单：凡被规则通道（直接或间接）引用的内核源文件都必须在清单里。

背景：`crates/kernel/src/rules.rs::revision()` 只对 `include_str!` 列出的文件做哈希。若 `dispatch` 某个 op
经 `crate::xxx::` 调到了清单外的模块，改那个模块不会改变 revision，原生服务端与浏览器 WASM 就会
「版本号相同、行为不同」。本脚本从清单出发沿 `crate::` 引用求非测试代码的传递闭包，差集非空即失败。

用法：
  python -B tools/check_revision_sources.py          # 校验（CI 门禁）
  python -B tools/check_revision_sources.py --print  # 打印完整清单的 include_str! 行，供粘贴进 revision()
"""
import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / 'crates' / 'kernel' / 'src'
TEST_ATTR = re.compile(r'^\s*#\[cfg\((?:test|all\(test\b)')


def listed_sources() -> list[str]:
    rules = (SRC / 'rules.rs').read_text(encoding='utf-8')
    head, sep, body = rules.partition('pub fn revision()')
    if not sep:
        raise SystemExit('rules.rs 里找不到 pub fn revision()')
    body = body.split('] {', 1)[0]
    return re.findall(r'include_str!\("([\w./-]+)"\)', body)


def strip_tests(text: str) -> str:
    """去掉 #[cfg(test)] 修饰的项（mod/fn/impl 按花括号配对，use/const/static 到分号）。"""
    lines = text.split('\n')
    out, i, n = [], 0, len(lines)
    while i < n:
        if TEST_ATTR.match(lines[i]):
            j = i + 1
            while j < n and lines[j].strip().startswith('#['):
                j += 1
            if j >= n:
                break
            stripped = lines[j].strip()
            if re.match(r'(pub(\([^)]*\))?\s+)?(mod|fn|impl|trait|struct|enum)\b', stripped):
                depth, opened = 0, False
                while j < n:
                    depth += lines[j].count('{') - lines[j].count('}')
                    opened = opened or '{' in lines[j]
                    line = lines[j]
                    j += 1
                    if (opened and depth <= 0) or (not opened and ';' in line):
                        break
                i = j
                continue
            if re.match(r'(pub(\([^)]*\))?\s+)?(use|const|static)\b', stripped):
                while j < n and ';' not in lines[j]:
                    j += 1
                i = j + 1
                continue
            # 其它项（单个字段/语句）：只跳过这一行
            i = j
            continue
        out.append(lines[i])
        i += 1
    return '\n'.join(out)


def module_file(name: str) -> Path | None:
    for cand in (SRC / f'{name}.rs', SRC / name / 'mod.rs', SRC / 'features' / f'{name}.rs', SRC / 'features' / name / 'mod.rs'):
        if cand.is_file():
            return cand
    return None


def crate_refs(text: str) -> set[str]:
    """文本里出现的所有顶层模块名与二段路径（如 `domain::layers`），含 `crate::{a::X, b::Y}` 分组引用。"""
    names = set(re.findall(r'\bcrate::(\w+(?:::\w+)?)', text))
    for group in re.findall(r'\bcrate::\{([^}]*)\}', text):
        for item in group.split(','):
            item = item.strip()
            if item and not item.startswith('('):  # 跳过注释里的括号内容
                head = re.match(r'(\w+(?:::\w+)?)', item)
                if head:
                    names.add(head.group(1))
    return names


def resolve_module_ref(ref: str) -> list[Path]:
    parts = ref.split('::')
    out: list[Path] = []
    if len(parts) == 2:
        a, b = parts
        for cand in (SRC / a / f'{b}.rs', SRC / a / b / 'mod.rs', SRC / 'features' / a / f'{b}.rs'):
            if cand.is_file():
                out.append(cand)
    top = module_file(parts[0])
    if top is not None:
        out.append(top)
    return out


def closure(listed: list[str]) -> tuple[set[str], dict[str, str]]:
    """返回（完整闭包, 首次引用者）。清单里不存在的文件单独报错。"""
    seen, first, queue = set(listed), {}, list(listed)
    while queue:
        rel = queue.pop()
        path = SRC / rel
        if not path.is_file():
            continue
        text = strip_tests(path.read_text(encoding='utf-8'))
        refs = crate_refs(text)
        targets: list[Path] = []
        for name in sorted(refs):
            targets.extend(resolve_module_ref(name))
        for named in re.findall(r'#\[path\s*=\s*"([^"]+)"\]', text):
            sub = (path.parent / named).resolve()
            if sub.is_file() and not sub.name.endswith('tests.rs'):
                targets.append(sub)
        for target in targets:
            r = target.resolve().relative_to(SRC.resolve()).as_posix()
            if r not in seen:
                seen.add(r)
                first.setdefault(r, rel)
                queue.append(r)
    return seen, first


def main() -> int:
    if hasattr(sys.stdout, 'reconfigure'):
        sys.stdout.reconfigure(encoding='utf-8', errors='replace')
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument('--print', action='store_true', help='输出完整闭包的 include_str! 行')
    opts = arg.parse_args()
    listed = listed_sources()
    missing_files = [f for f in listed if not (SRC / f).is_file()]
    if missing_files:
        print('清单里有不存在的文件：', ', '.join(missing_files))
        return 1
    seen, first = closure(listed)
    missing = sorted(seen - set(listed))
    if opts.print:
        for rel in sorted(seen):
            print(f'        include_str!("{rel}"),')
        return 0
    if missing:
        print('rules::revision() 哈希清单漏了被规则通道引用的文件（改它们不会改变 revision）：')
        for rel in missing:
            print(f'  - {rel}   <- 被引用于 {first.get(rel, "?")}')
        print('修复：把上述 include_str! 行补进 crates/kernel/src/rules.rs 的 revision()（可用 --print 生成）。')
        return 1
    print(f'PASS revision 哈希清单覆盖完整闭包（{len(listed)} 个文件）')
    return 0


if __name__ == '__main__':
    sys.exit(main())
