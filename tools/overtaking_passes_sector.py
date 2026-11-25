"""How passes come about: per sector, the gap at its start, the lead's loss in the sector before and the
closing of the follower there, against the pass rate (read-only). The same rule on the IMSA VIR time
cards gives the real columns of docs/overtaking-v3-mechanism.md.

Usage: python tools/overtaking_passes_sector.py <PB2_FIELD_TRACE stdout glob> [...]
Sectors at the real VIR time shares (20.6 % and 62 % of the lap). Every pair on the same lap with a
gap of 0-0.5 s at the sector start, the lead not over 3 s slow in the sector.
"""
import bisect
import glob
import statistics as st
import sys

L = 4139.087


def q(v, p):
    v = sorted(x for x in v if x == x)
    return v[int((len(v) - 1) * p)] if v else float('nan')


for pat in sys.argv[1:]:
    P9, N9 = [], []
    for f in sorted(glob.glob(pat)):
        S = {}
        for l in open(f, encoding='utf-8', errors='replace'):
            if not l.startswith('TRACE'):
                continue
            p = l.split()
            t = int(p[1]) / 60
            for x in p[2:]:
                i, r = x.split(':')
                s, tt, v, lap = r.split(',')
                S.setdefault(int(i), []).append((int(lap) * L + float(s), t))
        D = {c: [x[0] for x in a] for c, a in S.items()}

        def cross(c, d):
            a = S[c]
            k = bisect.bisect_left(D[c], d)
            if k == 0 or k >= len(a) or not 0 < a[k][0] - a[k - 1][0] < 25:
                return None
            w = (d - a[k - 1][0]) / (a[k][0] - a[k - 1][0])
            return a[k - 1][1] + w * (a[k][1] - a[k - 1][1])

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

        def loss(c, k, i):
            if i < 0:
                k, i = k - 1, 2
            x = C[c].get(k)
            return x[i + 1] - x[i] - med[c][i] if x else float('nan')

        for a in C:
            for k in C[a]:
                if (a, k) in bad or (a, k - 1) in bad:
                    continue
                for b in C:
                    if a == b or k not in C[b] or (b, k) in bad or (b, k - 1) in bad:
                        continue
                    for i in range(3):
                        g0 = C[a][k][i] - C[b][k][i]
                        if not 0 < g0 < .5:
                            continue
                        ll = C[b][k][i + 1] - C[b][k][i] - med[b][i]
                        if ll >= 3:
                            continue
                        pk, pi = (k, i - 1) if i else (k - 1, 2)
                        if pk not in C[a] or pk not in C[b]:
                            continue
                        gp = C[a][pk][pi] - C[b][pk][pi]
                        g1 = C[a][k][i + 1] - C[b][k][i + 1]
                        row = dict(g0=g0, dg=gp - g0, gp=gp, lp=loss(b, k, i - 1), fp=loss(a, k, i - 1), pace=sum(med[b]) - sum(med[a]))
                        (P9 if g1 < 0 else N9).append(row)
    print(pat, 'passes', len(P9), 'close sectors', len(P9) + len(N9))
    for key, edges in (('g0', [0, .1, .2, .3, .4, .5]), ('lp', [-9, -.1, .1, .3, .6, 1, 3, 99]),
                       ('dg', [-9, -.05, .05, .15, .3, .6, 9]), ('pace', [-9, -.3, 0, .2, .4, .8, 9])):
        out = []
        for lo, hi in zip(edges, edges[1:]):
            p = sum(lo <= r[key] < hi for r in P9)
            n = p + sum(lo <= r[key] < hi for r in N9)
            out.append(f'{lo}..{hi}: {p}/{n} ({100 * n / max(1, len(P9) + len(N9)):.0f} %) = {100 * p / max(1, n):.1f} %')
        print('  ', key, '; '.join(out))
    for key in ('g0', 'lp', 'dg', 'pace'):
        print(f'   median {key}: passes {q([r[key] for r in P9], .5):.2f}, others {q([r[key] for r in N9], .5):.2f}')
    A = [(r, True) for r in P9] + [(r, False) for r in N9]
    print('   by the loss of the lead in the sector before: n, closing 25/50/75 %, loss of the follower 50 %, gap now 50 %, passed')
    for lo, hi in ((-9, .1), (.1, .3), (.3, .6), (.6, 1), (1, 9)):
        v = [(r, p) for r, p in A if lo <= r['lp'] < hi]
        if v:
            d = [r['dg'] for r, _ in v]
            print(f"   {lo}..{hi}: {len(v)}, {q(d, .25):+.2f}/{q(d, .5):+.2f}/{q(d, .75):+.2f}, {q([r['fp'] for r, _ in v], .5):+.2f}, {q([r['g0'] for r, _ in v], .5):.2f}, {100 * sum(p for _, p in v) / len(v):.1f} %")
