"""Compare straight-line witness against current legal replay without altering any driver."""
import csv,sys
from pathlib import Path
from public_roster_preview import assess,summary,profiles
from roster_perceived_preview import read
P=Path(sys.argv[1]); fs=read(P); pr,stock=profiles(P)
def readcsv(path):
    return {(int(x['tick']),int(x['car'])):x for x in csv.DictReader(open(path)) if 39180<=int(x['tick'])<=39840}
a=readcsv(P.with_suffix('.csv'));b=readcsv('wave-cluster-on.csv')
ix=a.keys()&b.keys();print('identical native frames',sum(a[k]==b[k] for k in ix),'/',len(ix))
for sec in [652.,653.,654.,654.5,655.,655.25,655.5,655.7,655.8,656.,656.25]:
    k=round((sec+2)*60)
    key=(k,18)
    if key not in pr: continue
    f=fs[k][18]; x=assess(18,f,pr[key])
    print(sec, 'single', stock[key], 'peers', [(i,round(p['ds'],1),round(p['sd'],1),round(p['brake'],1)) for i,p in f.items()],
        'probe (bumper, no touch, pairs, reserve)',{k:summary(r,18) for k,r in x.items()})
actual=[]
for k in range(39360,39730,3):
 x,y,z=(b.get((k,i-1)) for i in (18,9,13))
 if not (x and y and z): continue
 actual.append((k/60-2,float(y['s'])-float(x['s'])-5.0066,float(x['s'])-float(z['s'])-5.0))
for lo,hi in ((654.,656.),(656.,657.),(657.,658.5),(658.5,660.)):
 r=[z for z in actual if lo<=z[0]<hi]
 if r:print('Actual minimum same-station bumper',lo,hi,round(min(z[1] for z in r),2),round(min(z[2] for z in r),2))
