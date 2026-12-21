exec(open('seed4-reserve.py').read().split("print('candidate")[0])
for i,start in [(21,375.8),(21,376.4),(19,376.8)]:
 rows=[(tm,cars[i]) for tm,cars in ds.items() if start<=tm<=381 and i in cars]
 first=next((tm for tm,c in rows if c[4]>.45 and c[5]<.05),None)
 sustained=next((tm for k,(tm,c) in enumerate(rows) if k+12<=len(rows) and all(q[4]>.45 and q[5]<.05 for _,q in rows[k:k+12])),None)
 fast=next((tm for tm,c in rows if c[2]>=75/3.6),None)
 end=next((tm for tm,c in rows if c[2]>=90/3.6),None)
 print(i,start,'first thrust',first,'sustained .6s',sustained,'75 km/h',fast,'90 km/h',end)
