"""List photo candidates from Wikimedia Commons categories (official API): title, date, author, licence, size.
usage: py -I commons_list.py OUT.json "Category:A" ["Category:B" | "search:words" ...] [--depth N]
Only metadata is fetched. Photos are for comparison only (docs/course-vfx/references-course-vfx.json).
"""
import json
import re
import sys
import time
import urllib.parse
import urllib.request

API = "https://commons.wikimedia.org/w/api.php?"
UA = {"User-Agent": "photo-reference-lister/1.0 (generic script)"}


def get(**q):
    q.update(format="json", formatversion=2, maxlag=5)
    wait = 2   # one request at a time, spaced out; a 429 waits as long as the server asks
    for _ in range(6):
        time.sleep(wait)
        try:
            with urllib.request.urlopen(urllib.request.Request(API + urllib.parse.urlencode(q), headers=UA), timeout=40) as r:
                d = json.load(r)
            if "error" not in d:
                return d
            wait = min(120, max(20, wait * 2)); print("busy", d["error"].get("code"), file=sys.stderr)
        except OSError as e:
            wait = max(30, int((getattr(e, "headers", None) or {}).get("Retry-After") or 0))
            print("retry", e, file=sys.stderr)
    raise SystemExit("Commons API failed")


def pages(**q):
    cont = {}
    while True:
        d = get(**q, **cont)
        yield from d.get("query", {}).get("pages", []) or d.get("query", {}).get("categorymembers", [])
        cont = d.get("continue")
        if not cont:
            return


def main():
    a = sys.argv[1:]
    depth = 0
    if "--depth" in a:
        i = a.index("--depth"); depth = int(a[i + 1]); del a[i:i + 2]
    out, todo, seen, rows = a[0], [(c, 0) for c in a[1:]], set(), {}
    while todo:
        cat, d = todo.pop(0)
        if cat in seen:
            continue
        seen.add(cat)
        find = cat.startswith("search:")   # the first 40 hits of a text search
        if d < depth and not find:
            todo += [(m["title"], d + 1) for m in pages(action="query", list="categorymembers", cmtitle=cat, cmtype="subcat", cmlimit=200)]
        gen = dict(generator="search", gsrsearch=cat[7:] + " filetype:bitmap", gsrnamespace=6, gsrlimit=40) if find else dict(
            generator="categorymembers", gcmtitle=cat, gcmtype="file", gcmlimit=50)
        for p in (lambda q: get(**q).get("query", {}).get("pages", []) if find else pages(**q))(dict(gen, action="query", prop="imageinfo",
                       iiprop="url|size|extmetadata", iiurlwidth=640, iiextmetadatafilter="DateTimeOriginal|Artist|LicenseShortName|LicenseUrl|ImageDescription")):
            ii = (p.get("imageinfo") or [{}])[0]
            m = {k: re.sub("<[^>]+>", "", str(v.get("value", ""))).strip()[:200] for k, v in ii.get("extmetadata", {}).items()}
            rows.setdefault(p["title"], dict(title=p["title"], cat=cat, w=ii.get("width"), h=ii.get("height"), thumb=ii.get("thumburl"), url=ii.get("url"), page=ii.get("descriptionurl"), **m))
    json.dump(list(rows.values()), open(out, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print(len(seen), "categories", len(rows), "files")


main()
