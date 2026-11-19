"""Overtaking v3 step 3 (read-only): stop spread and fresh-against-old meetings per race.
Usage: python tools/overtaking_strategy.py <label>=<glob> [...]   (race stdout or summary files)
A meeting: two cars cross the line on the same lap count within MEET_S, one has stopped and
the other has not (tyre offset), clean laps only. Its pace delta: the old-tyre car's lap minus
the fresh one's."""
import glob, re, statistics as st, sys

PIT_LAP = 120.0
MEET_S = 1.5


def races(pattern):
    for f in sorted(glob.glob(pattern)):
        laps = {}
        for l in open(f, encoding='utf-8', errors='replace'):
            if l.startswith('LAPS '):
                p = l.split()
                laps[int(p[1])] = [float(x) for x in p[2:]]
        if laps:
            yield f, laps


for arg in sys.argv[1:]:
    label, pattern = arg.split('=', 1)
    spreads, meets, deltas, n = [], 0, [], 0
    stop_laps_all = []
    for f, laps in races(pattern):
        n += 1
        ev, stop_lap = [], {}
        for c, lt in laps.items():
            t = 0.0
            for k, x in enumerate(lt):
                t += x
                if x > PIT_LAP and c not in stop_lap:
                    stop_lap[c] = k
                ev.append((t, c, k, x))
        sl = sorted(stop_lap.values())
        stop_laps_all += sl
        if sl:
            spreads.append(sl[-1] - sl[0])
        ev.sort()
        for i in range(1, len(ev)):
            t, c, k, x = ev[i]
            tp, cp, kp, xp = ev[i - 1]
            if c == cp or k != kp or k < 2 or x > 100 or xp > 100 or t - tp > MEET_S:
                continue
            fresh = lambda car: car in stop_lap and k > stop_lap[car] + 1
            old = lambda car: car not in stop_lap or k < stop_lap[car]
            if (fresh(c) and old(cp)) or (fresh(cp) and old(c)):
                meets += 1
                old_lap, fresh_lap = (xp, x) if fresh(c) else (x, xp)
                deltas.append(old_lap - fresh_lap)
    q = sorted(stop_laps_all)
    print(f"{label}: races {n}; stop lap range per race median {st.median(spreads) if spreads else 0} laps "
          f"(field p10 {q[len(q)//10] if q else '-'}, p90 {q[9*len(q)//10] if q else '-'}); "
          f"fresh-vs-old meetings within {MEET_S} s: {meets} ({meets/max(n,1):.1f} per race); "
          f"their pace delta median {st.median(deltas) if deltas else float('nan'):.2f} s/lap")
