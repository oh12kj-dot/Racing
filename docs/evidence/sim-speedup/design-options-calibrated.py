"""Acceptance design options vs. the criteria model (docs/evidence/phase-6c/criteria-proposal/model.py).

Reuses model.py's race reader (runs 4-6 from target/, with its overrides for re-run seeds) and its
rows under P1 (rows_proposed), generalised to a design (seeds K, arms per seed, race length L):
- count thresholds over strategy arms scale with arm exposure  E_a = n_arms * L / 36;
- the allowed excess of the pair rows scales with pair exposure E_p = K * L / 12;
- rates (merge) and per-race rows keep their bounds.
A race of length L < 1 is modelled by thinning a recorded race: every counted event kept with
probability L (incidents, 1b episodes, peaks, zero events), and the per-race booleans that come
from event rates (criteria 2/11/12 rate fail, criterion 4) kept with probability L. The merge
contact (one pit window per race) and hard criteria are kept as they are.
Usage: python -I model_opts.py <main checkout target dir>
"""
import os, random, re, sys

T = sys.argv[1]
SRC = os.path.join(T, "..", "docs", "evidence", "phase-6c", "criteria-proposal", "model.py")
src = open(SRC, encoding="utf-8").read()
cut = src.index("strat_pool = ")
sys.argv = [SRC, T]
g = {"__name__": "model_reader"}
exec(compile(src[:cut], SRC, "exec"), g)
races, read, union, EV = g["races"], g["read"], g["union"], g["EV"]

everything = list(races.values())
ARMS = ("all", "odd", "even")


def thin(r, L, rng):
    if L >= 1.0:
        return r
    x = dict(r)
    b = lambda n: sum(1 for _ in range(int(round(n))) if rng.random() < L)
    x["inc"], x["eps"], x["big"], x["z"] = b(r["inc"]), b(r["eps"]), b(r["big"]), b(r["z"])
    x["serious"] = x["z"] > 0
    x["ratefail"] = r["ratefail"] and rng.random() < L
    x["f4"] = r["f4"] and rng.random() < L
    return x


def rows(d, al, half, no):
    K, L = d["K"], d["L"]
    arms = al + half
    m = d.get("m", 1.0)
    Ea, Ep = m * len(arms) * L / 36.0, m * K * L / 12.0
    out = {}
    out["hard"] = not any(r["hard"] for r in arms)
    sa = sum(r["merge"] for r in arms) / len(arms); sc = sum(r["merge"] for r in no) / len(no)
    out["merge"] = sa <= sc + 0.10
    zs = sum(r["serious"] for r in arms)
    zp = sum(r["serious"] for r in al); zc = sum(r["serious"] for r in no)
    out["zero"] = zs <= 2 * Ea and zp <= zc + 1 * Ep
    out["rate_pairs"] = sum(r["ratefail"] for r in al) <= sum(r["ratefail"] for r in no) + 1 * Ep
    out["rate_arms"] = sum(r["ratefail"] for r in arms) <= 4 * Ea
    out["f4_arms"] = sum(r["f4"] for r in arms) <= 9 * Ea
    out["f4_pairs"] = sum(r["f4"] for r in al) <= sum(r["f4"] for r in no) + 2 * Ep
    a, b = sum(r["eps"] for r in al), sum(r["eps"] for r in no)
    out["1b"] = a <= 1.25 * b + 6 * Ep
    a, b = sum(r["big"] for r in al), sum(r["big"] for r in no)
    out["peaks"] = a <= b + 3 * Ep
    a, b = sum(r["inc"] for r in al), sum(r["inc"] for r in no)
    out["inc"] = a <= 1.5 * b + 3 * Ep
    return out


def sim(d, world, N=20000, seed=1):
    rng = random.Random(seed)
    K, L, H = d["K"], d["L"], d["half"]
    if world in ("run5", "run6"):
        run = int(world[3])
        s_pool = [r for k, r in races.items() if k[0] == run and k[2] != "none"]
        c_pool = [r for k, r in races.items() if k[0] == run and k[2] == "none"]
    passes = 0
    for _ in range(N):
        if world == "correct":
            ds = lambda: rng.choice(everything); dc = lambda: rng.choice(everything)
        elif world == "bad2x":
            ds = lambda: union(rng.choice(everything), rng.choice(everything))
            dc = lambda: rng.choice(everything)
        else:
            ds = lambda: rng.choice(s_pool); dc = lambda: rng.choice(c_pool)
        al = [thin(ds(), L, rng) for _ in range(K)]
        half = [thin(ds(), L, rng) for _ in range(2 * K)] if H else []
        no = [thin(dc(), L, rng) for _ in range(K)]
        passes += all(rows(d, al, half, no).values())
    return passes / N


def races_txt(run):
    p = os.path.join(EV, "races.txt") if run == 1 else os.path.join(EV, "run%d" % run, "races.txt")
    txt = open(p, encoding="utf-8", errors="replace").read()
    out = {}
    for blk in re.split(r"^=== ", txt, flags=re.M)[1:]:
        key = blk.split("\n", 1)[0].strip()
        lines = []
        for l in blk.splitlines():
            m = re.match(r"CRITERION (\d+) ([^:]*): (PASS|FAIL)(.*)", l)
            if m:
                lines.append("criterion %s (%s): %s%s" % m.groups())
        tmp = os.path.join(os.environ.get("TEMP", "."), "mo_%d_%s.txt" % (run, key.replace(",", "_")))
        open(tmp, "w", encoding="utf-8").write("\n".join(lines))
        out[key] = read(tmp)
    return out


def rejudge(d, run):
    """Past run re-judged under the design: runs 4-6 from the race files (as model.py), runs 1-3
    from the committed CRITERION lines only (no contacts or merge: incidents and merge read 0).
    Only for L = 1 (a recorded race cannot be shortened after the fact); seeds 1..K."""
    if d["L"] < 1:
        return "n/a"
    if run >= 4:
        get = lambda n, a: races.get((run, n, a))
    else:
        rt = races_txt(run)
        get = lambda n, a: rt.get("%d,%s" % (n, a))
    K = d["K"]
    al = [get(n, "all") for n in range(1, K + 1)]
    half = [get(n, a) for n in range(1, K + 1) for a in ("odd", "even")] if d["half"] else []
    no = [get(n, "none") for n in range(1, K + 1)]
    if any(x is None for x in al + half + no):
        return "missing races"
    o = rows(d, al, half, no)
    f = [k for k, v in o.items() if not v]
    return "PASS" if not f else "FAIL " + ",".join(f)


# Work per acceptance in 216k-tick race equivalents (perf halves at full length; 6B check set
# 4 x 216k + 14 x 126k, R2 shared with the perf "none" half) and this machine's throughput.
TPUT = 3325.0  # race-ticks per second, 16 races at once (measured)
B6 = (3 * 216000 + 14 * 126000)  # 6B set without the R2 shared with perf none
def cycle_min(d, with_6b=True):
    races_n = 1 + d["K"] * ((3 if d["half"] else 1) + 1)
    work = races_n * 216000 * d["L"] + 2 * 216000 + (B6 if with_6b else 216000)
    return work / TPUT / 60.0 + 3.0  # + build, test-fast, start (measured ~3 min)



import itertools
def calibrate(d, target=0.645):
    best = None
    for m in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 3.5, 4.0]:
        dd = dict(d, m=m)
        p = sim(dd, "correct", N=6000)
        if best is None or abs(p - target) < abs(best[1] - target):
            best = (m, p)
        if p >= target:
            break
    return best[0]

DESIGNS = [
    ("A: no half-field arms, 12 seeds x (all, none), 60 min", dict(K=12, half=False, L=1.0)),
    ("B: 12 seeds x 4, 30 min races", dict(K=12, half=True, L=0.5)),
    ("C: 24 seeds x (all, none), 30 min races", dict(K=24, half=False, L=0.5)),
    ("D: 18 seeds x (all, none), 20 min races", dict(K=18, half=False, L=1 / 3)),
]
for name, d in DESIGNS:
    d["m"] = calibrate(d)
    pc, pb = sim(d, "correct"), sim(d, "bad2x", seed=2)
    p5, p6 = sim(d, "run5", seed=3), sim(d, "run6", seed=4)
    c = cycle_min(d); c0 = cycle_min(d, with_6b=False)
    exp_total = c * (1 + (1 - pc) / pc * 0.9)
    print("%s, margins x%.2f\n  cycle %.0f min (%.0f without 6B set), expected to a pass %.0f min" % (name, d["m"], c, c0, exp_total))
    print("  correct passes %.3f; misses: 2x bad %.3f, run-5 defect %.3f, run-6 defect %.3f" % (pc, pb, p5, p6))
    print("  re-judged: " + "; ".join("run %d %s" % (r, rejudge(d, r)) for r in range(1, 7)))
