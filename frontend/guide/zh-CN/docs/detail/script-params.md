## 可变参数怎么生效 {#params-basics}

剧本中的可变参数由 `<set:键>:值` 设置，从该行起对后续行生效，可以多次调整，且只作用于当前剧本。配置好默认效果后，就不必在每一句对白里重复写方法。

![普通模式剧本与设置指令](../../assets/normal/overview-1280.png "UI 案例：普通模式 · 主工作台（1280×720）")
*UI 案例：普通模式 · 主工作台。在剧本中写 `<set:...>:` 调整默认效果与节奏，预览随之更新。*

## 默认值速查 {#params-defaults}

| 类别 | 关键字 | 初始值 | 说明 |
| --- | --- | --- | --- |
| 默认切换效果 | `am_method_default` / `bb_method_default` / `bg_method_default` | `replace=0` | 立绘、气泡、背景未指定方法时采用 |
| 默认文字效果 | `tx_method_default` | `all=0` | 台词文字出现方式 |
| 默认时长 | `am_dur_default` / `bb_dur_default` / `bg_dur_default` | 10 帧 | `<black>` 这类省时方法的帧数 |
| 默认文字时长 | `tx_dur_default` | 5 帧 | 逐字、逐行显示节奏 |
| 台词节奏 | `speech_speed` / `asterisk_pause` | 220 字/分钟 / 20 帧 | 无语音句子的播放速度与句间停顿 |
| 次要角色 | `secondary_alpha` / `secondary_brightness` | 60% / 100% | 非发言立绘的透明度与亮度 |
| 作用对象 | `inline_method_apply` | `both` | 可选 `animation`、`bubble`、`both`、`none` |
| 动画曲线 | `formula` | `linear` | 见下文七种曲线 |
| 停用协议 | `method_protocol` | `identical` | 可选 `identical`、`charactor`、`subtype`、`none`，避免同角色连说反复闪烁 |

例如 `<set:am_method_default>:<cross=30>` 把立绘默认改成 30 帧交叉溶解；`<set:secondary_alpha>:75` 让次要角色更清晰。

## 时间与字数公式 {#params-duration}

句子含星标语音或星标音效时，小节时长由星标指定；不含星标时按发言字数决定。设发言字数 `N`、播放语速 `k`（字/分钟）、句间间隔 `g`（帧）、帧率 `f`（帧/秒），持续时间 `t`（帧）为：

```text
t = 60 * f * N / k + g
```

内核按去标签、去行首 `#`、保留空格后向下取整；有星标则按星标帧数向上取整，并保证最短时长为 `2 * max(am_dur, bb_dur) + 1`，避免切换动画还没播完就切下一句。`speech_speed` 与 `asterisk_pause` 必须为正整数。

## 动画曲线与效果作用对象 {#params-curve-target}

`formula` 可选 7 种曲线：`linear`（线性）、`quadratic`（二次加速）、`quadraticR`（二次减速）、`sigmoid`（正 S 形）、`right`（右 S 形）、`left`（左 S 形）、`sincurve`（正弦）。切换与运动动画据此计算不透明度与位移，线性速率恒定但首尾有突变，S 形更流畅。

`inline_method_apply` 决定写在对白行 `[小白]<cross=20>:` 里的效果作用于谁：默认 `both` 同时作用于立绘和气泡，也可只选 `animation` 或 `bubble`。

## 命名参数：节奏音与随机池 {#params-named-sound}

声音指令采用完整命名参数，参数名可用五语言显示并互译：

```text
<global:beat=森林语 every=3 first=3 gap=120 volume=62 mode=replace>
<全局:节奏音=随机打字音(雨声,雨声2,雨声3) 每几轮播放一次节奏音=2 从第几句开始=1 模式=叠加>
```

- `每几轮播放一次节奏音`（`every`，1–999）：以几句有效对白为一轮，每隔几句响一次；`1` 表示每句都响。
- `从第几句开始`（`first`，1–`every`）：每轮从第几句起响，省略时默认等于周期；简写 `每`、`首` 仍可读取并归一显示。
- `模式`（`mode`）：`替换`只播节奏音并静音原录音、`叠加`保留原录音再叠加、`空白`只给无录音句补节奏；另有 `关闭`、`原声` 控制值。
- `随机打字音(…)` / `random(…)`：最多挑 **5 个音效**组成音池，每个生效句按台词行稳定随机选一个播放；池内素材名保持原样，不随语言翻译，逐项改名广播见[更名广播](doc:detail/rename-broadcast)。

变声与预设写法见[指令语法表](../reference/commands.md#sound-global)，参数含义可在编辑器补全释义里直接查看，见[文本联想引擎](doc:detail/text-engine)。

## 常见问题 {#params-troubleshooting}

1. **设置没作用到前面的句子**：`<set>` 只影响设置行之后，如需全局生效要放到剧本靠前位置。
2. **节奏音每句都响**：把 `每几轮播放一次节奏音` 从 1 改为 2 或 3，并核对 `从第几句开始` 不大于周期。
3. **两句话间过快或过慢**：有配音时以录音长度为准，无配音时调 `speech_speed` 与 `asterisk_pause`。
