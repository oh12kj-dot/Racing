"""Exact mesh follow-on to bounded Camaro reach audit, no new UE run."""
from road_roof_seat_pose import *
from road_r8_knee_plane import seat_mesh
def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[10];rest=m.rest;wp=load_profile(rf,10);kp=json.loads((rf/'exact-glove-v17-camaro-knob-reuse.json').read_text())['knob_local_joints'];_,parts=load_export(rf/'cockpit.txt.fit-export.10.bin');c=next(x for x in json.loads((p/'road-roof-seat-audit-v2.json').read_text()) if x['family']==10)['best'][1];_,_,h,neutral=test_candidate(f,parts,m,wp,c,geometry_only=True)
 # Generated exact Camaro cushion/back source, same grid topology as R8.
 s=(root/'ue/Source/RaceSpectator/RoadCamaroLowSeat.inl').read_text().replace('Camaro','R8')
 # Parse directly in memory, no temp source.
 def seat(key):
  nr,nc=map(int,re.search(r'R8'+key+r'Rows=(\d+), R8'+key+r'Cols=(\d+)',s).groups());g=np.array([list(map(float,g)) for g in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'R8'+key+r'Surface\[\]=\{(.*?)\};',s,re.S)[1])]).reshape(nr,nc,3)
  from road_camaro_lowseat import closed_grid
  v,i=closed_grid(g,[-1,0,0] if key=='Back' else [0,0,-1],2.2 if key=='Back' else 2.);return v[i]
 geom={k:TriangleHash(v,cell=5.) for k,v in [('hard',merged(parts,(1,2,3))),('cushion',seat('Cushion')),('back',seat('Back'))]}
 wheel_local=(parts[7]-f['wheel'])@rot_y(14.);knob_local=parts[8]-f['selector'];rows=json.loads((p/'camaro-column-reach-audit.json').read_text());results=[]
 for candidate in [x for x in rows if x['pass_ik']][:1]:
  dx,dz,lean=[candidate[k] for k in ('dx','dz','lean')];testres=[]
  for t in [candidate['tests'][0],candidate['tests'][2],candidate['tests'][3]]:
   gate=t['gate'];roll=t['roll'];B=rot_y(lean if gate is not None else 0.);hp=h+rest['spine_lower']-B@rest['spine_lower'];ps=dict(neutral);upper=lambda n:hp+B@rest[n]
   for n in ('spine_lower','spine_upper','chest'):ps[n]=(B,upper(n))
   ps['neck']=(np.eye(3),upper('neck'));ps['head']=(np.eye(3),upper('neck')+rest['head']-rest['neck'])
   Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);C=f['wheel']+np.array([dx,0.,dz]);KQ=np.eye(3);KC=f['selector']
   if gate is not None:
    base=np.array([1.1,0.,-10.]);u=np.array([gate[0]-1.1,gate[1],0.]);u[2]=np.sqrt(max(0.,np.dot(base,base)-np.dot(u,u)));KQ=align(-base,u);KC=f['selector']+base+u
   feasible=True
   for side in ('R','L'):
    if gate is not None and side=='L':j,q,g=kp,KQ,KC
    else:j,q,g=wp[side]['wheel_local_joints'],Q,C
    grip={n:(q@np.asarray(v['rotation_from_reference']),g+q@np.asarray(v['position_cm'])) for n,v in j.items()};wr,w=grip['hand_'+side];choices=[]
    for pro in (0.,5.,8.):
     if pro>5 and (gate is None or side!='L'):continue
     for pole in (-.45,-.2,.12):
      r=arm_pose(rest,side,hp,B,w,wr,pro,pole,-.42)
      if r is not None:choices.append(r)
    if not choices:feasible=False;break
    r=min(choices,key=lambda x:x[1]);ps.update(r[0]);ps.update(grip)
   if not feasible:testres.append(dict(roll=roll,gate=gate,fail='arm'));continue
   v=deform_skin(m,ps);tri=v[m.triangles];wc=wheel_local@Q.T+C;kc=knob_local@KQ.T+KC
   counts={k:len(g.intersection_pairs(tri)) for k,g in geom.items()}
   for k,a in [('wheel',wc),('knob',kc)]:counts[k]=len(TriangleHash(a,cell=5.).intersection_pairs(tri))
   names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];detail={}
   for k in ('hard','back'):
    pairs=geom[k].intersection_pairs(tri)
    if len(pairs):
     ii=np.unique(np.asarray(pairs)[:,0]);vv=v[m.triangles[ii]];nn,nnc=np.unique(dom[m.triangles[ii]],return_counts=True);detail[k]=dict(box=[vv.min(axis=(0,1)).tolist(),vv.max(axis=(0,1)).tolist()],bones=dict(zip(nn.tolist(),nnc.tolist())))
   testres.append(dict(roll=roll,gate=gate,counts=counts,detail=detail))
  results.append(dict(dx=dx,dz=dz,lean=lean,results=testres));print(dx,dz,lean,'sum',[sum(x.get('counts',{}).values()) for x in testres],flush=True)
 path=p/'camaro-column-hit-detail-corrected.json';path.write_text(json.dumps(results,indent=2))
if __name__=='__main__':main()
