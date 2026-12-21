#!/usr/bin/env python3
"""Read-only replay against an explicitly supplied Linux .so or Win64 sim_ffi.dll. Never writes the package.
Usage: python pit_ffi_stage_probe.py PATH_TO_LIBRARY ASSETS_FOLDER --expect stock|fixed
Uses the shipped F1/8 dry settings and fixed seed. Outputs only aggregate service/checkpoint data.
"""
from pathlib import Path
import argparse,ctypes as C,hashlib,json,sys

class Setup(C.Structure):
    _fields_=[('preset',C.c_uint32),('mixed',C.c_uint32),('dr',C.c_uint32),('geom',C.c_uint32),
              ('seed',C.c_uint64),('arm',C.c_uint32),('laps',C.c_uint32)]
class Clock(C.Structure):
    _fields_=[('sim_tick',C.c_uint64),('green_tick',C.c_uint64),('open',C.c_double),('close',C.c_double)]
class Status(C.Structure):
    _fields_=[(k,C.c_uint32)for k in 'car position laps pit_phase stops compound stint pace run dnf'.split()]+[(k,C.c_double)for k in 's t v fuel'.split()]+[('temps',C.c_double*2)]+[(k,C.c_double)for k in 'gap interval lastlap'.split()]

def main():
    par=argparse.ArgumentParser();par.add_argument('library',type=Path);par.add_argument('assets',type=Path)
    par.add_argument('--expect',choices=('fixed','stock'),required=True);args=par.parse_args()
    assert C.sizeof(Setup)==32 and C.sizeof(Status)==112 and C.sizeof(Clock)==32, 'unexpected platform/structure layout'
    f=args.library.resolve(); d=C.CDLL(str(f));P=C.POINTER;H=C.c_void_p;U=C.c_uint32;I=C.c_int32;S=C.c_char_p
    def bind(name,ret,*pars):
        fn=getattr(d,name);fn.restype=ret;fn.argtypes=list(pars);return fn
    version=bind('sim_ffi_abi_version',U)()
    assert version==3, ('ABI mismatch',version)
    new=bind('sim_race_create_with_weather',I,S,S,S,P(Setup),U,P(H))
    venue=bind('sim_race_set_venue',I,H,S);enable=bind('sim_race_enable_contact_consequence',I,H,U)
    step=bind('sim_race_step',I,H,U);clock=bind('sim_race_clock',I,H,P(Clock))
    get=bind('sim_race_car_status',I,H,P(Status),U,P(U))
    cars=bind('sim_race_vehicle_count',U,H);destroy=bind('sim_race_destroy',None,H)
    def read(path):return (args.assets/path).read_bytes()
    files={n:read(p)for n,p in [('track','tracks/aoyama_ring.track.json'),('car','vehicles/formula_x.spec.json'),('pit','tracks/aoyama_ring.pit.json'),('venue','tracks/aoyama_ring.venue.json')]}
    # Follow-gap DR/geometry enabled, default pure Formula field, all strategies, dry/damage-off.
    settings=Setup(2,0,1,1,20261219,1,8);race=H();n=U();c=Clock();states=(Status*24)()
    assert new(files['track'],files['car'],files['pit'],C.byref(settings),0,C.byref(race))==0 and race.value
    try:
        assert venue(race,files['venue'])==0 and enable(race,0)==0 and cars(race)==24
        trace=[];ph=-1;computed=0.0
        service={}; checkpoint=None
        for i in range(15000):
            assert step(race,6)==0 and clock(race,C.byref(c))==0
            if c.green_tick==2**64-1:continue
            computed=(c.sim_tick-c.green_tick)/60
            if computed<216:continue
            assert get(race,states,24,C.byref(n))==0 and n.value==24
            ego=next(row for row in states if row.car==22)
            if ego.pit_phase!=ph:
                ph=ego.pit_phase;trace.append([round(computed,2),ego.laps,ph,ego.stops,round(ego.s,2),round(ego.t,3),round(ego.v*3.6,2)])
            for row in states:
                if row.stops: service.setdefault(int(row.car),int(row.laps))
            if checkpoint is None and computed>=260: checkpoint=[ego.laps,ego.pit_phase,ego.stops,round(ego.s,2),round(ego.t,3),round(ego.v*3.6,2)]
            if min(row.laps for row in states)>=8: break
        assert computed>=260, 'race did not reach checkpoint'
        print(json.dumps(dict(abi=version,library_sha256=hashlib.sha256(f.read_bytes()).hexdigest(),assets={k:hashlib.sha256(v).hexdigest()for k,v in files.items()},seed=20261219,elapsed=round(computed,3),car23_at_checkpoint=[ego.laps,ego.pit_phase,ego.stops,round(ego.s,2),round(ego.t,3),round(ego.v*3.6,2)],car23_phase_changes=trace),indent=2))
        print(json.dumps(dict(elapsed=computed, initial_checkpoint=checkpoint, lap_at_first_service=service, fleet=[[q.car,q.laps,q.stops,q.run,q.dnf,q.lastlap] for q in states]),indent=2))
        assert min(q.laps for q in states)>=8 and len(service)==24 and all(q.stops==1 and q.dnf==0 for q in states) and set(service.values())<={3,4,5}, 'fleet legality/finish failed'
        if args.expect=='fixed':
            assert ego.stops==1 and any(row[1]==3 and row[2]==3 for row in trace), 'expected a real stop on lap 3'
        else:
            assert ego.stops==0 and ego.pit_phase==1 and abs(ego.v)<0.5, 'expected original main-track obstruction'
    finally:destroy(race)
if __name__=='__main__':main()
