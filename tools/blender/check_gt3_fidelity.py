"""Audit exported aero landmarks and, optionally, compare against a previous cohort.

The dimensions here are game-space acceptance envelopes, not homologation data.
Run with Python + NumPy. --baseline compares unrelated meshes bit-for-bit
on decoded triangle coordinates, not by image appearance.
"""
from argparse import ArgumentParser
from pathlib import Path
import json
import sys

import numpy as np

from check_gt3_openings import load_glb
from gt3_fidelity import BREAKS, break_line

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"ue_python"))
from build_gt3_composite import CARBON_SLOTS  # noqa: E402


# Level trailing edges measured on photographs of the real cars, millimetres
# above the road (measurements/<family>/notes.md).
LEVEL_EXIT = {"ridge": 264, "flare": 279, "crest": 346, "mesa": 327, "ion": 303}


def check_profile(family):
    # The transverse closure may sweep towards the fender but must never
    # reverse the order of neighbouring longitudinal stations.
    route = break_line(family, 1.8, -1.8)
    for joint in (-1.8, 1.8):
        x = np.linspace(joint-.44, joint+.44, 221)
        for u in np.linspace(0., 1., 24):
            values = [route(q, u, 1.) for q in x]
            assert np.min(np.diff(values)) > 0., (family, joint, u)
            assert route(joint,-u,1.) == route(joint,u,1.)
            assert route(joint,u,.3) == joint


def measure(read):
    floor = read("rear_diffuser").reshape(-1, 3)
    blade = read("rear_diffuser_fins").reshape(-1, 3)
    stays = read("rear_wing_stays").reshape(-1, 3)

    def aft_height(points):
        return round(points[np.argmin(points[:, 0]), 1]*1000)

    width = max(abs(floor[:, 2]))
    centre = aft_height(floor[abs(floor[:, 2]) < .010])
    edges = [aft_height(floor[floor[:, 2]*side > .999*width]) for side in (-1,1)]
    stay_width = [round(1000*np.ptp(stays[stays[:, 2]*side > 0., 2])) for side in (-1,1)]
    return dict(exit_mm=centre, corner_mm=edges, upright_span_mm=stay_width,
                fin_base_mm=round(1000*blade[:,1].min()))


def check(folder, family, baseline):
    file = f"gt_grid_{family}.glb"
    read = load_glb(folder/file)
    metrics = measure(read)
    left, right = metrics["corner_mm"]
    if family in LEVEL_EXIT:
        assert abs(metrics["exit_mm"]-LEVEL_EXIT[family]) <= 15, (family,metrics)
        assert abs(left-right) <= 1 and abs(left-metrics["exit_mm"]) <= 15, (family,metrics)
    else:
        assert 125 <= metrics["exit_mm"] <= 195, (family,metrics)
        assert abs(left-right) <= 1 and left > metrics["exit_mm"]+25, (family,metrics)
    left, right = metrics["upright_span_mm"]
    assert abs(left-right) <= 1 and 65 <= left <= 120, (family,metrics)
    assert metrics["fin_base_mm"] >= 40, (family,metrics)
    for part, slot in CARBON_SLOTS.items():
        assert read(part,{slot}).size > 0, (family,part,slot)
    if baseline:
        old = load_glb(baseline/file)
        metrics["baseline"] = measure(old)
        for part in ("glass", "roll_cage", "rear_wing",
                     "steering_wheel", "dash_display", "cockpit_seat", "tyre_fl", "tyre_fr",
                     "tyre_rl", "tyre_rr"):
            assert np.array_equal(read(part),old(part)), (family,part)
        # The emitting faces follow the re-tessellated shell in depth.
        # Their projected pattern and emitter triangle count must not change.
        for part in ("headlamp_elements","rear_lamps"):
            a,b = read(part),old(part)
            assert np.array_equal(a[:,:,1:],b[:,:,1:]), (family,part)
            delta = float(np.max(np.abs(a[:,:,0]-b[:,:,0]))*1000.)
            assert delta < 1., (family,part,delta)
            metrics[part+"_reseat_mm"] = round(delta,3)
    return metrics


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--baseline", type=Path)
    args = parser.parse_args()
    for name in BREAKS:
        check_profile(name)
        print(name,json.dumps(check(args.directory,name,args.baseline)))
