"""Inspect physical seating on exported triangles, not authoring contours.

Run in Blender: blender-launcher.exe --background --factory-startup --python
tools/blender/check_gt3_mounts.py -- build/vehicles build/contact.json
Printouts aren't captured by the MSIX launcher. Check the JSON 'ok' as well.
Use --report-only after the file paths to characterize a previous export.

A single intersection proves support, not workmanship or adequate loading.
Use a separate moving-wheel clearance check and native opposite-angle review.
"""
import json
from pathlib import Path
import sys
import traceback

import numpy as np
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_gt3_openings import load_glb


class Part:
    """Coalesce vertex splits at material/normal seams, then intersect islands."""
    def __init__(self, triangles, separate):
        self.vertices, inverse = np.unique(triangles.reshape(-1, 3).round(6),
                                           axis=0, return_inverse=True)
        rows = inverse.reshape(-1, 3).tolist()
        self.tree = BVHTree.FromPolygons(self.vertices.tolist(), rows, all_triangles=True)
        if not separate:
            return
        parent = list(range(len(self.vertices)))

        def root(i):
            while i != parent[i]:
                parent[i] = parent[parent[i]]
                i = parent[i]
            return i

        for a, b, c in rows:
            parent[root(b)] = root(a)
            parent[root(c)] = root(a)
        # E.g. the cast medallion and its supporting grille bars are
        # different continuous shells but make contact in 3D.
        for i, j in self.tree.overlap(self.tree):
            parent[root(rows[i][0])] = root(rows[j][0])
        self.face_id = [root(a) for a, b, c in rows]
        self.groups = set(self.face_id)

    def unsupported(self, targets):
        hits = {self.face_id[i] for other in targets
                for i, _ in self.tree.overlap(other.tree)}
        return len(self.groups - hits)


def audit(path):
    mesh = load_glb(path)
    checks = {
        "mirror_stems": ["body", "mirror_caps"],
        "mirror_glass": ["mirror_caps"],
        "front_canards": ["body"],
        "rocker_blades": ["body"],
        "rear_wing_stays": ["body", "rear_wing"],
        "rear_wing_endplate_l": ["rear_wing"],
        "rear_wing_endplate_r": ["rear_wing"],
        "door_handles": ["body"],
        "rear_diffuser": ["body"],
        "rear_diffuser_fins": ["rear_diffuser"],
        "door_shutlines": ["body"],
        "grille_vanes": ["main_grille_walls|body"],
        "rear_lamp_housings": ["rear_lamp_housings_bezels"],
        "rear_lamp_housings_bezels": ["body"],
        "headlamp_housings_bezels": ["body"],
        "main_grille_walls": ["body"],
        "side_duct_walls": ["body"],
        "bonnet_extractors_walls": ["body"],
        "fender_vents_walls": ["body"],
        "front_brake_duct_walls": ["body"],
        "side_duct_louvers": ["side_duct_walls"],
        "bonnet_extractors_louvers": ["bonnet_extractors_walls|body"],
        "fender_vents_louvers": ["fender_vents_walls|body"],
    }
    if path.stem.endswith(("crest", "ridge", "mesa")):
        checks["rear_wheel_duct_louvers"] = ["rear_wheel_duct_walls"]
    checks["front_brake_duct_louvers"] = ["front_brake_duct_walls"]
    if path.stem.endswith("mesa"):
        checks["mesa_lower_grille_louvers"] = ["mesa_lower_grille_walls"]
    if path.stem.endswith("ion"):
        checks["main_grille_louvers"] = ["main_grille_walls"]
        # the rain light stands in the carbon board across the open bay
        checks["rear_lamp_housings_bezels"] = ["body|rear_diffuser_fins"]
        # the slots in the engine cover belong to the roof mesh
        checks["side_duct_louvers"] = ["side_duct_walls|glass"]
        checks["roof_snorkel"] = ["glass"]  # this mesh includes the roof skin
    names = set(checks) | {p for targets in checks.values() for target in targets
                           for p in target.split("|")}
    parts = {n: Part(mesh(n), n in checks) for n in names}
    failures, counts = {}, {}
    for name, targets in checks.items():
        part = parts[name]
        counts[name] = len(part.groups)
        for target in targets:
            missing = part.unsupported([parts[p] for p in target.split("|")])
            if missing:
                failures[f"{name}->{target}"] = missing
    # Raised rubber markings and the valve aren't load-bearing; check
    # bead-to-rim contact on each corner rather than every tiny island.
    for wheel in ("fl", "fr", "rl", "rr"):
        ty = Part(mesh("tyre_"+wheel), False)
        rim = Part(mesh("wheel_"+wheel), False)
        if not ty.tree.overlap(rim.tree):
            failures[f"tyre->{wheel}"] = 1
    # Check high cage samples against the actual roof/windscreen envelope.
    # Static proxies for the animated dashboard must not be treated as the
    # instrument geometry shown by the packaged spectator.
    glass = Part(mesh("glass"), False)
    cage = np.unique(mesh("roll_cage").reshape(-1, 3), axis=0)
    gaps = []
    for x, y, z in cage[cage[:, 1] > .88]:
        hits = [p.tree.ray_cast((x, 2., z), (0., -1., 0.))[0]
                for p in (glass, parts["body"])]
        ceiling = max((v.y for v in hits if v is not None), default=0.)
        gaps.append(ceiling-y)
    if min(gaps) < -.0005:
        failures["roof"] = int(np.sum(np.asarray(gaps)<-.0005))
    return dict(failures=failures, groups=counts, cage_points=len(gaps),
                cage_clearance_mm=round(float(min(gaps)*1000), 2))


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--")+1:]
    folder, output = map(Path, args[:2])
    report = dict(ok=False, families={})
    try:
        for name in ("flare", "mesa", "crest", "ridge", "ion"):
            report["families"][name] = audit(folder/f"gt_grid_{name}.glb")
            output.write_text(json.dumps(report, indent=2), encoding="utf8")
        report["ok"] = not any(row["failures"] for row in report["families"].values())
        if not report["ok"] and "--report-only" not in args:
            raise AssertionError("Disconnected parts in exported geometry")
    except Exception:
        report["error"] = traceback.format_exc()
        raise
    finally:
        output.write_text(json.dumps(report, indent=2), encoding="utf8")
