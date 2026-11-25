"""Sector losses of a car with a follower within 0.5 s, and how often it is passed there (read-only).

Usage: python tools/overtaking_opportunity.py <PB2_FIELD_TRACE stdout glob> [...]
Three sectors split at the real VIR time shares (20.6 % and 62 % of the lap). Loss: the sector
time against the car's own median. Nearest follower on the same lap. No slow (pit) laps.
The same rule on the IMSA GT-only races gives the real table (docs/overtaking-v3-step7.md).
"""
import bisect
import glob
import statistics as st
import sys

L = 4139.087
B = [-9, -.2, 0, .1, .2, .3, .5, .8, 1.2, 3]
for pat in sys.argv[1:]:
    cnt, ps, cl = [0] * 9, [0] * 9, [0] * 9
    for f in sorted(glob.glob(pat)):
        S = {}
        for l in open(f, encoding='utf-8', errors='replace'):
            if not l.startswith('TRACE'):
                continue
            p = l.split()
            t = int(p[1]) / 60
            for q in p[2:]:
                i, r = q.split(':')
                s, tt, v, lap = r.split(',')
                S.setdefault(int(i), []).append((int(lap) * L + float(s), t))

        def cross(c, d):
            a = S[c]
            k = bisect.bisect_left(D[c], d)
            if k == 0 or k >= len(a) or not 0 < a[k][0] - a[k - 1][0] < 25:
                return None
            f_ = (d - a[k - 1][0]) / (a[k][0] - a[k - 1][0])
            return a[k - 1][1] + f_ * (a[k][1] - a[k - 1][1])

        D = {c: [x[0] for x in a] for c, a in S.items()}
        # Sector points at the real time shares, from one median lap.
        tl = []
        for c in S:
            for lap in range(4, 8):
                a, b = cross(c, lap * L), cross(c, (lap + 1) * L)
                if a and b and b - a < 100:
                    tl.append((b - a, c, lap, a))
        tl.sort()
        T, c, lap, a0 = tl[len(tl) // 2]
        pts = []
        for sh in (.206, .62):
            x = a0 + sh * T
            k = bisect.bisect_left([y[1] for y in S[c]], x)
            pts.append(S[c][k][0] - lap * L)
        P = [0] + pts + [L]
        C = {}
        for c in S:
            for lap in range(2, 60):
                x = [cross(c, lap * L + p) for p in P]
                if all(x):
                    C.setdefault(c, {})[lap] = x
        med = {c: [st.median(x[i + 1] - x[i] for x in v.values()) for i in range(3)] for c, v in C.items()}
        bad = {(c, k) for c, v in C.items() for k, x in v.items() if x[3] - x[0] > sum(med[c]) + 20}
        for b, v in C.items():
            for k, x in v.items():
                if (b, k) in bad or (b, k - 1) in bad:
                    continue
                for i in range(3):
                    best = None
                    for a, w in C.items():
                        if a == b or k not in w or (a, k) in bad or (a, k - 1) in bad:
                            continue
                        g = w[k][i] - x[i]
                        if g > 0 and (best is None or g < best[0]):
                            best = (g, a)
                    loss = x[i + 1] - x[i] - med[b][i]
                    j = next((q for q in range(9) if B[q] <= loss < B[q + 1]), None)
                    if j is None:
                        continue
                    if best and best[0] < .5:
                        cnt[j] += 1
                        ps[j] += C[best[1]][k][i + 1] < x[i + 1]
                    elif not best or best[0] > 1.5:
                        cl[j] += 1
    print(pat, 'sector points', [round(p) for p in P], 'n', sum(cnt))
    for j in range(9):
        print(f'  loss {B[j]}..{B[j+1]}: share {100*cnt[j]/max(1,sum(cnt)):.1f} % (n {cnt[j]}), passed {ps[j]} = {100*ps[j]/max(1,cnt[j]):.0f} % | nobody within 1.5 s behind: {100*cl[j]/max(1,sum(cl)):.1f} %')
