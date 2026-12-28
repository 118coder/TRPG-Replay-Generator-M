## 更名广播是什么 {#broadcast-concept}

更名广播指对象改名时，把新名字同步更新到所有引用位置的功能。它会把改动分散写入三个区域并分别计数：`mediadef`（媒体定义里的引用）、`chartab`（角色表单元格）、`logfile`（剧本里的引用）。计数口径是「改了多少处引用」，不是「改了多少个对象」；旧名与新名相同时直接返回全 0。

![普通模式角色与媒体命名入口](../../assets/normal/overview-1280.png "UI 案例：普通模式 · 主工作台（1280×720）")
*UI 案例：普通模式 · 主工作台。媒体库与角色配置页的重命名会询问是否同步广播引用。*

在「回声偏好 → 更名同步广播引用」可设为「每次询问」「自动同步更新」或「仅改当前定义」。选「仅改当前定义」会留下旧引用，随后出现素材缺失或角色不存在警告，因此批量改名建议选择同步。

## 按类型同步哪些引用 {#broadcast-by-type}

| 改名对象 | 同步范围 |
| --- | --- |
| 位置类（Pos / FreePos / PosGrid / BezierCurve） | 媒体定义的 `pos` / `anchor` 引用，剧本 `<move>` 的目标 |
| 文本类（Text / StrokeText / RichText / HPLabel） | 气泡的 `Main_Text` / `Header_Text` 等字体引用 |
| 气泡类（Bubble / Balloon / DynamicBubble） | 聊天窗子气泡、角色表 `Bubble` 列、剧本 `<bubble>` 与 `<move>` |
| 聊天窗（ChatWindow） | 角色表 `Bubble` 列（保留 `:sub` 后缀）、`<bubble>`、`<clear>`、`<move>` |
| 立绘（Animation / Sprite） | 聊天窗子立绘、角色表 `Animation` 列、`<animation>` 与 `<move>` |
| 背景（Background） | 剧本 `<background>` 与 `<move>` |
| 音效（Audio） | 对白句尾音效框，以及全局/预设/行内的节奏音素材名 |
| 背景音乐（BGM） | 剧本 `<BGM>` 的目标曲名 |
| 角色 / 差分 | 剧本对白方括号里的名字或差分名；`default` 初始立绘名不可重命名 |

## 音效框与节奏音精确替换 {#broadcast-audio-exact}

音频改名不会做全文字符串替换，而是先解析每行结构，只改动确认属于音频素材引用的片段：

- 对白句尾 `{}` 音效框中的 `{音效名}`、`{音效名;8}`、`{*}` 等条目按音效名精确匹配；
- `<全局:节奏音=…>`、`<音效预设:…>`、行内 `<节奏音=…>`、`# 节奏音:` 注释中，只替换 `节奏音=` / `beat=` 后紧跟的素材 token；引号、括号与空格按词法边界处理，不会碰到对白正文、角色名或预设名；
- `随机打字音(音效1,音效2,…)` 音池逐项替换命中的成员，保持括号结构与顺序不变，最多 5 个音效的规则见[可变参数](doc:detail/script-params)。

若某行含旧名但解析失败，该行不会被改写且校验会拒绝提交，避免把剧本写坏；改写后会重新解析核对行数与正文，确认没有旧引用残留才原子写回。

## rename_custom 与计数口径 {#broadcast-rename-custom}

`rename_target`（别名 `rename_custom`）用于改气泡系列（Bubble / Balloon / DynamicBubble）的头文本目标 `ht_target`，例如头文本原来显示角色属性 `Name` 或自定义列时要同步改名。

按原版计数口径，`rename_custom` 改写 `ht_target` 的次数**归入 `logfile` 桶**，而不是 `mediadef` 桶；`rename_media_checked` 会先校验新名字是否合法、是否与已有素材或内置节奏音冲突，再原子提交。看到「引用已同步 N 处」时，N 是三类桶的总和，可在提示里分辨改的是媒体定义、角色表还是剧本。

## 出问题怎么办 {#broadcast-troubleshooting}

1. **改完仍有旧名**：当时可能选了不广播，或旧名出现在媒体定义的 subscript 引用等未覆盖写法里；用顶栏搜索旧名逐处核对。
2. **改名被拒绝**：检查新名是否为空、与现有素材重名，或剧本里有含旧名但语法不完整的行，先按行号修好语法再改名。
3. **角色表差分丢失**：`default` 不能重命名；先补新差分再调整对白引用，参见[角色配置](doc:detail/role-config)。
