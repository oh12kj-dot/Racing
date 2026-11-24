"""Order swaps at the line between consecutive laps, counted as in real GT3 timing (read-only).

Usage: python tools/overtaking_linepasses.py <race stdout glob> [...]
A pass: car A behind car B at the line on lap k-1 and ahead on lap k, same lap number, with
neither car on an in or out lap on k-1 or k. "strict": both cars have 5 laps clear of a pit.
The same rule on IMSA GT-only races (time cards, green laps) gives the real rate.
"""
import glob
import statistics as st
import sys

for pat in sys.argv[1:]:
    files = [f for f in sorted(glob.glob(pat)) if 'again' not in f]
    tot = dict(laps=0, a=0, slow=0, sl=0, s=0)
    per = []
    for f in files:
        laps = {}
        for l in open(f, encoding='utf-8', errors='replace'):
            if l.startswith('LAPS '):
                p = l.split()
                laps[int(p[1])] = [float(x) for x in p[2:]]
        car = {}
        for c, t in laps.items():
            if len(t) < 8:
                continue
            e, x = [], 0.0
            for v in t:
                x += v
                e.append(x)
            med = st.median(t[2:])
            car[c] = (t, e, med, [v > med + 30 for v in t])

        def bad(c, k):
            t, e, m, pit = car[c]
            return k < 2 or k >= len(t) or pit[k] or pit[k - 1]

        def recent(c, k):
            return any(k - j < 2 or car[c][3][k - j] for j in range(5))

        a = 0
        for c in car:
            for k in range(3, len(car[c][0])):
                if not bad(c, k) and not bad(c, k - 1):
                    tot['laps'] += 1
                    tot['sl'] += not recent(c, k)
        for c in car:
            for d in car:
                if c == d:
                    continue
                for k in range(3, min(len(car[c][0]), len(car[d][0]))):
                    if bad(c, k) or bad(d, k) or bad(c, k - 1) or bad(d, k - 1):
                        continue
                    if car[c][1][k - 1] > car[d][1][k - 1] and car[c][1][k] < car[d][1][k]:
                        a += 1
                        tot['slow'] += car[d][0][k] > car[d][2] + 3
                        tot['s'] += not recent(c, k) and not recent(d, k)
        per.append(a)
        tot['a'] += a
    print(f"{pat}: races {len(files)}, car-laps {tot['laps']}, passes {tot['a']} (passed car >3 s slow {tot['slow']}) "
          f"= {100 * tot['a'] / tot['laps']:.2f}/100 | strict {tot['s']} of {tot['sl']} = "
          f"{100 * tot['s'] / tot['sl']:.2f}/100 | per race {per}")
