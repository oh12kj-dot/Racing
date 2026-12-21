from pathlib import Path
import ctypes as C,sys,json
repo=Path.cwd().parents[1]; sys.path.insert(0,str(repo))
from tools.diagnostics.paired_binary_probe import Setup,Clock,Status,Pose
pkg=repo/"build/start-menu-layout-1215/pit-formula-v7-package/RaceSpectator"
dll=C.CDLL(str(pkg/"Binaries/Win64/sim_ffi.dll"))
p=C.c_void_p
d=C.c_char_p
u=C.c_uint32
ptr=C.POINTER
for name,args in {
 "sim_race_create_with_setup":[d,d,d,ptr(Setup),ptr(p)],
 "sim_race_set_venue":[p,d],"sim_race_step":[p,u],
 "sim_race_car_status":[p,ptr(Status),u,ptr(u)],
 "sim_race_body_poses":[p,ptr(Pose),u,ptr(u)],
 "sim_race_wheel_poses":[p,ptr(Pose),u,ptr(u)],"sim_race_destroy":[p]
}.items():
 fn=getattr(dll,name);fn.argtypes=args
 fn.restype=None if name.endswith("destroy") else C.c_int32
def read(name):return (pkg/"SimAssets"/name).read_bytes()
r=p(); cfg=Setup(2,0,1,1,3,1,8)
assert dll.sim_race_create_with_setup(read("tracks/aoyama_ring.track.json"),read("vehicles/formula_x.spec.json"),
 read("tracks/aoyama_ring.pit.json"),C.byref(cfg),C.byref(r))==0
assert dll.sim_race_set_venue(r,read("tracks/aoyama_ring.venue.json"))==0
s=(Status*24)();b=(Pose*24)();w=(Pose*96)();n=u()
tick=0
def advance(end):
 global tick
 while tick<end:
  batch=min(12,end-tick)
  assert dll.sim_race_step(r,batch)==0
  tick+=batch
def ue(a):return [a[0]*100.,a[2]*100.,a[1]*100.]
try:
 with open("v7-ffi-geometry.jsonl","w") as f:
  for q in range(13800,15001,3):
   advance(q)
   assert dll.sim_race_car_status(r,s,24,C.byref(n))==0
   assert dll.sim_race_body_poses(r,b,24,C.byref(n))==0
   assert dll.sim_race_wheel_poses(r,w,96,C.byref(n))==0
   out={}
   for i in range(24):
    if s[i].pit in (2,3,4):
     k=b[i].q
     out[i]={"s":s[i].s,"t":s[i].t,"v":s[i].v,"phase":s[i].pit,"b":ue(b[i].p),
       "q":[-k[0],-k[2],-k[1],k[3]],"w":[ue(w[4*i+j].p) for j in range(4)]}
   f.write(json.dumps([q,out])+chr(10))
finally:dll.sim_race_destroy(r)
