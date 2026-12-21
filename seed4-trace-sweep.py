exec(open('seed4-reserve.py').read().split("print('candidate")[0])
for tm,ego,j in [(375.8,21,17),(376.4,21,17),(377.,21,17),(376.8,19,21)]:
 car=ds[tm][ego]; leader=ds[tm][j]; s0,y0,v=car[:3]
 yt=leader[1]-2.75
 worst=[]
 for k in range(56):
  at=k*.05; x=s0+v*at; z=min(1.,at/2.3)
  y=y0+(yt-y0)*(10*z**3-15*z**4+6*z**5)
  for id,other in ds[round(tm+at,2)].items():
   if id in (ego,j):continue
   ss,tt,vv,ya,_,_=other
   dx=abs(dist(x-ss)); dy=abs(y-tt)
   clearance=max(dx-5.1,dy-2.25-abs(ya)*2.4)
   worst.append((clearance,round(at,2),id,round(dx,2),round(dy,2)))
 print(tm,ego,j,'worst representative non-lead', sorted(worst)[:3])
