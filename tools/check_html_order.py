#!/usr/bin/env python3
"""校验 frontend/index.html 与 frontend/movie.html 共享脚本的相对加载顺序一致。

允许已知的刻意差异（如 movie.html 里 media-codec.js 在 core.js 之前，被 contract_review.py 断言锁定）。
用法：py -3 -B tools/check_html_order.py
"""
from __future__ import annotations
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT_RE = re.compile(r'<script[^>]+src="([^"]+)"')

# 已知刻意差异的脚本对 (先, 后) —— 当前 index.html 与 movie.html 共享脚本顺序已完全对齐
ALLOWED_INVERSIONS: set[tuple[str, str]] = set()


def scripts_of(rel: str) -> list[str]:
    text = (ROOT / rel).read_text(encoding='utf-8')
    return [m.group(1) for m in SCRIPT_RE.finditer(text)]


def main() -> int:
    idx = scripts_of('frontend/index.html')
    mov = scripts_of('frontend/movie.html')
    idx_pos = {s: i for i, s in enumerate(idx)}
    shared = [s for s in mov if s in idx_pos]
    bad = []
    for i in range(len(shared)):
        for j in range(i + 1, len(shared)):
            a, b = shared[i], shared[j]
            if idx_pos[a] > idx_pos[b] and (a, b) not in ALLOWED_INVERSIONS:
                bad.append((a, b))
    if bad:
        print('FAIL frontend/movie.html 与 frontend/index.html 共享脚本顺序不一致：')
        for a, b in bad[:20]:
            print(f'  movie.html 中 {a} 排在 {b} 之前，但 index.html 相反')
        return 1
    print(f'PASS check_html_order：{len(shared)} 个共享脚本顺序一致（允许已知差异 {len(ALLOWED_INVERSIONS)} 对）')
    return 0


if __name__ == '__main__':
    sys.exit(main())
