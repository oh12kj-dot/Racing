"""Overtaking v3 step 1: writes the BoP specs from gt_proto_a with the multipliers below.
Usage: python tools/make_bop_specs.py [out_dir]   (default assets/vehicles)
Each spec differs from A only in: torque curve x, cd x, cl_front/cl_rear x, mass."""
import json, os, sys

SRC = 'assets/vehicles/gt_proto_a.spec.json'
# name, file, (torque x, cd x, cl x, mass kg), concept
SPECS = [
    ('GT BoP Straight', 'gt_bop_straight', (0.9959, 0.88, 0.90, 1245.0),
     'low drag and low downforce: fast on the straights, slower in corners'),
    ('GT BoP Corner', 'gt_bop_corner', (0.9939, 1.10, 1.12, 1245.0),
     'high downforce: fast in corners, slow on the straights'),
    ('GT BoP Light', 'gt_bop_light', (0.9598, 1.00, 1.00, 1195.0),
     'light, with power cut for balance: quicker in slow corners and exits'),
]
# The torque values balance each planned lap against gt_proto_a within 0.002 s
# (phase5_variants::probe_spec_stretch_times).


def make(out_dir, specs=SPECS):
    a = json.load(open(SRC, encoding='utf-8'))
    for name, fn, (tq, cd, cl, mass), concept in specs:
        p = json.loads(json.dumps(a))
        p['name'] = name
        p['mass']['total_kg'] = mass
        p['engine']['torque_curve'] = [[r, round(t * tq, 4)] for r, t in a['engine']['torque_curve']]
        p['aero']['cd'] = round(a['aero']['cd'] * cd, 6)
        p['aero']['cl_front'] = round(a['aero']['cl_front'] * cl, 6)
        p['aero']['cl_rear'] = round(a['aero']['cl_rear'] * cl, 6)
        p['description'] = (f'Overtaking v3 BoP spec ({concept}). From gt_proto_a: torque x{tq}, '
                            f'cd x{cd}, cl x{cl}, mass {mass} kg. docs/overtaking-v3-step1.md.')
        path = os.path.join(out_dir, fn + '.spec.json')
        with open(path, 'w', encoding='utf-8', newline='\n') as f:
            json.dump(p, f, indent=2)
            f.write('\n')
        print(path)


if __name__ == '__main__':
    make(sys.argv[1] if len(sys.argv) > 1 else 'assets/vehicles')
