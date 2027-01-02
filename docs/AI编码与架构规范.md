# 摸工坊 · AI 编码与架构规范（防重复重构版）

> **定位**：本文件是摸工坊（MoWorkshop）的**唯一权威 AI 编码与防重构规范**。所有 AI 会话与人工贡献者在新增功能、修 Bug、拆分模块或发起云端构建前，先按本规范落位与自检，目标是**一次写对、少触发重构、零隐式耦合、零低级运行期错误**。
>
> **验证基线（2027-01-02，六至九期收尾）**：非 vendor JS **309 个**（`node --check` 309/0、`tools/js_style_check.py` 0 问题）；`frontend/index.html` **308 个** `<script>`（含 `skins/index.js`），`frontend/movie.html` **83 个** `<script>`，**82/82 个共享脚本**零逆序零重复；CSS **69 个**（`skin_lint.py --strict --warn-as-error` 0 错误/0 警告）；`rules::revision()` 传递闭包 **122 个文件**；`tools/contract_review.py` **190 passed, 0 failed**；`tests/frontend/test_frontend_domain.mjs` **26 passes**。
>
> **诚实口径**：文末 §9 列出的检查项属于**后续可自动化路线图（尚未实现）**；不要把路线图误当成现有门禁已覆盖。

---

## 一、动笔前硬门禁（防重复重构 6 步）

写任何新代码前，按顺序完成以下 6 步；跳过任意一步往往就是后续大重构的源头。

1. **最短路径（第 116 轮强约束）**：先用 2–3 句话写出**用户真实操作流程**，用最少步骤、原生格式和已有能力闭环实现。禁止自创网页上传中心、分块上传、导入向导、旁路协议、额外入口或重复数据格式；方案比用户描述更绕时立即停下重设计。废弃方案必须连代码、测试、文档、技能一起删干净。
2. **先查复用与真值**：动笔前先搜现有能力，禁止另起炉灶（速查见 §3）：
   - 通用纯工具：`frontend/js/shared/utils.js`（`MW.Shared.*`）
   - 跨端规则：`crates/kernel/src/rules.rs` / `frontend/js/kernel-rules.js`（`MW.Rules`）
   - 图层与槽位：`crates/kernel/src/domain/layers.rs` / `frontend/js/echo-order.js`（`MW.EchoOrder`）
   - 骨骼/立绘封装：`frontend/js/shared/rig-pack.js`、`frontend/js/shared/rig-studio.js`
   - 卡片/音效/轨道/文件规则：`MW.ScriptCard`、`MW.SoundDuration`、`MW.Features.Scene.PropTracks`、`MW.Features.Library`
   - 已有同域目录：`frontend/js/features/<area>/`、`crates/kernel/src/features/<area>/`
3. **先定模块归属（分层硬边界）**：
   - **纯计算/跨端一致规则**（坐标、模板、富文本、缓动、音效语法、补全上下文）：落 `crates/kernel/src/`（`rules.rs` 或对应 `features/<area>/`），必要时经 WASM 暴露给前端。
   - **浏览器端纯领域规则**（无 DOM、无 `fetch`）：落 `frontend/js/domain/*.js`，同步补 `tests/frontend/test_frontend_domain.mjs` 用例。
   - **可独立描述的新功能或复杂子流程**：落 `frontend/js/features/<area>/<topic>.js`（IIFE 工厂）或 `crates/kernel/src/features/<area>/<topic>.rs`（`#[path]` 子模块）。
   - **控制器与门面**：`stage.js`、`composer.js`、`server/lib.rs` 等**只做状态持有、生命周期编排、工厂装配与旧公开 API 转发**，不得继续堆业务算法与大段 HTML 字符串。
4. **先写清模块契约再编码**：确定文件头注释（`Layer / Responsibility / Depends on / Exposes`）、`ctx` 注入键表（函数 vs `getX` getter vs 透传对象）、控制器 `st` 代理字段、返回导出表、HTML 加载位置（是否进入 `movie.html`）。
5. **先定验收点**：确定要改/补的测试（尤其是 `contract_review.py` `_BUNDLES` 是否覆盖、真实浏览器要触发哪个用户路径、源码断言读控制器还是拆分文件）。
6. **守住安全与隔离红线**：
   - 第 158 轮：**禁止直接删除本体媒体**（工程内、导入库副本、外部原件均只解除引用；旧删文件路由返回 `403` 为预期）。
   - `.rgpj` 默认只读，写回仅走显式接口 + `backup_rgpj` + `createOnly`；练习/示例模式写保护不得绕过。
   - 只修改工作树（当前开发工作树 `E:\网页小工具\摸工坊-wt\`），不碰主目录遗留源码，不上传私人工程/参考资料/令牌/`交接文档/`。

---

## 二、量化体量与复杂度预算

> 以「单一完整职责」为第一原则；达到软警戒线时在 PR/交接中说明原因，达到硬拆分线时**必须先拆模块再加功能**（静态字典/着色器表等高内聚例外除外）。

| 对象 | 推荐目标 | 软警戒线（需评审） | 硬拆分线（先拆再写） |
|---|---:|---:|---:|
| 前端 `features/<area>/*.js` | 200–450 行 | > 600 行 | > 800 行 |
| 前端控制器 `frontend/js/*.js` | 300–750 行 | > 800 行 | > 900 行（`composer.js` 上限 1060） |
| 单个 JS 函数 | ≤ 80 行 | > 120 行 | > 200 行（事件路由表可例外改为映射表） |
| 逻辑嵌套深度 | ≤ 3 层 | 4 层 | > 4 层（用早返回 `if (...) return;` 展平） |
| Rust `features/<area>/*.rs` | 150–450 行 | > 600 行 | > 900 行 |
| Rust 门面文件 | 25–250 行 | > 400 行 | `timeline.rs` 除外，其余只保留挂载与 `pub use` |

**当前 16 个前端控制器实测基线（2027-01-02，供防回胀对照）**：

| 控制器 | 拆分前 | 当前行数 | 控制器 | 拆分前 | 当前行数 |
|---|---:|---:|---|---:|---:|
| `frontend/js/composer.js` | 3833 | 1054 | `frontend/js/main.js` | 1543 | 616 |
| `frontend/js/stage.js` | 2779 | 840 | `frontend/js/panels.js` | 1637 | 578 |
| `frontend/js/echo-normal.js` | 2970 | 821 | `frontend/js/avg-studio.js` | 1239 | 564 |
| `frontend/js/timeline.js` | 2205 | 794 | `frontend/js/perf-stage.js` | 899 | 511 |
| `frontend/js/rgl-editor.js` | 1005 | 750 | `frontend/js/stage-pro.js` | 1052 | 478 |
| `frontend/js/containers.js` | 1472 | 689 | `frontend/js/editor.js` | 1267 | 455 |
| `frontend/js/file-explorer.js` | 1119 | 651 | `features/composer/battle-editor.js` | 873 | 384 |
| `frontend/js/core.js` | 1757 | 646 | `frontend/js/dialogs.js` | 1665 | 307 |

**明确允许保留单文件的高内聚例外（勿为拆而拆）**：`features/stage/lens-shaders.js`（1430 行，着色器表）、`features/stage/post-fx.js`（1064 行，后处理管线）、`features/timeline/timeline-bind.js`（913 行，单一时间轴绑定）、`ui-gallery.js`（812 行，组件展示）、`command-zh.js`（词典）、`battle-scenery.js`（战斗场景绘制）。

---

## 三、单一真值与复用硬规则

### 3.1 `MW.Shared.*` 强制复用清单（`frontend/js/shared/utils.js`）

新代码需要下列工具时**一律调用 `MW.Shared.*`（或控制器注入的 `MW.esc` / `ctx.esc`）**，严禁在各模块里重复手写：

| 函数 | 用途 | 禁止再写的本地重复 |
|---|---|---|
| `MW.Shared.clamp(v, a, b)` | 数值夹紧 | 局部 `const clamp = ...` |
| `MW.Shared.roundTo(n, digits = 3)` | 固定小数位四舍五入 | 各处 `Math.round(n * 1000) / 1000` |
| `MW.Shared.finiteNumber(v, fallback = 0)` | 安全有限数值 | 裸 `Number(v) \|\| 0`（吞 `0`/漏 `Infinity`） |
| `MW.Shared.esc(s)` | HTML 转义 | 恒等 `String(s ?? '')` 或重复正则表 |
| `MW.Shared.fmtSize(n)` | 字节数人类可读（KB/MB/GB） | 各处 `formatBytes` / `fmtSize` |
| `MW.Shared.normPath(s, lower = false)` | 路径反斜杠归一与可选小写 | 局部 `norm`/`normPath`/`normalPath`/`normalizePath` |
| `MW.Shared.bytesToB64` / `b64ToBytes` | 字节与 Base64 互转 | 重复 8192 分块循环 |
| `MW.Shared.readJSON` / `writeJSON` | `localStorage` JSON 安全读写 | 各处 `try { JSON.parse(localStorage...) }` |
| `MW.Shared.fnv1a(text, codePoints = false)` | 稳定 FNV-1a 哈希 | 各处手抄 `2166136261` / `16777619` |
| `MW.Shared.copyText(text)` | 剪贴板写入（Clipboard API + 回退） | 各处手写 `document.execCommand('copy')` |

### 3.2 同域复用与跨端真值

- **Spine / Live2D**：共用 `frontend/js/shared/rig-pack.js`（PNG/CRC32 等打包）与 `frontend/js/shared/rig-studio.js`（模态框与预览循环），禁止复制两份。
- **跨端业务真值**：坐标、模板编解码/关键帧/翻转/变速、缓动、富文本样式/描边、补全上下文（`snippets.*`）、站位（`station.*`）、声音盒（`soundBox.*`）以 Rust + WASM 为唯一真值；图层顺序与槽位只认 `domain/layers.rs` / `MW.EchoOrder`。
- **文档写入**：所有对 `MW.S.doc` 的修改必须经 `core.js` 文档事务（`MW.mark` / `mutateScript` / `insertLine` / `replaceLine` / `compileNow`），禁止绕过撤销、自动保存与冲突检测。
- **音频时长/波形/卡片**：共用 `MW.SoundDuration`、`MW.ScriptCard`、`timeline-polish.js::resolveWavePath()`（跳过内置虚拟音频键，避免请求 `/api/audio/envelope` 404）。

### 3.3 耦合禁令（六至九期已清零，禁止回潮）

- **禁止跨文件读写 `_` / `__` 私有字段**：如 `MW.S._seq`、`lanes()._content`、`MW.__kickPreviewLoop`；统一走公开接口 `MW.bumpSeq()`、`MW.kickPreviewLoop`、`MW.resetPreviewClock`、`MW.MediaCodec.appendBackground`。
- **禁止猴子补丁与轮询**：不要包裹 `MW.StageSound.tracks` / `MW.Timeline.render` 或挂全局 `MutationObserver` + `setInterval` 强刷；改为显式事件/钩子（参考 `features/timeline/timeline-polish.js`）。
- **禁止对代码/GLSL 做空白敏感切片**：着色器、配置表一律按模式 key 字典索引（参考 `features/stage/lens-shaders.js` 的 `MODE_GROUPS` / `MODE_SNIPPETS`）。
- **禁止无意义的 `MW.Features?.X ? ... : fallback` 双份兜底**：模块加载顺序已由 `check_html_order.py` 与 `index.html`/`movie.html` 保证，保留双份实现只会导致真值漂移。
- **禁止新增 `eval` / `new Function`**：`ui-audit.js` 等调试能力必须严格门控（仅限 localhost）。

---

## 四、前端 IIFE + `st` 代理 + `ctx` 注入标准

### 4.1 控制器与 feature 模块标准模板（直接照抄）

**feature 模块 `frontend/js/features/<area>/<topic>.js`**：

```js
/* Layer: feature (<area> · <topic>)
 * Responsibility: 一句话写清本模块唯一职责。
 * Depends on: ctx { MW, st, esc, clamp, onUpdate, getEditor }（全部显式注入）。
 * Exposes: MW.Features.<Area>.create<Topic>(ctx) -> { render, handleEvent }。
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.<Area> = MW.Features.<Area> || {};

  function create<Topic>(ctx) {
    const { MW: mw, st, esc, clamp, onUpdate, getEditor } = ctx;
    const { roundTo } = mw.Shared;

    // 局部变量严禁命名为 st（会遮蔽 ctx.st 共享状态代理）
    function render(item) {
      if (!item) return '';
      const badge = item.kind || '';
      const editor = getEditor();
      return `<div data-id="${esc(item.id)}">${esc(badge)} ${roundTo(clamp(item.v, 0, 1))}${editor ? '' : ''}</div>`;
    }

    function handleEvent(e) {
      if (!e || !e.target) return;
      st.dirty = true;
      onUpdate();
    }

    return { render, handleEvent };
  }

  MW.Features.<Area>.create<Topic> = create<Topic>;
})();
```

**控制器装配（`frontend/js/<controller>.js`）**：

```js
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  const { esc, clamp, S } = MW;

  // 1. 共享可变状态集中放在顶部，只建一个 st 代理对象
  let dirty = false;
  let editor = null;
  const ctrlState = {
    get dirty() { return dirty; },
    set dirty(v) { dirty = v; },
  };
  // 如已有状态对象需要补属性，用 Object.defineProperties(ctrlState, { ... })，禁止重复键 st

  // 2. 工厂装配：后置函数用 (...a) => fn(...a)；易变/非函数引用用 getFoo 或直传对象
  const topic = MW.Features.<Area>.create<Topic>({
    MW,
    st: ctrlState,
    esc,
    clamp,
    S,
    onUpdate: (...a) => onUpdate(...a),
    getEditor: () => editor,
    // API,  // ← 非函数对象直接透传，严禁写成 API: (...a) => API(...a)
  });

  function onUpdate() {
    if (ctrlState.dirty) topic.render(null);
  }

  // 3. 事件绑定/首屏加载（bind / loadDir）必须写在所有工厂初始化之后
})();
```

### 4.2 六至九期踩坑固化的 8 条硬约束

1. **只对「后置声明的函数」做惰性包装**：`fn: (...a) => fn(...a)` 专用于防止 TDZ；**严禁把对象（如 `API`、`TrackState`）包成 `(...a) => obj(...a)`**（曾导致 `API.compile is not a function`）。
2. **`getFoo` getter 命名与调用严格配对**：控制器传 `getSound: () => Sound` / `getPreviewClient: () => previewClient` 时，子模块必须解构 `getSound` / `getPreviewClient` 并在使用处写 `getSound()` / `getPreviewClient()`（曾导致 `getSound is not a function` 和 `/api/compile` 缺少 `preview.client` 字符串）。
3. **单一 `st` 代理，禁止重复键与裸 `let` 泄漏**：迁移可变状态时把所有跨模块读写的 `let` 提升进控制器 `xState`；需要向既有对象挂载属性时使用 `Object.defineProperties(st, { ... })`，不得写出重复 `st` 键（曾导致 `file-explorer.js` 卡在「正在准备…」）。被控制器或兄弟模块调用的纯工具函数必须放入 `return { ... }` 并由调用方接收。
4. **子模块内严禁局部 `const st = ...`**：会遮蔽 `ctx.st`，一律用语义名（`stmt`、`badge`、`pos`）。
5. **严禁逗号连写解构头 & 必显式注入 `$`/`$$`**：不要写 `const E = ..., { esc, clamp, S } = MW, d = ...`（极易被静态分析/人工漏传）；`$`、`$$` 不是全局变量（`composer.js`/`containers.js` 更是按 `root` 作用域绑定的 `$`），禁止用 `document.querySelector` 盲替。
6. **初始化顺序（防 TDZ）**：`bind()`、`loadDir()` 等会触发子模块的方法调用必须放在全部 `createX(...)` 初始化完成后；依赖 `xState` 的接线块不得早于 `xState`。
7. **语法与风格基线（`tools/js_style_check.py` 强制执行）**：
   - UTF-8 无 BOM、LF 换行、文件尾必须有换行、禁用制表符缩进、禁止行尾空白；
   - 文件内必含 `'use strict';`（数据文件白名单仅 `voices.js`）；
   - 统一 `const`/`let`，禁止 `var`；
   - 代码层字符串统一单引号（仅当串内含 `'` 且无未转义 `"` 时允许双引号；模板字符串 HTML 属性除外）；
   - 统一 `===` / `!==`（仅 `== null` / `!= null` / `undefined` 例外）；
   - 禁止恒等 `esc`/`safe` 降级（`const esc = s => String(s ?? '')`），统一 `MW.esc || MW.Shared.esc`；
   - 代码与 UI 文案中不要混入弯引号（`“”‘’`）替代代码/参数引号。
8. **安全重命名原则**：做提取或重命名时禁止盲目全局替换，区分对象解构键与属性访问（曾出现 `const { st.doc: next }` 语法损坏，以及把 `st.hits` 误改为 `pos.hits`、漏改 `st.start` 导致 `replaceAll` 崩溃）。每次拆分/重命名后必跑 `node --check` + `contract_review.py` + 对应浏览器回归。

---

## 五、Rust 门面、可见性与 WASM 闭包规则

1. **薄门面 + `#[path]` 子模块**：复杂能力拆到 `crates/kernel/src/features/<area>/<topic>.rs`，原门面文件保留 `#[path = "features/<area>/<topic>.rs"] mod <topic>;` 与 `pub use` 重导出，保持 `crate::<module>::*` 和 `::tests` 公共路径不变。跨子模块共享辅助用 `pub(crate)` / `pub(super)`，不扩大 `pub` 公开面。
2. **服务端同级模块**：`crates/server/src/lib.rs` 只保留 `App` / `run*` / 路由委托 / 共享门面，新增能力拆到同级 `<capability>.rs` 并 `pub(crate) use` 供 `infra/http/*`（`super::super::super::*`）复用。
3. **禁止拆分 7 个核心规则文件**：`rules.rs`、`richtext.rs`、`layout.rs`、`model.rs`、`media.rs`、`motion.rs`、`formulas.rs` 直接参与 `rules::revision()` 哈希；拆分会让 revision 失真或漏算。
4. **维护 122 文件传递闭包**：修改规则通道引用后必跑 `py -3 -B tools/check_revision_sources.py`；若新增被规则通道（直接或间接）引用的源文件，用 `--print` 更新 `crates/kernel/src/rules.rs` 的 `include_str!` 清单并重建 WASM：
   ```bash
   py -3 -B tools/build_rules.py
   node tools/test_kernel_rules.mjs
   py -3 -B tools/check_revision_sources.py
   ```
   禁止新 WASM 配旧服务端/旧桌面宿主。
5. **本机工具链约束**：不在本机下载新 Rust/MSVC 工具链（保护 C 盘）；Rust 目标目录使用纯 ASCII 路径（`CARGO_TARGET_DIR`），全量编译与桌面打包交云端 Windows CI。

---

## 六、CSS 分层与 HTML 加载顺序规则

1. **CSS 单一层序**：`frontend/css/core/reset.css` 顶部的 `@layer avgFallback, tokens, structure, components, skin;` 必须全站唯一且排在首位；`<link data-skin>` 必须排在 `frontend/skins/index.js` 之前。
   - `structure`：只写布局/尺寸/排列/溢出，禁视觉字面量；
   - `components`：只用契约 token，禁写死颜色；
   - `skin`：仅改 token 或 `@layer skin` 组件；`frontend/skins/index.js` 由 `tools/ui_skin/skin_registry.py` 生成，禁止手改。
   - 必跑：`py -3 -B tools/ui_skin/skin_registry.py --check` 与 `py -3 -B tools/ui_skin/skin_lint.py --strict --warn-as-error`（必须 0 错误 / 0 警告）。
2. **HTML 脚本加载顺序**：
   - `frontend/index.html`（308 外链）与 `frontend/movie.html`（83 外链）均使用经典同步 `<script>`，**feature 脚本必须排在控制器之前**，禁止 `defer` / `type="module"`。
   - `movie.html` 中多标签经常**写在同一行**，编辑时谨防整行重复粘贴；同时保留 `media-codec.js` 与 `core.js` 连续相邻（契约断言要求）。
   - 每次修改 HTML `<script>` 必跑 `py -3 -B tools/check_html_order.py`（当前 **82/82 共享脚本顺序一致，0 逆序，0 重复**）。

---

## 七、测试与防抖动规范（补齐六至九期盲区）

1. **禁止只断言控制器源码**：控制器拆分后实现位于 `features/<area>/`：
   - `tools/contract_review.py` 必须通过 `_BUNDLES` 合并读取（目前含 `stage/stage-pro/echo-normal/timeline/dialogs/rgl-editor/editor/avg-studio/perf-stage/panels/file-explorer/composer/containers/core/main/live2d-portrait` 等），不要新增 `_raw(JS / ctrl)` 直接读控制器。
   - 独立源码测试（如 `tools/test_insert_anchor.mjs`、`tools/test_bubble_font.mjs`、`tools/test_editor_round10.py`）若目标函数已迁入子模块，必须改为读取对应拆分模块或合并包，并确保新测试文件登记在 `tools/cloud_branch.py` 的 `FILES`。
2. **Playwright 防抖动等待**：
   - 删集/保存/编译/切换等异步操作后，**必须等待真实 DOM 或目标元素文本/数量更新**，不能只等 JS 内存状态（`MW.S.episodes`）就立刻断言 `rows()`（典型反例：`test_editor_fixes.py:1451`）。
   - 涉及播放头录制的测试不要依赖固定 `wait_for_timeout(45)` × N 步（共享 CI 慢调度下易提前触发播放结束 `recEnd()`），优先改为按播放头进度或事件推进断言。
3. **Node VM 顶层加载 ≠ 运行期通过（必跑真实无头 Edge 冒烟）**：
   - Node VM 只执行脚本初始化，抓不到 `MW.Stage.proof`、`MW.compileNow()`、`MW.emit(...)`、模式切换与按钮回调里的运行期 `ReferenceError`/`TypeError`。
   - 每次涉及拆分、共享状态代理或 HTML 顺序的改动，推送云端前必须用**本机 Playwright（`channel='msedge'`）+ 多线程 Python 静态 HTTP 服务**打开 `index.html` 和 `movie.html`，触发 `MW.Stage.proof`、编译、核心事件与主要控制器入口，确认 **0 `pageerror` / 0 `ReferenceError`**。
   - 四大规则脚本必跑：`test_kernel_rules.mjs`、`test_script_edit_rules.mjs`、`test_media_edit_rules.mjs`、`tests/frontend/test_frontend_domain.mjs`（当前 26 passes）。

---

## 八、发布前 12 项登记与校验矩阵

新增、拆分或重构模块时，按本表逐项勾选（缺项不算完成）：

- [ ] **1. `docs/FILE_MAP.md`**：登记文件、层级、职责、依赖、备注。
- [ ] **2. `docs/modules/*.md` & `docs/modules/refactor-module-map.md`**：同步模块边界与控制器↔feature/门面映射。
- [ ] **3. `frontend/index.html` / `frontend/movie.html`**：按依赖顺序挂在控制器前（出片路径同步 `movie.html`）。
- [ ] **4. `tools/contract_review.py` `_BUNDLES`**：确认新增/改名控制器或 Rust 门面已合并子目录。
- [ ] **5. `py -3 -B tools/check_html_order.py`**：82/82（或最新数）共享脚本零逆序零重复。
- [ ] **6. `py -3 -B tools/js_style_check.py`**：全部非 vendor JS 零问题（+ `node --check`）。
- [ ] **7. `py -3 -B tools/check_revision_sources.py`**：`rules::revision()` 闭包无漏项（改规则则重建 WASM）。
- [ ] **8. `py -3 -B tools/ui_skin/skin_registry.py --check` & `skin_lint.py --strict --warn-as-error`**：0 错误 / 0 警告。
- [ ] **9. `py -3 -B tools/contract_review.py`**：全通过（当前 190 passed, 0 failed）。
- [ ] **10. `node tests/frontend/test_frontend_domain.mjs` & `test_*_rules.mjs`**：全通过（纯领域当前 26 passes）。
- [ ] **11. 真实无头 Edge 冒烟 + 改动面 Playwright 回归**：0 `pageerror`/`ReferenceError`；临时输出放 `E:\` 独立临时目录或 `D:\缓存\`，勿写进 `交接文档/` 或真实工程。
- [ ] **12. 云端发布清单与安全排除（`tools/cloud_branch.py`）**：
  - 新测试/夹具显式登记进 `FILES`（二进制加 `BINARY`）及 `tools/cloud_regression.py` 分组；
  - `cloud_branch.py` 会先做 `--only` 过滤再校验 4 MB，并对 `len(files) >= 200` 与 `origin/tauri2` 做三方差异提示；
  - 常规发源码分支时**务必排除/勿回盖远端已更新文件**：`frontend/assets/moworkshop-rules.wasm`、`frontend/guide/zh-CN/changelog.json`、`tools/test_aliyun_voice_and_guides.py`（以及永不入库的 `交接文档/`、`qa-report/`、`.build-tmp/`、`projects/`、参考目录与令牌）；
  - 纯文档/技能补传用 `--only docs --only skills --branch-prefix docs/`，不触发全量构建。

> **维护技能同步**：修改 `skills/moworkshop-maintenance/` 后，经用户授权运行 `py -3 -B tools/sync_skill.py`（或 `--check`）保持与 `C:\Users\12290\.agents\skills\moworkshop-maintenance\` 逐字节一致。

---

## 九、后续可自动化的门禁路线图（尚未实现）

以下规则当前**仍依赖规范与人工/AI 自检，尚未写进脚本**；建议后续单独小步补齐（勿混入功能 PR）：

1. **扩展 `tools/js_style_check.py` 静态防重构检查**：
   - 文件行数（>600 警告 / >800 报错，带高内聚白名单）与单函数行数（>120 警告）；
   - `createX({ ... })` 实参对象中的重复键检查（防重复 `st` 覆盖）；
   - `obj: (...a) => obj(...a)` 误包装非函数/同作用域常对象检测；
   - 子模块内局部 `const st =` / `let st =` 遮蔽 `ctx.st` 检测；
   - 工厂 `const { ... } = ctx` 解构键与控制器实参键的双向对账；
   - 顶部逗号连写 `const` 解构警告。
2. **仓库根目录 `AGENTS.md` 入口**：若希望不同 AI 工具开箱自动读取本规范，可在根目录新增精简 `AGENTS.md`（仅作指向本文、`SKILL.md` 与 `docs/FILE_MAP.md` 的短索引，并显式加入 `tools/cloud_branch.py` `FILES`）。
3. **测试防抖动清理**：把 `test_editor_fixes.py:1451`（删集后等待左侧 DOM 重绘）与 `test_composer_record.py`（播放头时间敏感步进）改为确定性等待。
4. **双工作区收口**：待六至九期 PR 合入 `tauri2` 后，将主目录与分离工作树统一回单一干净工作区，并将不入库的 `交接文档/` 与代码目录物理隔离。
