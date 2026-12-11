"""Read live GT3 fixture outcomes; distinguish passing from contact/edge-free passing."""
from pathlib import Path
import csv
import statistics
import sys
from collections import defaultdict

def summary(path):
    with Path(path).open(newline="") as f:
        groups=defaultdict(list)
        for row in csv.DictReader(f):
            groups[row["mode"],row["variant"]].append(row)
    for a,rr in groups.items():
        n=len(rr)
        good=lambda r:int(r["contact"])==0 and int(r["out_ticks"])==0
        print(*a,n,
              "contacts",sum(int(r["contact"]) for r in rr),
              "centre-out cases",sum(int(r["out_ticks"])>0 for r in rr),
              "safe-by-those-two",sum(map(good,rr)),
              "pass-and-hold",sum(good(r) and r["pass"]=="true" and float(r["final_gap"])>6. for r in rr),
              "returned-behind",sum(good(r) and r["return_behind"]=="true" and float(r["final_gap"])<-7. for r in rr),
              "median_lat_RMS",round(statistics.median(float(r["lat_rms_first3"]) for r in rr),3))
if __name__=="__main__":
    summary(sys.argv[1])
