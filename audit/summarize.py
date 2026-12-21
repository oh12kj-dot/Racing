from pathlib import Path
import csv,json,statistics,collections
d=Path('audit')
out={}
for f in sorted(d.glob('v2-*.csv.summary')):
 arr=list(csv.DictReader(f.open())); stats={}
 for k in ['move','t20','t50','t100','spin20s','brake10s','hit_kn']:
  vals=[float(x[k]) for x in arr if float(x[k])>=0]
  stats[k]=[len(vals), min(vals) if vals else None, statistics.median(vals) if vals else None, max(vals) if vals else None]
 out[f.name]={'field':stats,'lead':arr[0],'tail':arr[-1]}
print(json.dumps(out,indent=2))
