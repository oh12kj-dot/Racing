"""Classify ownership give-ups from PB2_OWN_TRACE lines (test output only).

Usage: python -I tools/overtaking_giveup_classes.py <dir-with-r*.stdout> [...]

For each Go (consecutive `OWNT ... go|go_dive` ticks of one car) ending in `gave_up`, the plan's
prediction (Dive for go_dive, Normal for go) is read per tick and the give-up is classed:
  (iii) stale: the opponent is already alongside or ahead at the give-up (ds <= 0) - the meet is
        past and the held m_meet no longer describes the corner;
  (ii)  noise: the plan's min(m_meet, m_apex) was >= 0 within the last 3 ticks before the give-up,
        or jumped by more than z*sigma (z = 0.5 assumed, sigma from the trace) between two ticks;
  (i)   steady: otherwise (the prediction declined to below 0 over more than 3 ticks).
Also reports, per class, the predicted M at the Go and at the give-up and the ds at the give-up.
"""
import glob
import statistics
import sys
from collections import defaultdict

Z = 0.5


def num(x):
    try:
        return float(x)
    except ValueError:
        return float("nan")


def parse(path):
    per_car = defaultdict(list)
    for ln in open(path, encoding="utf-8", errors="replace"):
        if not ln.startswith("OWNT "):
            continue
        f = ln.split()
        # OWNT tick car i opp X phase ds v dv v s v normal a b c dive a b c full a b c age n dec d
        tick, car, phase = int(f[1]), int(f[3]), f[6]
        ds = num(f[8])
        normal = (num(f[14]), num(f[15]), num(f[16]))
        dive = (num(f[18]), num(f[19]), num(f[20]))
        per_car[car].append((tick, phase, ds, normal, dive))
    return per_car


def episodes(per_car):
    out = []
    for car, rows in per_car.items():
        cur = []
        for r in rows:
            if cur and r[0] != cur[-1][0] + 1:
                cur = []
            cur.append(r)
            if r[1] == "gave_up":
                out.append((car, cur))
                cur = []
    return out


def plan_m(row, kind):
    p = row[4] if kind == "go_dive" else row[3]
    return min(p[0], p[1]), p[2]


def classify(ep):
    rows = ep[1]
    go = [r for r in rows if r[1].startswith("go")]
    if not go:
        return None
    kind = go[0][1]
    last = rows[-1]
    m_go, _ = plan_m(go[0], kind)
    m_end, _ = plan_m(last, kind)
    if last[2] <= 0.0:
        return "iii", kind, m_go, m_end, last[2], len(go)
    ms = [plan_m(r, kind) for r in rows]
    recent_ok = any(m >= 0.0 for m, _ in ms[-4:-1])
    jump = any(abs(ms[k][0] - ms[k - 1][0]) > Z * ms[k][1] for k in range(1, len(ms))
               if ms[k][1] == ms[k][1])
    cls = "ii" if recent_ok or jump else "i"
    return cls, kind, m_go, m_end, last[2], len(go)


def med(xs):
    xs = [x for x in xs if x == x]
    return statistics.median(xs) if xs else float("nan")


def main(dirs):
    res = []
    for d in dirs:
        for f in sorted(glob.glob(f"{d}/r*.stdout")):
            for ep in episodes(parse(f)):
                c = classify(ep)
                if c:
                    res.append(c)
    print(f"give-ups {len(res)}")
    by = defaultdict(list)
    for c in res:
        by[c[0]].append(c)
    for k in ("i", "ii", "iii"):
        cs = by.get(k, [])
        print(f"({k:3}) {len(cs):4d}  dive {sum(1 for c in cs if c[1] == 'go_dive'):3d}"
              f"  M@go {med([c[2] for c in cs]):6.2f}  M@giveup {med([c[3] for c in cs]):6.2f}"
              f"  ds@giveup {med([c[4] for c in cs]):6.2f}  go ticks {med([c[5] for c in cs]):5.0f}")


if __name__ == "__main__":
    main(sys.argv[1:])
