"""Overtaking v3 A3: lap-1 position changes from the race logs' START / LAP1 lines.

Usage: python tools/overtaking_lap1.py <dir-with-6c_*.log> [glob]
Real reference (F1 2024-2025, 48 races, docs/overtaking-v3-step6.md section 1): share of cars
whose position changed p25-p75 0.53-0.74 (mean 0.61); mean |change| 0.71-1.40 (mean 1.16);
pole still leads 79 %.
"""
import glob
import os
import re
import statistics
import sys

d = sys.argv[1]
pat = sys.argv[2] if len(sys.argv) > 2 else '6c_*_*.log'
rows = []
for fn in sorted(glob.glob(os.path.join(d, pat))):
    grid = lap1 = None
    for line in open(fn, encoding='utf-8', errors='replace'):
        m = re.search(r'START grid \[([^\]]*)\]', line)
        if m:
            grid = [int(x) for x in m.group(1).split(',')]
        m = re.search(r'LAP1 order \[([^\]]*)\]', line)
        if m:
            lap1 = [int(x) for x in m.group(1).split(',') if int(x) < 10**9]
    if not grid or not lap1:
        continue
    cars = [c for c in grid if c in lap1]
    g = {c: i for i, c in enumerate(cars)}
    l = {c: i for i, c in enumerate([c for c in lap1 if c in g])}
    ch = [l[c] - g[c] for c in cars]
    rows.append((os.path.basename(fn), sum(1 for x in ch if x) / len(ch),
                 sum(abs(x) for x in ch) / len(ch), l[cars[0]] == 0, len(grid) - len(cars)))
for r in rows:
    print(f'{r[0]}: changed {r[1]:.2f}, mean |change| {r[2]:.2f}, pole leads {r[3]}, out {r[4]}')
if rows:
    print(f'races {len(rows)}: changed mean {statistics.mean(r[1] for r in rows):.3f} (real 0.53-0.74), '
          f'mean |change| {statistics.mean(r[2] for r in rows):.3f} (real 0.71-1.40), '
          f'pole leads {sum(r[3] for r in rows)} of {len(rows)} (real 79 %), out on lap 1 {sum(r[4] for r in rows)}')
