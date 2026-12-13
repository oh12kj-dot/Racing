"""Check exported race cars, in metres. Run with the fresh distribution GLB folder.

Compare the glass faces from the GLB, not the authoring profile: this exercises
material assignment, mirroring, triangulation and conversion to Y-up together.
"""
import json
from pathlib import Path
import sys

import numpy as np

from check_gt3_openings import load_glb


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
    # The pressure wall must span the gap in the centre and on both
    # quarter-width sections, not just touch two outboard canards.
    z = dam[:, :, 2]
    for section in (-.45, 0., .45):
        mask = (z.min(1) <= section) & (z.max(1) >= section)
        assert ((dam[mask, :, 1].min(1) < .08) &
                (dam[mask, :, 1].max(1) > .11)).any(), (path, "splitter gap", section)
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
