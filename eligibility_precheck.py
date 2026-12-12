import sys
A=[]
for l in open(sys.argv[1] if len(sys.argv)>1 else '../active-snake-20261212/active-snake-8-37.err'):
 if l.startswith('SNAKE_ACT '):
  q=l.split(); k=int(q[1])
  if 737<=k/60-2<=746:A.append((k,float(q[6]),float(q[5])))
for floor in [.10,.08,.065,.05,.03,.0]:
 group=[]; prev=0; m=0; G=[]
 for k,a,b in A:
  sign=(1 if b>0 else -1) if abs(a)>=floor and abs(b)>=.10 and a*b<0 else 0
  if sign!=prev or sign==0:m=0
  if sign:
   m+=1
   if m==7:G.append((round(k/60.-2,3),sign))
  prev=sign
  group.append(m)
 print(floor,max(group),G[:20])
