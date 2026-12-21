"""Run with Blender: blender -b --python audit_wheel_clearance.py -- STATEMENT
Required args after --: --glbs PATH --specs PATH --helper PATH --out PATH.
The helper path is the directory containing gt3_wheelhouse.py.
"""
import argparse
import collections
import json
import math
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--glbs', type=Path, required=True)
parser.add_argument('--specs', type=Path, required=True)
parser.add_argument('--helper', type=Path, required=True)
parser.add_argument('--out', type=Path, required=True)
parser.add_argument('--detailed', type=Path)
parser.add_argument('--models', nargs='+', default=['crest', 'flare', 'ridge', 'mesa', 'ion'])
parser.add_argument('--legacy-body-scale', action='store_true')
args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:])
sys.path.insert(0, str(args.helper.resolve()))
from gt3_wheelhouse import wheelhouses

WHEEL_PARTS = ('tyre_', 'wheel_', 'rim_', 'caliper_', 'brake_', 'rotor_')
ANGLES = (-.5, *map(math.radians, (-25, -20, -15, -10, 0, 10, 15, 20, 25)), .5)
summary = {}
detail = {}

def mesh_geometry(obj):
    obj.data.calc_loop_triangles()
    return ([obj.matrix_world @ vertex.co for vertex in obj.data.vertices],
            [tuple(face.vertices) for face in obj.data.loop_triangles])

def bvh(vertices, faces):
    return BVHTree.FromPolygons(vertices, faces, all_triangles=True)

for family in args.models:
    spec = json.loads((args.specs / f'gt3_{family}.spec.json').read_text(encoding="utf-8"))
    wf, wr = wheelhouses(spec)
    wb = spec['dimensions']['wheelbase']
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str((args.glbs / f'gt_grid_{family}.glb').resolve()))
    scene = {o.name: mesh_geometry(o) for o in bpy.context.scene.objects if o.type == 'MESH'}
    tyres = {name: geom for name, geom in scene.items() if name.startswith('tyre_')}
    if set(tyres) != {'tyre_fl', 'tyre_fr', 'tyre_rl', 'tyre_rr'}:
        raise RuntimeError(f'{family}: expected FL, FR, RL, RR tyres, got {list(tyres)}')
    sx = wb / 2.75 if args.legacy_body_scale else 1.
    static = {name: bvh([Vector((p.x*sx, p.y, p.z)) for p in vertices], faces)
              for name, (vertices, faces) in scene.items() if not name.startswith(WHEEL_PARTS)}
    rows = []
    for name, (vertices, faces) in tyres.items():
        well = wf if name[5] == 'f' else wr
        hub = Vector((min(v[i] for v in vertices) + max(v[i] for v in vertices)) / 2 for i in range(3))
        angles = tuple(a * well.steer / .5 for a in ANGLES) if well.steer else (0.,)
        for angle in angles:
            rotation = Matrix.Rotation(angle, 3, 'Z')
            for lift in (-.025, -.01, 0., .01, .02, .03, well.bump):
                scan = bvh([hub + rotation @ (p-hub) + Vector((0, 0, lift)) for p in vertices], faces)
                hits = {part: len(pairs) for part, tree in static.items() if (pairs := scan.overlap(tree))}
                rows.append({'corner': name[5:], 'steer_deg': round(math.degrees(angle), 4),
                             'lift_mm': round(lift * 1000, 4), 'intersections': hits})
    detail[family] = rows
    static_rows = [r for r in rows if r['steer_deg'] == 0. and r['lift_mm'] == 0.]
    # The Blender legacy placeholder is explicitly invisible in GT3Cockpit::Bind
    # in the shipping app. Runtime cockpit components require their own validation.
    runtime_hidden = {'cockpit_dash'}
    n_visible = sum(bool(r['intersections'].keys() - runtime_hidden) for r in rows)
    summary[family] = {
        'body_scale_x': sx,
        'upper_jounce_mm': [round(w.bump * 1000, 4) for w in (wf, wr)],
        'rest_poses': len(static_rows),
        'rest_poses_overlapping': sum(bool(r['intersections']) for r in static_rows),
        'dynamic_grid_poses_including_rest': len(rows),
        'dynamic_poses_with_any_bvh_intersection': sum(bool(r['intersections']) for r in rows),
        'dynamic_poses_with_visible_glb_intersection': n_visible,
        'parts_overlapping_by_pose_count': dict(collections.Counter(part for r in rows for part in r['intersections'])),
    }
    print(f'{family}: {n_visible}/{len(rows)} visible intersections', flush=True)
for dest, payload in ((args.out, summary), (args.detailed, detail)):
    if dest:
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(json.dumps(payload, indent=2)+'\n', encoding='utf-8')
