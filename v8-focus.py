exec(open("v8-space-fit.py",encoding="utf-8").read().split("print(\"Matched rows")[0])
row=next(r for r in rows if r[2]==1 and r[3]==14328)
idx,bay,carno,tick,age,alpha,p0,F,L,hull,w=row
cc,ax=hull
for role in [2,6]:
 print(role,[tuple(round(dot(sub(p,cc),a),2) for a in ax) for p in w[role]])
 shifts= [0,10,20,24,26,32,40]
 for sh in shifts:
  if role==2:sh*=1
  pts=[add(p,sc(F,sh)) for p in w[role]]
  print("relative fore",sh,"proxy",proxygap(pts,hull),"3-point",
   [round(min(boxgap(tuple(dot(sub(p,cc),a) for a in ax),lo,hi)-rad for lo,hi in boxes),2)
    for p,rad in zip(pts,(18,18,18))])
