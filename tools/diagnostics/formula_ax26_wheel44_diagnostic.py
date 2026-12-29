"""Measured AX26 diagnostic, not an enabled driver: exact source and RFIT geometry.
No vehicle physics, structural rail, Halo, or runtime changes. Data: actual V17
skin and actual full wheel; visual roll-line approximation is not homologation.
"""
from formula_ax26_seat_support import *
import collections

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);pr=json.loads((p/'formula-v17-vertical-grip-final.json').read_text())['hands']
 H,ps,metrics=pose(m,pr,head=(-11,0,63),tilt=50,floor=27,px=143,wheel_x=44,poles=(.45,));R=rot_y(-50);v=deform_skin(m,ps);q=(v-H)@R;dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];ns=dom[m.triangles];t=v[m.triangles];local=q[m.triangles];body=TriangleHash(local)
 torso=np.isin(ns,['pelvis','spine_lower','spine_upper','chest','clavicle_R','clavicle_L']);gx=TriangleHash(local[np.any(torso,axis=1)][:,:,[1,2,0]],3)
 belts={}
 for sign in (-1,1):
  def fn(z,w):
   y=sign*(5.+(z-12)/30*1.5)+w;hs=[gx.vertical_hits(y+a,z+b) for a in (-.25,0,.25) for b in (-.25,0,.25)];hits=[h.max() for h in hs if len(h)];return (max(hits)+.25,y,z) if hits else (np.nan,y,z)
  pts,strap=patch_grid(np.arange(12.,44.,.5),np.linspace(-1.8,1.8,9),fn);pa=body.intersection_pairs(strap);world=strap@R.T+H
  belts[str(sign)]=dict(triangles=world.tolist(),skin_pairs=len(pa),coverage='front only; shoulder and waist attachments not demonstrated')
 _,a=load_export(p/'runtime-formula-cabin-partition-null/formula-fit-export.22.bin');g=TriangleHash(a[1]);pa=g.intersection_pairs(t);w=a[7]+[10,0,0];pw=g.intersection_pairs(w)
 # Exact source central Halo pillar rings from FormulaAx26Body::Cockpit.
 ph=np.arange(20)*2*np.pi/20;f=np.linspace(0,1,13)[:,None];foot=(1-f)**6;head=f**9;T=3.25+1.72*foot+.43*head;pp=np.stack([53.35-4.7*f+T*np.cos(ph),(0.91+1.86*foot+4.48*head)*np.sin(ph),np.broadcast_to(52+32*f,(13,20))],axis=-1);pillar=TriangleHash(skin(pp));
 torso_only=np.all(np.isin(ns,['pelvis','spine_lower','spine_upper','chest']),axis=1);arms=[np.all(np.isin(ns,['upperarm_'+s,'forearm_'+s]),axis=1) for s in ('R','L')];counts=[int(len(TriangleHash(t[torso_only]).intersection_pairs(t[k]))) for k in arms]
 out=dict(H_cm=H.tolist(),pose={n:dict(rotation=d.tolist(),position=b.tolist()) for n,(d,b) in ps.items()},metrics=metrics,head=[-11,0,63],tilt=50,floor=27,pedal_x=143,wheel_x=44,max_skin_half_width_cm=float(abs(v[:,1]).max()),original_hard_pairs=len(pa),original_hard_by_source=classify(a[1],pa,source_shapes()),outer_forward_pairs=int(sum(a[1][pa[:,1],:,0].max(1)>=70)),wheel_hard_pairs=len(pw),wheel_hard_by_source=classify(a[1],pw,source_shapes()),wheel_skin_pairs=len(TriangleHash(w).intersection_pairs(t)),wheel_pillar_pairs=len(pillar.intersection_pairs(w)),skin_pillar_pairs=len(pillar.intersection_pairs(t)),skin_disjoint_arm_torso=counts,skin_disjoint_arm_arm=len(TriangleHash(t[arms[0]]).intersection_pairs(t[arms[1]])),front_straps=belts,limitations='diagnostic only; original hard/corridor, full seat and harness anchors, arm-skin junction, dynamic ranges remain unaccepted')
 print({k:z for k,z in out.items() if k not in ('pose','front_straps')},flush=True);print('strap pairs',{k:z['skin_pairs'] for k,z in belts.items()});(p/'formula-ax26-wheel44-diagnostic.json').write_text(json.dumps(out,indent=2),encoding='utf8')
if __name__=='__main__':main()
