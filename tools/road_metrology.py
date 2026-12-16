"""Audit independently traced photographs and native Race Spectator frames.

Input is CSV pixel annotations and a catalog of image identities; image bytes
are intentionally not read or bundled. A view is registered with a rotation,
uniform scale and translation, never an anisotropic warp. The result describes
the projection, not a 3-D measurement. In particular do not infer aperture
depth or a face-normal 3D angle from one frontal photo.
"""
from __future__ import annotations

import argparse
import csv
from dataclasses import dataclass
import json
from math import atan2, degrees, hypot, isfinite, sqrt
from pathlib import Path
from typing import Iterable


@dataclass(frozen=True)
class Mark:
    x: float
    y: float
    sigma: float

    def __post_init__(self) -> None:
        if not all(isfinite(v) for v in (self.x, self.y, self.sigma)) or self.sigma <= 0:
            raise ValueError(f"Invalid pixel annotation {self}")


@dataclass(frozen=True)
class Frame:
    x0: float
    y0: float
    ex: float
    ey: float
    scale_px: float

    def transform(self, p: Mark) -> Mark:
        dx, dy = p.x - self.x0, p.y - self.y0
        return Mark((dx * self.ex + dy * self.ey) / self.scale_px,
                    (dx * self.ey - dy * self.ex) / self.scale_px, p.sigma / self.scale_px)


def read_marks(paths: Iterable[Path]) -> dict[str, dict[str, Mark]]:
    out: dict[str, dict[str, Mark]] = {}
    for path in paths:
        with path.open(encoding="utf-8-sig", newline="") as s:
            for row in csv.DictReader(s):
                p = Mark(float(row["x_px"]), float(row["y_px"]), float(row["sigma_px"]))
                group = out.setdefault(row["source_id"], {})
                label = row["landmark"]
                if label in group:
                    raise ValueError(f"Duplicate mark {row['source_id']}/{label}")
                group[label] = p
    return out


def register(points: dict[str, Mark], view: str, body_datum: bool = False) -> Frame:
    if view == "oblique":
        # The projected visible axle span is a reproducible image scale,
        # NOT the wheelbase in the photograph. Oblique is holdout only.
        a, b = (points[f"frame.near_{end}_hub"] for end in ("rear", "front"))
        scale_ends = (a, b)
    elif view == "front" and body_datum:
        a, b = points["frame.body_left"], points["frame.body_right"]
        scale_ends = (a, b)
    else:
        a, b = points["frame.left"], points["frame.right"]
        scale_ends = ((points["frame.body_left"], points["frame.body_right"])
                      if view == "front" else (a, b))
    dx, dy = b.x - a.x, b.y - a.y
    span = hypot(dx, dy)
    if span < 25:
        raise ValueError(f"{view} frame anchors too close")
    # The active direction may be reversed for a right-facing or left-facing
    # profile. Up is still project-image up, never inferred from the contour.
    ex, ey = dx / span, dy / span
    if ex < 0:
        ex, ey = -ex, -ey
    l, r = scale_ends
    scale = abs((r.x - l.x) * ex + (r.y - l.y) * ey)
    if scale < 25:
        raise ValueError(f"{view} frame scale too small")
    center_x = (l.x + r.x) / 2
    center_y = (l.y + r.y) / 2
    if view == "side" and not body_datum and "frame.ground" not in points:
        raise ValueError("Side view needs a discernible ground mark or documented origin")
    base = None if body_datum else points.get("frame.ground")
    base = base or Mark((a.x + b.x) / 2, (a.y + b.y) / 2, (a.sigma + b.sigma) / 2)
    # Translate the horizontal origin to the midpoint of the stated scale;
    # translate vertically to ground at that same abscissa.
    z0 = (base.x - center_x) * ey - (base.y - center_y) * ex
    return Frame(center_x + z0 * ey, center_y - z0 * ex, ex, ey, scale)


def standardize(points: dict[str, Mark], view: str, toward: int, body_datum: bool) -> dict[str, Mark]:
    if toward not in (-1, 1):
        raise ValueError("toward must be -1 or +1")
    frame = register(points, view, body_datum)
    return {name: Mark(toward * q.x, q.y, q.sigma)
            for name, point in points.items() if not name.startswith("frame.")
            for q in [frame.transform(point)]}


def mean(v: Iterable[float]) -> float:
    v = list(v)
    return sum(v) / len(v) if v else 0.


def pair_errors(real: dict[str, Mark], sim: dict[str, Mark]) -> dict[str, object]:
    groups: dict[str, list[tuple[str, Mark, Mark]]] = {}
    for k in sorted(real.keys() & sim.keys()):
        groups.setdefault(k.partition(".")[0], []).append((k, real[k], sim[k]))
    return {k: {
        "count": len(rows),
        "rmse_pct_scale": round(100 * sqrt(mean((a.x-b.x)**2+(a.y-b.y)**2 for _, a,b in rows)), 3),
        "mean_delta_xy_pct_scale": [round(100 * mean(a.x-b.x for _,a,b in rows), 3),
                                    round(100 * mean(a.y-b.y for _,a,b in rows), 3)],
        "marks": [{"name": n, "real": [round(a.x,5), round(a.y,5)],
                   "sim": [round(b.x,5), round(b.y,5)],
                   "e_pct_scale": round(100 * hypot(a.x-b.x, a.y-b.y), 3),
                   "sigma_annotation_pct_scale": round(100 * hypot(a.sigma,b.sigma), 3)}
                  for n,a,b in rows],
    } for k, rows in sorted(groups.items())}


def heading(p: Mark, q: Mark) -> float:
    # Signed edge angle, degrees from horizontal in this projection.
    return degrees(atan2(q.y - p.y, q.x - p.x))


def angular_error(ref: float, candidate: float) -> float:
    return abs((candidate - ref + 180) % 360 - 180)


def edges(points: dict[str, Mark], keys: list[str]) -> dict[tuple[str, str], tuple[float, float]]:
    return {(a,b): (heading(points[a], points[b]),
                    hypot(points[b].x - points[a].x, points[b].y - points[a].y))
            for a,b in zip(keys, keys[1:] + keys[:1], strict=True) if a in points and b in points}


def audit(catalog: dict, table: dict[str, dict[str, Mark]]) -> dict[str, object]:
    reports: dict[str, object] = {}
    for pair in catalog.get("comparisons", []):
        source, against = pair["reference"], pair["simulation"]
        real_spec, sim_spec = (catalog["sources"][i] for i in (source, against))
        view = real_spec["view"]
        if sim_spec["view"] != view or real_spec["car"] != sim_spec["car"]:
            raise ValueError(f"Attempt to compare mismatched views or models {source} {against}")
        for key, spec in [(source, real_spec), (against, sim_spec)]:
            for name, point in table[key].items():
                w,h = spec["size_px"]
                if not (0 <= point.x < w and 0 <= point.y < h):
                    raise ValueError(f"{key}: annotated point outside image: {name} {point}")
        body_datum = pair.get("origin") in ("body_line", "hub_line")
        real = standardize(table[source], view, real_spec.get("toward", 1), body_datum)
        sim = standardize(table[against], view, sim_spec.get("toward", 1), body_datum)
        groups = pair_errors(real, sim)
        extra = {}
        for k, contour in pair.get("contours", {}).items():
            ea, eb = edges(real, contour), edges(sim, contour)
            vals = [{"from": a, "to": b,
                     "actual_deg": round(ea[(a,b)][0], 2),
                     "sim_deg": round(eb[(a,b)][0], 2),
                     "e_deg": round(angular_error(ea[(a,b)][0], eb[(a,b)][0]), 2),
                     "actual_span_pct": round(ea[(a,b)][1]*100, 3),
                     "sim_span_pct": round(eb[(a,b)][1]*100, 3)}
                     for a,b in ea if (a,b) in eb]
            if vals:
                extra[k] = vals
        reports[pair["id"]] = {
            "car": real_spec["car"], "view": view,
            "reference": source, "simulation": against,
            "reference_frame_scale_px": round(register(table[source], view, body_datum).scale_px, 3),
            "simulation_frame_scale_px": round(register(table[against], view, body_datum).scale_px, 3),
            "reference_limits": real_spec.get("camera_limit"),
            "purpose": pair.get("purpose", "fit"),
            "origin": pair.get("origin", "ground_or_hub_midpoint"),
            "groups": groups, "contour_edges": extra,
            "unpaired_reference_marks": sorted(real.keys()-sim.keys()),
            "unpaired_simulation_marks": sorted(sim.keys()-real.keys()),
            "depth_from_this_pair": None,
        }
    return reports


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("catalog", type=Path)
    p.add_argument("marks", type=Path, nargs="+")
    p.add_argument("--out", type=Path)
    opt = p.parse_args()
    cat = json.loads(opt.catalog.read_text(encoding="utf-8"))
    report = json.dumps(audit(cat, read_marks(opt.marks)), ensure_ascii=False, indent=2) + "\n"
    if opt.out:
        opt.out.write_text(report, encoding="utf-8")
    else:
        print(report, end="")


if __name__ == "__main__":
    main()
