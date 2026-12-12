from pathlib import Path
import csv
b=Path('gap-transition-shadow.csv')
a=Path('wave-cluster-on.csv')
rows=lambda p:{(x['tick'],x['car']):x for x in csv.DictReader(p.open())}
x,y=rows(a),rows(b)
common=x.keys()&y.keys()
print('native ABI matches',sum(x[k]==y[k] for k in common),'/',len(common))
for raw in Path('gap-transition-shadow.txt').open():
 a=raw.split()
 if len(a)<6 or a[0]!='GAP_TRANSITION' or a[2]!='18':continue
 k=int(a[1]); sec=k/60-2
 if k%30!=0 and sec not in (635.9,636.1,636.2):continue
 print(f'{sec:.2f}', ' '.join(a[3:]))
