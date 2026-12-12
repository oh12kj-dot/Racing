from pathlib import Path
import collections,sys,json,numpy as np
sys.path.insert(0,str(Path('../gt3-closed-20261212').resolve()))
from genuine_pass import read,events
def stats(path,laps):
    p=Path(path); audit=p.with_suffix('.run.json')
    a=read(p); t=a['sec'][:,0]
    live=(a['lap']<=laps)&(a['run']==0)&(a['pit']==0)&(a['lap']>=1)
    win=[]
    contacts=collections.defaultdict(list)
    finish={}; retired={}
    for n in range(24):
        done=np.flatnonzero((a['lap'][:,n]>laps)&(a['run'][:,n]==0)&np.isfinite(a['lap_time'][:,n]))
        quit=np.flatnonzero(a['run'][:,n]!=0)
        if len(done):finish[n+1]=float(t[done[0]])
        if len(quit):retired[n+1]=(float(t[quit[0]]),int(a['dnf'][quit[0],n]))
    for row in p.with_suffix('.txt').open():
        f=row.split()
        if not f or f[0]!='OWN_FORCE':continue
        k,i,j=map(int,f[1:4]); s=k/240.-2.
        mode=sum(s<min(finish.get(x,1e8),retired.get(x,(1e8,))[0]) for x in (i,j))
        g=contacts[mode,i,j]
        peak=float(f[-1])
        if not g or k-g[-1][1]>480:
            g.append([k,k,peak,peak/240.])
        else:g[-1][1:]=[k,max(g[-1][2],peak),g[-1][3]+peak/240.]
    pairs={}
    for key in (0,1,2):
        f=[z for (m,_,_),z0 in contacts.items() if m==key for z in z0]
        pairs[key]=dict(count=len(f),impulse=round(sum(z[-1] for z in f),1),peak=round(max([0.]+[z[2] for z in f]),1))
    q=live&(a['v']>0.5)&(a['v']<20.)&(a['leadgap']<30.)&(a['edge']>0.75)
    follow=np.zeros_like(q)
    for n in range(24):
        starts,ends=np.flatnonzero(np.diff(np.r_[False,q[:,n],False].astype(int))).reshape(-1,2).T
        for s,e in zip(starts,ends):
            if e-s<80:continue
            follow[s:e,n]=1
    return dict(end=float(t[-1]),completed=len(finish),end_by_last=max(finish.values(),default=None),retired=retired,
                sustained_passes=events(a,laps),deep_off=int(np.sum(live&(a['edge']<-.5))),
                mean_kmh=round(float(a['v'][live].mean()*3.6),3), slow_queue_car_s=round(float(follow.sum()*.05),2),
                contact=pairs, actual_rules=json.loads(audit.read_text()) if audit.exists() else {})
if __name__=='__main__':
 for p in sys.argv[2:]:
    print(p,json.dumps(stats(p,int(sys.argv[1]))))
