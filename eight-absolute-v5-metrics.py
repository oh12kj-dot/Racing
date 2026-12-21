import os
from pathlib import Path
p0=Path(__file__).resolve().parent
os.chdir(p0)
import json, sys
from pathlib import Path
import numpy as np
sys.path.insert(0,str(Path('../gt3-closed-20261212').resolve()))
from summary import race
from genuine_pass import events
from compare_data import read
from itertools import combinations
seeds=(1,4,1812594824)
L=float(json.loads(Path('assets/tracks/aoyama_ring.frames.json').read_text())['length'])
def duration(mask,min_s):
    x=np.diff(np.r_[False,mask,False].astype(int))
    spans=np.flatnonzero(x==-1)-np.flatnonzero(x==1)
    spans=spans[spans>=round(min_s/0.05)]
    return len(spans), float(spans.sum()*.05)
def stats(p):
    d=read(p)
    dt=lambda k,i,j:d[k][:,i]-d[k][:,j]
    vals=np.zeros(6)
    for i,j in combinations(range(24),2):
        ds=np.abs(dt('s',i,j)+L*dt('lap',i,j))
        lat=np.abs(dt('t',i,j))
        active=(d['sec'][:,i]>10)&(d['run'][:,i]==0)&(d['run'][:,j]==0)&(d['lap'][:,i]>=1)&(d['lap'][:,i]<=8)&(d['lap'][:,j]>=1)&(d['lap'][:,j]<=8)&(d['pit'][:,i]==0)&(d['pit'][:,j]==0)&(d['edge'][:,i]>.7)&(d['edge'][:,j]>.7)&(d['v'][:,i]>15)&(d['v'][:,j]>15)
        vals+=(*duration(active&(ds>5)&(ds<25)&(lat<1.2),1.5),*duration(active&(ds<5)&(lat>1.85)&(lat<5),.65),*duration(active&(ds>=5)&(ds<24)&(lat>=1.25)&(lat<4.5),.8))
    m=race(p,8)
    active=(d['lap']>=1)&(d['lap']<=8)&(d['run']==0)&(d['pit']==0)&(d['sec']>=10)
    m['mean_active_kmh']=round(float(d['v'][active].mean())*3.6,3)
    finish_times={}
    for i in range(24):
        crosses=np.flatnonzero((d['lap'][:,i]>8)&(d['run'][:,i]==0))
        if len(crosses):finish_times[i+1]=float(d['sec'][crosses[0],i])
    m['finish_times']=finish_times
    measured=events(d,laps=8)
    m['passes_genuine']=len(measured)
    clean=top_clean=0
    for sec,i,j in measured:
        k=np.searchsorted(d['sec'][:,0],sec)
        w=slice(max(0,k-60),k+21)
        pair=np.array([i-1,j-1])
        ds=np.abs(d['s'][w,i-1]-d['s'][w,j-1])
        lat=np.abs(d['t'][w,i-1]-d['t'][w,j-1])
        if (np.all(d['edge'][w][:,pair]>.7) and np.all(d['v'][w][:,pair]>15)
            and np.count_nonzero((ds<5)&(lat>1.85)&(lat<5))>=8
            and np.all(d['run'][w][:,pair]==0)):
            clean+=1
            top_clean+=int(min(d['position'][k,i-1],d['position'][k,j-1])<=12)
    m['passes_clean']=clean
    m['passes_top12']=top_clean
    m['follow_events'],m['follow_pair_s'],m['side_events'],m['side_pair_s'],m['offset_events'],m['offset_pair_s']=vals
    return {k:m[k] for k in ('finish','dnf','deep','off','spin','hits','median','passes','passes_genuine','passes_clean','passes_top12','mean_active_kmh','finish_times','follow_events','follow_pair_s','side_events','side_pair_s','offset_events','offset_pair_s')}

for path in [p0.parent/"eight-queue-20261212/baseline-4.csv",p0/"tactile-absolute-v5-spliced-8-4.csv"]:
 if path.with_suffix(".hits").exists(): print(path.name,json.dumps(stats(path)),flush=True)

