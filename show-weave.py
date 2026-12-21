import sys,statistics
from pathlib import Path
d=Path(sys.argv[1]); a,b,i=float(sys.argv[2]),float(sys.argv[3]),int(sys.argv[4]); tms={}
for l in d.open():
 z=l.split()
 if len(z)<13 or z[0]!='WEAVE':continue
 k,j,lap=map(int,z[1:4]); tm=k/60-2
 if a<=tm<=b:
  s,t,v,y,r,dth,th,br=map(float,z[4:12])
  tms.setdefault(k,{})[j]=(s,t,v,y,r,dth,th,br,lap,' '.join(z[12:]))
L=4139.7
for k,rows in sorted(tms.items()):
 if i not in rows or k%60:continue
 car=rows[i]; s,t,v,y,r,dth,th,br,lap,owner=car
 ahead=sorted((round((o[0]-s+L/2)%L-L/2,1),j,round(o[1],1),round(o[2]*3.6), 'Y' if 'yellow=true' in o[-1] else '-', 'R' if 'rejoin=true' in o[-1] else '-') for j,o in rows.items() if j!=i and abs((o[0]-s+L/2)%L-L/2)<110)
 print(f'{k/60-2:.1f} #{i} lap{lap} s{s:.1f} side{t:+.2f} {v*3.6:.1f}kmh yaw{y:+.2f} steer{dth:+.2f} pedals{th:.2f}/{br:.2f}',owner,'nearby',ahead)
