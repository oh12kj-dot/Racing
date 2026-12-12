"""Run the same setup as the desktop shortcut against a supplied copy of sim_ffi."""
import csv, ctypes as C, pathlib as P, sys, math, json, bisect, os
root=P.Path(sys.argv[1]).resolve()
lib=C.CDLL(str(P.Path(sys.argv[4]).resolve() if len(sys.argv)>4 else root/'Binaries/Win64/sim_ffi.dll'))
class Setup(C.Structure):
    _fields_=[(x,C.c_uint32) for x in ['preset','mixed','dr','geom']]+[('seed',C.c_uint64),('arm',C.c_uint32),('laps',C.c_uint32)]
class Clock(C.Structure):
    _fields_=[('tick',C.c_uint64),('green',C.c_uint64),('open',C.c_double),('close',C.c_double)]
class Status(C.Structure):
    _fields_=[(x,C.c_uint32) for x in 'car position laps pit stops compound stint pace run dnf'.split()]+[(x,C.c_double) for x in 's t v fuel temp1 temp2 gap interval laptime'.split()]
class Pose(C.Structure):
    _fields_=[('p',C.c_double*3),('q',C.c_double*4)]
class Ped(C.Structure):
    _fields_=[('brake',C.c_double),('throttle',C.c_double)]
class Pass(C.Structure):
    _fields_=[('tick',C.c_uint64),('car',C.c_uint32),('opponent',C.c_int32)]
def run(seed,out,laps):
    read=lambda p:(root/'SimAssets'/p).read_bytes()
    asset=json.loads(read('tracks/aoyama_ring.frames.json'))
    frames=asset['frames']; stations=[f[0] for f in frames]; length=asset['length']
    sizes=[json.loads(read('vehicles/gt3_'+x+'.spec.json'))['dimensions'] for x in ['crest','flare','ridge','mesa','ion']]
    prior_hit={}
    hits=[]
    p=C.c_void_p()
    assert lib.sim_race_create_with_setup(read('tracks/aoyama_ring.track.json'),read('vehicles/gt_proto_a.spec.json'),read('tracks/aoyama_ring.pit.json'),C.byref(Setup(2,3,1,1,seed,1,laps)),C.byref(p))==0
    assert lib.sim_race_set_venue(p,read('tracks/aoyama_ring.venue.json'))==0
    r=Clock(); buff=(Status*24)(); poses=(Pose*24)(); ped=(Ped*24)(); n=C.c_uint32()
    fast_until=60*(float(os.environ.get("RACING_PAIR_START_AT_SEC",514))+2)
    with open(out,'w',newline='') as f:
        wr=csv.writer(f)
        wr.writerow('tick sec car position lap s t v kappa heading brake throttle edge leadgap leadrel lap_time run pit dnf'.split())
        while True:
            stride=60 if r.tick < fast_until else int(os.environ.get("RACING_PAIR_SAMPLE_TICKS",3))
            assert lib.sim_race_step(p,stride)==0 and lib.sim_race_clock(p,C.byref(r))==0
            if r.tick < fast_until: continue
            if r.green>r.tick: continue
            sec=(r.tick-r.green)/60
            assert lib.sim_race_car_status(p,buff,24,C.byref(n))==0 and n.value==24
            assert lib.sim_race_body_poses(p,poses,24,C.byref(n))==0 and n.value==24
            assert lib.sim_race_pedals(p,ped,24,C.byref(n))==0 and n.value==24
            obbs=[]
            for i,o in enumerate(poses):
                x,y,z,w=o.q
                fx,fz=1-2*(y*y+z*z),2*(x*z-y*w)
                raw=math.hypot(fx,fz)
                h=sizes[[0,1,2,3,4,2][i%6]]
                obbs.append((o.p[0],o.p[2],fx/raw,fz/raw,h['length']/2,h['width']/2))
            for i,(ax,az,af,ag,al,aw) in enumerate(obbs):
                if buff[i].pit!=0: continue
                for j in range(i+1,24):
                    if buff[j].pit!=0: continue
                    bx,bz,bf,bg,bl,bw=obbs[j]
                    dx,dz=bx-ax,bz-az
                    if dx*dx+dz*dz>36: continue
                    fd=abs(af*bf+ag*bg); rd=abs(af*bg-ag*bf)
                    if (abs(dx*af+dz*ag)<al+bl*fd+bw*rd and abs(-dx*ag+dz*af)<aw+bl*rd+bw*fd
                      and abs(dx*bf+dz*bg)<bl+al*fd+aw*rd and abs(-dx*bg+dz*bf)<bw+al*rd+aw*fd):
                        key=(i,j)
                        if sec-prior_hit.get(key,-100)>2:
                            hits.append((round(sec,2),i+1,j+1,round(buff[i].s,1)))
                        prior_hit[key]=sec
            for i,c in enumerate(buff):
                k=max(0,bisect.bisect_right(stations,c.s%length)-1)
                _,_,_,_,lx,_,lz,_,_,_,wl,wri,kap=frames[k]
                # Local longitudinal model axis is +X in sim-vehicle.
                x,y,z,w=poses[i].q
                fx,fz=1-2*(y*y+z*z),2*(x*z-y*w)
                heading=math.atan2(fx*lx+fz*lz,fx*(-lz)+fz*lx)
                gap,rel=1000.,0.
                for j,o in enumerate(buff):
                    if i!=j and abs(o.t-c.t)<2.2 and o.pit==0:
                        d=(o.s-c.s)%length
                        if d<gap: gap,rel=d,c.v-o.v
                wr.writerow([r.tick,round(sec,3),i,c.position,c.laps,round(c.s,4),round(c.t,5),round(c.v,5),kap,round(heading,5),round(ped[i].brake,4),round(ped[i].throttle,4),round(min(wl-c.t,wri+c.t),4),round(gap,3),round(rel,3),round(c.laptime,5),c.run,c.pit,c.dnf])
            if sec>(float(sys.argv[6]) if len(sys.argv)>6 else laps*120+60) or all(c.laps>laps and math.isfinite(c.laptime) or c.run!=0 for c in buff):break
    passes=(Pass*4096)()
    assert lib.sim_race_passes(p,passes,4096,C.byref(n))==0
    P.Path(out).with_suffix('.log').write_text(f'seed={seed} sec={sec:.2f} passed={n.value}\n')
    P.Path(out).with_suffix('.hits').write_text(json.dumps(hits))
    P.Path(out).with_suffix('.run.json').write_text(json.dumps({
        "tick":int(r.tick),"green":int(r.green),"sec":sec,
        "cars":[{"car":i+1,"position":int(c.position),"laps":int(c.laps),
                 "pit":int(c.pit),"stops":int(c.stops),"run":int(c.run),
                 "dnf":int(c.dnf)} for i,c in enumerate(buff)],
        "engagement_pass_events":n.value,
    }))
    lib.sim_race_destroy(p)
run(int(sys.argv[2]),sys.argv[3],int(sys.argv[5]) if len(sys.argv)>5 else 1)

