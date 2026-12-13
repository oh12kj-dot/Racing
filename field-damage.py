"""Compare authoritative deployed and phase binaries with exactly matched paired call cadence."""
import ctypes as C, pathlib as P, sys, hashlib
from concurrent.futures import ThreadPoolExecutor
root=P.Path(sys.argv[1]).resolve()
seed,laps,end,weather,enable=map(int,sys.argv[2:7])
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
    assert lib.sim_race_create_with_weather(read('tracks/aoyama_ring.track.json'),read('vehicles/gt_proto_a.spec.json'),read('tracks/aoyama_ring.pit.json'),C.byref(Setup(2,3,1,1,seed,1,laps)),weather,C.byref(p))==0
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

stock=add(root/'Binaries/Win64/sim_ffi.dll')
variant=add(P.Path('target/release/sim_ffi.dll'))
if enable:
    assert variant[0].sim_race_enable_contact_consequence(variant[1],1)==0
dmg=(C.c_double*24)();wr=C.c_uint32()
active_first={}; first_diff=None; prior_equal=0
dig=hashlib.sha256()
pool=ThreadPoolExecutor(max_workers=2)
def step(args):
    lib,r=args
    assert lib.sim_race_step(r,12)==0
for i in range(end*5):
    list(pool.map(step,(stock,variant)))
    (cl,a,x),(_,b,y)=inspect(*stock),inspect(*variant)
    assert variant[0].sim_race_contact_power_loss(variant[1],dmg,24,C.byref(wr))==0 and wr.value==24
    t=cl.tick/60
    for j,v in enumerate(dmg):
        if j+1 not in active_first and v>0:
            assert 0.06<=v<=0.12
            active_first[j+1]=t
            print('new damage',t,j+1,round(v,5),'lap',b[j].laps,'s',round(b[j].s,1),'v',round(b[j].v,2),flush=True)
    if x!=y and first_diff is None:
        assert active_first and enable,(t,weather,enable)
        first_diff=t;print('first dynamics difference',t,flush=True)
    if first_diff is None:
        prior_equal+=1;dig.update(x)
    if i%300==299:
        f=lambda field:[sum(c.laps>laps and not c.dnf for c in field),sum(c.dnf!=0 for c in field),sum(c.stops for c in field),sum(c.v<10.0 and c.run==0 and c.pit==0 and c.laps<=laps for c in field)]
        print('t',t,'stock',f(a),'variant',f(b),'triggered',list(active_first),flush=True)
pool.shutdown()
for lib,r in (stock,variant):lib.sim_race_destroy(r)
print('exact prefix samples',prior_equal,'sha',dig.hexdigest(),'first diff',first_diff,'triggered',active_first)
print('terminal each car: stock,variant',[(j+1,(x.laps,x.run,x.dnf,x.stops,round(x.s,2),round(x.v,2)),(y.laps,y.run,y.dnf,y.stops,round(y.s,2),round(y.v,2))) for j,(x,y) in enumerate(zip(a,b))],flush=True)
