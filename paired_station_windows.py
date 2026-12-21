
import collections,csv
from pathlib import Path
L=4139.08709292
paths=['../gt3-launch-causes-1216/target/audit_W-3-5.csv','target/trial_W-3-5.csv']
def read(p):
 d=collections.defaultdict(list)
 for r in csv.DictReader(open(p)):
  if None not in r.values():d[int(r['car'])].append(r)
 return d
a,b=map(read,paths)
def delta(x,y):return (y-x+L/2)%L-L/2
def label(t,rows,i=23,j=21):
 x,y,z=rows[24][t-1],rows[22][t-1],rows[21][t-1]
 f=lambda r,k:float(r[k])
 return tuple(round(q,3)for q in (t/60,f(x,'s'),f(x,'kmh'),f(x,'applied_br'),int(x['lead'])+1,
        delta(f(x,'s'),f(y,'s')),f(y,'t')-f(x,'t'),f(y,'kmh')-f(x,'kmh'),
        delta(f(x,'s'),f(z,'s')),f(z,'t')-f(x,'t'),f(z,'kmh')-f(x,'kmh')))
print('same Time Stamp: time/s/V/br/hard id/leader22 ds/dt/dv/leader21 ds/dt/dv, dv is other minus ego')
for i in [16,20,21,25,30,36,45,54,60,90]:
 print('stock',label(i,a),'trial',label(i,b))
print('same Track Coordinate: requested/actual s, with sample timestamps')
for point in [3950.40,3950.75,3970,3990,4010,4017,4020,4050,4070,4090,4116,4122,4129,4134,4145,4155]:
 z=[]
 for d in (a,b):
  k=next(int(q['frame']) for q in d[24] if 3950.367+delta(3950.367,float(q['s'])) >= point)
  z.append(label(k,d))
 print(point,'stock',z[0],'trial',z[1], 'advance',round(z[0][0]-z[1][0],3))
