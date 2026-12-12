from pathlib import Path
from wave_calibrate import *
from wave_calibration_clock import packets,corrected
import sys
sys.path.insert(0,str(Path('../gt3-closed-20261212').resolve()))
from genuine_pass import events,read
path=Path(sys.argv[1] if len(sys.argv)>1 else '../wave-independent-observer-20261212/clean-holdout.txt')
baseline=Path('../owned-offset-retro-a4-20261212/wave-old-4.csv')
native=path.with_suffix('.csv')
A=native.read_text().splitlines(); B=baseline.read_text().splitlines()
print('Old native exact common data rows',sum(x==y for x,y in zip(A[1:],B[1:])),'/',len(A)-1)
tree,tr=load('wave-cluster-on.txt')
coef=train(tree,tr)
ob,look=load(path)
packet=packets(path)
numbers=[0,0,0]; errs=[]
for t,ego,peer in events(read(native),8):
    k=round((t+2)*60/3)*3
    y=truth(ob,k,ego,[peer])
    if y is None:continue
    actual=y[peer]
    if actual[0]<1. or math.isfinite(actual[2]):continue
    f,td=initial(ob,look,k,ego)
    if peer not in f:continue
    predictions=[]
    if packet:
        for err in (-1./60,1./60):
            q=corrected(ob,look,packet,k,ego,err)
            if q is not None:
                predictions.extend(predict(q[0],q[1],ego,coef,d,lag).get(peer,[math.inf]*3) for d in (0,1) for lag in (1,3))
        if not predictions:
            print(t,ego,peer,"incomplete packet age/roster")
            continue
    else:
        predictions=[predict(f,td,ego,coef,d,lag).get(peer,[math.inf]*3) for d in (0,1) for lag in (1,3)]
    calls=[not math.isinf(u[2]) for u in predictions]
    numbers[0]+=1
    if any(calls):numbers[1]+=1
    if all(calls):numbers[2]+=1
    residual=abs(np.median([x[0] for x in predictions])-actual[0])
    errs.append(residual)
    print(t,ego,peer,'actual world SAT',round(actual[0],3),'pred',np.round([x[0] for x in predictions],3),'any=',any(calls),'all=',all(calls),
          'unknown wide members',[j for j,z in ob[k].items() if j!=ego and j not in f and -110.<=wrapd(z[0]-ob[k][ego][0])<=145.])
print('Independently measured clear passes; count, some false alerts, consensus false alerts, MAE',numbers,round(float(np.mean(errs)),3) if errs else None)
