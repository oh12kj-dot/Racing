"""GT-R new exact lower-clock hands, existing 2cm telescopic steering option,
actual neutral/brake leg endpoints and signed recorded ﾂｱ36.72ﾂｰ peak. Static
source skin screen, not actual turn (the previous runtime fell back before
recording turn bones/head). Exact molded seat and current RFIT hard geometry.
"""
from road_roof_seat_pose import *
from road_knee_clearance import parse_pose
from road_camaro_lowseat import closed_grid
from road_molded_seat import load_skin

def readgrids(p):
    src=(p/'RoadGtrMoldedSeatCandidate.inl').read_text();mount=(p/'RoadGtrMoldedSeatMounts.inl').read_text();out={}
    for key in ('Base','Cushion','Back','Head'):
        pr='GtrMolded'+key;nr,nc=map(int,re.search(pr+r'Rows=(\d+), '+pr+r'Cols=(\d+)',src).groups());thick=float(re.search(pr+r'Thickness=('+NUM+r')',src)[1]);direction=np.array(list(map(float,re.search(pr+r'Direction=FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',src).groups())));g=np.array([list(map(float,q)) for q in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(pr+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,i=closed_grid(g,direction,thick);out[key]=v[i]
    for key in ('BaseRails','UpperBridge'):
        pr='GtrMolded'+key;out[key]=np.array([list(map(float,q)) for q in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(pr+r'Triangles\[\]=\{(.*?)\};',mount,re.S)[1])]).reshape(-1,3,3)
    return out

def count(t,v):
    lo=v.reshape(-1,3).min(0);hi=v.reshape(-1,3).max(0);s=t[np.all(t.max(1)>=lo,axis=1)&np.all(t.min(1)<=hi,axis=1)];return len(TriangleHash(v,3.).intersection_pairs(s))

def main():
    import sys
    skin_only='--skin-only' in sys.argv;skins=[];seat_hits=[]
    p=Path('target/driver-redesign-20261229');g=p/'runtime-road-seat-supercar-rfit-current';_,parts=load_export(g/'cockpit.txt.fit-export.06.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;H=np.array([-18.,-38.,44.0355]);f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[6];C=f['wheel']+np.array([-2.,0.,0.]);wl=(parts[7]-f['wheel'])@rot_y(14.);prof=json.loads((p/'runtime-road-v2-fit-export-null'/'exact-glove-v17-gt-r-operator-clock.json').read_text())['hands'];seat=readgrids(p);hard=merged(parts,(1,2,3));world=TriangleHash(hard,5.);sh={k:TriangleHash(v,3.) for k,v in seat.items()};names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];domtri=dom[m.triangles];torso=np.all(np.isin(domtri,['pelvis','spine_lower','spine_upper','chest','neck','head']),axis=1);arm_masks={s:np.all(np.asarray([ [n.endswith('_'+s) and (n.startswith(('upperarm','forearm','hand','finger','thumb'))) for n in tri] for tri in domtri]),axis=1) for s in ('R','L')};fore_masks={s:np.all(np.asarray([[n.endswith('_'+s) and n.startswith(('forearm','hand','finger','thumb')) for n in tri] for tri in domtri]),axis=1) for s in ('R','L')};leg_masks={s:np.all(np.asarray([[n.endswith('_'+s) and n.startswith(('thigh','shin','foot')) for n in tri] for tri in domtri]),axis=1) for s in ('R','L')};peak=.14401*255.;records=[]
    for state in ('neutral','brake'):
        log=(p/'runtime-road-seat-exact-skin'/f'cockpit.txt.skin-export-gtr-{state}').read_text();Q0,actual,err=parse_pose(log,rest);pitch0=float(re.search(r'inertial_pitch_deg=('+NUM+r')',log)[1]);load_y=float(re.search(r'load_y=('+NUM+r')',log)[1]);roll0=np.clip(-load_y*.12,-1.8,1.8)
        for wroll in (0.,-peak,peak):
            # For neutral/loaded brake endpoints preserve real pitch. The
            # fallback turn's known load gives .052deg pitch / .519deg roll;
            # screen both roll signs and respective left/right wheel extrema.
            pitch=pitch0 if wroll==0. else (.052124 if state=='neutral' else pitch0);roll=roll0 if wroll==0. else np.sign(wroll)*.51941016
            B=rot_y(-pitch)@axis_rot([1.,0.,0.],-roll);h=H+rest['spine_lower']-B@rest['spine_lower'];up=lambda n:h+B@rest[n];poses={n:(B,up(n)) for n in ('spine_lower','spine_upper','chest')};poses['pelvis']=(np.eye(3),H+rest['pelvis']);poses['neck']=(np.eye(3),up('neck'));poses['head']=(np.eye(3),up('neck')+rest['head']-rest['neck']);poses.update({n:x for n,x in actual.items() if n.startswith(('thigh','shin','foot'))});Q=rot_y(14.)@axis_rot([1.,0.,0.],wroll);arms=[]
            for side in ('R','L'):
                grip={n:(Q@np.asarray(z['rotation_from_reference']),C+Q@np.asarray(z['position_cm'])) for n,z in prof[side]['wheel_local_joints'].items()};wr,w=grip['hand_'+side];opts=[a for pro in (0.,5.) for pole in (-.45,-.20,.12) for a in [arm_pose(rest,side,h,B,w,wr,pro,pole,-.42)] if a is not None]
                if not opts:raise ValueError('validated exact arm no solution')
                a=min(opts,key=lambda a:a[1]);poses.update(a[0]);poses.update(grip);arms.append(dict(side=side,elbow=a[2],wrist=a[3],root=a[4]))
            t=deform_skin(m,poses)[m.triangles]
            if skin_only:
                skins.append(t.astype(np.float32));q=sh['Back'].intersection_pairs(t);v=t[np.unique(q[:,0])].reshape(-1,3);u,n=np.unique(domtri[np.unique(q[:,0])],return_counts=True);row=dict(state=state,roll=wroll,back_crossings=len(q),body_bounds=[v.min(0).tolist(),v.max(0).tolist()] if len(q) else [],bones={str(a):int(c) for a,c in zip(u,n)});seat_hits.append(row);print(row,flush=True);continue
            w=wl@Q.T+C;wo=wl@Q.T+f['wheel'];q=world.intersection_pairs(w);qh=world.intersection_pairs(wo);wh=TriangleHash(w,2.5);cross={'body_hard':len(world.intersection_pairs(t)),'body_wheel':len(wh.intersection_pairs(t))};cross.update({k:len(g.intersection_pairs(t)) for k,g in sh.items()});selfc={'opposite_arms':count(t[arm_masks['R']],t[arm_masks['L']]),'opposite_legs':count(t[leg_masks['R']],t[leg_masks['L']]),'forearmR_torso':count(t[fore_masks['R']],t[torso]),'forearmL_torso':count(t[fore_masks['L']],t[torso]),'arms_legs':count(t[arm_masks['R']|arm_masks['L']],t[leg_masks['R']|leg_masks['L']])};record=dict(state=state,roll_deg=wroll,pitch_deg=pitch,body_roll_deg=roll,arms=arms,counts=cross,self_counts=selfc,wheel_hard_old=len(qh),wheel_hard_new=len(q),wheel_hard_bounds=[w[q[:,0]].reshape(-1,3).min(0).tolist(),w[q[:,0]].reshape(-1,3).max(0).tolist()] if len(q) else []);records.append(record);print(record,flush=True)
    if skin_only:
        np.save(p/'road-gtr-new-operator-static-skins.npy',np.asarray(skins));(p/'road-gtr-new-operator-back-hit-proof.json').write_text(json.dumps(seat_hits,indent=2));return
    (p/'road-gtr-operator-full-static-proof.json').write_text(json.dumps(dict(records=records,limitations='Reconstructed static source skin, exact recorded neutral/brake leg transforms and measured signed peak, source arm score. Actual turn head/gaze unavailable, neutral head relative pose used. Wheel-hard overlap retained at actual steering hub/column, not unrelated trim. No actual runtime, pedal travel/contact unresolved.'),indent=2),encoding='utf8')
if __name__=='__main__':main()
