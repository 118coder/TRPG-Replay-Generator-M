# 摸工坊手册配图集合包（manual-assets-20261228）

本目录是交接文档《摸工坊 · 完整使用手册与交接文档（第 108 轮后）》的配图资产。
**上传仓库/交给程序读取时只带 `packs/`、`manifest.json`、`captions.json`、`pack_tool.py` 和本说明，不要把 `preview/` 提交到仓库。**

## 目录与职责

| 路径 | 作用 | 是否进仓库 |
| --- | --- | --- |
| `packs/pack-01-start-guide.zip` | 开始与引导模式（首页、新建/打开对话框、引导模式界面与跟练、设置/导出/AI 当前界面、回声参考图） | 是 |
| `packs/pack-02-basic.zip` | 基础教程（普通模式、指南配图、找回素材、图标） | 是 |
| `packs/pack-03-pro-avg.zip` | 专业模式与 AVG（指南配图） | 是 |
| `packs/pack-04-stage.zip` | 演出台（指南配图、三套皮肤截图） | 是 |
| `packs/pack-05-battle.zip` | 战斗剧本（指南配图、97–108 轮验收截图、皮肤对照） | 是 |
| `manifest.json` | 总清单：每个包的 SHA-256/图片数/大小 + 每张图的 key、包、成员路径、说明、尺寸与哈希 | 是 |
| `captions.json` | 图注源文件（按 `<包>/<分组>/<文件名>.webp` 存文字），重建包时写入清单 | 是 |
| `pack_tool.py` | 打包/解包/校验/单张读取工具（仅标准库 + Pillow） | 是 |
| `preview/<包>/<分组>/<文件>.webp` | 从集合包解出的预览图，文档 Markdown 直接引用它 | 否（本地缓存，可随时 `extract` 重建） |

当前：**99 张 WebP 预览图，5 个集合包，集合包合计约 4.8 MB**（原始 PNG 截图约 24 MB，压缩后约为原来的 1/5）。
所有截图来自 2026-12-26 第 82/83 轮替换原创“小白 / 小黑”立绘之后的版本（含 12-27/12-28 的第 92–108 轮验收与本次 12-28 实拍），不含旧演示角色。

## 集合包格式（程序读取约定）

每个 `packs/pack-<id>.zip` 是标准 ZIP：

```text
META.json                                  # schema / pack / title / desc / createdAt / images[]
images/<分组>/<文件名>.webp                # 实际图片（WebP，q=86）
```

`META.json` 的 `images[]` 每项：`key`、`member`、`bytes`、`sha256`。

`manifest.json`（`schema: 1`）：

```json
{
  "schema": 1,
  "name": "摸工坊手册配图集合包",
  "version": "2026-12-28",
  "previewDir": "preview",
  "packs": [
    { "id": "05-battle", "title": "战斗剧本", "file": "packs/pack-05-battle.zip", "images": 46, "bytes": 2733000, "sha256": "…" }
  ],
  "assets": {
    "05-battle/battle/skill-sound": {
      "pack": "05-battle",
      "member": "images/battle/skill-sound.webp",
      "caption": "战斗剧本：技能卡「释放音效 · 媒体库」下拉与试播",
      "bytes": 48512,
      "sha256": "…"
    }
  }
}
```

程序读取一张图的最短路径：

1. 在 `manifest.json.assets` 用 key（文档 Markdown 的相对路径去掉 `manual-assets-20261228/preview/` 前缀和 `.webp` 后缀即可得到 key）查到 `pack` 与 `member`；
2. 打开 `packs/pack-<pack>.zip` 读取 `member`；
3. 校验 `sha256` 后解码 WebP。

或直接调用工具：

```powershell
py -3 -B pack_tool.py get battle/skill-sound out.webp
py -3 -B pack_tool.py verify
```

## 文档里的引用方式

交接文档（位于 `交接文档/`）统一使用相对路径指向解出的预览，例如：

```markdown
![技能卡释放音效](manual-assets-20261228/preview/05-battle/battle/skill-sound.webp "UI 案例：技能卡释放音效")
```

图注统一写在图下一行：`*UI 案例：…*`、`*界面示例：…*` 或 `*参考图（回声工坊原文档）：…*`。
预览目录只是本地阅读缓存；集合包才是上传仓库、随程序分发和长期维护的资产本体。

## 更新与替换（后续文档迭代）

- **只改图注**：改 `captions.json` → `py -3 -B pack_tool.py build`（会按 `preview/` 重新打 5 个包并刷新 `manifest.json`）。
- **换某一张图**：把新图按相同 `<分组>/<文件名>` 放进 `preview/<包>/`（PNG/JPG 会在 `build` 时自动转 WebP 并替换同名 `.webp`）→ `build` → `verify`。
- **只替换某一个主题包**：只需重打对应的 `preview/<包>/`，其余包内容与哈希不变；文档链接无需改动。
- **新增分组/图片**：在 `preview/<包>/<分组>/` 放置图片；归属规则见 `pack_tool.py` 的 `pack_of()`（或直接用包目录固定归属，因为 `preview/<包>/` 已显式分好）。
- **截图规范（必须遵守）**：优先截取**局部**（面板、对话框、工具栏片段、单一控件），只保留能说明功能的部分并适度裁剪；只在需要说明整体界面/布局/全流程时用全窗口。全窗口截图必须缩小到能读出关键文字，并裁掉无关背景。图注写清“局部”或“全窗口”，不要把整屏未裁剪的大图堆进手册。
- **角色规范**：示例只用内置原创角色“小白 / 小黑”，不得引入任何第三方版权角色或图片。

## 压缩与体积记录

- 原图 24 MB PNG/JPEG → WebP q=86 约 4.8 MB（`preview/` 与 `packs/` 各一份，本地合计约 9.6 MB）。
- 5 个包：`01-start-guide` 33 张 / 1.2 MB、`02-basic` 8 张 / 213 KB、`03-pro-avg` 4 张 / 242 KB、`04-stage` 8 张 / 457 KB、`05-battle` 46 张 / 2.7 MB。
- 校验：`py -3 -B pack_tool.py verify`（检查包 SHA-256、成员哈希、预览一致性）。
