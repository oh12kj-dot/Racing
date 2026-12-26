"""Validate the five authored GT3 section drawings without starting Blender.

Run: python tools/blender/check_gt3_coachwork.py [build/vehicles]
The optional path additionally checks the generated GLB summaries and emits a
whole-file SHA-256 in addition to the deterministic geometry hash.
"""
from copy import deepcopy
from hashlib import sha256
import json
from math import dist, isfinite
from pathlib import Path
import sys

from gt3_body import Skin
from gt3_coachwork import Coachwork, DESIGNS
from gt3_fidelity import break_line
from gt3_measured import MeasuredCoachwork


def audit_quarter(name, skin, spec):
    """Sample the side skin itself, including the routed bumper shut line."""
    rear = -skin.axle-spec["tyre"]["rear"]["radius"]-.10
    front = skin.axle+spec["tyre"]["front"]["radius"]+.10
    profile = skin.upper + [(.86,0.),(.76,0.),(.62,0.),(.39,0.),(.16,0.),(0.,0.)]
    profile += [(-u, v) for u, v in reversed(profile[1:-1])]
    panel = Skin(skin.point, profile, break_line(name, front, rear))
    # Rows 12 through 17 go from the arch shoulder to the rocker.
    # A face can be symmetric and locally regular at BOTH endpoints
    # while doubling back far enough between them to flip its highlight.
    dx = (rear-skin.tail)/100
    worst = float("inf")
    for row in range(26):
        s = (12.+row*.2)/panel.n
        xs = [panel.point(skin.tail + j*dx, s)[0] for j in range(101)]
        worst = min(worst, min(b-a for a, b in zip(xs, xs[1:]))/dx)
    assert worst > .03, (name, "folded quarter", worst)
    return round(worst, 4)


def audit(source, folder=None):
    assert set(DESIGNS) == {"crest", "flare", "ridge", "mesa", "ion"}
    for attr in ("sections", "doors", "ends", "cabin", "shoulder"):
        assert len({getattr(d, attr) for d in DESIGNS.values()}) == len(DESIGNS), attr
    for name, design in DESIGNS.items():
        path = source / f"gt3_{name}.spec.json"
        base = json.loads(path.read_text(encoding="utf-8-sig"))
        spec = deepcopy(base)
        design.prepare_visual_spec(spec)
        for key in ("tyre", "suspension", "mass"):
            assert base[key] == spec[key]
        for key, value in base["dimensions"].items():
            if not key.endswith("_overhang"):
                assert value == spec["dimensions"][key], (name, key)
        skin = Coachwork(design, spec)
        crown, header, rear_header, cowl, back, belt, wing_x, _ = design.cabin
        assert skin.tail * 1000 < wing_x < back < rear_header < header < cowl < skin.nose * 1000
        assert belt < crown and 0 < design.wing < crown * .001
        checks = 0
        for i, row in enumerate(design.sections):
            x = row[0] * .001
            assert dist(skin.curves(x), [v * .001 for v in row[1:]]) < 1.e-8
            for u, v in skin.upper:
                px, y, z = skin.point(x, u, v)
                opposite = skin.point(x, -u, v)
                assert all(isfinite(n) for n in (px, y, z))
                assert .015 < y <= crown * .001 and 0 <= z <= 1.04, (name, i, y, z)
                assert dist((px, y, -z), opposite) < 1.e-7
                checks += 1
            if i and i < len(design.sections)-1:
                eps = 1.e-6
                a, b, c = (skin.curves(p) for p in (x-eps, x, x+eps))
                assert max(abs(u+v-2*w) for u,v,w in zip(a,c,b)) / eps < .001
        # Check full front and rear projections before cutting ports. A
        # folded face can leave two overlapping surfaces despite bilateral
        # symmetry and perfect dimensions at the shoulder stations.
        for x in (skin.nose, skin.tail):
            eps = .0005
            for i in range(48):
                for j in range(48):
                    u, v = i/48., j/48.
                    y, z = skin.point(x,u,v)[1:]
                    yu, zu = skin.point(x,u+eps,v)[1:]
                    yv, zv = skin.point(x,u,v+eps)[1:]
                    jacobian = ((zu-z)*(yv-y)-(zv-z)*(yu-y)) / eps**2
                    assert jacobian > .05, (name, x, u, v, jacobian)
        report = {"stations": len(design.sections), "symmetric_pairs": checks}
        if name in ("ion", "mesa"):
            report["quarter_min_dx"] = audit_quarter(name, MeasuredCoachwork(design, spec), spec)  # the skin that ships
        if folder:
            glb = folder / f"gt_grid_{name}.glb"
            output = json.loads(glb.with_suffix(".summary.json").read_text(encoding="utf8"))
            assert output["ok"] and not output["errors"]
            assert 60000 <= output["mesh"]["triangles"] <= 250000, name
            assert abs(output["dimensions_m"]["wheelbase"] - base["dimensions"]["wheelbase"]) < .001
            assert set(("body", "glass", "roll_cage", "cockpit_seat", "steering_wheel",
                        "dash_display", "cockpit_liner", "seat_harness", "cockpit_dash")) <= set(output["parts"])
            report.update(triangles=output["mesh"]["triangles"], geometry=output["geometry_hash"],
                          sha256=sha256(glb.read_bytes()).hexdigest())
        print(name, json.dumps(report), flush=True)


if __name__ == "__main__":
    audit(Path(__file__).resolve().parents[2] / "assets/vehicles",
          Path(sys.argv[1]).resolve() if len(sys.argv)>1 else None)
