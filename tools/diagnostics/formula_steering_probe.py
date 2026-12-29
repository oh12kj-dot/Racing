"""Read-only steering probe for the actual compiled Formula app FFI.
No build, GPU, simulation file modification or long race. Seed/default Formula
setup matches the AX26 diagnostic. Samples from green to 15 s; CSV is an output
only, under the project. Records normalized steering, raw display command,
clamped command and legacy actual front-wheel-pose derived display angle.
"""
import argparse, ctypes as C, csv, hashlib, json, math, statistics, sys, time
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'tools/ue_build'))
from ref_digest import SimPose,SimRaceClock,SimRaceSetup
from app_race_check import SimCarStatus

def rotate(q,v):
 x,y,z,w=q;vx,vy,vz=v
 tx=2*(y*vz-z*vy);ty=2*(z*vx-x*vz);tz=2*(x*vy-y*vx)
 return (vx+w*tx+y*tz-z*ty,vy+w*ty+z*tx-x*tz,vz+w*tz+x*ty-y*tx)
def legacy_angle(b,w):
 # UE right axis corresponds to sim +Z; body-local UE (x,y)=(sim x,z).
 q=b.orientation;qi=(-q[0],-q[1],-q[2],q[3]);a=rotate(qi,rotate(w.orientation,(0,0,1)))
 return math.atan2(-a[0],a[2])
def clip(v):return max(-66.,min(66.,v))
def summary(rows):
 if not rows:return {'samples':0}
 raw=[r[5] for r in rows];cmd=[r[6] for r in rows];old=[r[7] for r in rows];absvals=sorted(map(abs,cmd));n=len(rows)
 return dict(samples=n,input_min=min(r[4] for r in rows),input_max=max(r[4] for r in rows),unclipped_min=min(raw),unclipped_max=max(raw),command_min=min(cmd),command_max=max(cmd),legacy_min=min(old),legacy_max=max(old),command_abs_p50=statistics.median(absvals),command_abs_p95=absvals[min(n-1,int(.95*n))],fraction_gt_1=sum(abs(v)>1 for v in cmd)/n,fraction_gt_30=sum(abs(v)>30 for v in cmd)/n,fraction_gt_45=sum(abs(v)>45 for v in cmd)/n,fraction_clipped=sum(abs(v)>66 for v in raw)/n,legacy_fraction_gt_30=sum(abs(v)>30 for v in old)/n,legacy_fraction_gt_45=sum(abs(v)>45 for v in old)/n,legacy_fraction_at_66=sum(abs(v)>=66 for v in old)/n)
def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--dll',type=Path,default=ROOT/'ue/Binaries/Win64/sim_ffi.dll');ap.add_argument('--out',type=Path,required=True);ap.add_argument('--seed',type=int,default=1812594824);ap.add_argument('--seconds',type=float,default=15);ap.add_argument('--stride',type=int,default=3);a=ap.parse_args();out=a.out.resolve();assert out.is_relative_to(ROOT.resolve()) and not out.exists() and 0<a.seconds<=20 and 1<=a.stride<=6
 lib=C.CDLL(str(a.dll.resolve()));ptr=C.c_void_p;u=C.c_uint32;P=C.POINTER;rc=C.c_int32
 def bind(name,args,result=rc):f=getattr(lib,name);f.argtypes=args;f.restype=result;return f
 create=bind('sim_race_create_with_setup',[C.c_char_p,C.c_char_p,C.c_char_p,P(SimRaceSetup),P(ptr)]);venue=bind('sim_race_set_venue',[ptr,C.c_char_p]);step=bind('sim_race_step',[ptr,u]);clock=bind('sim_race_clock',[ptr,P(SimRaceClock)]);steer=bind('sim_race_steering',[ptr,P(C.c_float),u,P(u)]);status=bind('sim_race_car_status',[ptr,P(SimCarStatus),u,P(u)]);body=bind('sim_race_body_poses',[ptr,P(SimPose),u,P(u)]);wheel=bind('sim_race_wheel_poses',[ptr,P(SimPose),u,P(u)]);destroy=bind('sim_race_destroy',[ptr],None);abi=bind('sim_ffi_abi_version',[],u);error=bind('sim_last_error',[],C.c_char_p)
 def ck(v):
  if v:raise RuntimeError(f'ffi rc={v} error={error()!r}')
 assets=ROOT/'assets';files=['tracks/aoyama_ring.track.json','vehicles/formula_x.spec.json','tracks/aoyama_ring.pit.json','tracks/aoyama_ring.venue.json'];data=[(assets/f).read_bytes() for f in files];spec=json.loads(data[1]);maximum=spec.get('steering',{}).get('max_steer_angle',.50);assert maximum==.50
 setup=SimRaceSetup(2,0,1,1,a.seed,1,5);race=ptr();start=time.monotonic();ck(create(*data[:3],C.byref(setup),C.byref(race)));n=24;cl=SimRaceClock();w=u();V=(C.c_float*n)();S=(SimCarStatus*n)();B=(SimPose*n)();W=(SimPose*(n*4))();rows=[]
 try:
  ck(venue(race,data[3]));limit=round((10+a.seconds)*60)
  for tick in range(0,limit+1,a.stride):
   ck(clock(race,C.byref(cl)));assert cl.sim_tick==tick
   green=cl.green_tick;has_green=green!=2**64-1 and tick>=green
   if has_green and tick>green+round(a.seconds*60):break
   if has_green:
    for f,buf,cap in ((steer,V,n),(status,S,n),(body,B,n),(wheel,W,n*4)):
     ck(f(race,buf,cap,C.byref(w)));assert w.value==cap
    for i in range(n):
     inp=float(V[i]);assert math.isfinite(inp) and abs(inp)<=1.000001
     raw=inp*maximum*415.;old=clip(.5*(legacy_angle(B[i],W[4*i])+legacy_angle(B[i],W[4*i+1]))*415.)
     rows.append((tick,(tick-green)/60,i,S[i].s,inp,raw,clip(raw),old,S[i].speed_mps))
   ck(step(race,a.stride))
  if not rows or rows[-1][1]<a.seconds-a.stride/60-.001:raise RuntimeError('green window not reached')
 finally:destroy(race)
 with out.open('x',newline='',encoding='utf8') as f:
  csvw=csv.writer(f);csvw.writerow(['tick','seconds_after_green','slot0','s_m','steer_input','unclipped_command_deg','command_deg','legacy_actual_wheel_deg','speed_mps']);csvw.writerows(rows)
 report=dict(seed=a.seed,setup='actual Formula legacy options preset2 mixed0 follow_gap1 arm1 laps5 dry',abi=abi(),dll=str(a.dll.resolve()),dll_sha256=hashlib.sha256(a.dll.read_bytes()).hexdigest(),asset_sha256={f:hashlib.sha256(d).hexdigest() for f,d in zip(files,data)},stride_ticks=a.stride,green_tick=int(green),seconds_after_green=a.seconds,elapsed_s=time.monotonic()-start,all=summary(rows),ax26=summary([r for r in rows if r[2] in (22,23)]),per_slot={str(i):summary([r for r in rows if r[2]==i]) for i in range(n)})
 print(json.dumps(report,indent=2));out.with_suffix('.json').write_text(json.dumps(report,indent=2),encoding='utf8')
if __name__=='__main__':main()
