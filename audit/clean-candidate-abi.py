
"""Project-local installed ABI4 grid launch baseline; no game UI or settings writes."""
from collections import Counter
from pathlib import Path
import ctypes as C, hashlib, importlib.util, json, math, statistics, sys

def digest(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()
home, app, replay_path = [Path(x).resolve(strict=True) for x in sys.argv[1:4]]
assert home.is_relative_to(Path(r"C:\AI\App_Dev\Racing").resolve())
sp = importlib.util.spec_from_file_location("installed_replay", replay_path)
m = importlib.util.module_from_spec(sp); sp.loader.exec_module(m); m.invariant_shape()
dll = Path(sys.argv[4]).resolve(strict=True)
assets = app / 'RaceSpectator/SimAssets'
d = C.CDLL(str(dll)); U=C.c_uint32; I=C.c_int32; H=C.c_void_p; S=C.c_char_p; P=C.POINTER
b = lambda n,r,*a: m.bind(d,n,r,*a)
assert b('sim_ffi_abi_version',U)() == 4
new=b('sim_race_create_with_weather',I,S,S,S,P(m.Setup),U,P(H))
venue=b('sim_race_set_venue',I,H,S); enable=b('sim_race_enable_contact_consequence',I,H,U)
step=b('sim_race_step',I,H,U); clock=b('sim_race_clock',I,H,P(m.Clock))
get=b('sim_race_car_status',I,H,P(m.Status),U,P(U)); destroy=b('sim_race_destroy',None,H)
paths = {x:str(x.relative_to(assets)) for x in sorted((assets/'tracks').glob('aoyama_ring.*.json')) if x.name.split('.')[1] in ('track','pit','venue')}
sources={x.name.split('.')[1]:x.read_bytes() for x in paths}
assert set(sources)=={'track','pit','venue'}
speed_kph=[0.1,20,50,100]
initial=digest(dll)
res={'marker':(app/'SOURCE_COMMIT.txt').read_text().strip(),'dll_sha256':initial,'assets':{v:digest(k) for k,v in paths.items()},'runs':[]}
for name,field,arm,laps,spec in [('F1',0,1,5,'formula_x'),('GT3',3,1,5,'gt_proto_a'),('ROAD',4,0,5,'road_supra')]:
    spath=assets/f'vehicles/{spec}.spec.json'
    res['assets'][str(spath.relative_to(assets))] = digest(spath)
    for wet in (0,1):
        for seed in (8,42,137):
            setup=m.Setup(2,field,1,1,seed,arm,laps)
            h=H(); n=U(); c=m.Clock(); state=(m.Status*24)()
            assert new(sources['track'],spath.read_bytes(),sources['pit'],C.byref(setup),wet,C.byref(h))==0 and h.value
            prev={}; hits={}; comps=Counter()
            try:
                assert venue(h,sources['venue'])==0 and enable(h,0)==0
                for _ in range(3600):
                    assert step(h,1)==0 and clock(h,C.byref(c))==0
                    if c.green_tick==2**64-1: continue
                    t=(c.sim_tick-c.green_tick)/60
                    assert get(h,state,24,C.byref(n))==0 and n.value==24
                    for z in state:
                        x=int(z.car)+1; v=z.v*3.6; assert math.isfinite(v)
                        out=hits.setdefault(x,[None]*len(speed_kph))
                        for j,kph in enumerate(speed_kph):
                            if out[j] is None and v>=kph:
                                p=prev.get(x,0.)
                                f=(v-kph)/(v-p) if p<kph and p!=v else 0.
                                out[j]=round(max(0.,t-f/60),5)
                        prev[x]=v
                    if t>=21.0: break
                for z in state: comps[z.compound]+=1
            finally: destroy(h)
            assert len(hits)==24, (name,wet,seed)
            arr=[vs[3] for vs in hits.values() if vs[3] is not None]
            vals=[min(arr),statistics.median(arr),max(arr)] if arr else None
            row={'class':name,'wet':wet,'seed':seed,'100_min_median_max':vals,'reached_100':len(arr),'car1_crossings':hits.get(1), 'tyres':comps,'crossing_kph':speed_kph,'by_car':hits}
            res['runs'].append(row)
            print(name,wet,seed,vals,'car1',hits.get(1),flush=True)
assert digest(dll)==initial, 'Install changed during sampling'
(home/'clean-candidate-abi.json').write_text(json.dumps(res,indent=2)+'\n',encoding='utf-8')
