/* 内置课程只读：练习用内置角色与音效，不使用用户工程，也不依赖账号或网络。 */
(function (MW) {
  'use strict';
  const {S}=MW, $=s=>document.querySelector(s);
  const pair='[小白]:门开了。\n[小黑]:我去看一眼。';
  const cue='{音效_门;*2}', sound=`[小白]:有人敲门。${cue}{音效_翻页;8}\n[小黑]:等一下。`;
  const voice='#tlLanes [data-lane="voice"] .clip[data-line="1"]';
  const pos='#avgInspector .pos-sec';
  const duet=()=>S.tl?.segments?.some(s=>s.line===1&&['小白','小黑'].every(name=>s.scene?.sprites?.some(p=>p.name===name)));
  const actions=(...steps)=>steps.map(([target,what,tip,done,extra])=>({target,what,tip,done,...extra}));
  const number=(example)=>({example,enter(el){el.select();}});
  const completed=()=>!S.ui.compileBusy&&!S.ui.compileError;
  MW.GuideLessons=[
    {id:'move',mode:'stage',section:'演出台',title:'让小白走到画面中间',keywords:'移动 动作 位置 变换 关键帧 时间轴 x 透明度 特效控件',
      intro:'在现成的双人镜头上补一个位置关键帧。只改小白，小黑留在原地。',
      notes:['演出台首页 → 快速开始 → 双人立绘互动。点时间轴图层名选中人物，不要点背景。','「特效控件」只显示已加的效果。点「位置与透明度」会展开时间轴里的变换，点小三角也能展开。','已有动画时，换帧再改数值会增加一个关键帧。静止的图层先点对应属性旁边的秒表。','如果要带回自己的剧本，在正式工程里点「应用到剧本」，先核对插入点再确认。'],
      script:'<background>:bg_street\n[小白]:走到这里，刚好能看见那扇门。\n[小黑]:我在这儿等你。',line:2,
      steps:actions(
        ['#cmRack [data-cm="hubQuick:duet"]','打开双人镜头','点「双人立绘互动」。练习用的是小白和小黑，不动原工程。',()=>document.body.dataset.cmPage==='edit'&&MW.Composer.doc?.layers.filter(l=>l.type==='角色').length===2],
        ['#cmControls [data-cm="goProps"]','展开位置与透明度','小白已选中。点这里，找到时间轴上真正可以编辑的数值。',()=>!!$('#cmTracks [data-track-input][data-token="p:x"]')],
        ['#cmFrame','把播放头移到第 24 帧','输入 24，按回车。先定时间，再改动作。',()=>MW.Composer.head===24,number('24')],
        ['#cmTracks [data-track-input][data-token="p:x"]','把位置 X 改为 960','输入 960，按回车。960 是这张 1920 宽画布的水平中心。',()=>{
          const l=MW.Composer.layer;
          return l?.type==='角色'&&l.keys.some(k=>k.t===24&&k.x===960)&&MW.SceneEngine.pose(l,24).x===960;
        },number('960')],
        ['#composer [data-cm="seekFirst"]','回到开头','点第一帧，看看起点。再点播放，就能看到这次移动。',()=>MW.Composer.head===0],
        ['#cmPlay','播放这段动作','点播放，看看小白靠近中间。',()=>MW.Composer.head>=24&&$('#cmPlay')?.dataset.play==='true']
      ),success:'第 24 帧有了新的位置关键帧。现在小白会走到中间，小黑仍在右边。'},
    {id:'pair',mode:'pro',section:'写剧本',title:'一句话里放两个角色',keywords:'多人 同框 立绘 同屏 同时 两人 多个角色 一句话里塞更多角色 源码 逗号',
      intro:'在一句对白里，让小白说话，小黑站在旁边。不必再写第二句重复的台词。',
      notes:['在专业模式的剧本栏点「源码」。找到方括号里的说话人，比如 [小白]。','在右方括号之前加英文半角逗号和同伴的名字，改成 [小白,小黑]:门开了。','排在第一位的是说话人，后面的人同框。要加更多人，继续用英文逗号分隔。角色要先在角色表里存在。','如果只看到一个人，确认名字、逗号和括号正确，并检查同伴有没有绑定立绘。'],
      script:pair,line:1,prepare(){MW.Workbench?.reveal('lines');MW.setDockCollapsed(false);MW.Editor.setMode('script');},
      steps:actions(
        ['.dock-tab[data-dock="code"]','打开源码','点「源码」，找到第一行 [小白]:门开了。',()=>S.ui.dock==='code'&&!$('#codeView').hidden],
        ['#codeInput','在小白后面加 ,小黑','把第一行开头改成 [小白,小黑]，中间是英文逗号。其他字不用改。',()=>completed()&&/^\[小白,小黑\]:门开了。/.test(S.doc.rgl)&&duet(),{
          example:',小黑',enter(el){const i=el.value.indexOf(']');if(i>=0)el.setSelectionRange(i,i);},
          fill(el){el.value=el.value.replace(/^[^\n]*/, '[小白,小黑]:门开了。');}
        }],
        ['.dock-tab[data-dock="script"]','回到对白卡片','点「剧本」，看第一句的画面。只有小白说话，两个人都在场。',()=>S.ui.dock==='script'&&duet()]
      ),success:'预览里已经同时有小白和小黑，原来的对白还在。'},
    {id:'audio',mode:'pro',section:'专业模式',title:'只删一段配音，保留对白',keywords:'PR 大节 小节 拆分 语音 音效 删除 不联动 独立 声音 撤销',
      intro:'选中声音小节再删，不要选整句。练习里用内置敲门声代替人声，翻页声是另一段音效。',
      notes:['切换「全轨道」，展开到配音、音效等小节。点大节会选中整句话，删除前先看选中的是哪一轨。','点配音条，确认显示「小节 · 配音」，再按 Delete。只删音效时也一样，点音效轨上的对应片段。','按 Ctrl+Z 撤销。想微调对齐，选声音后按 Alt 加左右方向键。'],
      script:sound,line:1,prepare(){MW.Workbench?.reveal('time');S.ui.timelineMode='normal';MW.Timeline.render();MW.Timeline.setZoom(110);MW.seekFrame(14,{select:false});},
      steps:actions(
        ['#tlModeSeg [data-tl="pro"]','展开全部轨道','点「全轨道」（全部图层）。配音和音效是可以分开操作的两条轨道。',()=>S.ui.timelineMode==='pro'&&!!$(voice)],
        [voice,'只选中配音小节','点高亮的配音条。先看选中范围，不要框选整段。',()=>!!$(voice+'.selected')&&$('#tlSection')?.innerText.includes('配音')],
        [voice+'.selected','按 Delete 删除配音','直接按键盘 Delete。不要点击整句，删除后会检查对白和翻页音效。',()=>completed()&&S.doc.rgl===sound.replace(cue,'')&&!S.tl.audio.some(a=>a.voice)&&S.tl.audio.some(a=>!a.voice),{key:'Delete'}],
        ['#undoBtn','撤销刚才的删除','点撤销，确认配音小节能够回来。',()=>completed()&&S.doc.rgl===sound&&!!$(voice)]
      ),success:'你只删了配音，台词和翻页声没有被删。撤销也把原来的配音带回来了。'},
    {id:'position',mode:'avg',section:'AVG',title:'换一个站位，再恢复原位',keywords:'角色 站位 立绘 远近 近景 缩放 恢复 基准',
      intro:'在《雪夜旧宅》的第一幕，把小白拉近一点，再恢复媒体库里的原位置。',
      notes:['选小白说「门是虚掩的」的卡片。在右侧角色站位面板看当前值与媒体库基准。','点「近」这一排的中右格，人物会放大并偏右。只影响这一句。','想重新摆放可以点「恢复基准」，不用手工记住原始坐标。'],line:8,
      steps:actions(
        [pos+' .pos-cell[data-pos-dist="near"][data-pos-key="cright"]','把小白调到近景中右','点高亮的站位格。看预览里人物放大，右移了一点。',()=>completed()&&MW.lines().some(l=>l.includes('# mw-pos:8')&&l.includes('pos=cright'))&&$(pos+' [data-pos-tune="zoom"]')?.value==='118'],
        [pos+' [data-pos-reset]','恢复媒体库基准','点「恢复基准」。不用自己把坐标一个个改回去。',()=>completed()&&!MW.lines().some(l=>l.includes('# mw-pos:8'))&&$(pos+' [data-pos-tune="zoom"]')?.value==='100']
      ),success:'小白已恢复到原始站位。媒体库和其他台词都没有被改动。'},
    {id:'sample',section:'范例工程',title:'读懂《雪夜旧宅》',keywords:'示范工程 演示工程 内置 例子 打开 练习稿',intro:'用完整范例看对白、立绘、镜头与声音怎样配合。点「自由练习」可打开整份副本。',notes:['开场：先看第 3 行的背景、第 5 行的雪和第 6 行的敲门声，再看第 8 行小白登场。','玄关：第 11 行切换镜头，下一行显示怀表。试着在练习稿里换一句对白，看预览是否保留道具。','书房：第 19 行经过黑场。对比第 29 至 31 行的镜头推进、白闪和旁白。','演出台里另有一份「对碰」动作草稿。它不在剧本中，只有应用或另存练习稿后才会加入。']},
    {id:'effects',section:'演出台',title:'特效控件为什么是空的？',keywords:'效果控件 滤镜 预设 旋转 透明度 位置 参数 空白',intro:'没有添加特效时，这里只显示提示。图层本身的变换在时间轴里。',notes:['先选图层。点「位置与透明度」会定位到变换数值，或者点图层名前的三角。','要加效果，点「浏览效果预设」，按名称或首字母搜索，把预设拖到目标层。小屏幕会先打开右侧抽屉。','切到「特效控件」修改已经添加的参数。纯声音没有画面效果，请到「图层属性」调音量和播放速度。']},
    {id:'layers',section:'演出台',title:'调整图层顺序和组合',keywords:'排序 上移 下移 删除 空对象 解绑 父级 预合成 锁定',intro:'拖左侧名字改前后顺序，拖时间条改出现时间。',notes:['拖图层名到目标层的上方或下方。按住 Shift 连选、Ctrl 加选，也可按 Alt + ↑ / ↓ 一起移动。同一文件夹内排序，锁定图层需先解锁。','空对象只控制变换，删除时子层保留。普通组合要先解散。锁住的成员要先解锁。','找不到图层时，清空筛选框，点「全部」，再检查次要层开关、文件夹和预合成层级。']},
    {id:'battle',section:'战斗剧本',title:'把战斗记录排成一段演出',keywords:'跑团 战斗剧本 日志 回合 战棋 战旗 界面控件 行动槽 敌我阵营 指令栏 HP 技能 序列帧 镜头 导出',intro:'不算命中率，也不限制谁先动。按自己的记录排好动作，随时点画面下方的片段修改。',
      notes:['点「战斗剧本」或按 5，在工程数据库点「新增角色卡」，从媒体库点一张立绘，填 HP、勾技能。试播后按 Ctrl+S 保存，备卡不用新建战斗。','点右上角「新建战斗剧本」，会复制当前卡片。在「战斗剧本与界面编辑」写行动、点行预览。在「界面控件与外观」勾选控件，换图、改字体、拖到合适位置。','点「战斗演出开始」，选角色，点顶视图的空格摆棋。至少放两人，点「进入战斗」，再点棋子画路线或选目标攻击、互动。伤害填负数是回血。','点「说一句」或在记录前插对白。底部片段可以单独回放；同一回合可拖动换序，后续站位和血量会重算。','「放到演出台」只改草稿，选战棋层可再编辑。要接到现有台词后，选底部的原剧本对白，点「转到专业模式」核对行号。','用自己的立牌或序列图时，请导出「便携工程 ZIP」带走素材。只拷贝剧本没有图片。']},
    {id:'save',section:'保存',title:'保存模板、应用与另存',keywords:'剧本 工程 覆盖 草稿 更新 插入 副本 保存 退出',intro:'模板可以重复套用，应用才是把演出写回剧本。',notes:['保存模板会保留候场容器；应用到剧本只插入已上场的图层。确认前看清插入行。','从剧本已有演出进入，原位修改选「应用修改到剧本」，需要第二份才选「插入副本」。','练习中点结束练习，能用新名字另存；不保存会回到原处。教程点「返回目录」会放弃本次练习。']},
    {id:'timeline',section:'专业模式',title:'只看选中的一段画面',keywords:'区间 回放 复看 播放 循环 剪辑 入点 出点 X I O',intro:'先圈范围再看效果，不必每次从片头播放。',notes:['选中要看的小节，按 X 设置复看范围。也可以分别按 I 和 O 设置起点和终点。','按 Shift + 空格播放这个范围。它不会裁短视频或改写剧本。','键盘没反应时先退出文字输入或弹窗，再点时间轴。']},
    {id:'n-audio',mode:'normal',section:'普通模式',title:'分清音效和背景音乐',keywords:'普通模式 音频素材 音效 背景音乐 筛选',intro:'打开音频素材页，用类型筛选找出背景音乐和音效。只改界面筛选，不动剧本。',notes:['在普通模式的左栏点「音频」分类，打开音频素材页。','在「按素材类型筛选」下拉中选择背景音乐，只会保留 BGM 卡片。','再切回「音频」类型，看看音效卡片。筛选只是查看，不会删除素材。'],line:1,
      steps:actions(
        ['#echoNormal [data-open="media-Audio"]','打开音频素材页','在左栏点「音频」分类。',()=>window.MWEcho?.state.active==='media-Audio'],
        ['#enFilter','筛选背景音乐','在类型下拉框选「背景音乐」。',()=>window.MWEcho?.state.filter==='BGM',{example:'BGM',fill(el){el.value='BGM';}}],
        ['#enFilter','切回音效类型','再选「音频」类型，找到音效卡片。',()=>window.MWEcho?.state.filter==='Audio'&&!!document.querySelector('#echoNormal .en-card[title="音效_门"]'),{example:'Audio',fill(el){el.value='Audio';}}]
      ),success:'你已经在普通模式分清背景音乐和音效。筛选只改变列表显示，没有改工程。'},
    {id:'n-audio-use',mode:'normal',section:'普通模式',title:'给音效定义用途',keywords:'普通模式 音频 音效魔术 节奏音 用途',intro:'选中音频卡片，把它的「用途」临时定义为节奏音。',line:1,
      steps:actions(
        ['#echoNormal [data-open="media-Audio"]','打开音频素材页','在左栏点「音频」分类。',()=>window.MWEcho?.state.active==='media-Audio'],
        ['#echoNormal .en-card[title="音效_门"]','选中音效_门','在素材页点「音效_门」这张卡片。',()=>window.MWEcho?.state.sel?.name==='音效_门'],
        ['#enProps [data-audio-magic="mode"]','把用途设为节奏音','在右侧属性面板的用途下拉框选「定义为节奏音」。',()=>window.MWEcho?.state.audioMagic?.['音效_门']?.mode==='beat',{example:'beat',fill(el){el.value='beat';}}]
      ),success:'「音效_门」已被标为节奏音用途。它还没有写进剧本；要生成指令，打开音效魔术师并确认写入。'},
    {id:'layer-filter',mode:'stage',section:'演出台',title:'筛图层、清筛选、不误选',keywords:'演出台 图层 筛选 清除 撤销 行数',intro:'先造几个图层，在筛选框输入找不到的词，再点清除筛选把图层找回来。',line:1,
      prepare:async()=>{const c=MW.Composer;await c.enter();if(document.body.dataset.cmPage!=='edit')await c.run('page:edit');for(const name of ['同组甲','同组乙','其他丙']){await c.run('binContainer:文字');c.layer.name=name;}c.reflow();},
      steps:actions(
        ['#cmTlFilter','筛选一个不存在的名字','在时间轴筛选框里输入「不存在」，观察无匹配提示。',()=>document.querySelector('#cmTlCount')?.textContent==='无匹配'&&!!document.querySelector('#cmTracks [data-cm="clearTlFilter"]'),{example:'不存在',fill(el){el.value='不存在';}}],
        ['#cmTracks [data-cm="clearTlFilter"]','一键清除筛选，找回图层','点无匹配提示里的「清除筛选」，图层会回来，播放头不动。',()=>!document.querySelector('#cmTlFilter').value&&document.querySelectorAll('#cmTracks .cm-layer-row').length>=3]
      ),success:'筛选词清空后，所有图层都回来了。清除筛选只改界面，不会删除、隐藏或移动图层。'},
    {id:'export-preset',mode:'pro',section:'专业模式',title:'导出前选对场景预设',keywords:'导出 预设 PR 精剪 发 B 站 便携工程 SRT',intro:'打开导出面板，依次看 PR 精剪、B 站成片和便携工程；这里只选预设，不启动导出。',line:1,
      notes:['右上角「导出」打开导出面板，不点最终导出。','「进 PR 精剪」是多轨 XML 加 SRT；确认对应选项出现。','再点「发 B 站 / 常规成片」，看输出格式回到 MP4 并带字幕。','最后点「便携工程」，它是标准 .emprojects + 同目录素材 ZIP；解压后直接打开里面的 .emprojects 就能继续编辑。'],steps:actions(
        ['#exportBtn','打开导出面板','点右上角的「导出」按钮。',()=>!!document.querySelector('#modalRoot.open [data-exp-preset="pr"]')],
        ['#modalRoot.open [data-exp-preset="pr"]','选择「进 PR 精剪」','这个预设输出多轨 XML 和 SRT，方便交给 Premiere。',()=>!!document.querySelector('#expXmlSrt')?.checked&&!document.querySelector('#expXmlOpts')?.hidden],
        ['#modalRoot.open [data-exp-preset="bilibili"]','切到「发 B 站 / 常规成片」','还没有导出文件。看清楚 MP4 和字幕选项即可。',()=>document.querySelector('#movieFormat')?.value==='mp4'&&!!document.querySelector('#movieSrt')?.checked],
        ['#modalRoot.open [data-exp-preset="share"]','切到「便携工程」','这个预设整理标准 .emprojects 和同目录素材 ZIP，导出后会自动彩排；这里只选预设，不点开始导出。',()=>!!document.querySelector('#modalRoot.open [data-exp-preset="share"]')?.classList.contains('active')&&!!document.querySelector('#modalRoot.open .export-card[data-fmt="pack"].active')]
      ),success:'你认识了三个导出预设：发 B 站成片、进 PR 精剪和便携工程 ZIP。练习到此结束，没有真正开始导出。'},
    {id:'move-two-keys',mode:'stage',section:'演出台',title:'写两段位置关键帧',keywords:'演出台 关键帧 位置 变换 移动 两段',intro:'在同一角色上先记第 24 帧的位置，再记第 48 帧的位置，做成一段移动。',script:'<background>:bg_street\n[小白]:走到这里，刚好能看见那扇门。\n[小黑]:我在这儿等你。',line:2,
      steps:actions(
        ['#cmRack [data-cm="hubQuick:duet"]','打开双人镜头','点「双人立绘互动」。这是练习副本。',()=>document.body.dataset.cmPage==='edit'&&MW.Composer.doc?.layers.filter(l=>l.type==='角色').length===2],
        ['#cmControls [data-cm="goProps"]','展开位置属性','点「位置与透明度」显示变换数值。',()=>!!$('#cmTracks [data-track-input][data-token="p:x"]')],
        ['#cmFrame','把播放头移到第 24 帧','输入 24 按回车，先定第一个时间点。',()=>MW.Composer.head===24,number('24')],
        ['#cmTracks [data-track-input][data-token="p:x"]','第 24 帧把位置 X 改为 960','输入 960 按回车，记下中间位置。',()=>MW.Composer.layer?.type==='角色'&&MW.Composer.layer.keys.some(k=>k.t===24&&k.x===960),number('960')],
        ['#cmFrame','把播放头移到第 48 帧','输入 48 按回车，先移动时间，再改值。',()=>MW.Composer.head===48,number('48')],
        ['#cmTracks [data-track-input][data-token="p:x"]','第 48 帧把位置 X 改为 1200','输入 1200 按回车，增加第二个移动目标。',()=>{const l=MW.Composer.layer;return l?.type==='角色'&&l.keys.some(k=>k.t===24&&k.x===960)&&l.keys.some(k=>k.t===48&&k.x===1200)&&MW.SceneEngine.pose(l,24).x===960&&MW.SceneEngine.pose(l,48).x===1200;},number('1200')]
      ),success:'同一个角色在第 24 帧和第 48 帧各有一个位置关键帧。播放时它会从原位置走到中间，再走到右侧。'},
    {id:'battle-log',mode:'battle',section:'战斗剧本',title:'记一次战斗行动并回改伤害',keywords:'战斗剧本 日志 战棋 布阵 放置棋子 HP 回改 伤害 目标',intro:'在顶视图摆好小白和小黑，发动技能，再把伤害 25 改成 36。',script:'<background>:bg_street\n[小白]:准备出手。\n[小黑]:来吧。',line:2,
      steps:actions(
        ['#btCreate','为练习新建战斗','平时可在这里直接备卡。这次要记一次攻击，点右上角「新建战斗剧本」。不会改动原工程。',()=>!!$('[data-bt="lineup"]')],
        ['[data-bt="lineup"]','战斗演出开始','点第三个入口，直接试用内置角色卡。',()=>!!$('[data-bt="start"]')],
        ['#btMap [data-bt-cell="B4"]','把小白放在 B4','已经选中小白。点右边顶视图的 B4 格，左边会同步显示立绘。',()=>!!$('#btMap [data-bt-cell="B4"][data-unit="1"]')],
        ['#btMap [data-bt-cell="F2"]','把小黑放在 F2','现在轮到小黑，点 F2 格。摆棋不算移动，也不增加日志。',()=>!!$('#btMap [data-bt-cell="F2"][data-unit="2"]')],
        ['[data-bt="start"]','进入战斗','已经摆好两人。点「进入战斗」，接下来才会记录行动。',()=>!!$('#battleEditor[data-page="play"] #btMap [data-unit="1"]')],
        ['#btMap [data-unit="1"]','选择小白','右边是顶视图。点 B4 的小白，亮格就是能走的第一步。',()=>!!$('#btMap .actor')],
        ['#btMap [data-unit="2"]','选小黑为目标','这次先不移动，直接点 F2 的小黑。',()=>!!$('[data-bt="attack"]')],
        ['[data-bt="attack"]','选择攻击','默认技能是小白持有的弧光斩。',()=>!!$('#btDamage')],
        ['#btDamage','填伤害 25','先填数值，还没有记录。',()=>$('#btDamage')?.value==='25',number('25')],
        ['[data-bt="save"]','发动技能','确认后才会回放，记录显示 HP 75。',()=> $('[data-bt-row="1"]')?.innerText.includes('HP 75')],
        ['[data-bt="row:1"]','点第 1 步回改','点画面下方片段的正文，右边会显示原来的伤害 25。小三角只回放。',()=>$('#btForm')?.innerText.includes('修改行动')],
        ['#btDamage','把伤害改成 36','输入 36，还没有点保存。',()=>document.querySelector('#btDamage')?.value==='36',number('36')],
        ['[data-bt="edit"]','点更新并回放','重算后面的 HP，日志仍只有一步，显示 HP 64。',()=>document.querySelectorAll('[data-bt-row]').length===1&&document.querySelector('[data-bt-row="1"]')?.innerText.includes('HP 64')]
      ),success:'你记录了第一回合并在日志里回改了伤害。HP 自动从 75 重算到 64，没有写进原剧本。'},
    {id:'review-range',mode:'pro',section:'专业模式',title:'用 X 键圈定复看范围',keywords:'专业 范围 复看 X 键 时间轴 Shift+空格',intro:'选一句话，按 X 把它设为临时复看范围，不裁切、不移动片段。',script:'[小白]:门开了。\n[小黑]:我去看一眼。',line:1,
      prepare(){try{MW.S.ui.timelineMode='normal';MW.Timeline.render();}catch{}},
      steps:actions(
        ['#tlLanes [data-lane="main"] .clip[data-line="1"]','选中主轨第 1 句','点时间轴主轨的这句片段，不要点空白处。',()=>!!document.querySelector('#tlLanes [data-lane="main"] .clip.selected[data-line="1"]')],
        ['#tlReview','按 X 设成复看范围','不用鼠标，直接按键盘 X；顶部范围按钮会显示帧数。',()=>document.querySelector('#tlReview')?.hasAttribute('data-range')&&!!document.querySelector('#tlRuler .tl-review-band'),{key:'x'}]
      ),success:'你已经圈出临时复看范围。按 Shift+空格 可以只看这段，Alt+X 清除；原剧本不会被裁掉。'},
    {id:'avg-source',mode:'avg',section:'AVG',title:'在源码里改背景，再回卡片',keywords:'AVG 源码 背景 卡片 切换',intro:'切到 AVG 源码视图，把第 3 行换成旧宅大厅的背景，再回卡片确认。',line:3,
      steps:actions(
        ['#avgBlocks [data-view="text"]','切到源码视图','在 AVG 卡片工具栏点「源码」。',()=>!!document.querySelector('#avgBlocks [data-avg-raw="3"]')],
        ['#avgBlocks [data-avg-raw="3"]','把第 3 行改成旧宅大厅背景','把输入框内容改成 <background>:bg_hall，按回车或点别处提交。',()=>completed()&&MW.getLine(3)?.trim()==='<background>:bg_hall',{example:'<background>:bg_hall',fill(el){el.value='<background>:bg_hall';}}],
        ['#avgBlocks [data-view="card"]','切回卡片视图确认','切回「卡片」，确认第 3 行仍是刚改的背景。',()=>!!document.querySelector('#avgBlocks .avg-blk')&&MW.getLine(3)?.trim()==='<background>:bg_hall']
      ),success:'你在 AVG 源码里改了背景，并安全回到卡片。修改的是练习副本，没有污染原工程。'},

    {id:'layer-order-preview',mode:'normal',section:'普通模式',title:'用图层叠放预览检查遮挡',keywords:'图层 顺序 预览 项目设置 遮挡 Bb Am1 恢复默认',
      intro:'打开项目设置，用上下箭头把对话气泡挪到主角立绘下面，亲眼看清遮挡警告，再一键恢复默认。',
      notes:['左上角项目工具里的齿轮按钮是「项目设置」，管当前工程的画布、帧率和图层顺序。','文本框下方的 16:9 迷你画布和顶→底列表会实时同步，不用手打英文逗号。','点「恢复默认」可以随时回到 BG2,BG1,Am3,Am2,Am1,AmS,Bb,BbS。'],line:1,
      steps:actions(
        ['#echoNormal [data-act="settings"]','打开项目设置','点普通模式左栏项目工具里的齿轮按钮。',()=>!!$('#psZorderPreview')],
        ['#psZorderPreview [data-move="down"][aria-label="Bb 下移"]','把 Bb 下移一层','点 Bb 右侧的 ↓ 箭头，观察左侧迷你画布里 Bb 与 AmS 的前后关系变化。',()=>{const v=$('#psZorder')?.value||'';return v.indexOf('Bb')>=0&&v.indexOf('AmS')>=0&&v.indexOf('Bb')<v.indexOf('AmS');}],
        ['#psZorderPreview [data-move="down"][aria-label="Bb 下移"]','再把 Bb 移到 Am1 下方','再点一次 ↓，现在 Am1 会压住对话气泡，底部也会立刻弹出橙色提醒。',()=>$('#psZorderPreview [data-zpv-notes]')?.innerText.includes('Bb')],
        ['#psZorderPreview [data-zpv-reset]','一键恢复默认顺序','点右上角「恢复默认」，回到安全的默认层序。',()=>$('#psZorder')?.value==='BG2,BG1,Am3,Am2,Am1,AmS,Bb,BbS'],
        ['.en-dlg .attr-foot button[data-close="1"]','关闭项目设置','点「取消」关掉弹窗，不改练习工程。',()=>!$('.en-dlg')]
      ),success:'你已经学会用「图层叠放预览」所见即所得地排查遮挡，再也不用盲猜逗号顺序了。'},

    {id:'script-bgm',mode:'pro',section:'写剧本',title:'给开场换背景和过渡效果',keywords:'背景 切换 过渡 交叉溶解 cross bg_hall 源码',
      intro:'在专业模式源码里把开场背景换成旧宅大厅，并加上 18 帧交叉溶解过渡。',
      script:'<background>:bg_street\n[小白]:外面还在下雪。',line:1,
      prepare(){MW.Workbench?.reveal('lines');MW.setDockCollapsed(false);MW.Editor.setMode('script');},
      steps:actions(
        ['.dock-tab[data-dock="code"]','打开源码','切到「源码」视图，看到第一行的 <background>:bg_street。',()=>S.ui.dock==='code'&&!$('#codeView').hidden],
        ['#codeInput','改成交叉溶解切入旧宅大厅','把第一行改为 <background><cross=18>:bg_hall，保存时始终使用标准英文写法。',()=>completed()&&/^<background><cross=18>:bg_hall/.test(S.doc.rgl),{
          example:'<background><cross=18>:bg_hall',
          fill(el){el.value=el.value.replace(/^[^\n]*/,'<background><cross=18>:bg_hall');}
        }],
        ['.dock-tab[data-dock="script"]','切回剧本卡片','点「剧本」，确认修改没有语法报错且画面已切换。',()=>S.ui.dock==='script'&&completed()]
      ),success:'你已经会用 <background><cross=18>:... 给换场景加上平滑过渡效果。'},

    {id:'media-sprite-filter',mode:'normal',section:'普通模式',title:'查立绘分类与简易精灵筛选',keywords:'立绘 精灵 Sprite 筛选 分类 媒体库 Spine Live2D',
      intro:'打开普通模式的「立绘」分类，认识顶部细分类筛选和底部四类立绘新建入口。',
      notes:['立绘页底部并排提供了「立绘」「简易精灵立绘」「Spine立绘」「Live2D立绘」四个新建入口。','顶部类型下拉可以快速过滤普通立绘、简易精灵立绘、组合立绘和内置动画。','筛选只是临时查看，清空后所有素材都会显示出来。'],line:1,
      steps:actions(
        ['#echoNormal [data-open="media-Animation"]','打开立绘分类','在普通模式左栏「媒体库」里点「立绘」。',()=>window.MWEcho?.state.active==='media-Animation'],
        ['#enFilter','筛出简易精灵立绘','在类型下拉框里选择「简易精灵立绘」（Sprite）。',()=>window.MWEcho?.state.filter==='Sprite',{example:'Sprite',fill(el){el.value='Sprite';}}],
        ['#enFilter','切回全部立绘','把筛选下拉改回「全部」，让所有立绘重新显示。',()=>window.MWEcho?.state.filter==='',{example:'全部',fill(el){el.value='';}}]
      ),success:'你已经熟悉立绘分类和筛选方式；正式工程里还能直接把图片或 Spine/Live2D 文件夹拖进对应入口。'},

    {id:'pro-timeline-marker',mode:'pro',section:'专业模式',title:'在专业时间轴打颜色标记',keywords:'标记 marker M 颜色 时间轴 跳转',
      intro:'选中第 1 句，在时间轴标尺上打一个标记，方便后续卡点、对白审核或跳回修改。',
      script:'[小白]:门开了。\n[小黑]:我去看一眼。',line:1,
      prepare(){MW.Workbench?.reveal('time');S.ui.timelineMode='normal';MW.Timeline.render();},
      steps:actions(
        ['#tlLanes [data-lane="main"] .clip[data-line="1"]','选中主轨第 1 句','点时间轴主轨的这句片段。',()=>!!$('.clip.selected[data-line="1"]')],
        ['#tlMarkBtn','添加一个时间轴标记','点工具栏的标记按钮（平时按 M 也能打）。双击标尺小旗还能改颜色和备注。',()=>Array.isArray(S.doc?.overrides?.markers)&&S.doc.overrides.markers.length>0]
      ),success:'标记已经落到标尺上！平时按 Shift+M / Ctrl+Shift+M 可以在多个标记间快速跳转，双击还能选 6 种颜色。'},

    {id:'stage-fx-browse',mode:'stage',section:'演出台',title:'在演出台搜「震屏」效果预设',keywords:'演出台 效果 预设 震屏 搜索 FX',
      intro:'打开双人立绘互动镜头，从空的「特效控件」直达左侧「效果和预设」树并搜索「震屏」。',
      script:'<background>:bg_street\n[小白]:小心！\n[小黑]:怎么了？',line:2,
      steps:actions(
        ['#cmRack [data-cm="hubQuick:duet"]','打开双人镜头','点「双人立绘互动」进入演出台编辑画面。',()=>document.body.dataset.cmPage==='edit'],
        ['#cmControls [data-cm="goPresets"]','浏览效果预设','「特效控件」默认只显示已加效果。点这里打开左侧「效果和预设」分类树。',()=>!!$('#cmSearch')&&$('#cmSearch').getClientRects().length>0],
        ['#cmSearch','搜索「震屏」','输入震屏（平时也能按 Ctrl+Space 唤起 FX 控制台用拼音首字母 zp 快搜）。',()=>$('#cmSearch')?.value.includes('震屏'),{example:'震屏',fill(el){el.value='震屏';}}]
      ),success:'你已经找到了效果预设库！正式制作时把效果拖到图层上，参数就会出现在右侧「特效控件」里。'},

    {id:'stage-workarea',mode:'stage',section:'演出台',title:'用 B 和 N 圈定演出台工作区',keywords:'演出台 工作区 B N 范围 循环 裁剪',
      intro:'在演出台时间轴上用 B 键定起点、N 键定终点，只反复循环预览最需要打磨的那几十帧。',
      script:'<background>:bg_street\n[小白]:走到这里，刚好能看见那扇门。\n[小黑]:我在这儿等你。',line:2,
      steps:actions(
        ['#cmRack [data-cm="hubQuick:duet"]','打开双人镜头','点「双人立绘互动」进入时间轴。',()=>document.body.dataset.cmPage==='edit'],
        ['#cmFrame','把播放头移到第 12 帧','输入 12 按回车，作为工作区起点。',()=>MW.Composer.head===12,number('12')],
        ['#cmWorkArea','按 B 设置工作区起点','直接按键盘 B，把起点吸到第 12 帧。',()=>MW.Composer.doc?.extra?.workArea?.in===12,{key:'b'}],
        ['#cmFrame','把播放头移到第 48 帧','输入 48 按回车，作为工作区终点。',()=>MW.Composer.head===48,number('48')],
        ['#cmWorkArea','按 N 设置工作区终点','直接按键盘 N（终点按含当前帧计算，存储为下一帧 49），循环播放将只在 12–48 帧间来回看。',()=>MW.Composer.doc?.extra?.workArea?.out===49,{key:'n'}]
      ),success:'工作区已设为 12–48 帧。按 Shift+Home / End 可瞬跳起止点；想真正裁剪总时长，再走顶部「合成 → 裁剪合成到工作区」。'},

    {id:'full-workflow',mode:'pro',section:'全流程实战',title:'全流程实战：15 分钟做出第一支视频',keywords:'全流程 实战 完整 项目 15分钟 普通 专业 AVG 演出台 导出 入门 综合',
      intro:'用一份完整的《雪夜旧宅》练习副本，从检查素材、图层预览、改写剧本、时间轴复看、AVG 站位、演出台关键帧一直走到导出预设核对。全程不碰你的原工程。',
      notes:['这是一节贯穿五大环节的综合练习：普通模式 → 专业模式 → AVG 模式 → 演出台 → 导出面板。','每一步都会高亮真实按钮；输入步骤可以点「填入示例」加快体验，也可以自己动手改。','建议同时翻阅对应专题文档：互动模式、多人同屏、演出台基础、导出成片。'],line:8,
      prepare(){MW.Workbench?.reveal('lines');MW.setDockCollapsed(false);MW.Editor.setMode('script');try{MW.Composer.doc=null;}catch{}},
      steps:actions(
        ['#modeSwitch [data-mode="normal"]','1. 进入普通模式','先认识素材与工程设置。点顶栏「普通」。',()=>S.mode==='normal'],
        ['#echoNormal [data-open="media-Audio"]','2. 打开音频素材页','检查工程里的背景音乐与音效。正式做片时可以直接把音频文件拖进来。',()=>window.MWEcho?.state.active==='media-Audio'],
        ['#echoNormal [data-act="settings"]','3. 打开项目设置','检查分辨率、帧率与实时「图层叠放预览」。',()=>!!$('#psZorderPreview')],
        ['.en-dlg .attr-foot button[data-close="1"]','4. 确认层序并关闭','看到默认底 BG2 → 顶 BbS 安全无遮挡，点「取消」返回。',()=>!$('.en-dlg')],
        ['#modeSwitch [data-mode="pro"]','5. 切到专业模式','点顶栏「专业」，准备改写剧本和看多轨时间轴。',()=>S.mode==='pro'],
        ['.dock-tab[data-dock="code"]','6. 打开源码视图','点「源码」直接编辑 RGL 文本。',()=>S.ui.dock==='code'&&!$('#codeView').hidden],
        ['#codeInput','7. 让小白和小黑同框登场','把带 [小白] 的那一行改成 [小白,小黑]（英文半角逗号）。排第一的说话，同伴半透明同框且不抢口型。',()=>completed()&&/\[小白,小黑/.test(S.doc.rgl),{
          example:'[小白,小黑]',
          fill(el){el.value=el.value.replace(/\[小白(\.[^\]\n]+)?\]/,'[小白,小黑$1]');}
        }],
        ['.dock-tab[data-dock="script"]','8. 切回对白卡片','确认刚才的双人同框没有报错。',()=>S.ui.dock==='script'&&completed()],
        ['#tlModeSeg [data-tl="pro"]','9. 展开全轨道时间轴','点「全轨道」（全部图层轨道），看清配音、音效与画面的独立小节。',()=>S.ui.timelineMode==='pro'],
        ['#tlLanes [data-lane="main"] .clip[data-line="8"]','10. 选中主轨第 8 行小白的台词','点高亮的主轨片段（刚改成双人同框的那一句）。',()=>!!$('.clip.selected[data-line="8"]')],
        ['#tlReview','11. 按 X 设临时复看范围','直接按键盘 X 圈定这段（Shift+空格可只看这段，不会裁短剧本）。',()=>!!$('#tlReview')?.hasAttribute('data-range'),{key:'x'}],
        ['#modeSwitch [data-mode="avg"]','12. 切到 AVG 模式','点顶栏「AVG」，逐句精调表情与角色站位。',()=>S.mode==='avg'],
        [pos+' .pos-cell[data-pos-dist="near"][data-pos-key="cright"]','13. 把小白调到近景中右','点高亮站位格，观察右侧预览里人物放大并向右移动。',()=>completed()&&$(pos+' [data-pos-tune="zoom"]')?.value==='118'],
        ['#modeSwitch [data-mode="stage"]','14. 切到演出台','点顶栏「演出台」，为关键镜头做动画。',()=>S.mode==='stage'],
        ['#cmRack [data-cm="hubQuick:duet"]','15. 打开双人立绘互动镜头','点快速开始里的「双人立绘互动」。',()=>document.body.dataset.cmPage==='edit'],
        ['#cmControls [data-cm="goProps"]','16. 展开位置与透明度','先点开时间轴里的变换数值行。',()=>!!$('#cmTracks [data-track-input][data-token="p:x"]')],
        ['#cmFrame','17. 移到第 24 帧','输入 24 按回车，先定位时间点。',()=>MW.Composer.head===24,number('24')],
        ['#cmTracks [data-track-input][data-token="p:x"]','18. 打下 X = 960 位移关键帧','输入 960 按回车，让小白走到画布水平中心。',()=>MW.Composer.layer?.type==='角色'&&MW.Composer.layer.keys.some(k=>k.t===24&&k.x===960),number('960')],
        ['#modeSwitch [data-mode="pro"]','19. 回到专业模式准备导出','点顶栏「专业」。正式项目里记得先在演出台点「应用到剧本」。',()=>S.mode==='pro'],
        ['#exportBtn','20. 打开导出面板核对预设','点右上角「导出」（本课只核对预设，不启动导出）。',()=>!!$('#modalRoot.open [data-exp-preset="share"]')],
        ['#modalRoot.open [data-exp-preset="share"]','21. 选看「便携工程 ZIP」','以后换电脑或分享给朋友，选这个预设就会自动打包素材并执行彩排核验。',()=>!!$('#modalRoot.open [data-exp-preset="share"]')?.classList.contains('active')]
      ),success:'恭喜走完全流程实战！你已经亲手打通了「素材/图层预览 → 剧本同框 → 时间轴复看 → AVG 站位 → 演出台关键帧 → 导出预设核对」。接下来可以打开任意一节专题手册继续深入！'}

  ];
})(window.MW);
