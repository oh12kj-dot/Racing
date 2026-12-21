exec(open("v8-space-fit.py",encoding="utf-8").read().split("print(\"Matched rows")[0])
def bodygap(p,hull,r=0):
 c,ax=hull
 return min(boxgap(tuple(dot(sub(p,c),a) for a in ax),lo,hi) for lo,hi in boxes)-r
def bend(a,b,k,l1=43,l2=43):
 v=sub(b,a); u=norm(v); d=min(max(length(v),1.),85.9)
 x=(l1*l1-l2*l2+d*d)/(2*d); h=sqrt(max(0,l1*l1-x*x))
 return add(add(a,sc(u,x)),sc(norm(sub(k,sc(u,dot(k,u)))),h))
def leg(a,k,b,hull):
 return min([bodygap(lerp(a,k,t/8),hull,10.5) for t in range(9)]+[bodygap(lerp(k,b,t/8),hull,8.) for t in range(9)])
for p in sorted(Path("native-f1-v8-rear-probe").glob("crew.txt.b5-*")):
 d=read(p)
 tick=round(float(d["selected_probe_tick"]))
 if d["selected_box"]!="22" or "worker_6_xyz" not in d: print("tag missing exact car",p.name);continue
 q=min(races,key=lambda k:abs(k-tick))
 car=races[q]["1"]
 hull=(center(car),caraxes(car))
 hp,fl,fr=[tuple(float(v) for v in x.split(",")) for x in d["worker_6_xyz"].split(";")]
 # Hips face near the removed tyre; bracket with both plausible fore/aft pelvis limits.
 _,F,L=axes(4150,20)
 _,Fc,Lc=axes(car["s"],car["t"])
 feet=[]
 for pt in (fl,fr):
  foot=bodygap(pt,hull,14)
  toe=min(bodygap(add(pt,sc(direc,6.)),hull,14) for direc in (F,sc(F,-1),L,sc(L,-1)))
  feet.append((round(foot,2),round(toe,2)))
 def scale_knee(K):
  gs=[]
  for j,ft in enumerate((fl,fr)):
   sgn=1 if j else -1
   # Bracket hip offset rather than claiming to reconstruct the authored knee.
   for X in (-8.,0.,8.):
    for Y in (-10.,0.,10.):
     h=add(add(hp,sc(F,X)),sc(L,Y*sgn))
     k=bend(h,ft,K)
     gs.append(leg(h,k,ft,hull))
  return round(min(gs),2),round(max(gs),2)
 print(p.name,tick,"feet min incl toe",feet,"knee -F,+F,+L/-L",
  scale_knee(norm(add(sc(F,-1),sc(L,-.45)))),scale_knee(norm(add(F,sc(L,-.20)))),scale_knee(L),scale_knee(sc(L,-1)),
  "native cumulative",d["min_withdrawal_body_clearance_cm"],d["withdrawal_worst_age"])
