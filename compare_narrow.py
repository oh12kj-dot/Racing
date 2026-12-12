import csv,re,sys,json,collections
def read(f):return {(int(x['tick']),int(x['car'])+1):x for x in csv.DictReader(open(f+'.csv')) if x.get('dnf')}
def terminal(f):
 d=json.load(open(f+'.run.json'))
 return d['sec'],d['engagement_pass_events'],[(x['car'],x['laps'],x['stops'],x['dnf']) for x in d['cars']]
suffix='narrow-v2' if len(sys.argv)>1 and 'v2' in sys.argv else 'narrow'
for old,new,laps in (
 ('../retirement-eye-clean-20261212/production-5-1','narrow-5-1',5),
 ('../retirement-eye-clean-20261212/production-8-37','narrow-8-37',8),
 ('../retirement-eye-clean-20261212/production-8-181','narrow-8-181',8)):
 new=new.replace('narrow',suffix,1)
 a,b=read(old),read(new); K=sorted(a.keys()&b.keys())
 ds=[k for k in K if a[k]!=b[k]]
 print(new,'rows',len(K),'exact',len(K)-len(ds),'first',[(a[k]['sec'],k[1]) for k in ds[:3]],'last',a[K[-1]]['sec'] if K else '')
 try:
  A=terminal(old);B=terminal(new)
  for n,d in [('old',A),('new',B)]:
   print(n,d[0],d[1],'finish',sum(x[1]>laps and x[3]==0 for x in d[2]),
     'stops',collections.Counter(x[2] for x in d[2]),'DNF',[(x[0],x[3]) for x in d[2] if x[3]])
 except FileNotFoundError:pass
 for q,db in [('old',a),('new',b)]:
  print(q,'2 tail',[ (t, db[(int((t+2)*60),2)]['s'],db[(int((t+2)*60),2)]['v'],db[(int((t+2)*60),2)]['lap']) for t in ([735,737,740,745,760,765,775,810,845] if laps==8 else [590,600,620,660]) if (int((t+2)*60),2) in db])

