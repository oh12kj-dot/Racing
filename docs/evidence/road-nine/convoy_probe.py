import sys, ctypes as C, json, math, itertools
from pathlib import Path
from tools.diagnostics.paired_binary_probe import Setup, Status, Pass
from ctypes import c_uint32 as U, c_void_p as V, c_char_p as S, POINTER as P, byref as B
dll,seed=sys.argv[1],int(sys.argv[2])
lib=C.CDLL(str(Path(dll).resolve()))
for name,args in {'sim_race_create_with_weather':[S,S,S,P(Setup),U,P(V)],'sim_race_step':[V,U],'sim_race_set_venue':[V,S],'sim_race_car_status':[V,P(Status),U,P(U)],'sim_race_passes':[V,P(Pass),U,P(U)],'sim_race_destroy':[V]}.items():
 fn=getattr(lib,name); fn.argtypes=args; fn.restype=None if name.endswith('destroy') else C.c_int32
def asset(path): return (Path('assets')/path).read_bytes()
def times(d): return {car: dict(s=round(row.s,1),v=round(row.v*3.6,1),lap=row.laps,position=row.position) for car,row in d.items()}
race=V(); setup=Setup(2,4,1,1,seed,0,5)
assert lib.sim_race_create_with_weather(asset('tracks/aoyama_ring.track.json'),asset('vehicles/road_supra.spec.json'),asset('tracks/aoyama_ring.pit.json'),B(setup),0,B(race))==0
assert lib.sim_race_set_venue(race,asset('tracks/aoyama_ring.venue.json'))==0
out=(Status*24)(); cnt=U(); passes=(Pass*4096)(); active={}; records=[]; ticks=0; end=None
near={car:0 for car in range(21,25)}
while ticks<81000:
 assert lib.sim_race_step(race,6)==0
 ticks+=6
 if ticks<600: continue
 assert lib.sim_race_car_status(race,out,24,B(cnt))==0 and cnt.value==24
 assert not any(c.dnf for c in out),times({c.car+1:c for c in out if c.dnf})
 running={c.car+1:c for c in out if c.laps<6 and c.run==0}
 for car,count in near.items():
  if car not in running: continue
  c=running[car]
  if any(0.5<a.s-c.s<=20.0 and a.laps==c.laps and abs(a.t-c.t)<2.5 and a.car!=c.car for a in running.values()):
   near[car]=count+1
 slow={i:c for i,c in running.items() if 0<=c.v<70/3.6}
 keys=set()
 for rear in slow.values():
  cluster=sorted(i for i,c in slow.items() if 0<=c.s-rear.s<60)
  keys.update(itertools.combinations(cluster,4))
 for key in tuple(active):
  if key not in keys:
   start,x,xt=active.pop(key)
   if ticks-start>=60: records.append((ticks-start,key,start,x,xt))
 for key in keys:
  active.setdefault(key,(ticks,times({i:slow[i] for i in key}),ticks))
  start,x,_=active[key]
  active[key]=(start,x,times({i:slow[i] for i in key}))
 if not running:
  end=times({c.car+1:c for c in out})
  break
 if ticks%6000==0: print('progress',dll,seed,ticks, flush=True)
assert lib.sim_race_passes(race,passes,len(passes),B(cnt))==0
p=[(row.tick,row.car+1,row.opponent+1) for row in passes[:cnt.value]]
lib.sim_race_destroy(race)
print(json.dumps(dict(seed=seed,ticks=ticks, end=end, actual_passes=p, follower_seconds={k:round(v/10,1) for k,v in near.items()}, longest_slow=sorted(records,key=lambda x:-x[0])[:12])),flush=True)
