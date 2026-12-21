from pathlib import Path
import sys
def read(p):
 return dict(line.split("=",1) for line in p.read_text(encoding="utf-8-sig").splitlines() if "=" in line)
a,b=map(Path,sys.argv[1:3])
paths=sorted(a.glob("crew.txt.b*-t*"))
assert len(paths)==7, len(paths)
for x in paths:
 p=read(x);q=read(b/x.name)
 keys=["pose_hash","selected_off_mask","selected_body_lift_cm","selected_hub_lift_cm","selected_workers"]
 keys += sorted(set(k for k in {*p,*q} if k.startswith("worker_")))
 assert all(p.get(k)==q.get(k) for k in keys),(x.name,[(k,p.get(k),q.get(k)) for k in keys if p.get(k)!=q.get(k)])
 print("Formula same replay pose, components, wheel mask and lift:",x.name,len(keys))
