"""Bounded Road adult seat/roof audit using exact RFIT and V17 grip calibration.
Preserves exterior shell and glass. Seat foam/inner roof are explicitly separate
from immutable shell; a candidate is a kinematic screening, not actual fit.
"""
from __future__ import annotations
import argparse,json,math
from pathlib import Path
import numpy as np
from road_v2_fit_search import *

PROFILE={5:'r8-palm-constrained',9:'zr1-section-transfer',10:'camaro-palm-constrained',11:'db11-batch',12:'mc20-pad',13:'296gtb-clock-grip',14:'765lt-contact-resolved',15:'revuelto-contact-resolved'}
NATURAL_MAX_EXTRA_TILT=35.

def load_profile(base,family):
    name=PROFILE.get(family)
    if not name:return None
    p=base/f'exact-glove-v17-{name}.json'
    return json.loads(p.read_text())['hands'] if p.exists() else None

def arm_screen(f,rest,R,h,wrist_data):
    if not wrist_data:return None
    root=R@rest['spine_lower']; upper=lambda n:h+root+R@(rest[n]-rest['spine_lower']); Q=rot_y(14.)
    ans=[]
    for side,sign in [('R',-1),('L',1)]:
        name='hand_'+side;j=wrist_data[side]['wheel_local_joints'][name];W=f['wheel']+Q@np.asarray(j['position_cm']);D=Q@np.asarray(j['rotation_from_reference']);U=D@unit(rest['finger_2_1_'+side]-rest[name]);cl=upper('clavicle_'+side);s=upper('upperarm_'+side)
        best=None
        for pro in (0.,5.):
            S=cl+axis_rot(R@np.array([0.,0.,1.]),-sign*pro)@(s-cl)
            for pole in (-.45,-.20,.12):
                sol=bounded_chain(S,W,np.array([-.42,sign*pole,-1.]),33.9,27.2)
                if sol is None:continue
                root0,e,el,err=sol;wa=angle(W-e,U);score=wa+100*err+max(0,el-145)*3+abs(pole+.25)*4+pro*.6
                if best is None or score<best[0]:best=(score,el,wa,err)
        if best is None or best[3]>2 or not 15<=best[1]<=150 or best[2]>60:return False
        ans.append(dict(elbow=best[1],wrist=best[2],root_error=best[3]))
    return ans

def roof_audit(f,parts,model,prof,column_screen=False):
    family_id=f['family']; rest=model.rest; shell=TriangleHash(parts[1],cell=5);glass=TriangleHash(parts[3],cell=5); trim=TriangleHash(parts[2],cell=5); cushion=TriangleHash(parts[4],cell=5)
    base=f['H']; raw=hits(cushion,base[0],base[1]);raw=raw[(raw>=f['seat_min'][2]-1)&(raw<=f['seat_max'][2]+1)];support=float(raw.max()) if len(raw) else float(base[2]-10.35)
    # Interior floor/seat rail source below cushion. An upholstered shell may be
    # changed only above the existing floor; a conservative 4cm mounting/foam
    # stack remains. Refine actual local floor surface around each pelvis XY.
    head=rest['head']; hi=model.names.index('head');hv=model.vertices[((model.joints==hi)*model.weights).sum(axis=1)>.95]-head; hv=hv[hv[:,2]>3.]
    # Highest actual helmet point in each 3-cm XY bin; no sphere approximation.
    def sampled(pitch):
        q=hv@rot_y(pitch).T; bins={}
        for v in q:
            k=tuple(np.floor(v[:2]/3).astype(int))
            if k not in bins or v[2]>bins[k][2]:bins[k]=v
        return np.array(list(bins.values()))
    points={p:sampled(p) for p in (-10.,0.,10.)}
    cache={}
    def ray(hash0,x,y,lower):
        key=(id(hash0),round(x,5),round(y,5),round(lower,4))
        if key not in cache:
            h=hits(hash0,x,y);h=h[h>=lower];cache[key]=float(h.min()) if len(h) else None
        return cache[key]
    best=[];reasons={};old=[];bounds=[];outer_fail=[];outer_only=[]
    def reject(k):reasons[k]=reasons.get(k,0)+1
    for dx in (-16,-12,-8,-4,0,4,8,12,16):
        # Under seat contact patch rather than nominal lowest shell vertex.
        # Floor surfaces must be below the original seat top and above reported
        # floor top minus 3cm, avoiding roof/window rays and bulk sill/console.
        fl=[]
        for x in (base[0]+dx-9,base[0]+dx,base[0]+dx+9):
            for y in (base[1]-9,base[1],base[1]+9):
                h=hits(trim,x,y);h=h[(h>=f['floor']-3)&(h<=support-1)]
                if len(h):fl.append(float(h.max()))
        floor=max([f['floor']]+fl); min_support=floor+4.
        bounds.append(dict(dx=dx,source_local_floor_cm=floor,min_support_cm=min_support))
        if min_support>support:continue
        zs=sorted(set([support,min_support]+[support-z for z in range(2,17,2) if support-z>=min_support]))
        for z in zs:
            h=np.array([base[0]+dx,base[1],z+10.35]);
            for tilt in range(0,int(NATURAL_MAX_EXTRA_TILT)+1,5):
                R=rot_y(-tilt); root=R@rest['spine_lower']; hn=h+root+R@(rest['neck']-rest['spine_lower'])+rest['head']-rest['neck'];
                base_arm=arm_screen(f,rest,R,h,prof)
                if base_arm is False and not column_screen:reject('arm');continue
                for pitch in points:
                    arm=base_arm
                    groups={'shell':[],'glass':[],'trim':[]};missing=0;low=max(f['floor']+45,hn[2]-10)
                    for v in points[pitch]+hn:
                        ss=ray(shell,v[0],v[1],low);gg=ray(glass,v[0],v[1],low);tt=ray(trim,v[0],v[1],low)
                        if ss is None and gg is None:missing+=1
                        for key,rv in [('shell',ss),('glass',gg),('trim',tt)]:
                            if rv is not None:groups[key].append(rv-v[2])
                    gaps={k:min(v) if v else None for k,v in groups.items()};out_min=min([v for k,v in gaps.items() if k in ('shell','glass') and v is not None],default=-999.)
                    if out_min<.3:
                        reject('immutable_outer_or_glass')
                        if not missing:outer_fail.append((out_min,h.tolist(),tilt,pitch,arm is not False))
                        continue
                    if missing:reject('missing_roof_rays');continue
                    outer_only.append((out_min,h.tolist(),tilt,pitch))
                    column_shift=[0.,0.,0.]
                    if arm is False and column_screen:
                        for off in ((-2.,0.,0.),(-4.,0.,0.),(0.,0.,2.),(0.,0.,4.),(-2.,0.,2.),(-4.,0.,2.),(-2.,0.,4.),(-4.,0.,4.)):
                            ff=dict(f);ff['wheel']=f['wheel']+np.array(off);aa=arm_screen(ff,rest,R,h,prof)
                            if aa is not False:arm=aa;column_shift=list(off);break
                    if arm is False:reject('arm');continue
                    trim_gap=gaps['trim'];score=abs(dx)*.45+abs(z-support)*1.2+tilt*.15+abs(pitch)*.3+max(0,1.0-out_min)*3+max(0,.3-trim_gap)*2 if trim_gap is not None else abs(dx)*.45+abs(z-support)*1.2+tilt*.15+abs(pitch)*.3
                    rec=dict(score=score,pelvis_cm=h.tolist(),seat_surface_cm=z,old_surface_cm=support,delta_z_cm=z-support,translation_x_cm=dx,recline_deg=tilt,head_pitch_deg=pitch,gaps_cm=gaps,missing=missing,arm=arm,trim_relief_needed_cm=max(0,.3-trim_gap) if trim_gap is not None else 0.,visual_column_shift_cm=column_shift)
                    best.append(rec)
                    if abs(z-support)<.001 and abs(dx)<=12 and pitch==0:old.append(rec)
    best.sort(key=lambda q:q['score']);return dict(family=family_id,name=NAMES[family_id],source_support_cm=support,floor_bounds=bounds,rejects=reasons,feasible_count=len(best),with_original_support=len(old),best=best[:8],best_outer_failed=sorted(outer_fail,reverse=True)[:3],outer_only_count=len(outer_only),outer_only_best=sorted(outer_only,reverse=True)[:3],limitations='Roof ray and fixed-wrist kinematic screen only, not exact body/cabin or floor mesh contact. Missing outer roof rays reject; no exterior modification proposed.')

def main():
    p=argparse.ArgumentParser();p.add_argument('--families',nargs='+',type=int,default=[5,9,10,11,13,14,15]);p.add_argument('--out',type=Path,required=True);p.add_argument('--column-screen',action='store_true');a=p.parse_args();root=Path(__file__).resolve().parents[2];work=root/'target/driver-redesign-20261229';base=work/'runtime-road-v2-fit-export-null';m=load_v15(work/'driver-crest-v17-anatomical.glb');fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');res=[]
    for f in a.families:
        _,parts=load_export(base/f'cockpit.txt.fit-export.{f:02}.bin');r=roof_audit(fits[f],parts,m,load_profile(base,f),a.column_screen);res.append(r);print(r['name'],r['feasible_count'],r['rejects'],r['best'][:1],flush=True)
    with a.out.open('x',encoding='utf8') as fo:json.dump(res,fo,indent=2,allow_nan=False)
if __name__=='__main__':main()
