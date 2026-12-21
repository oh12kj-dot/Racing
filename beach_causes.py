import csv, pathlib
for seed,car,ret in [(1,11,339.35),(4,1,451.35),(1812594824,1,344.8)]:
 for arm in ("baseline","world"):
  path=pathlib.Path(f"{arm}-{seed}.csv"); rows=[]
  for r in csv.DictReader(path.open()):
   try:
    if int(r["car"])==car and ret-90<=float(r["sec"])<=ret: rows.append(r)
   except (TypeError,ValueError):continue
  if not rows:continue
  print(seed,car+1,arm,"near zero+braked sec",sum(float(r["v"])<3. and float(r["brake"])>.08 for r in rows)*.05,"crawl sec",sum(.31<float(r["throttle"])<.33 for r in rows)*.05)
  for r in rows[::100]:
   print(*[r[k] for k in ("sec","s","t","v","heading","brake","throttle","leadgap","dnf")])
