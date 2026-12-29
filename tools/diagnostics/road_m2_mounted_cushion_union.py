"""M2 candidate cushion supported by all measured mounted pressure / transfer skin envelope."""
from road_m2_mounted_pedals import *
from road_db11_transfer_union_mold import direct_fullcell
from road_db11_smooth_transition import lower_lipschitz
from road_db11_molded_seat import support
from road_molded_seat import load_skin,build_molded_grid
from road_db11_smooth_transition import dedup

def main():
 p=Path('target/driver-redesign-20261229');check=json.loads((p/'road-m2-mounted-full-lower-corridor-proof.json').read_text());assert check['pass_hard_corridor'];m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;H=np.array([-36.,-37.,49.2853]);_,parts=load_export(p/'runtime-road-m2-cayman-seat-export/cockpit.txt.fit-export.03.bin');trim,_=make_pocket(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],trim]),5.);proof=json.loads((p/'road-m2-mounted-pedal-travel-proof.json').read_text());pd=proof['pedals'];ns=np.array(m.names);names=ns[m.joints];legs=[x+'_'+s for s in ('R','L')for x in ('thigh','shin','foot')];aff=np.sum(np.isin(names,legs)*m.weights,axis=1)>.000001;lo=np.sum(np.isin(names,['pelvis']+legs)*m.weights,axis=1)>.99999;mt=m.triangles[np.any(aff[m.triangles],axis=1)&~np.all(lo[m.triangles],axis=1)];ii,jj=np.unique(mt,return_inverse=True);jj=jj.reshape(-1,3);assert len(mt)==186
 def ank(k,t):
  rs=pd[str(k)];i=min(19,int(t*20));u=t*20-i;return np.array(rs[i]['ankle'])*(1-u)+np.array(rs[i+1]['ankle'])*u,rs[0]['pitch']
 def leg(s,A,p):
  h=H+r['thigh_'+s];k,_=chain(h,A,np.array([0,-.12 if s=='R'else .12,1.]),43.5,43.);return {f'thigh_{s}':(align(r[f'shin_{s}']-r[f'thigh_{s}'],k-h),h),f'shin_{s}':(align(r[f'foot_{s}']-r[f'shin_{s}'],A-k),k),f'foot_{s}':(rot_y(-p),A)}
 park=np.array(check['park']);_,pitch=ank(0,0.);safe=check['safe'];sm=lambda t:np.clip(t,0,1)**2*(3-2*np.clip(t,0,1));seq=[(ank(2,0.),(park,pitch)),(ank(2,.7075),ank(0,1.)),(ank(2,.6091),(park,pitch))]
 for k in (1,2):
  for t in (0.,1.):seq.append((ank(k,t),(park,pitch)))
 for k in (0,1,2):
  for t in np.linspace(0,1,21):seq.append((ank(2,0.)if k==0 else ank(k,t),ank(0,t)if k==0 else (park,pitch)))
 for pr in (0.,1.):
  g,gp=ank(2,pr);b,bp=ank(1,pr)
  for t in np.linspace(0,1,21):
   u=sm((t-.25)/.5);x=g[0]+(safe-g[0])*sm(t/.25)if t<.25 else safe+(b[0]-safe)*sm((t-.75)/.25)if t>.75 else safe;A=np.array([x,g[1]+(b[1]-g[1])*u,g[2]+(b[2]-g[2])*u]);seq.append(((A,gp+(bp-gp)*u),(park,pitch)))
 for u in np.linspace(0,1,11):
  a,ap=ank(0,0.);seq.append((ank(2,0.),(park+(a-park)*sm(u),ap)))
 assert len(seq)==len(check['rows']);mixed=[]
 for i,(L,R) in enumerate(seq):
  B=np.eye(3)
  if i<3:
   log=(p/'runtime-road-gtr-m2-loaded-skin'/f'cockpit.txt.m2-{("neutral","hold","return")[i]}').read_text();pitch0=float(re.search('inertial_pitch_deg=('+NUM+')',log)[1]);ly=float(re.search('load_y=('+NUM+')',log)[1]);B=rot_y(-pitch0)@axis_rot([1.,0.,0.],-float(np.clip(-ly*.12,-1.8,1.8)))
  ps={'pelvis':(np.eye(3),H+r['pelvis']),'spine_lower':(B,H+r['spine_lower'])};ps.update(leg('L',*L));ps.update(leg('R',*R));mixed.append(skin_subset(m,ii,ps)[jj])
 np.save(p/'road-m2-mounted-waist-mixed-skins.npy',np.asarray(mixed,dtype=np.float32));lower=np.load(p/'road-m2-mounted-mixed-lower-skins.npy',mmap_mode='r');assert len(lower)==len(mixed);orig=[load_skin(p/'runtime-road-seat-exact-skin'/f'cockpit.txt.skin-export-m2-{n}.bin')for n in ('neutral','hold','return')];lo=np.array([-65.,-63.,28.]);hi=np.array([0.,-12.,55.]);crop=lambda t:t[np.all(t.max(1)>=lo,axis=1)&np.all(t.min(1)<=hi,axis=1)];union=dedup(np.concatenate([crop(np.asarray(lower).reshape(-1,3,3)),crop(np.asarray(mixed).reshape(-1,3,3))]));body=TriangleHash(union,3.);print('exact cushion cropped union',len(union),'samples',len(lower),'waist mixed',len(mt),flush=True)
 src=Path('ue/Source/RaceSpectator/RoadM2MoldedSeat.inl').read_text();mount=Path('ue/Source/RaceSpectator/RoadM2MoldedSeatMounts.inl').read_text();old=read_grid(src,'M2MoldedCushion');X=old[:,:,0];Y=old[:,:,1];cap=np.full(X.shape,np.inf);anchor=old[:,:,2].copy();
 for i in range(X.shape[0]):
  for j in range(X.shape[1]):
   x,y=X[i,j],Y[i,j];q=[z for z in body.vertical_hits(x,y) if 28.<z<55.]
   if q:
    cap[i,j]=min(q)-.085
    if H[0]-17.<x<H[0]+24. and abs(y-H[1])<17.:anchor[i,j]=max(anchor[i,j],min(44.,cap[i,j]))
 initial=build_molded_grid(X,Y,np.zeros_like(X),2,cap,anchor);new,diag=direct_fullcell(initial,body,union);new=lower_lipschitz(new,2,.95);v,i=closed_grid(new,[0,0,-1],4.);t=v[i];oldv,oldi=closed_grid(old,[0,0,-1],4.);prior=oldv[oldi];g0=read_grid(src,'M2MoldedBase');bmin=float(g0[:,:,2].min()-15.3);C=g0[:,:,0];Y=g0[:,:,1];under=np.array([[np.interp(x,new[:,0,0],[np.interp(y,row[:,1],row[:,2])for row in new])-4. for x,y in zip(cx,cy)]for cx,cy in zip(C,Y)]);zbase=min(34.4,float(under.min())-.2);base=g0.copy();base[:,:,2]=zbase;vb,ib=closed_grid(base,[0,0,-1],zbase-bmin);bt=vb[ib];rail=[]
 for y in (-44.,-30.):
  xx=np.linspace(-48.,-20.,18);yy=np.linspace(y-1.7,y+1.7,4);q=np.zeros((len(xx),len(yy),3))
  for i,x in enumerate(xx):
   for j,y0 in enumerate(yy):z=float(np.interp(x,new[:,0,0],[np.interp(y0,row[:,1],row[:,2])for row in new]))-4.;q[i,j]=[x,y0,z+.015]
  rv,ri=closed_grid(q,[0,0,-1],1.);rv[len(q.reshape(-1,3)):,2]=zbase-.04;rail.append(rv[ri])
 rail=np.concatenate(rail);cs=np.concatenate([bt,t,rail]);summary=dict(fullcell=diag,new_body=len(body.intersection_pairs(cs)),new_hard=len(hard.intersection_pairs(cs)),base_top=zbase,base_bottom=bmin,cushion_min_top=float(new[:,:,2].min()),max_local_lower_cm=float((old[:,:,2]-new[:,:,2]).max()),support=[support(np.concatenate([lower[i],mixed[i]]),t,H,'Cushion')for i in (0,1,2,3,4,5,6)],old_support=[support(x,prior,H,'Cushion')for x in orig]);print(summary,flush=True);(p/'road-m2-mounted-cushion-union-proof.json').write_text(json.dumps(summary,indent=2));
 if summary['new_body']or summary['new_hard']or zbase<25. or any(x['face_area_cm2']<100 for x in summary['support']):return
 # Back/head and rigid upper mount bytes remain untouched; lower physical base/rails support the exact new cushion.
 def replace(src,key,g):return re.sub(r'('+key+r'Surface\[\]=\{).*?(\};)',lambda m:m[1]+'\n'+'\n'.join('    FVector('+','.join(f'{v:.7f}'for v in q)+'),'for q in g.reshape(-1,3))+'\n'+m[2],src,count=1,flags=re.S)
 src=replace(replace(src,'M2MoldedCushion',new),'M2MoldedBase',base);src=re.sub(r'M2MoldedBaseThickness=[^;]+;',f'M2MoldedBaseThickness={zbase-bmin:.7f};',src);mount=re.sub(r'(M2MoldedBaseRailsTriangles\[\]=\{).*?(\};)',lambda m:m[1]+'\n'+'\n'.join('    FVector('+','.join(f'{v:.7f}'for v in q)+'),'for q in rail.reshape(-1,3))+'\n'+m[2],mount,count=1,flags=re.S);(p/'RoadM2MountedCushionCandidate.inl').write_text(src);(p/'RoadM2MountedCushionMounts.inl').write_text(mount)
if __name__=='__main__':main()


