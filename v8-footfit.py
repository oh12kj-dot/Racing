exec(open("v8-space-fit.py",encoding="utf-8").read().split("print(\"Matched rows")[0])
row=next(r for r in rows if r[2]==1 and r[3]==14328)
idx,bay,carno,tick,age,alpha,p0,F,L,hull,w=row
print("raw lane margins",[(i,[round(dot(sub(p,p0),L)+150-rad,2) for p,rad in zip(w[i],(17,9,9))]) for i in (2,6)])
for outward in (10,14,16,18,20,23):
  # Keep the outer boot planted; ease the inner boot onto the same safe rail.
  feet=[add(p,sc(F,26)) for p in w[6]]
  k=min(range(1,3),key=lambda j:dot(sub(feet[j],hull[0]),hull[1][1]))
  feet[k]=add(feet[k],sc(L,-outward))
  g=proxygap(feet,hull)
  mg=min(dot(sub(p,p0),L)+150-rad for p,rad in zip(feet,(17.,9.,9.)))
  print("inner foot outward",outward,"lower proxy",round(g,2),"paint margin",round(mg,2),"fore foot spacing",round(abs(dot(sub(feet[1],feet[2]),F)),2))
