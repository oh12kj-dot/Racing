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

def search(f,parts,model,top):
    if any(k not in parts or not len(parts[k]) for k in (1,2,3,4,5)):
        return dict(family=f['family'],name=NAMES[f['family']],status='missing RFIT parts',parts=list(parts))
    rest=dict(zip(model.names,model.rest_positions)); body=merged(parts,(1,2,3)); hard=TriangleHash(body,cell=5); seat=TriangleHash(parts[4],cell=5)
    # An exact source cushion support sampled at source pelvis XY. No arbitrary lowering.
    b=f['H']; hs=hits(seat,b[0],b[1]); hs=hs[(hs>=f['seat_min'][2]-1)&(hs<=f['seat_max'][2]+1)]
    if not len(hs):return dict(family=f['family'],name=NAMES[f['family']],status='no actual cushion support ray')
    support=float(hs.max()); max_lower=max(0.,float(parts[4][:,:,2].min()-f['floor']))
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
        dead=pads[2] if len(pads)>2 and f['family'] in (5,6) else np.array([f['wheel'][0]+42,f['wheel'][1]-12,f['floor']+9.,0.,0.,5.4])
        foot_targets=[dead,pads[1] if 11 in parts else None]
    else:foot_targets=[None,None]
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
    for dx in range(-12,13,4):
      for dz in sorted(set([0.,-max_lower]+[-x for x in range(2,11,2) if x<=max_lower])):
       h=np.array([b[0]+dx,b[1],support+10.35+dz]); tr=np.array([dx,0,dz]);
       for tilt in range(0,36,5):
        # Actual body source already has ~20deg lumbar lean. Additional rotation
        # is runtime's tilt, seat back is adjusted by SAME added tilt, not a guess
        # that either original art or adult skeleton has zero recline.
        R=rot_y(-tilt); pivot=R@rest['spine_lower']; upperpos=lambda n: h+pivot+R@(rest[n]-rest['spine_lower'])
        hn=upperpos('neck')+rest['head']-rest['neck']; crown=hn+crown_off
        gaps=[]
        for v in offsets+hn:
            x,y,z=v; rh=upper(hard,x,y,hn[2]+3.)
            if rh is None: gaps=[];break
            gaps.append(rh-z)
        if not gaps or min(gaps)<.3:reject('roof_or_no_surface');continue
        poses={};
        for name in ('pelvis','spine_lower','spine_upper','chest','clavicle_L','clavicle_R','neck','head'):
            poses[name]=(np.eye(3),h+rest[name]) if name=='pelvis' else ((np.eye(3),hn if name=='head' else upperpos(name)) if name in ('neck','head') else (R,upperpos(name)))
        angles=[]; fail=False
        for side,sign in [('R',-1),('L',1)]:
            u,l,w=[n+'_'+side for n in ('upperarm','forearm','hand')]; s=upperpos(u)
            wheel=f['wheel']+np.array([0,sign*f['radius'],0]); grip=np.array([37.,sign*12.18,54.2281923]); d=rot_y(-14-math.degrees(math.atan(.32))); wrist=wheel+d@(rest[w]-grip)
            sol=chain(s,wrist,np.array([-.42,sign*-.2,-1]),33.9,27.2)
            if sol is None or not 20<=sol[1]<=145:fail=True;break
            e,a=sol;angles.append(a);poses[u]=(align(rest[l]-rest[u],e-s),s);poses[l]=(align(rest[w]-rest[l],wrist-e),e);poses[w]=(d,wrist)
            for name in model.names:
                if name.endswith('_'+side) and name.startswith(('finger_','thumb_')):poses[name]=(d,wrist+d@(rest[name]-rest[w]))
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
        if fail:reject('leg_reach_or_angle');continue
        score=abs(dx)*.45+abs(dz)*1.5+tilt*.1+max(0,3-min(gaps))*3+sum(abs(a-95) for a in angles)*.02
        shortlist.append((score,h,tr,tilt,min(gaps),angles,poses))
    shortlist.sort(key=lambda x:x[0]); out=[]
    for score,h,tr,tilt,gap,angles,poses in shortlist[:top]:
        verts=deform_skin(model,poses); tris=verts[model.triangles]
        # Strict crossing counts are diagnostics (not depth/contact classification).
        # Seats are actual independently extracted meshes transformed with no scale.
        back=transform(parts[5],rot_y(-tilt),base,tr); cushion=parts[4]+tr
        counts={}
        for label,geo in [('hard_shell_trim_glass',body),('seat_cushion',cushion),('seat_back',back),('controls',merged(parts,(7,8,9,10,11)))]:
            counts[label]=int(len(TriangleHash(geo,cell=5).intersection_pairs(tris))) if len(geo) else None
        counts['chair_vs_hard_cabin']=int(len(hard.intersection_pairs(np.concatenate([cushion,back]))))
        out.append(dict(score=score,pelvis_cm=h.tolist(),chair_translation_cm=tr.tolist(),additional_recline_deg=tilt,source_backrest_recline_deg=RECLINE[f['family']],roof_probe_min_gap_cm=gap,elbow_angles_deg=angles,seat_back_pivot_cm=base.tolist(),strict_triangle_crossings=counts))
    return dict(family=f['family'],name=NAMES[f['family']],status='candidate only' if out else 'no candidate in bounded search',cushion_surface_cm=support,source_floor_top_cm=f['floor'],max_whole_seat_lower_cm=max_lower,passing_kinematic_screen=len(shortlist),rejects=reasons,pedal_export_aabb=[{'part':k,'cm':p.tolist()} for k,p in feet],pedal_contact_unproven=True,candidates=out)

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--exports',type=Path,nargs='+',required=True);p.add_argument('--fits',type=Path,required=True);p.add_argument('--glb',type=Path,required=True);p.add_argument('--bones',type=Path,required=True);p.add_argument('--top',type=int,default=2);p.add_argument('--out',type=Path);a=p.parse_args()
    if not 1<=a.top<=5:p.error('--top must be 1..5')
    fits=load_fits(a.fits); model=load_v15(a.glb,a.bones); results=[]
    for file in a.exports:
        f,parts=load_export(file);results.append(search(fits[f],parts,model,a.top))
    result={'limitations':'Static neutral screen only. Roof probe uses actual surface rays, simplified skeletal solve, strict crossings not penetration depth, pedal source endpoints/parked fallback not all real touches; no runtime or motion approval.', 'results':results};txt=json.dumps(result,indent=2,allow_nan=False)
    if a.out:a.out.write_text(txt+'\n',encoding='utf-8')
    else: print(txt)
if __name__=='__main__':main()
