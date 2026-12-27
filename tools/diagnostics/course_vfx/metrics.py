"""Read the same numbers from reference photos and game pictures (docs/course-vfx/00-baseline.md, M1-M6).

  py metrics.py measure MASKS.json [--game DIR] [--refs DIR] [--out OUT.json] [--verbose]
  py metrics.py jitter A B [--out OUT.json]          two shootings of one version: the picture's own noise
  py metrics.py overlay MASKS.json OUTDIR [--game DIR] [--refs DIR]   draw the regions, to check them by eye
  py metrics.py sheet OUT.jpg TITLE=IMAGE ...        labelled pictures side by side

MASKS.json: {"images": [{"id", "kind": "ref"|"game", "view", "file", "regions": {name: [[x, y], ...]}}]}
Coordinates are fractions of the width and height, so a photo of any size works.
Region names: road, road_shade, line (racing line), offline, kerb (split into its red and white by colour), paint (white line), grass, gravel,
runoff, sky_low, sky_high, sky, near, mid, far (scenery bands), foliage, stand.

Photos come from unknown cameras and exposures, so only ratios inside one picture are compared. Values are
linearised with the sRGB curve; a camera's own tone curve remains and is one reason why several photos form a range.
"""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

W = np.array([.2126, .7152, .0722])


def linear(a):
    a = a / 255.0
    return np.where(a <= .04045, a / 12.92, ((a + .055) / 1.055) ** 2.4)


def load(p, width=1920):
    im = Image.open(p).convert("RGB")
    if im.width > width:
        im = im.resize((width, round(im.height * width / im.width)), Image.LANCZOS)
    return im


def region(im, poly):
    m = Image.new("L", im.size); ImageDraw.Draw(m).polygon([(x * im.width, y * im.height) for x, y in poly], fill=255)
    return np.asarray(m) > 0


def blur(y, r):
    """Box mean of (2r+1) squared, edges repeated."""
    for ax in (0, 1):
        n = 2 * r + 1; pad = [(0, 0), (0, 0)]; pad[ax] = (r + 1, r)
        c = np.cumsum(np.pad(y, pad, mode="edge"), axis=ax)
        y = (np.take(c, range(n, c.shape[ax]), axis=ax) - np.take(c, range(0, c.shape[ax] - n), axis=ax)) / n
    return y


def stats(im, polys):
    rgb = linear(np.asarray(im, np.float64)); y = rgb @ W
    fine = y - blur(y, 3); coarse = blur(y, 3) - blur(y, 24)
    out = {}
    for name, poly in polys.items():
        m = region(im, poly)
        if m.sum() < 60:
            continue
        if name == "kerb":      # painted blocks are too small for polygons: split the pixels into red and white
            q = rgb[m]; v = q @ W; rg = q[:, 0] / np.maximum(q[:, 1], 1e-4); bg = q[:, 2] / np.maximum(q[:, 1], 1e-4)
            for k, a in (("kerb_red", rg > 1.9), ("kerb_white", (rg > .8) & (rg < 1.45) & (bg > .7) & (v > np.percentile(v, 55)))):
                if a.sum() > 40:
                    c = np.median(q[a], axis=0); out[k] = dict(Y=float(c @ W), R_G=float(c[0] / max(c[1], 1e-6)), B_G=float(c[2] / max(c[1], 1e-6)),
                                                               sat=float((c.max() - c.min()) / max(c.max(), 1e-6)), n=int(a.sum()))
            continue
        c = np.median(rgb[m], axis=0); v = y[m]; mean = rgb[m].mean(axis=0)
        mx, mn = rgb[m].max(axis=1), rgb[m].min(axis=1)
        s = np.where(mx > 0, (mx - mn) / np.maximum(mx, 1e-6), 0)
        out[name] = dict(Y=float(np.median(v)), Ymean=float(v.mean()), R_G=float(c[0] / max(c[1], 1e-6)), B_G=float(c[2] / max(c[1], 1e-6)),
                         sat=float(np.median(s)), contrast=float(v.std() / max(v.mean(), 1e-6)), fine=float(fine[m].std() / max(v.mean(), 1e-6)),
                         coarse=float(coarse[m].std() / max(v.mean(), 1e-6)), clip=float((np.asarray(im)[m].max(axis=1) >= 254).mean()),
                         cloud=float(((mx - mn) / np.maximum(mx, 1e-6) < .30).mean()), rgb=[round(float(x), 4) for x in mean], n=int(m.sum()))
    return out


def ratios(s):
    """The named yardsticks. A missing region just leaves its yardstick out."""
    r = {}

    def put(k, a, b, f="Y"):
        if a in s and b in s:
            r[k] = s[a][f] / max(s[b][f], 1e-6)
    put("M1 road/grass", "road", "grass"); put("M1 road/sky_low", "road", "sky_low"); put("M1 gravel/road", "gravel", "road"); put("M1 runoff/road", "runoff", "road")
    put("M1 grass/sky_low", "grass", "sky_low"); put("M1 foliage/grass", "foliage", "grass"); put("M1 foliage/sky_low", "foliage", "sky_low")
    if "road" in s:
        r["M2 road R/G"] = s["road"]["R_G"]; r["M2 road B/G"] = s["road"]["B_G"]
        r["M5 road fine"] = s["road"]["fine"]; r["M5 road coarse"] = s["road"]["coarse"]
    for k in ("grass", "gravel", "foliage"):
        if k in s:
            r[f"M2 {k} R/G"] = s[k]["R_G"]; r[f"M2 {k} B/G"] = s[k]["B_G"]
    for k in ("kerb_red", "kerb_white", "paint"):
        put(f"M2 {k}/road", k, "road")
    if "kerb_red" in s:
        r["M2 kerb_red sat"] = s["kerb_red"]["sat"]
    put("M3 sun/shade", "road", "road_shade")
    for a, b in (("mid", "near"), ("far", "near")):
        put(f"M4 contrast {a}/{b}", a, b, "contrast"); put(f"M4 sat {a}/{b}", a, b, "sat"); put(f"M4 Y {a}/{b}", a, b); put(f"M4 B/G {a}/{b}", a, b, "B_G")
    put("M4 far/sky_low", "far", "sky_low")
    if "grass" in s:
        r["M5 grass fine"] = s["grass"]["fine"]; r["M5 grass coarse"] = s["grass"]["coarse"]
    put("M5 line/offline", "line", "offline")
    put("M6 sky_low/sky_high", "sky_low", "sky_high")
    if "sky" in s:
        r["M6 cloud"] = s["sky"]["cloud"]; r["M6 sky B/G"] = s["sky"]["B_G"]; r["M6 sky clip"] = s["sky"]["clip"]
    return {k: round(v, 4) for k, v in r.items()}


def path_of(e, o):
    return Path(o.refs if e["kind"] == "ref" else o.game) / e["file"]


def measure(o):
    out = []
    for e in json.loads(Path(o.masks).read_text("utf-8"))["images"]:
        p = path_of(e, o)
        if not p.exists():
            print("missing", p); continue
        s = stats(load(p), e["regions"]); out.append(dict(id=e["id"], kind=e["kind"], view=e["view"], stats=s, m=ratios(s)))
    if o.out:
        Path(o.out).write_text(json.dumps(out, indent=1), "utf-8")
    refs, game = [x for x in out if x["kind"] == "ref"], [x for x in out if x["kind"] == "game"]
    print(f"{'yardstick':24}{'photos min':>11}{'max':>9}  n   {'game min':>9}{'mean':>9}{'max':>9}  n  below/in/above   views outside")
    for k in sorted({k for x in out for k in x["m"]}):
        r = {x["id"]: x["m"][k] for x in refs if k in x["m"]}; g = {x["id"]: x["m"][k] for x in game if k in x["m"]}
        if not g or not r:
            continue
        lo, hi = min(r.values()), max(r.values()); low = [i for i, q in g.items() if q < lo]; high = [i for i, q in g.items() if q > hi]
        print(f"{k:24}{lo:11.3f}{hi:9.3f} {len(r):2}   {min(g.values()):9.3f}{sum(g.values()) / len(g):9.3f}{max(g.values()):9.3f} {len(g):2}  "
              f"{len(low):3}/{len(g) - len(low) - len(high)}/{len(high)}   {' '.join('-' + i for i in low)} {' '.join('+' + i for i in high)}")
        if o.verbose:
            print("      ", " ".join(f"{i}={q:.3f}" for i, q in sorted(r.items(), key=lambda t: t[1])))


def jitter(o):
    res = {}
    for p in sorted(Path(o.a).glob("*.png")):
        q = Path(o.b) / p.name
        if not q.exists():
            continue
        a, b = (np.asarray(Image.open(x).convert("RGB"), np.float32) for x in (p, q))
        d = np.abs(a - b).mean(axis=2); h, w = d.shape[0] // 16 * 16, d.shape[1] // 16 * 16
        blk = np.abs((a - b).mean(axis=2)[:h, :w].reshape(h // 16, 16, w // 16, 16).mean(axis=(1, 3)))
        y, x = np.unravel_index(blk.argmax(), blk.shape)
        res[p.stem] = dict(mean=round(float(d.mean()), 3), max=float(d.max()), block_max=round(float(blk.max()), 2), at=[int(x) * 16, int(y) * 16])
        print(f"{p.stem:26}", res[p.stem])
    if o.out:
        Path(o.out).write_text(json.dumps(res, indent=1))


def overlay(o):
    out = Path(o.outdir); out.mkdir(parents=True, exist_ok=True)
    col = ["red", "cyan", "yellow", "magenta", "lime", "orange", "white", "deepskyblue", "pink", "springgreen"]
    for e in json.loads(Path(o.masks).read_text("utf-8"))["images"]:
        p = path_of(e, o)
        if not p.exists():
            print("missing", p); continue
        im = load(p, 1280); d = ImageDraw.Draw(im)
        for i, (n, poly) in enumerate(e["regions"].items()):
            q = [(x * im.width, y * im.height) for x, y in poly]
            d.line(q + q[:1], fill=col[i % len(col)], width=2); d.text((q[0][0] + 3, q[0][1] + 2), n, fill=col[i % len(col)])
        im.save(out / f"{e['kind']}_{e['id']}.jpg", quality=85)


def sheet(o):
    ims = []
    for t in o.items:
        title, p = t.split("=", 1); im = load(p, 960); im = im.resize((960, round(im.height * 960 / im.width)))
        c = Image.new("RGB", (960, im.height + 22)); c.paste(im, (0, 22)); ImageDraw.Draw(c).text((6, 5), title, fill="white"); ims.append(c)
    cols = o.cols; rows = [ims[i:i + cols] for i in range(0, len(ims), cols)]; hs = [max(i.height for i in r) for r in rows]
    big = Image.new("RGB", (960 * cols, sum(hs))); y = 0
    for r, h in zip(rows, hs):
        for i, im in enumerate(r):
            big.paste(im, (960 * i, y))
        y += h
    Path(o.outfile).parent.mkdir(parents=True, exist_ok=True); big.save(o.outfile, quality=88); print(o.outfile, big.size)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(); sp = ap.add_subparsers(dest="mode", required=True)
    for n in ("measure", "overlay"):
        p = sp.add_parser(n); p.add_argument("masks")
        if n == "overlay":
            p.add_argument("outdir")
        p.add_argument("--game", default="target/course-vfx/base/views_a/S1"); p.add_argument("--refs", default="target/course-vfx/refs"); p.add_argument("--out"); p.add_argument("--verbose", action="store_true")
    p = sp.add_parser("jitter"); p.add_argument("a"); p.add_argument("b"); p.add_argument("--out")
    p = sp.add_parser("sheet"); p.add_argument("outfile"); p.add_argument("items", nargs="+"); p.add_argument("--cols", type=int, default=2)
    o = ap.parse_args(); globals()[o.mode](o)
