from pathlib import Path
from statistics import median
import json,os,sys
p=Path(__file__).parent
q=p.parent/'race-passing-20261212'
sys.path.insert(0,str(q))
os.chdir(q)
import passing_metrics as m
arms=[q/'queueonly-37.csv',p.parent/'rejoin-asphalt-20261212'/'align3-37.csv',p/'align3spin-road2-opt-37.csv']
for x in arms:
 if x.with_suffix('.log').exists():
  a=m.stats(x)
  print(x.stem,{k:a[k] for k in ('finish','dnf','deep','off','spin','hits','median','passes_clean','passes_top12','mean_active_kmh')},flush=True)
