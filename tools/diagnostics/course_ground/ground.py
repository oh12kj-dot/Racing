"""Seams, repairs, repeats and flicker of the course ground, as numbers (docs/course-ground/2026-12-29/00-patchwork.md).

  py ground.py shoot PKG RUNS NAME CASE VIEWS [--x "-Switch ..."] [--exec "viewmode unlit"] [--paused N] [--playing N] [--res 3840x2160]
        one launch; pictures of the named views at race second 60, and with --paused / --playing that many frames, 1/30 s apart
  py ground.py seams PIC IDPIC          G1: step in brightness and colour across the border of two layers
  py ground.py lines PIC [IDPIC] --mpp M      G2: thin dark lines on the asphalt of a picture straight down
  py ground.py repeat PIC [IDPIC] --mpp M     G3, G4: repeats of the textures and the 10 m lattice, straight down
  py ground.py flicker RUN VIEW [--mask IDPIC] [--heat OUT.png]   R1, R2 of a burst

IDPIC is the same view with -SimAppSurfaceIdView. Brightness is linear light (sRGB curve taken off).
"""
import argparse
import csv
import json
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage as ndi

REPO = Path(__file__).resolve().parents[3]
W = np.array([.2126, .7152, .0722], np.float32)
# Linear colours of RaceQaSurfaceId.cpp.
LAYERS = dict(road=(1, 0, 0), kerb=(1, 1, 0), line=(1, .2, 1), verge=(0, 1, 0), pitverge=(.2, 1, 0), gravel=(0, 0, 1), runoff=(1, 0, 1),
              pit=(1, .2, 0), service=(.2, 0, 1), terrain=(0, 1, 1), bank=(0, .2, 1), drain=(1, 0, .2), gravelmark=(0, 1, .2), patina=(1, 1, .2))
NAMES = list(LAYERS)
GRASS, PAVED = ("verge", "pitverge", "terrain", "bank"), ("road", "runoff", "pit", "service")


def rgb(p):
    a = np.asarray(Image.open(p).convert("RGB"), np.float32) / 255
    return np.where(a <= .04045, a / 12.92, ((a + .055) / 1.055) ** 2.4).astype(np.float32)


def luma(p):
    return rgb(p) @ W


def ids(p):
    """Layer index per pixel, -1 where no layer colour matches (other objects, and mixed pixels on a border). The view adds a
    little white and clips bright channels, so each channel is only read as none, some or full."""
    a = rgb(p); top = a.max(axis=2, keepdims=True); q = a / np.maximum(top, 1e-4)
    step = np.where(q < .27, 0, np.where(q < .80, 1, 2)); step[top[..., 0] < .25] = -1
    code = step @ np.array([9, 3, 1]); out = np.full(code.shape, -1, np.int16)
    for i, c in enumerate(LAYERS.values()):
        out[code == np.array([0 if x == 0 else 2 if x == 1 else 1 for x in c]) @ np.array([9, 3, 1])] = i
    return out


def mask(idmap, names):
    return np.isin(idmap, [NAMES.index(n) for n in names])


def seams(img, idmap, near=3, far=28, win=48, least=60):
    """For each pair of touching layers: median over small windows of the ratio across the border, and the same between two
    halves of one layer next to it (what the picture does without any border)."""
    y = img @ W; res = {}
    dist = {i: ndi.distance_transform_edt(idmap != i) for i in np.unique(idmap) if i >= 0}
    for a in dist:
        for b in dist:
            if b <= a:
                continue
            pa, pb = (idmap == a) & (dist[b] > near) & (dist[b] < far), (idmap == b) & (dist[a] > near) & (dist[a] < far)
            if min(pa.sum(), pb.sum()) < 400:
                continue
            rows, own = [], []
            for r in range(0, y.shape[0], win):
                for c in range(0, y.shape[1], win):
                    s = np.s_[r:r + win, c:c + win]; ma, mb = pa[s], pb[s]
                    if ma.sum() >= least and mb.sum() >= least:
                        va, vb = (np.median(img[s][m], axis=0) + 1e-5 for m in (ma, mb))
                        rows.append((va @ W / (vb @ W), (va[0] / va[1]) / (vb[0] / vb[1]), (va[2] / va[1]) / (vb[2] / vb[1])))
                    d = dist[b][s]; h1, h2 = ma & (d < (near + far) / 2), ma & (d >= (near + far) / 2)
                    if min(h1.sum(), h2.sum()) > least / 3:
                        own.append(abs(np.log((np.median(y[s][h1]) + 1e-5) / (np.median(y[s][h2]) + 1e-5))))
            if len(rows) < 3:
                continue
            q = np.log(np.array(rows)); m = np.median(q, axis=0)
            res[f"{NAMES[a]}/{NAMES[b]}"] = dict(Y=round(float(np.exp(m[0])), 3), R_G=round(float(np.exp(m[1])), 3), B_G=round(float(np.exp(m[2])), 3),
                                                 step=round(float(np.exp(np.median(np.abs(q[:, 0])))), 3), own=round(float(np.exp(np.median(own))), 3) if own else None, n=len(rows))
    return res


def lines(y, m, mpp, wide=.30, dark=.80, long=1.0):
    """Thin dark lines: darker than `dark` times a closing wider than any line, at least `long` metres from end to end."""
    k = max(3, int(round(wide / mpp)) | 1)
    s = ndi.gaussian_filter(y, .8); ref = ndi.gaussian_filter(ndi.grey_closing(s, (k, k)), k / 2); inner = ndi.binary_erosion(m, iterations=k)
    ratio = s / np.maximum(ref, 1e-5)
    lab, n = ndi.label((ratio < dark) & inner, np.ones((3, 3)))
    keep, metres, depth = 0, 0., []
    for i, sl in enumerate(ndi.find_objects(lab), 1):
        size = float(np.hypot(sl[0].stop - sl[0].start, sl[1].stop - sl[1].start)) * mpp
        if size < long:
            continue
        keep += 1; metres += size; depth.append(float(np.median(ratio[sl][lab[sl] == i])))
    area = float(inner.sum()) * mpp * mpp
    return dict(lines=keep, per_100m2=round(100 * keep / max(area, 1), 2), metres=round(metres, 1), dark=round(float(np.median(depth)), 3) if depth else None, area_m2=round(area))


def flat(y, m, mpp, wide):
    """log brightness inside the mask without the slow part (blur of `wide` metres), 0 outside."""
    v = np.where(m, np.log(np.maximum(y, 1e-5)), 0.); s = wide / mpp
    w = ndi.gaussian_filter(m.astype(np.float64), s); v = np.where(m, v - ndi.gaussian_filter(v, s) / np.maximum(w, 1e-3), 0.)
    v[m] = np.clip(v[m], *np.percentile(v[m], (1, 99)))
    return v


def autocorr(v, m):
    """Masked autocorrelation, zero shift in the middle; NaN where too few pairs overlap."""
    sh = [2 * n for n in v.shape]
    F, M = np.fft.rfft2(v, sh), np.fft.rfft2(m.astype(np.float64), sh)
    num, cnt = np.fft.irfft2(np.abs(F) ** 2, sh), np.fft.irfft2(np.abs(M) ** 2, sh)
    r = np.where(cnt > .08 * m.sum(), num / np.maximum(cnt, 1), np.nan)
    return np.fft.fftshift(r / r[0, 0])


def lattice(r, period, reach=.06):
    """Highest mean of the four neighbours of a square lattice of this period, over all directions, and the usual level at that shift."""
    c = np.array(r.shape) // 2; best = (-1., 0.); every = []
    for deg in np.arange(0, 90, .5):
        for f in np.arange(1 - reach, 1 + reach + .001, .01):
            t = np.radians(deg); d = period * f
            q = [(int(round(c[0] + d * np.sin(u))), int(round(c[1] + d * np.cos(u)))) for u in (t, t + np.pi / 2)]
            v = [r[p] for p in q if 0 <= p[0] < r.shape[0] and 0 <= p[1] < r.shape[1] and np.isfinite(r[p])]
            if len(v) == 2:
                every.append(np.mean(v)); best = max(best, (float(np.mean(v)), float(deg)))
    return dict(peak=round(best[0], 3), usual=round(float(np.median(every)), 3), deg=best[1]) if every else None


def comb(v, m, mpp, period):
    """Strength of a square lattice of this period in the spectrum: the two axis peaks against the median ring of the same frequency."""
    w = np.hanning(v.shape[0])[:, None] * np.hanning(v.shape[1])[None, :]
    P = np.abs(np.fft.fftshift(np.fft.fft2(v * w))) ** 2
    fy, fx = (np.fft.fftshift(np.fft.fftfreq(n, mpp)) for n in v.shape); f = np.hypot(fy[:, None], fx[None, :]); ang = np.degrees(np.arctan2(fy[:, None], fx[None, :])) % 90
    ring = np.abs(f - 1 / period) < .06 / period
    bins = np.array([P[ring & (np.abs((ang - d + 45) % 90 - 45) < 1.5)].mean() for d in range(90)])
    return dict(over=round(float(bins.max() / np.median(bins)), 2), deg=int(bins.argmax()))


def frames(run, view):
    return sorted(Path(run).glob(f"b_{view}_*.png"))


def flicker(files, idmap=None):
    """Mean change of brightness between neighbouring frames, of the display values 0-255, over all pixels and per layer."""
    d = lambda p: np.asarray(Image.open(p).convert("RGB"), np.float32) @ W
    last = d(files[0]); add = np.zeros_like(last); total = last.copy(); peak = np.zeros_like(last)
    for p in files[1:]:
        now = d(p); e = np.abs(now - last); add += e; peak = np.maximum(peak, e); total += now; last = now
    heat, mean = add / (len(files) - 1), total / len(files); out = {}
    for name, m in [("all", np.ones(mean.shape, bool))] + ([] if idmap is None else [(n, idmap == i) for i, n in enumerate(NAMES)]):
        if m.sum() < 2000:
            continue
        h, b = heat[m], mean[m]; hot = b > np.percentile(b, 95)
        out[name] = dict(R1=round(float(h.mean()), 3), p99=round(float(np.percentile(h, 99)), 2), over4=round(float((h > 4).mean()), 4),
                         share_bright=round(float(h[hot].sum() / max(h.sum(), 1e-6)), 3), level=round(float(b.mean()), 1), n=int(m.sum()))
    return out, heat, mean


def shoot(o):
    sys.path.insert(0, str(REPO / "tools/diagnostics/course_vfx"))
    import bench
    import scenes
    root = Path(o.runs).resolve(); root.mkdir(parents=True, exist_ok=True)
    d = root / f"{len([x for x in root.iterdir() if x.is_dir()]) + 1:03d}_{o.name}"; d.mkdir()
    w, h = o.res.split("x"); seq = o.paused or o.playing
    res = [f"-ResX={w}" if a.startswith("-ResX") else f"-ResY={h}" if a.startswith("-ResY") else a for a in scenes.RES]
    ops = ["waitframes:4200", "pause", "seek:60"]
    for v in o.views.split(","):
        ops += [f"venueview:{v}", "wait:3"] + ([] if seq else [f"shot:{v}"])
        if o.paused:
            ops += [f"burst:{v}-stop,{o.paused}"]
        if o.playing:
            ops += ["play", f"burst:{v}-run,{o.playing}", "pause", "seek:60"]
    args = res + scenes.BASE + scenes.CLASS[o.case] + ["-SimAppNoHud", "-SimAppNoRaceAudio", f"-abslog={d / 'run.log'}"] + (["-benchmark", "-fps=30"] if seq else []) + o.x.split() + [f"-ExecCmds=DisableAllScreenMessages{',' + o.exec if o.exec else ''}"]
    m = bench.run(Path(o.pkg).resolve(), d, args, ";".join(ops + ["quit"]), timeout=600, userdir=REPO / "target/course-ground-user", detailed_threads=False)
    n, want = len(list(d.glob("*.png"))), len(o.views.split(",")) * ((o.paused + o.playing) if seq else 1)
    head = subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=REPO, capture_output=True, text=True).stdout.strip()
    f = root / "index.csv"; new = not f.exists()
    with open(f, "a", newline="", encoding="utf-8") as fh:
        c = csv.writer(fh)
        if new:
            c.writerow("run when commit case views extra exec wall_s exit pngs wanted others".split())
        c.writerow([d.name, time.strftime("%Y-%m-%dT%H:%M:%S"), head, o.case, o.views, o.x, o.exec, m["wall"], m["exit"], n, want, " ".join(m["others"] or m["busy_before"] or [])])
    print(d, f"exit={m['exit']} wall={m['wall']} pngs={n}/{want}", flush=True)
    if m["exit"] or n != want:
        sys.exit(8)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(); sp = ap.add_subparsers(dest="mode", required=True)
    p = sp.add_parser("shoot")
    for a in ("pkg", "runs", "name", "case", "views"):
        p.add_argument(a)
    p.add_argument("--x", default=""); p.add_argument("--exec", default=""); p.add_argument("--paused", type=int, default=0); p.add_argument("--playing", type=int, default=0); p.add_argument("--res", default="1920x1080")
    p = sp.add_parser("seams"); p.add_argument("pic"); p.add_argument("idpic")
    for n in ("lines", "repeat"):
        p = sp.add_parser(n); p.add_argument("pic"); p.add_argument("idpic", nargs="?"); p.add_argument("--mpp", type=float, required=True); p.add_argument("--of", default="road,runoff,pit" if n == "lines" else "terrain")
    p = sp.add_parser("flicker"); p.add_argument("run"); p.add_argument("view"); p.add_argument("--mask"); p.add_argument("--heat")
    o = ap.parse_args()
    if o.mode == "shoot":
        shoot(o)
    elif o.mode == "seams":
        for k, v in seams(rgb(o.pic), ids(o.idpic)).items():
            print(k.ljust(20), v)
    elif o.mode in ("lines", "repeat"):
        y = luma(o.pic); m = mask(ids(o.idpic), o.of.split(",")) if o.idpic else np.ones(y.shape, bool)
        if o.mode == "lines":
            print(json.dumps(lines(y, m, o.mpp)))
        else:
            v = flat(y, m, o.mpp, 40.); r = autocorr(v, m)
            for q in (15.19, 18.41, 24., 33.7, 42.91, 72.41):
                print(f"{q:6.2f} m", lattice(r, q / o.mpp))
            print("10 m lattice", comb(flat(y, m, o.mpp, 12.), m, o.mpp, 10.))
    else:
        out, heat, _ = flicker(frames(o.run, o.view), ids(o.mask) if o.mask else None)
        for k, v in out.items():
            print(k.ljust(10), v)
        if o.heat:
            Image.fromarray(np.clip(heat * 16, 0, 255).astype(np.uint8)).save(o.heat)
