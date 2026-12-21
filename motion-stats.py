from pathlib import Path
from collections import defaultdict
from math import dist
import sys,statistics,re
folder=Path(sys.argv[1])
def load(p):
 return dict(line.split("=",1) for line in p.read_text(encoding="utf-8-sig").splitlines() if "=" in line)
seqs=defaultdict(list); segments=[]
for p in sorted(folder.glob("crew.txt.b*-t*")):
 d=load(p)
 if not 0<float(d["selected_crew_route"])<1: continue
 for k,v in d.items():
  if not re.fullmatch(r"worker_[0-9]+_xyz",k):continue
  seqs[(p.name.split("-")[0],d["selected_box"],k)].append((float(d["selected_probe_tick"]),tuple(float(t) for t in v.split(";")[0].split(",")),p.name))
contig=0
for key,seq in seqs.items():
 dur=0.
 for a,b in zip(seq,seq[1:]):
  dt=(b[0]-a[0])/60
  if .015<=dt<=.18:
   ds=dist(a[1],b[1])
   segments.append((ds/dt,ds,dt,key,b[2]))
   dur+=dt;contig=max(contig,dur)
  else:dur=0
segments.sort()
assert segments
i=int(.95*(len(segments)-1))
print(f"segments={len(segments)}, median={statistics.median(s[0] for s in segments):.3f}cm/s, p95={segments[i][0]:.3f}cm/s, contiguous={contig:.3f}s")
print("peak rate:",segments[-1])
print("peak displacement:",max(segments,key=lambda s:s[1]))
