import csv,sys
from collections import defaultdict
a=sys.argv[1]
R=defaultdict(dict)
for r in csv.DictReader(open(a+'.csv')):
 if r.get('dnf'):R[int(r['tick'])][int(r['car'])+1]=r
act=[]
for line in open(a+'.err'):
 if line.startswith('ATTITUDE_DIFF '):
  _,k,*rest=line.split(); p={x.split('=')[0]:x.split('=')[1] for x in rest}
  k=int(k);q=R[(k+2)//3*3]; s=float(p['s']); t=float(p['t']); 
  ds=lambda x:abs((x-s+2069.5435)%4139.087-2069.5435)
  cost=lambda r:ds(float(r['s']))+2.*abs(float(r['t'])-t)
  i,r=min(q.items(), key=lambda pair:cost(pair[1]))
  act.append((k/60-2,i,p['age'],r['lap'],s,t,float(p['yaw']),float(p['short']),cost(r)))
E={};
for a in act:E.setdefault((a[1],a[3]),a)
print('first active epoch records',len(act),list(E.values())[:18])
