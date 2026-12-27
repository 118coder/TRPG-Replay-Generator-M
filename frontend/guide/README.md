# 摸工坊 · 引导模式文档中心（维护说明）

本目录是内置离线手册的**数据根目录**。普通、专业、AVG、演出台和实战课的正文都在这里；`frontend/index.html` 只负责加载，`frontend/js/features/guide/guide.js` 只负责目录、搜索、渲染、词条弹层和跟练。不要把长篇说明写回 JS 字符串或 `lessons.js`。

## 1. 目录与文件职责

```text
frontend/guide/
├─ manifest.json              语言入口；只登记完整可用的 locale
├─ README.md                  本维护约定
├─ zh-CN/
│  ├─ catalog.json            目录树、文档元数据、三级课程元数据
│  ├─ ui.json                 界面文案（按钮、标题、空状态、搜索分类等）
│  ├─ glossary.json           词条定义；供 hover/点击弹层与词条表渲染
│  ├─ docs/
│  │  ├─ start|normal|pro|avg|stage|reference/*.md
│  │  └─ courses/<课程id>.md
│  └─ assets/
│     ├─ cases.json           统一配图索引（用例 id、模式、文件、标题）
│     ├─ normal/pro/avg/stage/ 实际图片（PNG；仅放已核验的真实 UI 截图）
└─ <planned-locale>/          将来新增语言时按同构目录补齐
```

- 页面入口只认 `manifest.json`；`locales[].status` 只有 `ready` 的完整语言包会出现在选择器里，`plannedLocales` 只是路线占位，不展示半成品。
- 每新增一种语言，复制整套 `zh-CN/` 并翻译 `catalog.json`、`ui.json`、`glossary.json` 与 `docs/`；文件名、文档 id、图片文件名和锚点 id 保持不变，只翻译可读字段与正文。Markdown 链接仍用相对 `.md` 或 `term:`，因此各语言可以独立校验。
- 搜索框索引在打开手册时从目录、glossary 和 Markdown 全文生成；不另存一份容易过期的手写搜索表。指令搜索会读 `reference/commands.md` 的表格行。

## 2. Markdown 写法

- 文章标题放 `catalog.json`，正文从 `##` 开始；每节末尾写显式锚点，例如 `## 操作步骤 {#steps}`，跨文链接写 `[显示](other.md#steps)`。同一页内用 `[跳转](#steps)`。
- 关键术语写 `[配音](term:voice)`，不要复制释义。每个 `term:` 的 id 必须在 `zh-CN/glossary.json` 的 `terms[]` 中存在；`reference/glossary.md` 里的 `{{glossary}}` 会由界面渲染成词条卡片。
- 图片写标准 Markdown：`![替代文字](../../assets/normal/overview-1280.png "UI 案例：普通模式 · 主工作台（1280×720）")`。从 `docs/<section>/` 到 `assets/` 通常是 `../../assets/`；从 `docs/courses/` 同理。标题/图注必须以 `UI 案例：` 开头并说明模式、界面和尺寸，`alt` 写可读描述。
- 表格用标准管道表；指令表的五列为 `指令名 | 内部规范写法 | 中文显示写法 | 参数与取值 | 示例 | 所属模式`。有些指令示例的首列带 `{#id}` 锚点，渲染器会给该单元格加 id，其他章节可精确跳到该行。
- 允许 Markdown：最多四级标题、段/换行、粗体/斜体/删除线、行内代码、围栏代码、有序/无序列表、引用、表格、图片、链接、`---`。不支持任意 HTML；不要在正文写 `<script>`，渲染器统一转义。

## 3. catalog 与课程

- `catalog.json` 的 `sections[].items` 和 `docs[].id` 必须一一对应；每个 `docs[].file` 必须存在，`mode` 取 `start|normal|pro|avg|stage|reference`。
- `courses[]` 每项有 `id/level/mode/title/summary/minutes/skills/tags/doc/lesson`；`level` 只能是 `quick|function|advanced`，`lesson` 必须对应 `frontend/js/features/guide/lessons.js` 中可执行且有 `steps` 的课程 id。课程说明文档的 id 为 `courses/<id>`，和目录里 `courses` 分组双向对应。
- 可执行步骤仍写 `lessons.js`（DOM 目标、输入填充、`done()` 条件和 `prepare()` 是交互逻辑，不能放 JSON）。文案尽量在 `catalog.json` 维护；改 `lessons.js` 时同步检查文案和 `tools/test_round93_guide.py` 的真实操作回归。
- 新增课程顺序：先写 `docs/courses/<id>.md`（带一张 UI 案例图、步骤、完成标准、提示、相关阅读）→ 加 `catalog.json` → 加 `lessons.js` 可执行步骤 → 在测试里实际走一遍。

## 4. 配图与词条

- 图片统一放 `zh-CN/assets/<mode>/`，使用能表达优先级的英文小写名（`overview-1280.png`、`rack-1024.png`、`battle-hit.png`）。不要放参考素材、个人工程或带本机路径的截图说明。
- 每张图先在 `zh-CN/assets/cases.json` 登记 `id/mode/file/title/resolution`，文档标题引用同一个 `UI 案例：…`。测试会检查图片存在、路径相对正确、标题含 `UI 案例：`，以及文档链接/词条/指令行都有落点。
- 词条只放一个权威定义在 `glossary.json`；`brief` 一句话、`detail` 详细释义、`reads` 指回相关文档和锚点、`tags` 供搜索。弹层、目录搜索和词条表共用这份数据。

## 5. 验证与发布

在本机工作区运行：

```powershell
py -3 -B tools/test_guide_content.py
node --check frontend/js/features/guide/markdown.js
node --check frontend/js/features/guide/guide.js
node --check frontend/js/features/guide/lessons.js
```

真实 UI 回归在云端 `tools/test_round93_guide.py`：从首页打开目录、搜索、命令锚点、词条 hover/点击、跨文档跳转、在 1024 小窗跟练、重练与恢复练习副本均需通过。发布前用 `tools/cloud_branch.py` 或同等白名单上传 `frontend/guide/**` 的 Markdown/JSON/PNG；不要漏传文档或图片，否则界面会显示加载失败。

## 6. i18n 预留

- `ui.json` 的界面文案全部通过键查找（`{docs}` 等占位符由 JS 填入），不要往 `guide.js` 写新的中文按钮文案；新增界面文字必须先加 locale key。
- 目录/文档/课程/词条都按 locale 目录拆分；每份文档用 `doc id` 而非中文标题定位。搜索索引和路由不依赖中文，中文只作为默认 locale 的可读值。
- `plannedLocales` 登记 `zh-TW`、`en` 等目标；一个 locale 只有拥有完整 `catalog/ui/glossary/docs/assets` 后才改成 `ready` 并加入 `locales[]`。Markdown 与数据文件均用 UTF-8、相对路径，不使用只在本机有效的绝对链接。
