from pathlib import Path
import csv,json,bisect,math
p=Path(__file__).parent
f=json.load(open(p/'assets/tracks/aoyama_ring.frames.json')); fs=f['frames']; ss=[r[0] for r in fs]; L=f['length']
def fd(d):return (d+L*.5)%L-L*.5
def frame(s):return fs[max(0,bisect.bisect_right(ss,s%L)-1)]
cases={4:[(21,17,375.3),(17,15,374.6),(19,21,375.5),(15,20,374.4),(20,0,374.4)],1812594824:[(17,15,102.8),(18,17,104.5),(20,18,106.0)],1:[(24,22,123.8)]}
for seed,group in cases.items():
 d={}
 with open(p.parent/'rejoin-asphalt-20261212'/f'release-v7-full-{seed}.csv')as a:
  for r in csv.DictReader(a):
   t=float(r['sec']); i=int(r['car'])+1
   if not any(t0-3.15<=t<=t0+.6 for _,_,t0 in group) or int(r['pit']) or int(r['run']):continue
   d.setdefault(t,{})[i]=tuple(float(r[k])for k in ['s','t','v','heading','throttle','brake'])
 for i,j,t0 in group:
  print(f'\n{seed} #{i}->#{j} before {t0:.2f}')
  for tm,cars in d.items():
   if not t0-3<=tm<=t0 or round(tm*20)%10 or i not in cars:continue
   s,y,v,h,ped,bk=cars[i]
   targets=sorted((fd(k[0]-s),id,k)for id,k in cars.items() if id!=i and 0<fd(k[0]-s)<75 and abs(k[1]-y)<2.0)
   nearest=targets[0] if targets else None
   selected=cars.get(j)
   if not selected and nearest:selected=nearest[2]
   if not selected:continue
   sp,t,u,yp,_,_=selected; ds=fd(sp-s)
   gap=ds-4.8-2.4*(abs(h)+abs(yp))
   front=gap+min(u,40.)**2/21-.43*v-v*v/17.6
   nxt=[(fd(k[0]-s),id,k)for id,k in cars.items() if id!=i and -50<fd(k[0]-s)< -4.8 and abs(k[1]-y)<2.1]
   if nxt:
    rds,rid,k=max(nxt); ur=k[2]; rear=-rds-4.9+v*v/22-(ur*.48+.48**2+(ur+.96)**2/18)
   else:rear=100.;rid=0
   alt=[]
   for side in [-1,1]:
    q=t+side*2.75
    if not all(-frame(s+dx)[11]+1.25< q < frame(s+dx)[10]-1.25 for dx in [0,10,20,35,50]):continue
    if any(id not in(i,j) and -20<fd(k[0]-s)<55 and abs(k[1]-q)<2.3 for id,k in cars.items()):continue
    alt.append(side)
   print(f'{tm:.2f} s={s:.0f} t={y:+.2f} v/u={v:.1f}/{u:.1f} d={ds:.1f} dT={t-y:+.2f} trueFront={gap:.1f} emergencyF/R={front:.1f}/{rear:.1f} rear={rid} flank={alt} pedals={ped:.2f}/{bk:.2f}')
