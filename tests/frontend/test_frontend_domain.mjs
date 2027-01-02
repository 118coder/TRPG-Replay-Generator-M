/* 轻量纯逻辑回归：domain/media-codec、domain/canvas-fit、domain/stage-math。
 * 用法：node tests/frontend/test_frontend_domain.mjs
 * 经典浏览器脚本通过 Node vm + 假 window 加载，不依赖 DOM。
 */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import {installRules} from '../../tools/rules_harness.mjs';

const root = new URL('../../', import.meta.url);
const sandbox = { window: { MW: {} }, console, Blob, URL, AbortController, TextEncoder, TextDecoder, btoa, atob };
sandbox.MW = sandbox.window.MW;
for (const file of [
  'frontend/js/shared/utils.js',
  'frontend/js/shared/rig-pack.js',
  'frontend/js/domain/media-codec.js',
  'frontend/js/domain/font-metrics.js',
  'frontend/js/domain/echo-text.js',
  'frontend/js/domain/recovery.js',
  'frontend/js/domain/canvas-fit.js',
  'frontend/js/domain/stage-math.js',
  'frontend/js/domain/sound-syntax.js',
  'frontend/js/domain/sound-magic.js',
  'frontend/js/domain/command-languages.js',
  'frontend/js/domain/command-docs.js',
  'frontend/js/domain/commands.js',
  'frontend/js/domain/echo-labels.js',
  'frontend/js/domain/show-syntax.js',
]) {
  vm.runInNewContext(readFileSync(new URL(file, root), 'utf8'), sandbox, { filename: file });
}
const MW = sandbox.window.MW;
await installRules(MW);
// vm 里创建的对象/数组原型与宿主不同，deepStrictEqual 前先序列化成同 realm 的普通值。
const plain = (v) => JSON.parse(JSON.stringify(v));
const near = (a, b, eps = 1e-9) => assert.ok(Math.abs(a - b) < eps, `${a} ≉ ${b}`);

let passed = 0;
function ok(name, fn) {
  fn();
  passed++;
  console.log('PASS', name);
}

/* ---------------- shared ---------------- */
ok('shared helpers: clamp / roundTo / finiteNumber / esc / fmtSize / normPath / b64 / fnv1a / RigPack', () => {
  assert.equal(MW.Shared.clamp(5, 0, 3), 3);
  assert.equal(MW.Shared.clamp(-1, 0, 3), 0);
  assert.equal(MW.Shared.roundTo(1.23456, 3), 1.235);
  assert.equal(MW.Shared.finiteNumber('2.5', 0), 2.5);
  assert.equal(MW.Shared.finiteNumber('x', 7), 7);
  assert.equal(MW.Shared.esc('<a b="1">&\''), '&lt;a b=&quot;1&quot;&gt;&amp;&#39;');
  assert.equal(MW.Shared.fmtSize(0), '');
  assert.equal(MW.Shared.fmtSize(2048), '2 KB');
  assert.equal(MW.Shared.fmtSize(2 * 1024 * 1024), '2.0 MB');
  assert.equal(MW.Shared.normPath('a\\b\\C.PNG', true), 'a/b/c.png');
  const raw = new Uint8Array([0, 1, 127, 128, 255]);
  assert.deepEqual(Array.from(MW.Shared.b64ToBytes(MW.Shared.bytesToB64(raw))), Array.from(raw));
  assert.equal(MW.Shared.fnv1a('abc'), 0x1a47e90b);
  assert.equal(MW.Shared.fnv1a('😀', true) !== MW.Shared.fnv1a('😀', false), true);
  assert.equal(MW.Shared.RigPack.normalPath('a/./b/../c\\d.png'), 'a/c/d.png');
  assert.equal(MW.Shared.RigPack.imgStem('Dir\\Hero.WEBP'), 'hero');
  assert.equal(Array.from(MW.Shared.RigPack.crc(new TextEncoder().encode('123456789'))).map((b) => b.toString(16).padStart(2, '0')).join(''), 'cbf43926');
});

/* ---------------- media-codec（薄壳：规则在 Rust media.* op，这里只验证对外行为） ---------------- */
ok('media-codec: mediaArgs values + Rust serializer', () => {
  const C = MW.MediaCodec;
  assert.deepEqual(plain(C.mediaArgs("filepath='a,b.png',pos=(1, 2)", 'Bubble').map((a) => [a.key, a.value])), [['filepath', 'a,b.png'], ['pos', [1, 2]]]);
  assert.equal(C.ser(null), 'None');
  assert.equal(C.ser(false), 'False');
  assert.equal(C.ser(1.23456), '1.235');
  assert.equal(C.ser('$Foo'), 'Foo');
  assert.equal(C.ser('NA'), "'NA'");
  assert.equal(C.ser(['a', 1]), "['a',1]");
  assert.equal(C.ser([1, 2, 3]), '(1,2,3)');
  assert.equal(C.ser([[100, 100]]), '[(100,100)]');
});

ok('media-codec: MEDIA_DEFAULTS lazily mirrors the kernel table', () => {
  const D = MW.MediaCodec.MEDIA_DEFAULTS;
  assert.deepEqual(plain(D.BGM), [['filepath', ''], ['volume', 100], ['loop', true], ['label_color', 'Caribbean']]);
  assert.equal(D.Bubble.length, 16);
  assert.equal(D.Video, undefined);
  assert.ok('Pos' in D && Object.keys(D).length === 17);
});

ok('media-codec: parseMediaText + argRange + patchMediaText roundtrip', () => {
  const C = MW.MediaCodec;
  const text = [
    '# 注释',
    "测试气泡😀 = Bubble(filepath='a,b.png',pos=(10,20),scale=0.5,Main_Text=$文本A)",
    '测试立绘 = Animation(filepath=\'bai-normal\',pos=(100,100),scale=0.5)',
    '点 = FreePos(988,121)',
  ].join('\n');
  const parsed = C.parseMediaText(text);
  assert.equal(parsed.length, 3);
  assert.equal(parsed[0].name, '测试气泡😀');
  assert.equal(parsed[0].type, 'Bubble');
  assert.equal(parsed[0].line, 1);
  assert.equal(parsed[0].args.filepath, 'a,b.png');
  assert.deepEqual(plain(parsed[0].args.pos), [10, 20]);
  assert.equal(parsed[0].args.scale, 0.5);
  assert.equal(parsed[0].args.Main_Text, '$文本A');
  assert.deepEqual(plain(parsed[2].args.pos), [988, 121], 'Pos/FreePos 位置参数收进 pos');

  // UTF-16 偏移：中文/emoji 行上 slice 出来的就是 raw
  const line = text.split('\n')[1];
  const r = C.argRange(line, 'scale');
  assert.equal(line.slice(r.start, r.end), '0.5');
  const r2 = C.argRange(line, 'filepath');
  assert.equal(line.slice(r2.start, r2.end), "'a,b.png'");
  assert.equal(C.argRange(line, 'nope'), null);
  const args = C.mediaArgs('x=1 , 2', 'Background');
  assert.deepEqual(plain(args.map((a) => [a.key, a.raw])), [['x', '1'], ['filepath', '2']], '位置参数按 type_keyword_position 映射');
  assert.deepEqual(plain(C.splitArgs("x='a,b',1", 'Background')), { x: 'a,b', filepath: 1 });

  const patchedPos = C.patchMediaText(text, '测试气泡😀', 'pos', [250, 180]);
  assert.ok(patchedPos);
  const p1 = C.parseMediaText(patchedPos).find((m) => m.name === '测试气泡😀');
  assert.deepEqual(plain(p1.args.pos), [250, 180]);
  assert.equal(p1.args.scale, 0.5);
  assert.equal(p1.args.filepath, 'a,b.png');

  const patchedNew = C.patchMediaText(patchedPos, '测试气泡😀', 'label_color', 'Rose');
  const p2 = C.parseMediaText(patchedNew).find((m) => m.name === '测试气泡😀');
  assert.equal(p2.args.label_color, 'Rose');
  assert.deepEqual(plain(p2.args.pos), [250, 180]);
  assert.equal(C.parseMediaText(patchedNew).find((m) => m.name === '测试立绘').args.filepath, 'bai-normal');

  // Pos/FreePos 只写位置参数；改类型顺手清掉 type='X'
  const patchedPoint = C.patchMediaText(patchedNew, '点', 'pos', [1, 2]);
  assert.ok(patchedPoint.includes('点 = FreePos(1,2)'));
  const typed = C.patchMediaText("泡 = Bubble(filepath='x',type='Bubble')", '泡', 'scale', 2);
  assert.equal(typed, "泡 = Bubble(filepath='x',scale=2)");
  assert.equal(C.patchMediaText("泡 = Bubble(filepath='x')", '泡', null, null, 'DynamicBubble'), "泡 = DynamicBubble(filepath='x')");

  const grouped = C.groupMedia(parsed, {
    Bubble: { editor: 'Bubble' },
    Animation: { editor: 'Animation' },
  });
  assert.equal(grouped.Bubble.length, 1);
  assert.equal(grouped.Animation.length, 1);
  assert.equal(C.patchMediaText(text, '不存在', 'pos', [0, 0]), null);
});

/* ---------------- canvas-fit ---------------- */
ok('canvas-fit: contain + height/anchor modes', () => {
  const F = MW.CanvasFit;
  assert.deepEqual(plain(F.contain(1920, 1080, 1000, 500)), { scale: 1.92, pos: [0, 60] });
  const rounded = F.contain(1920, 1080, 1400, 500);
  assert.equal(rounded.scale, 1.371);
  assert.deepEqual(plain(rounded.pos), [0, 197]);
  assert.deepEqual(plain(F.heightAnchor(1920, 1080, 1000, 1000, 500)), { scale: 0.96, pos: [960, 1020] });
  assert.deepEqual(plain(F.heightAnchor(1920, 1080, 900, 1200, 900)), { scale: 1.2, pos: [960, 1080] });
  assert.equal(F.usesHeightAnchor({ height: 0 }, 'Animation'), true);
  assert.equal(F.usesHeightAnchor({ anchor: 'bottom' }, 'Animation'), true);
  assert.equal(F.usesHeightAnchor({ anchor: 'bottom' }, 'Sprite'), false);
  assert.equal(F.usesHeightAnchor({}, 'Animation'), false);
});

/* ---------------- stage-math ---------------- */
ok('stage-math: easing / grade / lens filter', () => {
  const D = MW.StageDomain;
  assert.equal(D.echoEase('linear', 0.5), 0.5);
  assert.equal(D.echoEase('quadratic', 0.5), 0.25);
  assert.equal(D.echoEase('quadraticR', 0.5), 0.75);
  for (const name of ['sigmoid', 'right', 'left', 'sincurve']) {
    const a = D.echoEase(name, 0), b = D.echoEase(name, 0.5), c = D.echoEase(name, 1);
    assert.ok(Math.abs(a) < 1e-6, name + ' start');
    assert.ok(Math.abs(c - 1) < 1e-6, name + ' end');
    assert.ok(b > 0 && b < 1, name + ' mid');
  }
  assert.equal(D.echoEase('linear', -1), 0);
  assert.equal(D.echoEase('linear', 2), 1);
  assert.equal(D.gradeFilter('noir', null), 'grayscale(1) contrast(1.16) brightness(.92)');
  assert.equal(D.gradeFilter('unknown', null), 'none');
  assert.equal(D.lensFilterString({ lens: {}, grade: 'none' }), 'none');
  assert.equal(
    D.lensFilterString({ lens: { blur: 0.5, mono: 0.5 }, grade: 'noir' }),
    'grayscale(1) contrast(1.16) brightness(.92) blur(5.0px) grayscale(0.50)'
  );
});

ok('stage-math: deterministic blink + silent mouth timing', () => {
  const D = MW.StageDomain;
  assert.equal(D.spriteBlinkTick(1, 3.5, 1.2, 30, 50, 'kp'), 0);
  const vals = [];
  for (let f = 0; f < 600; f++) {
    const v = D.spriteBlinkTick(4, 3.5, 1.2, 30, f, 'kp');
    if (v) vals.push(v);
  }
  assert.ok(vals.length > 0);
  assert.deepEqual(plain([...new Set(vals)].sort((a, b) => a - b)), [1, 2, 3]);
  assert.equal(D.spriteBlinkTick(4, 3.5, 1.2, 30, 100, 'kp'), D.spriteBlinkTick(4, 3.5, 1.2, 30, 100, 'kp'));

  for (let f = 0; f < 120; f++) {
    assert.equal(D.spriteMouthTick(5, { voiceAsset: '' }, 30, f, [0.1, 0.9]), 0);
    assert.equal(D.spriteMouthTick(5, {}, 30, f, [0.1, 0.9]), 0);
    assert.equal(D.spriteMouthTick(5, { voiceAsset: 'a.mp3' }, 30, f, []), 0);
  }
  assert.equal(D.spriteMouthTick(1, { voiceAsset: 'a.mp3' }, 30, 0, [0.9]), 0);
  assert.equal(D.spriteMouthTick(5, { voiceAsset: 'a.mp3' }, 30, 2, [0.1, 0.2, 0.9]), 4);
  const v = D.spriteMouthTick(5, { voiceAsset: 'a.mp3' }, 30, 0, [0.9, 0.1]);
  assert.ok(v >= 0 && v < 5);
  assert.equal(D.mod(-1, 5), 4);
  assert.equal(D.smooth(0.5, 0, 1), 0.5);
  assert.equal(D.num('bad', 12), 12);
});

ok('media clock: editable cue, rate, trim, loop and exhausted audio', () => {
  const {mediaTiming,mediaOffset}=MW.StageDomain;
  const params={in:'1.25',rate:'2',volume:'35',loop:'1',fadeIn:'12',fadeOut:'24'};
  const slot=mediaTiming(params);
  assert.deepEqual(plain(slot),{from:1.25,rate:2,volume:.35,loop:true,loopMode:'loop',muted:false,fadeIn:12,fadeOut:24});
  assert.equal(mediaOffset(slot.from,0,2,slot.loop),1.25);
  assert.equal(mediaOffset(slot.from,.75,2,slot.loop),1.25);
  // 8 秒 PCM 块边界，切入、倍速与循环余数不能在下一块归零。
  assert.equal(mediaOffset(slot.from,8*slot.rate,2,slot.loop),1.5);
  assert.equal(mediaOffset(slot.from,8*slot.rate,2,false),2);
  assert.equal(mediaOffset(2,8,2,true),2);
  assert.equal(mediaOffset(4,8,2,true),2);
  assert.equal(mediaTiming({rate:'9',in:'-1',volume:'0'},slot),slot);
  assert.deepEqual(plain(slot),{from:0,rate:4,volume:0,loop:false,loopMode:'none',muted:false,fadeIn:0,fadeOut:0});
  assert.equal(mediaTiming({}).volume,.8);
});

ok('media clock: preview frames match 48k PCM envelope after cropping', () => {
  const gain=MW.StageDomain.mediaGain;
  for (const [frame,expected] of [[0,0],[6,.4],[12,.8],[216,.8],[228,.4],[240,0]]) {
    assert.equal(gain(.8,frame,240,12,24),expected);
    assert.equal(gain(.8,frame*1600,240*1600,12*1600,24*1600),expected);
  }
  assert.equal(gain(.8,3,undefined,0,5),.8);
});

ok('bgm fade envelope: global / smooth cosine / continuous, no hard cuts', () => {
  const D=MW.StageDomain, F=D.bgmFadeFactor;
  const cue=(mode,start,frames)=>({id:'fx.bgm.fade',kind:'fx',start,frames,params:{mode}});
  assert.equal(F([cue('in',0,30)],0),0);
  near(F([cue('in',0,30)],15),.5);
  assert.equal(F([cue('in',0,30)],30),1);
  assert.equal(F([cue('out',10,20)],5),1);
  assert.equal(F([cue('out',10,20)],10),1);
  near(F([cue('out',10,20)],20),.5);
  assert.equal(F([cue('out',10,20)],30),0);
  assert.equal(F([cue('out',10,20)],35),0);
  assert.equal(F([cue('inout',0,40)],0),0);
  near(F([cue('inout',0,40)],10),.5);
  near(F([cue('inout',0,40)],20),1);
  near(F([cue('inout',0,40)],30),.5);
  assert.equal(F([cue('inout',0,40)],40),0);
  // 多条指令连续叠加：先淡入再淡出再淡入。
  near(F([cue('in',0,10),cue('out',20,10),cue('in',40,10)],15),1);
  near(F([cue('in',0,10),cue('out',20,10),cue('in',40,10)],25),.5);
  near(F([cue('in',0,10),cue('out',20,10),cue('in',40,10)],35),0);
  near(F([cue('in',0,10),cue('out',20,10),cue('in',40,10)],45),.5);
  // 全局作用域：不再按 runStart 过滤；指令之前保持原电平，指令后保持生效。
  near(F([cue('out',0,10)],5),.5);
  assert.equal(F([cue('in',30,30)],15),1);
  assert.equal(F([{...cue('out',0,10),muted:true}],5),1);
  // 余弦曲线在边界处变化率为 0：起点/终点不突变，中途淡入从当前电平平滑上升（不会满音量硬切到 0）。
  const edge=F([cue('out',30,30)],29.999);
  assert.ok(Math.abs(edge-1)<1e-6);
  assert.ok(Math.abs(F([cue('in',30,30)],30)-1)<1e-9);
  assert.equal(F([cue('out',30,30)],30),1);
  assert.ok(Math.abs(F([cue('out',30,30)],30.001)-1)<1e-6);
});

ok('bgm crossfade plan: music1 -> music2 overlaps smoothly when fade directive exists', () => {
  const D=MW.StageDomain;
  const cue=(mode,start,frames)=>({id:'fx.bgm.fade',kind:'fx',start,frames,params:{mode}});
  const runs=[{name:'音乐1',start:0,end:60},{name:'音乐2',start:60,end:120}];
  const plan=D.bgmPlan([cue('out',30,30)],runs);
  const a=plan.tracks[0], b=plan.tracks[1];
  assert.equal(a.name,'音乐1'); assert.equal(b.name,'音乐2');
  // 淡出窗口贴着切换点：旧曲延长到切换点，新曲提前在淡出窗口起点淡入，两首同时可听、平滑过渡。
  assert.equal(a.audioStart,0); assert.equal(a.audioEnd,60);
  // 末段结束点若没有贴边指令，按全局设置用最近指令时长收尾淡出。
  assert.equal(b.audioStart,30); assert.equal(b.audioEnd,150);
  assert.ok(Math.abs(D.bgmTrackGain(b,135)-.5)<1e-9);
  assert.equal(D.bgmTrackGain(b,150),0);
  assert.equal(a.fadeOut.start,30); assert.equal(a.fadeOut.end,60);
  assert.equal(b.fadeIn.start,30); assert.equal(b.fadeIn.end,60);
  assert.equal(D.bgmTrackGain(a,30),1); assert.equal(D.bgmTrackGain(b,30),0);
  assert.ok(Math.abs(D.bgmTrackGain(a,45)-.5)<1e-9);
  assert.ok(Math.abs(D.bgmTrackGain(b,45)-.5)<1e-9);
  assert.ok(D.bgmTrackGain(a,59)<.01 && D.bgmTrackGain(b,59)>.99);
  // 切换点之后旧曲消失、新曲满音量；不会有硬切。
  assert.equal(D.bgmTrackGain(a,60),0); assert.equal(D.bgmTrackGain(b,60),1);
  // 任意 fade 指令存在时，没有贴着切换点的换曲也用最近指令时长自动交叉淡化。
  const auto=D.bgmPlan([cue('in',0,30)],runs);
  const aa=auto.tracks[0], ab=auto.tracks[1];
  assert.equal(aa.audioEnd,90); assert.equal(ab.audioStart,60);
  assert.equal(aa.fadeOut.start,60); assert.equal(aa.fadeOut.end,90);
  assert.equal(ab.fadeIn.start,60); assert.equal(ab.fadeIn.end,90);
  assert.ok(Math.abs(D.bgmTrackGain(aa,75)-.5)<1e-9 && Math.abs(D.bgmTrackGain(ab,75)-.5)<1e-9);
  // 没有 fade 指令时保持原来的直切行为。
  const none=D.bgmPlan([],runs);
  assert.equal(none.tracks[0].audioEnd,60); assert.equal(none.tracks[1].audioStart,60);
  assert.equal(D.bgmTrackGain(none.tracks[0],59),1); assert.equal(D.bgmTrackGain(none.tracks[1],60),1);
});

ok('sound magic: builtin audio blobs and rule parsing', () => {
  const M = MW.SoundMagic;
  const door = MW.builtinAudioURL('sfx:door');
  assert.ok(door.startsWith('blob:'));
  assert.equal(MW.builtinAudioURL('音效_门'), door);
  assert.ok(MW.builtinAudioURL('bgm:snow').startsWith('blob:'));
  assert.equal(MW.builtinAudioURL('音乐_雪夜'), MW.builtinAudioURL('bgm:snow'));
  assert.equal(MW.builtinAudioURL('bgm:unknown'), '');
  const fx = M.parse('# 音效魔术:机器人 强度=80 回声=20');
  assert.equal(fx.name, '机器人'); assert.equal(fx.mix, 80); assert.equal(fx.echo, 20);
  assert.equal(M.parse('# 音效魔术:机械人').name, '机器人');
  const beat = M.parse('# 节奏音:哒哒哒 每几轮播放一次节奏音=3 从第几句开始=2 模式=替换');
  assert.equal(beat.every, 3); assert.equal(beat.first, 2); assert.equal(beat.mode, '替换');
  const legacyBeat = M.parse('# 节奏音:哒哒哒 每=3 首=2 模式=替换');
  assert.equal(legacyBeat.every, 3); assert.equal(legacyBeat.first, 2); assert.equal(legacyBeat.mode, '替换');
  assert.equal(M.hit(beat, 2), true); assert.equal(M.hit(beat, 5), true); assert.equal(M.hit(beat, 4), false);
  const rows = M.plan('<全局:节奏音=哒哒哒 每几轮播放一次节奏音=2 从第几句开始=2 模式=替换>\n[甲]:一\n[甲]:二\n# 节奏音:关闭\n[甲]:三',
    { segments: [2, 3, 5].map((line) => ({ line, dialogue: {}, frames: 10 })) });
  assert.equal(rows.get(3).ordinal, 2);
  assert.equal(rows.get(5).beat.name, '关闭');
  assert.equal(M.generated({ beat, asset: true, builtin: 'sfx:door' }), true);
});

ok('sound magic: TRPG extra voice presets and rhythm beats + 5-language roundtrip', () => {
  const M = MW.SoundMagic, S = MW.SoundSyntax;
  const newPresets = ['古神低语', '幽魂飘渺', '扩音器', '留声机', '教堂圣咏', '电话', '深渊号角', '冰晶回响', '磁带失真', '呢喃低语'];
  const newBeats = ['古钟', '心跳', '羽毛笔', '骰子', '雨滴敲窗', '钟摆滴答', '刀锋出鞘', '老打字机'];
  const fakeCtx = {
    createBuffer(ch, len, sr) {
      const data = Array.from({ length: ch }, () => new Float32Array(len));
      return {
        numberOfChannels: ch, length: len, sampleRate: sr,
        getChannelData: (i) => data[i],
        copyToChannel: (src, i) => data[i].set(src),
      };
    },
  };
  for (const name of newPresets) {
    const r = M.parse(`# 音效魔术:${name}`);
    assert.ok(r && r.name === name, `preset parse failed: ${name}`);
    for (const lang of ['zh-CN', 'zh-TW', 'ja', 'ko', 'en']) {
      const localized = S.translateLine(`<全局:音效魔术=${name}>`, lang);
      const back = S.toChineseLine(localized);
      assert.equal(back, `<全局:音效魔术=${name}>`, `preset ${name} roundtrip failed for ${lang}: ${localized} -> ${back}`);
    }
    const buf = M.render(fakeCtx, { fx: r, beat: M.parse('# 节奏音:古钟'), asset: false, text: '测试古神低语。' }, null, 0, 12000);
    const ch0 = buf.getChannelData(0);
    assert.ok(ch0.some((v) => Math.abs(v) > 1e-4), `preset ${name} rendered silent`);
    assert.ok(ch0.every((v) => Number.isFinite(v) && Math.abs(v) <= 1.0001), `preset ${name} out of range`);
  }
  for (const name of newBeats) {
    const b = M.parse(`# 节奏音:${name}`);
    assert.ok(b && b.name === name, `beat parse failed: ${name}`);
    for (const lang of ['zh-CN', 'zh-TW', 'ja', 'ko', 'en']) {
      const localized = S.translateLine(`<全局:节奏音=${name}>`, lang);
      const back = S.toChineseLine(localized);
      assert.equal(back, `<全局:节奏音=${name}>`, `beat ${name} roundtrip failed for ${lang}: ${localized} -> ${back}`);
    }
    const buf = M.render(fakeCtx, { fx: null, beat: b, asset: false, text: '骰子敲响古钟。' }, null, 0, 24000);
    const ch0 = buf.getChannelData(0);
    assert.ok(ch0.some((v) => Math.abs(v) > 1e-4), `beat ${name} rendered silent`);
  }
  // 教堂圣咏长双反射回声跨分块拼接须零跳变
  const cath = M.parse('# 音效魔术:教堂圣咏');
  const beat = M.parse('# 节奏音:古钟');
  const whole = M.render(fakeCtx, { fx: cath, beat, asset: false, text: '宏大圣殿残响测试句子。' }, null, 0, 48000).getChannelData(0);
  const part = M.render(fakeCtx, { fx: cath, beat, asset: false, text: '宏大圣殿残响测试句子。' }, null, 18000, 12000).getChannelData(0);
  let maxDelta = 0;
  for (let i = 0; i < 12000; i++) maxDelta = Math.max(maxDelta, Math.abs(whole[18000 + i] - part[i]));
  assert.ok(maxDelta < 1e-5, `cathedral echo chunk mismatch: ${maxDelta}`);
});

ok('sound random typing pool: max 5 / deterministic selection / five languages', () => {
  const M = MW.SoundMagic, S = MW.SoundSyntax;
  const line = '# 节奏音:随机打字音(森林语,木鱼,哒哒哒) 每几轮播放一次节奏音=2 从第几句开始=1 模式=叠加';
  const r = M.parse(line);
  assert.ok(r);
  assert.deepEqual(plain(r.pool), ['森林语', '木鱼', '哒哒哒']);
  assert.equal(r.name, '随机打字音(森林语,木鱼,哒哒哒)');
  assert.equal(r.every, 2); assert.equal(r.first, 1); assert.equal(r.mode, '叠加');
  assert.equal(M.format(r), '# 节奏音:随机打字音(森林语,木鱼,哒哒哒) 每几轮播放一次节奏音=2 从第几句开始=1 间距=102 音高=0 音量=62 模式=叠加');
  assert.equal(M.short(r), '随机打字音(森林语,木鱼,哒哒哒) 每几轮播放一次节奏音=2 从第几句开始=1 模式=叠加');
  assert.equal(M.parse('# 节奏音:随机打字音(森林语,木鱼,哒哒哒,风铃,水滴,机械键盘)'), null);
  assert.equal(M.parse('# 节奏音:随机打字音()'), null);
  assert.equal(M.parse('# 节奏音:随机打字音(不存在的声音)'), null);
  assert.equal(M.parse('# 节奏音:随机打字音(关闭,森林语)'), null);
  const rows = M.plan('<全局:节奏音=随机打字音(森林语,木鱼) 每几轮播放一次节奏音=2 从第几句开始=1 模式=叠加>\n[甲]:一\n[甲]:二\n[甲]:三',
    { segments: [2, 3, 4].map((line) => ({ line, dialogue: {}, frames: 10 })) });
  assert.deepEqual(plain(rows.get(2).beat.pool), ['森林语', '木鱼']);
  assert.equal(M.pickPool(['森林语', '木鱼'], '1:1:1:2'), M.pickPool(['森林语', '木鱼'], '1:1:1:2'));
  const picks = new Set(Array.from({ length: 40 }, (_, line) => M.pickPool(['森林语', '木鱼'], `${line}:1:1:2`)));
  assert.equal(picks.size, 2);
  assert.ok([...picks].every((name) => ['森林语', '木鱼'].includes(name)));
  // 每句都响（every=1 first=1）时连续句也应能分散到池里的两个音效。
  const seq = new Set(Array.from({ length: 12 }, (_, i) => M.pickPool(['森林语', '木鱼'], `${i + 2}:${i + 1}:1:1`)));
  assert.equal(seq.size, 2, [...seq].join(','));
  MW.plain = (v) => v;
  MW.dialogueText = (d) => ({ text: d.text || '测试台词' });
  const heard = new Set();
  for (let segLine = 1; segLine <= 40; segLine++) {
    const out = M.arrange({ line: segLine, dialogue: { text: '测试台词' } }, [], { beat: M.parse('# 节奏音:随机打字音(森林语,木鱼)'), fx: null, ordinal: 1 });
    const tr = out.find((t) => t.kind === 'beat');
    assert.ok(tr);
    assert.equal(tr.name, tr.magic.beat.name);
    assert.ok(['森林语', '木鱼'].includes(tr.name));
    heard.add(tr.name);
  }
  assert.equal(heard.size, 2);
  const zh = '<全局:节奏音=随机打字音(森林语,木鱼) 每几轮播放一次节奏音=2 从第几句开始=1 模式=叠加>';
  const expect = {
    'zh-CN': zh,
    'zh-TW': '<全域:節奏音=隨機打字音(森林語,木魚) 每幾輪播放一次節奏音=2 從第幾句開始=1 模式=疊加>',
    ja: '<グローバル:リズム音=ランダムタイプ音(森の言葉,木魚) 何回ごとにリズム音を再生=2 何句目から=1 モード=重ね>',
    ko: '<전역:리듬음=랜덤타자음(숲의말,목어) 몇주기마다리듬음재생=2 몇번째문장부터=1 모드=겹치기>',
    en: '<global:beat=random(forest,woodfish) every=2 first=1 mode=overlay>',
  };
  for (const [lang, want] of Object.entries(expect)) {
    assert.equal(S.translateLine(zh, lang), want, lang + ' 随机打字音显示');
    assert.equal(S.translateLine(want, 'zh-CN'), zh, lang + ' 随机打字音回译');
  }
});

ok('command languages: five mapping modes and bidirectional lookup', () => {
  const C = MW.CommandLanguages;
  assert.deepEqual(plain(C.list), ['zh-CN', 'zh-TW', 'ja', 'ko']);
  assert.deepEqual(plain(Object.keys(C.LANGS)), ['raw', 'zh-CN', 'zh-TW', 'ja', 'ko']);
  assert.equal(C.label('背景', 'zh-CN'), '背景');
  assert.equal(C.label('背景', 'ja'), '背景');
  assert.equal(C.label('背景', 'ko'), '배경');
  assert.equal(C.label('互动', 'zh-TW'), '互動');
  assert.equal(C.label('互动', 'ja'), 'インタラクティブ');
  assert.equal(C.label('互动', 'ko'), '인터랙티브');
  assert.equal(C.reverse('互動', 'zh-TW'), '互动');
  assert.equal(C.reverse('인터랙티브', 'ko'), '互动');
  assert.equal(C.reverse('インタラクティブ', 'ja'), '互动');
  assert.equal(C.reverse('不存在', 'ja'), '不存在');
  for (const [zh, row] of Object.entries(C.LEX)) {
    assert.equal(row.length, 3, zh);
    ['zh-TW', 'ja', 'ko'].forEach((lang, i) => {
      const shown = C.label(zh, lang);
      assert.ok(shown, `${zh} ${lang}`);
      const back = C.reverse(shown, lang);
      assert.ok(back === zh || C.label(back, lang) === shown, `${zh} -> ${shown} -> ${back}`);
    });
  }
});

ok('show syntax: named tuples / body state / action lookup for unified effects', () => {
  MW.S = { perfCatalog: { groups: [{ id: 'flash', name: '瞬时特效' }], effects: [
    { id: 'fx.flash', group: 'flash', tag: 'fx', kind: 'flash', name: '闪白', timing: 'timed', defaultDur: 24,
      macroParams: [{ key: 'color', name: '颜色', type: 'color', default: '#fff8ea' }, { key: 'dur', name: '时长', type: 'int', default: '24' }],
      params: [{ key: 'amount', name: '强度', type: 'float', default: '0.9' }] },
    { id: 'fx.film', group: 'lens', tag: 'fx', kind: 'film', name: '老电影', timing: 'persist', defaultDur: 0,
      macroParams: [{ key: 'amount', name: '强度', type: 'float', default: '0.7' }], params: [] },
    { id: 'fx.clear', group: 'flash', tag: 'fx', kind: 'clear', name: '清除画面效果', timing: 'instant', defaultDur: 1,
      macroParams: [], params: [] },
  ] } };
  const S = MW.ShowSyntax;
  assert.equal(S.effects().length, 12);
  const flash = S.find('fx.flash');
  assert.equal(S.primary(flash).key, 'amount');
  assert.equal(S.timeParam(flash), 'dur');
  // 命名元组：时间=..., 强度=...
  const named = S.parseEntries(flash, 'time=(0,24),amount=(0.9,0.5),color=#ff0000');
  assert.equal(named.error, '');
  assert.deepEqual(plain(named.time.vals), ['0', '24']);
  assert.deepEqual(plain(named.value.vals), ['0.9', '0.5']);
  assert.equal(named.extras.length, 1);
  assert.equal(named.extras[0].key, 'color');
  // 裸元组与旧标签写法不再接受
  assert.ok(S.parseBody(flash, '(0,24),(0.9,0.5),color=#ff0000').error);
  assert.ok(S.parseBody(flash, '(0,24),(0.9,0.5),#ff0000').error);
  const rain = S.find('weather.rain'), prop = S.find('prop.show');
  assert.equal(S.primary(rain).key, 'amount');
  assert.equal(S.parseEntries(rain, 'amount=(0.35,0.35)').error, '');
  const shownProp = S.parseEntries(prop, 'name=怀表,pos=(1268,612)');
  assert.equal(shownProp.error, '');
  assert.equal(S.bodyState(prop, '').stage, 'extra');
  assert.ok(S.composeInfo('<compose>:name=夜雨,time=(0,120),data={}'));
  assert.equal(S.bodyState(flash, '').stage, 'time');
  assert.equal(S.bodyState(flash, 'time=(0,24)').stage, 'value');
  assert.equal(S.bodyState(flash, 'time=(0,24),amount=(0.9,0.9)').stage, 'extra');
  assert.equal(S.bodyState(flash, 'time=(0,24),amount=(0.9,0.9),color=').stage, 'extra_value');
  assert.equal(S.bodyState(flash, 'time=(0,24),amount=(0.9,0.9),color=').key, 'color');
  assert.equal(S.bodyState(S.find('fx.film'), '').stage, 'value');
  assert.equal(S.bodyState(S.find('fx.clear'), '').stage, 'extra');
  assert.equal(S.isTimeKey('time'), true);
  assert.equal(S.isTimeKey('时间'), true);
  assert.equal(S.resolveActionToken('闪白', 'zh-CN').id, 'fx.flash');
  assert.equal(S.resolveActionToken('fx.flash', 'zh-CN').id, 'fx.flash');
  assert.equal(S.displayName(flash, 'zh-CN'), '闪白');
});

ok('echo labels: 16 canonical colors, bilingual lookup, and WCAG-AA contrast >= 4.5:1', () => {
  const L = MW.EchoLabels;
  assert.equal(L.LIST.length, 16);
  assert.equal(L.labelZh('Caribbean'), '加勒比海绿');
  assert.equal(L.resolve('森林绿').key, 'Forest');
  assert.equal(L.resolve('天青').key, 'Cerulean');
  assert.equal(L.options().length, 16);
  const lum = (hex) => {
    const c = hex.replace('#', '');
    const ch = [0, 2, 4].map((i) => {
      const v = parseInt(c.slice(i, i + 2), 16) / 255;
      return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
    });
    return 0.2126 * ch[0] + 0.7152 * ch[1] + 0.0722 * ch[2];
  };
  for (const it of L.LIST) {
    const l1 = Math.max(lum(it.hex), lum(it.ink));
    const l2 = Math.min(lum(it.hex), lum(it.ink));
    const ratio = (l1 + 0.05) / (l2 + 0.05);
    assert.ok(ratio >= 4.5, `${it.key} contrast ${ratio.toFixed(2)} < 4.5`);
  }
});

ok('commands & lifecycle: register, conflict detection, dispatch, and AbortController scope', () => {
  const C = MW.Commands;
  C.clear();
  let hit = 0;
  assert.ok(C.register({ id: 't.open', title: '打开', scope: 'global', keys: ['Ctrl+Shift+L'], run: () => { hit++; } }));
  assert.equal(C.conflicts().length, 0);
  C.register({ id: 't.dup', title: '冲突项', scope: 'pro', keys: ['Mod+Shift+L'], run: () => {} });
  assert.equal(C.conflicts().length, 1);
  let prevented = false, stopped = false;
  const ev = { ctrlKey: true, shiftKey: true, altKey: false, metaKey: false, key: 'l', preventDefault() { prevented = true; }, stopPropagation() { stopped = true; } };
  assert.equal(C.dispatch(ev, 'global'), true);
  assert.equal(hit, 1);
  assert.equal(prevented && stopped, true);
  assert.equal(C.list({ q: '打开' }).length, 1);
  assert.equal(C.formatKey('mod+shift+l'), 'Ctrl+Shift+L');
  C.clear();

  const sc = MW.Lifecycle.createScope();
  assert.equal(sc.aborted, false);
  sc.dispose();
  assert.equal(sc.aborted, true);
});

ok('command docs: 104 static docs non-empty and dynamic context helpers return descriptions', () => {
  const D = MW.CommandDocs;
  const keys = Object.keys(D.COMMAND_DOCS);
  assert.ok(keys.length >= 100, `expected >= 100 docs, got ${keys.length}`);
  for (const k of keys) assert.ok(D.COMMAND_DOCS[k] && D.COMMAND_DOCS[k].desc, `empty doc for ${k}`);
  assert.ok(D.docForItem({ type: 'charactor' }, { label: 'KP', snippet: 'KP' }).desc.includes('KP'));
  assert.ok(D.docForItem({ type: 'at_time' }, { label: '时长=', snippet: 'duration=' }).desc.includes('duration='));
});

/* ---------------- font-metrics + echo-text ---------------- */
function sfntBuffer({ upm = 1000, hheaAsc = 880, hheaDesc = -120, hheaGap = 500, typoAsc = 880, typoDesc = -120, typoGap = 500, winAsc = 1104, winDesc = 308, fsSelection = 0 } = {}) {
  const tables = [];
  const add = (tag, len, write) => {
    const data = new Uint8Array(len);
    const dv = new DataView(data.buffer);
    write(dv);
    tables.push({ tag, data });
  };
  add('head', 54, (dv) => { dv.setUint16(18, upm, false); });
  add('hhea', 36, (dv) => {
    dv.setInt16(4, hheaAsc, false); dv.setInt16(6, hheaDesc, false); dv.setInt16(8, hheaGap, false);
  });
  add('OS/2', 78, (dv) => {
    dv.setUint16(62, fsSelection, false);
    dv.setInt16(68, typoAsc, false); dv.setInt16(70, typoDesc, false); dv.setInt16(72, typoGap, false);
    dv.setUint16(74, winAsc, false); dv.setUint16(76, winDesc, false);
  });
  let offset = 12 + tables.length * 16;
  const total = offset + tables.reduce((n, t) => n + t.data.length, 0);
  const buf = new ArrayBuffer(total);
  const dv = new DataView(buf);
  dv.setUint32(0, 0x00010000, false);
  dv.setUint16(4, tables.length, false);
  tables.forEach((t, i) => {
    const rec = 12 + i * 16;
    for (let j = 0; j < 4; j++) dv.setUint8(rec + j, t.tag.charCodeAt(j));
    dv.setUint32(rec + 8, offset, false);
    dv.setUint32(rec + 12, t.data.length, false);
    new Uint8Array(buf, offset, t.data.length).set(t.data);
    offset += t.data.length;
  });
  return buf;
}

ok('font-metrics: sfnt hhea/OS-2 度量解析，返回 SDL_ttf/FreeType 行基线（不用 win 度量）', () => {
  const F = MW.FontMetrics;
  const m = F.parse(sfntBuffer());
  assert.ok(m, 'parse should succeed');
  near(m.ascent, 0.88); near(m.descent, 0.12); near(m.lineGap, 0.5);
  assert.equal(F.ascentPx(m, 45), 40);   // MainFont 式 hhea 0.88em：向上取整 39.6→40
  assert.equal(F.ascentPx(m, 35), 31);
  assert.equal(F.lineHeightPx(m, 45), 45); // (asc+desc)*size=1em
  // OS/2 USE_TYPO_METRICS(bit7) 时按 typo 度量
  const typo = F.parse(sfntBuffer({ typoAsc: 750, typoDesc: -250, fsSelection: 0x80 }));
  near(typo.ascent, 0.75); near(typo.descent, 0.25);
  assert.equal(F.ascentPx(typo, 40), 30);
  // 损坏/非字体数据回退 null
  assert.equal(F.parse(new ArrayBuffer(0)), null);
  assert.equal(F.parse(new TextEncoder().encode('not a font file').buffer), null);
  assert.equal(F.ascentPx(null, 40), null);
});

ok('echo-text: 回声 Text/RichText 换行（标点避头尾、手动换行 ^/#、字符数而非像素宽）', () => {
  const E = MW.EchoText;
  const chars = (s) => Array.from(s, (ch) => ({ ch, w: 10 }));
  const texts = (lines) => lines.map((l) => l.chars.map((c) => c.ch).join(''));
  assert.deepEqual(plain(texts(E.lines(chars('abcd，ef'), 4, 'plain'))), ['abcd，', 'ef']);
  assert.deepEqual(plain(texts(E.lines(chars('12345!67'), 5, 'plain'))), ['12345!', '67']);
  assert.deepEqual(plain(texts(E.lines(chars('abc（def'), 4, 'plain'))), ['abc', '（def']);
  assert.deepEqual(plain(texts(E.lines(chars('12a[345'), 4, 'plain'))), ['12a', '[345']);
  // RichText 自动换行只按字符数，不做标点避头尾
  assert.deepEqual(plain(texts(E.lines(chars('abcd，ef'), 4, 'rich'))), ['abcd', '，ef']);
  // 手动换行：^ 前缀即使没有 # 也不再折行
  assert.deepEqual(plain(texts(E.lines(chars('abcdef'), 2, 'plain', true))), ['abcdef']);
  assert.deepEqual(plain(texts(E.lines(chars('a\nbcd\ne'), 2, 'plain', true))), ['a', 'bcd', 'e']);
  // 末尾换行保留空行（Echo split('#') 语义）
  assert.deepEqual(plain(texts(E.lines(chars('a\n'), 2, 'plain', true))), ['a', '']);
  // line_limit=0 不折行
  assert.deepEqual(plain(texts(E.lines(chars('abcdef'), 0, 'plain'))), ['abcdef']);
});

/* ---------------- recovery domain ---------------- */
ok('recovery: 工程身份 / 指纹 / UTF-8 大小 / 恢复副本名', () => {
  const R = MW.RecoveryDomain;
  const originA = R.projectKey({title:'雪夜古宅',source:{kind:'rgpj',path:'E:\\项目\\回声\\雪夜.rgpj',episode:'第一幕'}});
  const originB = R.projectKey({title:'另一个标题',source:{kind:'rgpj',path:'e:/项目/回声/雪夜.rgpj/',episode:'第一幕'}});
  assert.equal(originA, originB);
  assert.ok(originA.startsWith('origin:'));
  assert.match(R.projectKey({title:'本地工程',episode:'第二集'}), /^local:本地工程\n第二集$/);
  assert.equal(R.fingerprint('一样的内容'), R.fingerprint('一样的内容'));
  assert.notEqual(R.fingerprint('一样的内容'), R.fingerprint('一样的内亲'));
  assert.equal(R.utf8Length('A中😀'), 1 + 3 + 4);
  assert.equal(R.utf8Length('a\nb\n'), 4);
  assert.equal(R.lineCount('a\nb\nc'), 3);
  assert.equal(R.lineCount(''), 0);
  const fixed = new Date(2026, 11, 28, 14, 32, 0);
  const p2 = (n) => String(n).padStart(2, '0');
  const stamp = String(fixed.getFullYear()).slice(-2) + p2(fixed.getMonth() + 1) + p2(fixed.getDate()) + '-' + p2(fixed.getHours()) + p2(fixed.getMinutes());
  const name = R.copyName('一个很长很长的工程名/带非法字符:*?"<>|', fixed.getTime());
  assert.ok(name.endsWith(' · 恢复 ' + stamp), name);
  assert.ok(Array.from(name).length <= 64, Array.from(name).length);
  assert.ok(!/[\\/:*?"<>|]/.test(name), name);
});

ok('recovery: 损坏记录判无效，旧/新字段都能被识别而不崩溃', () => {
  const R = MW.RecoveryDomain;
  assert.equal(R.validDoc(null), false);
  assert.equal(R.validDoc({meta:{},rgl:42}), false);
  assert.equal(R.validDoc({meta:{name:'ok'},rgl:''}), true);
  const base = {id:'r1',key:'local:x\n',at:1000,doc:{meta:{name:'x'},rgl:'abc'}};
  assert.equal(R.validMeta(base), true);
  assert.equal(R.validMeta({id:'m1',key:'local:x\n',at:1000}), true);
  assert.equal(R.validRecord({id:'m1',key:'local:x\n',at:1000}), false);
  assert.equal(R.validRecord(base), true);
  assert.equal(R.validRecord({...base,id:''}), false);
  assert.equal(R.validRecord({...base,at:NaN}), false);
  assert.equal(R.validRecord({...base,doc:{meta:{}}}), false);
  assert.equal(R.validRecord(null), false);
});

ok('recovery: 分时保留、项目上限、字节上限与全局上限', () => {
  const R = MW.RecoveryDomain;
  const now = 2_000_000_000_000;
  const min = 60_000, hour = 60 * min;
  const one = (id, key, at, size = 100) => ({id,key,at,size,doc:{meta:{name:key},rgl:'x'}});
  const rows = [];
  for (let i = 0; i < 30; i++) rows.push(one('a' + i, 'local:a\n', now - i * 10 * min, 100));
  const p = R.retentionPlan(rows);
  assert.ok(p.keep.length <= R.LIMITS.perProjectMax, p.keep.length);
  for (let i = 0; i < R.LIMITS.recentKeep; i++) assert.ok(p.keep.some((x) => x.id === 'a' + i), '最近 8 个必须保留');
  assert.equal(p.keep.length + p.remove.length, rows.length);
  assert.ok(p.totalBytes <= R.LIMITS.perProjectBytes);

  const perBytes = R.retentionPlan(rows.slice(0, 6), {perProjectBytes: 250, minPerProject: 2});
  assert.equal(perBytes.keep.length, 2, '字节上限下至少保留最近 2 个');
  assert.deepEqual(plain(perBytes.keep.map((x) => x.id)), ['a0', 'a1']);

  const multi = [
    ...Array.from({length: 4}, (_, i) => one('x' + i, 'local:x\n', now - i * min, 100)),
    ...Array.from({length: 4}, (_, i) => one('y' + i, 'local:y\n', now - i * min, 100)),
  ];
  const global = R.retentionPlan(multi, {globalBytes: 400, perProjectBytes: 1000});
  assert.ok(global.totalBytes <= 400, global.totalBytes);
  assert.ok(global.keep.filter((x) => x.key === 'local:x\n').length >= 2);
  assert.ok(global.keep.filter((x) => x.key === 'local:y\n').length >= 2);
  assert.ok(global.keep.some((x) => x.id === 'x0') && global.keep.some((x) => x.id === 'y0'), '最新记录优先保留');
});

ok('recovery: 时间/类型/体积文案统一', () => {
  const R = MW.RecoveryDomain;
  const now = new Date(2026, 11, 28, 14, 32, 0).getTime();
  assert.equal(R.formatAge(now - 20_000, now), '刚刚');
  assert.equal(R.formatAge(now - 5 * 60_000, now), '5 分钟前');
  assert.equal(R.formatAge(now - 2 * 3600_000, now), '2 小时前');
  assert.equal(R.kindLabel('manual'), '手动保存');
  assert.equal(R.kindLabel('before-delete'), '删除前留存');
  assert.equal(R.kindLabel('before-overwrite'), '覆盖前留存');
  assert.equal(R.kindLabel('whatever'), '安全快照');
  assert.equal(R.formatBytes(512), '512 B');
  assert.equal(R.formatBytes(1536), '1.5 KB');
  assert.equal(R.formatBytes(2 * 1024 * 1024), '2.0 MB');
});
ok('recovery pack: 单文件格式、内容校验、版本拒绝与安全文件名', () => {
  const R = MW.RecoveryDomain;
  const record = {id:'r1',key:'local:x\n',title:'雪夜旧宅',episode:'第一集',at:1000,capturedAt:900,kind:'manual',time:12,
    doc:{meta:{name:'雪夜旧宅',describe:'x'},rgl:'a\nb\n# marker'}};
  const pkg = R.makePackage(record, {exportedAt: new Date(2026,11,28,6,30).getTime(), appVersion:'0.2.0'});
  assert.equal(pkg.format, R.PACKAGE_FORMAT);
  assert.equal(pkg.version, R.PACKAGE_VERSION);
  assert.equal(pkg.appVersion, '0.2.0');
  assert.equal(pkg.snapshot.at, 900);
  assert.equal(pkg.snapshot.kind, 'manual');
  assert.equal(pkg.snapshot.lines, 3);
  assert.equal(pkg.checksum, R.snapshotDigest(pkg.snapshot));
  const text = JSON.stringify(pkg, null, 2);
  const parsed = R.parsePackage(text);
  assert.equal(parsed.snapshot.title, '雪夜旧宅');
  assert.equal(parsed.snapshot.episode, '第一集');
  assert.equal(parsed.snapshot.doc.rgl, record.doc.rgl);
  assert.equal(parsed.checksum, pkg.checksum);

  const tampered = JSON.parse(text);
  tampered.snapshot.title = '被改过的工程';
  assert.throws(() => R.parsePackage(JSON.stringify(tampered)), /校验不一致/);
  const noDoc = JSON.parse(text); noDoc.snapshot.doc = null; noDoc.checksum = R.snapshotDigest(noDoc.snapshot);
  assert.throws(() => R.parsePackage(JSON.stringify(noDoc)), /缺少完整/);
  const future = JSON.parse(text); future.version = 2;
  assert.throws(() => R.parsePackage(JSON.stringify(future)), /版本暂不支持/);
  assert.throws(() => R.parsePackage('{}'), /不是摸工坊恢复包/);
  assert.throws(() => R.parsePackage('{bad'), /不是可读/);
  assert.throws(() => R.makePackage({id:'x',key:'k',at:1,title:'x'}, {}), /不完整/);

  const fixed = new Date(2026, 11, 28, 6, 30, 0);
  const name = R.packageName('雪夜/旧宅:*?<>|', '第一集', fixed.getTime());
  const stamp = String(fixed.getFullYear()).slice(-2) + String(fixed.getMonth()+1).padStart(2,'0') + String(fixed.getDate()).padStart(2,'0') + '-' + String(fixed.getHours()).padStart(2,'0') + String(fixed.getMinutes()).padStart(2,'0');
  assert.ok(name.endsWith('-恢复' + stamp + '.mwrecovery'), name);
  assert.ok(!/[\\/:*?"<>|]/.test(name), name);
  assert.ok(Array.from(name).length <= 112, Array.from(name).length);
});

console.log(`
${passed} passes`);
