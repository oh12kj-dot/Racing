import csv,sys
source=sys.argv[1]; scan_a=float(sys.argv[2]); scan_b=float(sys.argv[3]); ego=int(sys.argv[4])-1; L=4139.7; D={}
with open(source) as f:
 for x in csv.DictReader(f):
  t=float(x['sec'])
  if t>scan_b:break
  if t<scan_a or round(t*20)%20:continue
  D.setdefault(t,{})[int(x['car'])]=x
for tm,r in D.items():
 if ego not in r:continue
 s,c,v=[float(r[ego][k]) for k in ['s','t','v']]
 peers=[]
 for j,o in r.items():
  if j==ego:continue
  ds=(float(o['s'])-s+L/2)%L-L/2
  if -160<ds<110:
   peers.append((round(ds),j+1,round(float(o['t']),1),round(float(o['v'])*3.6)))
 print(tm,round(s,1),round(c,2),round(v*3.6),sorted(peers))
