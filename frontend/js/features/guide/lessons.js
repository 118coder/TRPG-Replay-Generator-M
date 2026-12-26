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
        ['#tlModeSeg [data-tl="pro"]','展开全部轨道','点「全轨道」。配音和音效是可以分开操作的两条轨道。',()=>S.ui.timelineMode==='pro'&&!!$(voice)],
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
    {id:'battle',section:'演出台',title:'把战斗记录排成一段演出',keywords:'跑团 战斗剧本 日志 回合 战棋 战旗 HP 技能 序列帧 镜头 导出',intro:'不算命中率，也不限制谁先动。按自己的记录排好动作，随时回到某一行修改。',
      notes:['到「演出台首页」点「战斗剧本 · 试用」。默认用小白和小黑；在「角色」改血量和站位，在「技能」选效果或导入序列图。','在「排演」点出手人和技能，填伤害、回合和镜头，最后点目标就会记录并播放。负数是回血。','点日志中的某一步，改完点「更新并回放」。同回合可上下移，后续血量会重算。','「放到演出台」只改草稿。选中战棋场景层，在图层属性里点「编辑战斗日志」可以改回合。想加入剧本，选「转到专业模式」并核对行号。','用自己的立牌或序列帧时，请用工程打包带走素材。只拷贝剧本没有图片。']},
    {id:'save',section:'保存',title:'保存模板、应用与另存',keywords:'剧本 工程 覆盖 草稿 更新 插入 副本 保存 退出',intro:'模板可以重复套用，应用才是把演出写回剧本。',notes:['保存模板会保留候场容器；应用到剧本只插入已上场的图层。确认前看清插入行。','从剧本已有演出进入，原位修改选「应用修改到剧本」，需要第二份才选「插入副本」。','练习中点结束练习，能用新名字另存；不保存会回到原处。教程点「返回目录」会放弃本次练习。']},
    {id:'timeline',section:'专业模式',title:'只看选中的一段画面',keywords:'区间 回放 复看 播放 循环 剪辑 入点 出点 X I O',intro:'先圈范围再看效果，不必每次从片头播放。',notes:['选中要看的小节，按 X 设置复看范围。也可以分别按 I 和 O 设置起点和终点。','按 Shift + 空格播放这个范围。它不会裁短视频或改写剧本。','键盘没反应时先退出文字输入或弹窗，再点时间轴。']}
  ];
})(window.MW);
