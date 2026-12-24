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
PLANE = {"ridge_side": (1, 90.0), "ridge_front": (0, 150.0), "ridge_a00": (0, -150.0),
         "flare_side": (1, 90.0), "flare_front": (0, 125.0), "flare_x03": (0, -150.0),
         "crest_side": (1, 90.0), "crest_front": (0, 125.0), "crest_rear": (0, -150.0),
         "mesa_wd01034": (1, 90.0), "mesa_wd010821": (0, 125.0), "mesa_wdrear": (0, -150.0),
         "ion_side": (1, -90.0), "ion_studio_front": (0, 125.0), "ion_x02": (0, -190.0)}


# Silhouette windows: traced lines joined in order, then the pixels that close
# the polygon, and the rows / columns compared.
AREA = {
    "ridge_side": (["outline.nose:-1", "outline.hood", "outline.screen", "outline.roof",
                    "outline.deck", "outline.tail"], [(1722, 815), (117, 815)], (100, 470, 1500, 815)),
    "ridge_front": (["outline.flank", "outline.shoulder", "outline.pillar", "outline.roof"],
                    [(950, 765)], (505, 300, 950, 765)),
    "ridge_a00": (["outline.flank", "outline.shoulder", "outline.greenhouse", "outline.roof"],
                  [(827, 1000)], (200, 405, 827, 1000)),
    # straight closings bridge the parts of the outline that were not traced
    "flare_side": (["outline.nose", "outline.bonnet_top", "outline.roof"],
                   [(4639, 2038), (726, 2038)], (726, 1240, 4600, 2038)),
    "flare_front": (["outline.roof", "outline.fender"],
                    [(3022, 1985)], (3022, 625, 4590, 1985)),
    # the wing stands behind the deck, so the side stops ahead of it
    "crest_side": (["outline.nose:-1", "outline.bonnet_top:-1", "outline.roof", "outline.tail",
                    "outline.tail_low"], [(1693, 830), (127, 830)], (127, 490, 1500, 830)),
    "crest_front": (["outline.roof", "outline.fender"], [(939, 838)], (939, 284, 1760, 838)),
    "crest_rear": (["outline.roof", "outline.haunch"], [(894, 941), (894, 458)], (894, 458, 1403, 941)),
    # the driver stands before the nose and the wing above the lid; "@" keeps the columns named
    "mesa_wd01034": (["outline.bonnet_top", "outline.roof", "outline.tail"],
                     [(1356, 800), (483, 800)], (490, 560, 1110, 800)),
    "mesa_wd010821": (["outline.roof_f@808-1400", "outline.fender@1200-1400"],
                      [(1325, 487), (808, 487)], (808, 60, 1325, 470)),
    "mesa_wdrear": (["outline.roof_r@1632-2700", "outline.haunch@2300-2700"],
                    [(2640, 1200), (1632, 1200)], (1632, 420, 2640, 1200)),
    # ahead of the roof intake; the right half between mirror and splitter
    "ion_side": (["outline.roof", "outline.bonnet_top", "outline.nose"],
                 [(1923, 969), (1140, 969)], (1140, 680, 1935, 960)),
    "ion_studio_front": (["outline.roof_f@1200-2400", "outline.fender@1200-2400"],
                         [(1200, 1024)], (1200, 700, 1740, 1020)),
}
# Rows left out of the overlap: mirrors and the rear haunch behind them.
SKIP = {"flare_front": (1070, 1552), "crest_front": (405, 530), "crest_rear": (458, 590), "mesa_wd010821": (118, 235)}
# Points of the front outline with the car's own rear wing behind them: the mask has no edge there.
WING_BEHIND = {("mesa_wd010821", "outline.roof_f"): (118, 200),
               ("ion_studio_front", "outline.roof_f"): (728, 760),
               # the mirror shells touch the crown of the wing in the photograph
               ("ion_studio_front", "outline.fender"): (858, 862.9),
               # the diffuser blades stand behind the lower flank
               ("ion_side", "outline.tail"): (943, 990)}
# Share of the reference dimension (Ridge 502 x 204 cm, Flare 461.9 x 205 cm) allowed by
# MEASURE-GT3 section 7: median, maximum.
LIMIT = {"ridge_side": (2.51, 5.02), "ridge_front": (1.02, 2.04), "ridge_a00": (1.02, 2.04),
         "flare_side": (2.31, 4.62), "flare_front": (1.02, 2.05), "flare_x03": (1.02, 2.05),
         "crest_side": (2.37, 4.75), "crest_front": (1.02, 2.05), "crest_rear": (1.02, 2.05),
         "mesa_wd01034": (2.47, 4.94), "mesa_wd010821": (1.02, 2.05), "mesa_wdrear": (1.02, 2.05),
         "ion_side": (2.33, 4.66), "ion_studio_front": (1.02, 2.05), "ion_x02": (1.02, 2.05)}


def overlap(folder, groups, source):
    names, closing, (x0, y0, x1, y1) = AREA[source]
    points = []
    for name in names:
        name, _, step = name.partition(":")
        name, _, columns = name.partition("@")
        first, last = map(float, columns.split("-")) if columns else (-1e9, 1e9)
        points += [p for p in groups[source, name] if first <= p[0] <= last][::int(step or 1)]
    mask = np.asarray(Image.open(Path(folder) / f"{source}_mask.png").getchannel("A")) > 127
    photo = Image.new("1", mask.shape[::-1])
    ImageDraw.Draw(photo).polygon(points + closing, fill=1)
    a, b = mask[y0:y1, x0:x1], np.asarray(photo)[y0:y1, x0:x1]
    if source in SKIP:
        first, last = (r - y0 for r in SKIP[source])
        a, b = np.delete(a, slice(first, last), 0), np.delete(b, slice(first, last), 0)
    return float((a & b).sum() / (a | b).sum())


def straighten(u, v, row):
    """Photograph pixel to the distortion-free pixel of the rendered camera."""
    k = float(row.get("radial_k") or 0.0)
    x, y = u - float(row["native_principal_u"]), v - float(row["native_principal_v"])
    a, b, half = x, y, float(row["width_px"]) / 2
    for _ in range(6 if k else 0):
        q = 1.0 + k * (a * a + b * b) / half**2
        a, b = x / q, y / q
    return u - x + a, v - y + b


def pixels_per_cm(row, source):
    if source not in PLANE:
        return float(row["px_per_cm"])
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
                straighten(float(r["u_px"]), float(r["v_px"]), camera[r["source_id"]]))
    field, result = {}, []
    for (source, line), points in groups.items():
        if source not in field:
            mask = np.asarray(Image.open(Path(folder) / f"{source}_mask.png").getchannel("A")) > 127
            field[source] = (distance_transform_edt(mask) - distance_transform_edt(~mask),
                             pixels_per_cm(camera[source], source))
        signed, scale = field[source]
        first, last = WING_BEHIND.get((source, line), (0, 0))
        points = [p for p in points if not first < p[1] < last]
        gaps = [float(signed[int(round(v)), int(round(u))]) / scale for u, v in points]
        result.append((source, line, points, gaps))
    return result, {s: overlap(folder, groups, s) for s in field if s in AREA}


if __name__ == "__main__":
    rows, areas = compare(*sys.argv[1:4])
    for source, line, points, gaps in rows:
        size = [abs(g) for g in gaps]
        print(f"{source:12} {line:20} n={len(gaps):2} median|d|={statistics.median(size):5.2f} "
              f"max|d|={max(size):5.2f} mean={sum(gaps)/len(gaps):+5.2f} cm")
        if "-v" in sys.argv:
            print("   ", " ".join(f"{int(u)},{int(v)}:{g:+.1f}" for (u, v), g in zip(points, gaps)))
    for source in LIMIT:
        area = areas.get(source, float("nan"))
        if not any(r[0] == source for r in rows):
            continue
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
