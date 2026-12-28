## 一行怎么拆解 {#line-anatomy}

[RGL 剧本](term:rgl)每行独立解析，结构为「角色头 + 可选行内切换方法 + 冒号 + 正文 + 文字效果/音效」。最短的对白只需要方括号和冒号：

```text
<background>:bg_street
[小白]:门开了。
[小白,小黑]:我去看一眼。{音效_门;5}
[小白.笑]<cross=3>:你们都在啊。<w2w=2>{*}
# 这是一行注释
```

- `[角色(透明度).差分,...]`：最多 10 人，英文逗号分隔；括号内是 0–100 透明度，点号后是差分名，第一位是发言者。
- `<方法=帧>`：行内切换效果，省略帧数时使用默认时长，见[效果](doc:detail/script-effects)。
- `正文<文字效果[=帧]>`：`all`、`w2w`、`l2l`、`run` 四种文字显示方式。
- `{音效[;延迟/;*星标]}`：句尾[音效](term:sfx)，`{*}` 是[语音合成星标](term:voice-star)，`{NA}` 明确清空本句声音。

![普通模式剧本编辑区](../../assets/normal/overview-1280.png "UI 案例：普通模式 · 主工作台（1280×720）")
*UI 案例：普通模式 · 主工作台。左侧「剧本文件」选集，编辑区逐行写对白和指令。*

## 指令行与标签 {#line-commands}

| 行首 | 规范写法 | 作用 |
| --- | --- | --- |
| `<background>` | `<background>[<方法=帧>]:背景名` | 切换[背景](doc:detail/media-background)，`@bg 背景名` 是快捷写法 |
| `<animation>` | `<animation>[<方法=帧>]:立绘名/NA` | 常驻立绘，AmS1–AmS8 槽，`NA` 清空 |
| `<bubble>` | `<bubble>[<方法=帧>]:气泡名("标题","正文"[,<逐字方法>])` | 常驻气泡，BbS1–BbS8 槽，正文支持富文本标签与 `#` 换行 |
| `<set>` / `<move>` / `<table>` | `<set:键>:值`、`<move:对象>:位置`、`<table:角色.差分.列>:值` | 设置默认参数、移动对象、运行时改角色表 |
| `<BGM>` / `<clear>` | `<BGM>:曲目名/stop`、`<clear>:聊天窗` | 背景音乐开关、清空聊天窗历史 |
| `<wait>` / `<hitpoint>` / `<dice>` | `<wait>:30`、`<hitpoint>:(小白,10,10,7)`、`<dice>:(侦查,100,50,75)` | 等待帧数、血量动画、骰子检定 |
| 扩展行 | `<interactive:…>`、`<fx:…>`、`<at>:`、`<perf>:`、`<compose>:` | 互动、统一特效、定时、演出段、演出模板 |

完整参数与示例见[指令语法表](../reference/commands.md#core-lines)。互动使用归一化子命令写法 `<interactive:turn>:on` 与 `<interactive:turn:settings>:…`，旧 `<interactive>:mode=…` 已移除。对白正文里还可写富文本标签 `[b]`、`[i]`、`[u]`、`[x]`、`[fg:#hex]`、`[bg:#hex]`、`[fs:N]` 与对应的 `[/b]` 等结束标签，用 `#` 强制换行；角色头括号里的透明度越界时会回退到默认处理，不报错中断整集。

## 注释与内置逻辑键 {#line-comments-keys}

以 `#` 开头的内容不参与成片演出，可写导演备注，也可承载编辑意图元数据：`# mw-fragment 标题` 标记[AVG 片段](term:fragment)，`# mw-pos:行号 dist=… pos=…` 保存角色站位，`# mw-dialog:{...}` 保存对话框设计，`# mw-track:N mute=… lock=…` 保存轨道显示设置；`# s ...` / `# e` 可标记大节起止，见[AVG/时间轴元数据](../reference/commands.md#avg-metadata)。剧本第一行写 `# [本集不自动朗读]` 可只让本集不自动朗读。

`black`、`white`、`greenscreen`、`empty`、`none`、`NA`、`prop:` 以及 `bg:`、`bgm:`、`sfx:`、`tone:` 是内置逻辑键，不对应磁盘文件；`音乐_`、`音效_` 开头的内置示例素材走内置音频生成，不会被拼成假图片路径。

## 语法报错怎么定位 {#line-errors}

| 错误码 | 常见原因 | 处理 |
| --- | --- | --- |
| `E_SYNTAX` | 方括号/尖括号未闭合、冒号后为空 | 补齐括号并检查英文半角标点 |
| `E_CHAR_MAX` | 一行超过 10 个角色 | 拆成两句或删去多余同框角色 |
| `E_CHAR_404` / `W_CHAR_SUBTYPE` | 角色或差分不存在 | 补角色表行，或改回已有的差分 |
| `E_WAIT` / `E_HITPOINT` / `E_DICE` | 帧数或元组参数不合法 | 按 `<wait>:30`、`<hitpoint>:(角色,上限,起点,终点)` 修正 |
| `E_AT` / `E_COMPOSE` / `E_SHOW` | 定时、演出模板或特效动作格式不合规 | 改用命名参数，见[旧语法与迁移](../reference/troubleshooting.md#old-syntax) |

看起来像指令但结构不完整会直接报错；无法识别的纯文本行按注释保留并给 `W_UNKNOWN` 警告。写完可在顶栏编译状态看行号，按 `Ctrl+F` 查替换、`Ctrl+G` 跳行。
