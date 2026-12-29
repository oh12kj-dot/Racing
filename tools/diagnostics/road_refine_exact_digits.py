"""Small exact local V17 digit refinement; unchanged other joint positions.
Exports both exact wheel-local position+rotation deltas and full vertex contacts.
No UE run; neutral geometric candidate only.
"""
from road_exact_glove_fit import *

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--family',type=int,choices=(0,7),required=True);p.add_argument('--input',type=Path,required=True);p.add_argument('--out',type=Path,required=True);p.add_argument('--digits',nargs='+',choices=('little','ring','middle','index'),required=True);a=p.parse_args()
 root=Path(__file__).resolve().parents[2];basepath=root/'target/driver-redesign-20261229';m=load_v15(basepath/'driver-crest-v17-anatomical.glb',None);rest=m.rest;f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[a.family];r=json.loads(a.input.read_text())['results'][0];_,parts=load_export(basepath/'runtime-road-v2-fit-export-null'/f'cockpit.txt.fit-export.{a.family:02}.bin');geo=parts[7];gh=TriangleHash(geo,cell=2);Q=rot_y(14.);H=Q@np.array(r['wheel_local_palm_rotation_from_reference']);W=f['wheel']+Q@np.array(r['wheel_local_wrist_cm']);base={'hand_R':(H,W)}
 for d in r['digits'].values():
  for n,v in d['wheel_local_targets_cm'].items():base[n]=(Q@np.array(d['wheel_local_rotation_from_reference'][n]),f['wheel']+Q@np.array(v))
 ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];updates={}
 for label in a.digits:
  dn=list(r['digits'][label]['targets_cm']);aa,b,c=dn;rp=W+H@(rest[aa]-rest['hand_R']);v1=rest[b]-rest[aa];v2=rest[c]-rest[b];U=H@unit(rest['finger_2_1_R']-rest['hand_R']);V=H@unit(rest['finger_3_1_R']-rest['finger_0_1_R']);V=unit(V-U*np.dot(U,V));N=np.cross(U,V);straight=unit(H@v1-N*np.dot(H@v1,N));tri=m.triangles[np.any(np.isin(dom[m.triangles],dn),axis=1)];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3);inter=m.triangles[np.all(np.isin(dom[m.triangles],dn),axis=1)];ii,jj=np.unique(inter,return_inverse=True);jj=jj.reshape(-1,3);others=m.triangles[np.all(np.isin(dom[m.triangles],[n for n in base if n not in dn and n!='hand_R']),axis=1)];i0,j0=np.unique(others,return_inverse=True);oh=TriangleHash(skin_subset(m,i0,base)[j0.reshape(-1,3)],cell=1.);vid=np.flatnonzero(np.isin(dom,dn));rows=[];old=r['digits'][label]['angles_spread_proximal_middle_distal'];ranges=[sorted(set(np.clip(np.array([q-10,q-5,q,q+5,q+10]),lo,hi))) for q,lo,hi in zip(old,(-15,0,0,0),(15,85,110,60))]
  for fan in ranges[0]:
   for mcp in ranges[1]:
    for pip in ranges[2]:
     for dip in ranges[3]:
      ray=unit(axis_rot(N,fan)@straight);axis=unit(np.cross(ray,-N));d0=axis_rot(axis,mcp)@ray;d1=axis_rot(axis,mcp+pip)@ray;d2=axis_rot(axis,mcp+pip+dip)@ray;R0=align(H@v1,d0)@H;R1=align(R0@v2,d1)@R0;R2=align(R1@v2,d2)@R1;b0=rp+R0@v1;c0=b0+R1@v2;ps=dict(base);ps.update({aa:(R0,rp),b:(R1,b0),c:(R2,c0)})
      x=skin_subset(m,ids,ps);wc=len(gh.intersection_pairs(x[ix]));selfn=len(oh.intersection_pairs(skin_subset(m,ii,ps)[jj]));v=skin_subset(m,vid,ps);near=gh.query(v.min(0)-2,v.max(0)+2);ds=point_surface_dist(v,geo[near]) if len(near) else np.full(len(v),10.);ct=int((ds<=.3).sum());rows.append((wc,selfn,float(ds.min()),-ct,(fan,mcp,pip,dip),ps))
  rows.sort(key=lambda z:(z[0],z[1],z[2],z[3]));best=rows[0];base=best[-1];updates[label]={'angles':[float(x) for x in best[4]],'pass_candidates':sum(z[0]==0 and z[1]==0 and z[2]<=.3 for z in rows),'gap_cm':best[2],'wheel_crossings':best[0],'self_crossings':best[1]};print(label,updates[label],flush=True)
 out={};M=np.diag([1.,-1.,1.])
 for side in ('R','L'):
  pose=base if side=='R' else {n[:-1]+'L':(Q@M@Q.T@D@M,f['wheel']+Q@M@Q.T@(v-f['wheel'])) for n,(D,v) in base.items()};tri=m.triangles[np.all(np.isin(dom[m.triangles],list(pose)),axis=1)];i,j=np.unique(tri,return_inverse=True);v=skin_subset(m,i,pose);wc=len(gh.intersection_pairs(v[j.reshape(-1,3)]));contacts={};groups={}
  for lab,nn in [('palm',['hand_'+side])]+[(lab,[n[:-1]+side for n in d['targets_cm']]) for lab,d in r['digits'].items()]:
   ids0=np.flatnonzero(np.isin(dom,nn));v=skin_subset(m,ids0,pose);near=gh.query(v.min(0)-2,v.max(0)+2);ds=point_surface_dist(v,geo[near]) if len(near) else np.full(len(ids0),10.);contacts[lab]={'vertex_count':len(ids0),'near_le_0_3':int((ds<=.3).sum()),'min_gap_cm':float(ds.min())};tt=m.triangles[np.all(np.isin(dom[m.triangles],nn),axis=1)];i0,j0=np.unique(tt,return_inverse=True);groups[lab]=skin_subset(m,i0,pose)[j0.reshape(-1,3)]
  selfc={}
  for i,(lab,t) in enumerate(groups.items()):
   if lab=='palm':continue
   for lab2,t2 in list(groups.items())[i+1:]:
    d=pair_detail(t,t2)
    if d:selfc[lab+'/'+lab2]=d
  out[side]={'wheel_crossings':int(wc),'self':selfc,'contacts':contacts,'wheel_local_joints':{n:{'rotation_from_reference':(Q.T@D).tolist(),'position_cm':(Q.T@(v-f['wheel'])).tolist()} for n,(D,v) in pose.items()}};print(side,'cross',wc,'self',selfc,'contacts',contacts,flush=True)
 with a.out.open('x',encoding='utf-8') as w:json.dump(dict(updates=updates,hands=out),w,indent=2)
if __name__=='__main__':main()
