"""多剧本秒切回归：预取只读且命中缓存、回访免编译、自动保存与回切不丢改动、预取不串写集。"""
import tempfile
from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import start_server, idle

PROJ = 'ep_sw_speed'
MK_SRC = '(tag)=>["# [切集测试 "+tag+"]","<background>:教室",...Array.from({length:44},(_,i)=>`[角色甲]:${tag}专属第${i+1}句台词，用来验证切集正文与时间轴一致性。`)].join("\\n")'


def main():
    with tempfile.TemporaryDirectory() as td:
        proc, url = start_server(td)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True)
                page = browser.new_page(base_url=url, viewport={'width': 1600, 'height': 960})
                page.set_default_timeout(20000)
                errors = []
                net_loads = []
                net_compiles = []

                def on_req(r):
                    if '/api/project/load' in r.url:
                        net_loads.append(r.url)
                    elif '/api/compile' in r.url:
                        net_compiles.append(r.url)

                page.on('pageerror', lambda e: errors.append(str(e)))
                page.on('request', on_req)
                page.add_init_script("localStorage.setItem('mw.tourDone','1');localStorage.setItem('mw.autosave','off')")
                page.goto(url + '?mode=avg', wait_until='domcontentloaded')
                page.wait_for_function('()=>!!(window.MW?.S?.ready && MW.S.doc)')
                if page.locator('#modalRoot.open').count():
                    page.locator('#modalRoot .modal-close').click()
                idle(page, 150)

                # 1. 造 4 个剧本的本地 .emprojects 工程，正文各不相同
                page.evaluate('''async ([proj, mkSrc]) => {
                  const mk = new Function('tag', 'return (' + mkSrc + ')(tag)');
                  MW.S.doc.rgl = mk('EP1B');
                  await MW.compileNow();
                  await MW.saveProject(true, proj);
                  for (const [epName, tag] of [['第二集', 'EP2B'], ['第三集', 'EP3B'], ['第四集', 'EP4B']]) {
                    await MW.addEpisode(epName);
                    MW.S.doc.rgl = mk(tag);
                    await MW.compileNow();
                    await MW.saveProject(true);
                  }
                }''', [PROJ, MK_SRC])
                page.evaluate('''async () => { await MW.setMode('avg'); await MW.AVG.enter(); }''')
                page.wait_for_timeout(400)
                info = page.evaluate('()=>({eps: MW.S.episodes.slice(), cur: MW.currentEpisode(), rows: [...document.querySelectorAll("#avgStudio [data-script]")].map(e=>e.dataset.script), name: MW.S.localBundle?.name})')
                print('工程剧本:', info, flush=True)
                assert info['name'] == PROJ and len(info['eps']) == 4 and info['cur'], info
                cur0 = info['cur']
                others = [e for e in info['rows'] if e and e != cur0][:3]
                assert len(others) == 3, others

                # 2. 等待后台预取把所有剧本 readOnly 拉入缓存
                net_loads.clear()
                page.wait_for_timeout(3200)
                prefetch_reads = [u for u in net_loads if 'readOnly=1' in u]
                print(f'后台预取发出 {len(prefetch_reads)} 次只读拉取（共 4 集）', flush=True)
                assert len(prefetch_reads) >= 2, prefetch_reads

                def click_ep(name, expect_rgl_part=None):
                    page.evaluate('''(name) => {
                      const el = [...document.querySelectorAll('#avgStudio [data-script]')].find(x => x.dataset.script === name);
                      if (!el) throw new Error('找不到剧本行 ' + name);
                      el.click();
                    }''', name)
                    page.wait_for_function('''(name) => MW.currentEpisode() === name && !!MW.S.tl && !MW.S.ui.compileBusy''', arg=name)
                    idle(page, 80)
                    assert page.evaluate('()=>MW.S.mode') in ('avg', 'normal')
                    if expect_rgl_part:
                        assert expect_rgl_part in page.evaluate('()=>MW.S.doc.rgl')

                # 3. 点到其它剧本：正文与模式正确，无残留「正在切换」提示
                for name in others:
                    click_ep(name)
                    assert name in page.evaluate('()=>MW.currentEpisode()')
                    seg_count = page.evaluate('()=>MW.S.tl.segments.length')
                    assert seg_count > 10, seg_count
                busy_left = page.evaluate('''()=>[...document.querySelectorAll('#toastRoot .toast:not(.out)')].map(e=>e.dataset.toastMsg).filter(t=>t&&t.startsWith('正在切换到'))''')
                assert not busy_left, f'切集完成后仍残留「正在切换」提示: {busy_left}'
                print('PASS AVG 树点击切换到其它 3 个剧本：正文时间轴正确，无残留切换提示')

                # 4. 回访已访问过的剧本：不重新 compile，且耗时在百毫秒级
                net_loads.clear()
                net_compiles.clear()
                timings = page.evaluate('''async (names) => {
                  const out = [];
                  for (const name of names) {
                    const t0 = performance.now();
                    const el = [...document.querySelectorAll('#avgStudio [data-script]')].find(x => x.dataset.script === name);
                    el.click();
                    await new Promise(resolve => {
                      const c = () => {
                        if (MW.currentEpisode() === name && MW.S.tl && !MW.S.ui.compileBusy) return resolve();
                        setTimeout(c, 3);
                      };
                      c();
                    });
                    await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
                    out.push(Math.round((performance.now() - t0) * 10) / 10);
                    await new Promise(r => setTimeout(r, 80));
                  }
                  return out;
                }''', [others[0], others[1], others[0], others[2], others[1]])
                page.wait_for_timeout(300)
                assert not net_compiles, f'回访已访问剧本触发了重复编译: {len(net_compiles)}'
                assert not net_loads, f'回访已访问剧本触发了 load 请求: {len(net_loads)}'
                avg_ms = sum(timings) / len(timings)
                print(f'PASS 回访已访问剧本 5 次：0 次 load、0 次编译请求，耗时 {timings} ms（均值 {avg_ms:.0f} ms）')
                assert avg_ms < 300, f'回访平均耗时超标: {timings}'

                # 5. 改词不保存直接切集 -> 自动保存 -> 切回不丢改动（缓存不会拿旧副本）
                target = others[0]
                marker = '改过的台词_持久化校验_98765'
                page.evaluate('''(marker) => {
                  let ln = 0;
                  for (let i = 1; i <= MW.lines().length; i++) {
                    if (MW.parseLine(MW.getLine(i)).type === 'dialog') { ln = i; break; }
                  }
                  MW.setLineText(ln, marker, { label: '测试改词' });
                }''', marker)
                page.wait_for_function('()=>MW.S.ui.dirty === true', timeout=8000)
                edited_cur = page.evaluate('()=>MW.currentEpisode()')
                other_target = next(x for x in info['eps'] if x != edited_cur)
                click_ep(other_target)
                assert page.evaluate('()=>MW.currentEpisode()') == other_target, '未切到目标剧本'
                assert page.evaluate('()=>MW.S.ui.dirty') is False, '切集自动保存后仍标记为未保存'
                click_ep(edited_cur)
                assert marker in page.evaluate('()=>MW.S.doc.rgl'), '切回编辑过的剧本后新改动丢失（读到了缓存旧稿）'
                print('PASS 编辑未保存切集自动落盘、切回后新改动仍在（缓存已按保存失效）')

                # 6. 后台预取不串改服务端保存目标：直接保存当前集，其它集正文不被串写
                save_marker = '当前集防串写校验_24680'
                cur_now = page.evaluate('()=>MW.currentEpisode()')
                other_cur = next(x for x in [others[0], others[1], others[2]] if x != cur_now)
                page.evaluate('''(marker) => {
                  let ln = 0;
                  for (let i = 1; i <= MW.lines().length; i++) {
                    if (MW.parseLine(MW.getLine(i)).type === 'dialog') { ln = i; break; }
                  }
                  MW.setLineText(ln, marker, { label: '防串写测试' });
                }''', save_marker)
                page.evaluate('()=>MW.saveProject(true)')
                page.wait_for_function('()=>!MW.S.ui.saving && MW.S.ui.dirty === false')
                page.wait_for_timeout(1500)
                check_disk = page.evaluate('''async ([cur, other, saveM]) => {
                  const b = MW.S.localBundle;
                  const rCur = await MW.api.load(b.name, cur, true);
                  const rOther = await MW.api.load(b.name, other, true);
                  return { curHas: rCur.doc.rgl.includes(saveM), otherHas: rOther.doc.rgl.includes(saveM) };
                }''', [cur_now, other_cur, save_marker])
                assert check_disk['curHas'] is True and check_disk['otherHas'] is False, check_disk
                print('PASS 后台预取后保存只写入当前剧本，不会串写其它剧本')

                # 7. 普通模式下切换剧本同样正确
                page.evaluate('()=>MW.setMode("normal")')
                page.wait_for_timeout(300)
                page.evaluate('(n)=>window.MWEcho.openScript(n)', others[2])
                page.wait_for_function('(n)=>MW.currentEpisode() === n && MW.S.mode === "normal"', arg=others[2])
                idle(page, 200)
                assert page.evaluate('()=>MW.S.doc.rgl.length') > 50
                print('PASS 普通模式通过 openScript 切集正常且模式保持')

                assert not errors, errors[:5]
                print('ALL PASS 剧本秒切专项全部通过', flush=True)
                browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    main()
