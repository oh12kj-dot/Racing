"""296 alternate lower-clock: bounded exact depth from three already documented source poses."""
from road_296_column_exact import *
from road_296_camaro_actual_lowseat_depth_area import surface,assess,support
from road_molded_seat import load_skin

def main():
 p=Path('target/driver-redesign-20261229');rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[13];rest=m.rest;wp=json.loads((rf/'exact-glove-v17-296gtb-lower-clock-reach.json').read_text())['hands'];_,parts=load_export(rf/'cockpit.txt.fit-export.13.bin');log=(p/'runtime-road-r8-296-pedal-mt8/cockpit.txt.296-neutral').read_text();Q0,actual,err=parse_pose(log,rest);assert err<.01
 h=np.array([-9.,-37.,40.35]);B=rot_y(-25.);pose=dict(actual);up=lambda n:h+B@rest[n]
 for n in ('spine_lower','spine_upper','chest'):pose[n]=(B,up(n))
 pose['pelvis']=(np.eye(3),h+rest['pelvis']);pose['neck']=(np.eye(3),up('neck'));pose['head']=(np.eye(3),up('neck')+rest['head']-rest['neck'])
 src=Path('ue/Source/RaceSpectator/Road296LowSeat.inl').read_text();g=surface(src,'F296Back');v,ix=closed_grid(g,[-1,0,0],2.2);t=v[ix];n=g.shape[0]*g.shape[1];front=np.all(ix<n,axis=1);rear=np.all(ix>=n,axis=1);side=~(front|rear);fg=t[front];gh=TriangleHash(t,3.);rows=[];skins=[]
 for roll,want in ((-30.28125,443),(0.,331),(30.28125,364)):
  Q=Q0@axis_rot([1.,0.,0.],roll);C=f['wheel'];ps=dict(pose)
  for s in ('R','L'):
   grip={n:(Q@np.asarray(v['rotation_from_reference']),C+Q@np.asarray(v['position_cm']))for n,v in wp[s]['wheel_local_joints'].items()};wr,w=grip['hand_'+s];choices=[x for pro in (0.,5.)for pole in(-.45,-.2,.12)if(x:=arm_pose(rest,s,h,B,w,wr,pro,pole,-.42))is not None];a=min(choices,key=lambda q:q[1]);ps.update(a[0]);ps.update(grip)
  v=deform_skin(m,ps);raw=v[m.triangles];pairs=gh.intersection_pairs(raw);assert len(pairs)==want,(roll,len(pairs),want);rec=dict(roll=roll,pairs=len(pairs),components=dict(front=int(np.sum(front[pairs[:,1]])),rear=int(np.sum(rear[pairs[:,1]])),side=int(np.sum(side[pairs[:,1]]))),**assess(raw,fg,2.2),support=support(raw,fg,h));rows.append(rec);skins.append(raw);print(rec,flush=True)
 (p/'296-lower-clock-depth-area-proof.json').write_text(json.dumps(dict(rows=rows,warning='Three previous documented source poses only; not actual lower-clock runtime. Includes full positive signed projected seat depth and area, front/rear/side component crossings.'),indent=2));np.save(p/'296-lower-clock-exact-body-skins.npy',np.asarray(skins,dtype=np.float32))
if __name__=='__main__':main()
