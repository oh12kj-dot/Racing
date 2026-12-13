"""Cross-check Shipping attachment frames and helmet against the exact cooked-source GLBs.

Run: python tools/ue_build/check_gt3_cockpit.py <glb-dir> <SimAppGT3CockpitReport>
Use a normal 24-car five-family recording, with braking and shifts. The head-gap
test measures a pose along the car up axis; the separate fit test sweeps the
conservative helmet sphere. Neither is a rigid-body collision proof.
"""
import argparse
import json
import math
from pathlib import Path
import re
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'blender'))
from check_gt3_openings import load_glb


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def ring_error(vertices, joint):
    # Find the actual small cap in the forward third; do not reconstruct
    # its centre from the dimensions used by the runtime. Sharing the same
    # fitted line formula here would turn a modelling error into a pass.
    near = np.linalg.norm(vertices - joint, axis=1)
    ring = vertices[near < 2.1]
    require(len(ring) == 12, f'found {len(ring)} vertices at {joint}, expected 12')
    centre = ring.mean(axis=0)
    radius = np.linalg.norm(ring - centre, axis=1)
    require(np.max(abs(radius-1.8)) < .06, f'invalid tube radius: {radius}')
    return float(np.linalg.norm(centre-joint))


def check(directory, report):
    cfg = json.loads((HERE / 'distribution.json').read_text(encoding='utf-8'))
    count, cycle = cfg['grid_count'], cfg['grid_cycle']
    text = report.read_text(encoding='utf-8-sig')
    values = dict(re.findall(r'^([a-z_]+)=(\S+)$', text, flags=re.M))
    for key in ('cockpits', 'dash_cars', 'trim_cars', 'gear_displays'):
        require(int(values[key]) == count, f'incomplete {key}')
    for key in ('boot_pedal_gap_cm', 'boot_heelrest_gap_cm', 'rim_dash_gap_cm',
                'tunnel_panel_gap_cm', 'console_dash_gap_cm', 'instrument_front_clearance_cm',
                'shift_up_samples', 'shift_down_samples', 'pedal_brake_deg', 'pedal_throttle_deg'):
        require(0 < float(values[key]) < 1000., f'invalid {key}: {values[key]}')
    require(float(values['grip_error_cm']) < .001, 'grip drift')
    require(int(values['stay_feet']) == count*2, 'incomplete stay sleeves')
    fit = [float(v) for v in re.findall(r' head_roof_fit=(\S+)', text)]
    require(len(fit) == count and min(fit) >= 3.249, 'invalid swept roof fit')
    heights = [float(v) for v in re.findall(r'^instrument car=.+? Z=(\S+)', text, flags=re.M)]
    require(len(heights) == count and min(heights) > 0., 'display centre below wheel hub')
    cages = {}
    for name in cfg['models']:
        mesh = load_glb(directory / f'gt_grid_{name}.glb')
        cage = np.unique(mesh('roll_cage').reshape(-1, 3)[:, [0, 2, 1]]*100., axis=0)
        cages[name] = cage[cage[:, 0] > cage[:, 0].max()-5.]
    seen = set()
    errors, gaps = [], []
    for line in text.splitlines():
        if not line.startswith('cabin_mount '):
            continue
        row = dict(item.split('=', 1) for item in line.split()[1:])
        car = int(row['car'])
        require(1 <= car <= count and car not in seen, f'invalid car index {car}')
        seen.add(car)
        name = cycle[(car-1) % len(cycle)]
        for frame in ('seat', 'glass', 'cage', 'cabin'):
            scale = float(row[frame+'_scale'])
            require(abs(1.-scale) < .0001, f'{car}: {frame} is scaled {scale}')
        for frame in ('glass', 'cage'):
            require(0. <= float(row[frame+'_delta_cm']) < .001, f'{car}: detached {frame}')
        require(int(row['covered']) == int(row['vertices']) > 0, f'{car}: missing roof coverage')
        gap = float(row['head_gap_cm'])
        require(math.isfinite(gap) and 3.24 < gap < 100., f'{car}: helmet gap {gap}')
        gaps.append(gap)
        x, y, z = map(float, (row['x'], row['y'], row['z']))
        for side in (-1., 1.):
            err = ring_error(cages[name], np.array([x, y*side, z]))
            require(err < .1, f'{car} {name}: sleeve centre error {err} cm')
            errors.append(err)
    require(len(seen) == count, 'incomplete live mount rows')
    print(f'{count} cockpits, {len(errors)} stays; max ring error {max(errors)*10:.3f} mm; '
          f'min helmet/up {min(gaps):.3f} cm; min display over hub {min(heights):.3f} cm')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('glb_dir', type=Path)
    parser.add_argument('report', type=Path)
    args = parser.parse_args()
    check(args.glb_dir, args.report)
