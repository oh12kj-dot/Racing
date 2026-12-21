import csv,itertools
p='build/checker-classification-20261212/checker-result-8-91.csv'
last=(0,0,0); lead_lap=-1; old={}
with open(p) as f:
 for t,g in itertools.groupby(csv.DictReader(f),key=lambda r:float(r["sec"])):
  for r in g:
   c=int(r['car']); phase=int(r['pit'])
   if r['position']=='1' and int(r['lap'])!=lead_lap:
    print('lead lap raw',t,1+c,r['lap'],r['s']); lead_lap=int(r['lap'])
   if (c==2 or int(r['position'])<=5) and old.get(c,0)!=phase and t<400:
    print('phase changed',t,1+c,r['position'],old.get(c,0),phase)
   old[c]=phase

