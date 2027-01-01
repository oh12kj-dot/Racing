"""Supra/Z modeled toe-board cavity and ergonomically mounted pedal conditional screen.
Keep source X73 terminal face and shell. Only the artificial X55 rear cap is
clipped to a closed driver opening. No runtime/source geometry edit.
"""
from road_roof_seat_pose import *
from road_knee_clearance import parse_pose
from road_exact_glove_fit import skin_subset
from road_gtr_operator_full_static import count

def clip1(poly,axis,v,positive):
    if len(poly)==0:return poly
    out=[];a=poly[-1];da=(a[axis]-v)*(1 if positive else -1)
    for b in poly:
        db=(b[axis]-v)*(1 if positive else -1)
        if (da>=-1e-9)!=(db>=-1e-9):out.append(a+(b-a)*da/(da-db))
        if db>=-1e-9:out.append(b)
        a,da=b,db
    return np.array(out)

def tri(poly):
    return np.array([[poly[0],poly[i],poly[i+1]] for i in range(1,len(poly)-1)]).reshape(-1,3,3)

def make_toe_board(g):
    y0,y1,z0,z1=-59.5,-17.,20.15,49.5;cap=np.all(g[:,:,0]==55.,axis=1);front=np.all(g[:,:,0]==73.,axis=1);loft=np.all(np.isin(g[:,:,0],[55.,73.]),axis=1);assert cap.sum()==11 and front.sum()==11 and loft.sum()==44
    pieces=[g[~cap]]
    for t in g[cap]:
        # Preserve exactly the passenger and outside-driver cap area; subtract
        # rectangular opening by four disjoint planar clipping bands.
        left=clip1(t,1,y0,False);right=clip1(t,1,y1,True);mid=clip1(clip1(t,1,y0,True),1,y1,False)
        for q in (left,right,clip1(mid,2,z0,False),clip1(mid,2,z1,True)):
            if len(q)>=3:pieces.append(tri(q))
    # Return cavity sides, upper liner and floor-edge closure to the actual
    # existing terminal board. Deck/roof/passenger parts remain exact.
    rear=np.array([[55,y0,z0],[55,y1,z0],[55,y1,z1],[55,y0,z1]]);ahead=rear.copy();ahead[:,0]=73.;ret=[]
    for i in range(4):
        j=(i+1)%4;ret.extend([[rear[i],rear[j],ahead[i]],[rear[j],ahead[j],ahead[i]]])
    pieces.append(np.asarray(ret));return np.concatenate(pieces),dict(rear_cap_faces=int(cap.sum()),front_cap_faces=int(front.sum()),source_loft_faces=int(loft.sum()),opening_y=[y0,y1],opening_z=[z0,z1],x=[55.,73.],retained_terminal=True,return_triangles=len(ret))

def main():
    p=Path('target/driver-redesign-20261229');base=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;H=np.array([-28.,-37.,42.35]);B=rot_y(-10.);C=np.array([4.,-37.,76.]);fits=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'));dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles];allres=[]
    for i,n in [(0,'supra'),(1,'z')]:
        f=fits[i];_,parts=load_export(base/f'cockpit.txt.fit-export.{i:02}.bin');Q,act,err=parse_pose((p/f'runtime-road-seat-exact-skin/cockpit.txt.skin-export-{n}-turn').read_text(),r);A=rot_y(14.).T@Q;peak=abs(np.degrees(np.arctan2(A[2,1],A[1,1])));newtrim,toe=make_toe_board(parts[2]);hard=TriangleHash(merged(parts,(1,3)),5.);origtrim=TriangleHash(parts[2],5.);trim=TriangleHash(newtrim,5.);wl=(parts[7]-f['wheel'])@rot_y(14.);wh=[TriangleHash(wl@(rot_y(14.)@axis_rot([1,0,0],a)).T+C,2.5) for a in (0,-peak,peak)];floor=TriangleHash(parts[2],5.);floor_by_y={}
        for y in (-54.,-48.,-37.,-26.):
            vals=[]
            for x in (35.,45.,55.,65.,70.):
                if x>=55.:continue
                v=floor.vertical_hits(x,y);vv=v[(v>=18.)&(v<=22.)]
                if len(vv):vals.append(float(vv.max()))
            floor_by_y[str(y)]=vals
        # Geometry-grounded conditional pad centers: brake/clutch X66.5
        # top-hinged 17cm lever to X70.5,Z47.5; full travel 12/15 deg.
        # Gas pad floor-mounted pivot X70.5,Z20.5, top-raked long pad.
        # These are proposed visual packaging dimensions, not OEM metrology.
        layout=[]
        for k in ((1,2) if i==0 else (0,1,2)):
            y=-48.+11*k;center=np.array([67.5 if k==2 else 66.5,y,26. if k==2 else 31.]);pivot=np.array([70.5,y,20.5 if k==2 else 47.5]);pitch=8. if k==2 else -15. if k==0 else -12.;full=pivot+rot_y(pitch)@(center-pivot);layout.append(dict(k=k,neutral_center=center.tolist(),pivot=pivot.tolist(),travel_deg=pitch,full_center=full.tolist(),fixed_mount_on_wall_x=73. if k!=2 else None,fixed_mount_floor_z=20.15 if k==2 else None))
        # Both actual toe-board anchors and previous exact adult pose retained;
        # choose source FootPose floor-supported targets for every role, after
        # the physical new pedal mount is declared, not ankle-only offsets.
        posed={};res=[]
        for side,roles in [('R',[('park',None)] if i==0 else [('park',None),(0,0),(0,1)]),('L',[(1,0),(1,1),(2,0),(2,1)])]:
            a,b,c=[k+'_'+side for k in ('thigh','shin','foot')];mask=np.all(np.isin(dt,[a,b,c]),axis=1);weight=np.sum(np.isin(np.array(m.names)[m.joints],[a,b,c])*m.weights,axis=1)>.9999;mask&=np.all(weight[m.triangles],axis=1);tri0=m.triangles[mask];ids,ix=np.unique(tri0,return_inverse=True);ix=ix.reshape(-1,3);hip=H+r[a];pole=act[b][1]-act[a][1]
            for role,state in roles:
                if role=='park':
                    # Fixed grounded left shoe, position supported by actual
                    # carpet/floor and inside the modeled toe-box; OEM dead pedal
                    # physical support will require reference shape if adopted.
                    target=np.array([62.,-54. if i==0 else -48.,26.,.0,3.,5.4])
                else:
                    q=next(z for z in layout if z['k']==role);center=np.array(q['neutral_center'] if state==0 else q['full_center']);target=np.r_[center,.82,2.55 if role==2 else 3.05,5.4 if role==2 else 3.1]
                sol=ankle_for(target,20.);assert sol is not None;_,ank,boot=sol;knee=chain(hip,ank,pole,43.5,43.);assert knee is not None;k,ang=knee;ps={a:(align(r[b]-r[a],k-hip),hip),b:(align(r[c]-r[b],ank-k),k),c:(boot,ank)};v=skin_subset(m,ids,ps)[ix];key=str(role)+':'+str(state);posed[(side,key)]=v;hits=trim.intersection_pairs(v);d=dict(side=side,role=role,travel=state,ankle=ank.tolist(),knee=k.tolist(),knee_angle=ang,hard_shell=len(hard.intersection_pairs(v)),original_trim=len(origtrim.intersection_pairs(v)),conditional_trim=len(hits),wheel=[len(w.intersection_pairs(v)) for w in wh],toe_max_x=float(v[:,:,0].max()))
                if len(hits):xx=v[np.unique(hits[:,1]) if False else np.unique(hits[:,0])].reshape(-1,3);d['trim_body_bounds']=[xx.min(0).tolist(),xx.max(0).tolist()]
                print(n,d,flush=True);res.append(d)
        pairs=[]
        for (sa,ka),v in posed.items():
            if sa!='R':continue
            for (sb,kb),w in posed.items():
                if sb!='L':continue
                pairs.append(dict(left=ka,right=kb,cross=count(v,w)))
        allres.append(dict(car=n,peak=peak,toe_board=toe,layout=layout,floor_by_y=floor_by_y,leg_cases=res,inter_leg=pairs,limitation='No exact OEM pedal XYZ/travel. Visual illustrative mounted pedal centers conditioned on documented type, existing toe-box retained terminal wall, floor-supported FootPose. Exact boot-to-pedal contact and mounts not yet proven; leg package only.'))
    (p/'road-supra-z-toeboard-pedal-package-proof.json').write_text(json.dumps(dict(pelvis=H.tolist(),wheel=C.tolist(),results=allres),indent=2))
if __name__=='__main__':main()
