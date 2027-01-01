"""AX26 temporal index departure around the physical grip rod.
Use cylindrical conservative clearance for optimizer; exact native triangles
are final gate. Fixed rear cover & lever from prior proof. No runtime changes.
"""
from formula_ax26_native_paddle_exact_audit import *
from road_final_contact_constraints import digit_pose
from scipy.optimize import least_squares
import time
def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');a=samples_from(p/'formula-ax26-turn33-pose-samples.json');W=np.array([44,0,56.8]);Q=rot_y(-9.);geom.PARTS.update(paddle_R=12,paddle_L=13);_,parts=load_export(p/'runtime-formula-paddle-native/formula-paddle-fit-export.22.bin');raw=(parts[7]-W)@Q;rear=raw[:256].copy();x=rear[:,:,0];f=np.clip((x-1.32)/(2.92-1.32),0,1);rear[:,:,1]*=1-f*(1-6.2/10.14);wheel=np.concatenate([rear,raw[256:]]);S=Solver(m,wheel);out={};start=time.monotonic();hard=TriangleHash(parts[1],5.)
 for s,sg in [('R',-1),('L',1)]:
  P=np.array([3.6,sg*6.4,2.09]);pad=np.array([1.10,sg*12.,3.05]);elbow=np.array([3.8,sg*11.65,4.1]);hx=.11;hy=.48;hz=.48
  plate=loft([(pad[0]-hx,.9*hy,pad[2]-.9*hz,pad[2]+.9*hz,pad[1]),(pad[0],hy,pad[2]-hz,pad[2]+hz,pad[1]),(pad[0]+hx,.9*hy,pad[2]-.9*hz,pad[2]+.9*hz,pad[1])],.45,14);face=plate[np.all(abs(plate[:,:,0]-(pad[0]+hx))<1e-6,axis=1)];link=np.concatenate([rod(P,elbow,.20,12,1.),rod(elbow,pad+np.array([0,-sg*.36,0]),.20,12,1.)]);bracket=rod([2.75,sg*5.6,2.09],P,.29,12,1.);rows=[]
  for angle in(0,-33,33):
   if time.monotonic()-start>95:break
   r=Q@axis_rot([1,0,0],angle);pose={n:(r.T@R,r.T@(v-W))for n,(R,v)in a[angle].items()if n in sum(S.groups[s].values(),[])};ids,ii=S.full[s];vid=S.vid[s,'index'];v0=skin_subset(m,vid,pose);gd=point_surface_dist(v0,face);front=v0[:,0]-pad[0]-hx;rank=np.argsort(gd+10*np.maximum(0,-front))[:3];initial=v0[rank];goal=np.array([pad[0]+hx,pad[1],pad[2]])
   # Real grip rod along z -6..5, center (0,14*S), radius1.72cm source.
   # Require increasing outward clearance during departure, then contact arc.
   rad=lambda v:np.linalg.norm(v[:,:2]-np.array([0,sg*14.]),axis=1)
   baseRad=rad(v0);baseZ=v0[:,2];active=(baseZ<5.2)&(baseZ>-6.2)
   # Never demand original approved contact pad move outward before opening;
   # exact wheel intersections always checked. Radius threshold is conservative
   # but respects original triangle faceting near the contact surface.
   lim=np.minimum(baseRad,1.735);lim=np.where(active,lim,0.)
   row=dict(angle=angle,stages=[]);qprev=np.zeros(4);failed=False
   stages=[('rest',0.,0.),('open',0.,.35),('precontact',0.,.15)]+[('pull',u,0.)for u in(.25,.5,.75,1.)]
   for label,phase,withdraw in stages:
    rr=axis_rot([0,0,1],sg*2.0*phase);tf=lambda t:(t-P)@rr.T+P;plate0=tf(plate);link0=tf(link);face0=tf(face);normal=rr@np.array([1,0,0]);target=tf(initial);target[:,1]-=sg*withdraw
    # Open toward center of wheel, away from the vertical handhold; use
    # measured skin radial separation over *all* index vertices in z span.
    # Then return on physical forward face and follow paddle. No palm/wrist
    # movement, no changed anatomy or pressure invisible channel.
    def residual(q):
     pp=digit_pose(S,pose,s,'index',q);v=skin_subset(m,vid,pp);u=(v-P)@rr+P;d=u-goal;proximity=np.sqrt(np.maximum(0,abs(d[:,1])-hy)**2+np.maximum(0,abs(d[:,2])-hz)**2);sep=np.maximum(0,.015-d[:,0])*np.exp(-(proximity/.13)**2);clear=np.maximum(0,lim-rad(v));return np.r_[15*sep,30*clear,2*(v[rank]-target).ravel(),.012*q,.01*(q-qprev)]
    q=np.zeros(4) if label=='rest' else least_squares(residual,qprev,bounds=([-15,-28,-35,-30],[15,28,35,30]),max_nfev=60).x
    # Check 4 intermediate exact skin/lever phases between each solution.
    prevphase=row['stages'][-1]['phase']if row['stages']else phase
    samples=[]
    for t in ([1.]if label=='rest'else(.25,.5,.75,1.)):
     a0=(1-t)*prevphase+t*phase;rt=axis_rot([0,0,1],sg*2.0*a0);t0=lambda v:(v-P)@rt.T+P;pl=t0(plate);li=t0(link);fa=t0(face);n=rt@np.array([1,0,0]);qq=(1-t)*qprev+t*q;pp=digit_pose(S,pose,s,'index',qq);v=skin_subset(m,ids,pp)[ii];stats=S.stats(pp,s);vg=skin_subset(m,vid,pp);dg=point_surface_dist(vg,fa);ds=(vg-t0(goal))@n;ct=int(sum((dg<=.3)&(ds>=0)));gap=float(min(dg[ds>=0],default=99.));pairs=S.hash.intersection_pairs(v);fullpose=dict(a[angle]);fullpose.update({k:(r@R,W+r@x) for k,(R,x) in pp.items()});body=deform_skin(m,fullpose)[m.triangles];controls=(np.concatenate([pl,li,bracket])@r.T+W);mask=np.all(body.max(1)>=controls.min((0,1))-.01,axis=1)&np.all(body.min(1)<=controls.max((0,1))+.01,axis=1);full_control_skin=len(TriangleHash(controls,2.).intersection_pairs(body[mask]));control_hard=len(hard.intersection_pairs(controls));counts=dict(full_control_skin=full_control_skin,control_hard=control_hard,plate_wheel=len(S.hash.intersection_pairs(pl)),link_wheel=len(S.hash.intersection_pairs(li)),plate_hand=len(TriangleHash(pl,2.).intersection_pairs(v)),link_hand=len(TriangleHash(li,2.).intersection_pairs(v)),bracket_hand=len(TriangleHash(bracket,2.).intersection_pairs(v)),wheel_hand=stats['wheel_crossings'],hand_self=sum(i['triangle_pairs']for i in stats['self'].values()));res=dict(t=t,phase=a0,counts=counts,contact=ct,gap=gap,remaining_groups={k:stats['contacts'][k]['min_gap_cm']for k in('palm','little','middle','ring','thumb')},wheel_face_ids=np.unique(pairs[:,1]).tolist() if len(pairs)else[]);samples.append(res)
     if any(counts.values())or any(v>.3 for v in res['remaining_groups'].values()):failed=True;break
    row['stages'].append(dict(label=label,phase=phase,withdraw=withdraw,angles=q.tolist(),samples=samples));qprev=q;print(s,angle,label,phase,samples[-1],flush=True)
    if failed or (label=='pull' and not samples[-1]['contact']):failed=True;break
   row['passed']=not failed;rows.append(row)
   if failed:break
  out[s]=rows
 (p/'formula-ax26-short-stroke-paddle-screen.json').write_text(json.dumps(dict(results=out,stroke_deg=2.,contact_travel_mm=float(10*2*np.linalg.norm(np.array([1.1-3.6,12.-6.4]))*np.sin(np.radians(1.))),reference='RaceGrade RG SPEC0051 p1, adjustable stop and example 0.5mm electrical, .75mm mechanical at switch; 2-inch paddle. Not an F1 OEM measured angle.',limitations='Short modeled Hall switch arc preserving candidate rear cover, tab and mount, actual 0/±33 steering, exact temporal intermediate skin and hard control samples; reverse path only if uninterrupted forward pass. No UE/source change.'),indent=2))
if __name__=='__main__':main()