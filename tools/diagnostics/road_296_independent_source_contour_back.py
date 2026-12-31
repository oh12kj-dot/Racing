"""Single independent source-contoured 296 back mold; no arbitrary old wing retreat."""
from road_296_camaro_actual_lowseat_depth_area import surface,support
from road_molded_seat import build_molded_grid,seat_mesh,load_skin,clip_polygon
from road_db11_smooth_transition import lower_lipschitz,dedup
from road_roof_seat_pose import *
from road_camaro_lowseat import closed_grid

def main():
 p=Path('target/driver-redesign-20261229');H=np.array([-9.,-37.,40.35]);src=Path('ue/Source/RaceSpectator/Road296LowSeat.inl').read_text();old=surface(src,'F296Back');sh=old.shape;v,i=closed_grid(old,[-1,0,0],2.2);prior=v[i];fg=prior[np.all(i<sh[0]*sh[1],axis=1)]
 skins=list(np.load(p/'296-lower-clock-exact-body-skins.npy'));skins.append(load_skin(p/'runtime-road-bounded-reach-actual/cockpit.txt.skin-export-first-bad-20.bin'))
 lo=np.array([-90.,-65.,20.]);hi=np.array([5.,-10.,99.]);crop=lambda t:t[np.all(t.max(1)>=lo,axis=1)&np.all(t.min(1)<=hi,axis=1)];u=dedup(np.concatenate([crop(t)for t in skins]));body=TriangleHash(u,3.);rear=TriangleHash(u[:,:,[1,2,0]],3.);_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.13.bin');hard=TriangleHash(merged(parts,(1,2,3)),5.)
 # Source BackAt contour, exact source Z spans and authored tapered width.
 # New center profile from same adult posterior (not arbitrary old rays),
 # and full width source cross section (never extrapolated around arm rays).
 T=np.clip((old[:,0,2]-32.)/62.,0.,1.);ease=lambda x:np.clip(x,0,1)**2*(3-2*np.clip(x,0,1));ws=13.6+9.4*np.exp(-((T-.46)/.34)**2)-6.2*ease((T-.77)/.23);Z=old[:,:,2].copy();Y=H[1]+ws[:,None]*np.linspace(-1,1,sh[1]);caps=np.full(Z.shape,np.inf);center=[]
 for i,z in enumerate(Z[:,0]):
  q=[]
  for y in H[1]+np.array([-2.,0.,2.]):
   hit=rear.vertical_hits(y,z);q.extend(float(x)for x in hit if -90.<x<H[0]+4.)
  center.append(min(q)-.10 if q else np.nan)
  for j,y in enumerate(Y[i]):
   hit=rear.vertical_hits(y,z);q=[x for x in hit if -90.<x<H[0]+4.]
   if q:caps[i,j]=min(q)-.08
 center=np.asarray(center);ok=np.isfinite(center);assert ok.sum()>5;center=np.interp(Z[:,0],Z[ok,0],center[ok]);center=np.convolve(np.pad(center,2,mode='edge'),[.1,.2,.4,.2,.1],mode='valid')
 U=np.broadcast_to(np.linspace(-1,1,sh[1]),Z.shape);d=np.maximum(0.,1.-abs(U)**(2/.60))**(.72/2);amp=(4.4+3.5*np.exp(-((T-.45)/.32)**2)[:,None]*U*U)*d+4.4*U*U-4.4;anchor=center[:,None]+amp
 g=build_molded_grid(np.zeros_like(Z),Y,Z,0,caps,anchor);g=lower_lipschitz(g,0,1.10)
 # A single exact constrained projection; no repeated adjustment or broad
 # search. Full mixed actual and alternate skins included.
 g,nt,proj=seat_mesh(g,0,2.2,body,u,.75);g=lower_lipschitz(g,0,1.10);v,i=closed_grid(g,[-1,0,0],2.2);nt=v[i];new_front=nt[np.all(i<sh[0]*sh[1],axis=1)];nh=TriangleHash(nt,3.)
 support_old=[support(x,fg,H)for x in skins];support_new=[support(x,new_front,H)for x in skins]
 report=dict(source='RoadAdd4.h Seat/BackAt width and superellipse relative front projection; seated actual posterior center, no OEM CAD',source_relative_width_cm=[float(ws.min()),float(ws.max())],max_relative_projection_cm=float(amp.max()),old_extrapolated_projection_max_cm=float((old[:,:,0]-old[:,sh[1]//2,0,None]).max()),back_union_crossings=len(body.intersection_pairs(nt)),hard_crossings=len(hard.intersection_pairs(nt)),per_case=[len(nh.intersection_pairs(x))for x in skins],projection=proj,support_old=support_old,support_new=support_new,bounds=[nt.reshape(-1,3).min(0).tolist(),nt.reshape(-1,3).max(0).tolist()],max_adjacent_x_cm=float(max(abs(np.diff(g[:,:,0],axis=0)).max(),abs(np.diff(g[:,:,0],axis=1)).max())),pass_static=False)
 # No passing claim if significant support lost. A viable source profile
 # should maintain meaningful support across every retained state.
 ok=report['back_union_crossings']==report['hard_crossings']==0 and min(x['face_area_cm2']for x in support_new)>=100. and all(y['face_area_cm2']>=.60*x['face_area_cm2']for x,y in zip(support_old,support_new));report['pass_static']=bool(ok)
 (p/'296-independent-source-contour-back-screen.json').write_text(json.dumps(report,indent=2));print(report,flush=True)
 if not ok:return
 ss='\n'+'\n'.join('    FVector('+','.join(f'{v:.7f}'for v in q)+'),'for q in g.reshape(-1,3))+'\n';(p/'Road296IndependentSourceContourCandidate.inl').write_text(re.sub(r'(F296BackSurface\[\]=\{).*?(\};)',lambda m:m[1]+ss+m[2],src,count=1,flags=re.S))
if __name__=='__main__':main()
