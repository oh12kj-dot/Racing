"""Approved grip + gear rocker gesture at recorded shift-event ages.
Motion timing uses Racing's existing causal RaceAnatomy::Paddle curve.
Measured wheel rocker shape retained; +/-2deg stroke is existing visual
assumption, not a measured OEM travel. Palm/wrist and other fingers fixed."""
from pathlib import Path
s=Path(__file__).with_name('solve_whole_grasp_rebase.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('opt=least_squares(fun,xinit')])
import re
ref=t/'real-grip-reference';proof=json.loads((ref/'little-photo-final-adjustment.json').read_text());x0=np.array(proof['candidate_x']);Y0=pose0(x0)
assert np.max(np.linalg.norm(Y0-np.load(ref/'little-photo-final-adjustment.npz')['vertices'],axis=1))<1e-4
# Source wheel gear bar from measured recreation; use actual driver's rear
# half of the rocker. Full stroke follows the already implemented 2-degree
# Formula visual convention. The near-neutral shift proof recorded actual
# event up/down frames, not a future lookahead.
mask=A['wheel_groups']=='rear_mono_gear_rocker';rocker=wheel[mask]
rp=rocker[(rocker.mean(1)[:,0]>2.7)&(rocker.mean(1)[:,1]<-8.)]
pad=padids['index'];contact,_=nearest_surface(Y0[pad],rp);goal0=contact+np.array([.12,0,0]);pivot=np.array([2.04,0.,5.46]);qfull=Rotation.from_euler('z',-2.,degrees=True).as_matrix()
goal=pivot+qfull@(goal0-pivot)
ix=np.arange(21,26);a=x0[ix].copy()
lb=np.maximum(lo[ix],a-np.array([25.,20.,15.,15.,15.]));ub=np.minimum(hi[ix],a+np.array([25.,20.,15.,15.,15.]))
def expand(x):
 v=x0.copy();v[ix]=x;return v
def fun0(x):
 Y=pose0(expand(x))
 return np.r_[(Y[pad]-goal)*8,(x-a)*.06]
fit=least_squares(fun0,a,bounds=(lb,ub),x_scale=np.full(5,15.),max_nfev=22,ftol=1e-3,xtol=1e-3)
end=fit.x;distance=float(np.linalg.norm(pose0(expand(end))[pad]-goal))
# Recorded event provenance: gt3motionseek paired with real event frames
# from prior unmodified Formula recording. Actual event ages are the existing
# 0,1,2,3,5,7,9 frame screenshots; all frames interpolate in sim-time here.
log=P/'runtime-formula-paddle-motion-actual/runtime.log';logtext=log.read_text(encoding='utf8',errors='replace')
events={}
for direction in ('up','down'):
 r0=re.search(r'SIMAPP op shot=.*?m3_paddle-'+direction+r'-0\.png play_s=([0-9.]+) frame=(\d+)',logtext);assert r0
 events[direction]={'event_frame':int(r0[2]),'play_seconds':float(r0[1])}
def ease(a,b,t):
 u=float(np.clip((t-a)/(b-a),0,1));return u*u*(3-2*u)
def cue(age):return ease(-.35,1.25,age)*(1.-ease(3.1,9.30,age)),ease(-.1,2.05,age)*(1.-ease(2.65,7.15,age))
M=np.diag([1.,-1.,1.]);RR=[];LL=[];WW=[];meta=[]
for direction in ('up','down'):
 for age in range(11):
    curl,pull=cue(age);a0=a+(end-a)*curl
    yy=pose0(expand(a0))
    # Right hand upshift; mirrored same adult left hand downshift.
    yr,yl=(yy,Y0@M.T)if direction=='up'else(Y0,yy@M.T)
    deg=(-2. if direction=='up'else 2.)*pull;Rr=Rotation.from_euler('z',deg,degrees=True).as_matrix();ww=wheel.copy();ww[mask]=(ww[mask]-pivot)@Rr.T+pivot
    RR.append(yr);LL.append(yl);WW.append(ww)
    meta.append({'direction':direction,'frame':events[direction]['event_frame']+age,'event_age':age,'curl':curl,'pull':pull,'rocker_deg':deg,'index_pad_wheel_local_cm':yy[pad].tolist()})
np.savez_compressed(ref/'approved-grip-recorded-paddle-gesture.npz',right=np.array(RR),left=np.array(LL),wheel=np.array(WW),triangles=f,wheel_groups=A['wheel_groups'])
out={'scope':'CPU candidate based on actual recorded event frames and existing cue. Rocker movement uses existing visual +/-2deg; exact OEM stroke not provided. No native motion/product claim.',
 'recording_log_sha256':__import__('hashlib').sha256(log.read_bytes()).hexdigest(),'events':events,'full_pull_contact_target_error_cm':distance,'start_pad_cm':Y0[pad].tolist(),'target_pad_cm':goal.tolist(),'end_angles':end.tolist(),'base_angles':a.tolist(),'frames':meta}
(ref/'approved-grip-recorded-paddle-gesture.json').write_text(json.dumps(out,indent=2),encoding='utf8')
print('actual shift frames',events,'full pull target error mm',distance*10,'samples',len(meta),'max paddle deg',max(abs(x['rocker_deg'])for x in meta))
