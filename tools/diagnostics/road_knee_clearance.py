"""Diagnose exact loaded V17 leg collision and test bounded knee-plane rotation.
Requires actual UE pose_bone transforms and wheel quaternion. Hip/ankle/boot
pose is fixed; lengths stay at actual 43.5/43.0. No vehicle geometry changes.
RFIT pedal mesh neutral is translated for current Civic -8cm source adjustment;
animated pedal travel is not proven unless actual control geometry is supplied.
"""
from road_exact_glove_fit import *

def quat(a):
 x,y,z,w=unit(np.array(a));return np.array([[1-2*(y*y+z*z),2*(x*y-z*w),2*(x*z+y*w)],[2*(x*y+z*w),1-2*(x*x+z*z),2*(y*z-x*w)],[2*(x*z-y*w),2*(y*z+x*w),1-2*(x*x+y*y)]])

def parse_pose(log,rest):
    vpat=r'X=('+NUM+r') Y=('+NUM+r') Z=('+NUM+r')';qpat=vpat+r' W=('+NUM+r')';Q=quat(list(map(float,re.search('wheel_rotation='+qpat,log).groups())));poses={};errors=[]
    for match in re.finditer(r'(?:pose|arm)_bone_(\w+)_refP='+vpat+r' refQ='+qpat+r' actP='+vpat+r' actQ='+qpat,log):
        n=match[1];v=np.array(list(map(float,match.groups()[1:])));rp=v[:3];rq=quat(v[3:7]);ap=v[7:10];aq=quat(v[10:14]);
        if n not in rest:continue
        errors.append(float(np.linalg.norm(rp-rest[n])));poses[n]=(aq@rq.T,ap)
    if not poses:raise ValueError('no actual UE pose bone transforms')
    return Q,poses,max(errors)

def setup(m,rest,parts,f,log,side):
    Q,pose,err=parse_pose(log,rest);id=f['family'];leg=[n+'_'+side for n in ('thigh','shin','foot')];opposite='L' if side=='R' else 'R'
    if not all(k in pose for k in leg):raise ValueError('missing actual thigh/shin/foot transforms')
    if err>.01:raise ValueError('UE and GLB rest mismatch')
    names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];fully=np.sum(np.isin(names[m.joints],list(pose))*m.weights,axis=1)>.99999;mask=np.all(fully[m.triangles],axis=1)&np.any(np.isin(dom[m.triangles],leg),axis=1);tri=m.triangles[mask];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3)
    oth=m.triangles[np.all(fully[m.triangles],axis=1)&np.all(np.isin(dom[m.triangles],[n+'_'+opposite for n in ('thigh','shin','foot')]),axis=1)];oi,oj=np.unique(oth,return_inverse=True);other=skin_subset(m,oi,pose)[oj.reshape(-1,3)]
    wheel_local=(parts[7]-f['wheel'])@rot_y(14.);wheel=wheel_local@Q.T+f['wheel'];hard=merged(parts,(1,2,3));seat0=parts[4];seat1=parts[5]
    if id==0:
        tr=np.array([12.,0.,0.]);seat0=seat0+tr;seat1=transform(seat1,rot_y(-25),np.array([-48.,-37.,38.3]),tr)
    elif id==1:
        tr=np.array([12.,0.,0.]);seat0=seat0+tr;seat1=transform(seat1,rot_y(-20),np.array([-49.4565,-37,38.1621]),tr)
    # Civic current candidate seat is original. Both exact seat surfaces are
    # compared to before, rather than treating intentional buttock support as a failure.
    pedal=merged(parts,(9,10,11))+(np.array([-8.,0.,0.]) if id==7 else 0.)
    geo={'wheel':wheel,'hard':hard,'seat_cushion':seat0,'seat_back':seat1,'pedal_neutral':pedal,'other_leg':other};hashes={k:TriangleHash(v,cell=2.5 if k in ('wheel','pedal_neutral','other_leg') else 5.) for k,v in geo.items() if len(v)}
    return pose,leg,ids,ix,geo,hashes,err,len(tri)

def run_case(m,rest,parts,f,log,side,angles=None):
    pose,leg,ids,ix,geo,hh,err,ntri=setup(m,rest,parts,f,log,side);a,b,c=leg;hip,knee,ankle=[pose[n][1] for n in leg];span=unit(ankle-hip)
    lengths=[float(np.linalg.norm(knee-hip)),float(np.linalg.norm(ankle-knee))];angle0=angle(hip-knee,ankle-knee)
    if max(abs(lengths[0]-43.5),abs(lengths[1]-43.))>.05:raise ValueError('unexpected actual leg lengths')
    def evaluate(ps,aa):
        v=skin_subset(m,ids,ps);t=v[ix];counts={k:int(len(g.intersection_pairs(t))) for k,g in hh.items()};return dict(theta_deg=aa,counts=counts),t
    baseline,old=evaluate(pose,0.);base_detail={k:pair_detail(v,old) for k,v in geo.items() if len(v) and baseline['counts'].get(k,0)}
    # Reproduction must exist before considering a change; if not, report no
    # remedy rather than tuning a mismatched mesh/pose approximation.
    if baseline['counts'].get('wheel',0)==0:return dict(family=NAMES[f['family']],side=side,status='actual wheel collision not reproduced',reference_max_delta_cm=err,triangles=ntri,lengths_cm=lengths,knee_angle_deg=angle0,baseline=baseline,baseline_detail=base_detail)
    candidates=[]
    for aa in (angles if angles is not None else (-45,-35,-25,-20,-15,-10,-5,0,5,10,15,20,25,35,45)):
        # Rotate knee about exact hip-to-ankle span; hip/ankle/foot transforms
        # unchanged. Actual source Aim uses reference segment direction to
        # desired direction and retains reference twist, no stretching.
        k=hip+axis_rot(span,aa)@(knee-hip);ps=dict(pose)
        if aa!=0:
            ps[a]=(align(rest[b]-rest[a],k-hip),hip);ps[b]=(align(rest[c]-rest[b],ankle-k),k)
        rec,t=evaluate(ps,aa);rec['knee_cm']=k.tolist();rec['knee_delta_cm']=(k-knee).tolist();rec['knee_angle_deg']=angle(hip-k,ankle-k);rec['pole_world']=unit(k-hip-span*np.dot(k-hip,span)).tolist()
        # Wheel must hit zero; hard and non-contact geometry must not increase.
        # Seat/pedal neutral crossing counts are conservative contact diagnostics.
        rec['candidate_no_new_hard']=rec['counts'].get('wheel',0)==0 and all(rec['counts'].get(x,0)<=baseline['counts'].get(x,0) for x in ('hard','seat_cushion','seat_back','pedal_neutral','other_leg'))
        candidates.append((rec,t))
    candidates.sort(key=lambda rt:(not rt[0]['candidate_no_new_hard'],rt[0]['counts'].get('wheel',0),rt[0]['counts'].get('hard',0),abs(rt[0]['theta_deg'])))
    top=[]
    for r,t in candidates[:4]:
        r['pair_detail']={k:pair_detail(v,t) for k,v in geo.items() if len(v) and r['counts'].get(k,0)};top.append(r)
    return dict(family=NAMES[f['family']],side=side,status='candidate only',reference_max_delta_cm=err,triangles=ntri,lengths_cm=lengths,knee_angle_deg=angle0,hip_cm=hip.tolist(),baseline_knee_cm=knee.tolist(),ankle_cm=ankle.tolist(),baseline=baseline,baseline_detail=base_detail,candidates=top,all_counts=[r for r,_ in candidates])

def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--case',nargs=3,action='append',required=True,metavar=('FAMILY','SIDE','LOG'));ap.add_argument('--out',type=Path,required=True);ap.add_argument('--angles',type=float,nargs='+');a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wpath=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);rest=m.rest;fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');results=[]
    for id,side,log in a.case:
        i=int(id);_,parts=load_export(wpath/f'cockpit.txt.fit-export.{i:02}.bin');r=run_case(m,rest,parts,fits[i],Path(log).read_text(),side,a.angles);r['log']=log;results.append(r);print(NAMES[i],side,r['status'],'baseline',r['baseline'],'best',r.get('candidates',[])[:1],flush=True)
    with a.out.open('x',encoding='utf-8') as w:json.dump(dict(results=results,limitations='exact loaded leg bones and RFIT wheel/trim/shell. Seat is source rigid v2 transform. Pedal geometry neutral, not actual travel. No actual motion/visual approval; seat counts approximate contact, not signed depth.'),w,indent=2)
if __name__=='__main__':main()
