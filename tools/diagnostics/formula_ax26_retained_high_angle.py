"""High-angle independent retained-grip feasibility; no body resize or steering cap."""
from formula_ax26_turn33_interpolation import *
import inspect,copy

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);prof=json.loads((p/'formula-v17-grip-profiles-0-5-10-15.json').read_text());_,a=load_export(p/'runtime-formula-turn-corridor-native-v2/formula-turn-candidate-fit-export.22.bin');hard=TriangleHash(a[1])
 src=inspect.getsource(pose).replace('def pose(','def altpose(').replace('wheel_z=56.8):','wheel_z=56.8,pros=None):').replace('for pole in poles:','for pole in poles[side]:').replace('for pro in (0,5):','for pro in pros[side]:');scope=dict(globals());exec(src,scope);altpose=scope['altpose']
 dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];ns=dom[m.triangles]
 torso=np.all(np.isin(ns,['pelvis','spine_lower','spine_upper','chest']),axis=1)
 arm=np.all(np.isin(ns,['upperarm_L','forearm_L']),axis=1)
 # Retaining positive-Y hand at +66. The opposite hand may ultimately release,
 # so only that hand's intact physical grip and actual arm/cabin matter here.
 out=[]
 for profile in (0,5,10,15):
  for pole in (.25,.45,.65,.85):
   for pro in (0,5):
    pr=copy.deepcopy(prof['0']);pr['R']=prof['15']['R'];pr['L']=prof[str(profile)]['L']
    try:H,ps,met=altpose(m,pr,head=(-11,0,63),tilt=50,floor=27,px=143,wheel_x=44,poles={'R':(.72,),'L':(pole,)},steer=66,pros={'R':(5,),'L':(pro,)})
    except ValueError:continue
    t=deform_skin(m,ps)[m.triangles];selfn=len(TriangleHash(t[torso]).intersection_pairs(t[arm]));hp=hard.intersection_pairs(t[arm]);score=(selfn+len(hp),met[1]['wrist'])
    out.append(dict(profile=profile,pole=pole,pro=pro,self=selfn,hard=len(hp),wrist=met[1]['wrist'],elbow=met[1]['elbow'],pose={n:dict(rotation=R.tolist(),position_cm=x.tolist())for n,(R,x)in ps.items()}))
    if score[0]==0:print('pass',profile,pole,pro,met[1],flush=True)
 out.sort(key=lambda d:(d['self']+d['hard'],d['wrist']));print('best',[{k:v for k,v in q.items()if k!='pose'}for q in out[:5]],flush=True)
 (p/'formula-ax26-retained-high-angle-proof.json').write_text(json.dumps(out[:5],indent=2))
if __name__=='__main__':main()
