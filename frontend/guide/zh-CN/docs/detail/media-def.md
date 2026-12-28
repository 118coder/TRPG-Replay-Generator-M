## 媒体对象是什么 {#media-object}

媒体对象就是提前在[素材库](term:media)里建好的一条条资源记录，供剧本、角色表或其他媒体调用。它除了记着素材文件在哪，还顺手存好位置、缩放、字号、音量这些参数；有些媒体（比如位置类）甚至压根没有文件，光存几个坐标。

在普通模式左栏「媒体库」点分类进去，点底部的「新建」按钮建对象，在右边属性面板里改参数。中间素材页只负责浏览、筛选和选中，双击卡片是试听/预览，不会插进剧本。

![普通模式小窗素材页和属性面板](../../assets/normal/media-1024.png "UI 案例：普通模式 · 小窗素材页与右侧属性（1024×680）")
*UI 案例：普通模式 · 小窗素材页与右侧属性。左边选分类，中间筛素材，右边改属性或拖画布。*

## 媒体定义的六大类 {#media-categories}

媒体定义分成六大类，普通模式另外还多了「视频」一类用来叠加短片：

| 大类 | 常见子类型 | 要不要素材文件 | 详细说明 |
| --- | --- | --- | --- |
| 位置（Pos） | 固定点、自由点、点网格、曲线 | 不用，只有坐标 | [位置（Pos）](doc:detail/media-pos) |
| 字体（Text） | 字体、描边字体、富文本、血条标签 | 要字体文件 | [字体（Text）](doc:detail/media-text) |
| 气泡（Bubble） | 气泡、气球、动态气泡、聊天窗 | 底图 + 引用字体 | [气泡（Bubble）](doc:detail/media-bubble) |
| 立绘（Animation） | 立绘、精灵与分层差分 | 要图片或帧序列 | [立绘（Animation）](doc:detail/media-animation) |
| 背景（Background） | 背景 | 要图片，或填纯色关键字 | [背景（Background）](doc:detail/media-background) |
| 音频（Audio） | 音效、背景音乐 | 要音频文件 | [音频（Audio）](doc:detail/media-audio) |

工程里的媒体定义其实就是一组 `名字 = 类型(参数=值, ...)` 的纯文本，保存和导出时会统一读写。长得像这样：

```text
正文 = Text(fontfile='@/fonts/main.otf',fontsize=40,color=(0,0,0,255),line_limit=20)
地点泡 = DynamicBubble(filepath='@/bb/frame.png',Main_Text=$正文,pos=(1557,44))
雪夜 = Background(filepath='@/bg/snow.png')
```

里面的 `@/` 代表工程内部的相对路径，别把你电脑的盘符绝对路径硬写进去。单个导入一般直接引用原路径，批量新增或拖入才会复制到本机素材库——要是把被引用的原文件挪走了，就会报缺失素材。

## 平时怎么引用 {#media-references}

| 用在哪 | 写法示例 | 说明 |
| --- | --- | --- |
| 角色表 `Animation` / `Bubble` 列 | 直接写媒体名或 `NA` | 说话时自动取用，详见[角色配置](doc:detail/role-config) |
| 媒体自己的参数里 | `Main_Text=$正文`、`pos=$自由点1` | 字体和位置经常被别的媒体套用 |
| 剧本指令 | `<background>:雪夜`、`<animation>:黑猫_站立` | 完整写法见[指令语法表](../reference/commands.md#core-lines) |
| 剧本声音 | `<BGM>:音乐_雪夜`、`<global:节奏音=雨声>` | 句尾音效写在 `{音效_门}` 里 |
| 移动和常驻 | `<move:自由点1>:位置网格[7,3]`、`<bubble>:地点泡("","旧宅门口")` | 常驻对象不会自己让位 |

## 内置占位关键字 {#builtin-logical-keys}

`black`、`white`、`greenscreen`、`empty`、`none`、`NA`，还有 `prop:`、`bg:`、`bgm:`、`sfx:`、`tone:` 开头的名字，都是软件自带的占位名，不对应硬盘里的文件。预览、试听和导出时会自动生成对应的纯色或音频，不会被误当成缺图片。`音乐_`、`音效_` 开头的示例素材也是这样。

## 出问题怎么办 {#media-troubleshooting}

1. **预览报缺素材**：去左栏「找回素材」搜一下重新指认（只改当前工程里的路径，不会搬动你的文件）。换电脑记得打包成[便携工程](term:pack)。
2. **改了名字但剧本没跟着变**：改名时要选同步广播到引用；要是选了「仅改当前定义」，旧名字就会留在剧本和角色表里。
3. **删完画面没了或者报错**：删媒体定义一般不会删硬盘文件，不过用到它的角色差分和剧本行会找不到东西，删之前先核对一下。更多排错看[常见问题与排错](../reference/troubleshooting.md#missing-assets)。
