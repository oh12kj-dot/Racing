from wave_calibrate import *
from pathlib import Path
def packets(path):
    out={}
    for line in Path(path).open():
        p=line.split()
        if not p or p[0]!='CLUSTER_PACKET':continue
        tick,ego=map(int,p[1:3]); q=dict(s.split('=',1) for s in p[3:])
        out[tick,ego]={k:(v=='true' if k in ('complete','fresh') else float(v)) for k,v in q.items()}
    return out

def corrected(cats,witness,record,k,ego,age_error=0.):
    packet=record.get((k,ego))
    if not packet or not packet['complete'] or not packet['fresh'] or packet['age']>60:
        return None
    f,td=initial(cats,witness,k,ego)
    # recenter relative ds at its actual ego anchor, then integrate only
    # the short declared observation age (not another car's future controls).
    prior_s=cats[k][ego][0]
    dt=max(0.,packet['age']/60.+age_error)
    for j,(s,t,v,y,b) in f.copy().items():
        if j==ego:continue
        base=s-prior_s+packet['s']
        ds=max(0.,v*dt-.5*b*dt*dt)
        delta_t=max(-1.1,min(1.1,td[j]*dt))
        f[j]=(base+ds,t+delta_t,max(0.,v-b*dt),y,b)
    return f,td

if __name__=='__main__':
    wide='../wave-independent-observer-20261212/clean-packet.txt'
    wtrain,vtrain=load('wave-cluster-on.txt')
    w=train(wtrain,vtrain)
    nat,obs=load(wide)
    whole,_=load('../wave-independent-observer-20261212/clean-holdout.txt')
    a=Path(wide).with_suffix('.csv').read_text().splitlines()
    b=Path('../wave-independent-observer-20261212/clean-holdout.csv').read_text().splitlines()
    print('Exact old packet-logger parity',sum(x==y for x,y in zip(a[1:],b[1:])),len(a)-1)
    record=packets(wide)
    for t,i,j in [(31.5,21,24),(35.9,9,10),(35.9,15,18),(41.1,10,9)]:
        k=round((t+2)*60/3)*3
        f,t_d=initial(nat,obs,k,i)
        raw=[predict(f,t_d,i,w,l,d).get(j) for l in (0,1) for d in (1,3)]
        fixed=[]
        for err in (-1./60,1./60):
            c=corrected(nat,obs,record,k,i,err)
            if c is None:continue
            q,td=c
            fixed.extend(predict(q,td,i,w,l,d).get(j) for l in (0,1) for d in (1,3))
        truth_z=truth(whole,k,i,[j])
        print(t,i,j,record.get((k,i)), 'actual', truth_z and truth_z[j], 'raw',raw, 'corrected',fixed)
