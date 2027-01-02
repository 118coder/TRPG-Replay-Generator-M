# -*- coding: utf-8 -*-
"""摸工坊原生 UI 自动化验收脚本（纯标准库，不占用 C 盘，不写注册表，不进回收站）。

功能：
  1. 启动原生 exe（固定逻辑尺寸 1480×880），等待窗口渲染；
  2. 截取客户区 BMP，并转成无损 PNG（方便直接人工审阅）；
  3. 与 Web 基准 PNG 做行扫描（y=90）、竖扫描（x=1000）结构色带比对；
  4. 支持模拟鼠标点击（用于切设置页、手动切 egui、点击「测试自动降级到 egui」自检按钮）。

用法：
  py -3 native-ui/tools/verify_ui.py --exe <exe路径> --mode pro --offline --shot <out.png>
  py -3 native-ui/tools/verify_ui.py --compare <web.png> <native.png> [--y 90] [--x 1000]
"""
import argparse, ctypes, json, os, struct, subprocess, sys, time, zlib
from ctypes import wintypes

u32 = ctypes.windll.user32
gdi32 = ctypes.windll.gdi32
try:
    ctypes.windll.shcore.SetProcessDpiAwareness(2)
except Exception:
    pass


def run_cmd(cmd):
    r = subprocess.run(cmd, capture_output=True, text=True, encoding='utf-8', errors='replace')
    if r.returncode != 0:
        raise RuntimeError(f'command failed: {cmd}\n{r.stdout}\n{r.stderr}')
    return r.stdout


def decode_png(path):
    d = open(path, 'rb').read()
    pos = 8
    idat = bytearray()
    w = h = ct = 0
    while pos < len(d):
        ln = struct.unpack('>I', d[pos:pos + 4])[0]
        typ = d[pos + 4:pos + 8]
        body = d[pos + 8:pos + 8 + ln]
        pos += 12 + ln
        if typ == b'IHDR':
            w, h, _, ct, _, _, _ = struct.unpack('>IIBBBBB', body)
        elif typ == b'IDAT':
            idat += body
        elif typ == b'IEND':
            break
    raw = zlib.decompress(bytes(idat))
    ch = {0: 1, 2: 3, 4: 2, 6: 4}[ct]
    stride = w * ch
    rows = []
    prev = bytearray(stride)
    p = 0
    for _y in range(h):
        f = raw[p]
        p += 1
        line = bytearray(raw[p:p + stride])
        p += stride
        if f == 1:
            for i in range(ch, stride):
                line[i] = (line[i] + line[i - ch]) & 255
        elif f == 2:
            for i in range(stride):
                line[i] = (line[i] + prev[i]) & 255
        elif f == 3:
            for i in range(stride):
                a = line[i - ch] if i >= ch else 0
                line[i] = (line[i] + ((a + prev[i]) >> 1)) & 255
        elif f == 4:
            for i in range(stride):
                a = line[i - ch] if i >= ch else 0
                b = prev[i]
                c = prev[i - ch] if i >= ch else 0
                pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[i] = (line[i] + pr) & 255
        prev = line
        rows.append(bytes(line))
    return w, h, ch, rows


def decode_bmp(path):
    d = open(path, 'rb').read()
    off = struct.unpack('<I', d[10:14])[0]
    w, h = struct.unpack('<ii', d[18:26])
    bpp = struct.unpack('<H', d[28:30])[0]
    step = (bpp // 8) * w
    pad = (step + 3) & ~3
    H = abs(h)
    flip = h > 0
    rows = []
    for y in range(H):
        sy = (H - 1 - y) if flip else y
        base = off + sy * pad
        line = bytearray()
        for x in range(w):
            i = base + x * (bpp // 8)
            line += bytes([d[i + 2], d[i + 1], d[i]])  # RGB
        rows.append(bytes(line))
    return w, H, 3, rows


def load_rgb(path):
    if path.lower().endswith('.png'):
        return decode_png(path)
    return decode_bmp(path)


def save_png(path, w, h, rows):
    raw = bytearray()
    for r in rows:
        raw.append(0)
        raw += r

    def chunk(t, b):
        return struct.pack('>I', len(b)) + t + b + struct.pack('>I', zlib.crc32(t + b) & 0xffffffff)

    out = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0))
    out += chunk(b'IDAT', zlib.compress(bytes(raw), 6)) + chunk(b'IEND', b'')
    open(path, 'wb').write(out)


def scale_to(rows, sw, sh, tw, th):
    out = []
    for y in range(th):
        sy = min(sh - 1, int((y + 0.5) * sh / th))
        src = rows[sy]
        line = bytearray()
        for x in range(tw):
            sx = min(sw - 1, int((x + 0.5) * sw / tw))
            line += src[sx * 3:sx * 3 + 3]
        out.append(bytes(line))
    return out


def find_window(title="摸工坊 · 原生界面"):
    hwnd = u32.FindWindowW(None, title)
    if hwnd:
        return hwnd
    if not hwnd:
        # 枚举兜底（部分系统窗口标题带后缀）
        found = []

        @ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
        def cb(h, _):
            if u32.IsWindowVisible(h):
                n = u32.GetWindowTextLengthW(h)
                if n > 0:
                    buf = ctypes.create_unicode_buffer(n + 2)
                    u32.GetWindowTextW(h, buf, n + 1)
                    if buf.value == "摸工坊 · 原生界面":
                        found.append(h)
                        return False
            return True

        u32.EnumWindows(cb, 0)
        if found:
            return found[0]
    return hwnd


class PT(ctypes.Structure):
    _fields_ = [('x', ctypes.c_long), ('y', ctypes.c_long)]


def client_origin(hwnd):
    u32.ShowWindow(hwnd, 9)
    u32.SetForegroundWindow(hwnd)
    time.sleep(0.3)
    r = wintypes.RECT()
    u32.GetClientRect(hwnd, ctypes.byref(r))
    pt = PT(0, 0)
    u32.ClientToScreen(hwnd, ctypes.byref(pt))
    return pt.x, pt.y, r.right - r.left, r.bottom - r.top


def find_window_by_pid(pid):
    found = []
    @ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
    def cb(h, _):
        if u32.IsWindowVisible(h):
            wp = wintypes.DWORD()
            u32.GetWindowThreadProcessId(h, ctypes.byref(wp))
            if wp.value == pid:
                n = u32.GetWindowTextLengthW(h)
                buf = ctypes.create_unicode_buffer(n + 2)
                u32.GetWindowTextW(h, buf, n + 1)
                if '原生界面' in buf.value or 'moworkshop' in buf.value.lower():
                    found.append(h)
        return True
    u32.EnumWindows(cb, 0)
    return found[0] if found else 0

def grab_client_bmp(out_path, pid=None):
    hwnd = find_window_by_pid(pid) if pid else 0
    if not hwnd:
        hwnd = find_window()
    if not hwnd:
        raise RuntimeError('找不到原生窗口「摸工坊 · 原生界面」')
    u32.ShowWindow(hwnd, 9)
    u32.BringWindowToTop(hwnd)
    u32.SetWindowPos(hwnd, wintypes.HWND(-1), 0, 0, 0, 0, 0x0003 | 0x0040)
    u32.SetForegroundWindow(hwnd)
    time.sleep(0.5)
    x, y, w, h = client_origin(hwnd)
    hdc = u32.GetDC(0)
    mem = gdi32.CreateCompatibleDC(hdc)
    bmp = gdi32.CreateCompatibleBitmap(hdc, w, h)
    gdi32.SelectObject(mem, bmp)
    gdi32.BitBlt(mem, 0, 0, w, h, hdc, x, y, 0x00CC0020 | 0x40000000)

    class BI(ctypes.Structure):
        _fields_ = [('size', wintypes.DWORD), ('w', wintypes.LONG), ('h', wintypes.LONG),
                    ('planes', wintypes.WORD), ('bits', wintypes.WORD), ('comp', wintypes.DWORD),
                    ('szimg', wintypes.DWORD), ('xppm', wintypes.LONG), ('yppm', wintypes.LONG),
                    ('clrused', wintypes.DWORD), ('clrimp', wintypes.DWORD)]

    bi = BI()
    bi.size = ctypes.sizeof(BI)
    bi.w = w
    bi.h = -h
    bi.planes = 1
    bi.bits = 24
    bi.comp = 0
    stride = ((w * 3 + 3) // 4) * 4
    buf = ctypes.create_string_buffer(stride * h)
    gdi32.GetDIBits(mem, bmp, 0, h, buf, ctypes.byref(bi), 0)
    gdi32.DeleteObject(bmp)
    gdi32.DeleteDC(mem)
    u32.ReleaseDC(0, hdc)
    # 直接转无损 PNG
    raw = buf.raw
    rows = []
    for yy in range(h):
        base = yy * stride
        line = bytearray()
        for xx in range(w):
            i = base + xx * 3
            line += bytes([raw[i + 2], raw[i + 1], raw[i]])
        rows.append(bytes(line))
    png_path = out_path if out_path.lower().endswith('.png') else out_path + '.png'
    save_png(png_path, w, h, rows)
    u32.SetWindowPos(hwnd, wintypes.HWND(-2), 0, 0, 0, 0, 0x0003 | 0x0040)  # 取消置顶 HWND_NOTOPMOST
    return png_path, w, h, x, y


def hexpx(row, x):
    i = x * 3
    return '#%02x%02x%02x' % (row[i], row[i + 1], row[i + 2])


def runs_row(rows, y, min_len=6):
    row = rows[y]
    w = len(row) // 3
    out = []
    cur = hexpx(row, 0)
    st = 0
    for x in range(1, w):
        c = hexpx(row, x)
        if c != cur:
            if x - st >= min_len:
                out.append((st, x - 1, cur))
            cur = c
            st = x
    if w - st >= min_len:
        out.append((st, w - 1, cur))
    return out


def runs_col(rows, x, min_len=6):
    h = len(rows)
    out = []
    cur = hexpx(rows[0], x)
    st = 0
    for y in range(1, h):
        c = hexpx(rows[y], x)
        if c != cur:
            if y - st >= min_len:
                out.append((st, y - 1, cur))
            cur = c
            st = y
    if h - st >= min_len:
        out.append((st, h - 1, cur))
    return out


def click_client(hwnd, lx, ly, phys_w, phys_h):
    x, y, w, h = client_origin(hwnd)
    px, py = x + int(lx * w / 1480.0), y + int(ly * h / 880.0)
    u32.SetCursorPos(px, py)
    time.sleep(0.2)
    u32.mouse_event(2, 0, 0, 0, 0)
    time.sleep(0.06)
    u32.mouse_event(4, 0, 0, 0, 0)
    time.sleep(0.6)
    return px, py


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--exe', default=r'E:\网页小工具\摸工坊\native-ui\dist\moworkshop-native.exe')
    ap.add_argument('--mode', default=None)
    ap.add_argument('--offline', action='store_true')
    ap.add_argument('--server', default=None)
    ap.add_argument('--frontend', default=None)
    ap.add_argument('--skin', default=None)
    ap.add_argument('--theme', default='light')
    ap.add_argument('--home', default=r'E:\mw-build\verify-home')
    ap.add_argument('--open', dest='open_name', default=None)
    ap.add_argument('--shot', default=None)
    ap.add_argument('--compare', nargs=2, default=None)
    ap.add_argument('--runs-y', type=int, default=90)
    ap.add_argument('--runs-x', type=int, default=1000)
    ap.add_argument('--keep-running', action='store_true')
    ap.add_argument('--clicks', default=None, help='逗号分隔的 x,y;x,y 列表（1480×880 逻辑坐标）')
    ap.add_argument('--env', default=None, help='KEY=VAL;KEY2=VAL2 额外环境变量')
    args = ap.parse_args()

    if args.compare:
        w1, h1, _, r1 = load_rgb(args.compare[0])
        w2, h2, _, r2 = load_rgb(args.compare[1])
        if (w2, h2) != (w1, h1):
            r2 = scale_to(r2, w2, h2, w1, h1)
            w2, h2 = w1, h1
        print('WEB y=%d:' % args.runs_y, runs_row(r1, args.runs_y))
        print('NAT y=%d:' % args.runs_y, runs_row(r2, args.runs_y))
        print('WEB x=%d:' % args.runs_x, runs_col(r1, args.runs_x)[:30])
        print('NAT x=%d:' % args.runs_x, runs_col(r2, args.runs_x)[:30])
        # 采样 16 个网格点的平均色差
        diff = 0.0
        cnt = 0
        for gy in range(1, 16):
            for gx in range(1, 16):
                x, y = gx * w1 // 16, gy * h1 // 16
                a, b = hexpx(r1[y], x), hexpx(r2[y], x)
                for k in (1, 3, 5):
                    diff += abs(int(a[k:k+2], 16) - int(b[k:k+2], 16))
                cnt += 3
        print('grid mean abs channel diff (0-255): %.2f' % (diff / max(1, cnt)))
        return

    env = os.environ.copy()
    env['MW_NATIVE_FONT'] = r'E:\网页小工具\摸工坊\frontend\skins\echo\fonts\SourceHanSansCN-Regular.otf'
    if args.env:
        for kv in args.env.split(';'):
            if '=' in kv:
                k, v = kv.split('=', 1)
                env[k] = v

    cmd = [args.exe, '--theme=' + args.theme, '--home=' + args.home]
    if args.offline:
        cmd.append('--offline')
    if args.server:
        cmd.append('--server=' + args.server)
    if args.mode:
        cmd.append('--mode=' + args.mode)
    if args.frontend:
        cmd.append('--frontend=' + args.frontend)
    if args.skin:
        cmd.append('--skin=' + args.skin)
    if args.open_name:
        cmd.append('--open=' + args.open_name)

    os.makedirs(args.home, exist_ok=True)
    # 每次清理该目录的持久前端选择（防止上次手动 egui 记忆污染测试）
    cfg_file = os.path.join(args.home, 'native-ui.json')
    if not args.frontend and os.path.exists(cfg_file):
        try:
            os.remove(cfg_file)
        except Exception:
            pass

    proc = subprocess.Popen(cmd, env=env, cwd=os.path.dirname(args.exe) or None)
    try:
        hwnd = 0
        for _ in range(60):
            time.sleep(0.25)
            hwnd = find_window()
            if hwnd:
                break
        if not hwnd:
            raise RuntimeError('原生窗口启动超时')
        time.sleep(3.5)
        if args.clicks:
            for pair in args.clicks.split(';'):
                lx, ly = map(float, pair.split(','))
                click_client(hwnd, lx, ly, 0, 0)
        time.sleep(1.0)
        if args.shot:
            p, w, h, x, y = grab_client_bmp(args.shot)
            print('screenshot:', p, w, h)
    finally:
        if not args.keep_running:
            try:
                proc.terminate()
                proc.wait(timeout=5)
            except Exception:
                try:
                    proc.kill()
                except Exception:
                    pass


if __name__ == '__main__':
    main()
