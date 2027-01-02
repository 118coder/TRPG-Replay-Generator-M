# 并行施工共享速查（所有子代理必读，严禁越界改别人文件）

## 硬性规则
1. **文件边界**：只改分配给你的文件/新建自己模块名下的文件。**不要**改 `Cargo.toml`、`uistate.rs`、`lib.rs`（除你的模块声明行，见分工说明）、`widgets.rs`、`shell.rs`、`backend.rs`、`state.rs`、`cardmodel.rs`、`showzh.rs` 等共享文件。
2. **自己的 UI 状态自己管**：在模块文件里定义 `#[derive(Clone)] struct ProLocal { ... }`（或复用已存在字段），用 `widgets::load_state(ui, "pro_local", || ProLocal::default())` 和 `widgets::save_state(ui, "pro_local", local)` 保存，**无需改 `uistate.rs`**。（既有 `es.*` 字段照常可用。）
3. **编译命令**（纯离线、缓存全在 E 盘）：
   ```bash
   export PATH="/c/Users/12290/.cargo/bin:/e/Sorahk-build/fb1229/bin:/e/toolchain/zig/zig-x86_64-windows-0.14.1:$PATH"
   export CARGO_HOME="E:/mw-build/native-ui-cargo-home"
   export CARGO_TARGET_DIR="E:/mw-build/native-ui-target"
   export RUSTFLAGS="-C linker=rust-lld -C link-self-contained=yes"
   cd "E:/网页小工具/摸工坊/native-ui"
   cargo test -p <你的crate> --lib --offline
   ```
   编译时若遇 cargo 锁等待（别的代理在编译）属正常现象，等它完成即可，不要杀别人的 cargo/rustc 进程。
   **不要**杀 `moworkshop-server`（127.0.0.1:8787，真实服务正在运行，抓 DOM/像素用）。
4. **单次写文件别超 90 行**：环境单次工具写入超过约 8KB/100 行会被静默截断导致语法错误！新建/整文件替换时用「Write 写前 80 行 + Bash `cat >> 文件 <<'EOF' ... EOF` 每次追加 ≤70 行」分段完成，写完检查 `tail` 确认结尾完整。
5. **真机截图与像素对照**（按需）：
   - 无头 Edge CDP（127.0.0.1:9333）：`py -3 -c "import sys; sys.path.insert(0,'E:/mw-build'); from cdp_util import CDP; ..."`，`c.navigate(url, width=1480, height=880)`，`c.shot_png('E:/mw-build/xxx.png')`，`c.evaluate(js)`。**必须带 `cdp_util.py`（支持分片 WS），禁用代理**（脚本内已处理）。
   - DOM 探针脚本在 `E:/mw-build/p3-pro.js`（改 `ROOT` 常量即可抓别的容器）；格式化查看：`py -3 E:/mw-build/show3.py <json> <x0> <x1> <ymin> <ymax>`（已处理 UTF-8）。
   - 原生截图：启动 debug exe（`E:/mw-build/native-ui-target/debug/moworkshop-native.exe --offline --open=示例·雪夜旧宅 --mode=<normal|pro|avg|stage|battle> --home=E:/mw-build/nhome-<你的名> --theme=light`），`py -3 E:/mw-build/winhelper.py shot E:/mw-build/<名>.bmp`，然后 `py -3 E:/mw-build/bmp2png.py <in.bmp> <out.png>` 转成 1480×880 PNG，用 `Read` 工具看图！（BMP 不能直接 Read，PNG 能直接 Read 显示图像。）
   - 截图前确保 `--offline` 或在线模式清楚（在线模式启动加 `--server=http://127.0.0.1:8787` 不加 `--offline`），截完只杀自己的 `moworkshop-native` 进程（用窗口句柄或最后启动的 PID，别误杀别的代理的窗口）。
6. **基准图**（全部在 `E:\mw-build\`，1480×880，Web 内容区逻辑坐标；注意 Web 图没有原生窗口边框）：
   - `web-pro.png` 专业模式（workbench 分栏）；`web-avg.png` AVG；`web-stage.png` 演出台 Hub；`web-battle.png` 战斗工程数据库；`web-normal.png` 普通模式；`web-home-1480.png` 首页。
   - Web 外壳在原生 `area` 中的关系：原生 `shell::draw` 给出的 `ui.max_rect()` 已经去掉了 50px 左栏、40px 顶栏、24px 底栏，所以页面内 `area.left() = 50, area.top() = 40`，对应 `web-*.png` 里的绝对像素坐标直接减去 `(50, 40)` 即可（或者直接用绝对坐标对照采样）。`p3-pro.txt` 等探针里的 x/y 也是页面绝对坐标，转换到页面局部坐标就是 `x-50, y-40`。
7. **不读 C 盘以外的垃圾缓存**：临时脚本放 `E:\mw-build\`（文件名加自己的前缀如 `pro_` / `avg_` / `comp_` / `home_` / `bridge_` 避免冲突）。

## 现成可调用的公共能力（已实现并通过单测）
- `mw_ui_core::cardmodel`：
  - `build_card(line_1based, raw, stmt: Option<&StmtInfo>, seg: Option<&SegmentSummary>) -> CardModel`
    - `CardModel` 字段：`line, raw, parsed, kind: CardKind, kind_label, is_dialog, title, sub, speaker, subtype, text, arg, icon, start: Option<u32>, frames: u32, time_text (如 "00:03.33 · 5.9s"), sounds: Vec<String>, tags: Vec<String>`。
    - **内部时间/时长已按 Web `stmtOfLine || segmentOfLine` 算好**，直接画 `cm.time_text` 即可与 Web 卡片逐字一致！
  - `CardKind::{Dialog, Narration, Scene, Perf, Logic, Note, Extend, Raw}`：`.label()`、`.colors() -> (u32 背景, u32 文字)`、`.css()`。
  - `fmt_time(frames, fps)`、`plain_text(raw)`、`parse_line(raw)`、`display_sub(&cm)`、`visible_in_pro_dock(raw, search, only_issues, has_diag)`。
- `mw_ui_core::showzh`：
  - `show_line(raw) -> String`：等价 `MW.CommandZh.show`（`<fx:weather.snow>:amount=(0.35,0.35)` → `<特效:下雪>:强度=(0.35,0.35)`）。
  - `find_def(action_id)`：查 194 个效果定义（含 `zh`、`group`、`fields[{key,name,type,options}]`）。
- `AppState`（`mw_ui_core::state`）：
  - `st.rgl`, `st.doc_raw`, `st.project_name`, `st.backend`（`st.backend.base_url()` 可取服务地址拉静态图片）、`st.selection_line`, `st.playhead_frame`（帧号，f32/f64 看类型，赋值前看字段定义），`st.playing`, `st.zoom_px_per_sec`, `st.snap`, `st.grid_view`, `st.focus_preview`, `st.timeline`（`TimelineData { fps, total_frames, max_track, chapters, stmts, cues, audio }`）、`st.segments`（`Vec<SegmentSummary>`，新增 `scene: Value` 含 `background.name`、`sprites`、`title` 等真实场景快照！）。
  - `st.stmt_of_line(line)`, `st.segment_of_line(line)`（同 line 有帧优先）, `st.segment_for_script_line(line)`（回退最近有效段）, `st.seg_at(frame)`（当前帧所处画面段）, `st.select_line(line)`（会自动 seek 到该句 stmt.start 帧，与 Web `MW.selectLine` 一致！）。
  - 写回：`st.set_script(new_rgl, label, record_history)`（自动撤销栈+标脏+防抖编译）、`st.mark_dirty()`（改 `doc_raw` 后调用）。
- `widgets`（`crate::widgets`）：
  - `draw_text(ui, clip, rect, text, size, color, align) -> Rect`（常规）、`draw_text_fit`（单行省略…）、`draw_bold` / `draw_bold_fit`（真粗体，**禁止再用偏移双画假粗体**）、`draw_wrapped`（多行换行）、`text_width` / `bold_width`、`font(size)` / `bold_font(size)`、`text_input(ui, t, rect, id, &mut String, hint)`、`text_area(...)`、`hline`、`button_ex`（看 widgets.rs 签名）。
  - `load_state` / `save_state`（模块私有状态）。
- `svgicon`（`crate::svgicon`）：`svgicon::draw(&painter, rect, "icon-name", color, 1.85)`，**113 个 Web `<symbol id="i-*">` 图标已全部同源收录**（如 `folder, import, layers, user, image, music, film, wand, crosshair, list-checks, magnet, monitor, grid, safe, subtitles, fullscreen, play, pause, prev, next, loop, volume, mute, download, bubble, code, plus, search, warning, chevron-down/left/right/up, arrow-up/down, more, note, clock, dice, heart, eraser, settings, text, weather, camera, pin, audio-lines, zoom-in, zoom-out, check, close, sparkle, trash, copy, eye, eye-off, lock, unlock, scissors, list-filter, sliders-horizontal, mouse-pointer` 等）。
- `es.assets`（`crate::assets::Assets`，在 `EchoUi` 里）：
  - `es.assets.portrait(ctx, "bai-normal")` → `Option<&TextureHandle>`（自动加载 `frontend/assets/portraits/bai-normal.png`！）；
  - `es.assets.mask(ctx, "save"|"setting"|"import"|"export"|"close"|"script"|"display"|"project"|"open"|"template")` → PNG 蒙版纹理；
  - `es.assets.brand(ctx)` → 品牌 PNG；`es.assets.canvas(ctx)` → 坐标纸。
  - 若要加载其他本地图片或从 `http://127.0.0.1:8787/...` 下载图片：可在自己模块里用 `image` crate 解码字节并 `ctx.load_texture(...)` 缓存（建议在 `OnceLock<Mutex<HashMap<String, ...>>>` 或 `ui.ctx().data_mut` 里缓存 TextureHandle，避免每帧重载！）。
- 主题 `t: &Tokens`：常用 `t.bg_app, t.bg_sunken, t.bg_raised, t.bg_rail, t.fg1, t.fg2, t.fg3, t.accent, t.accent_ink, t.accent_soft, t.solid (#1078a1), t.line1 (#ced4da), t.line2, t.fg_on_accent`。也可直接 `Color32::from_rgb(...)` 用 `web-*.png` 实测色值（echo 亮色基准图上的精确色优先）。

## 补充：共享舞台合成器 `crate::stage_view`
- `crate::stage_view::draw_stage(ui, rect, st, crate::stage_view::StageOpts { grid, safe, coords, show_subtitle_fallback })`
  - `rect` 传入 16:9 的画面框（不含外框 padding）。
  - 示例工程在 frame 0..265 直接绘制 Web `stageCanvas` 同源预渲染 PNG（像素 100% 一致），其他帧/其他工程用 `scene` 快照实时画立绘/字幕/天气。

## 补充：`mw_ui_echo` 内部可引用的模块
- `rgldoc.rs` 已改用 `cardmodel` 统一分类；`RglDoc::parse(&st.rgl)` 的 `fragments` 与 Web 片段划分一致，`fragment_blocks` 计数与 Web「N 条」完全一致（开场2/雪夜街道8/宅邸大厅8/书房14/窗前5/书房17）。

## 【重要更正】`st.selection_line` 是 0-based 下标！
- `st.selection_line`（0-based：0 代表 RGL 第 1 行）；`st.select_line(idx0)` 的参数也是 **0-based 下标**（`st.select_line(line_1based - 1)`），会自动把 `playhead_frame` 定位到第 `line_1based` 行的 `stmt.start`（对应 Web `MW.selectLine(line, {seek:true})`）。
- `st.line_text(n)`、`st.stmt_of_line(n)`、`st.segment_of_line(n)`、`cardmodel::build_card(n, ...)` 的参数 `n` 是 **1-based 行号**。
- 判断第 `line` 行卡片是否选中：`st.selection_line == line - 1`（或者 `st.selection_line + 1 == line`）。
- 调用 `st.switch_mode(mode)` 会用 `mode_memory` 覆盖 `selection_line` / `playhead_frame`；只有你想保留刚选的行时，在切完模式后再调用一次 `st.select_line(idx0)`。

## 补充：主线正在改的文件（子代理禁止修改，避免合并冲突）
- 主线负责：`crates/mw-native-app/src/**`（宿主 CLI 与降级调度）、`crates/mw-ui-egui/**`、`crates/mw-ui-echo/src/lib.rs`（主线负责注册子代理新建模块的声明——若子代理新建了模块文件，请在汇报里写明「需要主线在 lib.rs 加 `pub mod xxx;`」，或者**在分配给你的现有入口文件顶部用 `#[path = "xxx.rs"] mod xxx;` 声明**——推荐后者，零共享冲突！）、`uistate.rs`、`widgets.rs`、`shell.rs`、`assets.rs`、`dialogs.rs`、`overlays.rs`、`commands.rs`。
- 若子代理任务里确实必须改 `dialogs.rs`（例如设置页接入新选项），请直接改并**只动自己相关的函数/分支**，不格式化全文件。
