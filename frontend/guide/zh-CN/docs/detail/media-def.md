## 媒体对象是什么 {#media-object}

媒体对象是预先定义好的[素材库](term:media)资源条目，供剧本、角色配置或其他媒体引用。它除了指向一个素材文件，还保存一组参数；个别媒体（例如位置类）甚至不对应任何文件，只由坐标参数构成。

在普通模式左栏「媒体库」按分类进入素材页，用底部新建条创建对象，在右侧属性面板改参数。中栏素材页只负责查看、筛选和选中，双击卡片是试听或预览，不是插入剧本。

![普通模式小窗素材页和属性面板](../../assets/normal/media-1024.png "UI 案例：普通模式 · 小窗素材页与右侧属性（1024×680）")
*UI 案例：普通模式 · 小窗素材页与右侧属性。左侧选分类，中间过滤素材，右侧改属性/拖画布。*

## 六大类与文本形态 {#media-categories}

摸工坊沿用官方的六类媒体定义，普通模式还另外提供「视频」分类用于叠加画面：

| 大类 | 典型子类型 | 是否对应文件 | 详细规则 |
| --- | --- | --- | --- |
| 位置（Pos） | 固定点、自由点、点网格、曲线 | 否，只有坐标参数 | [位置（Pos）](doc:detail/media-pos) |
| 字体（Text） | 字体、描边字体、富文本、血条标签 | 是，字体文件 | [字体（Text）](doc:detail/media-text) |
| 气泡（Bubble） | 气泡、气球、动态气泡、聊天窗 | 底图 + 字体引用 | [气泡（Bubble）](doc:detail/media-bubble) |
| 立绘（Animation） | 立绘、精灵与分层差分 | 是，图像或帧序列 | [立绘（Animation）](doc:detail/media-animation) |
| 背景（Background） | 背景 | 是，或纯色逻辑键 | [背景（Background）](doc:detail/media-background) |
| 音频（Audio） | 音效、背景音乐 | 是，音频文件 | [音频（Audio）](doc:detail/media-audio) |

工程的媒体定义是一组 `名字 = 类型(参数=值, ...)` 文本行，保存和导出时由 Rust 内核统一读写。例如：

```text
正文 = Text(fontfile='@/fonts/main.otf',fontsize=40,color=(0,0,0,255),line_limit=20)
地点泡 = DynamicBubble(filepath='@/bb/frame.png',Main_Text=$正文,pos=(1557,44))
雪夜 = Background(filepath='@/bg/snow.png')
```

`@/` 表示工程内素材相对路径，不要把整机磁盘路径写进媒体定义；单个文件通过系统选择器添加通常是引用原路径，批量新增或拖入会复制到本机素材库，移动原文件会造成素材缺失。

## 引用方式 {#media-references}

| 引用位置 | 写法示例 | 说明 |
| --- | --- | --- |
| 角色表 `Animation` / `Bubble` 列 | 直接填媒体名或 `NA` | 说话时按角色与差分自动取用，详见[角色配置](doc:detail/role-config) |
| 媒体定义参数 | `Main_Text=$正文`、`pos=$自由点1` | 字体、位置类对象常作为参数被嵌套引用 |
| 剧本指令 | `<background>:雪夜`、`<animation>:黑猫_站立` | 完整写法见[指令语法表](../reference/commands.md#core-lines) |
| 剧本声音 | `<BGM>:音乐_雪夜`、`<global:节奏音=雨声>` | 音效写在句尾 `{音效_门}` 里 |
| 移动与常驻 | `<move:自由点1>:位置网格[7,3]`、`<bubble>:地点泡("","旧宅门口")` | 常驻对象不参与自动站位避让 |

## 内置逻辑键 {#builtin-logical-keys}

`black`、`white`、`greenscreen`、`empty`、`none`、`NA` 以及 `bg:`、`bgm:`、`sfx:`、`tone:`、`prop:` 前缀属于内置逻辑键，不指向磁盘文件；预览、试听和出片会走内置纯色或音频生成通道，不会被误拼成不存在的图片路径。`音乐_`、`音效_` 开头的示例素材同理。

## 出问题怎么查 {#media-troubleshooting}

1. **预览提示素材缺失**：先在左栏「找回素材」按路径搜索并替换，只更新当前工作稿，不搬动原文件；再确认工程是否连素材一起打包成[便携工程](term:pack)。
2. **改了名字后剧本没跟上**：重命名时选择广播到引用；若选了「仅改当前定义」，旧名会残留在剧本和角色表里。
3. **删除后画面还在或突然变空**：删除媒体定义通常只删定义，不删磁盘文件；但引用该定义的角色差分和剧本行会失效，先核对引用再删。更多排查见[常见问题与排错](../reference/troubleshooting.md#missing-assets)。
