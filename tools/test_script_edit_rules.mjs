import assert from 'node:assert/strict';import {installRules} from './rules_harness.mjs';
const MW={};await installRules(MW);const plain=v=>JSON.parse(JSON.stringify(v));const call=(op,args)=>plain(MW.Rules.call(op,args));
// 与 crates/kernel/src/script_edit.rs 的单测同一批场景：插入/删除/移动/替换、edits 不一致退回对齐、重复对白冲突、refs、标记重写、显式 map。
const run=(old,next,extra={})=>call('script.edit',{old,next,...extra});
let r=run('A\nB\nC','A\nX\nY\nB\nC',{edits:[{op:'insert',at:1,lines:['X','Y']}]});
assert.deepEqual(r.map,[1,4,5]);assert.equal(r.editsMismatch,false);assert.equal(r.text,'A\nX\nY\nB\nC');assert.equal(r.overrides,null);assert.equal(r.refs,null);
assert.deepEqual(run('A\nB\nC','A\nC',{edits:[{op:'delete',from:1,to:1}]}).map,[1,0,2]);
assert.deepEqual(run('A\nB\nC','B\nA\nC',{edits:[{op:'move',from:0,to:1}]}).map,[2,1,3]);
assert.deepEqual(run('A\nB\nC\nD','A\nZ\nD',{edits:[{op:'replace',from:1,to:2,lines:['Z']}]}).map,[1,2,0,3]);
assert.deepEqual(run('A\nB\nC','A\nB\nX\nY\nC',{edits:[{op:'replace',from:1,to:1,lines:['B','X','Y']}]}).map,[1,2,5]);
// 多段改动按顺序作用于当前数组：先删再插。
assert.deepEqual(run('A\nB\nC','X\nA\nC',{edits:[{op:'delete',from:1,to:1},{op:'insert',at:0,lines:['X']}]}).map,[2,0,3]);
// 纯内容对齐：前缀/后缀 + 同行改字按位保留。
assert.deepEqual(run('A\nB\nC','X\nA\nB\nC').map,[2,3,4]);
assert.deepEqual(run('A\nB\nC','A\nX\nC').map,[1,2,3]);
assert.deepEqual(run('A\nB\nC','B\nC\nA').map,[3,1,2]);
// edits 与 next 不一致：editsMismatch=true 并退回内容对齐。
r=run('A\nB\nC','A\nB',{edits:[{op:'insert',at:0,lines:['Q']}]});
assert.equal(r.editsMismatch,true);assert.deepEqual(r.map,[1,2,0]);
assert.equal(run('A\nB\nC','A\nB',{edits:[{op:'delete',from:1,to:9}]}).editsMismatch,true);
assert.equal(run('A\nB\nC','A\nB',{edits:[{op:'nope'}]}).editsMismatch,true);
r=run('A\nB\nC','A\nB',{map:[1,2]});
assert.equal(r.editsMismatch,true);assert.deepEqual(r.map,[1,2,0]);
// 重复对白：只有 oldDialog 为 true 且覆盖非空时才暂存为冲突；有 edits 时不再猜。
const dup={old:'[A]:一\n[B]:二\n[A]:一',next:'[A]:一\n[B]:二',overrides:{lines:{1:{id:'x',duration:5},2:{duration:7},3:{fade:{frames:3}}},global:{masterVolume:0.5}}};
r=call('script.edit',dup);
assert.equal(r.conflictsAdded,0);assert.deepEqual(r.overrides.lines,{1:{id:'x',duration:5},2:{duration:7}});assert.deepEqual(r.overrides.global,{masterVolume:0.5});assert.deepEqual(r.overrides.lineConflicts,[]);
r=call('script.edit',{...dup,oldDialog:[true,true,true]});
assert.equal(r.conflictsAdded,2);assert.deepEqual(r.overrides.lines,{2:{duration:7}});
assert.deepEqual(r.overrides.lineConflicts,[{id:'x',sourceLine:1,raw:'[A]:一',overrideData:{id:'x',duration:5}},{id:'',sourceLine:3,raw:'[A]:一',overrideData:{id:'',fade:{frames:3,id:''}}}]);
r=call('script.edit',{...dup,oldDialog:[true,true,true],edits:[{op:'delete',from:2,to:2}]});
assert.equal(r.conflictsAdded,0);assert.deepEqual(r.overrides.lines,{1:{id:'x',duration:5},2:{duration:7}});
// refs 跟着行走，重复副本不猜；同一新行后者覆盖前者。
assert.deepEqual(run('A\nB\nA','A\nB',{refs:[[1,'r1'],[2,'r2'],[3,'r3']]}).refs,[[2,'r2']]);
assert.deepEqual(run('A\nB\nA','A\nB',{refs:[[1,'r1'],[2,'r2'],[3,'r3']],edits:[{op:'delete',from:2,to:2}]}).refs,[[1,'r1'],[2,'r2']]);
assert.deepEqual(run('A','B',{refs:[[1,{}]]}).refs,[[1,{}]]);
assert.deepEqual(run('A','A',{map:[0],refs:[[1,0]]}).refs,[]);
assert.deepEqual(run('A\nB','A',{map:[1,1],refs:[[1,'a'],[2,'b']]}).refs,[[1,'b']]);
// 标记行：目标是对白就改编号，不是对白整行置空；没传 marks 不重写。
r=run('[A]:一\n# mw-pos:1\n[B]:二','[X]:零\n[A]:一\n# mw-pos:1\n[B]:二',{marks:true,nextDialog:[false,true,false,false]});
assert.equal(r.text,'[X]:零\n[A]:一\n# mw-pos:2\n[B]:二');
r=run('[A]:一\n# 机位:1\n[B]:二','<wait>:5\n[B]:二\n# 机位:1',{marks:true,nextDialog:[false,true,false]});
assert.equal(r.text,'<wait>:5\n[B]:二\n');
assert.equal(run('[A]:一\n# 机位:1\n[B]:二','<wait>:5\n[B]:二\n# 机位:1',{nextDialog:[false,true,false]}).text,'<wait>:5\n[B]:二\n# 机位:1');
// 显式 map 优先于内容对齐；非整数键原样保留。
// 内容对齐会给 A→2、B→1；显式 map 说 A→1、B→2，以 map 为准；指到不存在/为 0 的行丢弃。
assert.deepEqual(run('A\nB\nC','B\nA').map,[2,1,0]);
r=run('A\nB\nC','B\nA',{map:[1,2,0],overrides:{lines:{1:{duration:1},2:{duration:2},abc:{duration:3}}},refs:[[1,'a'],[2,'b'],[3,'c']]});
assert.deepEqual(r.map,[1,2,0]);assert.equal(r.editsMismatch,false);
assert.deepEqual(r.overrides.lines,{1:{duration:1},2:{duration:2},abc:{duration:3}});assert.deepEqual(r.refs,[[1,'a'],[2,'b']]);
assert.deepEqual(run('A\nB','A\nB',{map:[3,2],refs:[[1,'a'],[2,'b']]}).refs,[[2,'b']]);
// 旧=新：全部映射到自身。
r=run('A\n\nB','A\n\nB',{overrides:{lines:{3:{duration:1}}},refs:[[2,'blank']]});
assert.deepEqual(r.map,[1,2,3]);assert.deepEqual(r.overrides.lines,{3:{duration:1}});assert.deepEqual(r.refs,[[2,'blank']]);assert.equal(r.text,'A\n\nB');
// 入参校验与 op 分发。
assert.throws(()=>call('script.edit',{next:''}),/缺少 old/);
assert.throws(()=>call('script.edit',{old:''}),/缺少 next/);
assert.throws(()=>call('script.other',{}),/不支持/);
console.log('PASS script.edit: align, edits (insert/delete/move/replace), mismatch fallback, dialog conflicts, refs, mw-pos marks, explicit map');
