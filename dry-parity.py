"""Compare authoritative deployed and phase binaries with exactly matched paired call cadence."""
import ctypes as C, pathlib as P, sys, hashlib
root=P.Path(sys.argv[1]).resolve()
seed,laps,end=map(int,sys.argv[2:5])
class Setup(C.Structure):
    _fields_=[(x,C.c_uint32) for x in ['preset','mixed','dr','geom']]+[('seed',C.c_uint64),('arm',C.c_uint32),('laps',C.c_uint32)]
class Clock(C.Structure):
    _fields_=[('tick',C.c_uint64),('green',C.c_uint64),('open',C.c_double),('close',C.c_double)]
class Status(C.Structure):
    _fields_=[(x,C.c_uint32) for x in 'car position laps pit stops compound stint pace run dnf'.split()]+[(x,C.c_double) for x in 's t v fuel temp1 temp2 gap interval laptime'.split()]
class Pose(C.Structure):
    _fields_=[('p',C.c_double*3),('q',C.c_double*4)]
class Pedals(C.Structure):
    _fields_=[('brake',C.c_double),('throttle',C.c_double)]
class Pass(C.Structure):
    _fields_=[('tick',C.c_uint64),('car',C.c_uint32),('opponent',C.c_int32)]
read=lambda p:(root/'SimAssets'/p).read_bytes()
def add(path):
    lib=C.CDLL(str(path.resolve()));p=C.c_void_p()
    assert lib.sim_race_create_with_setup(read('tracks/aoyama_ring.track.json'),read('vehicles/gt_proto_a.spec.json'),read('tracks/aoyama_ring.pit.json'),C.byref(Setup(2,3,1,1,seed,1,laps)),C.byref(p))==0
    assert lib.sim_race_set_venue(p,read('tracks/aoyama_ring.venue.json'))==0
    return lib,p
def inspect(lib,p):
    cl=Clock();status=(Status*24)();pose=(Pose*24)();ped=(Pedals*24)();n=C.c_uint32();passes=(Pass*4096)()
    assert lib.sim_race_clock(p,C.byref(cl))==0
    assert lib.sim_race_car_status(p,status,24,C.byref(n))==0 and n.value==24
    assert lib.sim_race_body_poses(p,pose,24,C.byref(n))==0 and n.value==24
    assert lib.sim_race_pedals(p,ped,24,C.byref(n))==0 and n.value==24
    assert lib.sim_race_passes(p,passes,4096,C.byref(n))==0
    return cl,status,bytes(cl)+bytes(status)+bytes(pose)+bytes(ped)+b''.join(bytes(passes[i]) for i in range(n.value))
a,b=[add(f) for f in (root/'Binaries/Win64/sim_ffi.dll',P.Path('dry-default-phase.dll'))]
dig=hashlib.sha256()
for i in range(end*5):
    for lib,r in (a,b): assert lib.sim_race_step(r,12)==0
    cl,st,x=inspect(*a);_,_,y=inspect(*b)
    assert x==y,(seed,laps,i,cl.tick)
    dig.update(x)
for lib,r in (a,b):lib.sim_race_destroy(r)
print({'seed':seed,'laps_selected':laps,'pairs':i+1,'per_car_ticks':24*(i+1),'clock':cl.tick,'pits_so_far':sum(c.stops for c in st),'same_raw_combined_sha256':dig.hexdigest()})
