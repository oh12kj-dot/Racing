"""Audit existing peer pace/decel and observed-only trend on first merge."""
from pathlib import Path
import argparse, ast
import numpy as np
from gt3_first_zero_forecast_calibration import native
from gt3_first_zero_admission_shadow import native_rows

def predictor_rows(path):
    result={}
    for line in Path(path).read_text(encoding='utf8').splitlines():
        if line.startswith('zero_predict,'):
            _,tick,ego,rec=line.split(',',3)
            result[int(tick),int(ego)]={i:(d,p,g) for i,d,p,g in ast.literal_eval(rec)}
    return result

def trend(v,d,t):
    # Existing one-second lead-model horizon. Carry the measured trend,
    # including observed acceleration, not a throttle or future command.
    span=min(t,1.)
    if d>0.: span=min(span,max(0.,v/d))
    end=max(0.,v-d*span)
    return v*span-.5*d*span**2+end*(t-span)

def eval_case(log):
    actual=native(log.with_suffix('.csv'))
    modes=predictor_rows(log)
    f={}
    for a,frame,roster in native_rows(log):
        tick,ego=map(int,a[:2])
        if not all(a[-2:]):continue
        source=tuple(a[2:6])
        s,_,_,age=source
        all_mod=modes.get((tick,ego),{})
        if not all_mod:continue
        for car,ds,_,v,*_ in roster:
            ident=int(car)
            if ident not in all_mod or v<=0.:continue
            decel,_pace,baked=all_mod[ident]
            grid=np.arange(len(baked),dtype=float)*.1
            for name,h in [('react',a[6]),('one',1.),('return',a[11]/a[4]+a[6])]:
                d=round(h*60)
                state=actual.get((tick+d,ident))
                if state is None:continue
                dt=age+d/60.
                truth=state[0]
                models=(s+ds+v*dt,s+ds+trend(v,decel,dt),s+ds+np.interp(dt,grid,baked))
                for label,eligible in [('all',True),('close',abs(ds)<=12.),('observed braking',decel>2.)]:
                    if eligible:
                        f.setdefault((name,label),[]).append([m-truth for m in models])
    return f

if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('root',type=Path);a=p.parse_args()
 for case in sorted(a.root.glob('zeroModel*.err')):
    print(case.stem)
    for k,x in sorted(eval_case(case).items()):
        d=np.asarray(x)
        print(*k,len(x),'p50/90',np.round(np.quantile(abs(d),[.5,.9],axis=0),3).tolist(),
          'signed p50',np.round(np.median(d,axis=0),3).tolist())
