from pathlib import Path
from collections import defaultdict
import sys,json,csv,hashlib,os
p=Path(__file__).resolve().parent
def contacts(path):
 eps=defaultdict(list)
 with path.open() as f:
  for line in f:
   z=line.split()
   if len(z)!=9 or z[0]!='CONTACT':continue
   tick,i,j=map(int,z[1:4]); t=tick/240.-2.
   s,sj,depth,closing,f=map(float,z[4:])
   if t<float(os.getenv("FORCE_START","200")) or t>float(os.getenv("FORCE_END","305.06")):continue
   key=i,j
   if not eps[key] or t-eps[key][-1]['end']>2:
    eps[key].append(dict(start=t,end=t,s=s,pair=key,peak=0.,maxdepth=0.,maxclosing=0.,impulse=0.))
   a=eps[key][-1];a['end']=t;a['peak']=max(a['peak'],f)
   a['maxdepth']=max(a['maxdepth'],depth);a['maxclosing']=max(a['maxclosing'],closing);a['impulse']+=f/240
 return sorted([x for a in eps.values() for x in a],key=lambda x:x['start'])
for mode in sys.argv[1:] or ['align2forces','align2cascade']:
 pp=p/f'{mode}-37.err'
 es=contacts(pp)
 print(json.dumps(dict(mode=mode,count=len(es),peak20k=sum(e['peak']>=20000 for e in es),impulse1000=sum(e['impulse']>=1000 for e in es),summedNs=sum(e['impulse'] for e in es)),indent=2))
 for e in es:
  print(json.dumps({k:round(v,3) if isinstance(v,float) else v for k,v in e.items()}))



