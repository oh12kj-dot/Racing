"""Fetch chosen Commons photos one by one for comparison only (never committed, never used in the game).
  py commons_get.py thumbs LIST.json OUTDIR [regex] [catregex]   640 px previews + contact sheets
  py commons_get.py full   LIST.json OUTDIR "File:Name.jpg" ...  the chosen photos, 1920 px wide at most
"""
import hashlib
import json
import re
import sys
import time
import urllib.request
from pathlib import Path

from PIL import Image, ImageDraw

UA = {"User-Agent": "photo-reference-lister/1.0 (generic script)"}


def fetch(url, dst):
    if dst.exists():
        return True
    for _ in range(4):
        time.sleep(1.5)
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60) as r:
                dst.write_bytes(r.read())
            return True
        except OSError as e:
            if getattr(e, "code", 0) in (400, 404):
                print(e, url); return False
            w = max(20, int((getattr(e, "headers", None) or {}).get("Retry-After") or 0)); print("wait", w, e, flush=True); time.sleep(w)
    return False


mode, lst, out = sys.argv[1], json.load(open(sys.argv[2], encoding="utf-8")), Path(sys.argv[3])
out.mkdir(parents=True, exist_ok=True)
if mode == "thumbs":
    rx = re.compile(sys.argv[4] if len(sys.argv) > 4 else ".", re.I); cx = re.compile(sys.argv[5] if len(sys.argv) > 5 else ".", re.I)
    skip = re.compile(r"\.(svg|webm|pdf|gif|ogv|tif)$|map|logo|museum|hotel|college", re.I)
    pick = [x for x in lst if (x["w"] or 0) >= 1200 and x["thumb"] and rx.search(x["title"]) and cx.search(x["cat"]) and not skip.search(x["title"])]
    print(len(pick), "previews", flush=True)
    got = []
    for x in pick:
        p = out / (hashlib.md5(x["title"].encode()).hexdigest()[:10] + ".jpg")
        if fetch(x["thumb"], p):
            got.append((x, p))
    tag = Path(sys.argv[2]).stem
    index = {}
    for k in range(0, len(got), 30):
        sheet = Image.new("RGB", (6 * 320, 5 * 236)); d = ImageDraw.Draw(sheet)
        for i, (x, p) in enumerate(got[k:k + 30]):
            im = Image.open(p).convert("RGB"); im.thumbnail((316, 214)); a, b = i % 6 * 320, i // 6 * 236
            sheet.paste(im, (a, b)); index[k + i] = x["title"]
            d.text((a + 2, b + 218), f"{k + i} {x.get('DateTimeOriginal', '')[:10]}", fill="white")
        sheet.save(out / f"sheet_{tag}_{k // 30}.jpg", quality=82)
    (out / f"index_{tag}.json").write_text(json.dumps(index, ensure_ascii=False, indent=0), "utf-8")
else:
    by = {x["title"]: x for x in lst}
    for t in sys.argv[4:]:
        x = by[t]; url = x["url"]
        if x["w"] > 1920:
            url = re.sub(r"/\d+px-", "/1920px-", x["thumb"])   # the server's own scaled copy
        p = out / re.sub(r"[^\w.-]+", "_", t[5:])
        print(p.name, fetch(url, p), flush=True)
