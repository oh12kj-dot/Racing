"""Race-native complete comparison; ignores incomplete files."""
import csv, json, sys
from collections import Counter,defaultdict
from pathlib import Path
import numpy as np
base=Path(__file__).resolve().parent.parent
sys.path[:0]=[str(base/'gt3-closed-20261212'),str(base/'drive-audit-20261211')]
from genuine_pass import read,events
for raw in sys.argv[1:]:
 p=Path(raw)
 if not p.with_suffix('.log').exists(): print(p,'pending');continue
 a=read(p); tm=a['sec'][:,0]
 finish={}; dnf={}; pit_phases={}
 for n in range(24):
  new=np.flatnonzero((a['lap'][:,n]>8)&(a['run'][:,n]==0)&np.isfinite(a['lap_time'][:,n]))
  if len(new):finish[n+1]=float(tm[new[0]])
  failed=np.flatnonzero(a['run'][:,n]>0)
  if len(failed):dnf[n+1]=float(tm[failed[0]])
  pit_phases[n+1]=sorted(set(map(int,a['pit'][:,n])))
 r=(a['run']==0)&(a['pit']==0)&(a['lap']<=8)
 q=r&(a['v']>3.0)&(a['v']<17.0)&(a['leadgap']<28.0)&(a['edge']>0.85)
 queues=[]
 for n in range(24):
  cs=np.flatnonzero(np.diff(np.r_[False,q[:,n],False].astype(int)))
  queues.extend((n+1,round(float(tm[i]),2),round(float(tm[j-1]),2))for i,j in zip(cs[::2],cs[1::2]) if int(j-i)>=100)
 f_ev=defaultdict(list)
 for l in p.with_suffix('.txt').read_text().splitlines():
  x=l.split()
  if x[:1]!=['OWN_FORCE']:continue
  k,c,d=map(int,x[1:4]);t=k/240-2
  phase=('before' if t<tm[0] else sum(t<min(finish.get(j,1e9),dnf.get(j,1e9))for j in (c,d)))
  force=float(x[-1]);g=f_ev[(phase,c,d)]
  if not g or k-g[-1][1]>480:g.append([k,k,force,force/240])
  else:g[-1][1:]=[k,max(g[-1][2],force),g[-1][3]+force/240]
 groups={}
 for phase in ('before',0,1,2):
  z=[(lo,hi,f,j)for (p0,_,_),g in f_ev.items() if p0==phase for lo,hi,f,j in g]
  groups[str(phase)]={'episodes':len(z),'peak_N':round(max((x[2]for x in z),default=0)),'impulse_Ns':round(sum(x[3]for x in z))}
 print(p.name,json.dumps(dict(last_t=tm[-1],finish=finish,dnf=dnf,pit_phases=pit_phases,
   active_pace_kmh=round(float(a['v'][r].mean())*3.6,2),active_center_out=int(np.count_nonzero(r&(a['edge']<0))),
   active_deep=int(np.count_nonzero(r&(a['edge']<-.5))),slow=queues,
   genuine_passes=events(a,laps=8),force=groups)))
