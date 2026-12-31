"""Lay a body written by build.py over the photographs, through the solved cameras, and measure the difference.

    py tools/diagnostics/formula_mesh/compare.py outline MESH_DIR TEAM MEASUREMENT_DIR PHOTO_DIR OUT_DIR [photo,...]
    py tools/diagnostics/formula_mesh/compare.py points  MESH_DIR TEAM MEASUREMENT_DIR

outline: from the model's outline, look along its normal from outside in and take the first point that is no longer
background (half the contrast between road and car). max7 is the largest running median of seven neighbouring readings. Reads photos.csv for the file names, outline_skip.csv for places where the
background is not plain road, and seat.csv for the driver's place. Writes the picture and a line per photo to outline.csv.
The outline before the change comes from the AX-26 (tub.txt).
points: distance of every high-confidence point of points_cm.csv to the model: paint names to the nearest colour border.
"""
import csv
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

import camera

Image.MAX_IMAGE_PIXELS = None
PAINT = ("star", "strip", "band", "silver")
WHEELS = (("wheel_fl", (170, -81, 35.25)), ("wheel_fr", (170, 81, 35.25)), ("wheel_rl", (-170, -76.25, 35.5)), ("wheel_rr", (-170, 76.25, 35.5)))
LIMIT = 3.4  # 1.0 % of the wheelbase


def mesh(path):
    with open(path) as f:
        n, _ = map(int, f.readline().split())
        v = np.loadtxt(f, max_rows=n)
        t = np.loadtxt(f, dtype=int)
    return v[:, :3], v[:, 3:6], t


class Car:
    def __init__(self, folder, tub, seat):
        p, c, t, k, n = [], [], [], [], 0
        for i, (name, at) in enumerate(((tub, (0, 0, 0)), ("helm", np.add((-14, 0, 66), seat)), *WHEELS)):
            a, b, e = mesh(Path(folder) / f"{name}.txt")
            a = a + np.array(at, float)
            a[:, 1] *= -1  # the photo frame has +Y to the left
            p.append(a), c.append(b), t.append(e + n), k.append(np.full(len(e), i))
            n += len(a)
        self.p, self.c, self.t, self.part = np.vstack(p), np.vstack(c), np.vstack(t), np.concatenate(k)

    def pixels(self, view, p=None):
        p = camera.from_model(self.p if p is None else p, view["wheelbase"])
        return camera.project(camera.lift(p, view["cam"][7:]), view["cam"][:6], view["focal"])

    def box(self, view):
        q = self.pixels(view)
        return *(q.min(0) - 60), *(q.max(0) + 60)

    def draw(self, view, box, width, parts=None):
        q = self.pixels(view)
        to = camera.axes(*view["cam"][:3])[2]
        t = self.t if parts is None else self.t[np.isin(self.part, parts)]
        a = self.p[t]
        n = np.cross(a[:, 1] - a[:, 0], a[:, 2] - a[:, 0])
        n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-9
        n *= np.sign(n @ to)[:, None]
        light = np.array([.3, .5, .8]) / np.linalg.norm([.3, .5, .8])
        colour = (self.c[t].mean(1) * (.35 + .75 * np.clip(n @ light, 0, 1))[:, None] + 14).clip(0, 255).astype(int)
        s = width / (box[2] - box[0])
        size = width, int(round((box[3] - box[1]) * s))
        q = ((q - box[:2]) * s)[t]
        im, mask = Image.new("RGB", size, (150, 150, 150)), Image.new("L", size, 0)
        d, e = ImageDraw.Draw(im), ImageDraw.Draw(mask)
        for i in np.argsort((a @ to).mean(1)):
            g = [tuple(v) for v in q[i]]
            d.polygon(g, fill=tuple(colour[i])), e.polygon(g, fill=255)
        return im, np.array(mask) > 0


def border(m):
    """The outer edge of the largest piece, in order."""
    from scipy import ndimage as nd
    lab, n = nd.label(m)
    m = nd.binary_fill_holes(lab == 1 + np.argmax(nd.sum(m, lab, range(1, n + 1))))
    start = c = tuple(np.argwhere(m)[0])
    step, d, out = [(0, 1), (1, 1), (1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1)], 0, [c]
    while True:
        for k in range(8):
            e = (d + 6 + k) % 8
            q = c[0] + step[e][0], c[1] + step[e][1]
            if 0 <= q[0] < m.shape[0] and 0 <= q[1] < m.shape[1] and m[q]:
                break
        c, d = q, e
        if c == start and len(out) > 2:
            return np.array(out)[:, ::-1].astype(float), m
        out.append(c)


def outline(car, old, view, photo, skip, out, width=3400):
    from scipy import ndimage as nd
    box = car.box(view)
    s = width / (box[2] - box[0])
    cm = s * view["focal"] / view["cam"][3]  # pixels per cm at the middle of the car
    im, m = car.draw(view, box, width)
    full, m = border(m)
    ph = photo.crop(tuple(int(v) for v in box)).resize(im.size, Image.LANCZOS)
    g = nd.gaussian_filter(np.asarray(ph).astype(float), (.45 * cm, .45 * cm, 0))
    n, w = len(full), int(1.2 * cm)
    i = np.arange(0, n, max(1, int(cm)))
    t = full[(i + w) % n] - full[(i - w) % n]
    t /= np.linalg.norm(t, axis=1, keepdims=True) + 1e-9
    at, nor = full[i], np.stack([t[:, 1], -t[:, 0]], 1)
    hit = lambda mask, p: mask[p[:, 1].round().astype(int).clip(0, mask.shape[0] - 1), p[:, 0].round().astype(int).clip(0, mask.shape[1] - 1)]
    nor[~hit(m, at - nor * 4)] *= -1
    r = np.arange(-6 * cm, 8.5 * cm + 1)
    v = np.stack([nd.map_coordinates(g[:, :, c], [at[:, 1, None] + nor[:, 1, None] * r, at[:, 0, None] + nor[:, 0, None] * r], order=1, mode="nearest")
                  for c in range(3)], -1)
    ground = np.median(v[:, r > 6 * cm], 1)
    noise = np.median(abs(v[:, r > 6 * cm] - ground[:, None]), 1).max(1) * 1.48
    contrast = np.linalg.norm(np.median(v[:, (r < -1.2 * cm) & (r > -4 * cm)], 1) - ground, axis=1)
    differs = np.linalg.norm(v - ground[:, None], axis=-1) > np.maximum(.5 * contrast, 4 * noise)[:, None]
    run, off = int(.8 * cm), np.zeros(len(at))
    use = (noise < 14) & (contrast > 45) & (4 * noise < .75 * contrast)
    for k in range(len(at)):
        q = np.where(np.convolve(differs[k], np.ones(run), "valid") >= .85 * run)[0]
        q = q[r[q] + run <= 6 * cm]
        use[k] &= len(q) > 0
        off[k] = r[q[-1] + run - 1] / cm if len(q) else 0
    near = lambda mask: hit(nd.binary_dilation(mask, iterations=3), at)
    body = near(car.draw(view, box, width, [0])[1]) & ~near(car.draw(view, box, width, [2, 3, 4, 5])[1])
    small = at * 2576 / width
    for k in skip:
        x0, y0, x1, y1 = (float(k[c]) for c in ("x0", "y0", "x1", "y1"))
        use &= ~((small[:, 0] > x0) & (small[:, 0] < x1) & (small[:, 1] > y0) & (small[:, 1] < y1))
    low = (car.pixels(view, np.array([[-100, 0, 16.], [100, 0, 16.]])) - box[:2]) * s  # below this the road is in the car's shadow
    use &= body & ~((nor[:, 1] > .7) & (at[:, 1] > low[0, 1] + (at[:, 0] - low[0, 0]) * (low[1, 1] - low[0, 1]) / (low[1, 0] - low[0, 0])))
    pm = Image.new("L", im.size, 0)
    ImageDraw.Draw(pm).polygon([tuple(p) for p in at + nor * (off * use)[:, None] * cm], fill=1)
    pm = np.array(pm) > 0
    iou = lambda a: (a & pm).sum() / (a | pm).sum()
    d = ImageDraw.Draw(ph)
    for a, b, o, u in zip(at, nor, off, use):
        q = a + b * o * cm
        if u:
            d.line([tuple(a), tuple(q)], fill=(255, 255, 0))
            d.ellipse((q[0] - 3, q[1] - 3, q[0] + 3, q[1] + 3), outline=(0, 255, 0) if abs(o) <= LIMIT / 2 else (255, 160, 0) if abs(o) <= LIMIT else (255, 0, 0), width=2)
        d.point(tuple(a), fill=(255, 0, 255))
    both = Image.new("RGB", (width, 2 * im.height))
    both.paste(ph, (0, 0)), both.paste(im, (0, im.height))
    both.save(out, quality=88)
    e, line = abs(off[use]), off[use]
    line = np.median(np.stack([np.roll(line, k) for k in range(-3, 4)]), 0)  # a single wrong reading is not a difference in shape
    far = [f"{small[k][0]:.0f},{small[k][1]:.0f}:{v:.1f}" for k, v in zip(np.where(use)[0], line) if abs(v) > LIMIT]
    return dict(read=int(use.sum()), body=int(body.sum()), median_cm=round(float(np.median(e)), 2), median_pct=round(float(np.median(e)) / 3.4, 2),
                p90_cm=round(float(np.percentile(e, 90)), 2), max_cm=round(float(e.max()), 2), max_pct=round(float(e.max()) / 3.4, 2), max7_cm=round(float(abs(line).max()), 2), max7_pct=round(float(abs(line).max()) / 3.4, 2),
                over=len(far), iou=round(float(iou(nd.binary_fill_holes(m))), 4), iou_before=round(float(iou(nd.binary_fill_holes(old.draw(view, box, width)[1]))), 4)), far


def points(car, folder):
    from scipy.spatial import cKDTree
    t = car.t[car.part == 0]
    _, same = np.unique(np.round(car.p, 2), axis=0, return_inverse=True)
    same, edges = same.ravel(), {}
    for tri in t:
        for a, b in ((0, 1), (1, 2), (2, 0)):
            edges.setdefault(tuple(sorted((same[tri[a]], same[tri[b]]))), []).append((tuple(car.c[tri[0]]), tri[a], tri[b]))
    seg = np.array([[car.p[v[0][1]], car.p[v[0][2]]] for v in edges.values() if len({x[0] for x in v}) > 1])
    paint = cKDTree(np.concatenate([seg[:, 0] * (1 - u) + seg[:, 1] * u for u in np.linspace(0, 1, 9)]))
    a = car.p[t]
    area = np.linalg.norm(np.cross(a[:, 1] - a[:, 0], a[:, 2] - a[:, 0]), axis=1)
    rng = np.random.default_rng(1)
    i, r = rng.choice(len(t), 1200000, p=area / area.sum()), rng.random((1200000, 2))
    r[r.sum(1) > 1] = 1 - r[r.sum(1) > 1]
    skin = cKDTree(a[i, 0] + r[:, :1] * (a[i, 1] - a[i, 0]) + r[:, 1:] * (a[i, 2] - a[i, 0]))
    every = camera.rows(Path(folder) / "points_cm.csv")
    under = [tuple(car.c[t[i[skin.query([float(p[k]) for k in ("x_model_cm", "y_cm", "z_cm")])[1]]][0]]) for p in every if ".star" in p["name"]]
    own = max(set(under), key=under.count) if under else None

    def star(q):
        """Middle of the painted star around q, seen from the side."""
        from scipy.sparse import coo_matrix
        from scipy.sparse.csgraph import connected_components
        k = t[(car.c[t[:, 0]] == own).all(1) & (car.p[t].mean(1)[:, 1] > 0)]
        n, v = len(same), same[k]
        _, lab = connected_components(coo_matrix((np.ones(2 * len(v)), (np.r_[v[:, 0], v[:, 1]], np.r_[v[:, 1], v[:, 2]])), shape=(n, n)), directed=False)
        lab, b = lab[v[:, 0]], car.p[k][:, :, [0, 2]]
        e, f = b[:, 1] - b[:, 0], b[:, 2] - b[:, 0]
        w = abs(e[:, 0] * f[:, 1] - e[:, 1] * f[:, 0])
        c = [np.average(b[lab == j].mean(1), axis=0, weights=w[lab == j]) for j in np.unique(lab)]
        return min(np.linalg.norm(m - np.array(q)[[0, 2]]) for m in c)

    out = []
    for p in every:
        kind = "paint" if any(w in p["name"] for w in PAINT) and "halo" not in p["name"] else "shape"
        q = [float(p[k]) for k in ("x_model_cm", "y_cm", "z_cm")]
        limit = max(1., 2 * float(np.hypot(float(p["se_x"]), float(p["se_z"])) / 2 ** .5))
        d = float(star(q)) if ".star" in p["name"] else float((paint if kind == "paint" else skin).query(q)[0])
        out.append(dict(name=p["name"], kind=kind, confidence=p["confidence"], distance_cm=round(d, 2), limit_cm=round(limit, 2), verdict="pass" if d <= limit else "OVER"))
    return out


def write(path, data):
    with open(path, "w", newline="", encoding="utf-8") as f:
        w = csv.DictWriter(f, data[0].keys(), lineterminator="\n")
        w.writeheader(), w.writerows(data)


def main():
    if len(sys.argv) < 5 or sys.argv[1] not in ("outline", "points"):
        sys.exit(__doc__)
    what, meshes, team, folder = sys.argv[1:5]
    seat = np.array([float(v) for v in (Path(folder) / "seat.csv").read_text("utf-8").split("\n")[1].split(",")])
    car = Car(meshes, f"tub_{team}", seat)
    if what == "points":
        data = points(car, folder)
        write(Path(folder) / "points_vs_model.csv", data)
        for kind in ("paint", "shape"):
            e = [r["distance_cm"] for r in data if r["kind"] == kind and r["confidence"] == "high"]
            print(f"{kind}: {len(e)} high-confidence points, median {np.median(e):.2f} cm, max {max(e):.2f} cm")
        print(*(r for r in data if r["verdict"] == "OVER"), sep="\n")
        return
    photos, out = Path(sys.argv[5]), Path(sys.argv[6])
    out.mkdir(parents=True, exist_ok=True)
    views, files, data = camera.load(folder), {r["photo_id"]: r["file"] for r in camera.rows(Path(folder) / "photos.csv")}, []
    skip, old = camera.rows(Path(folder) / "outline_skip.csv"), Car(meshes, "tub", (0, 0, 0))
    for k in sys.argv[7].split(",") if len(sys.argv) > 7 else views:
        r, far = outline(car, old, views[k], Image.open(photos / files[k]).convert("RGB"), [s for s in skip if s["photo_id"] == k], out / f"{k}.jpg")
        data.append(dict(photo_id=k, **r))
        print(k, r, *far[:14])
    write(out / "outline.csv", data)


if __name__ == "__main__":
    main()
