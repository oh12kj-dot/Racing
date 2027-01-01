"""M2/Cayman exact 17/27cm toe-board core vs cowl-side thin closure package.
One bounded static feasibility hypothesis; OEM pedal structural shapes and installed metric depth are not proven.
"""
from road_m2_cayman_gas_contact import *

def main():
 p=Path.cwd()/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;fits=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'));base=p/'runtime-road-m2-cayman-seat-export';ns=np.array(m.names);names=ns[m.joints];dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];lower=['pelvis']+[x+'_'+s for s in ('L','R')for x in ('thigh','shin','foot')];ok=np.sum(np.isin(names,lower)*m.weights,axis=1)>.99999;tr=m.triangles[np.all(ok[m.triangles],axis=1)];ids,ix=np.unique(tr,return_inverse=True);ix=ix.reshape(-1,3);sides={};heel={}
 for side in ('R','L'):
  mask=np.sum(np.isin(names,[x+'_'+side for x in ('thigh','shin','foot')])*m.weights,axis=1)>.99999;tt=m.triangles[np.all(mask[m.triangles],axis=1)];si,sj=np.unique(tt,return_inverse=True);sides[side]=(si,sj.reshape(-1,3));rel=m.vertices[dom=='foot_'+side]-r['foot_'+side];heel[side]=rel[(rel[:,0]<8)&(rel[:,2]<rel[:,2].min()+1.2)]
 rows=[]
 for fam,name,end,H in [(3,'M2',75.,np.array([-36.,-37.,49.2853])),(4,'Cayman',85.,np.array([-24.,-37.,49.2853]))]:
  f=fits[fam];_,parts=load_export(base/f'cockpit.txt.fit-export.{fam:02}.bin');part=parts[2].copy();x=part[:,:,0];mask=np.all((abs(x-58)<1e-5)|(abs(x-end)<1e-5),axis=1)&np.all((abs(part[:,:,1])<=69.001)&(part[:,:,2]>=13.999)&(part[:,:,2]<=73.001),axis=1);idx=np.where(mask)[0];assert len(idx)==56 and np.diff(idx).max()==1;d=end-2.-58.;part[mask]=np.where(np.array([True,False,False]),np.where(abs(part[mask]-58)<1e-5,part[mask]+d,part[mask]),part[mask]);newHard=TriangleHash(np.concatenate([parts[1],part,parts[3]]),5.);floor=TriangleHash(part,3.);newParts={k:parts[k]+[d,0,0]for k in (9,10,11)};s=(Path('ue/Source/RaceSpectator')/f'Road{name}MoldedSeat.inl').read_text();mount=(Path('ue/Source/RaceSpectator')/f'Road{name}MoldedSeatMounts.inl').read_text();st=[]
  for n in ('Base','Cushion','Back','Head'):
   pref=name+'Molded'+n;g=read_grid(s,pref);th=float(re.search(pref+r'Thickness=('+NUM+')',s)[1]);D=[0,0,-1]if n in ('Base','Cushion')else[-1,0,0]if fam==3 else[-.866025404,0,-.5];v,i=closed_grid(g,D,th);st.append(v[i])
  for n in ('BaseRails','UpperBridge','HeadPosts'):
   mo=re.search(name+'Molded'+n+r'Triangles\[\]=\{(.*?)\};',mount,re.S)
   if mo:st.append(np.array([list(map(float,x))for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',mo[1])]).reshape(-1,3,3))
  seat=TriangleHash(np.concatenate(st),3.);wl=(parts[7]-f['wheel'])@rot_y(14.);res=[];hardPedals={k:len(newHard.intersection_pairs(v))for k,v in newParts.items()};print(name,'slab',idx[0],idx[-1],'shift',d,'neutral pedal-hardware new hard',hardPedals,flush=True)
  for ev in ('neutral','hold','return'):
   log=p/('runtime-road-gtr-m2-loaded-skin' if fam==3 else 'runtime-road-molded-seat-group')/f'cockpit.txt.{name.lower()}-{ev}';Q,act,err=parse_pose(log.read_text(),r);act['pelvis']=(np.eye(3),H+r['pelvis']);ps=dict(act);rec=dict(event=ev,reference_error=err,pose={});failed=False
   for side in ('R','L'):
    h,k,A=[act[n+'_'+side][1]for n in ('thigh','shin','foot')];B=act['foot_'+side][0];ank=A+[d,0,0];sol=chain(h,ank,np.array([0,-.12 if side=='R' else .12,1.]),43.5,43.)
    if sol is None:failed=True;rec['pose'][side]='reach impossible';continue
    kn,ang=sol;ps.update({f'thigh_{side}':(align(r[f'shin_{side}']-r[f'thigh_{side}'],kn-h),h),f'shin_{side}':(align(r[f'foot_{side}']-r[f'shin_{side}'],ank-kn),kn),f'foot_{side}':(B,ank)});gap=[]
    for pt in heel[side]@B.T+ank:
     z=floor.vertical_hits(pt[0],pt[1]);z=z[(z>=13)&(z<=23)]
     if len(z):gap.append(float(pt[2]-max(z)))
    rec['pose'][side]=dict(knee=ang,ankle=ank.tolist(),heel_min=min(gap,default=-999),heel_near=sum(0<=x<=.3 for x in gap),heel_count=len(gap))
   if not failed:
    t=skin_subset(m,ids,ps)[ix];w=[TriangleHash(wl@Q.T+f['wheel'],2.5)]+[TriangleHash(wl@(rot_y(14)@axis_rot([1,0,0],a)).T+f['wheel'],2.5)for a in (-30.,30.)];si,sj=sides['R'];sl=skin_subset(m,si,ps)[sj];si,sj=sides['L'];sr=skin_subset(m,si,ps)[sj];rec.update(hard=len(newHard.intersection_pairs(t)),seat=len(seat.intersection_pairs(t)),wheel=[len(g.intersection_pairs(t))for g in w],interleg=len(TriangleHash(sl,3.).intersection_pairs(sr)))
   res.append(rec);print(name,rec,flush=True)
  rows.append(dict(family=name,source_slab_faces=idx.tolist(),toe_board_original_depth=end-58.,candidate_depth=2.,candidate_translation=d,neutral_pedal_hard=hardPedals,events=res))
 (p/'road-m2-cayman-cowl-toeboard-package-proof.json').write_text(json.dumps(dict(results=rows,limits='Hypothetical 2cm cabin liner at existing cowl face, no exterior/physics, OEM mounting dimensions unverified; translation retains source part geometry/rod clearance, pedal shapes and hanging mechanisms need separate OEM design. Only three recorded poses, no continuous motion or native validation.'),indent=2))
if __name__=='__main__':main()
