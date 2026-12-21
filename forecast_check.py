from pathlib import Path
import ast,csv,itertools,sys
for seed,laps in [(3,5),(1812594824,5),(42,8)]:
 tag=sys.argv[1] if len(sys.argv)>1 else 'stock'
 file=Path('target',f'{tag}_F-{seed}-{laps}.csv')
 if not file.exists():continue
 rows={(int(x['frame']),int(x['car'])):x for x in csv.DictReader(file.open())if None not in x.values()}
 print(seed,len(rows))
 own=set()
 for line in Path('target',f'{tag}-F-{seed}.trace').read_text(encoding='utf8').splitlines():
  if not line.startswith('grid '):continue
  xs=line[5:].split(',',15);(tk,i,j)=map(int,xs[:3]); s,t,v,ds,tj,vyj,vj,yawj,cap,target=map(float,xs[3:13]); hard,soft=map(int,xs[13:15]);dt,ep,op,act,reach,p,o,meet=ast.literal_eval(xs[15])
  last=rows.get((tk-120,i))
  if last is None:continue
  blind=(abs(t-tj)>3.25 and abs(vyj)<0.70 and not o and abs(op-ep)<reach and hard and ds<27.)
  strong=last['target_src']=='TrafficSafety'
  if blind and (i,j,strong) not in own and i<=24:
   own.add((i,j,strong))
   # Compare next state of both cars within the actual time-to-meet sample.
   obs_pair=[]
   for z in [tk-120,min(1080,tk-120+round(dt*60))]:
    a,b=rows.get((z,i)),rows.get((z,j))
    if a and b:obs_pair.append(tuple(round(float(x['t']),3)for x in [a,b]))
   print(f'frame={tk-120} #{i}/#{j} h/s={hard}/{soft} hold plan {last["target_src"]} pedal {float(last["applied_th"]):.3f}/{float(last["applied_br"]):.3f} {v:.3f}m/s safe={cap:.3f}m/s ego_s={s:.3f} ds={ds:.3f} t={t:.3f}/{tj:.3f} dy={vyj:.4f} pred={ep:.3f}/{op:.3f} actPlanE={act:.3f} d={dt:.3f}s reach={reach:.3f} obs={obs_pair}')
   if len(own)>=40: break
