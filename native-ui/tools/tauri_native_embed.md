# Tauri 侧 `native_bridge` 一键启用指南（精确到代码行）

> 本次**没有改动** `src-tauri/src/main.rs`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`src-tauri/build.rs` 和原有 `src-tauri/capabilities/default.json`。
> 所有代码在新建文件 `src-tauri/src/native_bridge.rs` 中，权限文件在新建的 `src-tauri/capabilities/native-bridge.json` 中。
>
> **验证状态（诚实说明）**：
> - `src-tauri/src/native_bridge.rs` 已在本地用 **Tauri 2.13.1 真实预编译 rlib**（与本机 `rustc 1.96.0` 同版本同 `windows-gnu` target）执行 `rustc --emit=metadata` 完整类型检查：**0 错误 0 警告**。检查覆盖了全部 6 个 `#[tauri::command]` 宏展开、`tauri::generate_handler![native_bridge::...]` 注册、`on_page_load` 回调类型、`Context::runtime_authority_mut().__allow_command` ACL 调用。
> - 纯状态机模块 `pure` 已用 `rustc --test` 独立编译并运行：**3/3 测试通过**。
> - WebView 注入 JS 已通过 `node --check` 语法检查，并在 Node VM 模拟 `MW` + 假信箱环境下跑通「本地改行只发一次、远端改行应用到 MW 且**零 ping-pong 回声**、自身 writer 忽略、心跳发出」全部断言。
> - **未在本地跑完整 Tauri exe 链接与运行**（本机 GNU 工具链链接 Tauri 依赖 dlltool，仓库 `src-tauri/Cargo.toml` 已注明需云端 MSVC 工具链）。

---

## 1. 在 `src-tauri/src/main.rs` 中启用（4 处精确改动）

### 改动 1：声明模块
在 `src-tauri/src/main.rs` 第 7 行 `mod updater;` 下方加：

```rust
mod native_bridge;
```

### 改动 2：注册 6 个命令并接入 `prepare_context`（保证本机 127.0.0.1 页面调得通）
把第 451–452 行的：

```rust
    let result = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![update_check, update_install, update_quit, update_state, pick_files, pick_save_file, projects_location, set_projects_dir, open_path, restart_app])
```

改为：

```rust
    let mut ctx = tauri::generate_context!();
    native_bridge::prepare_context(&mut ctx);
    let result = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            update_check, update_install, update_quit, update_state,
            pick_files, pick_save_file, projects_location, set_projects_dir, open_path, restart_app,
            native_bridge::native_ui_launch,
            native_bridge::native_ui_switch_mode,
            native_bridge::ui_sync_publish,
            native_bridge::ui_sync_read,
            native_bridge::ui_sync_heartbeat,
            native_bridge::ui_sync_publish_native
        ])
```

（同时把文件末尾第 583 行 `.run(tauri::generate_context!())` 改为 `.run(ctx)`。）

### 改动 3：记录后端端口 + 每次页面加载完成自动注入同步 JS
在 `.setup(move |app| { ... })` 内，找到 `let port = listener.local_addr()?.port();`（约第 535 行），在它下面加：

```rust
            native_bridge::note_server_port(port);
```

找到 builder 链（约第 543–549 行），把末尾：

```rust
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny);
```

改为：

```rust
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                .on_page_load(native_bridge::on_page_load_hook());
```

> 说明：`on_page_load_hook()` 会在每次 `PageLoadEvent::Finished` 时 `window.eval(inject_webview_sync_js())`，刷新或重载页面后自动重新同步。`smoke` 自检分支里原有的 `if smoke { builder = builder...on_page_load(...) }` 不受影响（自检模式不需要同步）。

### 改动 4：启动心跳看门狗线程
在 `let window = builder.build()?;`（约第 574 行）之后加：

```rust
            if !smoke {
                native_bridge::setup_bridge(app)?;
            }
```

（可选）如果想在关掉 Tauri 主窗口时把由它拉起的原生 UI 子进程一并关闭，可在 `.build()` 后监听 `RunEvent::ExitRequested` 调用 `native_bridge::cleanup_on_exit(&app_handle)`。不关闭也合理——原生 UI 窗口独立存在，主窗口崩了它还在。

---

## 2. capabilities 权限文件说明（已按 Tauri 2.13.1 与 tauri-build 2.8.1 源码核实，含严重踩坑预警）

- 已新建独立文件：`src-tauri/capabilities/native-bridge.json`（合法 JSON，Tauri 自动扫描 `capabilities/*.json` 加载，无需改 `tauri.conf.json`）。
  里面包含 `core:default` 及 `core:window:allow-{show,hide,set-focus,unminimize,minimize,close}`，并带 `"remote": { "urls": ["http://127.0.0.1:*"] }`。

- **严重预警（源码铁证，务必转告主线）**：**不要创建 `src-tauri/permissions/` 目录或其中任何 `.toml` 权限文件！** 原因如下：
  1. `tauri-build-2.8.1/src/acl.rs:416-424` 的 `app_manifest_permissions` **默认就会扫描 `./permissions/**/*` 下的 TOML**，只要里面定义了任意权限，`has_app_manifest` 就变成 `true`，把 `APP_ACL_KEY` 插入 ACL manifest。
  2. 一旦 `APP_ACL_KEY` 存在，`tauri-2.13.1/src/webview/mod.rs:2225` 的拦截条件 `if (plugin_command.is_some() || has_app_acl_manifest || !is_local) && invoke.acl.is_none()` 就会对所有自定义命令生效。
  3. 而现有工程的 `pick_files`、`pick_save_file`、`projects_location`、`set_projects_dir`、`open_path`、`restart_app`、`update_check`、`update_install`、`update_quit`、`update_state` 这 10 个老命令**全都没有写进任何 capabilities JSON**（它们一直依赖「没有 app ACL manifest」而默认放行）。
  4. 因此，只要往 `src-tauri/permissions/` 放一个只定义了 `native_bridge` 6 个命令权限的 `native-bridge.toml`，就会触发全局 ACL manifest 生效，导致上面 10 个老命令在 `http://127.0.0.1:<port>` 窗口里全部被 ACL 拒绝（`Command ... not allowed by ACL`），界面文件选择、保存目录设置、更新等功能直接失效！

- **为什么 `native_bridge::prepare_context(&mut ctx)` 是最安全的正确方案**：
  1. `Context::runtime_authority_mut().__allow_command(cmd, ExecutionContext::Remote { url: "http://127.0.0.1:*" })`（`tauri-2.13.1/src/lib.rs:509` 与 `src/ipc/authority.rs:137`）是公开 API，它**只往 `allowed_commands` 里加本模块这 6 个命令**，不往 `acl` manifest 里插入 `APP_ACL_KEY`，因此 `has_app_acl_manifest` 仍为 `false`，原有 10 个老命令完全不受影响。
  2. 注意 `__allow_command` 内部是 `HashMap::insert`（同命令多次调用会覆盖 context），所以 `prepare_context` 只注册窗口实际使用的 `http://127.0.0.1:*` 一条远程匹配规则。
  3. 如果在 `src-tauri/permissions/` 已经存在了其他人为创建的 TOML，或者主线选择改用纯 TOML 方案，那么**必须把上述 10 个老命令也全部一起定义权限并加进 `default.json` 的 `permissions` 列表里**，否则老功能必挂。在未做全量命令 ACL 盘点前，强烈建议使用 `prepare_context` 方案。
  4. 主线目录下若看到 `native-ui/tools/enable_tauri_bridge.py`（非本子代理创建）：请注意该脚本 `--apply` 会写入 `src-tauri/permissions/native-bridge.toml` 并把 `native-bridge.json` 覆盖成只含 6 个权限的版本，按上面源码分析**会误伤全部老自定义命令**；使用该脚本前请先修复它的权限策略（不要生成 `permissions/*.toml`，并在 `main.rs` 里改用本文第 1 节的 `prepare_context` 方式，同时补调 `note_server_port(port)` 和 `setup_bridge(app)`）。

---

## 3. 提供给 WebView JS 与原生 UI 的接口清单

### Tauri invoke 命令（供 WebView JS 调用）
```js
const invoke = window.__TAURI__.core.invoke;

// 1. 手动拉起原生 UI（mode: "echo" 默认原生 / "egui" 保底）
await invoke('native_ui_launch', { mode: 'echo' });

// 2. 切换界面模式：'webview'（显示网页窗口、最小化原生窗口）/ 'native'（echo 原生）/ 'egui'（egui 保底）
await invoke('native_ui_switch_mode', { target: 'native' });

// 3. 发布当前 UI 焦点状态到信箱（同步脚本已自动节流 150ms 调用，业务代码通常无需手动调）
await invoke('ui_sync_publish', {
  stateJson: JSON.stringify({
    writer: 'web', project: '雪夜旧宅', mode: 'pro', line: 12, frame: 348, playing: false, seq: 1
  })
});

// 4. 读取信箱最新状态（JSON 字符串，无数据时返回 "{}"）
const s = JSON.parse(await invoke('ui_sync_read'));

// 5. 心跳（同步脚本已每 1s 自动调用）
await invoke('ui_sync_heartbeat');
```

### 原生 Rust 侧接入 `SyncCoordinator`（主线接线用）
原生宿主（`mw-native-app`）侧建议每 200ms 调一次，与 WebView 共享 `MW_SYNC_FILE` 指定的同一个信箱：

```rust
// 在 main.rs 加 `#[path = "sync_bridge.rs"] pub mod sync_bridge;` 后：
use mw_ui_core::sync_bridge::{SyncCoordinator, UiFocusState};

let sync_file = std::env::var("MW_SYNC_FILE")
    .map(std::path::PathBuf::from)
    .unwrap_or_else(|_| mw_ui_core::sync_bridge::FileMailbox::default_path());
let mut coord = SyncCoordinator::new("native", sync_file);

// 每帧（或 200ms 节流）：
// 1) 把本地焦点发出去（内部自动保证 seq 单调递增、相同状态 500ms 内不重复写盘）
let st = UiFocusState {
    project: st_state.project_name.clone().unwrap_or_default(),
    mode: mw_ui_core::sync_bridge::normalize_mode(st_state.mode.id(), false), // composer -> stage
    line: st_state.selection_line,
    frame: st_state.playhead_frame,
    playing: st_state.playing,
    seq: 0,
};
let _ = coord.publish(st, false);

// 2) 读取对端（WebView）更新并应用到本地 AppState
if let Some(remote) = coord.poll() {
    if remote.mode == "composer" { /* ... */ }
    let mode_id = mw_ui_core::sync_bridge::normalize_mode(&remote.mode, true); // stage -> composer
    if let Some(m) = mw_ui_core::Mode::ALL.iter().find(|m| m.id() == mode_id) {
        st_state.switch_mode(*m);
    }
    st_state.select_line(remote.line);      // 与 Web selectLine(line, {seek:false}) 对应
    st_state.playhead_frame = remote.frame; // 若需对齐时间轴内部时钟，用 state.rs 对应字段/方法
    st_state.playing = remote.playing;
}
```

> 当前 `mw-native-app` 尚未消费 `MW_SYNC_FILE`（本次边界不改 `mw-native-app` 与 `mw-ui-core/src/lib.rs`）。只要把上面两行 `#[path]` 和 `SyncCoordinator` 轮询接进主线，原生窗口即可与 WebView 实时双向跟随。

---

## 4. 自动降级触发条件一览（已落地逻辑）

| 场景 | 行为 |
| --- | --- |
| WebView 正常（每 1s 心跳到达） | 看门狗不动作；信箱双向同步行号/帧/播放/模式 |
| WebView 渲染进程卡死或白屏（窗口仍可见，超过 **5 秒** 无心跳） | 看门狗拉起 `moworkshop-native.exe --frontend=egui` 保底窗口，从信箱读取当前 `project` / `mode` 作为启动参数（`--open=<工程> --mode=<模式>`），同时行号/帧/播放状态在信箱里持续同步；30s 冷却期内不重复拉起 |
| WebView 窗口被最小化或已隐藏（用户主动切到原生窗口） | `should_auto_fallback` 收到 `webview_focused=false`，**不会误触发降级** |
| 用户手动切到 `native` 或 `egui` | 看门狗 `mode != "webview"`，不再自动抢屏，完全尊重手动选择 |
| 原生 `echo` 内部 panic / 渲染错误 | 沿用现有 `mw-native-app` 的 `DegradeController` 自动切 `egui`（见 `docs/01-主题切换与自动降级.md`），与 Tauri 看门狗互不冲突 |
