import csv,json,sys
for a,b in (('../stall-queue-review-20261212/review-8-181','production-8-181'),('../stall-queue-review-20261212/review-8-37','production-8-37')):
 def read(f): return { (r['tick'],r['car']):r for r in csv.DictReader(open(f+'.csv')) if r.get('dnf')}
 l=read(a);r=read(b);k=l.keys()&r.keys(); print(a, 'paired',sum(l[x]==r[x] for x in k),len(k),'coverage',len(l),len(r))
 try:
  u=json.load(open(a+'.run.json')); v=json.load(open(b+'.run.json'));print('whole exact terminal',u==v, v['sec'],v['engagement_pass_events'],sum(x['laps']>8 and not x['dnf'] and x['stops']==1 for x in v['cars']))
 except FileNotFoundError: pass
