import csv,sys,statistics as stats,ctypes as C,hashlib
from pathlib import Path
sys.path.insert(0,str(Path.cwd()))
from tools.diagnostics.paired_binary_probe import Setup,Clock,Status,Pose,Pedals,Pass
base=Path("../../dist/RaceSpectator-road-nine-c8706f04/RaceSpectator")
stock=base/'Binaries/Win64/sim_ffi.dll'
candidate=Path('target/release/sim_ffi.dll')
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest().upper()
assert sha(stock)=='1924A2A2BB3EBE89D6D6BAD0689BD560C110D1AFE42D824F97E4897A606CC39B'
print('installed dll',sha(stock),flush=True)
def read(p):return (base/"SimAssets"/p).read_bytes()
def openrace(dll,cls,seed,laps):
 lib=C.CDLL(str(dll.resolve()));p=C.c_void_p()
 setup=Setup(2,{'R':4,'F':0,'G':3,'W':3}[cls],1,1,seed,int(cls!='R'),laps)
 args=(read('tracks/aoyama_ring.track.json'), read('vehicles/'+{'F':'formula_x','R':'road_supra'}.get(cls,'gt_proto_a')+'.spec.json'), read('tracks/aoyama_ring.pit.json'), C.byref(setup))
 val=lib.sim_race_create_with_weather(*args,1,C.byref(p))if cls=='W' else lib.sim_race_create_with_setup(*args,C.byref(p))
 assert val==0
 assert lib.sim_race_set_venue(p,read('tracks/aoyama_ring.venue.json'))==0
 return lib,p
def snapshot(lib,p):
 cl=Clock();st=(Status*24)();poses=(Pose*24)();ped=(Pedals*24)();rpm=(C.c_double*24)();gears=(C.c_int32*24)();n=C.c_uint32();pa=(Pass*128)()
 assert lib.sim_race_clock(p,C.byref(cl))==0
 for fn,buf in [(lib.sim_race_car_status,st),(lib.sim_race_body_poses,poses),(lib.sim_race_pedals,ped),(lib.sim_race_engine_rpm,rpm),(lib.sim_race_gears,gears)]:
  assert fn(p,buf,24,C.byref(n))==0 and n.value==24
 assert lib.sim_race_passes(p,pa,128,C.byref(n))==0
 return cl,st,ped,rpm,gears,b''.join(bytes(a) for a in [cl,st,poses,ped,rpm,gears])+bytes(pa)[:C.sizeof(Pass)*n.value]
def run(cls,seed,laps,sec):
 races=[openrace(p,cls,seed,laps)for p in ([stock] if cls=='F' else [stock,candidate])]
 h=hashlib.sha256()
 matches=0
 if cls=='F':
  roots='stock'
  f=csv.DictReader(Path('target',f'{roots}_F-{seed}-{laps}.csv').open())
 for i in range(120+60*sec):
  for lib,p in races:assert lib.sim_race_step(p,1)==0
  cl,st,ped,rpm,gears,raw=snapshot(*races[-1])
  if cls!='F':
   assert raw==snapshot(*races[0])[-1],(cls,seed,laps,i)
   h.update(raw)
  elif i>=120:
   for j in range(24):
    data=next(f)
    x=(st[j].v*3.6,st[j].s,st[j].t,ped[j].throttle,ped[j].brake,rpm[j])
    y=tuple(float(data[k])for k in ('kmh','s','t','applied_th','applied_br','rpm'))
    assert x==y, (cls,seed,laps,i,j,x,y)
    matches+=1
 for lib,p in races:lib.sim_race_destroy(p)
 print(cls,seed,laps,'tick',cl.tick,'green',cl.green,'samples',matches if cls=='F' else (i+1)*24,'same',h.hexdigest() if cls!='F' else 'exact CSV',flush=True)

for n,l in [(3,5),(1812594824,5),(42,8)]:run('F',n,l,18)
