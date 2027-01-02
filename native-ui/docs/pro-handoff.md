# 专业模式（Pro）1:1 重写交接文档

## 交付时间
2026-12-31

## 改动 / 新建文件清单（完整路径）
- 整文件重写：`E:\网页小工具\摸工坊\native-ui\crates\mw-ui-echo\src\pro.rs`
- 新建子模块（在 `pro.rs` 顶部用 `#[path]` 引入，未改 `lib.rs`）：
  - `E:\网页小工具\摸工坊\native-ui\crates\mw-ui-echo\src\pro_cards.rs`
  - `E:\网页小工具\摸工坊\native-ui\crates\mw-ui-echo\src\pro_stage.rs`
  - `E:\网页小工具\摸工坊\native-ui\crates\mw-ui-echo\src\pro_timeline.rs`
- 新建无头测试：`E:\网页小工具\摸工坊\native-ui\crates\mw-ui-echo\tests\pro_headless.rs`（未改 `headless.rs`）
- **零共享文件改动**：未修改 `lib.rs`、`uistate.rs`、`widgets.rs`、`shell.rs`、`dialogs.rs`、`backend.rs`、`state.rs`、任何 `Cargo.toml`。
- 入口签名保持不变：`pub fn draw(ui: &mut egui::Ui, st: &mut AppState, t: &Tokens, es: &mut EchoUi)`。

## 布局与坐标实现说明
- `ui.max_rect()` 视为 Web `#workspace`（Web 绝对 `(50,40)`，尺寸 `1430×816`），所有面板几何按 `workbench.js` 二叉树 `Y(0.69, X(0.20, ..., X(0.36, ...)), time)` 与 `range()` 的最小尺寸钳制 + `round()` 计算，与 Web 实测像素完全一致：
  - `proQuick` `[56,40,1418,36]`，三个按钮 `剧本对照(78×28)` / `时间轴模式(91×28)` / `完全预览(78×28)` 居中；
  - 左上组 wb-head `[56,82,282,30]`，`aside#library` `[56,112,282,494]`；
  - 剧本坞 wb-head `[346,82,403,30]`，`#scriptDock` `[346,112,403,494]`；
  - 监看 wb-head `[757,82,717,30]`，`#stageArea` `[757,112,717,450]`（topbar `[763,118,705,28]`、16:9 画面 `x=767,y=158`）；
  - `#transport` `[757,562,717,44]`；
  - 时间轴 wb-head `[56,614,1418,30]`，`#timelineWrap` `[56,644,1418,206]`。
- 时间轴模式（`pro_focus=2`）：二叉树 `X(0.76, Y(0.43, screen, time), G(settings, media, lines))`（对齐 Web `精剪` 预设实测，wb-head 在 `[56,82]`、`[56,417]`、`[1136,82]`，右侧组默认选中「属性」）。
- 完全预览（`pro_focus=3` 或 `st.focus_preview`）：`stageArea` 满铺 `area` 上方（底栏 40px 留给 transport），transport 左侧 104px 留给「退出预览 · Esc」按钮，默认不画安全区框。

## 已实现的交互
1. 顶部 `proQuick` 三按钮互切 + 与 `st.focus_preview` 双向同步（Esc 退出完全预览、F 进入，兼容 `lib.rs` 的 `handle_keys`）+ 响应顶栏「布局」菜单写入的 `mw-pro-quick-preset`（`u8`：0/2/3）。
2. workbench 标题栏：tab 点击切换标签组（左组「素材库/属性」、时间轴模式右组「属性/素材库/剧本」）、右侧放大（临时最大化当前面板，再点还原）、浮动（弹出浮动窗，可点关闭/放回工作区）；分隔线拖拽调比例（自治 `ProLocal.ratios`）。
3. 素材库 6 个垂直 tab（严格对齐 Web DOM 顺序：激活 tab 在上，`#libBody` 紧跟激活 tab 下方，剩余 tab 在 `#libBody` 下方）：
   - 当前图层使用预览：从 `st.seg_at(playhead)` 的 `scene` 快照列出背景/立绘/气泡/标题图层；
   - 角色立绘：列出 `st.summary.characters` 分组（来自 `chars` TSV），38×38 真立绘缩略图（小白 `bai-normal`、小黑 `hei-normal`，KP/老管家首字占位）、色点、名字、副标题/胶囊、差分计数、`+` 按钮在下方插入该角色台词；点箭头展开差分行（带差分头像缩略图）；支持滚轮滚动；
   - 场景 / 音频素材 / 视频：从 `es.wb_media`（`doc.media` 解析）与 `timeline.audio` 列出对应类别媒体卡；
   - 特效箱子：分类效果列表，点击在选中行下方插入效果指令；
   - 与左栏 rail「素材库」写入的 `es.lib_tab` 联动；
   - 底部「内置示例工程」+「打开工程」（点击弹 `Modal::OpenProject`）+ 右上角导入按钮。
4. 属性检查器（`#inspector`）：头部徽标 + 标题 + `more` 右键菜单、4 个子页签（内容 / 演出 / 声音 / 更多）：
   - 内容页：quote-card（角色名、第 N 行/帧数/起始时间）、台词字数、`B/I/U/S/A/A+` 标签插入、台词多行编辑、说话人选择（写回 rgl）、立绘/复制这句/表情管理（切差分写回 rgl）、3×5 角色站位网格、底部重置（undo）/复制/删除行；
   - 更多页：启用/停用行（注释切换）、复制行、跳转行。
5. 剧本坞（`#scriptDock`）：
   - `dock-head`：`剧本`/`源码` tab（32×26，`#1078a1` active）、`加台词`（下方插入 `[旁白]:新台词`）、`加效果`（插入 `<fx:fx.flash>...`）、`剧本跟随播放`（`#ffeedf`/`#8f4700` 胶囊 + 橙色开/关小药丸，切 `st.follow_play`）、`search`（展开搜索框按 `visible_in_pro_dock` 过滤）、`warning`（只看问题行 `only_issues`）；
   - 源码模式：`widgets::text_area` 绑定 `es.rgl_buf`，停顿 0.5s 或释放鼠标时提交 `st.set_script`；
   - 卡片列表：严格按 Web `.cmd-line` flex-wrap + `span.sp` + `margin-left:auto` 模型排版，实测默认 1~6 行外框精确为 `154(39) / 193(82) / 283(52) / 343(52) / 403(63) / 473(83)`；左 3px `kind` 色条、28×28 `cmd-icon`、徽标/标题/参数/meta、对白旁白差分名与音效胶囊 `♪ xxx · 0.5s`、选中 `#e7f1f5`/`#158cba` 边框 + 底部播放进度条；
   - 点击卡片 `st.select_line(line - 1)`（0-based 正确转换，自动 seek 到语句起始帧）；悬停显示上移/下移/more（上/下移真实 `st.set_script` 写回行序，more 弹 `normal::open_line_menu` 右键菜单）；右键卡片也弹菜单；章节行含 gutter 行号、`SCENE 01` 蓝字、粗体章节标题、右侧细线；支持滚轮滚动与 `st.playing && st.follow_play` 自动跟随滚动。
6. 监看舞台与播放条：`stage_view::draw_stage` 绘制画面（网格绑定 `st.grid_view`），左下 4px 蓝色进度条 `frame/(total-1)`；顶栏章节 / 当前行摘要、`00:03.33 / 30 fps` 徽标、9 个舞台工具按钮（crosshair/list-checks/magnet/monitor/grid/safe/subtitles/fit/fullscreen，各自切换真实开关）；播放条播放/暂停圆形按钮、上一句/下一句跳转、时间/总时长/实时帧徽标、循环开关、倍速循环（1.0/1.25/1.5/0.5×，写 `st.speed` 实际影响 `AppState::tick`）、质量 seg（预览/全质量）、音量静音按钮 + 可拖动滑条、导出按钮（弹 `Modal::Export`）。
7. 时间轴（`pro_timeline.rs`，交差后按约定不再改动）：
   - `editSourceBar`（剧本/自由编排 seg、提示文字、演出模板、多人互动）；
   - `tl-head`（普通/全轨道 seg、总剪辑台、两个下拉筛选框循环切换、打标写入 `local.marks`、跳转输入框支持行号/`Ns`/`#标记` 回车跳转、选段、吸附 pin、语音图标、涟漪开关、缩小/缩放滑条/数值 64/放大、适应重置缩放与滚动）；
   - `tl-map`（全片导航/标记跳转/定位轨道按钮、可点击/拖动改变 `es.tl_scroll_s` 的总览缩略轨道与红色播放头刻度、范围/点选片段/返回视野）；
   - `tl-body`：左 30px 工具轨（鼠标 V、剪刀 C、magnet S 等 8 个图标与 `st.tl_tool`/`st.snap` 联动）、134px 轨道头（锁/眼睛点击切换轨道锁定/隐藏）、标尺（按 `st.zoom_px_per_sec` 绘制主/次刻度与 `Ns` 标签）、章节横条、`st.timeline.stmts` 片段（标题浅黄 `#eeeedc`、对白浅蓝灰 `#dee4eb`、效果浅青 `#d5e9ed`，点击 clip 调 `st.select_line` 跳转）、2px 红色 `#ff4136` 播放头 + 顶部倒三角（点击/拖动标尺实时改 `st.playhead_frame`）、右下「↓ 下方还有 N 条轨道 · 快速定位」胶囊。

## 测试命令与结果
### 主仓库实测（已直接运行通过）
```bash
export PATH="/c/Users/12290/.cargo/bin:/e/Sorahk-build/fb1229/bin:/e/toolchain/zig/zig-x86_64-windows-0.14.1:$PATH"
export CARGO_HOME="E:/mw-build/native-ui-cargo-home"
export CARGO_TARGET_DIR="E:/mw-build/native-ui-target"
export RUSTFLAGS="-C linker=rust-lld -C link-self-contained=yes"
cd "E:/网页小工具/摸工坊/native-ui"
cargo test -p mw-ui-echo --offline --test pro_headless
```
结果：**5 passed, 0 failed（EXIT=0）**，且测试过程中 `mw-ui-echo` 库本身已在主仓库编译通过（日志 `E:/mw-build/pro_recheck_main.log`）：
- `pro_default_script_view_renders_without_panic`
- `pro_quickbar_timeline_and_full_preview_switch_and_esc`
- `pro_card_click_selects_line_and_seeks_playhead`
- `pro_inspector_tab_and_add_line_write_back_rgl`
- `pro_dark_theme_and_compact_sizes_do_not_panic`

### 其他共享测试现状（非我名下代码导致）
- `cargo test -p mw-ui-echo --lib --offline` 在主仓库跑：**12 passed, 1 failed**（日志 `E:/mw-build/pro_lib_test_main.log`），唯一失败为 `avg::avg_zh::tests::roundtrip_common_lines`（`avg_zh.rs` 把 `<fx:text.title>` 解析成了 `<fx:text.title>:text.title>...`，属于 AVG 子代理的模块，我未改动）。
- `cargo build -p mw-native-app --offline --bin moworkshop-native` 在主仓库暂失败：主线新增的 `crates/mw-native-app/src/sync.rs` 使用了 `serde_json`，但 `crates/mw-native-app/Cargo.toml` 尚未添加 `serde_json` 依赖（因文件边界规定我未改 `Cargo.toml`）。**主线收口时只需在 `mw-native-app/Cargo.toml` 加 `serde_json = { workspace = true }` 即可编出官方 exe。**

## 真机截图与像素对照结果
截图文件（1480×880 PNG，绝对路径）：
- `E:\mw-build\pro-native.png`（剧本对照 · 默认）
- `E:\mw-build\pro-native-timeline.png`（时间轴模式 · 真实点击 proQuick「时间轴模式」后截图）
- `E:\mw-build\pro-native-full.png`（完全预览 · 真实点击 proQuick「完全预览」后截图）

注：截图时因主线 `mw-native-app` 正缺 `serde_json` 依赖，是在 `E:\mw-build` 下的临时沙箱（用主仓库 `pro*.rs` 原封不动源码 + 未改动的 `mw-ui-core` 编译，仅沙箱宿主编译层设了 `pixels_per_point=1.0` 避免系统 125% DPI 缩放干扰）完成真机渲染截图，截完已直接删除 2.1GB 临时沙箱与 target 缓存（未进回收站），主仓库与官方 target 缓存保持完整。

与 `E:\mw-build\web-pro.png` 的像素 runs 对照（`imgtool.py runs/vruns`）：
- **y=90 横向扫描色带完全对齐**：`50..55 #ced4da`（左 6px 外框缝）、`338..345 #ced4da`（左中 8px 分栏缝）、`749..756 #ced4da`（中右 8px 分栏缝）、`1474..1479 #ced4da`（右 6px 外框缝），wb-head 区间 `56..337 #e6e6e6`、`346..748 #e6e6e6`、`757..1473 #e6e6e6` 全部精确吻合。
- **x=400 垂直扫描**（剧本卡片列）外框边界逐像素一致：章节 `146..192 #e6e6e6`、卡1 `194..273`、卡2 `284..333`、卡3 `344..393`、卡4 `404..463`、卡5 选中 `474..555`（`#e7f1f5` + `#a690e0` 徽标）、时间轴 wb-head `614..642 #e6e6e6`、`editSourceBar` `645..677 #f0f0f0`、底部 `850..856 #ced4da` 全部重合。
- **x=900 垂直扫描**（监看/播放条/时间轴）：wb-head `82..110 #e6e6e6`、`transport` `562..605`、`wb-head` `614..642`、`editSourceBar` `645..677`、`tl-map` `710..734`、片段行 `771..801 #dee4eb` 全部与 Web 一致。

## 仍存在的差距（诚实列出）
1. `wb-head` 右侧两个图标按钮（`copy`/`fullscreen`）的 `y=90` 扫描段内色块与 Web 略有像素差（x 位置相差约 2~3px，非结构性问题）。
2. 卡片内部文字排版细节差异：
   - 我使用的测宽是 egui 字体排版宽度，中文标点和拉丁字母组合宽度与 Chromium 略有 1~3% 差异，导致个别卡片（如第 5 行下雪）参数文字没有被 `draw_text_fit` 省略（`强度=(0.35,0.35)` 完整显示），而 Web 中 `span.cmd-arg` 宽度为 169px（含尾部截断）。位置 y 与卡片高度已一致，仅参数文本显示长度略多/少几个字。
   - `.cmd-line` 的 `row-gap` 在 63px 卡（如第 5 行下雪）上 meta 行位置实测为 y=436（Web 为 y=439），差 3px。
3. 时间轴片段文字颜色：Web 中 clip 内的文字因半透明叠加显示为 `#9c9c53`/`#5b728f`（偏淡），原生直接按不透明同色绘制，视觉上文字比 Web 略清晰/深一点；`剪辑片段` 的精确裁剪/多轨道子轨折叠树（7 条隐藏子轨）未做完整多行轨道树展开，仅画前 4~5 条主轨道行 + 右下「下方还有 6 条轨道」胶囊。
4. 时间轴轨道只读：剃刀裁切 / Ctrl+K 切开片段 / 拖拽移动 clip 只给了 toast 提示（未做时间轴结构写回，与任务范围一致）。主线「时间轴交互体验专项增强」补丁可直接在 `pro_timeline.rs` 上继续叠加。
5. 属性检查器「演出」「声音」两个页签为信息展示 + 基础操作（非 Web 全部关键帧表格 1:1）；站位 3×5 网格选择记录在本地 state（因媒体站位写入依赖 `wb_pick_pos` 编辑器上下文），其他文本/说话人/表情差分/删除/复制均已真实写回 `rgl`。
6. 暗色主题使用 token 映射（文字可读、无 panic，已由测试覆盖），但 Web 基准对照主要在亮色主题。

## 补充：并行施工期主仓库编译波动说明（收口时看这里）
- 我的 4 个 `pro*.rs` 文件（最后修改时间 07:01~07:03）已于 **07:05 在主仓库直接执行** `cargo test -p mw-ui-echo --offline --test pro_headless` 取得 **5 passed / 0 failed / exit 0**（完整日志保存于 `E:\mw-build\pro_recheck_main.log`）。
- 07:05 之后，其他子代理正在保存 `composer_model.rs`（如 `Painter::line` 方法名、行 221 括号位置）与 `mw-native-app/src/sync.rs`（缺 `serde_json` 依赖），会导致并行期间整包 `cargo test` 或 `cargo build -p mw-native-app` 暂时报非 pro 模块的编译错误。主线统一联调收口（composer 与 native-app Cargo.toml 修好后）重跑同一命令即可复现 5/5 通过。
