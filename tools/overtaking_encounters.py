"""Passing chance per lap when a car is close behind, by clear-air pace difference (read-only).

Usage: python tools/overtaking_encounters.py <race stdout glob> [...]
Same rule as the real-data script (docs/overtaking-v3-plan.md): pairs on the same lap number
at the line, gap < 2 s on lap k-1, no in/out lap on k-1 or k, the lead not over 3 s slow on lap k.
Pace: a car's median of laps with over 1.5 s to the car ahead at both crossings (>= 5 laps),
per stint here (a real pace is per driver).
"""
import glob
import statistics as st
import sys

KEYS = ['<-1', '-1..-.5', '-.5..-.2', '-.2...2', '.2...5', '.5..1', '>1']


def key(d):
    for lim, k in ((-1, '<-1'), (-.5, '-1..-.5'), (-.2, '-.5..-.2'), (.2, '-.2...2'), (.5, '.2...5'), (1, '.5..1')):
        if d < lim:
            return k
    return '>1'


for pat in sys.argv[1:]:
    files = [f for f in sorted(glob.glob(pat)) if 'again' not in f]
    n, p, dif, rng = [0] * 3, [0] * 3, {k: [0, 0] for k in KEYS}, []
    for f in files:
        T = {}
        for l in open(f, encoding='utf-8', errors='replace'):
            if l.startswith('LAPS '):
                q = l.split()
                T[int(q[1])] = [float(x) for x in q[2:]]
        T = {c: t for c, t in T.items() if len(t) > 8}
        E = {c: [sum(t[:k + 1]) for k in range(len(t))] for c, t in T.items()}
        pit = {c: [v > st.median(t[2:]) + 30 for v in t] for c, t in T.items()}
        ev = sorted((E[c][k], c, k) for c in T for k in range(len(T[c])))
        gap = {(c, k): (e - ev[i - 1][0] if i else 99) for i, (e, c, k) in enumerate(ev)}

        def bad(c, k):
            return k < 2 or k >= len(T[c]) or pit[c][k] or pit[c][k - 1]

        def stint(c, k):
            return sum(pit[c][:k])

        v = {}
        for c in T:
            for k in range(3, len(T[c])):
                if not bad(c, k) and not bad(c, k - 1) and gap[c, k] > 1.5 and gap[c, k - 1] > 1.5:
                    v.setdefault((c, stint(c, k)), []).append(T[c][k])
        pace = {a: st.median(x) for a, x in v.items() if len(x) >= 5}
        if len(pace) < 5:
            continue
        m = st.median(pace.values())
        s = sorted(100 * (x - m) / m for x in pace.values())
        rng.append((s[int(.1 * len(s))], s[int(.9 * len(s))]))
        for a in T:
            for b in T:
                if a == b:
                    continue
                for k in range(3, min(len(T[a]), len(T[b]))):
                    if bad(a, k) or bad(b, k) or bad(a, k - 1) or bad(b, k - 1):
                        continue
                    g = E[a][k - 1] - E[b][k - 1]
                    if not 0 < g <= 2 or T[b][k] > m + 3:
                        continue
                    ok = E[a][k] < E[b][k]
                    j = 0 if g < .5 else 1 if g < 1 else 2
                    n[j] += 1
                    p[j] += ok
                    pa, pb = pace.get((a, stint(a, k))), pace.get((b, stint(b, k)))
                    if g < 1 and pa and pb:
                        d = dif[key(100 * (pb - pa) / m)]
                        d[0] += 1
                        d[1] += ok
    print(pat, 'races', len(files))
    for j, lab in enumerate(('gap < 0.5 s', '0.5-1 s', '1-2 s')):
        print(f'  {lab}: {n[j]} laps, passed {p[j]} = {100 * p[j] / max(1, n[j]):.2f} %')
    tot = sum(d[0] for d in dif.values())
    for k in KEYS:
        d = dif[k]
        print(f'  follower faster by {k} %: {d[0]} ({100 * d[0] / max(1, tot):.0f} %), passed {d[1]} = {100 * d[1] / max(1, d[0]):.2f} %')
    print(f'  clear-air pace p10 {st.mean(r[0] for r in rng):+.2f} %, p90 {st.mean(r[1] for r in rng):+.2f} %')
