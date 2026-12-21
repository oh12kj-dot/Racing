from pathlib import Path
s=Path('field-damage.py').read_text(encoding='utf8')
s=s[:s.index('dmg=(C.c_double')]
s=s.replace('import ctypes as C, pathlib as P, sys, hashlib','import ctypes as C, pathlib as P, sys, hashlib, json, collections')
s=s.replace('return cl,status,bytes(cl)', 'return cl,status,int(n.value),bytes(cl)')
s+='''
class Wheel(C.Structure):
    _fields_=[('point',C.c_float*3),('normal',C.c_float*3),('load',C.c_float),('slip',C.c_float),('surface',C.c_uint32)]
class Surface(C.Structure):
    _fields_=[('wheel',Wheel*4),('contact_n',C.c_float),('point',C.c_float*3)]
dmg=(C.c_double*24)();wr=C.c_uint32()
metric=[collections.Counter(),collections.Counter()]
first=[[None]*24,[None]*24]; damage={}; first_diff=None
cfg=[stock,variant]
stride=6 # 10Hz evidence; transient force samples are not all impulses/contacts.
hz=60//stride
pool=ThreadPoolExecutor(max_workers=2)
def step(args):
    lib,r=args
    assert lib.sim_race_step(r,stride)==0
def sample(lib,r):
    b=(Surface*24)();n=C.c_uint32()
    assert lib.sim_race_surfaces(r,b,24,C.byref(n))==0 and n.value==24
    return b
def line(a):
    completed=sum(q.laps>laps and not q.dnf for q in a)
    stopped=sum(q.dnf!=0 for q in a)
    pitstops=sum(q.stops for q in a)
    return [completed,stopped,pitstops]
first_pace=[]
for i in range(end*hz):
    list(pool.map(step,cfg))
    snaps=[inspect(*p) for p in cfg]
    (cl,a,pa,x),(_,b,pb,y)=snaps
    assert variant[0].sim_race_contact_power_loss(variant[1],dmg,24,C.byref(wr))==0 and wr.value==24
    t=cl.tick/60
    for j,v in enumerate(dmg):
        if j+1 not in damage and v>0:
            damage[j+1]=t
            print('damage',t,j+1,round(v,5),'lap',b[j].laps,'s',round(b[j].s,1),'v',round(b[j].v,2),flush=True)
    if x!=y and first_diff is None:
        assert damage and enable,(t,weather,enable)
        first_diff=t
        print('first difference',t,flush=True)
    if first_diff is not None:
        for k,qset in enumerate((a,b)):
            surfaces=sample(*cfg[k]); m=metric[k]
            for j,q in enumerate(qset):
                if q.run==0 and q.laps>laps and first[k][j] is None:
                    first[k][j]=t
                if not(q.run==0 and q.pit==0 and q.laps<=laps): continue
                m['active']+=1
                m['creep']+=q.v<10.0
                m['distance_proxy_mps']+=max(0.0,q.v)
                m['both_wheels_grass_or_gravel']+=sum(w.load>200 and w.surface in (3,4) for w in surfaces[j].wheel)>=2
                for n in (25000,100000):
                    if surfaces[j].contact_n>n:m['force_car_samples_'+str(n)]+=1
    if i%(60*hz)==60*hz-1:
        print(t,'stock',line(a),pa,'damage',line(b),pb, 'active/highforce/creep',[dict(m) for m in metric],flush=True)
    terminal=all(all(q.laps>laps or q.run!=0 for q in qset) for qset in (a,b))
    if terminal:break
pool.shutdown()
for lib,r in cfg:lib.sim_race_destroy(r)
report={
 'seed':seed,'weather':weather,'laps':laps,'t':t,'finish_complete_both':terminal,
 'first_dynamics_difference':first_diff,'affected':damage,'passes':[pa,pb],
 'metrics':metric,'finish_times':first,'summary':[line(a),line(b)],
 'status': [[(j+1,q.laps,q.run,q.dnf,q.stops,round(q.s,1)) for j,q in enumerate(qset)] for qset in (a,b)]
}
print(json.dumps(report),flush=True)
Path=P.Path('fullfield-%d-%d.json'%(laps,weather));Path.write_text(json.dumps(report,indent=2),encoding='utf8')
'''
Path('fullfield.py').write_text(s,encoding='utf8')
