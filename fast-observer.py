"""Flag-only diagnostic runner. Same five-family/24-car installed setup, batched steps."""
import ctypes as C, pathlib as P, sys
class Setup(C.Structure):
 _fields_=[(x,C.c_uint32) for x in ['preset','mixed','dr','geom']]+[('seed',C.c_uint64),('arm',C.c_uint32),('laps',C.c_uint32)]
class Clock(C.Structure):
 _fields_=[('tick',C.c_uint64),('green',C.c_uint64),('open',C.c_double),('close',C.c_double)]
root=P.Path(sys.argv[1]).resolve()
lib=C.CDLL(str(P.Path(sys.argv[2]).resolve()))
p=C.c_void_p()
read=lambda q:(root/'SimAssets'/q).read_bytes()
setup=Setup(2,3,1,1,int(sys.argv[3]),1,5)
assert lib.sim_race_create_with_setup(read('tracks/aoyama_ring.track.json'),read('vehicles/gt_proto_a.spec.json'),read('tracks/aoyama_ring.pit.json'),C.byref(setup),C.byref(p))==0
assert lib.sim_race_set_venue(p,read('tracks/aoyama_ring.venue.json'))==0
r=Clock()
for _ in range(int(sys.argv[4])+3):
 assert lib.sim_race_step(p,60)==0
assert lib.sim_race_clock(p,C.byref(r))==0
print(f'seed={setup.seed} tick={r.tick} green={r.green}',flush=True)
lib.sim_race_destroy(p)
