from road_knee_clearance import *
def main():
 root=Path(__file__).resolve().parents[2]; p=root/'target/driver-redesign-20261229';r=p/'runtime-road-camaro-gr86-partition';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);rest=m.rest;fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');f=fits[8];_,parts=load_export(r/'cockpit.txt.fit-export.08.bin');log=(r/'cockpit.txt.gr86-neutral').read_text();Q,pose,err=parse_pose(log,rest)
 names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];legnames=[n+'_'+s for s in ('R','L') for n in ('thigh','shin','foot')];fully=np.sum(np.isin(names[m.joints],legnames)*m.weights,axis=1)>.9999;tri=m.triangles[np.all(fully[m.triangles],axis=1)];ids,ii=np.unique(tri,return_inverse=True);ix=ii.reshape(-1,3);trim=parts[2];u=trim[:,:,1]/(89.12-10.9);h=(trim[:,:,2]-49.83+2.96*u*u)/33.89;xx=22.9+5.17*u*u+7.35*(h-.56)**2+7.42*u**4;fas=np.max(abs(trim[:,:,0]-xx),axis=1)<.002
 wheel=(parts[7]-f['wheel'])@rot_y(14)@Q.T+f['wheel'];wh=TriangleHash(wheel,cell=2.5);hh=TriangleHash(trim,cell=5.);sh=TriangleHash(merged(parts,(1,3)),cell=5.)
 def counts(ps,trh=hh):
  t=skin_subset(m,ids,ps)[ix];pairs=trh.intersection_pairs(t);return t,pairs,int(len(wh.intersection_pairs(t))),int(len(sh.intersection_pairs(t)))
 t,hit,w,s=counts(pose);unique=np.unique(hit[:,1]);print('base trim',len(hit),'unique',len(unique),'fascia pairs',np.sum(fas[hit[:,1]]),'wheel',w,'shell/glass',s,'other bounds',trim[np.unique(hit[~fas[hit[:,1]],1])].reshape(-1,3).min(0),trim[np.unique(hit[~fas[hit[:,1]],1])].reshape(-1,3).max(0),flush=True)
 # Since driver's knee extends into fascia below the binnacle, a recessed
 # lower knee bolster could be moved forward only locally. Determine other
 # remaining source before recommending, not a production mesh edit.
 out=[]
 for ka in (-8.,-12.,-16.,8.,12.,16.):
  # actual R knee is the close wheel knee in UE; rotate around same hip-ankle.
  ps=dict(pose);a,b,c=[n+'_R' for n in ('thigh','shin','foot')];hip,knee,ankle=[pose[n][1] for n in (a,b,c)];k=hip+axis_rot(unit(ankle-hip),ka)@(knee-hip);ps[a]=(align(rest[b]-rest[a],k-hip),hip);ps[b]=(align(rest[c]-rest[b],ankle-k),k)
  tt,hit,w,s=counts(ps);rec=dict(deg=ka,trim_pairs=len(hit),fascia_pairs=int(np.sum(fas[hit[:,1]])),wheel=w,shell=s,knee_delta=(k-knee).tolist())
  out.append(rec);print(rec,flush=True)
 with (r/'exact-v17-gr86-hard-provenance-corrected.json').open('x') as o:json.dump(dict(base_trim=len(counts(pose)[1]),fascia_pairs=int(np.sum(fas[counts(pose)[1][:,1]])),knee_variants=out,details='actual imported skin and RFIT triangles; knee-only candidate, no change to fascia or car'),o,indent=2)
if __name__=='__main__':main()

