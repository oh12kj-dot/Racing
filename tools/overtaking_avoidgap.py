"""Overtaking v3 A1 (read-only): where the braking-only avoidance gap would act, against the passes.
Usage: python tools/overtaking_avoidgap.py <race stdout files...>   (runs with PB2_AVOIDLOG=1)
For every episode (the bounded gap speed below the car's other targets): its context (the
engagement phase on the car ahead), its length, and whether the same car passed the car it was
avoiding within WINDOW_S after the episode started (a pass the gap could have taken away)."""
import re, sys
from collections import Counter

WINDOW_S = 20.0
PIT = (3660.0, 520.0)

start = re.compile(r'AVOIDGAP start (\d+) c(\d+) lead (?:Some\((\d+)\)|None) eng (.*?) v ([0-9.]+) target ([0-9.]+) other ([0-9.inf]+) s ([0-9.]+)')
end = re.compile(r'AVOIDGAP end (\d+) c(\d+) dur (\d+)')
passed = re.compile(r'tick (\d+): car (\d+) passed car (\d+) at s=([0-9.]+)')

tot_eps = 0
tot_pass = 0
tot_pass_after = 0
ctx = Counter()
durs = []
for path in sys.argv[1:]:
    text = open(path, encoding='utf-8', errors='replace').read()
    eps = []
    for m in start.finditer(text):
        t, c, lead, eng = int(m[1]), int(m[2]), m[3], m[4]
        eps.append((t, c, int(lead) if lead else None, eng, float(m[5]), float(m[6])))
    for m in end.finditer(text):
        durs.append(int(m[3]) / 60.0)
    passes = [(int(m[1]), int(m[2]), int(m[3]), float(m[4])) for m in passed.finditer(text)
              if PIT[1] < float(m[4]) < PIT[0]]
    after = 0
    for (pt, a, b, s) in passes:
        if any(c == a and lead == b and 0 <= pt - t <= WINDOW_S * 60 for (t, c, lead, _, _, _) in eps):
            after += 1
    for (_, _, _, eng, v, tg) in eps:
        phase = re.search(r'\((\w+),', eng)
        ctx[phase[1] if phase else 'none'] += 1
    tot_eps += len(eps)
    tot_pass += len(passes)
    tot_pass_after += after
    print(f'{path}: episodes {len(eps)}, passes off the pit road {len(passes)}, '
          f'of them by the avoiding car on its lead within {WINDOW_S:.0f} s of an episode {after}')
durs.sort()
med = durs[len(durs) // 2] if durs else float('nan')
print(f'TOTAL episodes {tot_eps} ({tot_eps / max(1, len(sys.argv) - 1):.1f} per race), median length {med:.2f} s; '
      f'context {dict(ctx)}; passes {tot_pass}, preceded by an episode on the passed car {tot_pass_after}')
