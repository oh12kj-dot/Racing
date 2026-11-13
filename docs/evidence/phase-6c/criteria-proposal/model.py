import re, os, sys, random, math
T = sys.argv[1]
HARD = {1, 3, 5, 6, 7, 13, 14}

def num_after(l, k):
    i = l.find(k)
    if i < 0:
        return None
    m = re.match(r"-?[0-9.]+", l[i + len(k):])
    return float(m.group(0).rstrip('.')) if m else None

def read(path):
    r = dict(fail=set(), eps=0, exc=[], z=0, beached=0, big=0, contacts=[], merge=False)
    for l in open(path, encoding="utf-8", errors="replace"):
        l = l.rstrip("\n")
        if l.startswith("criterion "):
            n = int(l.split()[1])
            if "): FAIL" in l:
                r["fail"].add(n)
            if n == 11:
                r["eps"] = num_after(l, "-- episodes ") or 0
                r["z"] += (num_after(l, "(120 s after a Crawl) ") or 0) + (num_after(l, "open at the finish ") or 0)
                for part in l.split("; "):
                    s, d = num_after(part, " s "), num_after(part, " dur ")
                    if s is not None and d is not None and "car " in part and " tick " in part:
                        r["exc"].append((s, d))
            if n == 12:
                r["big"] = num_after(l, "episodes with a peak > 8 m ") or 0
                r["beached"] = num_after(l, "Beached cars ") or 0
        if l.startswith("  tick ") and " depth " in l and "attributable contact" not in l:
            t = l[len("  tick "):]
            try:
                tick = int(t.split(":")[0])
            except ValueError:
                tick = 0
            s = num_after(t, " at s=") or 0
            if tick > 1000:
                r["contacts"].append((tick, s))
            if tick > 90000 and 1040 <= s <= 1110:
                r["merge"] = True
    r["z"] += r["beached"]
    n, last = 0, None
    for tick, s in r["contacts"]:
        if not (last and tick - last[0] <= 600 and abs(s - last[1]) <= 100):
            n += 1
        last = (tick, s)
    r["inc"] = n
    others = sum(1 for s, d in r["exc"] if not (3660 <= s <= 3830))
    r["ratefail"] = (2 in r["fail"]) or (12 in r["fail"]) or others > 6
    r["f4"] = 4 in r["fail"]
    r["hard"] = bool(r["fail"] & HARD)
    r["serious"] = r["z"] > 0
    return r

races = {}
for run, d in [(4, "pb2-accept-6c4"), (5, "pb2-accept-6c5"), (6, "pb2-accept-6c6")]:
    for n in range(1, 13):
        for a in ["all", "odd", "even", "none"]:
            p = os.path.join(T, d, f"6c_{n:02}_{a}.summary.txt")
            races[(run, n, a)] = read(p)


EV = os.path.join(T, "..", "docs", "evidence", "phase-6c")
def read_block(run, n, arm):
    txt = open(os.path.join(EV, f"run{run}", "races.txt"), encoding="utf-8", errors="replace").read()
    blk = [b for b in re.split(r"^=== ", txt, flags=re.M)[1:] if b.split(chr(10), 1)[0].strip() == f"{n},{arm}"][0]
    lines = []
    for l in blk.splitlines():
        m = re.match(r"CRITERION (\d+) ([^:]*): (PASS|FAIL)(.*)", l)
        if m:
            lines.append(f"criterion {m.group(1)} ({m.group(2)}): {m.group(3)}{m.group(4)}")
    p = os.path.join(os.environ.get("TEMP", "."), f"blk_{run}_{n}_{arm}.txt")
    open(p, "w", encoding="utf-8").write(chr(10).join(lines))
    return read(p)
AS_RUN_INC = {(5, "all"): 14, (6, "all"): 22}
AS_RUN_MERGE = {5: 2, 6: 4}
for run, bad in [(5, [3]), (6, [4, 6, 8])]:
    for n in bad:
        races[(run, n, "all")] = read_block(run, n, "all")
    others = sum(races[(run, n, "all")]["inc"] for n in range(1, 13) if n not in bad)
    rest = AS_RUN_INC[(run, "all")] - others
    for i, n in enumerate(bad):
        races[(run, n, "all")]["inc"] = rest // len(bad) + (1 if i < rest % len(bad) else 0)
    print("override", run, bad, "residual incidents", rest, "merge arms now", sum(races[(run, k, a)]["merge"] for k in range(1, 13) for a in ("all", "odd", "even")), "as-run", AS_RUN_MERGE[run])

def union(x, y):
    return dict(fail=x["fail"] | y["fail"], eps=x["eps"], z=x["z"] + y["z"], big=x["big"] + y["big"],
                inc=x["inc"] + y["inc"], merge=x["merge"] or y["merge"], ratefail=x["ratefail"] or y["ratefail"],
                f4=x["f4"] or y["f4"], hard=x["hard"] or y["hard"], serious=x["serious"] or y["serious"])

# observed per-run rows
for run in (4, 5, 6):
    al = [races[(run, n, "all")] for n in range(1, 13)]
    no = [races[(run, n, "none")] for n in range(1, 13)]
    print(run, "inc", sum(r["inc"] for r in al), sum(r["inc"] for r in no), "big", sum(r["big"] for r in al), sum(r["big"] for r in no),
          "z", sum(r["z"] for k, r in races.items() if k[0] == run and k[2] != "none"))

strat_pool = [r for k, r in races.items() if k[2] != "none"]
ctl_pool = [r for k, r in races.items() if k[2] == "none"]
all_pool = [r for k, r in races.items() if k[2] == "all"]
everything = list(races.values())

def rows_current(arms, al, no):
    out = {}
    out["hard"] = not any(r["hard"] for r in arms)
    sa = sum(r["merge"] for r in arms) / 36; sc = sum(r["merge"] for r in no) / 12
    out["merge"] = sa <= sc + 0.10
    out["zero"] = sum(r["z"] for r in arms) == 0
    out["rate_pairs"] = sum(r["ratefail"] for r in al) <= sum(r["ratefail"] for r in no) + 1
    out["rate_arms"] = sum(r["ratefail"] for r in arms) <= 4
    out["f4_arms"] = sum(r["f4"] for r in arms) <= 9
    out["f4_pairs"] = sum(r["f4"] for r in al) <= sum(r["f4"] for r in no) + 2
    a, b = sum(r["eps"] for r in al), sum(r["eps"] for r in no)
    out["1b"] = a <= 1.25 * b + 6
    a, b = sum(r["big"] for r in al), sum(r["big"] for r in no)
    out["peaks"] = a <= b + 3
    a, b = sum(r["inc"] for r in al), sum(r["inc"] for r in no)
    out["inc"] = a <= 1.5 * b + 3
    return out

def rows_proposed(arms, al, no):
    out = rows_current(arms, al, no)
    zs = sum(r["serious"] for r in arms)
    zp = sum(r["serious"] for r in al); zc = sum(r["serious"] for r in no)
    out["zero"] = zs <= 2 and zp <= zc + 1
    return out

def sim(world, rule, N=20000, seed=1):
    rng = random.Random(seed)
    rowpass = {}
    allpass = 0
    for _ in range(N):
        if world == "same":
            draw_s = lambda: rng.choice(everything)
            draw_c = lambda: rng.choice(everything)
        elif world == "observed":
            draw_s = lambda: rng.choice(strat_pool)
            draw_c = lambda: rng.choice(ctl_pool)
        elif world == "badz":
            def draw_s():
                x = dict(rng.choice(everything)); y = rng.choice(everything)
                x["z"] = x["z"] + y["z"]; x["serious"] = x["serious"] or y["serious"]
                return x
            draw_c = lambda: rng.choice(everything)
        else:  # bad: strategy = union of two races from the same pool
            draw_s = lambda: union(rng.choice(everything), rng.choice(everything))
            draw_c = lambda: rng.choice(everything)
        al = [draw_s() for _ in range(12)]
        arms = al + [draw_s() for _ in range(24)]
        no = [draw_c() for _ in range(12)]
        o = rule(arms, al, no)
        for k, v in o.items():
            rowpass[k] = rowpass.get(k, 0) + v
        allpass += all(o.values())
    return {k: v / N for k, v in rowpass.items()}, allpass / N

for name, rule in [("current", rows_current), ("proposed", rows_proposed)]:
    for w in ["same", "bad", "badz"]:
        rp, ap = sim(w, rule)
        print(name, w, f"all={ap:.3f}", " ".join(f"{k}={v:.2f}" for k, v in rp.items()))

# re-judge past runs 4-6 (and print per-run)
for run in (4, 5, 6):
    al = [races[(run, n, "all")] for n in range(1, 13)]
    no = [races[(run, n, "none")] for n in range(1, 13)]
    arms = [races[(run, n, a)] for n in range(1, 13) for a in ("all", "odd", "even")]
    c = rows_current(arms, al, no); p = rows_proposed(arms, al, no)
    print("past", run, "current fails", [k for k, v in c.items() if not v], "proposed fails", [k for k, v in p.items() if not v])
    print("   counts: ratefail arms", sum(r["ratefail"] for r in arms), "ctl", sum(r["ratefail"] for r in no),
          "f4 arms", sum(r["f4"] for r in arms), "ctl", sum(r["f4"] for r in no),
          "big arms", sum(r["big"] for r in arms), "ctl", sum(r["big"] for r in no),
          "inc arms", sum(r["inc"] for r in arms), "ctl", sum(r["inc"] for r in no),
          "serious arms", sum(r["serious"] for r in arms), "ctl", sum(r["serious"] for r in no))
