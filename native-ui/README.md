# 摸工坊 · 原生 UI（native-ui）

> 独立 Rust 原生界面工程：**echo 默认（1:1 复刻现有 Web 前端）** + **egui 保底（异常自动降级 / 可手动启用）**。
> 与仓库根 workspace、`frontend/`、`crates/`、`src-tauri/` 完全解耦，只通过 `moworkshop-server` 的 HTTP JSON 契约读写数据。

## 目录

```
E:\网页小工具\摸工坊\native-ui\
├─ Cargo.toml                     独立 workspace（不加入根 Cargo.toml）
├─ README.md                      本文件
├─ docs\
│  ├─ 00-实施方案.md               目标 / 范围 / 架构 / 模块拆分 / 分期 / 文件清单 / 验收
│  ├─ 01-主题切换与自动降级.md      主题优先级、皮肤降级、手动切换、自动降级状态机与宿主接入
│  └─ 02-交互覆盖检查表.md          对照基线逐项核对：已实现 / 降级占位 / 完整版可用
└─ crates\
   ├─ mw-ui-core\                  核心层：token/主题、状态、HTTP 后端契约、前端 trait、自动降级状态机、配置
   ├─ mw-ui-echo\                  echo 原生前端（默认）：外壳、首页、五模式、引导、弹窗、Toast、右键菜单
   ├─ mw-ui-egui\                  egui 保底前端：标准控件安全界面
   └─ mw-native-app\               宿主 bin `moworkshop-native`：eframe 窗口、字体、catch_unwind、调度与持久化
```

依赖方向（严格单向，后端/内核不反向依赖 UI）：

```
mw-native-app ──► mw-ui-echo ──► mw-ui-core ──► egui（仅类型/绘制原语）
      │                │
      ├──────────────► mw-ui-egui ──► mw-ui-core
      └── eframe / egui（窗口与渲染宿主）
```

## 构建

> 本机 C 盘空间紧张：`CARGO_HOME`、`CARGO_TARGET_DIR` 必须放到非 C 盘**纯英文路径**（GNU 工具链 `ld` 不认中文路径）。
> 本机已验证可用工具链：`stable-x86_64-pc-windows-gnu` + `rust-lld` 链接器；交叉依赖 `raw-dylib` 需要 `dlltool.exe`（本机通过 `E:\Sorahk-build\fb1229\bin` 的包装器调用 `E:\toolchain\zig\zig-x86_64-windows-0.14.1\zig.exe dlltool`）。
> **注意**：用默认的 zig-gcc 包装器当链接器会产出启动即段错误的二进制，必须加 `RUSTFLAGS="-C linker=rust-lld -C link-self-contained=yes"`。

```bash
# 示例（E 盘纯英文目录；bash）
export PATH="/c/Users/12290/.cargo/bin:/e/Sorahk-build/fb1229/bin:/e/toolchain/zig/zig-x86_64-windows-0.14.1:$PATH"
export CARGO_HOME="E:/mw-build/native-ui-cargo-home"
export CARGO_TARGET_DIR="E:/mw-build/native-ui-target"
export RUSTFLAGS="-C linker=rust-lld -C link-self-contained=yes"
cd "E:/网页小工具/摸工坊/native-ui"
cargo build --release -p mw-native-app --offline   # 产物：%CARGO_TARGET_DIR%/release/moworkshop-native.exe
cargo test --workspace --offline                   # 单测 + 无头渲染冒烟
```

- 已构建好的可执行文件：`E:\网页小工具\摸工坊\native-ui\dist\moworkshop-native.exe`（release，约 5.6 MB，单文件可直接运行）。
- 首次拉依赖建议在 `%CARGO_HOME%\config.toml` 配镜像（本机验证用 USTC sparse 索引 + `http.multiplexing=false`，离线缓存目录 `E:\mw-build\native-ui-cargo-home`）。

## 运行

```
moworkshop-native.exe [--skin=echo|macos|studio] [--theme=light|dark|auto]
                      [--frontend=echo|egui] [--server=http://127.0.0.1:8787]
                      [--home=<配置目录>] [--offline] [--help] [--version]
```

- 不传参数：默认 **echo 皮肤 / 跟随系统亮暗 / echo 原生界面**；先尝试连接 `moworkshop-server`，连不上时退回**离线演示数据**并在状态栏与 Toast 如实标注（不会冒充真实工程）。
- 配置（界面偏好）存 `%APPDATA%\moworkshop-native\native-ui.json`（可用 `--home` 或 `MW_NATIVE_HOME` 覆盖）；**不写工程文件**。
- 字体优先加载 `frontend/skins/echo/fonts/SourceHanSansCN-Regular.otf`（echo 主题字体），回退 `C:\Windows\Fonts\msyh.ttc` / `simhei.ttf`；也可用 `MW_NATIVE_FONT` 指定。

## 主题与保底切换（一句话版）

- 皮肤：`echo`（默认，全量 token 亮/暗）/ `macos`（仅配色+圆角，标注降级）/ `studio`（配色+圆角+外壳尺寸，标注降级）。切换皮肤不改工程。
- 前端方案：主题设置 → 主题与界面 → 「界面方案」：**echo 原生界面（默认）** / **egui 保底界面（手动启用）**。
- 自动降级：echo 出现 panic、启动自检失败、兼容性问题、不可恢复错误 → 立即切到 egui；可恢复渲染错误连续 3 次或 60s 窗口内 5 次 → 切换。冷却 30s 起、2 倍退避、封顶 300s 自动重试；也可随时手动「重试 echo」。手动选 egui 后不会自动回切。
- egui 保底也异常时：宿主显示**紧急恢复界面**（重试 echo / 重试 egui / 退出），工程文件不受影响。

详见 `docs\01-主题切换与自动降级.md`。

## 当前进度与边界（诚实收口，2026-12-31 续作更新）

- **已按当前本地 `frontend/` 现状 1:1 重写并对齐的页面**：首页（含原 logo PNG、全量 43 条更新记录面板与 `cl-view` 双栏整窗视图、从对话稿智能识别新建、拖入打开）、普通模式（`#echoNormal` 媒体/角色/剧本工作台，支持新建素材/改名/标色/画布选点写回、深色可编辑剧本页与 13 项工具条）、专业模式（workbench 二叉分栏「剧本对照 / 时间轴模式 / 完全预览」三预设、素材库 6 tab 真立绘与差分、剧本坞中文卡片与源码编辑、监看舞台与播放条、交互时间轴与属性检查器）、AVG（片段树、同源卡片、试播预览、8 类插入菜单、中文指令源码/检查器写回）、演出台（Hub + 编辑容器 + 60 模板总览 + AE 化演出编辑工作台）、战斗剧本（角色/技能卡库编辑写回 + 8×6 布阵与动作脚本）、引导与文档（**全量 81 篇文档 / 28 词条 / 19 课 / 57 UI 案例**，Markdown 渲染、图片灯箱、PR73 悬停摘要）。
- **自动降级与保底**：默认 echo；设置 → 主题与界面可手动启用 egui；设置 → 关于与诊断有「测试自动降级到 egui」一键自检按钮；四类异常（panic/自检/兼容性/不可恢复）立即切 egui，渲染错误达阈值切 egui；egui 保底具备切模式、播放控制、编辑编译保存导出、快捷键与命令窗；支持自动冷却退避重试与手动重试恢复。
- **仍明确标注/简化的边界（未假装完成）**：Canvas/WebGL 的 117 项特效与 AE 12 类特效的实时像素级滤镜渲染（原生舞台用示例预渲染帧 + 场景快照合成）、音频实时播放与系统 TTS、跟练课逐步黑屏高亮遮罩、macOS 毛玻璃与 studio 的完整布局覆盖、部分时间轴高级操作（关键帧曲线编辑、独立自由编排层持久化）与容器编译持久化。详见 `docs/02-交互覆盖检查表.md` 与 `docs/04-双UI互通与单源维护方案.md`。
