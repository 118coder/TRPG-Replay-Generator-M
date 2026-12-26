"""Isolated browser regression. Never reads a real project or a physical microphone."""
import io
import json
import os
from pathlib import Path
import shutil
import struct
import tempfile
import wave
from xml.etree import ElementTree
from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import ROOT, FRONT, start_server, fresh, idle
from test_round88_sections import MAIN, hit, raw


def speech():
    # A silence / two synthetic test pulses / silence, no speech service or network.
    out=io.BytesIO()
    with wave.open(out,'wb') as w:
        w.setparams((1,2,48000,0,'NONE',''))
        w.writeframes(b''.join(struct.pack('<h',7000 if n%48<24 else -7000) if 200<=n//48<400 or 1100<=n//48<1300 else b'\0\0' for n in range(72000)))
    return out.getvalue()


def reset(page):
    fresh(page)
    page.evaluate(r'''async()=>{
      const s=MW.S;s.doc.rgl='[小白.default]:一{提示;5}\n[小白.default]:二\n[小白.default]:三';
      s.doc.overrides.lines={1:{duration:60},2:{duration:72,voiceClip:{start:73,frames:20,sourceIn:2}},3:{duration:40}};
      s.doc.overrides.markers=[{id:'m',frame:90,name:'A & B <位置>',color:'#123456'}];
      await MW.compileNow();s.ui.timelineMode='pro';MW.Timeline.setZoom(120);MW.Timeline.render();MW.seekFrame(12,{select:false});
    }''')
    page.wait_for_selector(MAIN)
    idle(page)


def ripple(page):
    reset(page)
    script=raw(page)
    snap=page.evaluate('''()=>[MW.Rules.call('cut.snap',{points:[120,240],frame:82,span:40,radius:3}),MW.Rules.call('cut.snap',{frame:237,radius:3})]''')
    assert snap==[dict(frame=80,guide=120),dict(frame=240,guide=240)],snap
    page.locator(MAIN).click()
    hit(page,'Shift+Delete')
    state=page.evaluate('()=>[MW.getOv(1).voiceClip?.start,MW.Timeline.markers()[0].frame,MW.stmtOfLine(1).frames]')
    assert raw(page)==script.split('\n',1)[1] and state==[13,30,72],(state,raw(page))
    hit(page,'Control+z')
    assert raw(page)==script and page.evaluate('()=>MW.Timeline.markers()[0].frame')==90
    print('PASS 两端吸附、波纹删除和撤销恢复绝对时间')


def record(page):
    reset(page)
    script=raw(page)
    page.locator(MAIN).click()
    page.locator('#tlVoiceStudio').click()
    page.locator('#vsFiles').set_input_files(dict(name='一段.wav',mimeType='audio/wav',buffer=speech()))
    page.wait_for_selector('[data-part="0"] canvas')
    page.locator('[data-do="split"]').click()
    assert page.locator('.vs-part').count()==2
    page.locator('[data-do="up"]').last.click()
    page.locator('#vsTrim').check()
    page.locator('#vsPreview').click()
    page.wait_for_function('()=>!document.querySelector("#vsApply").disabled')
    assert raw(page)==script
    assert '减少 0 毫秒' not in page.locator('#vsStatus').inner_text()
    page.locator('#vsApply').click()
    page.wait_for_function('()=>!!MW.getOv(1).voiceMontage')
    idle(page)
    info=page.evaluate('()=>[MW.getOv(1),MW.stmtOfLine(2).start,MW.S.tl.audio.filter(e=>e.line===1&&e.voice).length]')
    assert len(info[0]['voiceMontage']['parts'])==2 and info[0]['voiceClip']['start']==0 and info[1:]==[60,1],info
    assert '{提示;5}' in raw(page) and ';*' in raw(page)
    assert Path(info[0]['voiceMontage']['output']).read_bytes()[:4]==b'RIFF'
    page.locator(MAIN).click()
    page.locator('#tlVoiceStudio').click()
    page.wait_for_selector('[data-part="1"]')
    page.locator('[data-do="remove"]').first.click()
    page.locator('#modalRoot .modal-close').click()
    page.locator(MAIN).click()
    hit(page,'Control+z')
    assert raw(page)==script,raw(page)
    print('PASS 波形切分换序、自动对齐、静音缩短、试听后应用、重开和撤销')
    return info[0]['voiceMontage']['output']


def microphone(page):
    reset(page)
    script=raw(page)
    # Test signal supplied by the browser, not the user's physical microphone. Real MediaRecorder and FFmpeg.
    page.evaluate('''async()=>{
      const ctx=window.vsTestContext=new AudioContext();await ctx.resume();
      const dest=ctx.createMediaStreamDestination(),pulse=ctx.createOscillator();
      pulse.connect(dest);pulse.start();window.vsTestStream=dest.stream;
      Object.defineProperty(navigator.mediaDevices,'getUserMedia',{configurable:true,value:async()=>dest.stream});
    }''')
    page.locator(MAIN).click()
    page.locator('#tlVoiceStudio').click()
    page.locator('#vsRecord').click()
    page.wait_for_function('()=>document.querySelector("#vsRecord").textContent.includes("停止")')
    page.wait_for_timeout(1050)
    page.locator('#vsRecord').click()
    page.wait_for_selector('.vs-part canvas')
    assert page.evaluate('()=>window.vsTestStream.getTracks().every(t=>t.readyState==="ended")')
    page.locator('#vsPreview').click()
    page.wait_for_function('()=>!document.querySelector("#vsApply").disabled')
    page.locator('#modalRoot .modal-close').click()
    page.evaluate('()=>window.vsTestContext.close()')
    assert raw(page)==script
    print('PASS 模拟麦克风输入、浏览器实际录制、FFmpeg 解码、关闭麦克风和取消不改稿')


def handoff(page,voice):
    reset(page)
    data=page.evaluate(r'''async path=>{
      const doc=MW.clone(MW.S.doc);
      doc.rgl="#s 第一章\n[小白.default]:一{'"+path+"';*2}\n#e";
      doc.overrides.lines={2:{duration:120}};
      const r=await MW.api.exportDoc(doc,'xml',false,false,['voice']);
      const check=await MW.api.prHandoff({action:'check',xml:r.content});
      const bad=await MW.api.prHandoff({action:'check',xml:r.content.replace(/mw-[a-f0-9]+\.wav/g,'mw-missing.wav')});
      const result=await MW.api.prHandoff({action:'collect',xml:r.content,name:r.filename,srt:'subtitles',images:{}});
      return {check,bad,result};
    }''',voice)
    assert data['check']['files']==1 and data['bad']['missing'],data
    dest=Path(data['result']['path'])
    root=ElementTree.parse(dest)
    markers=[(m.findtext('name'),int(m.findtext('in'))) for m in root.findall('./project/children/sequence/marker')]
    assert ('A & B <位置>',90) in markers and ('第一章',0) in markers,markers
    assert dest.with_suffix('.srt').read_text()=='subtitles'
    files=list((dest.parent/'Media').iterdir());assert len(files)==1 and files[0].read_bytes()==Path(voice).read_bytes()
    assert '/Media/' in root.findtext('.//pathurl')
    print('PASS PR XML / SRT、章节与转义、缺素材拦截、收集和重链')


def background_collection(page,directory):
    reset(page)
    page.evaluate(r'''async()=>{
      MW.S.doc.rgl='<background>:white\n[小白.default]:白场';MW.S.doc.overrides.lines={};
      await MW.compileNow();MW.Dialogs.openExport('xml');
      document.querySelector('#expXmlOpts [data-exp-track-act="none"]').click();
      document.querySelector('[data-exp-track="bg"]').click();
      document.querySelector('#expPrCollect').checked=true;
    }''')
    before=set(directory.glob('PR交接/*/*.xml'))
    page.locator('#expPrCheck').click()
    page.wait_for_function('()=>document.querySelector("#expPct").textContent==="100%"')
    assert '缺失或未授权 0 项' in page.locator('#expLog').inner_text(),page.locator('#expLog').inner_text()
    assert set(directory.glob('PR交接/*/*.xml'))==before
    page.locator('#expRun').click()
    page.wait_for_function('()=>document.querySelector("#expStep").textContent==="交接完成"')
    after=set(directory.glob('PR交接/*/*.xml'))-before
    assert len(after)==1
    xml=after.pop();pngs=list(xml.parent.glob('Text/*.png'))
    assert len(pngs)==1 and pngs[0].read_bytes().startswith(b'\x89PNG')
    assert '/Text/' in ElementTree.parse(xml).findtext('.//pathurl')
    page.locator('#modalRoot .modal-close').click()
    print('PASS 只检查不写盘、内置白场实际生成 PNG、收集目录与 XML 链接')


def live(page,directory):
    # A pending autosave from the preceding scenario must not save the deliberately
    # dirty fixture while we wait for hot reload. Manually mark it saved below.
    page.evaluate("localStorage.setItem('mw.autosave','off')")
    reset(page)
    page.evaluate('()=>{MW.S.ui.dirty=true; MW.S.doc.rgl+="!";window.liveKeep=1;}')
    status=directory/'status.json'
    def update(page_id,style):
        status.write_text(json.dumps(dict(session=1,generation=0,css=style,styles=['css/components/timeline.css'],page=page_id)))
    update(0,1)
    page.wait_for_selector('link[href*="timeline.css?live=1"]',state='attached')
    assert page.evaluate('()=>MW.hasUnsavedDocChanges()')
    update(1,1);page.wait_for_timeout(850)
    assert page.evaluate('()=>window.liveKeep===1&&MW.S.doc.rgl.endsWith("!")')
    page.evaluate('()=>{MW.S.ui.dirty=false;MW.markSaved(MW.S.doc);MW.seekFrame(28,{select:false});document.activeElement.blur();}')
    page.wait_for_function('()=>!window.liveKeep&&window.MW?.S?.ready&&MW.S.time===28')
    assert raw(page).endswith('!')
    print('PASS 样式热更、保护未保存工程、恢复时间和正文')


def main():
    tmp=ROOT/'.build-tmp';tmp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='r89-',dir=tmp) as path:
        d=Path(path)
        shutil.copyfile(FRONT/'assets/moworkshop-rules.wasm',d/'moworkshop-rules.wasm')
        (d/'status.json').write_text(json.dumps(dict(session=1,generation=0,css=0,styles=[],page=0)))
        os.environ['MW_LIVE_DIR']=path
        proc,url=start_server(path)
        try:
            with sync_playwright() as pw:
                browser=pw.chromium.launch(channel='msedge',headless=True,args=['--autoplay-policy=no-user-gesture-required'])
                page=browser.new_page(base_url=url,viewport={'width':1580,'height':960})
                page.set_default_timeout(16000)
                errors=[];page.on('pageerror',lambda e:errors.append(e.stack or str(e)))
                page.add_init_script("localStorage.setItem('mw.tourDone','1')")
                page.goto(url+'?mode=pro',wait_until='domcontentloaded')
                page.wait_for_function('()=>!!window.MW?.S?.tl?.segments?.length')
                if page.locator('#modalRoot.open').count():page.locator('#modalRoot .modal-close').click()
                try:
                    ripple(page)
                    voice=record(page)
                    handoff(page,voice)
                    background_collection(page,d)
                    microphone(page)
                    live(page,d)
                    assert not errors,errors
                except Exception:
                    print('PAGE ERRORS',errors,'STATE',page.evaluate('()=>[document.querySelector("#vsStatus")?.textContent,document.body.innerText.slice(-650)]'))
                    raise
                finally:browser.close()
        finally:proc.terminate();proc.wait(timeout=10)

if __name__=='__main__':main()
