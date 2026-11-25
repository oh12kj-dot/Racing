"""Lap-to-lap consistency in clear air (read-only), the simulator counted as the real data.

Usage: python tools/overtaking_consistency.py <race stdout glob> [...]
Consecutive laps of one car, both with over 1.5 s to the car ahead at both line crossings, neither
an in/out lap nor just after one: |lap time difference| / sqrt(2).
"""
import bisect
import glob
import statistics as st
import sys

for pat in sys.argv[1:]:
    D = []
    for f in sorted(glob.glob(pat)):
        car = {}
        for l in open(f, encoding='utf-8', errors='replace'):
            if l.startswith('LAPS '):
                p = l.split()
                car[int(p[1])] = [float(x) for x in p[2:]]
        E, ev = {}, []
        for c, t in car.items():
            e, x = [], 0.0
            for v in t:
                x += v
                e.append(x)
                ev.append((x, c))
            E[c] = e
        ev.sort()
        T = [x for x, _ in ev]

        def gap(x, c):
            i = bisect.bisect_left(T, x) - 1
            while i >= 0 and ev[i][1] == c:
                i -= 1
            return x - T[i] if i >= 0 else 99.0

        for c, t in car.items():
            if len(t) < 8:
                continue
            m = st.median(t[2:])

            def good(k):
                return k >= 2 and t[k] < m + 30 and t[k - 1] < m + 30 and gap(E[c][k], c) > 1.5 and gap(E[c][k - 1], c) > 1.5

            for k in range(3, len(t)):
                if good(k) and good(k - 1) and t[k - 2] < m + 30:
                    D.append(abs(t[k] - t[k - 1]) / 2 ** .5)
    D.sort()
    n = len(D)
    print(pat, 'n', n, 'MAD sigma %.3f p75 %.3f p90 %.3f p97 %.3f' % (1.4826 * D[n // 2], D[int(n * .75)], D[int(n * .9)], D[int(n * .97)]))
