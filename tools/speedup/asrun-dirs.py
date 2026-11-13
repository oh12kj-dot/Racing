"""Rebuild the as-run race files of acceptances 5 and 6 for re-judgement by the runner's code
(docs/sim-speedup.md section 14). Four races of those directories were overwritten later by
replays with fixed code (run 5: 3,all; run 6: 4,6,8 all), as in the criteria model
(docs/evidence/phase-6c/criteria-proposal/model.py). For those races: `.strat` from the as-run
evidence copy, `.summary.txt` from the as-run CRITERION lines of races.txt (contact lines are not
in the evidence, so incidents and the merge contact of those races read 0: the incident and merge
rows are checked against the as-run pool totals instead), `.pitrow` and `.digest` as found.
Usage: python -I asrun-dirs.py <main checkout root> <out dir>
"""
import os, re, shutil, sys

root, out = sys.argv[1], sys.argv[2]
OVER = {5: [3], 6: [4, 6, 8]}
for run, bad in OVER.items():
    src = os.path.join(root, "target", "pb2-accept-6c%d" % run)
    ev = os.path.join(root, "docs", "evidence", "phase-6c", "run%d" % run)
    dst = os.path.join(out, "asrun%d" % run)
    os.makedirs(dst, exist_ok=True)
    for f in os.listdir(src):
        if f.endswith((".summary.txt", ".strat", ".pitrow", ".digest")):
            shutil.copy2(os.path.join(src, f), dst)
    txt = open(os.path.join(ev, "races.txt"), encoding="utf-8", errors="replace").read()
    blocks = {b.split("\n", 1)[0].strip(): b for b in re.split(r"^=== ", txt, flags=re.M)[1:]}
    for n in bad:
        lab = "6c_%02d_all" % n
        shutil.copy2(os.path.join(ev, lab + ".strat"), dst)
        lines = []
        for l in blocks["%d,all" % n].splitlines():
            m = re.match(r"CRITERION (\d+) ([^:]*): (PASS|FAIL)(.*)", l)
            if m:
                lines.append("criterion %s (%s): %s%s" % m.groups())
        open(os.path.join(dst, lab + ".summary.txt"), "w", encoding="utf-8").write("\n".join(lines) + "\n")
        print("run %d %s restored from as-run evidence (%d criterion lines)" % (run, lab, len(lines)))
