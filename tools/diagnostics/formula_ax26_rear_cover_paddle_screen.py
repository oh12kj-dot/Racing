"""Rear carbon cover and outboard-mounted offset paddle, contact-first visual proposal.
Keep exact front wheel, buttons, grip, physical wheel center and V17 hand.
A shorter tapered rear cover opens a genuine lever corridor; new pivot outside
old solid body, stalk around index, actual fixed hinge. No runtime or CAD claim.
"""
from formula_ax26_native_paddle_exact_audit import *
from road_final_contact_constraints import digit_pose
from scipy.optimize import least_squares

def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');a=samples_from(p/'formula-ax26-turn33-pose-samples.json');W=np.array([44,0,56.8]);Q=rot_y(-9.);geom.PARTS.update(paddle_R=12,paddle_L=13);_,parts=load_export(p/'runtime-formula-paddle-native/formula-paddle-fit-export.22.bin');raw=(parts[7]-W)@Q
 # A continuous molded rear case taper, outer/front face untouched. All
 # coincident vertices in first Wheel Loft receive identical transform.
 rear=raw[:256].copy();x=rear[:,:,0];f=np.clip((x-1.32)/(2.92-1.32),0,1);rear[:,:,1]*=1-f*(1-6.2/10.14);wheel=np.concatenate([rear,raw[256:]]);S=Solver(m,wheel);out={}
 for s,sg in [('R',-1),('L',1)]:
  P=np.array([3.6,sg*6.4,2.09]);pad=np.array([1.10,sg*12.,3.05]);elbow=np.array([3.8,sg*11.65,4.1]);hx=.11;hy=.48;hz=.48
  plate=loft([(pad[0]-hx,.9*hy,pad[2]-.9*hz,pad[2]+.9*hz,pad[1]),(pad[0],hy,pad[2]-hz,pad[2]+hz,pad[1]),(pad[0]+hx,.9*hy,pad[2]-.9*hz,pad[2]+.9*hz,pad[1])],.45,14);face=plate[np.all(abs(plate[:,:,0]-(pad[0]+hx))<1e-6,axis=1)];link=np.concatenate([rod(P,elbow,.20,12,1.),rod(elbow,pad+np.array([0,-sg*.36,0]),.20,12,1.)])
  # Fixed mounting bracket between shell and external pin. Wheel-bracket
  # intersections at anchor are intended, moving link-bracket outside pin not.
  bracket=rod([2.75,sg*5.6,2.09],P,.29,12,1.);rows=[]
  for angle in(0,-33,33):
   r=Q@axis_rot([1,0,0],angle);pose={n:(r.T@R,r.T@(v-W))for n,(R,v)in a[angle].items()if n in sum(S.groups[s].values(),[])};ids,ii=S.full[s];base=skin_subset(m,ids,pose)[ii];vid=S.vid[s,'index'];v0=skin_subset(m,vid,pose);gd=point_surface_dist(v0,face);front=v0[:,0]-pad[0]-hx;rank=np.argsort(gd+10*np.maximum(0,-front))[:3];initial=v0[rank];print(s,angle,'rest gap',gd[rank],front[rank],flush=True)
   row=dict(angle=angle,rest_contact_gap=gd[rank].tolist(),rest_front=front[rank].tolist(),samples=[]);qprev=np.zeros(4);fail=False
   for phase in(0,.25,.5,.75,1.):
    rr=axis_rot([0,0,1],sg*10.6*phase);tf=lambda t:(t-P)@rr.T+P;plate0=tf(plate);link0=tf(link);face0=tf(face);normal=rr@np.array([1,0,0]);target=tf(initial);goal=np.array([pad[0]+hx,pad[1],pad[2]])
    # Every index vertex near the finite paddle face must remain forward
    # of the plate; keep nearest measured material patch with the hinge arc.
    def residual(q):
     pp=digit_pose(S,pose,s,'index',q);v=skin_subset(m,vid,pp);u=(v-P)@rr+P;d=u-goal;proximity=np.sqrt(np.maximum(0,abs(d[:,1])-hy)**2+np.maximum(0,abs(d[:,2])-hz)**2);sep=np.maximum(0,.015-d[:,0])*np.exp(-(proximity/.13)**2)
     return np.r_[12*sep,2*(v[rank]-target).ravel(),.013*q,.01*(q-qprev)]
    q=np.zeros(4) if phase==0 else least_squares(residual,qprev,bounds=([-15,-28,-35,-30],[15,28,35,30]),max_nfev=45).x;qprev=q;pp=digit_pose(S,pose,s,'index',q);v=skin_subset(m,ids,pp)[ii];stats=S.stats(pp,s);vg=skin_subset(m,vid,pp);dg=point_surface_dist(vg,face0);ds=(vg-tf(goal))@normal;contact=int(sum((dg<=.3)&(ds>=0)));gap=float(min(dg[ds>=0],default=99.));pair=TriangleHash(bracket,2.).intersection_pairs(link0);bp=link0[pair[:,0]] if len(pair)else np.empty((0,3,3));# count only contact whose all triangle vertices remain within fixed pin radius
    far=int(sum(np.linalg.norm(bp-P,axis=-1).min(1)>.40)) if len(pair)else 0
    counts=dict(plate_wheel=len(S.hash.intersection_pairs(plate0)),link_wheel=len(S.hash.intersection_pairs(link0)),plate_hand=len(TriangleHash(plate0,2.).intersection_pairs(v)),link_hand=len(TriangleHash(link0,2.).intersection_pairs(v)),bracket_hand=len(TriangleHash(bracket,2.).intersection_pairs(v)),wheel_hand=stats['wheel_crossings'],hand_self=sum(t['triangle_pairs']for t in stats['self'].values()),mount_nonpin=far)
    wheel_pairs=S.hash.intersection_pairs(v);z0=dict(phase=phase,angles=q.tolist(),counts=counts,contact=contact,gap=gap,bracket_link_pairs=len(pair),wheel_skin_hit_ids=np.unique(wheel_pairs[:,1]).tolist() if len(wheel_pairs) else [],wheel_hit_source_loft_pairs=int(sum(wheel_pairs[:,1]<256)) if len(wheel_pairs) else 0,wheel_hit_bounds=[wheel[wheel_pairs[:,1]].min((0,1)).tolist(),wheel[wheel_pairs[:,1]].max((0,1)).tolist()] if len(wheel_pairs) else [],remaining_groups={k:stats['contacts'][k]['min_gap_cm']for k in('palm','little','middle','ring','thumb')});row['samples'].append(z0);print(s,angle,phase,counts,'contact',contact,gap,flush=True)
    if any(counts.values())or (phase==1 and not contact):fail=True;break
   rows.append(row)
   if fail:break
  out[s]=dict(rows=rows,bracket_wheel_anchor_pairs=len(S.hash.intersection_pairs(bracket)),pivot=P.tolist(),pad=pad.tolist(),elbow=elbow.tolist())
 (p/'formula-ax26-rear-cover-paddle-screen.json').write_text(json.dumps(dict(results=out,rear_original_halfwidth=10.14,rear_candidate_halfwidth=6.2,rear_changed_vertices=int(np.sum(np.linalg.norm(rear-raw[:256],axis=-1)>1e-4)),limitations='Visual candidate compact rear enclosure only, not replicated OEM dimensions. Legacy original fixed pivot rods retained in wheel. Bracket fixed intended anchor. No actual native part or runtime change.'),indent=2))
if __name__=='__main__':main()