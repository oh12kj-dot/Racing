
import ctypes as C,pathlib as P,sys,collections
APP=P.Path(sys.argv[1]); DLL=P.Path(sys.argv[2]); wet=len(sys.argv)>3
class Setup(C.Structure):
 _fields_=[(n,C.c_uint32) for n in ('preset','mixed','dr','geom')]+[('seed',C.c_uint64),('arm',C.c_uint32),('laps',C.c_uint32)]
class Slip(C.Structure): _fields_=[('ratio', C.c_float*4)]
class Pedal(C.Structure): _fields_=[('brake',C.c_double),('throttle',C.c_double)]
class Status(C.Structure):
 _fields_=[(x,C.c_uint32) for x in 'car position laps pit stops compound stint pace run dnf'.split()]+[(x,C.c_double) for x in 's t v fuel temp1 temp2 gap interval laptime'.split()]
class SurfWheel(C.Structure):
 _fields_=[('point',C.c_float*3),('normal',C.c_float*3),('load',C.c_float),('slip',C.c_float),('surface',C.c_uint32)]
class Surface(C.Structure):
 _fields_=[('wheel',SurfWheel*4),('contact_n',C.c_float),('point',C.c_float*3)]
read=lambda n:(APP/'SimAssets'/n).read_bytes()
L=C.CDLL(str(DLL.resolve())); R=C.c_void_p()
assert L.sim_race_create_with_weather(read('tracks/aoyama_ring.track.json'),read('vehicles/gt_proto_a.spec.json'),read('tracks/aoyama_ring.pit.json'),C.byref(Setup(2,3,1,1,1812594824,1,5)),int(wet),C.byref(R))==0
assert L.sim_race_set_venue(R,read('tracks/aoyama_ring.venue.json'))==0
S=(Slip*24)(); Pds=(Pedal*24)(); H=(Status*24)(); W=(Surface*24)(); n=C.c_uint32()
a=collections.Counter(); peak=(0,); samples=0; first=None; contact=0
for i in range(2500):
 assert L.sim_race_step(R,3)==0
 for fn,out in [(L.sim_race_wheel_brake_slip,S),(L.sim_race_pedals,Pds),(L.sim_race_car_status,H),(L.sim_race_surfaces,W)]:
  assert fn(R,out,24,C.byref(n))==0 and n.value==24
 for j,(car,slips,p,ts) in enumerate(zip(H,S,Pds,W)):
  if car.v<=13 or p.brake<.32 or car.run!=0: continue
  for k,(h,v) in enumerate(zip(ts.wheel,slips.ratio)):
   if h.surface not in (1,2,5) or h.load<650: continue
   samples+=1
   for q in [.18,.23,.30,.45,.65]:
    a[q]+=(-v>=q)
   if -v>peak[0]: peak=(-v,(i+1)*.05,j+1,k,h.load,p.brake,car.v)
   if -v>=.23 and first is None: first=((i+1)*.05,j+1,k,v,h.load,p.brake,car.v)
 if i%600==599: print('t=', (i+1)*.05,'samples=',samples,'events=',dict(a),'peak=',peak,'first=',first,flush=True)
print('final',samples,dict(a),peak,first,flush=True)
L.sim_race_destroy(R)

