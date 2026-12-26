"""Compare folders of pictures of the same fixed views.
  py -I tools/diagnostics/visual_check/compare_images.py jitter  A B [C ...]            how much two runs of ONE version differ
  py -I tools/diagnostics/visual_check/compare_images.py check   CAND --base A B [C..] [--sheet DIR]
Per picture: mean = average absolute difference over all pixels (0-255); block = largest difference of a
16x16-pixel average. check fails a picture when its difference to the nearest base picture is larger than the
largest difference between any two base pictures of the group. --skip and --only name folders or pictures (menu, race/m3_hud).
Exit 0 = every picture inside, 1 = some outside or missing.
"""
import argparse
import itertools
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image


def load(p):
    return np.asarray(Image.open(p).convert("RGB"), dtype=np.float32)


def diff(a, b):
    if a.shape != b.shape:
        return 999.0, 999.0, (0, 0)
    d = a - b
    h, w = d.shape[0] // 16 * 16, d.shape[1] // 16 * 16
    k = np.abs(d[:h, :w].reshape(h // 16, 16, w // 16, 16, 3).mean((1, 3))).max(2)
    y, x = np.unravel_index(k.argmax(), k.shape)
    return float(np.abs(d).mean()), float(k.max()), (int(x) * 16, int(y) * 16)


def names(d):
    return {p.relative_to(d).as_posix() for p in d.rglob("*.png") if "user" not in p.relative_to(d).parts}


def jitter(dirs):
    out = {}
    for n in sorted(set.intersection(*(names(d) for d in dirs))):
        im = [load(d / n) for d in dirs]
        r = [diff(a, b) for a, b in itertools.combinations(im, 2)]
        out[n] = (max(x[0] for x in r), max(x[1] for x in r), max(r, key=lambda x: x[1])[2])
    return out


def main():
    ap = argparse.ArgumentParser()
    sp = ap.add_subparsers(dest="mode", required=True)
    p = sp.add_parser("jitter"); p.add_argument("dirs", type=Path, nargs="+"); p.add_argument("--json", type=Path)
    p = sp.add_parser("check"); p.add_argument("cand", type=Path); p.add_argument("--base", type=Path, nargs="+", required=True)
    p.add_argument("--sheet", type=Path); p.add_argument("--json", type=Path); p.add_argument("--skip", nargs="*", default=[]); p.add_argument("--only", nargs="*", default=[])
    o = ap.parse_args()
    if o.mode == "jitter":
        j = jitter(o.dirs)
        for n, (m, k, at) in j.items():
            print(f"{n:42s} mean {m:6.3f}  block {k:6.2f} at {at}")
        print(f"MAX mean {max(v[0] for v in j.values()):.3f} block {max(v[1] for v in j.values()):.2f}  ({len(j)} pictures)")
        if o.json:
            o.json.write_text(json.dumps(j, indent=1), "utf-8")
        return 0
    named = lambda n, some: n.split("/")[0] in some or n.removesuffix(".png") in some
    j = {n: v for n, v in jitter(o.base).items() if not named(n, o.skip) and (not o.only or named(n, o.only))}
    if not j:
        print("no pictures to compare"); return 1
    lim = max(v[0] for v in j.values()), max(v[1] for v in j.values())
    bad = []
    res = {}
    for n in sorted(j):
        if not (o.cand / n).exists():
            bad.append(n); print(f"{n:42s} MISSING"); continue
        c = load(o.cand / n)
        r = min((diff(c, load(b / n)) for b in o.base), key=lambda x: (x[1], x[0]))
        ok = r[0] <= lim[0] and r[1] <= lim[1]
        res[n] = dict(mean=r[0], block=r[1], at=r[2], ok=ok, own_jitter=j[n][:2])
        print(f"{n:42s} mean {r[0]:6.3f}  block {r[1]:6.2f} at {r[2]}  own jitter {j[n][0]:.3f}/{j[n][1]:.2f}  {'ok' if ok else 'OUTSIDE'}")
        if not ok:
            bad.append(n)
        if o.sheet and not ok:
            o.sheet.mkdir(parents=True, exist_ok=True)
            b = load(o.base[0] / n)
            Image.fromarray(np.concatenate([b, c, np.clip(np.abs(c - b) * 8, 0, 255)], 1).astype("uint8")).save(o.sheet / (n.replace("/", "_") + ".jpg"), quality=88)
    print(f"limit mean {lim[0]:.3f} block {lim[1]:.2f}; {len(j) - len(bad)} of {len(j)} inside; outside: {bad or 'none'}")
    if o.json:
        o.json.write_text(json.dumps(dict(limit=lim, pictures=res), indent=1), "utf-8")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
