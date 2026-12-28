"""Static checks for the offline guide data. No browser or private project needed."""
from pathlib import Path
import json, re, sys, unicodedata
ROOT = Path(__file__).resolve().parents[1]
GUIDE = ROOT / 'frontend/guide'

def fail(msg): raise AssertionError(msg)
def read_json(p):
    if not p.is_file(): fail(f'missing JSON: {p.relative_to(ROOT)}')
    return json.loads(p.read_text('utf8'))
def read(p):
    if not p.is_file(): fail(f'missing doc: {p.relative_to(ROOT)}')
    return p.read_text('utf8')
def slug(s):
    s=unicodedata.normalize('NFKC',s).lower()
    s=re.sub(r'[^\w\u4e00-\u9fff-]+','-',s,flags=re.UNICODE).strip('-')
    return s

def main():
    manifest=read_json(GUIDE/'manifest.json')
    assert manifest['schema']==1 and manifest['defaultLocale']=='zh-CN' and manifest['fallbackLocale'] in {l['code'] for l in manifest['locales']}
    ready=[l for l in manifest['locales'] if l.get('status')=='ready']; assert ready
    for planned in manifest['plannedLocales']: assert (GUIDE/planned['code']).is_dir() or planned['code']=='zh-CN'
    loc=next(l for l in ready if l['code']==manifest['defaultLocale']); base=GUIDE/loc['root']
    catalog=read_json(GUIDE/loc['catalog']); ui=read_json(GUIDE/loc['ui']); glossary=read_json(GUIDE/loc['glossary']); cases=read_json(GUIDE/loc['cases'])
    assert catalog['schema']==1 and catalog['locale']==loc['code'] and glossary['locale']==loc['code']
    docs={d['id']:d for d in catalog['docs']}; assert len(docs)==len(catalog['docs']), 'duplicate doc ids'
    # Every section is a complete directory tree and every markdown file is listed once.
    listed=set(); seen_sections=set()
    for sec in catalog['sections']:
        assert sec['id'] not in seen_sections; seen_sections.add(sec['id']); assert sec['title'] and sec['items']
        for did in sec['items']:
            assert did in docs, f'section {sec["id"]} refers to unknown doc {did}'
            assert did not in listed, f'doc listed twice: {did}'; listed.add(did)
            assert docs[did]['section']==sec['id'], (did,sec['id'])
    assert listed==set(docs), 'docs not in a section: '+str(set(docs)-listed)
    mds={p.relative_to(base/'docs').as_posix()[:-3] for p in (base/'docs').rglob('*.md')}
    assert mds==set(docs), ('unlisted/missing md', sorted(mds-set(docs)), sorted(set(docs)-mds))
    # Required modes and breadth.
    for mode in ('normal','pro','avg'): assert len([x for x in docs.values() if x['mode']==mode])>=4, mode
    for mode in ('normal','pro','avg','stage','battle'):
        for d in [x for x in docs.values() if x['mode']==mode]:
            if not d['id'].startswith('courses/'): assert '![' in read(base/d['file']), f'no UI illustration in {d["id"]}'
    # Glossary and anchors.
    terms={t['id']:t for t in glossary['terms']}; assert len(terms)==len(glossary['terms']) and len(terms)>=15
    for t in terms.values():
        assert t['title'] and t['brief'] and t['detail']
        for r in t.get('reads',[]): assert r['doc'] in docs, (t['id'],r)
    anchors={}; texts={}
    for did,d in docs.items():
        md=read(base/d['file']); texts[did]=md; a={f'term-{t}' for t in terms} if did==catalog.get('glossaryDoc') else set()
        if did==catalog.get('glossaryDoc'): assert '{{glossary}}' in md
        in_fence=False
        for line in md.splitlines():
            if line.strip().startswith('```'): in_fence=not in_fence; continue
            if in_fence: continue
            m=re.match(r'^(#{1,4})\s+(.+?)\s*$',line)
            if m:
                am=re.search(r'\s*\{#([A-Za-z0-9_-]+)\}\s*$',m.group(2)); assert am, f'heading needs explicit anchor in {did}: {line}'
                aid=am.group(1); assert aid not in a, f'duplicate anchor {did}#{aid}'; a.add(aid)
            if line.strip().startswith('|'):
                for tid in re.findall(r'\{#([A-Za-z0-9_-]+)\}',line):
                    assert tid not in a, f'duplicate table anchor {did}#{tid}'; a.add(tid)
        anchors[did]=a
    for did,md in texts.items():
        docinfo=docs[did]
        scan=re.sub(r'```.*?```','',md,flags=re.S);scan=re.sub(r'`[^`\n]+`','',scan)
        for term in re.findall(r'\]\(term:([A-Za-z0-9_-]+)\)',scan): assert term in terms, f'{did}: unknown term {term}'
        # Markdown images: relative file, non-empty alt, UI case caption.
        for alt,src,title in re.findall(r'!\[([^\]]*)\]\(([^)\s]+)(?:\s+"([^"]*)")?\)',scan):
            assert alt.strip(), f'{did}: image missing alt {src}'
            assert not re.match(r'^[a-zA-Z][\w+.-]*:',src), f'{did}: absolute image URL {src}'
            target=(base/Path(docinfo['file']).parent/src).resolve()
            assert target.is_relative_to(base.resolve()) and target.is_file(), f'{did}: image not found {src}'
            assert title.startswith('UI 案例：'), f'{did}: image needs UI 案例 caption: {title!r}'
        # Markdown links: resolve relative docs, anchors, terms.
        for label,href,title in re.findall(r'(?<!!)\[([^\]]+)\]\(([^)\s]+)(?:\s+"([^"]*)")?\)',scan):
            if href.startswith(('http://','https://','mailto:')): continue
            if href.startswith('term:'):
                assert href[5:] in terms, f'{did}: bad term {href}'; continue
            if href.startswith('doc:'):
                rest=href[4:]; target_id,_,anchor=rest.partition('#'); assert target_id in docs, f'{did}: bad doc link {href}'
            elif href.startswith('cmd:'):
                target_id='reference/commands'; anchor='cmd-'+href[4:]
            elif href.startswith('#'):
                target_id=did; anchor=href[1:]
            else:
                path,_,anchor=href.partition('#'); assert path.endswith('.md'), f'{did}: non-md local link {href}'
                resolved=Path(docinfo['file']).parent.as_posix()+'/'+path
                parts=[]
                for bit in resolved.split('/'):
                    if bit=='..': parts.pop()
                    elif bit not in ('','.'): parts.append(bit)
                resolved='/'.join(parts); assert resolved.startswith('docs/') and resolved.endswith('.md'), f'{did}: link escapes docs {href}'
                target_id=resolved[5:-3]
            assert target_id in docs, f'{did}: link to missing doc {href}'
            if anchor: assert anchor in anchors[target_id], f'{did}: link to missing anchor {href}'
    # Command syntax tables: at least 15 rows with 6 columns and required fields.
    cmd=texts.get('reference/commands',''); rows=[]
    for line in cmd.splitlines():
        if not line.strip().startswith('|') or re.match(r'^\s*\|?\s*:?-{3,}',line): continue
        cells=[c.strip() for c in re.split(r'(?<!\\)\|',line.strip().strip('|'))]
        if len(cells) not in (4,6) or cells[0] in ('指令名','分类 / 动作'): continue
        rows.append(cells)
    assert len(rows)>=15, len(rows)
    for cells in rows: assert len(cells) in (4,6) and cells[0] and cells[-1], cells
    for col in ('指令名','标准英文写法','中文显示写法','参数与取值','示例','常用模式'): assert col in cmd
    for anchor in ('core-lines','dialogue','bgm','at','compose','fx-actions','sound-global','avg-metadata'): assert anchor in anchors['reference/commands'], anchor
    # Courses: three levels with content and matching executable ids.
    levels={x['id'] for x in catalog['levels']}; assert {'quick','function','advanced'} <= levels
    js=read(ROOT/'frontend/js/features/guide/lessons.js'); runtime=re.findall(r"\{id:'([a-z0-9-]+)'",js); assert len(runtime)==len(set(runtime)), 'duplicate lesson ids'
    for lev in ('quick','function','advanced'): assert len([c for c in catalog['courses'] if c['level']==lev])>=3, lev
    for c in catalog['courses']:
        assert c['doc'] in docs and docs[c['doc']]['section']=='courses'; assert c['lesson'] in runtime, c['lesson']; assert c['mode'] in ('normal','pro','avg','stage','battle')
        assert c['title'] in texts[c['doc']] and 'steps' in anchors[c['doc']]
    battle=next(c for c in catalog['courses'] if c['lesson']=='battle-log')
    assert battle['mode']==docs[battle['doc']]['mode']=='battle' and ui['modes']['battle']=='战斗剧本'
    # UI strings and i18n metadata.
    for key in ('dialogSub','searchPlaceholder','quickTitle','startLesson','replayLesson','freePractice','openTerm','noResults','modes','searchKinds'):
        assert ui.get(key), 'missing UI key '+key
    assert 'zh-CN' not in manifest['plannedLocales']
    for case in cases['cases']:
        assert case['id'] and case['title'] and case['mode'] and (base/case['file']).is_file(), case
    # No host-specific paths or draft markers in shipped content.
    for did,md in texts.items():
        assert not re.search(r'\b[A-Za-z]:[\\/]',md), f'{did}: host-specific path'
        assert '@@' not in md
    print(f'PASS guide content: {len(docs)} docs, {len(terms)} terms, {len(catalog["courses"])} courses, {len(rows)} command rows, {len(cases["cases"])} UI cases')

if __name__=='__main__':
    try: main()
    except Exception as e:
        print('FAIL guide content:',e); raise
