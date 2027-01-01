"""Neutral F1 thumb rest on measured inner/front upper grip, chosen by
actual button accessibility instead of nearest rubber alone. Two waypoint
motion lifts off the grip before moving onto the real button-side rest.
Keep ring/index and wrist unchanged. Then test near-button reach."""
from pathlib import Path
s=Path(__file__).with_name('check_thumb_upper_button_reach.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('out={}')])
from anatomical_hand_grip_gate import anatomical_pad_metrics
B0=wheel[A['wheel_groups']=='front_button_00'];cap=(B0.min((0,1))+B0.max((0,1)))*.5;cap[0]=B0.min((0,1))[0]
n=np.cross(rubber[:,1]-rubber[:,0],rubber[:,2]-rubber[:,0]);n/=np.maximum(np.linalg.norm(n,axis=1,keepdims=True),1e-15);c=rubber.mean(1)
# Select the driver-facing inboard thumb-side part of actual grip below
# the upper button. No changed grip dimensions and no new hardware.
mask=(n[:,0]<-.3)&(c[:,1]>-12.5)&(c[:,2]<cap[2]-.4)
restpoint,grip_button_gap=nearest_surface(cap,rubber[mask]);restgoal=restpoint-np.array([.10,0.,0.])
print('actual inner front grip rest',restgoal.tolist(),'to cap mm',grip_button_gap*10,flush=True)
# Solve each actual target from a previously verified pose. A direct thumb
# path is not assumed safe. Exact checks at sampled poses, not time proof.
def solve(prev,goal,ndir):
    def resid(x):
        Y=thumb_pose(x);return np.r_[(Y[pad]-goal)*9.,(normal(Y)-ndir)*1.2,(x-prev)*.012]
    return least_squares(resid,prev,bounds=(lo,hi),x_scale=np.full(5,10.),max_nfev=35,ftol=2e-4,xtol=2e-4).x
def geom(Y):
    T=Y[f];pairs=wh.intersection_pairs(T);ps=[(i,k)for i,k in TriangleHash(T,1.).intersection_pairs(T)if i<k and not np.intersect1d(f[i],f[k]).size];pads=anatomical_pad_metrics(Y,f,rubber,padids)
    return {'wheel_pairs':len(pairs),'self_pairs':len(ps),'wheel_groups':dict(Counter(str(A['wheel_groups'][k])for i,k in pairs)),'self_groups':dict(Counter('/'.join(sorted([face_labels[i],face_labels[k]]))for i,k in ps)),'pads':pads}
def step(prev,nxt,label):
    last=prev.copy();rows=[]
    for k in range(1,11):
        x=prev+(nxt-prev)*k/10;Y=thumb_pose(x);m=geom(Y);rows.append({'fraction':k/10,'angles_deg':x.tolist(),'pad_cm':Y[pad].tolist(),'exact':m})
        if m['wheel_pairs'] or m['self_pairs']:break
        last=x
    passed=bool(np.max(abs(last-nxt))<1e-6);print(label,'complete',passed,'last',rows[-1]['exact']['wheel_groups'],rows[-1]['exact']['self_groups'],flush=True)
    return last,rows,passed
# Driver-facing lift point along negative wheel X (away from carbon and
# rubber). Lift from present surface, then slide, then settle at inner rest.
lift_x=min(float(V0[pad,0]),float(cap[0]))-.55
waypoints=[np.array([lift_x,V0[pad,1],V0[pad,2]]),np.array([lift_x,restgoal[1],restgoal[2]]),restgoal]
cur=x0.copy();history=[];complete=True
for i,goal in enumerate(waypoints):
    des=solve(cur,goal,np.array([1.,0.,0.]))
    cur,rows,ok=step(cur,des,'rest waypoint '+str(i))
    history.append({'goal_cm':goal.tolist(),'rows':rows,'complete':ok})
    if not ok:complete=False;break
Y=thumb_pose(cur);restmetric=geom(Y);restgap=float(np.linalg.norm(Y[pad]-restgoal));restpass=bool(complete and restgap<=.3 and not restmetric['wheel_pairs'] and not restmetric['self_pairs'] and restmetric['pads']['thumb']['rubber_gap_cm']<=.3)
out={'source':'Mercedes official team engineer explains priority top buttons within thumb reach; actual inner/front upper rubber and actual measured button cap.','old_rest_pad_cm':V0[pad].tolist(),'rest_target_cm':restgoal.tolist(),'rest_pad_cm':Y[pad].tolist(),'rest_target_error_cm':restgap,'rest_path':history,'rest_exact':restmetric,'rest_angles_deg':cur.tolist(),'rest_pass':restpass}
if restpass:
    np.savez_compressed(t/'thumb-inner-rest-candidate.npz',vertices=Y,previous_vertices=V0,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
    # Lift from the inner rest, traverse above actual cap, settle outside.
    capgoal=cap-np.array([.08,0.,0.]);goals=[np.array([lift_x,Y[pad,1],Y[pad,2]]),np.array([lift_x,capgoal[1],capgoal[2]]),capgoal]
    bcur=cur.copy();bh=[];bpass=True
    for i,goal in enumerate(goals):
        nxt=solve(bcur,goal,np.array([1.,0.,0.]));bcur,rows,ok=step(bcur,nxt,'button waypoint '+str(i));bh.append({'goal_cm':goal.tolist(),'rows':rows,'complete':ok})
        if not ok:bpass=False;break
    bm=exact_reach(thumb_pose(bcur),B0);out['button_path']=bh;out['button_exact']=bm;out['button_reach_pass']=bool(bpass and bm['button_gap_cm']<=.15 and bm['normal_toward_button_dot']>0 and not bm['wheel_pairs'] and not bm['self_pairs'])
(t/'thumb-inner-rest-and-button-path.json').write_text(json.dumps(out,indent=2),encoding='utf8')
print('RESULT',json.dumps({k:v for k,v in out.items()if k not in ('rest_path','button_path')}),flush=True)
