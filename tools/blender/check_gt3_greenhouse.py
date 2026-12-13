"""Check exported race cars, in metres. Run with the fresh distribution GLB folder.

Compare the glass faces from the GLB, not the authoring profile: this exercises
material assignment, mirroring, triangulation and conversion to Y-up together.
"""
import json
from pathlib import Path
import sys

import numpy as np

from check_gt3_openings import load_glb


def slice_z(faces, section):
    """Segments of the longitudinal section. Half-open rule at vertices."""
    edges = np.roll(faces, -1, axis=1)
    mask = (faces[:, :, 2] > section) != (edges[:, :, 2] > section)
    a, b = faces[mask], edges[mask]
    u = ((section - a[:, 2]) / (b[:, 2] - a[:, 2]))[:, None]
    points = a[:, :2] + (b[:, :2] - a[:, :2]) * u
    return points.reshape(-1, 2, 2)


def intersections(wall, skin):
    def cross(p, q):
        return p[..., 0] * q[..., 1] - p[..., 1] * q[..., 0]

    a, b = wall[:, None, 0], skin[None, :, 0]
    u, v = wall[:, None, 1] - a, skin[None, :, 1] - b
    det = cross(u, v)
    with np.errstate(divide="ignore", invalid="ignore"):
        s, t = cross(b-a, v) / det, cross(b-a, u) / det
    hit = (s >= -1.e-6) & (s <= 1.000001) & (t >= -1.e-6) & (t <= 1.000001)
    return a[:, 0][np.where(hit)[0]] + u[:, 0][np.where(hit)[0]] * s[hit, None]


def check_pressure_wall(path, dam, body):
    """Require a continuous pressure wall, not just a lip at the right height."""
    nose = body[(body[:, :, 0].max(1) > body[:, :, 0].max() - .48)
                & (body[:, :, 1].min(1) < .17)]
    for section in np.linspace(-.45, .45, 13):
        skin, wall = slice_z(nose, section), slice_z(dam, section)
        # Find connected segments in the pressure wall that run down
        # into the blade. Ignore unsupported slabs touching only the nose.
        nodes = np.rint(wall * 1.e5).astype(int)
        low = {tuple(p) for pair in nodes for p in pair if p[1] <= 5000}
        last = -1
        while len(low) != last:
            last = len(low)
            for a, b in nodes:
                if tuple(a) in low or tuple(b) in low:
                    low.update((tuple(a), tuple(b)))
        grounded = wall[np.array([tuple(a) in low for a, _ in nodes], dtype=bool)]
        hits = intersections(grounded, skin)
        assert len(hits) >= 2 and np.ptp(hits[:, 0]) >= .025, (path, "splitter gap", section)


def audit(path):
    summary = json.loads(path.with_suffix(".summary.json").read_text(encoding="utf8"))
    assert summary["ok"] and 60_000 <= summary["mesh"]["triangles"] <= 250_000, path
    read = load_glb(path)
    glass = read("glass", {"M_Glass"})
    assert len(glass) and np.isfinite(glass).all(), path
    a, b, c = glass.transpose(1, 0, 2)
    n = np.cross(b - a, c - a)
    area2 = np.linalg.norm(n, axis=1)
    assert (area2 > 1e-9).all(), (path, "degenerate glass")
    n /= area2[:, None]
    center = glass.mean(axis=1)
    # Side glazing only. Exclude the wraparound screen corners and the
    # opaque belt flange. A downturned window reflects the ground as a band.
    side = (np.abs(center[:, 2]) > .54) & (np.abs(n[:, 2]) > .68)
    assert side.sum() > 100 and n[side, 1].min() >= -.01, (path, "downturned glass")
    assert (center[side, 2]*n[side, 2] > 0.).mean() > .995, (path, "inward glass")
    # Material seams may split nodes but should preserve mirror symmetry.
    xyz = np.rint(glass.reshape(-1, 3)*10_000).astype(int)
    assert set(map(tuple, xyz)) == set(map(tuple, xyz * [1, 1, -1])), (path, "asymmetric glass")
    dam = read("front_splitter")
    # Original 110 mm proxy fits only the old common fascia. Look for
    # real cross-section intersections on both walls of the actual dam.
    check_pressure_wall(path, dam, read("body"))
    assert len(read("glass", {"M_Carbon"})) and len(read("cabin_sill_join"))
    if path.stem == "gt_grid_ion":
        vents = read("bonnet_extractors_core")
        assert (np.abs(vents[:, :, 2]) > .02).all(), "Missing centre spine"
        assert (vents[:, :, 2].min(1)*vents[:, :, 2].max(1) > 0).all()
    return {
        "triangles": summary["mesh"]["triangles"],
        "glazing_area_m2": round(float(area2.sum()*.5), 3),
        "side_glass_faces": int(side.sum()),
        "min_up_component": round(float(n[side, 1].min()), 4),
    }


if __name__ == "__main__":
    directory = Path(sys.argv[1])
    models = ("crest", "flare", "ridge", "mesa", "ion")
    print(json.dumps({n: audit(directory / f"gt_grid_{n}.glb") for n in models}, indent=2))
