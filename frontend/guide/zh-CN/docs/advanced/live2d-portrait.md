## 支持范围与当前能力边界 {#live2d-support}

摸工坊内置基于 **MIT 开源 PurismCore**（`js/vendor/purismcore.js`）的离线 Live2D WebGL 驱动，并由 Rust 内核与同源 WASM 负责 `MOC3` 头校验与 `.model3.json` 解析，无需联网或外部运行时。

在导入模型前，请先确认你的模型是否落在当前支持范围内：

| 能力项 | 当前状态 | 说明 |
| --- | --- | --- |
| **Cubism 3.0 / 3.3 / 4.0 / 4.2 / 5.0（MOC3 v1–v5）** | 支持 | 识别并渲染完整图层、蒙版、物理与表情；注：当前内置 PurismCore `compat 5.1.0` 尚未支持 **Cubism 5.3（MOC3 v6）** 的离屏渲染层，个别 5.3 新特性模型（如 `Ren`）可能缺口/鼻等离屏部件，建议导出为 Cubism 5.0 及以下 |
| **Cubism 2.x（`.model.json` / `.moc`）** | 暂不支持 | 需在 Cubism Editor 重新导出为 Cubism 3/4/5 `.model3.json` + `.moc3` |
| **文件夹 / 多选文件 / 拖入导入** | 支持 | 自动识别 `.model3.json` 或裸 `.moc3` 及配套贴图 |
| **直接拖入 `.zip` 压缩包** | 暂不支持 | 请先解压成普通文件夹，再拖入窗口 |
| **动作（`.motion3.json`）** | 支持 | 线性、三次贝塞尔、阶梯、反向阶梯；默认循环，无时长时回退 `4.2s` |
| **表情（`.exp3.json`）** | 支持 | 支持 `Overwrite` / `Multiply` / `Add` 三种混合模式 |
| **物理（`.physics3.json`）** | 支持 | `60 Hz` 固定步长摆锤/弹簧求解，每 `120` 步缓存检查点 |
| **姿态（`.pose3.json`）与显示名（`.cdi3.json`）** | 支持 | 自动联动互斥部件与参数中文显示名 |
| **自动眨眼** | 支持（动作叠加） | 未选动作时按 `4.2s` 周期自动眨眼；若所选 `.motion3.json` 未包含眨眼参数曲线，也会自动叠加眨眼 |
| **语音口型同步（Lip-Sync）** | 支持 | 主发言人绑定配音时，自动复用 `voiceEnvelope` 响度包络驱动 `lipSyncIds`（回退 `ParamMouthOpenY`）；次要同框角色保持闭嘴，手动参数微调仍享最高优先级 |
| **鼠标视线跟随 / 动作交叉混合过渡** | 暂未接入 | 可通过 `.motion3.json` 或手动参数微调实现不同表情与视线方向 |

> **提示：** 提前了解上述边界可以省下排错时间——`.zip` 模型包请先解压成文件夹再拖入，暂不支持 Cubism 2 旧格式。

![导入 Live2D 立绘弹窗：拖入解压后的完整模型文件夹](../../assets/normal/live2d-import-dialog.png "UI 案例：普通模式 · 导入 Live2D 立绘弹窗（裁剪视图）")

![动态演示：Hiyori（Cubism 4.0）物理摆动与眨眼](../../assets/normal/live2d-hiyori-demo.webp "UI 案例：Live2D 预览 · Hiyori Idle 物理与眨眼（WebP 动图）")

## 便利导入：拖入文件夹自动匹配与 `mwL2` 封装 {#live2d-import}

1. 在普通模式切到「立绘」分类，点击底部「Live2D立绘」（或在分类菜单右键选「新增Live2D立绘」）。
2. 把解压后的**整个模型文件夹拖进虚线框**，或点「选择文件夹」/「多选文件」：
   - 必需：`.model3.json`（推荐）或裸 `.moc3`（至少 `64` 字节）＋ 贴图（`.png / .jpg / .jpeg / .webp`）。
   - 可选：`.motion3.json`、`.exp3.json`、`.physics3.json`、`.pose3.json`、`.cdi3.json`。
3. 如果文件夹里有多份 `.model3.json`（或裸 `.moc3`），顶部会出现「模型文件」下拉框，选定目标后点「打开所选模型」。
4. **单文件 PNG 封装（`mwL2`）**：确认加入立绘库后，整套模型会被封装为一张带私有 `mwL2` 数据块的透明 PNG（`mwl2d_<hash>_<idx>_<uuid>.png`）。在工程里它就是一个标准 `Animation` 立绘，**导出便携工程 ZIP 时自动随素材打包，预览、演出台与离线出片同源渲染**。

## 表情、动作、参数微调与 Alpha 模式 {#live2d-controls}

- **看表情 / 看全身 & 播放控制**：窗口支持一键切换特写/全身视角，并可随时暂停/播放；播放速度提供 `0.5× / 0.75× / 1× / 1.25× / 1.5× / 2×`（内核范围 `0.1–4`）。
- **表情（`.exp3.json`）**：在下拉中选「无表情」或任一 `.exp3.json`，与动作叠加生效。
- **动作（`.motion3.json`）**：若模型无动作或想保留自动眨眼，选默认「待机眨眼」；勾选「一次导入多个」可批量生成多个动作差分并同步添加到角色。
- **参数微调（最多显示前 `120` 个）**：若带有 `.cdi3.json`，滑块会直接显示中文参数名（悬停显示原始 ID）。搜索框支持按 ID 或名称过滤（例如 `Angle`、`Eye`、`Mouth`、`微笑`）；手动拖动过的参数会**覆盖动作、表情与自动眨眼**，再交由物理引擎结算。点「全部恢复默认」可一键还原。
- **Alpha 预乘模式**：下拉提供 `自动(直通)`、`预乘`、`直通`。注意当前渲染着色器里 `自动(直通)` 与 `直通` 行为一致——**如果发现人物边缘发黑发灰，请手动切到「预乘」**。
- **后续随时修改**：在普通模式选中已导入的 Live2D 立绘，点击底部「**切换差分/参数**」即可重新调表情、动作、参数或速度，保存后自动同步使用它的角色。

## 文件与性能硬上限 {#live2d-limits}

| 项目 | 上限 | 备注 |
| --- | --- | --- |
| 整套模型原始文件 | `64 MB` | 解包读取预留 `16 MB` 余量 |
| 打包部件数 / 元数据 JSON | `≤ 256` 份 / `≤ 65,536` 字节 | 路径过长时请精简文件名 |
| 贴图总像素 | `32,000,000` px（单边 ≤ 显卡 `MAX_TEXTURE_SIZE`） | 超限请缩小贴图尺寸 |
| `.moc3` 最小长度 | `64` 字节 | 小于此值视为损坏 |
| 参数微调滑块 | 最多渲染 `120` 条匹配结果 | 用搜索框可定位其余参数 |
| 运行时缓存 / 物理检查点 | `16` 个模型 / `61` 个检查点（60 Hz 每 120 步） | 支持回退拖动与离线导出 |

## 常见报错速查表 {#live2d-trouble}

| 报错提示 | 原因 | 解决方法 |
| --- | --- | --- |
| `不支持的 Live2D MOC3 版本号…` | 模型高于 Cubism 5.3 或不是标准 `MOC3` | 请导出为 Cubism 3.0–5.3 标准格式 |
| `文件头不是有效的 Live2D MOC3 格式` | 拖入了 Cubism 2 的 `.moc` 或损坏文件 | 使用 Cubism 3+ 重新导出 `.moc3` |
| `缺少 Live2D 贴图（PNG/WebP/JPEG）` | 漏选贴图子目录 | 改用「选择文件夹」或拖入完整解压目录 |
| `重名，请选择完整文件夹以保留子目录` | 多选文件导致同名贴图冲突 | 改拖完整文件夹 |
| 动作未带眨眼曲线仍想眨眼 | 旧版仅待机支持；当前版本已自动叠加眨眼 | 若某动作自带 `ParamEyeLOpen/R` 曲线，则按原曲线播放 |
| `找不到 Live2D 模型数据，请重新导入` | 封装 PNG 被修图软件另存，丢掉了 `mwL2` 块 | 切勿用 PS/画图覆盖 `mwl2d_*.png`，重新导入原始目录 |
| `缺少 js/vendor/purismcore.js` | 软件包文件缺失 | 使用完整发行包 |

需要轻量化眨眼口型立绘可看[精灵立绘与动图详解](doc:advanced/sprite-animation)；需要完整动作过渡与多皮肤叠加可看[Spine 立绘详解](doc:advanced/spine-portrait)。

> **示例模型版权声明**：本页实拍演示使用 Live2D 官方原创示例模型 `Hiyori Momose`（Live2D Inc.）。
> *This content uses sample data owned and copyrighted by Live2D Inc. The sample data are utilized in accordance with terms and conditions set by Live2D Inc. This content itself is created at the author's sole discretion.*
