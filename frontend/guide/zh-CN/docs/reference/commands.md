## 怎么读这张表 {#commands-overview}

四种模式共用同一份 [RGL 剧本](term:rgl)，因此只有一套指令语法；「所属模式」表示最常用的编辑入口，不是其他模式不能执行。工程保存和导出写**内部规范写法**；「中文显示写法」只是视图，可在顶部「中文指令」中切换并复制使用。

![专业模式中的指令与时间轴](../../assets/pro/overview-1280.png "UI 案例：专业模式 · 剧本/源码与时间轴同屏；指令写在剧本，时间轴消费同一行（1280×720）")

*UI 案例：专业模式 · 上方剧本和下方时间轴来自同一份指令；点击「中文指令」只改变显示。*

> 必须使用英文半角 `< > : , = ( )` 与花括号/方括号；中文标点只用于正文。表内 `/` 表示可选值，不是命令的一部分。旧 `<fx>/<camera>/<particle>` 扩展标签和旧裸元组已移除，升级自旧工程时先看文末迁移提示。

## 核心行与常用指令 {#core-lines}

| 指令名 | 内部规范写法 | 中文显示写法 | 参数与取值 | 示例 | 所属模式 |
| --- | --- | --- | --- | --- | --- |
| 对话（对白） {#dialogue} | `[角色(透明度).差分,...]<方法[=帧]>:正文<文字方法[=帧]>{音效[;延迟/;*星标]}` | `[小白.笑]<交叉溶解=3>:你好<逐字=2>{音效_门;5}` | 最多 10 人；括号内为 0–100 透明度；角色切换方法有 replace、delay、cross、black、white、push、cover；文字方法有 all、w2w、l2l、run；首项说话，其余同框 | `[小白,小黑]:门开了。{音效_门;5}` | 多模式（普通/专业/AVG/演出台） |
| 背景 {#background} | `<background>[<方法[=帧]>]:背景名` | `<背景><交叉溶解=24>:雪夜` | 背景媒体名，或 `black`、`white`；方法同对白；`@bg 背景名` 是快捷写法 | `<背景><交叉溶解=24>:雪夜` | 多模式 |
| 常驻立绘 {#animation} | `<animation>[<方法[=帧]>]:立绘名/NA` | `<立绘><交叉溶解=10>:黑猫_站立` | AmS1–AmS8 最多 8 槽；`NA` 清空；方法可选 replace、delay、cross、black、white、push、cover、slidefade、fade、slide 等 | `<立绘><交叉溶解=10>:小黑_站立` | 多模式 |
| 气泡/聊天窗 {#bubble} | `<bubble>[<方法[=帧]>]:气泡名("标题","正文"[,<逐字方法>])/NA` | `<气泡>:地点气泡("","旧宅门口",<逐字=1>)` | BbS1–BbS8；标题和正文用双引号；`NA` 清空；正文支持 `[b][i][u][x][fg:#hex][bg:#hex][fs:N]`，`#` 换行 | `<气泡>:地点气泡("","旧宅门口",<逐字=1>)` | 多模式 |
| 背景音乐 {#bgm} | `<BGM>:曲目名/stop` | `<背景音乐>:音乐_雪夜` 或 `<背景音乐>:停止播放` | 工程 BGM 媒体名；`stop` 停止；淡入淡出由统一特效 `fx.bgm.fade` 控制 | `<背景音乐>:音乐_雪夜` | 多模式 |
| 设置 {#set} | `<set:键>:值` | `<设置:默认背景切换>:<交叉溶解=30>` | 值可为方法、数字、枚举或文本；常用键 speech_speed、asterisk_pause、formula、dialog_mode、mirror_left/right、weaken_type、seat_system | `<设置:语速>:220` | 多模式 |
| 等待 {#wait} | `<wait>:帧` | `<等待>:30` | 非负整数帧；只在剧情/演出需要时使用 | `<等待>:30` | 多模式 |
| 移动对象 {#move} | `<move:对象>:位置` | `<移动:KP立绘位置>:位置网格[7,3]` | 位置可为名称、`名称[r,c]`、`(x,y)`、`[x,y]`、`a ± b` | `<移动:小白>:1200,540` | 多模式 |
| 角色表 {#table} | `<table:角色.差分.列名>:值` | `<角色表:张安翔.Header>:标题` | 目标角色/差分/列必须存在；值按列类型解析 | `<角色表:小白.Mood>:平静` | 多模式 |
| 清空聊天窗 {#clear} | `<clear>:聊天窗` | `<清空聊天窗>:聊天窗` | 清空指定聊天显示，不删除历史文本 | `<清空聊天窗>:聊天窗` | 多模式 |
| 血量 {#hitpoint} | `<hitpoint>:(角色,上限,起点,终点)` | `<血量>:(小白,10,10,7)` | 末项可为负数；用于状态显示 | `<血量>:(小白,10,10,7)` | 多模式 |
| 骰子 {#dice} | `<dice>:(名,面数,目标/NA,出目)` | `<骰子>:(侦查,100,50,75)` | 可逗号连写多枚；出目必须合法 | `<骰子>:(侦查,100,50,75)` | 多模式 |
| 互动 {#interactive} | `<interactive:turn>:on/off`；`<interactive:turn:settings>:参数`；`<interactive:settings>:single/double` | `<互动:双人交替>:开`；`<互动:双人交替:设置>:首位站位=左,弱化=变暗` | 支持双人至十人交替、主角/退场/翻转、同场席位、镜像；`weaken=dim/opacity/blur/exit/none`，rate 0–100，dur/back/down/in_dur/out_dur/dist 按目录；镜像 `flip=1/0/toggle` | `<互动:双人交替:设置>:首位站位=左,弱化=变暗,弱化速度=65` | 多模式（AVG/演出台有面板） |
| 全局音效魔术 {#global-soundmagic} | `<global:soundmagic=名 mix=90 pitch=0 echo=8 count=5>` | `<全局:音效魔术=机器人 强度=90 音高=0 回声=8 句数=5>` | 强度 0–100、音高 -12–12、回声 0–90、句数 0–99999；台词头可写 `<音效魔术=...>` | `<全局:音效魔术=机器人 强度=90 音高=0 回声=8 句数=5>` | 多模式（普通音频属性/音效魔术师） |
| 全局节奏音 {#global-beat} | `<global:beat=名 every=3 first=3 gap=120 volume=62 mode=replace>` | `<全局:节奏音=森林语 每几轮播放一次节奏音=3 从第几句开始=3 模式=替换>` | every 1–999、first 1–every、gap 45–380、音量 0–100、音高 -12–12；mode 为 replace 替换、overlay 叠加、keep 空白；另有原声/关闭控制值 | `<全局:节奏音=森林语 每几轮播放一次节奏音=3 从第几句开始=3 模式=替换>` | 多模式 |
| 音效预设 {#soundpreset} | `<soundpreset:名=预设 beat=节奏音 ...>` | `<音效预设:…>` | 字段按所选变声/节奏/调音预设；具体参数由音效魔术师生成，保持默认对象不翻译 | `<soundpreset:机器人=robot beat=forest>` | 多模式 |
| 定时 {#at} | `<at>:time=(开始,结束),track=N` 或 `<at>:duration=帧` | `<定时>:时间=(30,70),轨道=1` 或 `<定时>:时长=30` | 非负帧，结束 ≥ 开始；time 与 duration 至少一项；段外相对上一条占时，段内相对演出段；track 0 主线、1+ 并行；旧 `hold=` 已移除 | `<定时>:时间=(30,70),轨道=1` | 多模式（时间轴常用） |
| 演出段 {#perf} | `<perf>:start,name=名称,loop=1,click=wait,mustwatch=0`；`<perf>:end`；`<perf>:stop[,name=名]` | `<演出段>:开始演出,名称=雨夜,后台循环=开,结束后=等待点击,强制必看=否`；`<演出段>:演出结束` | loop 0/1；click auto/wait；mustwatch 0/1；stop 不写 name 表示全停 | `<演出段>:开始演出,名称=雨夜,后台循环=开` | 多模式 |
| 统一特效 {#fx} | `<fx:动作编号[=目标]>:时间=(开始,结束),主数值=(起,止),键=值` | `<特效:闪白>:时间=(0,24),强度=(0.9,0.9),颜色=#fff8ea` | timed 动作写 `time=`；persist 动作直接写数值；instant 无范围；主数值两端相同为恒定、不同为插值；动作/字段以效果目录为准；旧扩展标签已移除 | `<特效:推近>:时间=(0,45),倍率=(1.3,1.3),缓动=平滑` | 多模式（演出台效果库可生成） |
| 演出模板 {#compose} | `<compose>:name=名称,time=(0,总帧),data={JSON}` | `<演出模板>:名称=夜雨,时间=(0,120),数据={"版本":2,"帧率":30,"图层":[]}` | name 非空；time 起点 0、终点 1–144000；data 为版本 1/2 的合法 JSON，图层 ≤256，整行 ≤2MB | `<演出模板>:名称=夜雨,时间=(0,120),数据={}` | 演出台（其他模式可读/改源码） |
| AVG 分段 {#avg-fragment} | `# mw-fragment [标题]` | `<AVG分段>[:标题]` | 独立一行的元数据注释；不是播放指令，标题可省 | `# mw-fragment 重逢` | AVG（其他模式可读源码） |

## 常用特效动作参数 {#fx-actions}

| 分类 / 动作 | 规范写法示例 | 中文显示/参数提示 | 所属模式 |
| --- | --- | --- | --- |
| 闪白/闪光 {#fx-flash} | `<fx:fx.flash>:time=(0,24),amount=(0.9,0.9),color=#fff8ea` | `<特效:闪白>:时间=(0,24),强度=(0.9,0.9),颜色=#fff8ea`；强度通常 0–1 范围 | 多模式 |
| 震屏 {#fx-shake} | `<fx:fx.shake=background>:time=(0,24),strength=(16,16),dir=xy` | `<特效:震屏=背景>:时间=(0,24),力度=(16,16),方向=乱抖`；strength 1–40，dir=xy/x/y；省略目标则整屏 | 多模式 |
| 镜头推进 / 聚焦 {#fx-camera} | `<fx:camera.push>:time=(0,45),amount=(1.3,1.3),ease=inout`；`<fx:camera.focus>:time=(0,30),target=小白` | `<特效:推近>:时间=(0,45),倍率=(1.3,1.3),缓动=平滑`；倍率 1–3；平滑/缓出/缓入/线性/突变按目录 | 多模式 |
| 雪雨雾尘 {#fx-weather} | `<fx:particle.snow_m>:time=(0,120),amount=(80,40),layer=front,area=full`；`<fx:weather.rain>:amount=(0.35,0.35)`；`<fx:particle.stop>:` | `<特效:中雪>:时间=(0,120),数量=(80,40),图层=立绘前面,范围=整个画面`；`<特效:下雨>:强度=(0.35,0.35)`；`<特效:停止粒子>:`；layer=front/back，area=full/top/bottom/center | 多模式 |
| 立绘动作 {#fx-act} | `<fx:act.jump>:time=(0,24),strength=(1,1),target=小白`；`<fx:act.emo>:time=(0,60),target=小白,emo=sweat` | `<特效:跳动>:时间=(0,24),力度=(1,1),对象=小白`；`<特效:情绪符号>:时间=(0,60),对象=小白,符号=汗滴`；strength 0.2–3，emo=sweat/anger/heart/surprise/question/exclaim/zzz | 多模式 |
| 幕布 / 转场 / 道具 {#fx-curtain} | `<fx:curtain.close>:time=(0,24),mode=full`；`<fx:trans.iris>:time=(0,30)`；`<fx:prop.show>:name=怀表,pos=(1268,612)`；`<fx:fx.clear>:` | `<特效:幕布合上>:时间=(0,24),方式=淡入淡出`；`<特效:圆形>:时间=(0,30)`；`<特效:显示道具>:名称=怀表,位置=(1268,612)`；`<特效:清除画面效果>:`；mode=full/bars/side/frame/eye；fx.clear 只清滤镜，不动镜头/幕布 | 多模式 |
| 标题字 / 画中画 {#fx-text-video} | `<fx:text.title>:time=(0,90),size=(72,72),text=你好,align=center,anim=fade`；`<fx:video.insert>:time=(0,150),src=@/video/a.mp4,scale=(0.4,0.4),loop=1` | `<特效:标题>:时间=(0,90),字号=(72,72),文字=你好,对齐=居中,出现方式=淡入`；`<特效:画中画>:时间=(0,150),视频文件=@/video/a.mp4,大小=(0.4,0.4),循环=从头循环`；anim=fade/typewriter/pop/slide/shake/wave/flash；video loop=0/1/2，rate 0.25–4，volume 0–100 | 多模式 |
| 背景音乐淡入淡出 {#fx-bgm-fade} | `<fx:fx.bgm.fade>:time=(0,45),mode=out` | `<特效:背景音乐淡入淡出>:时间=(0,45),方式=淡出`；mode=in/out/inout；用余弦缓动 | 多模式 |

## 音效魔术与节奏音 {#sound-global}

音效魔术使用 `<global:soundmagic=名 mix=… pitch=… echo=… count=…>`，节奏音使用 `<global:beat=名 every=… first=… gap=… volume=… mode=…>`，中文显示分别是 `<全局:音效魔术=…>`、`<全局:节奏音=…>`。预置名称（机器人、森林语等）有内置别名，但用户自定义预设/素材名不翻译。它们由普通模式的音频属性/音效魔术师、专业模式的演出声音检查器或 AVG 检查器写入；不要手工拼不存在的参数。

## AVG / 时间轴元数据 {#avg-metadata}

这些是保存编辑意图的注释行，不参与台本播放：`# mw-fragment 标题` 是[AVG 片段](term:fragment)；`# mw-pos:行号 dist=near pos=cright` 是[角色站位](term:position)；`# mw-dialog:{...}` 保存对话框设计覆盖；`# mw-track:N mute=… lock=…` 保存轨道显示设置。普通和专业模式可在源码看到并保留它们；AVG 面板改动时自动维护，不需要手写。

## 所属模式一览 {#mode-matrix}

| 编辑入口 | 最常用语法 | 说明 |
| --- | --- | --- |
| 普通模式 | 角色对白、`{音效}`、`<background>`、`<animation>`、`<BGM>`、`<set>`、声音指令 | 文本/角色表为主，Tab 补全会生成规范写法 |
| 专业模式 | 所有核心行 + `<at>`、`<fx:…>`、`<perf>` 的时间排期 | 时间轴裁剪/拖放生成或更新对应行；句级演出参数直接写回 |
| AVG | `# mw-fragment`、`# mw-pos`、`# mw-dialog`、卡片生成的核心行 | 卡片和源码是同一份文本的不同视图 |
| 演出台 | `<compose>` 的模板 JSON、效果库动作、战斗场景层额外 `battleLog` | 图层、关键帧、镜头在模板内，应用到剧本才写原行 |

## 旧版迁移提醒 {#legacy-removed}

旧 `<定时>:30`、`hold=`、旧 `<演出模板>:名称|时间|{JSON}`、旧 `<互动>:mode=…`、旧 `<特效>` 扩展标签和旧裸元组在演示版已移除；保存旧工程前先读[迁移与常见问题](troubleshooting.md#troubleshooting)。指令的完整中/繁/日/韩词表维护在源码语言表，不在本手册里重复维护。
