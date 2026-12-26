"""CPU time per simulated tick of one or two digest builds, interleaved ABBA, median of the runs.

Usage: py tools/driving_cpu.py TICKS EXE_A [EXE_B] [-- CASE...]   (run only when nothing else runs)
"""
import ctypes
import os
import statistics
import subprocess
import sys
from ctypes import wintypes


def cpu(cmd):
    p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL)
    p.wait()
    t = [wintypes.FILETIME() for _ in range(4)]
    ctypes.windll.kernel32.GetProcessTimes(wintypes.HANDLE(int(p._handle)), *map(ctypes.byref, t))
    return sum((x.dwHighDateTime << 32 | x.dwLowDateTime) for x in t[2:]) * 1e-7


args = sys.argv[1:]
cases = ["app5", "gt3_5", "road"]
if "--" in args:
    cases, args = args[args.index("--") + 1:], args[:args.index("--")]
ticks, exes = args[0], [os.path.abspath(e) for e in args[1:]]
for case in cases:
    got = {e: [] for e in exes}
    for r in range(3):
        for e in (exes if r % 2 == 0 else exes[::-1]):
            got[e].append(cpu([e, case, ticks]) / int(ticks) * 1e3)
    m = [statistics.median(got[e]) for e in exes]
    print(case, " ".join(f"{x:.4f} ms/tick" for x in m), f"ratio {m[1] / m[0]:.3f}" if len(m) > 1 else "",
          [[round(x, 4) for x in v] for v in got.values()])
