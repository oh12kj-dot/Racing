exec(open("v8-space-fit.py",encoding="utf-8").read().split("print(\"Matched rows")[0])
samples=[]
for idi,bay,carno,tick,age,a,p0,F,L,hull,w in rows:
 gvals=[];raws=[]
 for role,shift in [(2,14),(6,26)]:
  pts=[add(p,sc(F,shift*a)) for p in w[role]]
  inner=max(range(1,3),key=lambda i:dot(pts[i],L))
  if role==6:
   allowance=max(0,dot(sub(pts[inner],p0),L)+150-12)
   boot=min(20*a,allowance)
   pts[inner]=add(pts[inner],sc(L,-boot))
  g=proxygap(pts,hull)
  gvals.append((g,role))
  if role==6:
   raws.append((proxygap([add(p,sc(F,shift*a)) for p in w[role]],hull),inner,dot(sub(pts[inner],p0),L)+138))
 samples.append((min(gvals),idi,bay,carno,tick,age,raws))
for i in sorted(set(v[1] for v in samples)):
 p=[s for s in samples if s[1]==i]
 print("worst",min(p),"rear inner leg frequency",{j:sum(s[6][0][1]==j for s in p) for j in [1,2]})
print("rear margin all effective boot geometry uses strict physical stripe (no clear-edge bonus)")
