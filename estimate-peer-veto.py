from pathlib import Path
import csv,math
p=Path('../eight-queue-20261212/debug-4-late.csv'); L=4139.7
D={}
with p.open() as f:
 for r in csv.DictReader(f):
  t=float(r['sec'])
  if 535<=t<=560:
   D.setdefault(t,{})[int(r['car'])+1]=r
def fv(r,*keys):return tuple(float(r[x])for x in keys)
def ds(a,b):return (a-b+L/2)%L-L/2
valid=[]; veto=[]
for t,row in D.items():
 if 14 not in row or t-.25 not in D: continue
 e=row[14]; s,et,v,h=fv(e,'s','t','v','heading')
 p0=D[t-.25]
 if int(float(e['rejoin']))==0 or not 7<v<11.5:continue
 ext=.95*abs(math.cos(h))+2.35*abs(math.sin(h)); ell=2.35*abs(math.cos(h))+.95*abs(math.sin(h))
 conf=[]
 for i,r in row.items():
  if i==14 or i not in p0 or float(r['run'])!=0:continue
  si,y,u,h1=fv(r,'s','t','v','heading'); d=ds(si,s)
  if abs(d)>130 or abs(y-et)>15:continue
  udot=(y-float(p0[i]['t']))/.25
  ol=2.35*abs(math.cos(h1))+.95*abs(math.sin(h1))
  ow=.95*abs(math.cos(h1))+2.35*abs(math.sin(h1))
  for a in [0.,.4,.8,1.2,1.6]:
   dx=d+(u-v)*a;dy=y+udot*a-et
   if abs(dx)<ol+ell+3+a*a and abs(dy)<ext+ow+.9+a*a:
    conf.append((i,round(a,1)));break
 if conf:veto.append((t,conf))
 else:valid.append(t)
print(f'{len(valid)} clear / {len(veto)} blocked')
print('some clear',valid[:30])
print('near t559', [x for x in veto if 558.5<x[0]<559.2][:7])
