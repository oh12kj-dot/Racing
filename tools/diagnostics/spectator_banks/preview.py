"""Compile VenueSpectatorBanks.inl offline, count what it builds and draw schematic previews.

Not an engine render: flat colours from the facility finish table, no lighting model, no wall, fence or
trees. It shows placement, orientation and density of the bank, the people, tents, flags and fence.

Usage: py -I tools/diagnostics/spectator_banks/preview.py OUT_DIR
Needs g++ (C++20), numpy and matplotlib. On Windows run it under WSL or any shell with g++.
"""
import json
import math
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SRC = ROOT / "ue/Source/RaceSpectator"
sys.path.insert(0, str(ROOT / "tools"))
import check_spectator_banks as banks  # noqa: E402  (terrain port and track sampling)

VIEWS = {  # name: eye s, eye t, eye height above road, look s, look t, horizontal fov
    "hairpin_long_lens": (3420.0, 12.0, 3.0, 3340.0, -50.0, 18.0),
    "hairpin_wide": (3380.0, 25.0, 9.0, 3330.0, -50.0, 40.0),
    "sweeper": (1640.0, 20.0, 7.0, 1760.0, -46.0, 22.0),
}


def build(work: Path) -> Path:
    src = (SRC / "VenueFacilities.cpp").read_text(encoding="utf-8")
    a, b = src.index("    enum EFinish"), src.index("    // Compact bespoke pixel lettering")
    (work / "facil_extract.inl").write_text(src[a:b], encoding="utf-8")
    frames = json.loads((ROOT / "assets/tracks/aoyama_ring.frames.json").read_text(encoding="utf-8"))
    (work / "frames.txt").write_text("\n".join(" ".join(repr(x) for x in r) for r in frames["frames"]), encoding="utf-8")
    exe = work / "harness"
    subprocess.run(["g++", "-std=c++20", "-O2", "-Wall", "-Wno-unused-function", f"-I{HERE / 'stub'}", f"-I{SRC}", f"-I{work}",
                    str(HERE / "harness.cpp"), "-o", str(exe)], check=True)
    tris = work / "tris.txt"
    subprocess.run([str(exe), str(work / "frames.txt"), str(tris)], check=True)
    return tris


def render(tris: Path, view, out: Path):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    from matplotlib.collections import PolyCollection

    frames = json.loads((ROOT / "assets/tracks/aoyama_ring.frames.json").read_text(encoding="utf-8"))
    F = np.array(frames["frames"])
    length = frames["length"]
    terrain = banks.Terrain(F)
    S = F[:, 0]

    def at(s):
        s %= length
        i = min(int(np.searchsorted(S, s, side="right")) - 1, len(S) - 1)
        a = F[i]
        b = F[i + 1] if i + 1 < len(S) else F[0]
        end = S[i + 1] if i + 1 < len(S) else length
        f = (s - a[0]) / (end - a[0]) if end > a[0] else 0.0
        lat = a[4:7] + (b[4:7] - a[4:7]) * f
        return a[1:4] + (b[1:4] - a[1:4]) * f, lat / np.linalg.norm(lat), a

    def toue(s, t):
        p, lat, _ = at(s)
        return banks.ue(p + lat * t)

    colours = [(0.18, 0.19, 0.19), (0.44, 0.45, 0.43), (0.048, 0.061, 0.073), (0.075, 0.143, 0.19), (0.014, 0.21, 0.25),
               (0.105, 0.13, 0.15), (0.28, 0.33, 0.35), (0.031, 0.071, 0.111), (0.62, 0.62, 0.59), (0.57, 0.115, 0.024),
               (0.016, 0.074, 0.235), (0.62, 0.53, 0.31), (0.072, 0.077, 0.10), (0.37, 0.41, 0.42), (0.39, 0.24, 0.16),
               (0.60, 0.59, 0.55), (0.27, 0.29, 0.31), (0.23, 0.24, 0.24), (0.035, 0.057, 0.071), (0.085, 0.079, 0.067),
               (0.115, 0.108, 0.093)]
    srgb = lambda c: tuple(min(1.0, max(0.0, (1.055 * x ** (1 / 2.4) - 0.055) if x > 0.0031308 else 12.92 * x)) for x in c)
    es, et, eh, ls, lt, fov = view
    eye = toue(es, et)
    eye[2] = toue(es, 0.0)[2] + eh * 100.0
    target = toue(ls, lt)
    target[2] = toue(ls, 0.0)[2] + 100.0
    fwd = (target - eye) / np.linalg.norm(target - eye)
    right = np.cross(fwd, [0.0, 0.0, 1.0])
    right /= np.linalg.norm(right)
    up = np.cross(right, fwd)
    focal = 1.0 / math.tan(math.radians(fov) / 2.0)
    items = []
    for line in tris.read_text().splitlines():
        p = line.split()
        items.append((p[0], int(p[1]), np.array(list(map(float, p[2:]))).reshape(3, 3)))
    for s in np.arange(ls - 260.0, ls + 260.0, 4.0):
        _, _, row = at(s)
        wl, wr = row[10], row[11]
        a, b, c, d = toue(s, -wr), toue(s + 4, -wr), toue(s + 4, wl), toue(s, wl)
        items += [("R", -1, np.array([a, b, c])), ("R", -1, np.array([a, c, d]))]
        for side in (-1.0, 1.0):
            for t0 in np.arange(8.0, 80.0, 6.0):
                q = []
                for ss, tt in ((s, side * t0), (s + 4, side * t0), (s + 4, side * (t0 + 6)), (s, side * (t0 + 6))):
                    P = toue(ss, tt)
                    P[2] = terrain.height(P[0], P[1])
                    q.append(P)
                q = np.array(q)
                items += [("G", -1, q[[0, 1, 2]]), ("G", -1, q[[0, 2, 3]])]
    light = np.array([0.3, -0.4, 0.86])
    light /= np.linalg.norm(light)
    polys, cols, depth = [], [], []
    for kind, fin, v in items:
        rel = v - eye
        z = rel @ fwd
        if (z < 50.0).any():
            continue
        x, y = rel @ right / z * focal, rel @ up / z * focal
        if np.all(np.abs(x) > 1.4) or np.all(np.abs(y) > 1.0):
            continue
        n = np.cross(v[1] - v[0], v[2] - v[0])
        if np.linalg.norm(n) < 1e-6:
            continue
        n /= np.linalg.norm(n)
        if n @ (eye - v.mean(0)) < 0:
            n = -n
        shade = 0.35 + 0.65 * max(0.0, n @ light)
        base = {"T": (0.06, 0.095, 0.028), "G": (0.045, 0.075, 0.025), "R": (0.06, 0.06, 0.065)}.get(kind)
        base = base or colours[fin]
        polys.append(np.c_[x, y])
        cols.append(srgb(tuple(c * shade * 1.6 for c in base)))
        depth.append(z.mean())
    order = np.argsort(depth)[::-1]
    fig = plt.figure(figsize=(16, 9), dpi=90)
    fig.patch.set_facecolor((0.62, 0.74, 0.88))
    ax = fig.add_axes([0, 0, 1, 1])
    ax.set_facecolor((0.62, 0.74, 0.88))
    ax.add_collection(PolyCollection([polys[i] for i in order], facecolors=[cols[i] for i in order], edgecolors="none"))
    ax.set_xlim(-1.0, 1.0)
    ax.set_ylim(-0.5625, 0.5625)
    ax.axis("off")
    fig.savefig(out)
    plt.close(fig)


def main() -> int:
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "target/spectator-banks-preview")
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        tris = build(Path(tmp))
        for name, view in VIEWS.items():
            render(tris, view, out / f"{name}.png")
            print("wrote", out / f"{name}.png")
    return 0


if __name__ == "__main__":
    sys.exit(main())
