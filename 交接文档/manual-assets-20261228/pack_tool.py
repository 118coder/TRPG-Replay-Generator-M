# -*- coding: utf-8 -*-
"""摸工坊手册配图包工具。

用法：
  py -3 -B pack_tool.py build    # 把 preview/<pack>/<group>/<name>.webp（或 png/jpg）重新打包成 packs/*.zip + manifest.json
  py -3 -B pack_tool.py extract  # 按 manifest.json 从 packs/*.zip 解出 preview/ 预览文件（文档 Markdown 直接引用 preview/）
  py -3 -B pack_tool.py verify   # 校验 manifest、各集合包 SHA-256、成员与 preview 是否一致
  py -3 -B pack_tool.py get <key> <输出文件>   # 从集合包取单张图，例如 get battle/skill-sound out.webp
  py -3 -B pack_tool.py stats    # 显示每个包的图片数、体积、压缩后总大小

目录约定：
  packs/pack-<id>.zip       6 个分类集合包；每个包含 META.json + images/<group>/<name>.webp
  manifest.json             总清单：包列表 + 每张图的 key/包/成员/说明/尺寸/SHA-256
  preview/<id>/<group>/...  从集合包解出的轻量 WebP 预览（Markdown 图片链接用；可随时用 extract 重建）
"""
import hashlib, io, json, os, sys, zipfile, datetime

HERE = os.path.dirname(os.path.abspath(__file__))
PACKS = os.path.join(HERE, "packs")
PREVIEW = os.path.join(HERE, "preview")
MANIFEST = os.path.join(HERE, "manifest.json")
CATALOG = os.path.join(HERE, "captions.json")

PACK_DEFS = [
    ("01-start-guide", "开始与引导模式", "首页、简介、第一次上手、引导模式界面与跟练、回声参考图"),
    ("02-basic", "基础教程", "普通模式、媒体、剧本、角色、语音、预览、骰子血量、导出与项目"),
    ("03-pro-avg", "专业模式与 AVG", "专业时间轴、AVG 卡片与站位、画布编辑、音源与文字样式"),
    ("04-stage", "演出台", "演出台首页、容器、模板、AE 编辑、皮肤对照"),
    ("05-battle", "战斗剧本", "战斗数据库、布阵、走位、运镜、界面外观、五语脚本、技能音效"),
]
PACK_TITLES = {p[0]: p[1] for p in PACK_DEFS}
PACK_IDS = [p[0] for p in PACK_DEFS]

# 预览目录中的分组文件夹 → 集合包
GROUP_PACK = {
    "fresh": "01-start-guide",
    "guidecenter": "01-start-guide",
    "echo": "02-basic",
    "battle": "05-battle",
}


def pack_of(rel):
    """rel 形如 group/sub/file 或 <pack>/group/sub/file；返回集合包 id（规则与顺序固定）。"""
    parts = rel.replace("\\", "/").split("/")
    if parts[0] in PACK_IDS:
        return parts[0]
    group = parts[0]
    tail = "/".join(parts[1:])
    if group in GROUP_PACK:
        return GROUP_PACK[group]
    if group == "guide":
        if tail.startswith("normal/"):
            return "02-basic"
        if tail.startswith("pro/") or tail.startswith("avg/"):
            return "03-pro-avg"
        if tail.startswith("stage/battle-") or tail.startswith("battle/"):
            return "05-battle"
        if tail.startswith("stage/"):
            return "04-stage"
    if group == "battle":
        return "05-battle"
    if group == "modes":
        n = os.path.basename(rel).lower()
        if n.startswith(("pro-", "voice-", "avg-")):
            return "03-pro-avg"
        if n.startswith("battle-"):
            return "05-battle"
        if n.startswith(("stage-", "skin-")):
            return "04-stage"
        return "02-basic"
    if group == "features":
        n = os.path.basename(rel).lower()
        if n.startswith(("canvas-", "alpha-", "media-frame", "timeline-layers", "rich-text", "font-align", "version-guard")):
            return "03-pro-avg"
        if n.startswith(("gpu-", "drag-", "stage-drag")):
            return "06-advanced"
        return "02-basic"
    return "02-basic"


def sha256(b):
    return hashlib.sha256(b).hexdigest()


def convert_to_webp(src, quality=86):
    from PIL import Image
    im = Image.open(src)
    if im.mode not in ("RGB", "RGBA"):
        im = im.convert("RGBA" if "A" in im.getbands() else "RGB")
    out = io.BytesIO()
    im.save(out, "WEBP", quality=quality, method=6)
    return out.getvalue(), im.size


def load_manifest():
    return json.load(open(MANIFEST, encoding="utf-8"))


def load_captions():
    if os.path.isfile(CATALOG):
        return json.load(open(CATALOG, encoding="utf-8"))
    return {}


def cmd_build(quality=86):
    captions = load_captions()
    # 1) 先把 preview 里遗留的 png/jpg 转成同名 webp
    for root, _, files in os.walk(PREVIEW):
        for f in files:
            ext = os.path.splitext(f)[1].lower()
            if ext in (".png", ".jpg", ".jpeg"):
                src = os.path.join(root, f)
                dst = os.path.join(root, os.path.splitext(f)[0] + ".webp")
                data, size = convert_to_webp(src, quality)
                open(dst, "wb").write(data)
                os.remove(src)
    # 2) 收集
    items = []
    for root, _, files in os.walk(PREVIEW):
        for f in files:
            if not f.lower().endswith(".webp"):
                continue
            full = os.path.join(root, f)
            rel = os.path.relpath(full, PREVIEW).replace("\\", "/")
            key = os.path.splitext(rel)[0]
            items.append((rel, full))
    items.sort()
    by_pack = {p: [] for p in PACK_IDS}
    assets = {}
    for rel, full in items:
        pid = pack_of(rel)
        data = open(full, "rb").read()
        assets[rel] = {
            "pack": pid,
            "member": "images/" + rel,
            "caption": captions.get(rel) or captions.get(os.path.splitext(os.path.basename(rel))[0]) or "",
            "bytes": len(data),
            "sha256": sha256(data),
        }
        by_pack[pid].append((rel, data))
    # 3) 写集合包
    os.makedirs(PACKS, exist_ok=True)
    packs_meta = []
    now = datetime.datetime.now().astimezone().isoformat(timespec="seconds")
    for pid, title, desc in PACK_DEFS:
        members = by_pack[pid]
        pfile = os.path.join(PACKS, f"pack-{pid}.zip")
        meta = {"schema": 1, "pack": pid, "title": title, "desc": desc, "createdAt": now,
                "images": [{"key": os.path.splitext(m[0])[0], "member": "images/" + m[0], "bytes": len(m[1]), "sha256": sha256(m[1])} for m in members]}
        with zipfile.ZipFile(pfile, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
            z.writestr("META.json", json.dumps(meta, ensure_ascii=False, indent=1))
            for rel, data in members:
                z.writestr("images/" + rel, data)
        raw = open(pfile, "rb").read()
        packs_meta.append({"id": pid, "title": title, "desc": desc, "file": f"packs/pack-{pid}.zip",
                           "images": len(members), "bytes": len(raw), "sha256": sha256(raw)})
    manifest = {"schema": 1, "name": "摸工坊手册配图集合包", "version": now[:10], "generatedAt": now,
                "compression": "WebP q=%d" % quality, "previewDir": "preview",
                "packs": packs_meta, "assets": assets}
    json.dump(manifest, open(MANIFEST, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print(f"build ok: {len(assets)} images in {len(packs_meta)} packs, packs={sum(p['bytes'] for p in packs_meta)//1024} KB, preview={sum(a['bytes'] for a in assets.values())//1024} KB")
    for p in packs_meta:
        print(f"  {p['file']}: {p['images']} imgs, {p['bytes']//1024} KB")


def cmd_extract():
    m = load_manifest()
    os.makedirs(PREVIEW, exist_ok=True)
    for p in m["packs"]:
        zf = zipfile.ZipFile(os.path.join(HERE, p["file"]))
        for name in zf.namelist():
            if not name.startswith("images/"):
                continue
            rel = name[len("images/"):]
            out = os.path.join(PREVIEW, rel.replace("/", os.sep))
            os.makedirs(os.path.dirname(out), exist_ok=True)
            data = zf.read(name)
            cur = open(out, "rb").read() if os.path.isfile(out) else None
            if cur != data:
                open(out, "wb").write(data)
    print("extract ok:", len(m["assets"]), "images ->", PREVIEW)


def cmd_verify():
    m = load_manifest()
    errs = []
    total = 0
    for p in m["packs"]:
        f = os.path.join(HERE, p["file"])
        if not os.path.isfile(f):
            errs.append("missing pack " + p["file"]); continue
        raw = open(f, "rb").read()
        if sha256(raw) != p["sha256"]:
            errs.append("pack sha mismatch " + p["file"])
        zf = zipfile.ZipFile(f)
        names = set(zf.namelist())
        if "META.json" not in names:
            errs.append("no META " + p["file"])
        cnt = 0
        for key, a in m["assets"].items():
            if a["pack"] != p["id"]:
                continue
            cnt += 1
            if a["member"] not in names:
                errs.append(f"missing member {a['member']} in {p['file']}"); continue
            data = zf.read(a["member"])
            if sha256(data) != a["sha256"]:
                errs.append("member sha mismatch " + key)
            pv = os.path.join(PREVIEW, a["member"][len("images/"):].replace("/", os.sep))
            if not os.path.isfile(pv):
                errs.append("preview missing " + key)
            elif open(pv, "rb").read() != data:
                errs.append("preview mismatch " + key)
            total += len(data)
        if cnt != p["images"]:
            errs.append(f"count mismatch {p['id']}: meta {p['images']} manifest {cnt}")
    if errs:
        print("VERIFY FAILED:", len(errs))
        for e in errs[:30]:
            print(" ", e)
        return 1
    print(f"verify ok: {len(m['packs'])} packs, {len(m['assets'])} images, {total//1024} KB uncompressed webp")
    return 0


def cmd_get(key, out):
    m = load_manifest()
    a = m["assets"].get(key)
    if not a:
        raise SystemExit("key not found: " + key)
    p = next(x for x in m["packs"] if x["id"] == a["pack"])
    zf = zipfile.ZipFile(os.path.join(HERE, p["file"]))
    data = zf.read(a["member"])
    open(out, "wb").write(data)
    print("wrote", out, len(data), "bytes")


def cmd_stats():
    m = load_manifest()
    for p in m["packs"]:
        print(f"{p['id']:<14} {p['images']:>3} imgs  zip {p['bytes']/1024:>7.1f} KB  {p['desc']}")
    print("total pack bytes:", sum(p["bytes"] for p in m["packs"]) // 1024, "KB")


if __name__ == "__main__":
    args = sys.argv[1:]
    cmd = args[0] if args else "stats"
    if cmd == "build":
        cmd_build(int(args[1]) if len(args) > 1 else 86)
    elif cmd == "extract":
        cmd_extract()
    elif cmd == "verify":
        sys.exit(cmd_verify())
    elif cmd == "get":
        cmd_get(args[1], args[2])
    elif cmd == "stats":
        cmd_stats()
    else:
        print(__doc__)
