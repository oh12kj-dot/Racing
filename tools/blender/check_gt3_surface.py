"""Read visual landmarks in the shipped asset coordinate system (millimetres).

This checks the GLB, not the mathematical surface or camera-dependent pixels.
An old export can be inspected with --report-only; no imported references.
"""
from argparse import ArgumentParser
from pathlib import Path
import json
import math

import numpy as np

from check_gt3_openings import load_glb, facing_depth
from gt3_surface import LATCHES


def audit(path, family, report_only=False):
    read = load_glb(path)
    paint = read("body", {"M_Body", "M_GridAccent"})
    catches = read("body", {"M_RearSatinInsert", "M_GridDuct"})
    fascia = read("main_grille_walls").reshape(-1,3)
    wing = read("rear_wing").reshape(-1,3)

    def skin_y(geometry, x, z):
        # The highest vertical ray intersection under a specific XY landmark.
        return 2.-facing_depth(geometry, np.array([x,2.,z]),1,1)

    xc, lateral, half_len, _, angle = LATCHES[family]
    rises = []
    for sign in (-1,1):
        x = xc+.64*half_len*math.cos(angle)
        z = sign*(lateral+.64*half_len*math.sin(angle)+.0007)
        patch = paint[(paint[:,:,0] > 1.65).any(axis=1)]
        y = skin_y(patch, x, z)
        mount = skin_y(catches, x, z)
        rises.append(round(1000*(mount-y), 2) if math.isfinite(mount-y) else None)
    bonnet = skin_y(paint, 2.0531, .0743)
    # Longitudinal separation of the outboard and centre upper tail skin.
    corners = []
    body = read("body")
    patch = body[(body[:,:,0] < -1.6).any(axis=1)]
    # the Huracan is open at the height of the others' bumpers; read it under its tail edge
    height = .815 if family == "ion" else .6207
    for z in (.0293,.6827):
        corners.append(facing_depth(patch, np.array([-3.,height,z]),0,-1))
    sweep = corners[1] - corners[0]
    wing_top = wing[:,1].max()
    metrics = dict(wing_top_mm=round(1000*wing_top),
                   grille_wall_height_mm=round(1000*np.ptp(fascia[:,1])),
                   nose_mm=round(1000*bonnet) if math.isfinite(bonnet) else None,
                   tail_sweep_mm=round(1000*sweep) if math.isfinite(sweep) else None,
                   latch_reveal_mm=rises)
    if family == "ion":
        snorkel = read("roof_snorkel").reshape(-1,3)
        metrics["intake_spine_extent_mm"] = round(1000*np.ptp(snorkel[:,0]))
    if not report_only:
        assert all(v is not None and .5 < v < 3.5 for v in rises), (family, metrics)
        assert abs(rises[0]-rises[1]) < .15
        # the Huracan carries its wing low: 110 cm above the road on two photographs
        assert (1.07 if family == "ion" else 1.13) < wing_top < 1.42, (family,metrics)
        assert np.isfinite(bonnet) and 0. < sweep < .25, metrics
        if family == "ion":
            assert metrics["intake_spine_extent_mm"] > 800
        if family == "ridge":
            # The kidney opening measures about 455 mm on the front photograph;
            # its liner starts just inside the rolled edge.
            assert 405 <= metrics["grille_wall_height_mm"] <= 460
    return metrics


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--report-only", action="store_true")
    args = parser.parse_args()
    for name in LATCHES:
        file = args.directory/f"gt_grid_{name}.glb"
        print(name, json.dumps(audit(file,name,args.report_only)), flush=True)
