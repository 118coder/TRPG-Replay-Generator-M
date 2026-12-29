## 一行台词怎么拆开看 {#line-anatomy}

[RGL 剧本](term:rgl)一行一行单独算，一句台词的完整长相是：`角色头 + 可选切换效果 + 冒号 + 正文 + 文字效果 + 音效`。最简单的时候只需要方括号和冒号：

```text
<background>:bg_street
[小白]:门开了。
[小白,小黑]:我去看一眼。{音效_门;5}
[小白.笑]<cross=3>:你们都在啊。<w2w=2>{*}
# 这是一行注释
```

- **`[角色(透明度).差分,...]`**：最多 10 个人，用英文逗号隔开。括号里填 0–100 透明度，点号后面是差分名，排第一的说话。
- **`<方法=帧>`**：写在这一句里的切换效果，不写帧数就用默认时长，见[效果](doc:detail/script-effects)。
- **`正文<文字效果[=帧]>`**：有 `all`、`w2w`、`l2l`、`run` 四种字怎么出来的效果。
- **`{音效[;延迟/;*星标]}`**：句尾[音效](term:sfx)，`{*}` 是[语音合成星标](term:voice-star)，`{NA}` 表示这句确定不出音效。

![普通模式剧本编辑区](../../assets/normal/overview-1280.png "UI 案例：普通模式 · 主工作台（1280×720）")

## 常用指令行速查 {#line-commands}

| 开头 | 标准英文写法 | 干什么用 |
| --- | --- | --- |
| `<background>` | `<background>[<方法=帧>]:背景名` | 换[背景](doc:detail/media-background)，也可简写成 `@bg 背景名` |
| `<animation>` | `<animation>[<方法=帧>]:立绘名/NA` | 常驻立绘（`AmS1`–`AmS8`），`NA` 清空 |
| `<bubble>` | `<bubble>[<方法=帧>]:气泡名("标题","正文"[,<逐字方法>])` | 常驻气泡（`BbS1`–`BbS8`），正文能用富文本标签和 `#` 换行 |
| `<set>` / `<move>` / `<table>` | `<set:键>:值`、`<move:对象>:位置`、`<table:角色.差分.列>:值` | 改默认参数、挪位置、中途改角色表 |
| `<BGM>` / `<clear>` | `<BGM>:曲目名/stop`、`<clear>:聊天窗` | 开关背景音乐、清空聊天窗 |
| `<wait>` / `<hitpoint>` / `<dice>` | `<wait>:30`、`<hitpoint>:(小白,10,10,7)`、`<dice>:(侦查,100,50,75)` | 停顿帧数、血量动画、骰子检定 |
| 扩展行 | `<interactive:…>`、`<fx:…>`、`<at>:`、`<perf>:`、`<compose>:` | 互动、统一特效、定时、演出段、演出模板 |

完整参数和例子看[指令语法表](../reference/commands.md#core-lines)。互动指令现在统一写成 `<interactive:turn>:on` 和 `<interactive:turn:settings>:…`，旧版 `<interactive>:mode=…` 写法已移除。正文里还能写富文本标签 `[b]`、`[i]`、`[u]`、`[x]`、`[fg:#hex]`、`[bg:#hex]`、`[fs:N]` 以及对应的结束标签 `[/b]` 等，用 `#` 强制换行。角色头括号里的透明度如果填超了范围，软件会自动退回默认处理，不会导致整集编译中断。

## 注释行与内置占位词 {#line-comments-keys}

`#` 开头的行不会播进成片里，平时可以写备注，软件自己也会拿它记一些编辑状态：`# mw-fragment 标题` 标记[AVG 片段](term:fragment)，`# mw-pos:行号 dist=… pos=…` 记角色站位，`# mw-dialog:{...}` 记对话框样式，`# mw-track:N mute=… lock=…` 记轨道显示设置；`# s ...` / `# e` 标大节开头结尾，详见[AVG/时间轴元数据](../reference/commands.md#avg-metadata)。另外在第一行写 `# [本集不自动朗读]`，这一集就不会自动朗读。

`black`、`white`、`greenscreen`、`empty`、`none`、`NA`，以及 `prop:`、`bg:`、`bgm:`、`sfx:`、`tone:` 开头的词都是内置占位名，不需要硬盘上有对应文件；`音乐_`、`音效_` 开头的示例素材也是软件自己生成的声音。

## 报错码怎么看 {#line-errors}

| 报错码 | 常见原因 | 怎么办 |
| --- | --- | --- |
| `E_SYNTAX` | 方括号或尖括号没写完、冒号后面空着 | 补全括号，检查是不是打成了中文标点 |
| `E_CHAR_MAX` | 一句话写了超过 10 个角色 | 拆成两句，或减掉几个同框角色 |
| `E_CHAR_404` / `W_CHAR_SUBTYPE` | 角色名或差分名不存在 | 去角色表补上，或改回已有的差分名 |
| `E_WAIT` / `E_HITPOINT` / `E_DICE` | 帧数或括号里的参数不对 | 照着 `<wait>:30`、`<hitpoint>:(角色,上限,起点,终点)` 改 |
| `E_AT` / `E_COMPOSE` / `E_SHOW` | 定时、演出模板或特效写法不对 | 改成带参数名的新写法，见[旧语法与迁移](../reference/troubleshooting.md#old-syntax) |

长得像指令但写残了会直接报错；实在认不出的普通文本会被当成注释放过，并给个 `W_UNKNOWN` 提醒。写完查看顶栏编译状态看哪行报错，用 `Ctrl+F` 查找替换、`Ctrl+G` 跳到指定行。
