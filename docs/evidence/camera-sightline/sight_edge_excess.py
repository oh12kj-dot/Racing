# Distribution of how far the shot cars drive past the road edge (needs -SimAppSightReport CSVs with car_s/car_t columns).
import csv, json, sys
import numpy as np
fr = json.load(open(r'C:\AI\App_Dev\Racing\assets\tracks\aoyama_ring.frames.json'))
F = np.array(fr['frames']); S = F[:, 0]; L = fr['length']
def width(s):
    s = s % L
    i = min(np.searchsorted(S, s, side='right') - 1, len(S) - 1)
    return F[i][10], F[i][11]
ex = []
for p in sys.argv[1:]:
    for r in csv.DictReader(open(p)):
        if r['kind'] != 'trackside': continue
        for a, b in (('car_s', 'car_t'), ('car2_s', 'car2_t')):
            s = float(r[a]); t = float(r[b])
            if s < 0: continue
            wl, wr = width(s)
            ex.append(max(t - wl, -t - wr))
ex = np.array(ex)
print('samples', len(ex))
for q in (50, 90, 99, 99.9, 100):
    print('excess beyond road edge [m] percentile', q, round(float(np.percentile(ex, q)), 2))
for th in (0, 0.25, 0.5, 1.0, 1.5, 2.0, 3.0):
    print('fraction beyond edge by >', th, 'm:', round(float((ex > th).mean()) * 100, 3), '%')
