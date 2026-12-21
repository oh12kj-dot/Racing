exec(open("v8-space-fit.py",encoding="utf-8").read().split("print(\"Matched rows")[0])
row=next(r for r in rows if r[2]==1 and r[3]==14346)
idx,bay,carno,tick,age,a,p0,F,L,hull,w=row
cc,ax=hull
print("a",a)
pts=[add(p,sc(F,26*a)) for p in w[6]]
for i,p in enumerate(pts):
 h=tuple(dot(sub(p,cc),b) for b in ax)
 print(i,h,"point gap",min(boxgap(h,lo,hi) for lo,hi in boxes)-(18 if i==0 else 14),"paint",dot(sub(p,p0),L)+150-(17 if i==0 else 9))
for f0 in (0,4,8,12):
 for f1 in (16,20,24,28):
  q=list(pts)
  q[1]=add(q[1],sc(L,-f0))
  q[2]=add(q[2],sc(L,-f1))
  g=proxygap(q,hull)
  rail=min(dot(sub(p,p0),L)+150-(17 if i==0 else 9) for i,p in enumerate(q))
  if rail>.1 and g>-6: print(f0,f1,round(g,2),round(rail,2))
