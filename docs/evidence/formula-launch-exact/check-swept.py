from pathlib import Path
import math
# Exact stamped planar state, constant headings and velocities over the requested horizon.
def scaled(v,s): return tuple(q*s for q in v)
def sub(a,b):return tuple(x-y for x,y in zip(a,b))
def add(a,b):return tuple(x+y for x,y in zip(a,b))
def dot(a,b):return sum(x*y for x,y in zip(a,b))
def norm(a):return scaled(a,1/math.hypot(*a))
def rot(a):return (-a[1],a[0])
def axes(a):return norm(a[1]),rot(norm(a[1]))
def sweep(a,b,horizon):
 # Intersect continuous time intervals on all 4 SAT axes; absent => definite separation
 # in the fixed-yaw, constant-velocity model, not a universal safety guarantee.
 pa,_,va=a;pb,_,vb=b
 dp,dv=sub(pb,pa),sub(vb,va)
 af,ar=axes(a);bf,br=axes(b)
 beg,end=0.,horizon
 gap=-math.inf
 for axis in (af,ar,bf,br):
  reach=2.70*(abs(dot(af,axis))+abs(dot(bf,axis)))+.95*(abs(dot(ar,axis))+abs(dot(br,axis)))
  q,r=dot(dp,axis),dot(dv,axis)
  gap=max(gap,abs(q)-reach)
  if abs(r)<1.e-10:
   if abs(q)>reach:beg=math.inf
  else:
   k1,k2=((-reach-q)/r,(reach-q)/r)
   beg=max(beg,min(k1,k2));end=min(end,max(k1,k2))
 return (beg if beg<=end else None),gap
l=Path('target/witnessonly.err').read_text(encoding='utf-8',errors='replace').splitlines()
poses={}
for row in l:
 q=row.split()
 if q and q[0]=='POS':
  j,i=map(int,q[1:3]);v=tuple(map(float,q[3:]));poses[j,i]=(v[:2],v[2:4],v[4:])
for j in (462,490,500,510,516,519,521,522):
 a,b=poses[j,22],poses[j,24]
 time,margin=sweep(a,b,.5)
 # A control reproducing the 4.18m stationary lateral offset, with identical speed and
 # aligned constant headings. Keep longitudinal s and closing from the same state.
 f,n=axes(b);ds=dot(sub(a[0],b[0]),f)
 close=max(0.,dot(sub(b[2],a[2]),f))
 near_parallel=[]
 for sign in (-1.,1.):
  subj=(add(b[0],add(scaled(f,ds),scaled(n,sign*4.18))),b[1],sub(b[2],scaled(f,close)))
  near_parallel.append(sweep(subj,b,.5))
 assert all(t is None for t,_ in near_parallel),near_parallel
 print('SAT',j,round(j/60,4),time,margin,near_parallel)
for row in l:
 if row.startswith('WIT ') and int(row.split()[1]) in (582,610,620,630,635,638,639,640,641,642):
  print(row)
