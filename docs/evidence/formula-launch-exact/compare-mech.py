from pathlib import Path
import csv, statistics as stats
src=Path('../f1-paired-stock-1216/target')
out=Path('target')
def read(path):
 with path.open() as f:return [{k:(float(v) if k in ['frame','car','kmh','s','t','rpm','gear','applied_br','applied_th','applied_cl','clutch','kappa','spin','contact','out','bodyout','lead'] else v) for k,v in row.items()} for row in csv.DictReader(f)]
def thr(rows,x):
 return next((r['frame']/60 for r in rows if r['kmh']>=x),999)
def gauge(rows):
 cars=[rows[i::24] for i in range(24)] if rows[1]['frame']==1 else [rows]
 p=[]; active=[]
 for a in cars:
  fr=next((r['frame'] for r in a if r['applied_th']>=.10),999)
  p.append([thr(a,x) for x in (.1,20,50,100)])
  active.append(sum(0<r['applied_cl']<r['clutch']-1e-8 and r['applied_th']>=.1 and r['applied_br']==0 for r in a if r['frame']<=120))
 h=[r for r in rows if r['frame']<=120]
 return dict(med=[round(stats.median(x),3) for x in zip(*p)], worst=[round(max(x),3) for x in zip(*p)],
    applied=sum(active),active_n=sum(n>0 for n in active), init_slip=round(max(r['kappa'] for r in h),5),
    init_spin_excess=round(max(abs(r['spin']-r['kmh']/3.6) for r in h),5),
    br100=sum(any(r['applied_br']>.10 and r['kmh']>=.1 and r['frame']/60<q[3] for r in a) for a,q in zip(cars,p)),
    body_secs=round(sum(r['bodyout']>0 for r in rows)/60,3),
    centre_secs=round(sum(r['out']>0 for r in rows)/60,3),
    body_worst=round(max(r['bodyout'] for r in rows),3),
    contact_ticks=sum(r['contact']>0 for r in rows),
    contact_kN=round(max(r['contact'] for r in rows)/1000,3))
for field in ('solo-5-false','straight-5-false'):
 a,b=[read(out/f'{tag}_{field}.csv') for tag in ('stock','bite')]
 print(field,'stock',gauge(a),flush=True);print(field,'bite ',gauge(b),flush=True)
for seed,laps in ((3,5),(1812594824,5),(42,8)):
 field=f'F-{seed}-{laps}.csv'
 a,b=[read(out/f'{tag}_{field}') for tag in ('stock','bite')]
 old=read(src/f'stock_{field}')[:len(a)]
 for k in ('kmh','s','t','rpm','applied_th','applied_br'):
  assert len(a)==len(old)==18*60*24 and all(x[k]==y[k] for x,y in zip(a,old)),(seed,k)
 print(seed,'stock',gauge(a),flush=True);print(seed,'bite ',gauge(b),flush=True)
