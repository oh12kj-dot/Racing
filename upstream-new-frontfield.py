import csv,pathlib,sys
p=pathlib.Path(__file__).parent.parent/'queue-release-final-20261212'
seed,tm,ego=int(sys.argv[1]),float(sys.argv[2]),int(sys.argv[3])
with open(p/f'instant-stock-{seed}.csv') as f:
 rows=[r for r in csv.DictReader(f) if float(r['sec'])==tm]
x=next(r for r in rows if int(r['car'])+1==ego)
for r in sorted(rows,key=lambda r:(float(r['s'])-float(x['s'])+4139.7)%4139.7):
 ds=(float(r['s'])-float(x['s'])+4139.7)%4139.7
 if ds>350:continue
 print(int(r['car'])+1,f'{ds:.1f}',*[r[k]for k in ['lap','s','t','v','heading','throttle','brake','edge','run','pit','dnf']])

