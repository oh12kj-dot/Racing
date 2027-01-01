"""AX26 contact-patch constrained narrow finger lever.
A separate thin rear-wheel index tab (as opposed to old broad paddle) uses
the same authored hinge and travel. Press constraint concerns all skin inside
the plate's cross section, not a single fingertip vertex.
"""
from formula_ax26_adult_candidate import loft,rod
from formula_ax26_turn33_interpolation import *
from road_rim_batch_fit import Solver
from road_final_contact_constraints import digit_pose
from scipy.optimize import least_squares
import time

def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');sample=samples_from(p/'formula-ax26-turn33-pose-samples.json');W=np.array([44,0,56.8]);Q=rot_y(-9);_,parts=load_export(p/'runtime-formula-turn-corridor-native-v2/formula-turn-candidate-fit-export.22.bin');wheel=(parts[7]-W)@Q;S=Solver(m,wheel);out={};start=time.monotonic()
 # Thin finger tab near the actual index distal phalanx, fixed source axis.
 # Screen a single geometry, x/y/z in pivot-local cm.
 x=1.6;y=4.;z=.9;hy=.64;hz=.55;hx=.13
 for s,sg in [('R',-1),('L',1)]:
  P=np.array([2.5,sg*7.,2.09]);tab=loft([(x-hx,.9*hy,z-.9*hz,z+.9*hz,sg*y),(x,hy,z-hz,z+hz,sg*y),(x+hx,.9*hy,z-.9*hz,z+.9*hz,sg*y)],.45,14)
  # Narrow bent connecting stalk stays integral to the pivot. Offset rises
  # on the rear side of wheel; no dynamic distal translation.
  link=np.concatenate([rod([0,0,0],[x,sg*.7,z],.23,12,1.),rod([x,sg*.7,z],[x,sg*(y-hy),z],.23,12,1.)])
  baseMesh=np.concatenate([tab,link]);ids,ix=S.full[s];rows=[]
  for angle in (0,-33,33):
   if time.monotonic()-start>95:break
   r=Q@axis_rot([1,0,0],angle);pose={n:(r.T@R,r.T@(v-W))for n,(R,v)in sample[angle].items()if n in sum(S.groups[s].values(),[])};v0=skin_subset(m,ids,pose);indexids=S.vid[s,'index'];sv=skin_subset(m,indexids,pose);row=dict(angle=angle,rest_tab_hand=len(TriangleHash(tab+P,2.).intersection_pairs(v0[ix])),rest_tab_wheel=len(S.hash.intersection_pairs(tab+P)),rest_link_hand=len(TriangleHash(link+P,2.).intersection_pairs(v0[ix])),rest_link_wheel=len(S.hash.intersection_pairs(link+P)))
   # Solve forward-facing plane contact patch at full press. All index
   # vertices inside a slightly inflated rectangle must lie in front of
   # pressing plate, and multiple nearby distal skin vertices must contact.
   rot=axis_rot([0.,0.,1.],sg*10.6);bf=baseMesh@rot.T+P;face=tab[np.all(abs(tab[:,:,0]-(x+hx))<1e-6,axis=1)];goal=np.array([x+hx,sg*y,z]);local=(sv-P)@rot;norm=np.linalg.norm(local-goal,axis=1);take=np.argsort(norm)[:5]
   def calculate(q):
    pp=digit_pose(S,pose,s,'index',q);v=skin_subset(m,indexids,pp);u=(v-P)@rot;return pp,u
   def resid(q):
    _,u=calculate(q);d=u-goal;ym=np.maximum(0,abs(d[:,1])-hy*.96);zm=np.maximum(0,abs(d[:,2])-hz*.96);proximity=np.sqrt(ym*ym+zm*zm);inside=np.exp(-((proximity/.16)**2));sep=np.maximum(0,.025-d[:,0])*inside
    # Approach without penetrating plane. Keep the five nearest index
    # skin vertices within a plausible face patch, not one arbitrarily.
    return np.r_[12*sep,1.8*(d[take,0]-.12),2*np.maximum(0,abs(d[take,1])-hy*.8),2*np.maximum(0,abs(d[take,2])-hz*.8),.015*q]
   fit=least_squares(resid,np.zeros(4),bounds=([-15,-28,-35,-30],[15,28,35,30]),max_nfev=50)
   row['angles_deg']=fit.x.tolist();tests=[]
   for phase in (0,.25,.5,.75,1.):
    # Independently evaluate full skin during opening/closing, not only
    # endpoint; no release pass unless reverse same path is proven.
    rot=axis_rot([0,0,1],sg*10.6*phase);tabworld=tab@rot.T+P;linkworld=link@rot.T+P;pp=digit_pose(S,pose,s,'index',fit.x*phase);v=skin_subset(m,ids,pp);mesh=v[ix];stats=S.stats(pp,s);faceworld=face@rot.T+P;vg=skin_subset(m,indexids,pp);dg=point_surface_dist(vg,faceworld);dl=(vg-P)@rot-goal;cnt=int(sum((dg<=.3)&(dl[:,0]>=0)))
    tests.append(dict(phase=phase,tab_hand=len(TriangleHash(tabworld,2.).intersection_pairs(mesh)),link_hand=len(TriangleHash(linkworld,2.).intersection_pairs(mesh)),tab_wheel=len(S.hash.intersection_pairs(tabworld)),link_wheel=len(S.hash.intersection_pairs(linkworld)),hand_wheel=stats['wheel_crossings'],self=sum(x['triangle_pairs']for x in stats['self'].values()),remaining_groups={k:stats['contacts'][k]['min_gap_cm']for k in ('palm','little','middle','ring','thumb')},forward_contact_vertices=cnt,forward_gap=float(min(dg[dl[:,0]>=0],default=99.))))
   row['samples']=tests;rows.append(row);print(s,angle,'rest',row['rest_tab_hand'],row['rest_tab_wheel'],row['rest_link_hand'],row['rest_link_wheel'],'end',tests[-1],flush=True)
   if any(k['tab_hand'] or k['link_hand']or k['tab_wheel']or k['hand_wheel']or k['self']for k in tests):break
  out[s]=rows
 (p/'formula-ax26-narrow-paddle-patch-screen.json').write_text(json.dumps(dict(results=out,geometry=dict(pivot=[2.5,7,2.09],plate_offset=[x,y,z],plate_half_extents=[hx,hy,hz],rod_radius=.23),limitations='Source RFIT wheel+V17 skin, mechanically connected proposed plate and two-segment link; no live blade export, exact source mounting overlap classification incomplete. Fail at first gate; remaining angles unproven.'),indent=2))
if __name__=='__main__':main()