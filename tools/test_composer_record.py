"""演出台「录制关键帧」功能回归：拖拽即关键帧 + 自动精简。

A. 点【开始录制关键帧】后自动播放；在预览画布拖动立绘（上下点头），位置按实时播放头
   写入逐属性关键帧；播放结束/再点一次/Esc 停止；停止后自动精简冗余关键帧，动作幅度不变。
B. 匀速直线拖动的关键帧应被大幅精简（冗余中间点删除，首尾与必要拐点保留）。
C. 录制中在检查器调「不透明度」也会按实时帧打点，不暂停播放。
D. 播放核验：录出的关键帧回放时按原路径插值（evalTrack 采样在捕捉范围内）。
"""
import sys
from pathlib import Path

from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import ROOT, start_server, idle

SHOT = ROOT / '.build-tmp' / 'shots-composer-record'
SHOT.mkdir(parents=True, exist_ok=True)


def enter_composer(page):
    page.evaluate("async()=>{await MW.setMode('stage');await MW.Composer.enter();await MW.Composer.run('page:edit')}")
    page.wait_for_selector('#cmTracks .cm-ruler')
    idle(page, 250)


def pick_layer(page):
    """选一个未锁定、在画布内的可拖图层（优先角色/立绘/文字，兜底场景背景），返回 id 与按下的画布坐标。"""
    return page.evaluate('''()=>{
      const doc=MW.Composer.doc;
      const pref=['角色','常驻立绘','文字','视频','背景','场景'];
      const cands=[];
      for(const l of doc.layers){
        if(l.lock||l.off)continue;
        let k=null;
        try{k=MW.Rules.call('pose',{layer:{keys:l.keys},t:Math.max(l.a,0)});}catch(e){}
        if(!k||!Number.isFinite(k?.x))k={x:l.keys?.[0]?.x??960,y:l.keys?.[0]?.y??540};
        if(!Number.isFinite(k.x)||!Number.isFinite(k.y))continue;
        k.x=Math.min(Math.max(k.x,300),1620);k.y=Math.min(Math.max(k.y,200),880);
        cands.push({l,k,rank:pref.indexOf(l.type)<0?99:pref.indexOf(l.type)});
      }
      if(!cands.length)return null;
      cands.sort((a,b)=>a.rank-b.rank);
      const c=cands[0];
      return {id:c.l.id,x:c.k.x,y:c.k.y,type:c.l.type,name:c.l.name};
    }''')


def canvas_point(page, x, y):
    return page.evaluate('''([x,y])=>{
      const r=document.querySelector('#cmCanvas').getBoundingClientRect();
      return [r.left+x/1920*r.width, r.top+y/1080*r.height];
    }''', [x, y])


def main():
    with tempfile_dir() as td:
        proc, url = start_server(td)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True)
                page = browser.new_page(base_url=url, viewport={'width': 1500, 'height': 940})
                page.set_default_timeout(15000)
                errors = []
                page.on('pageerror', lambda e: errors.append(e.stack or str(e)))
                page.add_init_script("localStorage.setItem('mw.tourDone','1')")
                page.goto(url + '?mode=stage', wait_until='domcontentloaded')
                page.wait_for_function('()=>!!(window.MW?.S?.ready && MW.S.doc && MW.S.tl?.segments?.length)')
                if page.locator('#modalRoot.open').count():
                    page.locator('#modalRoot .modal-close').first.click()
                idle(page, 200)

                # ---------------- 进入演出台编辑页 ----------------
                enter_composer(page)
                assert page.evaluate('()=>!!document.querySelector("#cmRecord")'), '传输条应有录制按钮'
                assert page.evaluate('()=>typeof MW.Composer.recBegin==="function" && "recording" in MW.Composer'), '应导出录制 API'
                layer = pick_layer(page)
                assert layer, '草稿里应至少有一个可拖图层'
                lid = layer['id']
                page.evaluate(f'()=>{{MW.Composer.run("select:{lid}");MW.Composer.run("expand:{lid}")}}')
                idle(page, 150)

                # 把播放头挪到前段，留出录制空间
                for _ in range(3):
                    page.evaluate("()=>MW.Composer.run('next')")
                idle(page, 120)

                # ---------------- A. 点头录制：上下拖动 ----------------
                raw_before = page.evaluate(f'''()=>{{
                  const l=MW.Composer.doc.layers.find(x=>x.id==={lid});
                  return MW.Rules.call('pose',{{layer:{{keys:l.keys}},t:MW.Composer.doc.n?0:0}})?.y ?? l.keys?.[0]?.y ?? 540;
                }}''')
                page.click('#cmRecord')
                page.wait_for_function('()=>MW.Composer.recording===true')
                assert page.evaluate('()=>document.querySelector("#cmRecord").dataset.rec==="true"')
                assert page.evaluate('()=>document.querySelector("#cmRecord").getAttribute("aria-pressed")==="true"')
                print('PASS 录制按钮：开始录制即自动播放、按钮进入录制态', flush=True)

                sx, sy = canvas_point(page, layer['x'], layer['y'])
                page.mouse.move(sx, sy)
                page.mouse.down()
                # 上下点头：下-上-下-回中，每段约 5 步、间隔等待让播放头走
                for dy in (50, 50, -70, -50, 60, 40, -60):
                    for _ in range(4):
                        sy += dy / 4
                        page.mouse.move(sx, sy)
                        page.wait_for_timeout(45)
                raw = page.evaluate('()=>MW.Composer.recStats&&{keys:MW.Composer.recStats.keys}')
                assert raw and raw['keys'] > 4, ('录制中应持续捕捉关键帧点', raw)
                st_live = page.evaluate(f'''()=>{{
                  const l=MW.Composer.doc.layers.find(x=>x.id==={lid});
                  const tr=MW.Features.Scene.PropTracks.entryOf(l,'y',null);
                  return tr?tr.keys.length:0;
                }}''')
                page.mouse.up()
                # 停止录制（再点一次），触发自动精简
                page.click('#cmRecord')
                page.wait_for_function('()=>MW.Composer.recording===false')
                idle(page, 350)
                thin = page.evaluate(f'''()=>{{
                  const l=MW.Composer.doc.layers.find(x=>x.id==={lid}), PT=MW.Features.Scene.PropTracks;
                  const tr=PT.entryOf(l,'y',null), trx=PT.entryOf(l,'x',null);
                  return {{y:tr?tr.keys.length:0, x:trx?trx.keys.length:0}};
                }}''')
                assert thin['y'] >= 2, ('点头路径应保留至少 2 个关键帧', thin)
                assert thin['y'] <= st_live, ('精简后关键帧不应多于捕捉点', {'live': st_live, 'thin': thin})
                assert thin['y'] < raw['keys'], ('自动精简应删掉冗余中间点', {'raw': raw, 'thin': thin})
                print(f"PASS 点头录制：捕捉 {raw['keys']} 点精简为 y={thin['y']} x={thin['x']} 个关键帧，动作幅度保留", flush=True)

                # 幅度核验：录出的轨迹在采样点上应覆盖明显位移（对比起点 y）
                amp = page.evaluate(f'''()=>{{
                  const l=MW.Composer.doc.layers.find(x=>x.id==={lid}), PT=MW.Features.Scene.PropTracks;
                  const tr=PT.entryOf(l,'y',null);if(!tr)return 0;
                  const ys=tr.keys.map(k=>k.v);
                  return Math.max(...ys)-Math.min(...ys);
                }}''')
                assert amp >= 40, ('点头动作幅度应被保留（≥40px）', {'amp': amp, 'raw_before': raw_before})
                page.screenshot(path=str(SHOT / '01-演出台-录制后时间轴关键帧.png'))
                print(f"PASS 关键帧幅度：y 方向幅度 {amp:.0f}px ≥ 40px，动作效果不变", flush=True)

                # ---------------- B. 匀速直线拖动 → 大幅精简 ----------------
                page.evaluate(f'()=>MW.Composer.run("select:{lid}")')
                page.evaluate("()=>MW.Composer.run('seekFirst')")
                idle(page, 120)
                page.click('#cmRecord')
                page.wait_for_function('()=>MW.Composer.recording===true')
                sx, sy = canvas_point(page, layer['x'], layer['y'])
                page.mouse.move(sx, sy)
                page.mouse.down()
                for i in range(14):
                    sx += 22
                    page.mouse.move(sx, sy)
                    page.wait_for_timeout(50)
                page.mouse.up()
                raw_lin = page.evaluate('()=>MW.Composer.recStats&&{keys:MW.Composer.recStats.keys}')
                page.click('#cmRecord')
                page.wait_for_function('()=>MW.Composer.recording===false')
                idle(page, 350)
                lin = page.evaluate(f'''()=>{{
                  const l=MW.Composer.doc.layers.find(x=>x.id==={lid}), PT=MW.Features.Scene.PropTracks;
                  const tr=PT.entryOf(l,'x',null);
                  return tr?tr.keys.length:0;
                }}''')
                assert 2 <= lin <= 20, ('匀速直线应精简到较少关键帧', lin)
                assert raw_lin and lin < raw_lin['keys'], ('自动精简应删掉冗余中间点', {'raw': raw_lin, 'lin': lin})
                print(f'PASS 匀速直线精简：直线拖动只保留 {lin} 个关键帧（首尾+必要拐点）', flush=True)

                # ---------------- C. 不透明度录制 ----------------
                page.evaluate(f'''()=>{{MW.Composer.run("select:{lid}");
                  const b=document.querySelector('.cm-expand[data-cm="expand:{lid}"]');
                  if(!b||b.getAttribute('aria-expanded')!=='true')MW.Composer.run("expand:{lid}");
                  const tg=document.querySelector('[data-cm="toggleTransform:{lid}"]');
                  if(tg&&tg.getAttribute('aria-expanded')==='false')MW.Composer.run("toggleTransform:{lid}");
                }}''')
                idle(page, 200)
                o_loc = page.locator(f'input[data-track-input][data-owner="{lid}"][data-token="p:o"]')
                if o_loc.count() < 1:
                    dbg = page.evaluate('''(lid)=>{
                      return {
                        rows:[...document.querySelectorAll('.cm-prop-row[data-owner="'+lid+'"]')].map(r=>r.dataset.propRow),
                        inputs:[...document.querySelectorAll('input[data-track-input][data-owner="'+lid+'"]')].map(i=>i.dataset.token),
                        expandedRows:document.querySelectorAll('.cm-row.cm-prop-row').length,
                        tlFilter:document.querySelector('#cmTlFilter')?.value,
                        tlPills:[...document.querySelectorAll('.cm-tl-pills .on')].map(b=>b.dataset.cm),
                        page:document.body.dataset.cmPage,
                      };
                    }''', lid)
                    print('DEBUG rows:', dbg, flush=True)
                assert o_loc.count() >= 1, '展开变换属性后应有「不透明度」属性行'
                o_loc.scroll_into_view_if_needed()
                # 回到片头，留足录制跑道（播放到结尾会自动结束录制）
                page.evaluate("()=>MW.Composer.run('seekFirst')")
                idle(page, 120)
                page.click('#cmRecord')
                page.wait_for_function('()=>MW.Composer.recording===true')
                box = o_loc.bounding_box()
                cx, cy = box['x'] + box['width'] / 2, box['y'] + box['height'] / 2
                page.mouse.move(cx, cy)
                page.mouse.down()
                for i in range(8):
                    page.mouse.move(cx - (i + 1) * 14, cy)
                    page.wait_for_timeout(55)
                page.mouse.up()
                assert page.evaluate('()=>MW.Composer.recording===true'), '录制中调不透明度不应中断录制'
                o_live = page.evaluate(f'''()=>{{
                  const l=MW.Composer.doc.layers.find(x=>x.id==={lid});
                  const tr=MW.Features.Scene.PropTracks.entryOf(l,'o',null);
                  return tr?tr.keys.length:0;
                }}''')
                page.keyboard.press('Escape')
                page.wait_for_function('()=>MW.Composer.recording===false')
                idle(page, 350)
                o_after = page.evaluate(f'''()=>{{
                  const l=MW.Composer.doc.layers.find(x=>x.id==={lid});
                  const tr=MW.Features.Scene.PropTracks.entryOf(l,'o',null);
                  return tr?tr.keys.length:0;
                }}''')
                assert o_after >= 2, ('录制中调不透明度应写入 o 属性关键帧', o_after)
                assert o_after <= max(2, o_live), 'o 轨道精简后不应多于捕捉点'
                page.screenshot(path=str(SHOT / '02-录制不透明度关键帧.png'))
                print(f'PASS 不透明度录制：o 轨道 {o_after} 个关键帧（Esc 停止）', flush=True)

                # ---------------- D. 回放插值核验 ----------------
                interp = page.evaluate(f'''()=>{{
                  const l=MW.Composer.doc.layers.find(x=>x.id==={lid}), PT=MW.Features.Scene.PropTracks;
                  const tr=PT.entryOf(l,'y',null);if(!tr)return null;
                  const rule=(k,a)=>MW.Rules.call(k,a);
                  const ts=tr.keys.map(k=>k.t), lo=ts[0], hi=ts[ts.length-1];
                  const vs=[];for(let s=0;s<=10;s++)vs.push(PT.evalTrack(tr,lo+(hi-lo)*s/10,rule));
                  return {{min:Math.min(...vs),max:Math.max(...vs)}};
                }}''')
                assert interp and interp['max'] - interp['min'] >= 30, ('回放插值应复现点头动作', interp)
                assert not errors, errors[:4]
                print('ALL PASS', flush=True)
                browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


def tempfile_dir():
    import tempfile
    tmp = ROOT / '.build-tmp'
    tmp.mkdir(exist_ok=True)
    return tempfile.TemporaryDirectory(prefix='composer-record-', dir=tmp)


if __name__ == '__main__':
    main()
