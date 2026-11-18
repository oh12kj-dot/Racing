"""Overtaking v3 step 1 (read-only): compare race outputs of two fields on the same seeds.
Usage: python tools/overtaking_step1.py <label>=<file glob> [<label>=<file glob> ...]
Each file is one race's stdout (criteria, LAPS lines, the overtakes section).
Reports per field: position swaps off the pit road, the line-gap distribution, criteria failing."""
import glob, re, statistics as st, sys

PIT = (3660.0, 520.0)  # the pit road wraps the line


def off_pit(s):
    return PIT[1] < s < PIT[0]


def read(path):
    text = open(path, encoding='utf-8', errors='replace').read()
    laps = {}
    for l in text.splitlines():
        if l.startswith('LAPS '):
            p = l.split()
            laps[int(p[1])] = [float(x) for x in p[2:]]
    swaps = [float(m) for m in re.findall(r'passed car \d+ at s=([0-9.]+)', text)]
    fails = sorted(set(int(m) for m in re.findall(r'^criterion (\d+) \([^\n]*\): FAIL', text, re.M)))
    contacts = len(re.findall(r'rear-end depth [0-9.]+ .* excluded false', text))
    return laps, swaps, fails, contacts


def gaps(laps):
    ev = []
    for c, lt in laps.items():
        t = 0.0
        for k, x in enumerate(lt):
            t += x
            ev.append((t, c, k, x))
    ev.sort()
    out = []
    for i in range(1, len(ev)):
        t, c, k, x = ev[i]
        tp, cp, kp, xp = ev[i - 1]
        if c != cp and k == kp and k >= 2 and x < 100 and xp < 100:
            out.append(t - tp)
    return out


for arg in sys.argv[1:]:
    label, pattern = arg.split('=', 1)
    files = sorted(glob.glob(pattern))
    offs, g_all, fails, rear = [], [], [], 0
    for f in files:
        laps, swaps, fl, ct = read(f)
        offs.append(sum(1 for s in swaps if off_pit(s)))
        g_all += gaps(laps)
        fails.append(fl)
        rear += ct
    g = sorted(g_all)
    q = lambda p: g[int(p * (len(g) - 1))] if g else float('nan')
    print(f"{label}: races {len(files)}; position swaps off the pit road per race {offs} "
          f"(total {sum(offs)}, mean {st.mean(offs) if offs else 0:.1f})")
    print(f"   line gap (same lap, car ahead on the road): median {q(.5):.2f} s, p10 {q(.1):.2f}; "
          f"under 0.5 s {100 * sum(1 for x in g if x < 0.5) / max(1, len(g)):.1f}%, "
          f"under 1.0 s {100 * sum(1 for x in g if x < 1.0) / max(1, len(g)):.1f}%")
    print(f"   rear-end contacts outside the excluded windows {rear}; criteria failing per race {fails}")
