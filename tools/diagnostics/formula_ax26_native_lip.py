"""Apply only measured native source vertex lip correction to actual RFIT."""
from formula_ax26_turn33_interpolation import *

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229'
 m=load_v15(p/'driver-crest-v17-anatomical.glb',None);s=samples_from(p/'formula-ax26-turn33-pose-samples.json')
 _,a=load_export(p/'runtime-formula-turn-corridor-native/formula-turn-candidate-fit-export.22.bin')
 g=a[1].copy();x=g.reshape(-1,3)
 sel=(abs(x[:,0]-33)<.001)&(abs(x[:,2]-54.4375)<.001)&(abs(abs(x[:,1])-23.2188)<.004)
 old=np.unique(x[sel],axis=0);assert len(old)==2 and sum(sel)==9
 x[sel,1]=np.sign(x[sel,1])*24.602
 G=TriangleHash(g);W=np.array([44,0,56.8]);Q=rot_y(-9);wheel=(a[7]-W)@Q;checks={}
 for st in (0,15,-15,33,-33):
  t=deform_skin(m,s[st])[m.triangles];w=wheel@(Q@axis_rot([1,0,0],st)).T+W
  checks[str(st)]={'body':len(G.intersection_pairs(t)),'wheel_all':len(G.intersection_pairs(w))};print(st,checks[str(st)],flush=True)
 np.savez(p/'formula-ax26-native-turn-direct-lip-proof.npz',hard=g)
 (p/'formula-ax26-native-turn-direct-lip-proof.json').write_text(json.dumps({'original':old.tolist(),'corrected_abs_y_cm':24.602,'occurrences':int(sum(sel)),'checks':checks},indent=2))
if __name__=='__main__':main()
