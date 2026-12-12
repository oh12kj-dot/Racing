import csv,collections,statistics
names=['../stall-queue-entitlement-20261212/queue-eye-full5-1','production-stock-5-1','production-5-1']
def read(n):
 return {(float(r['sec']),int(r['car'])+1):r for r in csv.DictReader(open(n+'.csv')) if r.get('dnf')}
stock=read(names[0]); stock.update(read(names[1])); cand=read(names[2])
def firstFinish(db):
 out={}
 for (t,i),r in sorted(db.items()):
  if int(r['lap'])>5 and r['run']=='0':out.setdefault(i,t)
 return out
a,b=firstFinish(stock),firstFinish(cand)
d=sorted((i,round(a[i]-b[i],2)) for i in a.keys()&b.keys())
print('common-finish improvements (s)',d, 'median',statistics.median(z for i,z in d))
print('all finishers',a,b)
for db in (stock,cand):
 print('queue-go',[(i,next((t for (t,j),r in sorted(db.items()) if t>285 and i==j and float(r['v'])>10 and r['run']=='0'),None)) for i in [6,8,10,11,13,14,15,18,19,21,23]])
