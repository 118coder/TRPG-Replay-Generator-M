# 回声工坊：M（TRPG-Replay-Generator-M）

> 面向跑团 / TRPG Replay 创作者的本地视频制作工作台 · **Rust 内核 + 原生静态前端 + Tauri 2 桌面宿主**

[![Version](https://img.shields.io/badge/version-0.2.1-0f766e.svg)](https://github.com/118coder/TRPG-Replay-Generator-M/releases)
[![Patches](https://img.shields.io/badge/hot%20patches-latest%2010-2563eb.svg)](https://github.com/118coder/TRPG-Replay-Generator-M-patches)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-64748b.svg)](https://www.gnu.org/licenses/gpl-3.0.html)

**回声工坊：M**（原「摸工坊 MoWorkshop」）是一款纯视频制作工具，兼容回声工坊 `.rgpj` / `.rgl` 工程（默认只读、显式写回先备份），同时提供多轨时间轴、AVG 卡片工作台、AE 风格演出台、战斗剧本排演与离线逐帧出片能力。

- 🏠 主仓库：[118coder/TRPG-Replay-Generator-M](https://github.com/118coder/TRPG-Replay-Generator-M)（正式版本发布 / 完整便携包）
- ⚡ 热更新补丁仓库：[118coder/TRPG-Replay-Generator-M-patches](https://github.com/118coder/TRPG-Replay-Generator-M-patches)（**仅保留最近 10 次补丁**，发版后 3 小时内自动生成并推送）
- 📦 当前版本：**`0.2.1`**（Demo 阶段仅发布免安装便携版）

---

## 界面展示

| 首页与多入口 | 五大模式实时切换 |
| :---: | :---: |
| ![回声工坊：M 首页](frontend/guide/zh-CN/assets/normal/home-overview.png) | ![五大模式切换演示](frontend/guide/zh-CN/assets/start/modes-switch-demo.webp) |

| 普通模式（兼容回声工坊习惯） | 专业模式（多轨时间轴与画布编辑） |
| :---: | :---: |
| ![普通模式工作台](frontend/guide/zh-CN/assets/normal/overview-1280.png) | ![专业模式工作台](frontend/guide/zh-CN/assets/pro/overview-1280.png) |

| AVG 模式（片段与卡片工作台） | 演出台（AE 化时间轴 & 录制关键帧） |
| :---: | :---: |
| ![AVG 模式](frontend/guide/zh-CN/assets/avg/overview-1280.png) | ![演出台录制关键帧](frontend/guide/zh-CN/assets/stage/record-keyframes-timeline.png) |

| 战斗剧本（多机位与手操回合） | 离线使用手册与动图灯箱 |
| :---: | :---: |
| ![战斗剧本越肩视角](frontend/guide/zh-CN/assets/stage/battle-camera.png) | ![使用手册动态演示](frontend/guide/zh-CN/assets/start/guide-features-demo.webp) |

---

## 核心特点

- **无缝兼容回声工坊**：直接打开 `.rgpj` / `.rgl` / MediaDef / CharTable；打开原工程默认只读，日常保存写入单文件便携容器 `.emprojects`（`EMPROJ3`：CRC-32 校验 + gzip + 四级素材自动重链）。
- **五种协同工作模式**（快捷键 `1–5`）：普通 / 专业 / AVG / 演出台 / 战斗剧本，切换保留播放位置与撤销栈，剧本是唯一事实来源。
- **AE 风格演出台 & 录制关键帧**：双层时间尺、逐属性展开关键帧、调整图层、FX Console 快搜；直接拖动立绘自动录制并精简关键帧。
- **丰富效果与动态立绘**：内置 60 个 WebGL2 着色器滤镜、28 款 3D LUT、36 种转场、39 种粒子、28 款程序化背景、Spine 3.7–4.3 与 Live2D 立绘，支持同屏最多 **10 个角色** + 常驻立绘/气泡各 **8 槽位**。
- **声音与多语言指令**：支持阿里云云端语音配置试听、22 款跑团变声预设与 18 款节奏音；指令支持原生英文及简中 / 繁中 / 日 / 韩五语互译与 Tab 补全。
- **离线逐帧出片**：内置 FFmpeg / ffprobe，支持整集或选段 MP4、原视频 + 黑白蒙版双导出、PNG 单帧、音频与 SRT 字幕，支持 Voukoder 专业预设与 GPU 硬编自动探测回退。
- **自动化与 AI**：31 个 MCP 工具 + CLI（校验 / 编译 / 出片 / 素材找回 / 智能建项），支持自定义兼容 API 与离线规则兜底。
- **独立热更新补丁**：每次主仓库发版后 3 小时内自动编译生成增量热补丁并分发至 [TRPG-Replay-Generator-M-patches](https://github.com/118coder/TRPG-Replay-Generator-M-patches)（滚动保留最近 10 次补丁）。

---

## 快速开始

1. 前往 [Releases](https://github.com/118coder/TRPG-Replay-Generator-M/releases/latest) 下载最新的 `MoWorkshop-<版本>-portable.zip` 并**完整解压**到新文件夹。
2. 双击运行目录内的 `MoWorkshop-portable.exe`（需系统已安装 WebView2，勿单独移动 EXE）。
3. 后续更新请在软件内打开 **「设置 → 关于 → 检查更新」**，自动匹配最小补丁下载校验并重启替换。

> 不要把补丁 ZIP 手动解压覆盖到程序目录，也不要删除 `frontend/.mw-version.json`。

---

## 热更新架构

```
主仓库 (TRPG-Replay-Generator-M) 发版
  └─ release published / 每 2 小时兜底巡检 (.github/workflows/hot-patch.yml)
       └─ 计算文件 SHA-256 差异，生成增量热补丁 ZIP
            └─ 推送到公开补丁仓库 (TRPG-Replay-Generator-M-patches)
                 ├─ 仅保留最近 10 个补丁 Release 与 Tag（超出自动清理）
                 └─ 刷新 update-manifest.json 与 README 索引
```

- 桌面端更新器优先从 `TRPG-Replay-Generator-M-patches` 拉取清单与增量补丁，完整便携包回退下载指向 `TRPG-Replay-Generator-M` 主仓库。
- 详见 [docs/云端流程.md](docs/云端流程.md)。

---

## 从源码构建

```powershell
# 路径含中文时先指定纯 ASCII Cargo 目标目录
$env:CARGO_TARGET_DIR = "E:\moworkshop-build\target"

# 原生服务 + CLI + 兼容启动器
cargo build --release -p moworkshop-server -p moworkshop-cli -p moworkshop-desktop

# 浏览器共享规则 WASM
py -3 -B tools/build_rules.py

# Tauri 2 桌面宿主（建议在 Windows MSVC / GitHub Actions 构建）
cargo build --release --manifest-path src-tauri\Cargo.toml
```

常用门禁：`py -3 -B tools/check.py --no-clippy --no-tests` · `py -3 -B tools/test_demo_patch.py` · `py -3 -B tools/test_guide_content.py`

---

## 文档与许可

- 文档入口：[docs/README.md](docs/README.md) · 接口参考：[docs/API.md](docs/API.md) · 架构说明：[docs/architecture.md](docs/architecture.md)
- 云端构建与热补丁流程：[docs/云端流程.md](docs/云端流程.md)
- 更新记录：[frontend/guide/zh-CN/changelog.json](frontend/guide/zh-CN/changelog.json)（总分结构：每版本一条总更新公告 + 若干分更新记录）
- 开源协议：**GPL-3.0-or-later**
