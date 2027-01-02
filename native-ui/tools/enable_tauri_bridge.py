# -*- coding: utf-8 -*-
"""安全一键启用 / 检查 / 回滚「Tauri ↔ 原生 UI 互通桥」。

重要安全设计（依据 Tauri 2.13.1 / tauri-build 2.8.1 源码核实）：
  **绝不生成 `src-tauri/permissions/*.toml`**，避免把 `has_app_acl_manifest` 置为 true
  导致现有 10 个老命令（pick_files、projects_location 等）被强制 ACL 拒绝。
  改用 `native_bridge::prepare_context(&mut ctx)` 只放行本桥 6 个命令，老命令零影响。

用法：
  py -3 native-ui/tools/enable_tauri_bridge.py --check
  py -3 native-ui/tools/enable_tauri_bridge.py --apply
  py -3 native-ui/tools/enable_tauri_bridge.py --revert
"""
import argparse, json, os, shutil, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))
SRC_TAURI = os.path.join(ROOT, 'src-tauri')
MAIN_RS = os.path.join(SRC_TAURI, 'src', 'main.rs')
BACKUP = os.path.join(SRC_TAURI, 'src', 'main.rs.bak-native-bridge')
CAP_FILE = os.path.join(SRC_TAURI, 'capabilities', 'native-bridge.json')

COMMANDS = [
    'native_bridge::native_ui_launch',
    'native_bridge::native_ui_switch_mode',
    'native_bridge::ui_sync_publish',
    'native_bridge::ui_sync_read',
    'native_bridge::ui_sync_heartbeat',
    'native_bridge::ui_sync_publish_native',
]


def status():
    txt = open(MAIN_RS, encoding='utf-8').read()
    has_mod = 'mod native_bridge;' in txt
    has_handler = 'native_bridge::native_ui_launch' in txt
    has_ctx = 'native_bridge::prepare_context(&mut ctx)' in txt
    has_cap = os.path.isfile(CAP_FILE)
    ok = has_mod and has_handler and has_ctx and has_cap
    print(json.dumps({
        'mod_native_bridge': has_mod, 'invoke_registered': has_handler,
        'prepare_context': has_ctx, 'capability_file': has_cap, 'ready': ok,
        'forbidden_permissions_dir': os.path.isdir(os.path.join(SRC_TAURI, 'permissions')),
    }, ensure_ascii=False))
    return ok


def apply():
    bridge_src = os.path.join(SRC_TAURI, 'src', 'native_bridge.rs')
    if not os.path.isfile(bridge_src):
        print('ERROR: 缺少 src-tauri/src/native_bridge.rs', file=sys.stderr)
        sys.exit(2)
    txt = open(MAIN_RS, encoding='utf-8').read()
    if not os.path.isfile(BACKUP):
        shutil.copy2(MAIN_RS, BACKUP)
        print('已备份原 main.rs ->', BACKUP)

    # 1. mod 声明
    if 'mod native_bridge;' not in txt:
        if 'mod updater;' in txt:
            txt = txt.replace('mod updater;', 'mod native_bridge;' + chr(10) + 'mod updater;', 1)
        else:
            idx = txt.index('mod ')
            txt = txt[:idx] + 'mod native_bridge;' + chr(10) + txt[idx:]

    # 2. prepare_context + generate_handler 注册 + .run(ctx)
    if 'native_bridge::prepare_context(&mut ctx)' not in txt:
        old_builder = '    let result = tauri::Builder::default()' + chr(10) + '        .invoke_handler('
        new_builder = ('    let mut ctx = tauri::generate_context!();' + chr(10)
                       + '    native_bridge::prepare_context(&mut ctx);' + chr(10)
                       + '    let result = tauri::Builder::default()' + chr(10) + '        .invoke_handler(')
        if old_builder in txt:
            txt = txt.replace(old_builder, new_builder, 1)
        # 把 .run(tauri::generate_context!()) 换成 .run(ctx)
        txt = txt.replace('.run(tauri::generate_context!())', '.run(ctx)')

    if 'native_bridge::native_ui_launch' not in txt:
        target = '.invoke_handler(tauri::generate_handler!['
        pos = txt.index(target) + len(target)
        txt = txt[:pos] + ', '.join(COMMANDS) + ', ' + txt[pos:]

    # 3. note_server_port(port) 与 .on_page_load
    if 'native_bridge::note_server_port(port);' not in txt:
        port_line = 'let port = listener.local_addr()?.port();'
        txt = txt.replace(port_line, port_line + chr(10) + '            native_bridge::note_server_port(port);', 1)

    on_new = '.on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny);'
    if '.on_page_load(native_bridge::on_page_load_hook())' not in txt and on_new in txt:
        txt = txt.replace(on_new, '.on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)' + chr(10)
                          + '                .on_page_load(native_bridge::on_page_load_hook());', 1)

    if 'native_bridge::setup_bridge(app)?;' not in txt:
        build_anchor = 'let window = builder.build()?;'
        if build_anchor in txt:
            txt = txt.replace(build_anchor, build_anchor + chr(10)
                              + '            if !smoke {' + chr(10)
                              + '                native_bridge::setup_bridge(app)?;' + chr(10)
                              + '            }', 1)

    with open(MAIN_RS, 'w', encoding='utf-8', newline=chr(10)) as f:
        f.write(txt)

    # 独立 capabilities JSON：只含内置 core 权限（自定义命令权限由 prepare_context 放行），不动 default.json
    os.makedirs(os.path.dirname(CAP_FILE), exist_ok=True)
    cap = {
        "$schema": "../gen/schemas/desktop-schema.json",
        "identifier": "native-bridge",
        "description": "原生互通桥窗口控制权限；自定义命令由 native_bridge::prepare_context 精准放行（不启用全局 app ACL manifest，避免误伤老命令）。",
        "windows": ["main"],
        "remote": {"urls": ["http://127.0.0.1:*"]},
        "permissions": [
            "core:default",
            "core:window:allow-show",
            "core:window:allow-hide",
            "core:window:allow-set-focus",
            "core:window:allow-unminimize",
            "core:window:allow-minimize",
            "core:window:allow-close"
        ],
    }
    with open(CAP_FILE, 'w', encoding='utf-8') as f:
        json.dump(cap, f, ensure_ascii=False, indent=2)
        f.write(chr(10))
    perm_dir = os.path.join(SRC_TAURI, 'permissions')
    if os.path.isdir(perm_dir):
        print('WARNING: 检测到 src-tauri/permissions/ 目录已存在，它会开启全局 ACL！请确认其中的 TOML 已包含全部 10 个老命令权限。')
    print('已安全启用 native_bridge（使用 prepare_context 精准放行，不触碰现有 default.json 与 build.rs）。')


def revert():
    if os.path.isfile(BACKUP):
        shutil.copy2(BACKUP, MAIN_RS)
        print('已从备份恢复原 main.rs。')
    else:
        print('未找到备份文件，未修改 main.rs。')
    if os.path.isfile(CAP_FILE):
        os.remove(CAP_FILE)
        print('已移除独立 capabilities 文件 native-bridge.json。')


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--check', action='store_true')
    ap.add_argument('--apply', action='store_true')
    ap.add_argument('--revert', action='store_true')
    args = ap.parse_args()
    if args.apply:
        apply()
        sys.exit(0 if status() else 1)
    if args.revert:
        revert()
        status()
        return
    sys.exit(0 if status() else 1)


if __name__ == '__main__':
    main()
