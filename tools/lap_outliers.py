"""Read IMSA time-card text (pypdf extract of the race time cards) and count slow laps against the median of the 7 laps around each (A2, docs/overtaking-v3-step5.md). Usage: python tools/lap_outliers.py <text file>"""
import re, statistics as st, sys
from collections import defaultdict

txt = open(sys.argv[1], encoding='utf-8').read().splitlines()
hdr = re.compile(r'^(\d+) (GTDPRO|GTD)\s*$')
lap = re.compile(r'^(P?)(\d+):(\d\d\.\d{3}) (\d+) ')
cars = {}
cur = None
for l in txt:
    m = hdr.match(l.strip())
    if m:
        cur = (m[1], m[2])
        cars.setdefault(cur, {})
        continue
    m = lap.match(l.strip())
    if m and cur:
        t = int(m[2]) * 60 + float(m[3])
        cars[cur][int(m[4])] = (t, m[1] == 'P')

# Yellow laps: the field's median at that lap is well above the race's green median.
by_lap = defaultdict(list)
for c, laps in cars.items():
    for n, (t, p) in laps.items():
        if not p:
            by_lap[n].append(t)
allt = [t for v in by_lap.values() for t in v]
green = st.median(allt)
yellow = {n for n, v in by_lap.items() if st.median(v) > green + 4.0}
last = max(by_lap)
print(f'cars {len(cars)}, laps {last}, green median {green:.2f} s, yellow laps {len(yellow)}')

bands = [(0.3, 0.5), (0.5, 1.0), (1.0, 2.0), (2.0, 5.0), (5.0, 20.0)]
tot = defaultdict(lambda: [0, [0] * len(bands), []])
for (num, cls), laps in sorted(cars.items(), key=lambda x: (x[0][1], int(x[0][0]))):
    usable = []
    for n in sorted(laps):
        t, p = laps[n]
        bad = (n == 1 or n == last or p or n in yellow or (n - 1) in yellow
               or laps.get(n - 1, (0, False))[1] or t > green + 20)
        usable.append(None if bad else (n, t))
    # stints: runs of usable laps; local median of the 7 laps around (within the stint)
    stints, run = [], []
    for u in usable:
        if u is None:
            if run:
                stints.append(run)
            run = []
        else:
            run.append(u)
    if run:
        stints.append(run)
    d = []
    for s in stints:
        if len(s) < 5:
            continue
        ts = [t for _, t in s]
        for i, t in enumerate(ts):
            w = ts[max(0, i - 3): i + 4]
            d.append(t - st.median(w))
    if not d:
        continue
    cnt = [sum(1 for x in d if lo <= x < hi) for lo, hi in bands]
    q = sorted(d)
    iqr = q[3 * len(q) // 4] - q[len(q) // 4]
    print(f'#{num:>3} {cls:6} usable {len(d):3}  IQR {iqr:.3f}  slow bands {cnt}')
    T = tot[cls]
    T[0] += len(d)
    T[1] = [a + b for a, b in zip(T[1], cnt)]
    T[2].append(iqr)
for cls, (n, cnt, iqrs) in tot.items():
    share = ', '.join(f'{lo}-{hi}s {100 * c / n:.1f}%' for (lo, hi), c in zip(bands, cnt))
    print(f'{cls}: laps {n}, median IQR {st.median(iqrs):.3f} s; {share}')
