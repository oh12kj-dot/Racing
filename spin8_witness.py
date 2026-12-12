import csv,collections,math
old='../stall-queue-entitlement-20261212/queue-eye-full5-1'
def load(n):
 rows=collections.defaultdict(dict)
 for r in csv.DictReader(open(n+'.csv')):
  rows[float(r['sec'])][int(r['car'])+1]=r
 return rows
for f in ('production-5-1',old):
 rows=load(f); print(f)
 for t,c in rows.items():
  if 4 not in [int(c[8]['lap'])] or not(20<=float(c[8]['s'])<=235) or t%0.25!=0: continue
  p=c[8]; station=float(p['s'])
  peers=[(j,round(float(q['s'])-station,2),q['t'],q['v'])for j,q in c.items() if j!=8 and q['run']!='2' and abs(float(q['s'])-station)<18]
  if (float(p['t'])>10 or float(p['v'])<8) and t>475 and t<510: continue
  print(t,tuple(p[x] for x in ('s','t','v','heading','brake','throttle','edge')),peers)
