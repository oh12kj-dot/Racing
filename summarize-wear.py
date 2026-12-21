import csv,glob,statistics as stat
from collections import defaultdict
wh='fl fr rl rr'.split()
for file in sorted(glob.glob('*.csv')):
 cars=defaultdict(list)
 with open(file,newline='') as f:
  for x in csv.DictReader(f):
   if None in x.values(): continue
   try:
    t=float(x['sec']); i=int(x['id']); lap=int(x['lap']); stops=int(x['stops'])
    wears=[float(x[p+'_wear']) for p in wh]
    wg=[1-float(x[p+'_wfactor']) for p in wh]
    total=[1-float(x[p+'_total']) for p in wh]
    temps=[float(x[p+'_t']) for p in wh]
    cars[i].append((t,lap,stops,int(x['compound']),stat.mean(wears),max(wears),stat.mean(wg),max(wg),stat.mean(total),min(temps),max(temps),float(x['v'])))
   except (ValueError,KeyError):continue
 if not cars: continue
 end=max(x[-1][0] for x in cars.values())
 def rpt(title,rows):
  if not rows: return
  def med(i): return stat.median(x[i] for x in rows)*100
  print(title,'n',len(rows),'wear% median-mean',round(med(4),3),'max wheel',round(100*max(x[5] for x in rows),3),'wear-grip% median',round(med(6),3),'worst wheel',round(100*max(x[7] for x in rows),3),'mean total drop%',round(med(8),3))
 print(file,'t',end,'max lap',max(row[-1][1] for row in cars.values()),'stops',sum(row[-1][2] for row in cars.values()),'compounds',set(x[3] for c in cars.values() for x in c))
 for lap in [2,4,6]:
  rows=[next((row for row in c if row[1]>=lap and row[2]==0),None) for c in cars.values()]
  rpt('unpit-crossing'+str(lap),[x for x in rows if x])
 rpt('all runs per-car peak',[max(v,key=lambda x:x[4]) for v in cars.values()])
 pit=[max((x for x in c if x[2]==0),key=lambda x:x[4]) for c in cars.values() if c[-1][2]>0]
 rpt('prepit peak',pit)

