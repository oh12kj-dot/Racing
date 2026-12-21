from pathlib import Path
import ctypes as C, sys, hashlib
root=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(root))
from tools.diagnostics.paired_binary_probe import Setup, Clock, Status, Pose, Pedals

assets=root/'dist/RaceSpectator-road-five-ae15bafc/RaceSpectator'
dlls=[root/'build/pit-team-v3-target-1214/release/sim_ffi.dll',root/'build/pit-formula-ffi-target-1214/release/sim_ffi.dll']
u,p,v,args=C.c_uint32,C.POINTER,C.c_void_p,C.c_char_p

def run(dll,mixed,spec,laps):
    lib=C.CDLL(str(dll))
    for name,types in {
       'sim_race_create_with_weather':[args,args,args,p(Setup),u,p(v)],
       'sim_race_set_venue':[v,args],'sim_race_step':[v,u],
       'sim_race_car_status':[v,p(Status),u,p(u)],'sim_race_body_poses':[v,p(Pose),u,p(u)],
       'sim_race_pedals':[v,p(Pedals),u,p(u)],'sim_race_clock':[v,p(Clock)],
       'sim_race_destroy':[v]
    }.items():
        f=getattr(lib,name)
        f.argtypes=types
        f.restype=None if name.endswith('destroy') else C.c_int32
    def read(rel): return (assets/'SimAssets'/rel).read_bytes()
    c=v()
    setup=Setup(2,mixed,1,1,1812594824,0 if mixed==4 else 1,laps)
    assert lib.sim_race_create_with_weather(read('tracks/aoyama_ring.track.json'),read('vehicles/'+spec+'.spec.json'),read('tracks/aoyama_ring.pit.json'),C.byref(setup),0,C.byref(c))==0
    try:
        assert lib.sim_race_set_venue(c,read('tracks/aoyama_ring.venue.json'))==0
        h=hashlib.sha256()
        clock=Clock(); status=(Status*24)(); poses=(Pose*24)(); pedals=(Pedals*24)(); count=u()
        for k in range(50):
            assert lib.sim_race_step(c,12)==0
            assert lib.sim_race_clock(c,C.byref(clock))==0
            for get, data in [('car_status',status),('body_poses',poses),('pedals',pedals)]:
                assert getattr(lib,'sim_race_'+get)(c,data,24,C.byref(count))==0 and count.value==24
            h.update(bytes(clock)+bytes(status)+bytes(poses)+bytes(pedals))
        return h.hexdigest()
    finally:
        lib.sim_race_destroy(c)

for mixed,spec,laps in [(3,'gt_proto_a',5),(0,'formula_x',5),(4,'road_supra',5),(3,'gt_proto_a',8),(0,'formula_x',8)]:
    old,new=(run(d,mixed,spec,laps) for d in dlls)
    assert old==new,(mixed,laps,old,new)
    print(mixed,laps,'600 tick parity',new,flush=True)
