"""Offline RFIT candidate screening. No mesh/seat/body scaling or simulation input.
The exact exported mesh is read-only. Results are proposals, not runtime fit passes:
neutral IK is simplified, contact depth, motion, control articulation require actual UE QA.
"""
from __future__ import annotations
import argparse, json, math, re
from pathlib import Path
import numpy as np
from road_v2_geometry import load_export, load_v15, deform_skin, TriangleHash

NAMES='Supra Z Mustang M2 Cayman R8 GT-R Civic GR86 ZR1 Camaro DB11 MC20 296GTB 765LT Revuelto Charger'.split()
RECLINE=[18.4,18.4,17.7,14.7,14.7,18.,16.6,13.8,15.1,19.6,17.7,23.1,21.2,21.2,21.2,21.2,15.8]
NUM=r'[-+]?(?:\d+\.?\d*|\.\d+)'
def vecs(s): return [np.array([float(v) for v in re.findall(NUM,x)]) for x in re.findall(r'\{([^{}]*?)\}',s) if re.fullmatch(r'\s*'+NUM+r'(?:\s*,\s*'+NUM+r'){2}\s*',x)]
def load_fits(p):
    txt=p.read_text(encoding='utf-8-sig').split('inline const FCarFit Fits[]={',1)[1].split('static_assert',1)[0]
    rows=re.findall(r'^\s*\{\{.*?(?=^\s*\{\{|\Z)',txt,re.M|re.S)
    ans=[]
    for i,row in enumerate(rows):
        a=row.split('EGearbox::',1); v=vecs(a[0]); assert len(v)==7,(i,len(v))
        radius=float(re.search(r'\},\s*('+NUM+r')\s*,\s*\{',a[0]).group(1))
        roof,fmin,ftop=[float(x) for x in re.findall(NUM,a[0].rsplit('}',1)[1])]
        pads=[np.array([float(x) for x in re.findall(NUM,pp)]) for pp in re.findall(r'Pad\(([^)]*)\)',a[1])]
        manual=a[1].startswith('Manual'); ans.append(dict(family=i,wheel=v[0],radius=radius,helmet=v[1],selector=v[3],seat_min=v[4],seat_max=v[5],H=v[6],roof=roof,floor_min=fmin,floor=ftop,manual=manual,pads=pads))
    assert len(ans)==17,len(ans);return ans

def rot_y(a):
    a=math.radians(a);c,s=math.cos(a),math.sin(a);return np.array([[c,0,s],[0,1,0],[-s,0,c]])
def unit(a):
    n=np.linalg.norm(a);return a/n if n>1e-9 else np.zeros(3)
def align(a,b):
    a,b=unit(a),unit(b); c=np.dot(a,b);v=np.cross(a,b)
    if c<-.999999:
        axis=unit(np.cross(a,np.eye(3)[np.argmin(abs(a))]));return 2*np.outer(axis,axis)-np.eye(3)
    x,y,z=v;k=np.array([[0,-z,y],[z,0,-x],[-y,x,0.]])
    return np.eye(3)+k+k@k/(1+c)
def chain(a,b,pole,L,M):
    d=np.linalg.norm(b-a)
    if not abs(L-M)+.02<d<L+M-.02:return None
    u=(b-a)/d; v=unit(pole-u*np.dot(pole,u)); f=(L*L-M*M+d*d)/(2*d)
    e=a+f*u+math.sqrt(max(0,L*L-f*f))*v
    angle=math.degrees(math.acos(np.clip(np.dot(unit(a-e),unit(b-e)),-1,1)))
    return e,angle

def axis_rot(axis,deg):
    x,y,z=unit(axis);a=math.radians(deg);c=math.cos(a);t=1-c;ss=math.sin(a)
    return np.array([[t*x*x+c,t*x*y-ss*z,t*x*z+ss*y],[t*x*y+ss*z,t*y*y+c,t*y*z-ss*x],[t*x*z-ss*y,t*y*z+ss*x,t*z*z+c]])
def angle(a,b):return math.degrees(math.acos(np.clip(np.dot(unit(a),unit(b)),-1,1)))
def signed_axis(axis,a,b):return math.degrees(math.atan2(np.dot(axis,np.cross(a,b)),np.dot(a,b)))
def bounded_chain(a,b,pole,L,M):
    d=np.linalg.norm(b-a);u=unit(b-a);d2=np.clip(d,abs(L-M)+.15,L+M-.15);root=b-u*d2
    j=chain(root,b,pole,L,M)
    if j is None:return None
    return root,j[0],j[1],float(np.linalg.norm(root-a))
def neutral_grip(f,rest,h,R,upperpos,side,sign):
    u,l,w=[n+'_'+side for n in ('upperarm','forearm','hand')];s=upperpos(u);cl='clavicle_'+side;clroot=upperpos(cl)
    refgrip=np.array([37.,sign*12.18,54.2281923]);m='finger_2_1_'+side
    refU=unit(rest[m]-rest[w]);refV=unit(rest['finger_3_1_'+side]-rest['finger_0_1_'+side]);refN=np.cross(refU,refV)*(-1 if sign>0 else 1)
    # UE FRotator(-14,0,0) is +14deg right-axis quaternion; direct
    # FQuat(RightVector, atan(.32)) is +17.745deg. Match source not Euler sign guess.
    wheelQ=rot_y(14.);station=axis_rot([1.,0.,0.],sign*(10. if f['family']==0 else 18. if f['family']==7 else 0.))
    delta=wheelQ@station@rot_y(-math.degrees(math.atan(.32)))
    rim=f['wheel']+wheelQ@station@np.array([0.,sign*f['radius'],0.]);axis=unit(wheelQ@station@np.array([0.,0.,1.]))
    project=lambda p:unit(p-axis*np.dot(p,axis))
    griproll=np.clip(signed_axis(axis,project(delta@unit(refgrip-rest[w])),project(unit(rim-s))),-35.,35.)
    delta=axis_rot(axis,griproll)@delta; centre=rim+delta@refN*(.42 if f['family']==0 else .13 if f['family']==7 else 0.)
    at=lambda n:centre+delta@(rest[n]-refgrip)
    across=delta@refV;u0=delta@refU;mid=at(m);best=None
    for pro in (0.,5.):
      sq=axis_rot(R@np.array([0.,0.,1.]),-sign*pro);shoulder=clroot+sq@(s-clroot)
      for pole in (-.45,-.20,.12):
        pv=np.array([-.42,sign*pole,-1.]); wrist=at(w);sol=bounded_chain(shoulder,wrist,pv,33.9,27.2)
        if sol is None:continue
        raw=math.degrees(math.atan2(np.dot(unit(wrist-sol[1]),np.cross(u0,across)),np.dot(unit(wrist-sol[1]),u0)))
        pal=np.clip(-.80*raw,-20.,20.);t0,t1,t2=[f'thumb_{i}_{side}' for i in (1,2,3)]
        reach=np.linalg.norm(rest[t0]-rest[t1])+np.linalg.norm(rest[t1]-rest[t2])-.03
        for _ in range(5):
            if np.linalg.norm(mid+axis_rot(across,pal)@(at(t0)-mid)-at(t2))<=reach:break
            pal*=.5
        pq=axis_rot(across,pal);wrist=mid+pq@(wrist-mid);sol=bounded_chain(shoulder,wrist,pv,33.9,27.2)
        if sol is None:continue
        root,e,el,err=sol;wa=angle(wrist-e,pq@u0)
        score=wa+100*err+max(0,el-145)*3+max(0,20-el)*3+abs(pole+.25)*4+pro*.6
        if best is None or score<best[0]:best=(score,root,e,wrist,el,wa,err,pq,sq)
    if best is None:return None
    _,root,e,wrist,el,wa,err,pq,sq=best
    # Runtime caps: root <=2cm, elbow15–150°, wrist<=60°. Desirable
    # natural limits are separately scored, not falsely rejected as impossible.
    if err>2. or not 15<=el<=150 or wa>60:return None
    ru=align(rest[l]-rest[u],e-root);rl=align(rest[w]-rest[l],wrist-e);along=unit(wrist-e)
    pp=lambda v:unit(v-along*np.dot(v,along));tw=np.clip(signed_axis(along,pp(rl@refV),pp(across)),-70.,70.)
    rl=axis_rot(along,tw)@rl;ha=unit(e-root);rn=ru@unit(np.cross(rest[l]-rest[u],rest[w]-rest[l]));en=unit(np.cross(e-root,wrist-e));roll=np.clip(signed_axis(ha,rn,en)-.45*tw,-45.,45.);ru=axis_rot(ha,roll)@ru
    poses={cl:(sq@R,clroot),u:(ru,root),l:(rl,e),w:(pq@delta,wrist)}
    for name in rest:
        if name.endswith('_'+side) and name.startswith(('finger_','thumb_')):poses[name]=(delta,at(name))
    return poses,el,wa,err

def merged(parts,ids):
    a=[parts[k] for k in ids if k in parts and len(parts[k])];return np.concatenate(a) if a else np.empty((0,3,3))
def hits(hash,x,y): return np.asarray(hash.vertical_hits(float(x),float(y)),dtype=float)
def upper(hash,x,y,lo):
    h=hits(hash,x,y);h=h[h>lo];return float(h[0]) if len(h) else None

def ankle_for(p,floor):
    # Fixed V15 boot cross-section from RoadHumanV2.cpp (cm, ankle-relative).
    hull=np.array([[-5.37842,3.19133],[-5.24605,-2.27960],[-5.16581,-3.77746],[-5.15473,-3.98427],[-5.13906,-4.27674],[-2.23090,-5.09017],[4.83874,-6.20264],[21.82228,-2.83238],[21.85906,-.519],[21.85382,-.42107],[21.72653,1.95508],[21.67851,2.85137],[18.82410,3.792],[4.14838,6.68410],[-2.76194,4.82270]])
    xyz=np.column_stack([hull[:,0],np.zeros(len(hull)),hull[:,1]])
    best=None
    for pitch in np.arange(-22.5,23,2.5):
        R=rot_y(-pitch); v=xyz@R.T; z=floor+.15-v[:,2].min();heel=z+v[xyz[:,0]<=10,2].min()-floor
        front=v[:,0].max(); toe=v[v[:,0]>=front-.25,2]+z; gap=max(0.,toe.min()-p[2],p[2]-toe.max())
        if heel>.8 or gap>max(p[5],5.4)+.3:continue
        score=gap+abs(pitch)*.025+heel*.25
        if best is None or score<best[0]:best=(score,np.array([p[0]-p[3]-.1-front,p[1],z]),R)
    return best

def transform(T,R,p,d): return (T-p)@R.T+p+d

def search(f,parts,model,top,control=None):
    if any(k not in parts or not len(parts[k]) for k in (1,2,3,4,5)):
        return dict(family=f['family'],name=NAMES[f['family']],status='missing RFIT parts',parts=list(parts))
    rest=dict(zip(model.names,model.rest_positions)); body=merged(parts,(1,2,3)); hard=TriangleHash(body,cell=5); seat=TriangleHash(parts[4],cell=5)
    # An exact source cushion support sampled at source pelvis XY. No arbitrary lowering.
    b=f['H']; hs=hits(seat,b[0],b[1]); hs=hs[(hs>=f['seat_min'][2]-1)&(hs<=f['seat_max'][2]+1)]
    support=float(hs.max()) if len(hs) else float(b[2]-10.35); support_measured=bool(len(hs)); max_lower=max(0.,float(parts[4][:,:,2].min()-f['floor']))
    # Additional conservative local floor check: sample beneath the transformed bottom.
    # Source floor upper bound remains mandatory even if no ray hits nearby.
    pads=f['pads']; feet=[]
    if f['family']<3:
        # These are the newly authored explicit v2 pedal sets (RoadCarGrid.cpp
        # 825–827), not the absent legacy pads. Require exported parts below.
        pads=[np.array([52.,-48.+k*11.,26. if k==2 else 31.,.82,2.55 if k==2 else 3.05,5.4 if k==2 else 3.1]) for k in range(3)]
        if not f['manual']:pads=pads[1:]
    elif f['family'] in (7,8):
        pads=[q.copy() for q in pads]
        for k,q in enumerate(pads):q[2]=25.1 if k==2 else 29.36;q[5]=5.76 if k==2 else 3.38
    for k in (9,10,11):
        if k in parts and len(parts[k]):
            lo=parts[k].min(axis=(0,1)); hi=parts[k].max(axis=(0,1)); feet.append((k,np.r_[(lo+hi)/2,(hi-lo)/2]))
    # Whole exported moving pedal assembly may include pivot/support; source pad
    # target preferred, RFIT box serves as sanity evidence. Missing source pad is
    # never invented; any missing manual/control is unproven and explicitly marked.
    foot_targets=[]
    if len(pads)>=3 and f['manual']: foot_targets=[pads[0] if 9 in parts else None,pads[2] if 11 in parts else None]
    elif len(pads)>=2:
        dead=pads[2] if len(pads)>2 and f['family'] in (5,6) else np.array([f['wheel'][0]+42,f['wheel'][1]-12,f['floor']+9.,-.1,0.,5.4])
        foot_targets=[dead,pads[1] if 11 in parts else None]
    else:foot_targets=[None,None]
    # At neutral clutch off the visual left foot parks 2.5cm back, 3cm low.
    if foot_targets[0] is not None:
        foot_targets[0]=foot_targets[0].copy();foot_targets[0][0]-=2.5;foot_targets[0][2]-=3.
    foot_poses=[ankle_for(p,f['floor']) if p is not None else None for p in foot_targets]
    reasons={}; shortlist=[]; head=rest['head']; crown_off=np.array([-5.7244,0,27.272])
    # Sample the actual helmet mesh, not an assumed spherical silhouette.
    # Highest point of each 6-cm XY bin among head-dominated vertices.
    hi=model.names.index('head'); mask=(model.joints==hi)*model.weights
    hv=model.vertices[(mask.sum(axis=1)>.95)&(model.vertices[:,2]>head[2]+7)]-head
    hb={}
    for v in hv:
        k=tuple(np.floor(v[:2]/6).astype(int))
        if k not in hb or v[2]>hb[k][2]:hb[k]=v
    offsets=np.array(list(hb.values())) if hb else np.array([crown_off])
    # Use bottom-most seatback central vertices for a physical hinge estimate.
    bp=parts[5].reshape(-1,3); bottom=bp[bp[:,2]<bp[:,2].min()+2.]
    base=np.array([float(np.median(bottom[:,0])),b[1],float(np.median(bottom[:,2]))])
    def reject(r):reasons[r]=reasons.get(r,0)+1
    candidates=[(np.array([b[0]+dx,b[1],support+10.35+dz]),np.array([float(dx),0.,dz]),tilt,False) for dx in range(-12,13,4) for dz in sorted(set([0.,-max_lower]+[-x for x in range(2,11,2) if x<=max_lower])) for tilt in range(0,36,5)]
    if control is not None:candidates.append((np.array(control['pelvis_cm']),np.array([8.,0.,0.]),control['recline_deg'],True))
    control_result=None
    for h,tr,tilt,is_control in candidates:
        dx,dz=tr[0],tr[2]
        # Actual body source already has ~20deg lumbar lean. Additional rotation
        # is runtime's tilt, seat back is adjusted by SAME added tilt, not a guess
        # that either original art or adult skeleton has zero recline.
        R=rot_y(-tilt); pivot=R@rest['spine_lower']; upperpos=lambda n: h+pivot+R@(rest[n]-rest['spine_lower'])
        hn=upperpos('neck')+rest['head']-rest['neck']; crown=hn+crown_off
        gaps=[];missing=0
        for v in offsets+hn:
            x,y,z=v;rh=upper(hard,x,y,hn[2]+3.)
            if rh is None:missing+=1;continue
            gaps.append(rh-z)
        roofgap=min(gaps) if gaps else None
        if is_control:control_result=dict(input=control,actual_surface_ray_count=len(gaps),roof_ray_missing_count=missing,roof_probe_min_gap_cm=roofgap)
        if roofgap is not None and roofgap<.3:
            reject('roof_surface_intrusion_candidate')
            if not is_control:continue
        if missing:reject('roof_rays_missing_candidate_not_proven')
        poses={};
        for name in ('pelvis','spine_lower','spine_upper','chest','clavicle_L','clavicle_R','neck','head'):
            poses[name]=(np.eye(3),h+rest[name]) if name=='pelvis' else ((np.eye(3),hn if name=='head' else upperpos(name)) if name in ('neck','head') else (R,upperpos(name)))
        angles=[];wrists=[];errs=[];fail=False
        for side,sign in [('R',-1),('L',1)]:
            p=neutral_grip(f,rest,h,R,upperpos,side,sign)
            if p is None:fail=True;break
            pp,el,wa,err=p;poses.update(pp);angles.append(el);wrists.append(wa);errs.append(err)
        if is_control:control_result.update(arm_screen_pass=not fail,elbow_angles_deg=angles,wrist_angles_deg=wrists,shoulder_root_errors_cm=errs)
        if fail:reject('arm_reach_or_angle');continue
        if f['manual']:
            side='R' if f['wheel'][1]>0 else 'L'; sh=upperpos('upperarm_'+side); reach=np.linalg.norm(f['selector']-sh)
            if reach>70.5:reject('manual_selector_reach');continue
        for j,(side,sign) in enumerate([('R',-1),('L',1)]):
            hip,knee,ft=[n+'_'+side for n in ('thigh','shin','foot')];hp=h+rest[hip]
            # No pedal source means a parked/reference leg only, no contact proof.
            ankle,boot=(foot_poses[j][1],foot_poses[j][2]) if foot_poses[j] is not None else (h+rest[ft],np.eye(3))
            sol=chain(hp,ankle,np.array([0,sign*.12,1]),43.5,43.)
            if sol is None or not 20<=sol[1]<=160:fail=True;break
            k,a=sol;poses[hip]=(align(rest[knee]-rest[hip],k-hp),hp);poses[knee]=(align(rest[ft]-rest[knee],ankle-k),k);poses[ft]=(boot,ankle)
        if is_control:control_result['leg_screen_pass']=not fail
        if fail:reject('leg_reach_or_angle');continue
        score=abs(dx)*.45+abs(dz)*1.5+tilt*.1+(max(0,3-roofgap)*3 if roofgap is not None else 12)+missing*.5+sum(abs(a-95) for a in angles)*.02+sum(wrists)*.03
        shortlist.append((score,h,tr,tilt,roofgap,angles,poses,wrists,errs,missing,is_control))
    shortlist.sort(key=lambda x:x[0]); out=[]
    selected=shortlist[:top]; selected+= [v for v in shortlist if v[-1] and all(v is not w for w in selected)]
    for score,h,tr,tilt,gap,angles,poses,wrists,errs,missing,is_control in selected:
        verts=deform_skin(model,poses); tris=verts[model.triangles]
        # Strict crossing counts are diagnostics (not depth/contact classification).
        # Seats are actual independently extracted meshes transformed with no scale.
        back=transform(parts[5],rot_y(-tilt),np.array([-48.,-37.,38.3]) if is_control else base,tr); cushion=parts[4]+tr
        counts={}
        for label,geo in [('hard_shell_trim_glass',body),('seat_cushion',cushion),('seat_back',back),('controls',merged(parts,(7,8,9,10,11)))]:
            counts[label]=int(len(TriangleHash(geo,cell=5).intersection_pairs(tris))) if len(geo) else None
        counts['chair_vs_hard_cabin']=int(len(hard.intersection_pairs(np.concatenate([cushion,back]))))
        if is_control:control_result['offline_approx_crossings']=counts
        out.append(dict(score=score,pelvis_cm=h.tolist(),chair_translation_cm=tr.tolist(),additional_recline_deg=tilt,source_backrest_recline_deg=RECLINE[f['family']],roof_probe_min_gap_cm=gap,roof_ray_missing_count=missing,elbow_angles_deg=angles,wrist_angles_deg=wrists,shoulder_root_errors_cm=errs,observed_control=is_control,seat_back_pivot_cm=([-48.,-37.,38.3] if is_control else base.tolist()),strict_triangle_crossings=counts))
    return dict(family=f['family'],name=NAMES[f['family']],status='candidate only' if out else 'no candidate in bounded search',cushion_surface_cm=support,cushion_surface_measured=support_measured,positive_control=control_result,source_floor_top_cm=f['floor'],max_whole_seat_lower_cm=max_lower,passing_kinematic_screen=len(shortlist),rejects=reasons,pedal_export_aabb=[{'part':k,'cm':p.tolist()} for k,p in feet],pedal_contact_unproven=True,candidates=out)

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--exports',type=Path,nargs='+',required=True);p.add_argument('--fits',type=Path,required=True);p.add_argument('--glb',type=Path,required=True);p.add_argument('--bones',type=Path,required=True);p.add_argument('--top',type=int,default=2);p.add_argument('--control-log',type=Path);p.add_argument('--out',type=Path);a=p.parse_args()
    if not 1<=a.top<=5:p.error('--top must be 1..5')
    fits=load_fits(a.fits); model=load_v15(a.glb,a.bones); results=[];control=None
    if a.control_log:
        log=a.control_log.read_text(encoding='utf-8-sig'); cm=re.search(r'family=0 .*?pelvis=X=('+NUM+r') Y=('+NUM+r') Z=('+NUM+r') recline=('+NUM+r')',log); assert cm and 'fallback=0' in log and 'failures=0' in log
        control=dict(path=str(a.control_log),pelvis_cm=list(map(float,cm.groups()[:3])),recline_deg=float(cm.group(4)),runtime_pose_observed=True,runtime_visual_gate='not passed')
    for file in a.exports:
        f,parts=load_export(file);results.append(search(fits[f],parts,model,a.top,control if f==0 else None))
    result={'limitations':'Static neutral screen only. Roof probe uses actual surface rays, simplified skeletal solve, strict crossings not penetration depth, pedal source endpoints/parked fallback not all real touches; no runtime or motion approval.', 'results':results};txt=json.dumps(result,indent=2,allow_nan=False)
    if a.out:
        with a.out.open('x',encoding='utf-8') as out:out.write(txt+'\n')
    else: print(txt)
if __name__=='__main__':main()
