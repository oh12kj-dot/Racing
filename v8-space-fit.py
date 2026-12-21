from pathlib import Path
from math import sqrt,dist
from bisect import bisect_left
import json,re,itertools
repo=Path.cwd().parents[1]; pkg=repo/"build/start-menu-layout-1215/pit-formula-v7-package/RaceSpectator"
track=json.loads((pkg/"SimAssets/tracks/aoyama_ring.frames.json").read_text(encoding="utf-8-sig")); frames=track["frames"]; lap=track["length"]
times=[f[0] for f in frames]
races={q:cars for q,cars in map(json.loads,Path("v7-ffi-geometry.jsonl").read_text().splitlines())}
boxes=[((-244,-53,0),(-121,53,29)),((-125,-79,0),(118,79,16)),((-126,-73,16),(37,73,53)),
((-230,-32,13),(56,32,75)),((-84,-26,62),(46,26,98)),((44,-30,7),(204,30,58)),
((198,-16,8),(286,16,48)),((253,-98,3),(302,98,29)),((-246,-60,45),(-193,60,96)),((28,-59,47),(49,59,69))]
def dot(a,b):return sum(x*y for x,y in zip(a,b))
def add(a,b):return tuple(x+y for x,y in zip(a,b))
def sub(a,b):return tuple(x-y for x,y in zip(a,b))
def sc(a,k):return tuple(x*k for x in a)
def length(a):return sqrt(dot(a,a))
def norm(a):return sc(a,1/max(1e-12,length(a)))
def lerp(a,b,k):return add(sc(a,1-k),sc(b,k))
def cross(a,b):return (a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0])
def qrot(p,q):
 v=q[:3]; a=sc(cross(v,p),2.)
 return add(add(p,sc(a,q[3])),cross(v,a))
def axes(s,t):
 def c(u):
  u%=lap
  j=max(1,min(len(times)-1,bisect_left(times,u)))
  a,b=frames[j-1],frames[j]
  f=lerp(a,b,(u-a[0])/max(1.e-8,b[0]-a[0]))
  c=(f[1]*100,f[3]*100,f[2]*100)
  l=(f[4],f[6],f[5])
  return add(c,sc(l,t*100)),l
 p,l=c(s)
 q,_=c(s-1)
 r,_=c(s+1)
 f=norm(sub(r,q))
 return p,norm((f[0],f[1],0.)),norm((l[0],l[1],0.))
def smooth(a,b,x):
 v=max(0,min(1,(x-a)/(b-a)))
 return v*v*(3-2*v)
def boxgap(p,lo,hi):
 d=[abs(x-(a+b)*.5)-(b-a)*.5 for x,a,b in zip(p,lo,hi)]
 return sqrt(sum(max(0,x)**2 for x in d))+min(0,max(d))
def center(car):
 ww=tuple(sum(k)/4 for k in zip(*car["w"]))
 floor,*_=axes(car["s"],car["t"])
 return (ww[0],ww[1],floor[2])
def caraxes(car):
 return tuple(qrot(axis,car["q"]) for axis in ((1,0,0),(0,1,0),(0,0,1)))
def proxygap(pts,hull):
 c,ax=hull
 hip,fl,fr=pts
 samples=[(hip,18.),(fl,18.),(fr,18.)]
 # Conserve lower-body envelope: foot projection, plus two sampled shin/thigh spans.
 for ft in (fl,fr):
  for u in (.27,.50,.73): samples.append((lerp(hip,ft,u),10.5))
 return min(min(boxgap(tuple(dot(sub(p,c),a) for a in ax),lo,hi) for lo,hi in boxes)-rad for p,rad in samples)
def read(p):return dict(a.split("=",1) for a in p.read_text(encoding="utf-8-sig").splitlines() if "=" in a)
rows=[]
for p in sorted(Path("native-f1-v7-prep-map").glob("crew.txt.b*-t*")):
 d=read(p); m=re.search(r'b([0-9]+)-t([0-9]+)$',p.name); idx,fr=map(int,m.groups())
 bay=int(d["selected_box"]); tick=round(float(d["selected_probe_tick"]))
 if bay<0 or not all("worker_"+str(i)+"_xyz" in d for i in range(10)): continue
 q=min(races,key=lambda k:abs(k-tick))
 if abs(q-tick)>1:continue
 sbox=3820+15*bay
 eligible=[(abs((car["s"]-sbox+lap*.5)%lap-lap*.5)+abs(car["t"]-20)*3,int(k),car) for k,car in races[q].items() if car["phase"] in (3,4)]
 if not eligible:continue
 cost,carno,car=min(eligible)
 if cost>9: continue
 age=1.9+fr*.1
 alpha=smooth(1.91,2.4,age)*(1-smooth(2.48,3.2,age))
 if alpha<.001: continue
 p0,F,L=axes(sbox,20)
 workers=[[tuple(float(v) for v in x.split(",")) for x in d["worker_"+str(i)+"_xyz"].split(";")] for i in range(10)]
 rows.append((idx,bay,carno,q,age,alpha,p0,F,L,(center(car),caraxes(car)),workers))
print("Matched rows",len(rows),"cars",sorted(set(r[2] for r in rows)))
for i in sorted(set(r[0] for r in rows)):
 x=[r for r in rows if r[0]==i]
 print("ordinal,bay,car",x[0][:3],"ticks",x[0][3],x[-1][3])
def eval_offsets(front,rear,fSleeve,rSleeve,wantWorst=False):
 gaps=[100.,100.,100.]
 worst=[None]*3
 for idx,bay,carno,tick,age,alpha,p0,F,L,hull,w in rows:
  new=list(w)
  new[2]=[add(p,sc(add(sc(F,front),sc(L,-fSleeve)),alpha)) for p in w[2]]
  new[6]=[add(p,sc(add(sc(F,46.-rear),sc(L,-rSleeve)),alpha)) for p in w[6]]
  for role in (2,6):
   lane=min(dot(sub(p,p0),L)+150-rad for p,rad in zip(new[role],(17.,9.,9.)))
   gap=proxygap(new[role],hull)
   sep=min(dist(new[role][0][:2],new[j][0][:2]) for j in range(10) if j!=role)
   for k,h in enumerate((gap,lane,sep)):
    if h<gaps[k]: gaps[k]=h; worst[k]=(idx,box if False else bay,carno,tick,age,role)
 return (gaps,worst) if wantWorst else gaps
for cand in ((0.,46.,0.,0.),(0.,0.,0.,0.),(14.,20.,0.,0.),(18.,20.,0.,0.),(18.,20.,2.,2.)):
 print(cand,eval_offsets(*cand,wantWorst=True))
pool=[]
for c in itertools.product(range(6,29,2),range(4,31,2),(0,),(0,)):
 g=eval_offsets(*c)
 if g[2]>37:
  pool.append((min(g[0],g[2]-37),g,c))
print("candidate lower-body proxy ranking",sorted(pool,reverse=True)[:8])
