"""Compare a rendered GT3 mask with the outline traced from its photographs.

    py tools/blender/gt3_photo_compare.py <views dir> <lines.csv> <cameras.csv> [-v] [--csv before_dir out.csv]

`views dir` comes from gt3_photo_views.py. Distances are in cm at the car's
mid-plane depth: + means the model reaches outside the photograph, - inside.
IoU compares the filled silhouettes inside a window that leaves out the wing,
the mirrors and the ground, whose outlines were not traced.
"""
import csv
import statistics
import sys
from collections import OrderedDict
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import distance_transform_edt

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gt3_photo_views as views  # noqa: E402

# Depth plane used only to turn pixels into centimetres.
PLANE = {"ridge_side": (1, 90.0), "ridge_front": (0, 150.0), "ridge_a00": (0, -150.0)}


# Silhouette windows: traced lines joined in order, then the pixels that close
# the polygon, and the rows / columns compared.
AREA = {
    "ridge_side": (["outline.nose:-1", "outline.hood", "outline.screen", "outline.roof",
                    "outline.deck", "outline.tail"], [(1722, 815), (117, 815)], (100, 470, 1500, 815)),
    "ridge_front": (["outline.flank", "outline.shoulder", "outline.pillar", "outline.roof"],
                    [(950, 765)], (505, 300, 950, 765)),
    "ridge_a00": (["outline.flank", "outline.shoulder", "outline.greenhouse", "outline.roof"],
                  [(827, 1000)], (200, 405, 827, 1000)),
}
# Share of the reference dimension (length 502 cm, width 204 cm) allowed by
# MEASURE-GT3 section 7: median, maximum.
LIMIT = {"ridge_side": (2.51, 5.02), "ridge_front": (1.02, 2.04), "ridge_a00": (1.02, 2.04)}


def overlap(folder, groups, source):
    names, closing, (x0, y0, x1, y1) = AREA[source]
    points = []
    for name in names:
        name, _, step = name.partition(":")
        points += groups[source, name][::int(step or 1)]
    mask = np.asarray(Image.open(Path(folder) / f"{source}_mask.png").getchannel("A")) > 127
    photo = Image.new("1", mask.shape[::-1])
    ImageDraw.Draw(photo).polygon(points + closing, fill=1)
    a, b = mask[y0:y1, x0:x1], np.asarray(photo)[y0:y1, x0:x1]
    return float((a & b).sum() / (a | b).sum())


def pixels_per_cm(row, source):
    axis, value = PLANE[source]
    a, b = [0.0, 0.0, 70.0], [0.0, 0.0, 80.0]
    a[axis] = b[axis] = value
    p, q = views.project(a, row), views.project(b, row)
    return ((p[0] - q[0]) ** 2 + (p[1] - q[1]) ** 2) ** 0.5 / 10.0


def compare(folder, lines, cameras):
    camera = {r["source_id"]: r for r in csv.DictReader(open(cameras, encoding="utf8"))}
    groups = OrderedDict()
    for r in csv.DictReader(open(lines, encoding="utf8")):
        if r["line_id"].startswith("outline."):
            groups.setdefault((r["source_id"], r["line_id"]), []).append(
                (float(r["u_px"]), float(r["v_px"])))
    field, result = {}, []
    for (source, line), points in groups.items():
        if source not in field:
            mask = np.asarray(Image.open(Path(folder) / f"{source}_mask.png").getchannel("A")) > 127
            field[source] = (distance_transform_edt(mask) - distance_transform_edt(~mask),
                             pixels_per_cm(camera[source], source))
        signed, scale = field[source]
        gaps = [float(signed[int(round(v)), int(round(u))]) / scale for u, v in points]
        result.append((source, line, points, gaps))
    return result, {s: overlap(folder, groups, s) for s in field}


if __name__ == "__main__":
    rows, areas = compare(*sys.argv[1:4])
    for source, line, points, gaps in rows:
        size = [abs(g) for g in gaps]
        print(f"{source:12} {line:20} n={len(gaps):2} median|d|={statistics.median(size):5.2f} "
              f"max|d|={max(size):5.2f} mean={sum(gaps)/len(gaps):+5.2f} cm")
        if "-v" in sys.argv:
            print("   ", " ".join(f"{int(u)},{int(v)}:{g:+.1f}" for (u, v), g in zip(points, gaps)))
    for source, area in areas.items():
        size = [abs(g) for r in rows if r[0] == source and r[1] != "outline.splitter" for g in r[3]]
        middle, worst = statistics.median(size), max(size)
        ok = middle <= LIMIT[source][0] and worst <= LIMIT[source][1]
        print(f"{source:12} ALL median={middle:.2f} max={worst:.2f} IoU={area:.4f} {'PASS' if ok else 'FAIL'}")
    if "--csv" in sys.argv:
        at = sys.argv.index("--csv")
        old, old_areas = compare(sys.argv[at + 1], *sys.argv[2:4])
        with open(sys.argv[at + 2], "w", encoding="utf8", newline="") as f:
            out = csv.writer(f, lineterminator="\n")
            out.writerow(["source_id", "item", "measure", "before", "after", "unit"])
            for a, b in zip(old, rows):
                for label, value in (("median_abs", lambda g: statistics.median(map(abs, g))),
                                     ("max_abs", lambda g: max(map(abs, g)))):
                    out.writerow([a[0], a[1], label, f"{value(a[3]):.2f}", f"{value(b[3]):.2f}", "cm"])
            for source in areas:
                out.writerow([source, "silhouette", "IoU", f"{old_areas[source]:.4f}", f"{areas[source]:.4f}", ""])
