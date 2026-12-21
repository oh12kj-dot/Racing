from pathlib import Path
import csv,math,sys
from collections import defaultdict
f=Path(sys.argv[1]); frames=defaultdict(dict); finish={}
for r in csv.DictReader(f.open()):
 try:
  t=float(r['sec']);i=int(r['car'])+1;s=float(r['s']);v=float(r['v']); lat=float(r['t']); k=float(r['kappa']); pit=int(r['pit']); brake=float(r['brake']); throttle=float(r['throttle']); lap=int(r['lap'])
 except (TypeError,ValueError):continue
 if lap>=9 and math.isfinite(float(r['lap_time'])):finish.setdefault(i,t)
 frames[round(t*20)][i]=(s,v,lat,k,pit,brake,throttle)
L=4139.0
out=[]
look=dict()
for tick in sorted(frames):
 if tick-4 not in frames or tick+4 not in frames:continue
 F=frames[tick];P=frames[tick-4];Q=frames[tick+4]; t=tick/20
 if len(F)!=24 or len(P)!=24 or len(Q)!=24:continue
 vlong={i:((Q[i][0]-P[i][0]+L/2)%L-L/2)*2.5*(1-F[i][2]*F[i][3]) for i in F}
 for i,(s,v,lat,k,pit,brake,ped) in F.items():
  if i not in finish or t-finish[i]<6 or pit or abs(k)>.004:continue
  for j,(ss,vv,llt,_kk,pp,*__) in F.items():
   if (j in finish and t>=finish[j]) or i==j or pp:continue
   ds=((ss-s+L/2)%L-L/2)
   closing=vlong[j]-vlong[i]
   if not -165<ds<-12 or closing<5 or abs(lat-llt)>4.6:continue
   excess=-ds-14-6*(closing+2.4)
   if (i,j) not in look or t-look[i,j][0]>.11 or (look[i,j][1] > 0) != (excess > 0):
    if abs(excess)<12 and t-finish[i]>10:out.append((t,i,j,round(ds,1),round(closing,2),round(excess,1),round(v*3.6,1),round(vv*3.6,1),round(lat-llt,1)))
   look[i,j]=(t,excess)
for z in out:print(*z)
