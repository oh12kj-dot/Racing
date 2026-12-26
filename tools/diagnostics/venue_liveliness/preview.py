"""Compile the venue-liveliness placement code offline, count what it builds and draw top-down maps.

Not an engine render: dots and outlines on a plan of the track, no lighting, terrain, walls or trees. It shows
where the trackside spectators, car parks, tents and flags land, next to the grass spectator banks
(docs/spectator-banks.md) and the fixed broadcast rigs.

Usage: python -I tools/diagnostics/venue_liveliness/preview.py OUT_DIR
Needs g++ (C++20), numpy and matplotlib. On Windows run it under WSL or any shell with g++.
"""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SRC = ROOT / "ue/Source/RaceSpectator"
FRAMES = ROOT / "assets/tracks/aoyama_ring.frames.json"
CAMERAS = ROOT / "assets/tracks/aoyama_ring.cameras.json"
BANKS = [("hairpin", 3288.0, 3426.0, 42.0, 57.0), ("sweeper", 1598.0, 1942.0, 38.0, 53.0)]  # right side


def build(work: Path) -> Path:
    src = (SRC / "VenueFacilities.cpp").read_text(encoding="utf-8")
    a, b = src.index("    enum EFinish"), src.index("    // Compact bespoke pixel lettering")
    (work / "facil_extract.inl").write_text(src[a:b], encoding="utf-8")
    frames = json.loads(FRAMES.read_text(encoding="utf-8"))
    (work / "frames.txt").write_text("\n".join(" ".join(repr(x) for x in r) for r in frames["frames"]), encoding="utf-8")
    lines = []
    for wall in frames["venue_barriers"]:
        lines.append(f"W {wall['id']} {1 if wall['side'] == 'left' else 0}")
        for st in wall["stations"]:
            lines.append("P " + " ".join(repr(x) for x in [st["s"], *st["bottom"], *st["top"], *st["inward"]]))
    (work / "walls.txt").write_text("\n".join(lines), encoding="utf-8")
    exe = work / "harness"
    subprocess.run(["g++", "-std=c++20", "-O2", "-Wall", "-Wshadow", "-Wno-unused-function", f"-I{HERE / 'stub'}",
                    f"-I{SRC}", f"-I{work}", str(HERE / "harness.cpp"), "-o", str(exe)], check=True)
    out = work / "points.txt"
    subprocess.run([str(exe), str(work / "frames.txt"), str(work / "walls.txt"), str(out)], check=True)
    return out


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    dest = Path(sys.argv[1])
    dest.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        pts = build(Path(tmp))
        kinds = {}
        for line in pts.read_text().splitlines():
            k, x, y, z = line.split()
            kinds.setdefault(k, []).append((float(x) / 100, float(y) / 100))
    P = {k: np.array(v) for k, v in kinds.items()}
    frames = json.loads(FRAMES.read_text(encoding="utf-8"))
    F = np.array(frames["frames"])
    length = frames["length"]

    def at(s, t):
        s %= length
        i = min(int(np.searchsorted(F[:, 0], s, side="right")) - 1, len(F) - 1)
        a = F[i]
        lat = a[4:7] / np.linalg.norm(a[4:7])
        p = a[1:4] + lat * t
        return p[0], p[2]  # plan view: sim X, sim Z (= UE X, UE Y in metres)

    centre = np.array([at(s, 0) for s in np.arange(0, length, 2.0)])
    walls = [np.array([(st["bottom"][0], st["bottom"][2]) for st in w["stations"]]) for w in frames["venue_barriers"]]
    rigs = np.array([at(c["s"], c["t"]) for c in json.loads(CAMERAS.read_text(encoding="utf-8"))["cameras"]])

    def draw(name, title, box=None, size=(11, 11)):
        fig, ax = plt.subplots(figsize=size, dpi=110)
        ax.set_facecolor("#e9eee4")
        ax.plot(centre[:, 0], centre[:, 1], color="#555", lw=6 if box else 2.2, solid_capstyle="round", zorder=1)
        for w in walls:
            ax.plot(w[:, 0], w[:, 1], color="#999", lw=0.8, zorder=2)
        for bank in BANKS:
            ss = np.arange(bank[1], bank[2] + 0.1, 2.0)
            poly = [at(s, -bank[3]) for s in ss] + [at(s, -bank[4]) for s in ss[::-1]]
            ax.fill(*zip(*poly), color="#8fbf6a", alpha=0.55, zorder=2, label=None)
        style = {"C": ("#c0392b", 1.2, "立ち見の観客（動く）/ trackside spectators"),
                 "P": ("#2c3e50", 1.0, "駐車場の車 / parked cars"),
                 "T": ("#e67e22", 1.4, "テント / tents"),
                 "F": ("#1f6fd1", 14, "旗 / flags")}
        for k, (col, sz, label) in style.items():
            if k in P:
                ax.scatter(P[k][:, 0], P[k][:, 1], s=sz, c=col, lw=0, zorder=3, label=label)
        ax.scatter(rigs[:, 0], rigs[:, 1], marker="^", s=40, c="k", zorder=4, label="中継カメラ / broadcast rigs")
        ax.fill([], [], color="#8fbf6a", alpha=0.55, label="PR #68 の観客の土手 / PR #68 spectator banks")
        ax.set_aspect("equal")
        if box:
            ax.set_xlim(box[0], box[1])
            ax.set_ylim(box[2], box[3])
        ax.set_title(title, fontsize=11)
        ax.legend(loc="lower left", fontsize=8, framealpha=0.9)
        ax.set_xticks([])
        ax.set_yticks([])
        fig.text(0.01, 0.005, "PREVIEW / 略図: placement only, not the game's look (no lighting, terrain, walls' dressing or trees)",
                 fontsize=7, color="#a00")
        fig.tight_layout()
        fig.savefig(dest / name)
        plt.close(fig)

    plt.rcParams["font.family"] = ["Noto Sans CJK JP", "IPAexGothic", "IPAGothic", "Yu Gothic", "Meiryo", "DejaVu Sans"]
    draw("venue_overview.png", "Aoyama Ring: venue-liveliness placement (top-down preview)", size=(13, 8.2))
    for name, s0, s1 in (("venue_sweeper.png", 1500, 1980), ("venue_main_straight.png", 150, 520)):
        xy = np.array([at(s, t) for s in np.arange(s0, s1, 5) for t in (-70, 70)])
        pad = 10
        draw(name, f"s {s0}-{s1} m (top-down preview)",
             (xy[:, 0].min() - pad, xy[:, 0].max() + pad, xy[:, 1].min() - pad, xy[:, 1].max() + pad), (10, 10))
    print("wrote", ", ".join(sorted(p.name for p in dest.glob("venue_*.png"))))
    return 0


if __name__ == "__main__":
    sys.exit(main())
