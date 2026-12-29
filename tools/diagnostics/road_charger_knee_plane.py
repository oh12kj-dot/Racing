"""Charger exact actual right/left knee-plane candidate with unchanged endpoints.
Reconstruct actual UE leg bone deltas from recorded poses. The exact live skin
is used as independent wheel-crossing baseline; test both adjusted legs at
current steering and discrete full wheel envelope, no new simulation/UE.
"""
from road_knee_clearance import *
from road_molded_seat import load_skin

def cut(t,other):
    low=other.reshape(-1,3).min(0);hi=other.reshape(-1,3).max(0)
    return t[np.all(t.max(1)>=low,axis=1)&np.all(t.min(1)<=hi,axis=1)]

def count(t,other):return len(TriangleHash(other,3.).intersection_pairs(cut(t,other)))

def main():
    p=Path('target/driver-redesign-20261229');g=p/'runtime-road-seat-supercar-rfit-current';_,parts=load_export(g/'cockpit.txt.fit-export.16.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb',None);f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[16];wlocal=(parts[7]-f['wheel'])@rot_y(14.);hard=merged(parts,(1,2,3));back=parts[6][len(parts[4]):].astype(float);cushion=parts[6][:len(parts[4])];pedal=merged(parts,(9,10,11));
    # New validated lumbar back correction is independent of the legs, use the
    # same exact geometry rather than retesting old seat positions.
    s=json.loads((p/'road-charger-lumbar-local-proof.json').read_text());lo,hi=map(np.array,s['local_bounds']);d=np.maximum(np.maximum(lo-back,back-hi),0);tt=np.clip(d[:,:,1:].max(2)/s['fade_cm'],0,1);back[:,:,0]-=s['depth_cm']*(1.-tt*tt*(3.-2.*tt));
    results=[]
    for typ in ('neutral','hold','turn'):
        log=(p/'runtime-road-molded-seat-group'/f'cockpit.txt.charger-{typ}').read_text();skin=load_skin(p/'runtime-road-seat-exact-skin'/f'cockpit.txt.skin-export-charger-{typ}.bin');Q,pose,err=parse_pose(log,m.rest);wheel=wlocal@Q.T+f['wheel'];before=count(skin,wheel);cand=dict(pose);segments={};tri={};tri0={};reports={}
        for side,theta in [('R',20.),('L',-15.)]:
            _,leg,ids,ix,_,_,_,n=setup(m,m.rest,parts,f,log,side);a,b,c=leg;hip,knee,ankle=[pose[n][1] for n in leg];span=unit(ankle-hip);k=hip+axis_rot(span,theta)@(knee-hip)
            cand[a]=(align(m.rest[b]-m.rest[a],k-hip),hip);cand[b]=(align(m.rest[c]-m.rest[b],ankle-k),k)
            segments[side]=(ids,ix);tri0[side]=skin_subset(m,ids,pose)[ix];tri[side]=skin_subset(m,ids,cand)[ix]
            reports[side]=dict(knee_plane_deg=theta,lengths=[float(np.linalg.norm(k-hip)),float(np.linalg.norm(ankle-k))],knee_angle_deg=angle(hip-k,ankle-k),knee_delta_cm=(k-knee).tolist(),unchanged_hip=hip.tolist(),unchanged_ankle=ankle.tolist(),source_triangles=n,wheel_before=count(tri0[side],wheel),wheel_after=count(tri[side],wheel))
        union=np.concatenate([tri['R'],tri['L']]);sourceunion=np.concatenate([tri0['R'],tri0['L']]);overlap=[]
        for degrees in (-71,-53,-35,-18,0,18,35,53,71):
            z=wlocal@(rot_y(14.)@axis_rot([1.,0.,0.],degrees)).T+f['wheel'];overlap.append([degrees,count(union,z)])
        counts={n:count(union,a) for n,a in [('hard',hard),('seat_cushion',cushion),('seat_back',back),('pedal_neutral',pedal)]};counts['interleg']=count(tri['R'],tri['L']);rec=dict(frame=typ,full_actual_wheel_before=before,reconstructed_wheel_before=count(sourceunion,wheel),reconstructed_wheel_after=count(union,wheel),sides=reports,counts_after=counts,pedal_neutral_before=count(sourceunion,pedal),wheel_static_samples=overlap,reference_delta_cm=err);results.append(rec);print(rec,flush=True)
    (p/'road-charger-knee-plane-proof.json').write_text(json.dumps(dict(results=results,limitations='Reconstructed full leg source triangles, actual UE wheel and live skin baseline. No fresh runtime; exact recorded-frame leg clearance plus fixed-pose wheel-angle samples only. Neutral pedal geometry does not prove animated contact. Clutch boot12 intersections unresolved.'),indent=2),encoding='utf8')
if __name__=='__main__':main()
