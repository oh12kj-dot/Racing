import csv,sys,json,statistics,collections
def read(n):
 d={}
 for x in csv.DictReader(open(n+'.csv')):
  if not x.get('dnf'):continue
  d[int(x['tick']),int(x['car'])]=x
 return d
def compare(a,b):
 A=read(a);B=read(b);keys=sorted(A.keys()&B.keys())
 delta=[k for k in keys if A[k]!=B[k]]
 if not keys: print('no matched rows');return
 print('comparison',a,b,'overlap',len(keys),'diff',len(delta),'first',[(A[k]['sec'],k[1]+1) for k in delta[:5]],'max window',A[keys[-1]]['sec'])
 for n,d in [(a,A),(b,B)]:
  js=json.load(open(n+'.run.json')); cap=5 if '5-1' in n or 'full5-1' in n else 8
  fin=[x for x in js['cars'] if x['dnf']==0 and x['laps']>cap]
  last=js['sec']; print(n,'end',last,'finish',len(fin),'DNF',[(x['car'],x['dnf']) for x in js['cars'] if x['dnf']],'stops',collections.Counter(x['stops'] for x in js['cars']),'passes',js['engagement_pass_events'])
  metrics=[]
  for i in range(24):
   q=[r for (tick,j),r in sorted(d.items()) if j==i and int(r['lap'])>cap and int(r['run'])==0]
   if q:metrics.append(float(q[0]['sec']))
  if metrics:print(' first/median/p90/last retained',min(metrics),statistics.median(metrics),sorted(metrics)[int(0.90*(len(metrics)-1))],max(metrics))
if __name__=='__main__':
 compare(*sys.argv[1:])
