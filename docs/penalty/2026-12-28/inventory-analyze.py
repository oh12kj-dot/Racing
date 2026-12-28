import csv, pathlib, itertools
root=pathlib.Path('target/penalty-20261228/runs'); out=[]
for d in sorted(root.glob('??_*')):
 if '_full_' in d.name: continue
 p=d/'samples.csv'
 if not (d/'run.txt').exists(): continue
 with p.open() as f:
  rows=csv.DictReader(f); active={}; events=[]
  for tick, group in itertools.groupby(rows,key=lambda r:int(r['tick'])):
   g=list(group)
   for r in g:
    force=float(r['force']); a=int(r['car'])
    if force<=0 or int(r['run_state'])!=0: continue
    candidates=[]
    for q in g:
     b=int(q['car']); ds=(float(q['s'])-float(r['s'])+4139.087/2)%4139.087-4139.087/2; dt=abs(float(q['t'])-float(r['t']))
     if a!=b and int(q['run_state'])==0 and abs(ds)<8 and dt<3.5: candidates.append((abs(ds)+dt,b))
    if not candidates: continue
    b=min(candidates)[1]; pair=tuple(sorted((a,b)))
    prev=active.get(pair)
    if prev is None or tick-prev['end_tick']>60:
     prev={'mode':d.name.split('_')[1],'seed':42,'a':pair[0],'b':pair[1],'start_tick':tick,'end_tick':tick,'lap':r['lap'],'peak_n':force};events.append(prev);active[pair]=prev
    prev['end_tick']=tick;prev['peak_n']=max(prev['peak_n'],force)
  out.extend(events)
with open('docs/penalty/2026-12-28/contacts-now.csv','w',newline='',encoding='utf-8') as f:
 w=csv.DictWriter(f,fieldnames=['mode','seed','a','b','start_tick','end_tick','lap','peak_n']);w.writeheader();w.writerows(out)
for mode in ('F5C','G5C','R5C'):
 e=[x for x in out if x['mode']==mode];print(mode,'events',len(e),'thresholds',*[sum(x['peak_n']>=n for x in e) for n in (1000,10000,30000,100000)],'laps',sorted(set(x['lap'] for x in e)))
