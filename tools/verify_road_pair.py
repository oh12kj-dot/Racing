"""Reproject registered 982 and G87 outlines, no network or photographs required.

Run with Python 3 + numpy. Optional --mesh-dir uses fresh car-local QA dumps
instead of the rounded model rails in the JSON. See docs/road-pair-982-g87.md.
"""
import argparse
import hashlib
import json
from pathlib import Path

import numpy as np


def project(view, xyz):
    p = np.array(xyz, dtype=float)
    p[:, 1] *= view.get('mirror_y', 1)
    if 'matrix' in view:
        m = np.array(view['matrix'])
        return p @ m[:, :3].T + m[:, 3]
    if 'plate' in view:
        cx, cy, ref_x, ref_z, scale, f, slope = view['plate']
        x, y, z = p.T
        r = f / (f / scale + ref_x - x)
        return np.c_[cx + y*r, cy - (z-ref_z)*r + slope*(ref_x-x)]

    # Camera is off-axis: rotate the central ray to the projected axle datum.
    yaw, pitch, roll, distance, scale, u, v = view['pose']
    pp = view['principal']
    y, e, r = np.radians([yaw, pitch, roll])
    c, s = np.cos, np.sin
    back = np.array([c(y)*c(e), s(y)*c(e), s(e)])
    right = np.array([-s(y), c(y), 0])
    down = np.cross(right, back)
    camera = np.array([right*c(r)-down*s(r), right*s(r)+down*c(r), -back])
    f = distance * scale
    ray = np.array([u - pp[0], v - pp[1], f])
    a, b, z = ray / np.linalg.norm(ray)
    skew = np.array([[0., 0., a], [0., 0., b], [-a, -b, 0.]])
    rotate = np.eye(3) + skew + (skew @ skew) / (1 + z)
    q = ((p - [0., 0., 70.]) @ camera.T + [0., 0., distance]) @ rotate.T
    return pp + f*q[:, :2]/q[:, 2:]


def rails(dataset, series, car, part, mesh_dir=None):
    result = []
    for key in dataset['rails'][series][car][part]:
        entry = dataset['geometry'][key]
        if mesh_dir is None:
            points = np.array(entry['mm100'], dtype=float) / 1000.
        else:
            which, start, count = entry['slice']
            # int32 vertex count, int32 index count; xyz, normal, rgba as f64.
            path = mesh_dir / which
            points = np.fromfile(path, '<f8', count * 10, offset=8+start*80)
            points = points.reshape(count, 10)[:, :3]
            if not np.allclose(points, np.array(entry['mm100']) / 1000., atol=.001, rtol=0):
                raise ValueError(f'{key}: QA topology or positions changed; check slice')
        if entry['closed']:
            points = np.vstack([points, points[0]])
        result.append(points)
    return result


def nearest(view, marks, curves):
    # Each hand pick contributes once, not once per tessellation vertex.
    uv = [project(view, q) for q in curves]
    a = np.vstack([q[:-1] for q in uv])
    e = np.vstack([np.diff(q, axis=0) for q in uv])
    delta = np.array(marks)[:, None, :] - a
    along = (delta * e).sum(2) / np.maximum((e*e).sum(1), 1e-12)
    residual = delta - e*np.clip(along[..., None], 0, 1)
    winner = np.linalg.norm(residual, axis=2).argmin(axis=1)
    return np.array(marks) - residual[np.arange(len(winner)), winner]


def secant(view, marks, curves, start, end):
    """Fixed landmark secant. Positive angles rise to the right of the image."""
    def angle(p):
        x, y = p[1] - p[0]
        return np.degrees(np.arctan2(-y, x))

    targets = np.array(marks)[[start, end]]
    measured = nearest(view, targets, curves)
    return np.array([angle(targets), angle(measured)])



def measures(view, marks, curves):
    errors = np.linalg.norm(nearest(view, marks, curves) - marks, axis=1)
    return np.percentile(errors, [50, 90, 100])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--mesh-dir', type=Path)
    parser.add_argument('--baseline-dir', type=Path)
    parser.add_argument('--check-header', action='store_true',
                        help='also require the header to match the measured version')
    args = parser.parse_args()
    data = json.loads((Path(__file__).resolve().parents[1] /
                       'docs/road-pair-982-g87.json').read_text(encoding='utf-8'))
    if args.check_header:
        header = Path(__file__).resolve().parents[1] / 'ue/Source/RaceSpectator/RoadNewCoupeArt.h'
        content = header.read_bytes().replace(b'\r\n', b'\n')
        if hashlib.sha256(content).hexdigest() != data['model_source']['header_lf_sha256']:
            raise ValueError('Header changed; register fresh contours before claiming these measurements')
    print('view       part          N       baseline px        rebuilt px  (median p90 max)')
    for name, view in data['views'].items():
        for part, marks in view['points'].items():
            result = []
            for version, folder in [('base', args.baseline_dir), ('new', args.mesh_dir)]:
                curves = rails(data, version, view['car'], part, folder)
                values = measures(view, marks, curves)
                expect = view['errors'][part][version]
                if not np.allclose(values, expect, atol=.04, rtol=0):
                    raise ValueError(f'{name} {part} {version}: {values} != {expect}')
                result += [f'{v:6.2f}' for v in values]
            turn = view.get('angle_indices', {}).get(part)
            if turn:
                ref, fit = secant(view, marks, curves, *turn)
                result.append(f'  angle ref {ref:+.1f} new {fit:+.1f} deg')
            print(f'{name:10} {part:12} {len(marks):3} ' + ' '.join(result))


if __name__ == '__main__':
    main()
