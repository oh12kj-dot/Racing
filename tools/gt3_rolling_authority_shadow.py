"""Read-only paired route/pace feasibility with native actuator headroom."""
from pathlib import Path
import argparse, ast, math,re
import numpy as np
from gt3_first_zero_admission_shadow import native_rows

def rolling_rows(path):
    raw={}
    for line in Path(path).read_text(encoding='utf8').splitlines():
        if not line.startswith('roll_admit,'): continue
        a=line.split(',',10)
        txt=a[10]
        beg=txt.find('],[[[')
        if beg<0:continue
        base=txt[:beg+1]; brake=ast.literal_eval(txt[beg+2:])
        cap=[float(q) for q in re.findall(r'\(([-+\.\deE]+|inf), (?:None|Some\(\d+\)),',base)]
        raw[int(a[1]),int(a[2])]=(np.array([float(x) for x in a[3:10]]),cap,np.asarray(brake),base)
    return raw

def horizon(v,r,peers,cr,brakes,idx,stop_at,h,brake_on):
    _,_,s,t,speed,peer_age,react,hl,hw,*_=v
    s_stab,y_stab,vs,stab_age,lat_lag,pedal,pedal_rate=cr
    own_age=math.ceil(react*60.)/60.
    x=s_stab-s+vs*stab_age
    speed=vs
    initial_route_t=np.interp(x,r[:,0],r[:,6])
    tracking_error=y_stab-initial_route_t
    worst=(math.inf,math.inf,math.inf,math.inf)
    alongside=0.; fail=None
    for step in range(math.ceil(60.*h)+1):
        elapsed=step/60.
        if not 0<=x<=r[-1,0]:
            fail=('extent',round(elapsed,3));break
        offsets=[6+3*idx,7+3*idx,8+3*idx]
        y,yaw,k=[np.interp(x,r[:,0],r[:,j]) for j in offsets]
        y+=tracking_error
        w=hw*abs(math.cos(yaw))+hl*abs(math.sin(yaw))
        l=hl*abs(math.cos(yaw))+hw*abs(math.sin(yaw))
        right,left,prof,grip=[np.interp(x,r[:,0],r[:,i]) for i in (1,2,3,4)]
        road=min(y-right-w,left-y-w)
        lat=.95*grip-speed*speed*abs(k)
        lead_time=peer_age+elapsed
        inflation=max(peer_age+elapsed,own_age+elapsed)**2
        risks=[]; paired=False
        for who,ds,y_p,v_p,vt,l_p,w_p,yaw_p in peers:
            p_l=l_p*abs(math.cos(yaw_p))+w_p*abs(math.sin(yaw_p))
            p_w=w_p*abs(math.cos(yaw_p))+l_p*abs(math.sin(yaw_p))
            gap=abs(ds+v_p*lead_time-x)
            gap_y=abs(y_p+vt*lead_time-y)
            lon=gap-p_l-l
            side=gap_y-p_w-w
            if lon<0 and side>inflation+1. and gap_y<6.:
                paired=True
            risks.append((max(lon-10.,side-1.)-inflation,int(who)))
        if paired:alongside+=1/60.
        margin,who=min(risks,default=(math.inf,0))
        worst=tuple(map(min,zip(worst,(road,lat,prof-speed,margin))))
        if fail is None and min(road,lat,prof-speed,margin) < 0.:
            fail=(('traffic',who) if margin<0. else ('envelope',))+(round(elapsed,3),)
        requested=pedal
        if brake_on and elapsed>=stop_at:
            requested=min(1.,pedal+pedal_rate*(elapsed-stop_at))
        beta=np.clip((vs-speed)/max(.15*vs,.1),0.,1.)
        ease=lambda k:np.interp(x,r[:,0],brakes[:,idx,k])
        # Optimistic brake envelope; no authority if beyond sampled range.
        if brake_on and speed<.85*vs-1e-12:
            return worst,alongside,fail,round(speed,3),'below sampled brake envelope'
        accel=-requested*((1.-beta)*ease(0)+beta*ease(1))
        vn=max(0.,speed+accel/60.)
        x+=(speed+vn)/120.
        speed=vn
    return worst,alongside,fail,round(speed,3),'local only'

def review(log):
    receipts=rolling_rows(log)
    for a,r,p in native_rows(log):
        k=tuple(map(int,a[:2]))
        if k not in receipts:continue
        ctrl,cap,available,txt=receipts[k]
        # Unchanged observed brake; same true time/geometry for both choices.
        h=max(ctrl[4],a[6])
        ordinary=[horizon(a,r,p,ctrl,available,j,a[6],h,False) for j in (0,1,2)]
        # Permit another sampled response interval only with a viable
        # braking branch under the same prospective route, not a full return
        # certificate and never an actuator release.
        handoff=a[5]+a[6]
        emergency=[horizon(a,r,p,ctrl,available,j,handoff+a[6],handoff+a[6]+h,True) for j in (0,1,2)]
        yield k,a[:7],cap,ordinary,emergency,txt

if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('trace',type=Path);a=p.parse_args()
 for k,a,cap,ordinary,emergency,txt in review(a.trace):
    print(k,a,cap,'ordinary',ordinary,'fallback',emergency,'native bounds',txt)
