"""Back-test of the 6C fail-fast check on the recorded acceptances (docs/sim-speedup.md section 8).

For each run directory under docs/evidence/phase-6c (the first acceptance at the top level,
run2..run6), rebuilds the per-race inputs `c6_read` reads (`<label>.summary.txt` from the
`CRITERION` lines of races.txt, `<label>.strat` as recorded, an empty `.pitrow`) in
target/<C6_DIR of pb2_acceptance.rs> (the directory the test binary reads; this overwrites what is
there), runs
`pb2_6c_failfast` for every race, and prints the hits in the launch order of tools/accept-6c.sh.

Usage: python -I tools/speedup/failfast-backtest.py <pb2_acceptance exe>
"""
import os
import re
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
EVID = os.path.join(ROOT, "docs", "evidence", "phase-6c")
DIR = os.path.join(ROOT, "target", re.search(
    r'^const C6_DIR: &str = "(.*)";', open(os.path.join(ROOT, "crates", "sim-core", "tests", "pb2_acceptance.rs"),
    encoding="utf-8").read(), re.M).group(1))
ORDER = ["1,again"] + ["%d,%s" % (n, a) for n in range(1, 13) for a in ("all", "odd", "even")] \
    + ["%d,none" % n for n in range(1, 13)]


def races(path):
    out, cur = {}, None
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.rstrip("\n")
        m = re.match(r"=== (\d+,\w+)", line)
        if m:
            cur = m.group(1)
            out[cur] = []
        elif cur and line.startswith("CRITERION "):
            # "CRITERION 11 1b ...: FAIL -- d" -> "criterion 11 (1b ...): FAIL -- d"
            m2 = re.match(r"CRITERION (\d+) (.*?): (PASS|FAIL)(.*)", line)
            if m2:
                out[cur].append("criterion %s (%s): %s%s" % m2.groups())
    return out


def main():
    exe = os.path.abspath(sys.argv[1])
    runs = [("run1", EVID)] + [("run%d" % k, os.path.join(EVID, "run%d" % k)) for k in range(2, 7)]
    for name, d in runs:
        rp = os.path.join(d, "races.txt")
        if not os.path.exists(rp):
            print(name, "no races.txt")
            continue
        rs = races(rp)
        shutil.rmtree(DIR, ignore_errors=True)
        os.makedirs(DIR)
        for key, lines in rs.items():
            n, arm = key.split(",")
            label = "6c_%02d_%s" % (int(n), arm)
            open(os.path.join(DIR, label + ".summary.txt"), "w", encoding="utf-8").write(
                "\n".join(lines) + "\n")
            open(os.path.join(DIR, label + ".pitrow"), "w").close()
            sp = os.path.join(d, label + ".strat")
            if os.path.exists(sp):
                shutil.copy(sp, os.path.join(DIR, label + ".strat"))
            else:
                open(os.path.join(DIR, label + ".strat"), "w").close()
        hits = []
        for i, key in enumerate(ORDER):
            if key not in rs:
                continue
            p = subprocess.run([exe, "pb2_6c_failfast", "--ignored", "--exact", "--nocapture"],
                               env=dict(os.environ, PB2_6C_RUN=key), capture_output=True,
                               text=True, encoding="utf-8", errors="replace")
            line = next((l for l in p.stdout.splitlines() if l.startswith("FAILFAST")), None)
            if line is None:
                line = "ERROR " + (p.stdout + p.stderr)[-300:].replace("\n", " | ")
            if not line.startswith("FAILFAST no"):
                hits.append((i + 1, key, line))
        print("%s: %d races, %d fail-fast hits" % (name, len(rs), len(hits)))
        for h in hits:
            print("   job %2d of 49  %-8s %s" % h)


if __name__ == "__main__":
    main()
