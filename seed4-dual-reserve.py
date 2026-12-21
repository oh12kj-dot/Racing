exec(open('seed4-reserve.py').read().split("print('candidate")[0])
exec(open('seed4-rear-envelope.py').read().split('for t,ve')[0].replace('from math import *',''))
for tm,cars in ds.items():
 if round(tm*20)%2 or not 371<=tm<=379.2:continue
 for i in [17,19,21,24]:
  if i not in cars:continue
  s,t,v,y,p,b=cars[i]
  if not 3600<s<3780 or not 7<v<21: continue
  gap_list=sorted([(dist(o[0]-s),j,o) for j,o in cars.items() if j!=i and abs(o[1]-t)<2.0 and -35<dist(o[0]-s)<41])
  f=next((x for x in gap_list if x[0]>4.8),None)
  r=next((x for x in reversed(gap_list) if x[0]<-4.8),None)
  if f is None or not 7<f[2][2]<21 or v>f[2][2]+.25:continue
  back=99. if r is None else rear_em(v,r[2][2],-r[0]-4.9,11.,9.,.48)[0]
  if back<1.25:continue
  front=emergency(v,f[2][2],f[0]-4.85)
  if front<1.25:continue
  side=f[2][1]-2.75
  if any(k not in (i,f[1]) and -16<dist(o[0]-s)<40 and abs(o[1]-side)<2.35 for k,o in cars.items()):continue
  print(tm,i,round(s,1),f[1],r[1] if r else None,'front/rear',round(front,2),round(back,2),'pedals',p,f[2][4])

