exec(open("v8-space-fit.py",encoding="utf-8").read().split("print(\"Matched rows")[0])
stats=[]
for idx,bay,carno,tick,age,a,p0,F,L,hull,w in rows:
 early=smooth(1.90,2.25,age)*(1.-smooth(2.82,3.30,age))
 pts=[add(p,sc(F,26*a)) for p in w[6]]
 presep=dot(sub(pts[2],pts[1]),F)
 maxRail=max(0.,dot(sub(pts[2],p0),L)+150-12)
 push=min(26*early,maxRail)
 pts[2]=add(pts[2],sc(L,-push))
 heel=min(12,max(0,27-dot(sub(pts[2],pts[1]),F)))*smooth(2.12,2.35,age)*(1-smooth(2.48,2.76,age))
 pts[2]=add(pts[2],sc(F,heel*2/3)); pts[1]=add(pts[1],sc(F,-heel/3))
 g=proxygap(pts,hull)
 lane=min(dot(sub(p,p0),L)+150-rad for p,rad in zip(pts,(17,9,9)))
 stats.append((g,lane,presep,idx,bay,carno,tick,age,push))
for idx in sorted(set(s[3] for s in stats)):
 x=[s for s in stats if s[3]==idx]
 print("min proxy",min(x),"span signed fore",min(s[2] for s in x),max(s[2] for s in x))
print("pre-step signed separation 2.25-2.43",sorted((s[3],s[7],round(s[2],1)) for s in stats if 2.25<=s[7]<2.43))
