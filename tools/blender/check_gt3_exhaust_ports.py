"""Check the exported GT3 exhaust mouths for body intrusion."""
import json
import math
from pathlib import Path
import sys

import numpy as np

from check_gt3_openings import facing_depth, load_glb


def check_ports(directory):
    result = {}
    expected = {"crest": 2, "flare": 2, "ridge": 1, "mesa": 2, "ion": 2}
    for name, count in expected.items():
        mesh = load_glb(directory / f"gt_grid_{name}.glb")
        body = mesh("body")
        metal = mesh("exhaust_surrounds").reshape(-1, 3)
        ports = []
        for side in (-1, 1):
            flank = metal[metal[:, 2] * side > 0]
            if len(flank):
                ports.append((0, -1, flank) if name in ("flare", "ion") else (2, side, flank))
        assert len(ports) == count, (name, len(ports))
        result[name] = []
        for axis, direction, vertices in ports:
            outward = (vertices[:, axis] * direction).max()
            tip = vertices[vertices[:, axis] * direction >= outward - .010]
            dims = [i for i in range(3) if i != axis]
            hi, lo = tip[:, dims].max(axis=0), tip[:, dims].min(axis=0)
            center, radii = (hi + lo) / 2, (hi - lo) / 2
            assert min(radii) > .020, (name, radii)
            disk = [(0., 0.)] + [(f * math.cos(a * math.tau / 16), f * math.sin(a * math.tau / 16))
                                 for f in (.35, .65) for a in range(16)]
            clear = 0
            for p in disk:
                origin = np.zeros(3)
                origin[axis] = 3 * direction
                origin[dims] = center + radii * np.asarray(p)
                clear += int(facing_depth(body, origin, axis, direction) >= 3 - outward - .007)
            print(name, axis, direction, clear, len(disk), flush=True)
            assert clear == len(disk), (name, axis, direction, clear, len(disk))
            result[name].append(dict(axis=axis, direction=direction, clear=clear, samples=len(disk)))
    return result


if __name__ == "__main__":
    directory = Path(sys.argv[1]).resolve()
    result = check_ports(directory)
    (directory / "ports.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf8")
