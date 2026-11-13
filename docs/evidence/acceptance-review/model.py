"""Acceptance review (docs/acceptance-review.md): the 43-race acceptance (6B set 18 + 6C design A 25)
against three reduced options, on this machine. Not applied; the criteria are the user's choice.

Parts, multiplied (they read different races or different rows):
1. 6C part: the bootstrap of docs/evidence/phase-6c/criteria-proposal/model.py (races of
   acceptances 4-6, as-run overrides) with the rows of design A (design-options-calibrated.py:
   count bounds over strategy arms x m*n/36, pair excess x m*K/12). Worlds: correct (strategy and
   control races drawn from the same pool), bad2x (each strategy race the union of two: the
   strategy doubles incidents), base2x (strategy AND control races unions: the base code doubles
   incidents, pair rows cannot see it), run5 / run6 (the defect races of acceptances 5 and 6).
2. Base part: the per-race incident rows (criteria 2, 4, 11, 12) on races without strategy, judged
   per race (zero tolerance, now) or as a count over a pool (options). Per-race probability of at
   least one such failure in a 60 min race, p60, from the record: 6B-set re-rolls with every
   digest moved (sections 17 M3, 17.1, 18, eighth acceptance: 4 failing of 68 race-runs, 16 of
   them 60 min and 52 of 35 min) and the 6C control races of acceptances 3-8 (5 of 72):
   9 failures in 118.3 race-equivalents. A 35 min race (126 000 ticks): 1-(1-p60)^(126/216).
3. Pit part: per-stop violation rate q of one pit row (Unserved, UnsafeRelease, pit contact or
   forced). Correct code: q = 0 (0 in 360 + 288 stops in the eighth acceptance, 0 in every 6C pool).
   Broken pit procedure: q = 0.5 %, 1 %, 2 % per stop, 24 stops per race; and a zero-tolerance pit
   event (F1 open call, F5 speeding, F6) at 0.2 % per stop.
Time: work in race-ticks / 2428 race-ticks/s (the eighth acceptance: 39 races + perf + workspace
in 3277 s, jobs 16, AUTO 16) + 1 min build. Expected time to a pass: cycle x (1 + (1-p)/p x 0.9)
(a failing run stops early, about 0.9 of a cycle).
Usage: python -I model.py <main checkout root>
"""
import math, os, random, re, sys

ROOT = sys.argv[1]
T = os.path.join(ROOT, "target")
SRC = os.path.join(ROOT, "docs", "evidence", "phase-6c", "criteria-proposal", "model.py")
src = open(SRC, encoding="utf-8").read()
cut = src.index("strat_pool = ")
sys.argv = [SRC, T]
g = {"__name__": "model_reader"}
exec(compile(src[:cut], SRC, "exec"), g)
races, read, union, EV = g["races"], g["read"], g["union"], g["EV"]
everything = list(races.values())
controls = [r for k, r in races.items() if k[2] == "none"]

# ---------------------------------------------------------------- 6C part (design A rows)
def rows_a(K, m, al, no):
    Ea, Ep = m * K / 36.0, m * K / 12.0
    o = {}
    o["hard"] = not any(r["hard"] for r in al)
    o["hard_ctl"] = not any(r["hard"] for r in no)  # options 1-3: hard rows on the controls too
    o["merge"] = sum(r["merge"] for r in al) / K <= sum(r["merge"] for r in no) / K + 0.10
    zs = sum(r["serious"] for r in al); zc = sum(r["serious"] for r in no)
    o["zero"] = zs <= 2 * Ea and zs <= zc + 1 * Ep
    o["rate_pairs"] = sum(r["ratefail"] for r in al) <= sum(r["ratefail"] for r in no) + 1 * Ep
    o["rate_arms"] = sum(r["ratefail"] for r in al) <= 4 * Ea
    o["f4_arms"] = sum(r["f4"] for r in al) <= 9 * Ea
    o["f4_pairs"] = sum(r["f4"] for r in al) <= sum(r["f4"] for r in no) + 2 * Ep
    a, b = sum(r["eps"] for r in al), sum(r["eps"] for r in no)
    o["1b"] = a <= 1.25 * b + 6 * Ep
    a, b = sum(r["big"] for r in al), sum(r["big"] for r in no)
    o["peaks"] = a <= b + 3 * Ep
    a, b = sum(r["inc"] for r in al), sum(r["inc"] for r in no)
    o["inc"] = a <= 1.5 * b + 3 * Ep
    return o


def sim6c(K, m, world, hard_ctl, N=20000, seed=1):
    rng = random.Random(seed)
    if world in ("run5", "run6"):
        run = int(world[3])
        s_pool = [r for k, r in races.items() if k[0] == run and k[2] != "none"]
        c_pool = [r for k, r in races.items() if k[0] == run and k[2] == "none"]
    ok = 0
    for _ in range(N):
        e = lambda: rng.choice(everything)
        if world == "correct":
            al = [e() for _ in range(K)]; no = [e() for _ in range(K)]
        elif world == "bad2x":
            al = [union(e(), e()) for _ in range(K)]; no = [e() for _ in range(K)]
        elif world == "base2x":
            al = [union(e(), e()) for _ in range(K)]; no = [union(e(), e()) for _ in range(K)]
        else:
            al = [rng.choice(s_pool) for _ in range(K)]; no = [rng.choice(c_pool) for _ in range(K)]
        o = rows_a(K, m, al, no)
        if not hard_ctl:
            del o["hard_ctl"]
        ok += all(o.values())
    return ok / N

# ---------------------------------------------------------------- base part
P60 = 9 / (16 + 52 * 126 / 216 + 72)  # 9 failing races in 118.3 race-equivalents
def p_len(p60, L):
    return 1 - (1 - p60) ** L

def binom_le(n, p, k):
    return sum(math.comb(n, i) * p ** i * (1 - p) ** (n - i) for i in range(0, k + 1))

def base_pass(opt, p60):
    """P(the per-race incident rows outside the 6C pool pass)."""
    if opt["base"] == "zero17":  # now: 4 x 60 min + 13 x 35 min (T1 rerun = T1), zero each
        return (1 - p60) ** 4 * (1 - p_len(p60, 126 / 216)) ** 13
    if opt["base"] == "T13":  # option 1: 13 x 35 min (T1-T12, REG), at most k failing
        return binom_le(13, p_len(p60, 126 / 216), opt["k"])
    if opt["base"] == "ctl":  # options 2-3: the K controls of the acceptance, at most k failing
        return binom_le(opt["K"], p60, opt["k"])
    raise ValueError

# ---------------------------------------------------------------- pit part
def pit_pass(opt, q, rng, N=20000):
    """One pit row with per-stop rate q: per race <= 1 and pool <= limit (rate 3 per 360 stops
    as 6B's UnsafeRelease / Unserved: limit floor(stops x 3/360), at least 2)."""
    pools = opt["pit"]  # list of race counts per pool
    ok = 0
    for _ in range(N):
        good = True
        for n_races in pools:
            tot = 0
            for _ in range(n_races):
                c = sum(1 for _ in range(24) if rng.random() < q)
                if c > 1:
                    good = False
                tot += c
            if tot > max(2, (n_races * 24 * 3) // 360):
                good = False
        ok += good
    return ok / N

def stops(opt):
    return 24 * sum(opt["pit"])

# ---------------------------------------------------------------- options
TPUT = 2428.0
def cycle(work):
    return work / TPUT / 60 + 1

OPTS = [
    dict(name="now: 6B set 18 + 6C design A 25 (43 races)", K=12, m=1.25, hard_ctl=False,
         base="zero17", pit=[15, 12], races="43 (25 x 60 min, 4 x 60 min, 14 x 35 min) + 2 perf",
         work=25 * 216e3 + 4 * 216e3 + 14 * 126e3 + 2 * 216e3),
    dict(name="option 1: 6C 25 + T1-T12, REG rated (k <= 2), C8 short; R1, R2, mixed, 6A R2 full, T1 rerun out",
         K=12, m=1.25, hard_ctl=True, base="T13", k=2, pit=[13, 24],
         races="38 (25 x 60 min, 13 x 35 min) + 2 C8 runs to tick 93 000 + 2 perf",
         work=25 * 216e3 + 13 * 126e3 + 2 * 93e3 + 2 * 216e3),
    dict(name="option 2: 6C 25 with controls as the base pool (k <= 2), REG, C8 short; every other 6B race out",
         K=12, m=1.25, hard_ctl=True, base="ctl", k=2, pit=[24],
         races="26 (25 x 60 min, REG 35 min) + 2 C8 runs to tick 93 000 + 2 perf",
         work=25 * 216e3 + 126e3 + 2 * 93e3 + 2 * 216e3),
    dict(name="option 3: 8 seeds x (all, none) + rerun, controls as the base pool (k <= 2), C8 short",
         K=8, m=None, hard_ctl=True, base="ctl", k=2, pit=[16],
         races="17 (60 min) + 2 C8 runs to tick 93 000 + 2 perf",
         work=17 * 216e3 + 2 * 93e3 + 2 * 216e3),
]

# Option 3: calibrate m so that the 6C part passes correct code about as design A (0.595).
for m in (1.25, 1.5, 1.75, 2.0, 2.25, 2.5):
    p = sim6c(8, m, "correct", True, N=6000)
    print("calibration K=8 m=%.2f correct passes %.3f" % (m, p))
    if p >= 0.59:
        OPTS[3]["m"] = m
        break

rng = random.Random(7)
print()
for o in OPTS:
    K, m = o["K"], o["m"]
    six = {w: sim6c(K, m, w, o["hard_ctl"], seed=s) for s, w in enumerate(("correct", "bad2x", "base2x", "run5", "run6"), 1)}
    b_ok = base_pass(o, P60)
    b_lo, b_hi = base_pass(o, 0.05), base_pass(o, 0.11)
    b_2x = base_pass(o, 1 - (1 - P60) ** 2)
    p = six["correct"] * b_ok
    c = cycle(o["work"])
    print(o["name"])
    print("  races %s; cycle %.0f min; expected to a pass %.0f min" % (o["races"], c, c * (1 + (1 - p) / p * 0.9)))
    print("  correct code passes %.3f (6C part %.3f x base part %.3f; base part %.3f-%.3f for p60 0.11-0.05)" % (
        p, six["correct"], b_ok, b_hi, b_lo))
    print("  missed (accepted): strategy 2x %.3f; base code 2x %.3f; run-5 defect %.3f; run-6 defect %.3f" % (
        six["bad2x"] * b_ok, six["base2x"] * b_2x, six["run5"] * b_ok, six["run6"] * b_ok))
    pits = ["q %.1f%%: %.3f" % (q * 100, p * pit_pass(o, q, rng, N=4000)) for q in (0.005, 0.01, 0.02)]
    z = (1 - 0.002) ** stops(o)
    print("  pit procedure broken, missed: %s; zero-tolerance pit event at 0.2%%/stop: %.3f (%d stops)" % (
        "; ".join(pits), p * z, stops(o)))

# ---------------------------------------------------------------- discrimination

# ---------------------------------------------------------------- re-judgement (reference)
def races_txt(run):
    p = os.path.join(EV, "races.txt") if run == 1 else os.path.join(EV, "run%d" % run, "races.txt")
    txt = open(p, encoding="utf-8", errors="replace").read()
    out = {}
    for blk in re.split(r"^=== ", txt, flags=re.M)[1:]:
        key = blk.split("\n", 1)[0].strip()
        lines = []
        for l in blk.splitlines():
            mm = re.match(r"CRITERION (\d+) ([^:]*): (PASS|FAIL)(.*)", l)
            if mm:
                lines.append("criterion %s (%s): %s%s" % mm.groups())
        tmp = os.path.join(os.environ.get("TEMP", "."), "ar_%d_%s.txt" % (run, key.replace(",", "_")))
        open(tmp, "w", encoding="utf-8").write("\n".join(lines))
        out[key] = read(tmp)
    return out

def get_run(run):
    if run in (4, 5, 6):
        return lambda n, a: races.get((run, n, a))
    if run in (7, 8):
        d = os.path.join(T, "pb2-accept-6c%d" % run)
        return lambda n, a: read(os.path.join(d, "6c_%02d_%s.summary.txt" % (n, a))) if os.path.exists(os.path.join(d, "6c_%02d_%s.summary.txt" % (n, a))) else None
    rt = races_txt(run)
    return lambda n, a: rt.get("%d,%s" % (n, a))

def base_fail(r):
    return r["ratefail"] or r["f4"] or bool(r["fail"] & {2, 4, 11, 12})

print()
print("Re-judgement of the 6C part (seeds 1..K; runs 1-3 from CRITERION lines only, no contacts;")
print("runs 5-6 with the as-run overrides; the runner's own re-judgement of design A is in")
print("docs/evidence/sim-speedup/rejudge-design-a.txt):")
for o in OPTS:
    K, m = o["K"], o["m"]
    res = []
    for run in range(1, 9):
        get = get_run(run)
        al = [get(n, "all") for n in range(1, K + 1)]
        no = [get(n, "none") for n in range(1, K + 1)]
        if any(x is None for x in al + no):
            res.append("run %d missing" % run); continue
        rw = rows_a(K, m, al, no)
        if not o["hard_ctl"]:
            del rw["hard_ctl"]
        f = [k for k, v in rw.items() if not v]
        if o["base"] == "ctl":
            nb = sum(base_fail(r) for r in no)
            if nb > o["k"]:
                f.append("controls %d>%d" % (nb, o["k"]))
        res.append("run %d %s" % (run, "PASS" if not f else "FAIL " + ",".join(f)))
    print("  %s:\n    %s" % (o["name"].split(":")[0], "; ".join(res)))

# 6B part on the record: the race-runs that failed per re-roll (every digest moved), and what
# each option judges there. T races counted against k; 60 min 6B races and the T1 rerun are not
# run in options 1-3.
REROLLS = [
    ("6B run 3 (6B phase, T8 criterion 2)", dict(T=1, L60=0)),
    ("section 17 M3 (T10 criterion 4)", dict(T=1, L60=0)),
    ("section 17.1 (6A R2 criteria 4, 11, 12)", dict(T=0, L60=1)),
    ("section 18 (none)", dict(T=0, L60=0)),
    ("eighth acceptance (R2 and T12 criterion 4)", dict(T=1, L60=1)),
]
print()
print("Re-judgement of the 6B part (what failed on each re-roll):")
for name, f in REROLLS:
    now = "FAIL" if f["T"] + f["L60"] else "PASS"
    o1 = "FAIL" if f["T"] > 2 else "PASS"
    print("  %s: now %s; option 1 %s; options 2-3 PASS (those races are not run)" % (name, now, o1))
