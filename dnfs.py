import csv, collections, pathlib
for arm in ("baseline","stock","world"):
 for seed in (1,4,1812594824):
  first={}
  path=pathlib.Path(f"{arm}-{seed}.csv")
  for r in csv.DictReader(path.open()):
   try:
    c=int(r["car"])+1
    if int(r["run"])!=0 and c not in first:
     first[c]=tuple(r[k] for k in ("sec","lap","s","t","v","heading","brake","throttle","leadgap","dnf"))
   except (ValueError,TypeError):pass
  if first:print(arm,seed,first)
