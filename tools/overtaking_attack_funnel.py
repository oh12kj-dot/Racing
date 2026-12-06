"""Race attack funnel from PB2_ATK_TRACE lines (test output only).

Usage: python -I tools/overtaking_attack_funnel.py <dir-with-r*.stdout> [...]

Pairs each commit (attack_committed / setup_committed / loss_committed) with the
first terminal event of the same car (abort_* except wait/returned, or
pass_completed) and reports, per commit kind and terminal, the count, whether the
car got alongside first, the ds/dv at commit and at the terminal, the elapsed
time, and where on the lap it happened.
"""
import re
import sys
import glob
import statistics
from collections import Counter, defaultdict

LINE = re.compile(
    r"^ATK (\d+) car (\d+) (\S+) opp (\S+) ds (\S+) dv (\S+) s (\S+) v (\S+)")
COMMITS = {"attack_committed", "setup_committed", "loss_committed"}
NONTERM = {"abort_wait_return", "abort_returned", "alongside_entered"}
DT = 1.0 / 120.0


def med(xs):
    return statistics.median(xs) if xs else float("nan")


def parse(path):
    rows = []
    for ln in open(path, encoding="utf-8", errors="replace"):
        m = LINE.match(ln)
        if m:
            t, car, ev, opp, ds, dv, s, v = m.groups()
            rows.append((int(t), int(car), ev, opp, float(ds), float(dv),
                         float(s), float(v)))
    return rows


def episodes(rows):
    open_ep = {}
    out = []
    for r in rows:
        t, car, ev = r[0], r[1], r[2]
        if ev in COMMITS:
            open_ep[car] = {"start": r, "along": None}
        elif car in open_ep:
            ep = open_ep[car]
            if ev == "alongside_entered":
                if ep["along"] is None:
                    ep["along"] = r
            elif ev not in NONTERM:
                ep["end"] = r
                out.append(ep)
                del open_ep[car]
    return out


def main(dirs):
    eps = []
    for d in dirs:
        for f in sorted(glob.glob(f"{d}/r*.stdout")):
            eps += episodes(parse(f))
    print(f"episodes {len(eps)}")
    by = defaultdict(list)
    for e in eps:
        by[(e["start"][2], e["along"] is not None, e["end"][2])].append(e)
    print(f"{'commit':18} {'along':5} {'end':18} {'n':>4} {'ds0':>6} {'dv0':>6}"
          f" {'ds1':>6} {'dv1':>6} {'dur_s':>6} {'v0':>5}")
    for k in sorted(by, key=lambda k: -len(by[k])):
        es = by[k]
        print(f"{k[0]:18} {str(k[1]):5} {k[2]:18} {len(es):4d}"
              f" {med([e['start'][4] for e in es]):6.1f}"
              f" {med([e['start'][5] for e in es]):6.2f}"
              f" {med([e['end'][4] for e in es]):6.1f}"
              f" {med([e['end'][5] for e in es]):6.2f}"
              f" {med([(e['end'][0]-e['start'][0])*DT for e in es]):6.2f}"
              f" {med([e['start'][7] for e in es]):5.1f}")
    print("\nabort_conflict start location (s/100):")
    c = Counter(int(e["start"][6] // 100) * 100 for e in eps
                if e["end"][2] == "abort_conflict")
    print("  " + ", ".join(f"{s}:{n}" for s, n in sorted(c.items(), key=lambda x: -x[1])[:12]))
    print("\nabort_conflict end location (s/100):")
    c = Counter(int(e["end"][6] // 100) * 100 for e in eps
                if e["end"][2] == "abort_conflict")
    print("  " + ", ".join(f"{s}:{n}" for s, n in sorted(c.items(), key=lambda x: -x[1])[:12]))


if __name__ == "__main__":
    main(sys.argv[1:])
