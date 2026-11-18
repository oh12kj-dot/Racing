"""Overtaking step 0: read-only measurement over the recorded races (LAPS lines).
Usage: python step0.py <race dir>"""
import glob, os, re, statistics as st, sys
from collections import defaultdict

d = sys.argv[1]
SPECS = "ABCD"
PIT_LAP = 120.0  # a lap this long contains the stop (in-lap through the lane)


def med(x):
    return st.median(x) if x else float('nan')


def pct(x, q):
    x = sorted(x)
    return x[min(len(x) - 1, int(q * len(x)))] if x else float('nan')


step_gain, deg_slopes = [], []
close_pairs = []          # (gap_s, pace_delta_s, follower_fresher_laps) at the line
gap_all = []
spec_med = defaultdict(list)
fresh_vs_old = []         # same-lap pace delta, car on fresh tyres vs car not yet stopped
races = sorted(glob.glob(os.path.join(d, 'race-*.txt')))
races = [r for r in races if 'again' not in r]
for path in races:
    n = int(re.search(r'race-(\d+),', path).group(1))
    mixed = n >= 7
    laps = {}
    for l in open(path, encoding='utf-8', errors='replace'):
        if l.startswith('LAPS '):
            p = l.split()
            laps[int(p[1])] = [float(x) for x in p[2:]]
    # crossing times and per-lap state
    events = []           # (time, car, lap index k, lap time, stint age)
    stint_age = {}
    for c, lt in laps.items():
        t = 0.0
        age = 0
        stop_k = None
        for k, x in enumerate(lt):
            t += x
            if x > PIT_LAP:
                stop_k = k
                age = -1  # the out-lap follows
            age += 1
            events.append((t, c, k, x, age, stop_k is not None))
        # step at the stop: 3 laps before the in-lap vs laps 2-4 after it (skip the out-lap)
        if stop_k is not None and stop_k >= 5 and stop_k + 5 < len(lt):
            before = med(lt[stop_k - 3:stop_k])
            after = med(lt[stop_k + 2:stop_k + 5])
            step_gain.append(before - after)
        # degradation: slope of clean laps 3..stop-1 over lap index
        if stop_k is not None and stop_k > 8:
            ys = lt[3:stop_k]
            xs = list(range(len(ys)))
            mx, my = st.mean(xs), st.mean(ys)
            deg_slopes.append(sum((a - mx) * (b - my) for a, b in zip(xs, ys))
                              / sum((a - mx) ** 2 for a in xs))
        if mixed:
            clean = [x for k, x in enumerate(lt) if k >= 2 and x < 100]
            spec_med[SPECS[c % 4]].append(med(clean))
    events.sort()
    lap_of = {(c, k): (x, age, stopped) for (_, c, k, x, age, stopped) in events}
    for i in range(1, len(events)):
        t, c, k, x, age, stopped = events[i]
        tp, cp, kp, xp, agep, stoppedp = events[i - 1]
        if c == cp or x > 100 or xp > 100 or k < 2 or kp < 2:
            continue
        gap = t - tp
        gap_all.append(gap)
        # pace: this lap of each (the follower's lap ending now, the lead's lap ending just before)
        delta = xp - x        # > 0: the follower was faster over the last lap
        close_pairs.append((gap, delta, stopped and not stoppedp, k - kp))
    # fresh vs old on the same lap number, while some cars have stopped and some not
    by_k = defaultdict(list)
    for (t, c, k, x, age, stopped) in events:
        if 2 <= k and x < 100:
            by_k[k].append((stopped, age, x))
    for k, rows in by_k.items():
        fr = [x for s_, a, x in rows if s_ and a >= 2]
        ol = [x for s_, a, x in rows if not s_]
        if len(fr) >= 3 and len(ol) >= 3:
            fresh_vs_old.append(med(ol) - med(fr))

print(f"races {len(races)} (again excluded)")
print(f"pace step at the stop (3 laps before vs laps 2-4 after, incl. fuel): n {len(step_gain)} median {med(step_gain):.2f} s p10 {pct(step_gain,.1):.2f} p90 {pct(step_gain,.9):.2f}")
print(f"degradation over the first stint: median {med(deg_slopes)*1000:.0f} ms/lap p10 {pct(deg_slopes,.1)*1000:.0f} p90 {pct(deg_slopes,.9)*1000:.0f}")
print(f"same lap, fresh-tyre cars vs not yet stopped (median of medians per lap): n {len(fresh_vs_old)} median {med(fresh_vs_old):.2f} s max {max(fresh_vs_old) if fresh_vs_old else float('nan'):.2f}")
same = [p for p in close_pairs if p[3] == 0]
print(f"line crossings with the car ahead on the road (same lap count, clean laps): {len(same)}")
for g in (0.3, 0.5, 1.0):
    w = [p for p in same if p[0] < g]
    print(f"  gap < {g} s: {len(w)} ({100*len(w)/max(1,len(same)):.1f}%)")
w = [p for p in same if p[0] < 1.0]
for dlt in (0.3, 0.5, 1.0):
    f = [p for p in w if p[1] > dlt]
    print(f"  gap < 1 s and follower faster by > {dlt} s/lap: {len(f)} ({len(f)/len(races):.1f} per race); of these on fresher tyres: {sum(1 for p in f if p[2])}")
print(f"  pace delta when within 1 s: median {med([p[1] for p in w]):.2f} p90 {pct([p[1] for p in w],.9):.2f}")
print(f"  gap at the line, all same-lap pairs: median {med([p[0] for p in same]):.2f} s p10 {pct([p[0] for p in same],.1):.2f}")
if spec_med:
    print("mixed field (races 7-12), median clean lap per spec (driver abilities differ per car):")
    for s_ in SPECS:
        print(f"  {s_}: {med(spec_med[s_]):.2f} s over {len(spec_med[s_])} cars")
