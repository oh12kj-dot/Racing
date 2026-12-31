"""Flare ground-mounted carbon-seat and pedal plate exact candidate."""
from gt3_style1_4_grounded_package import *
from road_camaro_lowseat import closed_grid
from road_molded_seat import smooth_shape,pair_relief
from road_supra_mounted_pedals import box,rod
def main():
 st=1;d=json.loads((p/'gt3-style1-paired-final-brake-all-proof.json').read_text());assert d['pass_all']
 H=np.asarray(d['H']);W=np.asarray(d['W']);q=json.loads((p/'gt3-style1-mounted-pedal-final-brake-proof.json').read_text());floor=q['floor'];_,_,W0,A,Sc,g=read_gt3(p/'runtime-gt3-allfit-export/cockpit.allfit.1.bin');hardgeo=np.concatenate([g[k]for k in ('body','glass','roll_cage','cabin_sill_join')]);hard=TriangleHash(hardgeo,5.);shell=TriangleHash(g['body'],5.)
 z=np.load(p/'gt3-style1-paired-final-brake-all-skins.npz');L=z['lower'];U=z['upper'];neutral=z['neutral'];t=np.concatenate([L.reshape(-1,3,3),U.reshape(-1,3,3)]); lo=H+[-44,-24,-17];hi=H+[30,24,78];rgn=lambda v,a,b:v[np.all((v.max(1)>=a)&(v.min(1)<=b),axis=1)];t=rgn(t,lo,hi);t=np.unique(t.reshape(-1,9),axis=0).reshape(-1,3,3);cbody=rgn(t,H+[-18,-23,-16],H+[30,23,20]);bbody=rgn(t,H+[-44,-23,-2],H+[0,23,75]);cb=TriangleHash(cbody,3.);bh=TriangleHash(bbody,3.);rear=TriangleHash(bbody[:,:,[2,1,0]],3.)
 u=np.linspace(-1,1,25);xs=np.linspace(H[0]-16,H[0]+25,30);X,V=np.meshgrid(xs,u,indexing='ij');Y=H[1]+(20.0-1.5*np.abs((X-H[0]-4.5)/20.5)**4)*V
 cap=np.full(X.shape,np.inf);anchor=H[2]-11.+.05*(X-H[0])+1.8*V**4
 for i in range(len(xs)):
  for j in range(len(u)):
   h=cb.vertical_hits(X[i,j],Y[i,j]);h=h[(h>=floor)&(h<H[2]+20.)]
   if len(h):cap[i,j]=h[0]-.09;anchor[i,j]=min(cap[i,j],max(anchor[i,j],min(H[2]-3.,cap[i,j])))
 C=np.stack([X,Y,smooth_shape(anchor,cap)],-1)
 def backgrid(zs,widths,head=False):
  Z,V=np.meshgrid(zs,u,indexing='ij');Y=H[1]+widths[:,None]*V;cap=np.full(Z.shape,np.inf);cen=[]
  for i,z0 in enumerate(zs):
   for j,y in enumerate(Y[i]):
    hh=rear.vertical_hits(z0,y);hh=hh[(hh>=H[0]-44)&(hh<=H[0])]
    if len(hh):cap[i,j]=hh[0]-(.85 if head else .1)
   cen.append(np.min(cap[i,10:15]))
  cen=np.array(cen);ok=np.isfinite(cen);cen=np.interp(zs,zs[ok],cen[ok]);anchor=cen[:,None]+(1.0 if head else 2.3)*V**2
  return np.stack([smooth_shape(anchor,cap),Y,Z],-1)
 zs=np.linspace(H[2]-9.,H[2]+46.,31);T=np.linspace(0,1,len(zs));B=backgrid(zs,19.5-7*T*T+3*np.exp(-((T-.75)/.2)**2))
 zs=np.linspace(H[2]+44.,H[2]+66.,16);HD=backgrid(zs,np.full(len(zs),12.),True)
 def emit(name,grid,axis,thick,body,bhash,bottom=None):
  dd=-np.eye(3)[axis];v,ix=closed_grid(grid,dd,thick)
  if bottom is not None:v[len(v)//2:,2]=bottom
  t=v[ix];pairs=bhash.intersection_pairs(t);rel=np.zeros(np.prod(grid.shape[:2]))
  for a,b in pairs:
   delta=pair_relief(t[a],body[b],axis)+.06
   for j in ix[a]%len(rel):rel[j]=max(rel[j],delta)
  grid=grid.copy();grid[:,:,axis]-=rel.reshape(grid.shape[:2]);v,ix=closed_grid(grid,dd,thick)
  if bottom is not None:v[len(v)//2:,2]=bottom
  tt=v[ix];h=bhash.intersection_pairs(tt);hh=hard.intersection_pairs(tt);n=np.unique(neutral.reshape(-1,3),axis=0);nt=TriangleHash(tt,3.);close=[]
  for pos in n:
   if abs(pos[1]-H[1])>14:continue
   if not ((H[0]-15<pos[0]<H[0]+20 and pos[2]<H[2])if name=='Cushion'else (pos[0]<H[0]-4 and H[2]-6<pos[2]<H[2]+48)):continue
   cand=nt.query(pos-.31,pos+.31)
   if len(cand):close.append(float(point_surface_dist(pos[None],tt[cand])[0]))
  rec=dict(body=len(h),hard=len(hh),relief=float(rel.max()),support_count=sum(x<=.3 for x in close),min_gap=min(close,default=99.),bounds=[tt.min((0,1)).tolist(),tt.max((0,1)).tolist()],min_thickness=float(np.min(grid[:,:,2]-bottom))if bottom else thick);print(name,rec,flush=True);return grid,tt,rec
 C,CT,cr=emit('Cushion',C,2,2.,cbody,cb,floor+.35)
 B,BT,br=emit('Back',B,0,2.,bbody,bh)
 HD,HT,hr=emit('Head',HD,0,1.7,bbody,bh)
 # Grounded true narrow pedal plate: exact shell ray support, 2.2cm
 # carbon floor pan max thickness distinct from original artificial floor.
 xs=np.linspace(H[0]+41.,max(x['pv'][0]for x in q['layout'].values())+4.,23);ys=np.linspace(H[1]-16.,H[1]+16.,17);X,Y=np.meshgrid(xs,ys,indexing='ij');Z=np.full(X.shape,floor);grid=np.stack([X,Y,Z],-1);v,ix=closed_grid(grid,[0,0,-1],.15);bottom=[];missing=[]
 for x,y in zip(X.ravel(),Y.ravel()):
  zz=shell.vertical_hits(x,y);zz=zz[(zz>=5.)&(zz<=floor+.2)]
  if not len(zz):missing.append([float(x),float(y)]);bottom.append(floor-.15)
  else:bottom.append(float(max(zz))+.05)
 v[len(v)//2:,2]=bottom;FT=v[ix];fr=dict(hard=len(hard.intersection_pairs(FT)),min_thickness=float(floor-np.max(bottom)),missing=len(missing),body=len(TriangleHash(np.unique(rgn(L.reshape(-1,3,3),FT.min((0,1))-.1,FT.max((0,1))+.1).reshape(-1,9),axis=0).reshape(-1,3,3),3.).intersection_pairs(FT)));print('floor',fr,flush=True)
 # Low carbon seat mounts rail (source shell sampled). Seat underside at
 # floor+.35; mounts must bridge exact floor, not floating.
 rail=[];mr={}
 for yy in (H[1]-13.,H[1]+13.):
  xs=np.linspace(H[0]-12,H[0]+19,18);ys=np.linspace(yy-1.4,yy+1.4,5);X,Y=np.meshgrid(xs,ys,indexing='ij');grid=np.stack([X,Y,np.full(X.shape,floor+.36)],-1);v,ix=closed_grid(grid,[0,0,-1],1.);bot=[]
  for x,y in zip(X.ravel(),Y.ravel()):
   hh=shell.vertical_hits(x,y);hh=hh[(hh>=5)&(hh<=floor+.2)];bot.append(float(max(hh))+.05 if len(hh)else floor-.2)
  v[len(v)//2:,2]=bot;T=v[ix];mr[str(yy)]={'hard':len(hard.intersection_pairs(T)),'body':len(cb.intersection_pairs(T)),'min_height':float(floor+.36-max(bot))};rail.append(T)
 rails=np.concatenate(rail);print('rails',mr,flush=True)
 result=dict(cushion=cr,back=br,head=hr,floor=fr,rails=mr,union_faces=len(t),limitations='Static measured carbon racing seat and pedal plate, not homologation; harness and interior trim remain separate.')
 (p/'gt3-flare-seated-interior-first-proof.json').write_text(json.dumps(result,indent=2));np.savez_compressed(p/'gt3-flare-seated-interior-first.npz',cushion=CT,back=BT,head=HT,floor=FT,rails=rails)
if __name__=='__main__':main()
