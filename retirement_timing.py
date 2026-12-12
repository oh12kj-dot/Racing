"""Same native entry as desktop; no ABI pose/log cost in timed region."""
import ctypes as C, pathlib,sys,time,statistics
D=pathlib.Path(sys.argv[1]).resolve()
seed=int(sys.argv[4]) if len(sys.argv)>4 else 1
start=int(sys.argv[5]) if len(sys.argv)>5 else 284 
class Setup(C.Structure):
 _fields_=[(x,C.c_uint32) for x in ['preset','mixed','dr','geom']]+[('seed',C.c_uint64),('arm',C.c_uint32),('laps',C.c_uint32)]
def pre(name):
 lib=C.CDLL(str(pathlib.Path(name).resolve()))
 dat=lambda p:(D/'SimAssets'/p).read_bytes()
 out=C.c_void_p()
 assert lib.sim_race_create_with_setup(dat('tracks/aoyama_ring.track.json'),dat('vehicles/gt_proto_a.spec.json'),dat('tracks/aoyama_ring.pit.json'),C.byref(Setup(2,3,1,1,seed,1,5)),C.byref(out))==0
 assert lib.sim_race_set_venue(out,dat('tracks/aoyama_ring.venue.json'))==0
 assert lib.sim_race_step(out,60*start+120)==0
 return lib,out
stock,cand=sys.argv[2:4]
for n in (stock,cand,cand,stock):
 l,p=pre(n)
 d=[]
 for i in range(60*30):
  t=time.perf_counter_ns()
  assert l.sim_race_step(p,1)==0
  d.append((time.perf_counter_ns()-t)/1e6)
 # Core measurement phases: active eye detour t284--290, field moving t291+.
 for title,data in [('warm',d[:360]),('after',d[420:])]:
  data=sorted(data)
  print(pathlib.Path(n).name,title,'p50/p95/p99 max',*[round(v,4) for v in (statistics.median(data),data[int(.95*len(data))],data[int(.99*len(data))],max(data))],flush=True)
 l.sim_race_destroy(p)

