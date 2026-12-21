import csv,math,collections,sys
from pathlib import Path
for name in sys.argv[1:]:
 p=Path(name)
 first_finish={}
 for r in csv.DictReader(p.with_suffix('.csv').open()):
  try: c=int(r['car'])+1;t=float(r['sec']);lap=int(r['lap']);lapt=float(r['lap_time'])
  except (TypeError,ValueError):continue
  if lap>=9 and math.isfinite(lapt):first_finish.setdefault(c,t)
 events={}
 trace=(p.with_suffix('.err') if p.with_suffix('.err').exists() else Path('tactile-stock-force-8-4.err' if 'baseline-4' in p.name else '')); trace = Path('parallel-verified-stock-force-8-181.err') if p.name=='parallel-stock-8-181.csv' else trace
 if p.name=='baseline-4.csv':trace=Path('tactile-stock-force-8-4.err')
 for l in trace.open():
  z=l.split()
  if len(z)!=9 or z[0]!='CONTACT':continue
  try:t=int(z[1])/240-2;a=int(z[2]);b=int(z[3]);f=float(z[-1])
  except ValueError:continue
  phase=sum(t<first_finish.get(c,math.inf) for c in (a,b))
  g=events.setdefault((phase,a,b),[])
  if not g or t-g[-1][1]>2:g.append([t,t,f,f/240])
  else:
   g[-1][1]=t;g[-1][2]=max(f,g[-1][2]);g[-1][3]+=f/240
 print(p, 'finish epochs',len(first_finish))
 for phase in (2,1,0):
  x=[(t,b,f,j,i,k) for (a,i,k),g in events.items() if a==phase for (t,b,f,j) in g]
  print('  active count',phase,'events',len(x),'peak',round(max((a[2] for a in x),default=0)),'Ns',round(sum(a[3] for a in x)), 'list',[(round(t,2),i,k,round(f/1000,1)) for t,_,f,_,i,k in sorted(x)])

