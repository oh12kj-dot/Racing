import sys,itertools
from pathlib import Path
b=Path(sys.argv[1])
for seed in (1,4,1812594824):
 for x,y in (("baseline","stock"),("stock","opposite")):
  a=b/f"{x}-{seed}.csv"; c=b/f"{y}-{seed}.csv"
  if not (a.exists() and c.exists()): continue
  for la,lo in zip(a.open(),c.open()):
   if la!=lo:
    if la.count(",")<18 or lo.count(",")<18:continue
    print(seed,x,y,la.strip(),lo.strip(),sep=" | ")
    break
  else:
   print(seed,x,y,"matched")
