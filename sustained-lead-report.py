from pathlib import Path
import csv
def match(p,q):
 def read(path):
    return {(x['tick'],x['car']):x for x in csv.DictReader(Path(path).open())}
 a,b=read(p),read(q);keys=a.keys()&b.keys()
 return sum(a[k]==b[k] for k in keys),len(keys)
print('exact ABI overlay',match('sustained-lead-shadow.csv','wave-cluster-on.csv'))
for line in Path('sustained-lead-shadow.txt').open():
 v=line.split()
 if len(v)<6 or v[0]!='LEAD_SHADOW' or v[2:4]!=['13','18']:continue
 k=int(v[1])
 print(f'{k/60-2:.2f}', ' '.join(v[4:]))
