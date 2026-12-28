## 可变参数怎么起作用 {#params-basics}

`<set:键>:值` 用来改当前剧本的默认设置。写在某一行之后，它就会一直管着后面的句子，直到你再改一次；它只影响这一集剧本，不会串到别集去。提前设好默认值，就不用每句台词都重复写切换效果了。

![普通模式剧本与设置指令](../../assets/normal/overview-1280.png "UI 案例：普通模式 · 主工作台（1280×720）")
*UI 案例：普通模式 · 主工作台。写一句 `<set:...>` 改默认效果和节奏，预览立刻就能看到变化。*

## 常见默认值速查 {#params-defaults}

| 分类 | 参数名 | 默认值 | 说明 |
| --- | --- | --- | --- |
| 默认切换效果 | `am_method_default` / `bb_method_default` / `bg_method_default` | `replace=0` | 立绘、气泡、背景没单写效果时用它 |
| 默认文字效果 | `tx_method_default` | `all=0` | 台词文字怎么出现 |
| 默认时长 | `am_dur_default` / `bb_dur_default` / `bg_dur_default` | 10 帧 | 没写帧数时的默认切换时长 |
| 默认文字时长 | `tx_dur_default` | 5 帧 | 逐字、逐行显示的节奏 |
| 台词节奏 | `speech_speed` / `asterisk_pause` | 220 字/分钟 / 20 帧 | 没配音时按多少字每分钟算，以及每句停多少帧 |
| 非发言角色 | `secondary_alpha` / `secondary_brightness` | 60% / 100% | 同框但不说话的人透明度与亮度 |
| 效果管谁 | `inline_method_apply` | `both` | 可选 `animation`、`bubble`、`both`、`none` |
| 缓动曲线 | `formula` | `linear` | 见下文 7 种曲线 |
| 停用条件 | `method_protocol` | `identical` | 可选 `identical`、`charactor`、`subtype`、`none`，避免同一人连说一直闪 |

比如写 `<set:am_method_default>:<cross=30>` 就是把立绘默认改成 30 帧交叉溶解；写 `<set:secondary_alpha>:75` 就能让旁边没说话的人更清楚一点。

## 一句话显示多久怎么算 {#params-duration}

如果这句带了星标语音或星标音效，时长就听星标的；没带的话，就按字数和语速来算。假设字数是 `N`、语速是 `k`（字/分钟）、句间停顿是 `g`（帧）、帧率是 `f`（帧/秒），持续帧数 `t` 就是：

```text
t = 60 * f * N / k + g
```

算字数时会自动剔掉标签和行首 `#`，保留空格，结果向下取整；有星标则向上取整，并且最短不会小于 `2 * max(am_dur, bb_dur) + 1`，免得入场动画还没播完就切到下一句了。`speech_speed` 和 `asterisk_pause` 都得填正整数。

## 动画曲线与效果作用对象 {#params-curve-target}

`formula` 有 7 种曲线可选：`linear`（匀速直线）、`quadratic`（先慢后快）、`quadraticR`（先快后慢）、`sigmoid`（正 S 形，两头慢中间快）、`right`（右 S 形）、`left`（左 S 形）、`sincurve`（正弦曲线）。匀速直线首尾会有点生硬，S 形过渡通常更顺滑。

`inline_method_apply` 决定你写在对白 `[小白]<cross=20>:` 里的切换效果给谁用：默认 `both`（立绘和气泡一起用），也可以只给 `animation`（立绘）或只给 `bubble`（气泡）。

## 节奏音与随机音效池 {#params-named-sound}

声音指令全都用带参数名的写法，简中、繁中、英语、日语、韩语可以互相切换显示：

```text
<global:beat=森林语 every=3 first=3 gap=120 volume=62 mode=replace>
<全局:节奏音=随机打字音(雨声,雨声2,雨声3) 每几轮播放一次节奏音=2 从第几句开始=1 模式=叠加>
```

- **`每几轮播放一次节奏音`**（`every`，1–999）：隔几句响一次；写 `1` 就是每句都响。
- **`从第几句开始`**（`first`，1–`every`）：每一轮里从第几句开始响；不写的话默认跟周期一样。旧简写 `每`、`首` 还能读出来，会自动转成完整写法显示。
- **`模式`**（`mode`）：`替换`只播节奏音并把原录音静音，`叠加`留着原录音一起播，`空白`只给没录音的句子补节奏；另外还有 `关闭` 和 `原声`。
- **`随机打字音(…)` / `random(…)`**：最多放 **5 个音效**进去，每句会稳定地随机挑一个播；里面的素材名不会跟着语言被翻译，改名同步详见[更名广播](doc:detail/rename-broadcast)。

变声和预设写法看[指令语法表](../reference/commands.md#sound-global)；拿不准参数意思时，按 `Tab` 补全菜单下面会直接给你解释，见[文本联想引擎](doc:detail/text-engine)。

## 常见问题 {#params-troubleshooting}

1. **改了设置，前面的句子没变**：`<set>` 只从这一行往后生效，想整集都管用就放在剧本开头。
2. **节奏音怎么每句都响**：把 `每几轮播放一次节奏音` 从 1 改成 2 或 3，再确认 `从第几句开始` 没大于它。
3. **两句话切换太快或太慢**：有录音就跟录音走；没录音的话，调 `speech_speed` 和 `asterisk_pause` 就行。
