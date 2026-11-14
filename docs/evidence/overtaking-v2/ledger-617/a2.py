import csv,glob,collections
rows=[]
for f in sorted(glob.glob('target/pb2-explore-6b/*led.ledger.csv')):
    for r in csv.DictReader(open(f)): r['race']=f[-22:-12]; rows.append(r)
t=lambda r,k: r[k]=='true'
for lab,sel in [('dive',lambda r:t(r,'dive')),('zone',lambda r:t(r,'in_zone')),('straight-kind',lambda r:'Straight' in r['kind']),('all',lambda r:True)]:
    s=[r for r in rows if sel(r)]; print(lab,len(s),'Q',sum(t(r,'q') for r in s),'contact',sum(r['contact']=='1' for r in s),'complete',sum(t(r,'complete') for r in s),'abort',sum(t(r,'abort') for r in s))
pairs=collections.Counter((r['race'],r['car'],r['opp']) for r in rows)
print('pairs',len(pairs),'top',pairs.most_common(6))
dur=sorted((int(r['exit'])-int(r['entry']))/60 for r in rows); print('duration s median',dur[len(dur)//2],'p90',dur[int(.9*len(dur))])
md=sorted(float(r['min_ds']) for r in rows); print('min_ds median',md[len(md)//2])
