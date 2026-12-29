"""V17 FL5 direct hand-to-knob grasp on actual H-gate lever mesh.
Observed gate is rigidly rotated around authored shaft; no simulated clutch
input or control geometry edits. Independent exact finger search and self gate.
"""
from road_exact_glove_fit import *

def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',type=Path,required=True);ap.add_argument('--diagnostic-two-palm',action='store_true');args=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);rest=m.rest;fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');f=fits[7];_,parts=load_export(p/'runtime-road-v2-fit-export-null/cockpit.txt.fit-export.07.bin');selector=f['selector'];pivot=selector+np.array([1.10,0.,-10.]);knob=np.array([5.750,-4.100,62.107]);stroke=align(selector-pivot,knob-pivot);geo=(parts[8]-selector)@stroke.T+knob;geom=TriangleHash(geo,cell=1.5);h=f['H'];R=rot_y(7.);side='R';hn='hand_R';up=lambda n:h+R@rest[n];cl=up('clavicle_R');sh=up('upperarm_R');U=unit(rest['finger_2_1_R']-rest[hn]);V0=unit(rest['finger_3_1_R']-rest['finger_0_1_R']);V=unit(V0-U*np.dot(U,V0));N=np.cross(U,V);ref=np.column_stack([U,V,N]);ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];pt=m.triangles[np.all(dom[m.triangles]==hn,axis=1)];ids,ix=np.unique(pt,return_inverse=True);ix=ix.reshape(-1,3);local=m.vertices[dom==hn]-rest[hn];opts=[];rejections={};bestcross=999999;closest=None
 def reject(k):rejections[k]=rejections.get(k,0)+1
 approach=unit(knob-sh);upnormal=unit(np.array([0.,0.,1.])-approach*approach[2]);
 for angle0 in (25,38,50):
  k=math.radians(angle0);u=approach*math.cos(k)+upnormal*math.sin(k);n=upnormal*math.cos(k)-approach*math.sin(k);v=unit(np.cross(n,u));D=np.column_stack([u,v,n])@ref.T
  for anchorU in (5.3,7.,8.2):
   q=local[(abs(local@U-anchorU)<1.1)&(abs(local@V)<2.)]
   if not len(q):continue
   a0=rest[hn]+q[np.argmin(q@N)];radius=1/math.sqrt(sum((stroke.T@n/np.array([3.01,3.16,3.36]))**2));
   for off in (0,.35,.70,1.05):
    pad=knob+n*(radius+.08+off);w=pad+D@(rest[hn]-a0);base={n0:(D,w+D@(rest[n0]-rest[hn])) for n0 in rest if n0==hn or n0.endswith('_R') and n0.startswith(('finger_','thumb_'))};vv=skin_subset(m,ids,base);cc=len(geom.intersection_pairs(vv[ix]));near=geom.query(vv.min(0)-1,vv.max(0)+1)
    bestcross=min(bestcross,cc)
    if cc or not len(near):reject("palm_crossing" if cc else "no_surface");continue
    ds=point_surface_dist(vv,geo[near]);ct=int((ds<.3).sum());arms=[]
    for pro in (0,5):
     shoulder=cl+axis_rot(R@np.array([0,0,1]),pro)@(sh-cl)
     for pole in (-.45,-.2,.12):
      sol=bounded_chain(shoulder,w,np.array([-.42,-pole,-1]),33.9,27.2)
      if sol and sol[2]<=145 and sol[3]<=.3:arms.append((angle(w-sol[1],D@U),sol[2],sol[3]))
    if not arms:reject('arm_limit')
    elif min(arms)[0]>45:reject('wrist_limit')
    elif ct<3:reject('contact_under3')
    if arms and ct>0 and (closest is None or ct>closest[0]):closest=(ct,min(arms),angle0,anchorU,off,float(ds.min()))
    if arms and min(arms)[0]<=45 and ct>=(2 if args.diagnostic_two_palm else 3):opts.append((-ct+off*.5+.1*min(arms)[0],D,w,base,angle0,anchorU,off,ct,min(arms),pad,float(ds.min())))
 if not opts:
  print('No physically feasible knob palm',rejections,'best crossings',bestcross,'closest',closest)
  with args.out.open('x',encoding='utf-8') as fo:json.dump({'status':'no feasible palm candidate','rejections':rejections,'min_palm_crossings':bestcross,'closest_within_arm':closest,'knob_center_cm':knob.tolist()},fo,indent=2)
  return
 _,D,w,base,ang,au,off,ct,arm,pad,gap=min(opts,key=lambda q:q[0]);print('knob palm candidate',ang,au,off,'near',ct,'arm',arm,'gap',gap,flush=True);found=[];wide=D@V
 for label,digits in [(name,[f'finger_{j}_{i}_R' for i in (1,2,3)]) for j,name in enumerate(('little','ring','middle','index'))]+[('thumb',[f'thumb_{i}_R' for i in (1,2,3)])]:
  opts0=digit(m,rest,geom,(D,w),'R',digits,wide,base,True,True);# Relevant thumb/index/middle contact; ring/little relaxed, not forced on knob.
  if label in ('little','ring'):
   opts0=sorted(opts0,key=lambda z:100*z[1]+.05*sum(abs(x) for x in z[4]))
  found.append((label,digits,opts0));print(label,opts0[0][:5],flush=True)
 # Coupled exact finger interior intersections, beam width12.
 meshsets=[];hashsets=[]
 for _,digits,candidates in found:
  q=m.triangles[np.all(np.isin(dom[m.triangles],digits),axis=1)];i0,j0=np.unique(q,return_inverse=True);j0=j0.reshape(-1,3);arr=[]
  for cand in candidates:
   ps=dict(base);ps.update(cand[5]);arr.append(skin_subset(m,i0,ps)[j0])
  meshsets.append(arr);hashsets.append([TriangleHash(z,cell=1.) for z in arr])
 cache={};beam=[(0.,{},0)]
 for j in [4,3,2,1,0]:
  options=[]
  for score,sel,selfn in beam:
   for b0,cand in enumerate(found[j][2]):
    add=0
    for i,a0 in sel.items():
     key=(i,a0,j,b0)
     if key not in cache:cache[key]=len(hashsets[i][a0].intersection_pairs(meshsets[j][b0]))
     add+=cache[key]
    new=dict(sel);new[j]=b0; local_score=cand[0] if j>=2 else 100*cand[1]+.05*sum(abs(x) for x in cand[4]);options.append((score+local_score+add*100,new,selfn+add))
  beam=sorted(options,key=lambda z:z[0])[:12]
 combo=beam[0];ps=dict(base);angles={};contacts={}
 for i,(label,digits,candidates) in enumerate(found):
  b0=candidates[combo[1][i]];ps.update(b0[5]);angles[label]=b0[4]
 for label,nn in [('palm',[hn])]+[(label,digits) for label,digits,_ in found]:
  ids0=np.flatnonzero(np.isin(dom,nn));v=skin_subset(m,ids0,ps);near=geom.query(v.min(0)-2,v.max(0)+2);ds=point_surface_dist(v,geo[near]) if len(near) else np.full(len(v),10.);contacts[label]={'vertex_count':len(ids0),'near_le_0_3':int((ds<=.3).sum()),'min_gap_cm':float(ds.min())}
 # Palm support patch area: actual triangle sample centroids/vertices near
 # control surface. No pressure or signed-depth claim.
 vi,ti=np.unique(pt,return_inverse=True);pv=skin_subset(m,vi,ps);ptri=pv[ti.reshape(-1,3)];pcent=ptri.mean(axis=1);pnear=geom.query(pcent.min(0)-2,pcent.max(0)+2);dd=point_surface_dist(pcent,geo[pnear]);area=.5*np.linalg.norm(np.cross(ptri[:,1]-ptri[:,0],ptri[:,2]-ptri[:,0]),axis=1);patch_area=float(area[dd<=.3].sum());
 tri=m.triangles[np.all(np.isin(dom[m.triangles],list(ps)),axis=1)];i,j=np.unique(tri,return_inverse=True);v=skin_subset(m,i,ps);wc=len(geom.intersection_pairs(v[j.reshape(-1,3)]));out=dict(knob_center_cm=knob.tolist(),body_shift_lean_deg=7,palm_angle_deg=ang,palm_anchor_U_cm=au,palm_offset_cm=off,palm_triangle_centroid_near_area_cm2=patch_area,palm_triangle_centroid_near_count=int((dd<=.3).sum()),arm=list(arm),whole_glove_crossings=int(wc),digit_self_crossings=int(combo[2]),contacts=contacts,angles=angles,knob_local_joints={n:dict(rotation_from_reference=(stroke.T@D).tolist(),position_cm=(stroke.T@(v-knob)).tolist()) for n,(D,v) in ps.items()});print('FINAL',wc,combo[2],contacts,flush=True)
 with args.out.open('x',encoding='utf-8') as fo:json.dump(out,fo,indent=2)
if __name__=='__main__':main()
