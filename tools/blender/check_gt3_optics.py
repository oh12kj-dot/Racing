"""Inspect the exported GLB along the optical axes, without Blender or UE.

Usage: python tools/blender/check_gt3_optics.py build/vehicles
Sample by projected luminous area, not triangle density (a faceted reflector
can have many tiny, edge-on triangles). Auxiliary grille/duct emitters are
outside the covered projector envelope and must not be counted as missing glass.
"""
import json
from pathlib import Path


import numpy as np

from check_gt3_openings import load_glb


class OpticalPlane:
    def __init__(self, triangles):
        a, b, c = triangles.transpose(1, 0, 2)
        u, v = b - a, c - a
        d = u[:, 1] * v[:, 2] - u[:, 2] * v[:, 1]
        keep = np.abs(d) > 1.e-12
        self.a, self.u, self.v = a[keep], u[keep], v[keep]
        self.det = d[keep]
        self.lo = triangles[keep, :, 1:].min(1)
        self.hi = triangles[keep, :, 1:].max(1)

    def rays(self, count):
        cdf = np.cumsum(np.abs(self.det))
        ids = np.searchsorted(cdf, (np.arange(count)+.5) * cdf[-1] / count)
        # Use distinct sample locations even if a broad planar light
        # bar is made of just a few large triangles.
        idx = np.arange(count)[:, None] + .5
        s = np.sqrt(np.mod(idx * .7548776662466927, 1.))
        t = np.mod(idx * .5698402909980532, 1.)
        return self.a[ids] + s * ((1.-t)*self.u[ids] + t*self.v[ids])

    def depth(self, q, sign):
        idx = ((self.lo[:, 0] <= q[1]) & (self.hi[:, 0] >= q[1])
               & (self.lo[:, 1] <= q[2]) & (self.hi[:, 1] >= q[2]))
        a, u, v, d = self.a[idx], self.u[idx], self.v[idx], self.det[idx]
        delta = q - a
        s = (delta[:, 1]*v[:, 2] - delta[:, 2]*v[:, 1]) / d
        t = (u[:, 1]*delta[:, 2] - u[:, 2]*delta[:, 1]) / d
        inside = (s >= 0.) & (t >= 0.) & (s+t <= 1.)
        x = (a[:, 0]+u[:, 0]*s+v[:, 0]*t) * sign
        return x[inside].max(initial=-np.inf)


def check(path):
    mesh = load_glb(path)
    result = {}
    for front in (True, False):
        sign = 1 if front else -1
        part = "headlamp" if front else "rear_lamp"
        emitters = mesh("headlamp_elements" if front else "rear_lamps")
        covers = mesh(part + "_covers")
        if front:
            # The three additional groups sit below, or inboard of,
            # the main lens. Use the bounds on one side at a time.
            outer = covers[covers[:, :, 2].mean(1) > 0.]
            c = emitters.mean(1)
            emitters = emitters[(c[:, 1] > outer[:, :, 1].min())
                                & (np.abs(c[:, 2]) > outer[:, :, 2].min())]
        blockers = [mesh("body"), mesh(part + "_housings"),
                    mesh(part + "_housings_bezels")]
        if front:
            blockers.append(mesh("headlamp_reflectors"))
        blockers = [OpticalPlane(t[(sign*t[:, :, 0]).max(1) > 1.4]) for t in blockers]
        lamp, lens = map(OpticalPlane, (emitters, covers))
        points = lamp.rays(512)
        gaps, obscured = [], np.zeros(len(blockers), dtype=int)
        for q in points:
            led = lamp.depth(q, sign)
            gaps.append(lens.depth(q, sign) - led)
            for i, blocker in enumerate(blockers):
                obscured[i] += int(blocker.depth(q, sign) > led + .0005)
        covered = np.asarray(gaps)
        result[part] = dict(sample_count=len(points), covered=int((covered > .0003).sum()),
                            body_occlusion=int(obscured[0]), optical_trim=obscured[1:].tolist(),
                            median_air_mm=round(float(np.median(covered))*1000, 2),
                            minimum_air_mm=round(float(covered.min())*1000, 2))
    return result


if __name__ == "__main__":
    from argparse import ArgumentParser

    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--report-only", action="store_true", help="measure a historic GLB without gating")
    args = parser.parse_args()
    for family in ("crest", "flare", "ridge", "mesa", "ion"):
        path = args.folder / f"gt_grid_{family}.glb"
        metrics = check(path)
        print(path.stem, json.dumps(metrics), flush=True)
        if not args.report_only:
            for label, result in metrics.items():
                assert result["covered"] == result["sample_count"], (family, label, result)
                assert result["body_occlusion"] == 0, (family, label, result)
                assert not any(result["optical_trim"][:2]), (family, label, result)
                assert sum(result["optical_trim"][2:]) <= .02 * result["sample_count"], (family, label, result)
                assert result["minimum_air_mm"] >= 1., (family, label, result)
                assert result["median_air_mm"] >= (10. if label == "headlamp" else 3.5), (family, label, result)
