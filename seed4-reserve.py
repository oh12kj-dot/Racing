import csv,pathlib,math,json,bisect
p=pathlib.Path(__file__).parent
base=p.parent/'rejoin-asphalt-20261212/release-v7-full-4.csv'
frames=json.load((p/'assets/tracks/aoyama_ring.frames.json').open())['frames']; xs=[f[0] for f in frames]; L=4139.7
def frame(s):return frames[max(0,bisect.bisect_right(xs,s%L)-1)]
def dist(s):return ((s+L/2)%L)-L/2
def emergency(v,u,g):
 for j in range(1,101):
  q=j*.025
  t=min(q,u/10.5); y=u*t-5.25*t*t
  x=v*min(.43,q)
  t=max(0,min(q-.43,v/8.3)); x+=v*t-4.15*t*t
  if y-x+g<1.25: return y-x+g
 return g+u*u/21-v*.43-v*v/16.6
ds={}
with base.open() as f:
 for r in csv.DictReader(f):
  t=float(r['sec'])
  if t>382:break
  if t<365:continue
  i=int(r['car'])+1
  if int(r['run'])!=0 or int(r['pit'])!=0:continue
  ds.setdefault(t,{})[i]=[float(r[k]) for k in ['s','t','v','heading','throttle','brake']]
print('candidate early snapshot sampled at 5Hz; unverified status')
for time, cars in ds.items():
 if round(time*20)%4:continue
 for i in (15,17,19,20,21,24):
  if i not in cars:continue
  s,t,v,yaw,pedal,b=cars[i]
  if not 3590<s<3800 or not 7<v<23:continue
  options=[]
  for j,(s2,t2,v2,y2,p2,b2) in cars.items():
   d=dist(s2-s)
   if j==i or not 5<d<39 or abs(t2-t)>=2.:continue
   options.append((d,j,s2,t2,v2,y2,p2,b2))
  if not options:continue
  d,j,s2,t2,v2,y2,p2,b2=min(options)
  if v2>22 or v>v2+.25:continue
  g=d-4.8-abs(y2)*1.0
  res=emergency(v,v2,g)
  if res<1.25:continue
  for side in [-1,1]:
   target=t2+side*2.75
   if not -frame(s)[11]+1.25<target<frame(s)[10]-1.25:continue
   near=[k for k,(sk,tk,vk,yk,pk,bk) in cars.items() if k not in (j,i) and -16<dist(sk-s)<40 and abs(tk-target)<2.35]
   if near:continue
   print(f'{time:.2f} #{i}->{j} s={s:.0f} t={t:.2f}->{target:.2f} speeds={v:.2f}/{v2:.2f} bgap={g:.2f} reserve={res:.2f} p={pedal:.2f}/{p2:.2f} yaw={yaw:.2f}/{y2:.2f}')
