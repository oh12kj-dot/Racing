"""One coherent Cayman low orthopaedic seat frame and neutral driver station.
Original 178cm V21, actual feet/floor tracks, source roof-necessary H,
analytic steering tilt/reach. Natural elbow circle chosen by real lateral
upper-arm direction, not old inward pole. No runtime source or asset edit.
"""
from gt3_v21_cayman_station_analytic import *
from road_cross_section_transfer import Solver
from formula_ax26_adult_candidate import rod as source_rod
from formula_ax26_native_paddle_exact_audit import match
from road_exact_glove_fit import signed_axis
def leg_pose(N,P,H):
 out=dict(N);ks={}
 for s in 'RL':
  a,b,c=[k+'_'+s for k in ('thigh','shin','foot')];hp=H+r[a];hp0=P[a][1];k0=P[b][1];ank=P[c][1];u=unit(ank-hp);v0=unit(ank-hp0);pole=align(v0,u)@unit(k0-hp0-v0*np.dot(k0-hp0,v0));K,ka=chain(hp,ank,pole,43.5,43.);out[a]=(align(k0-hp0,K-hp)@P[a][0],hp);out[b]=(align(ank-k0,ank-K)@P[b][0],K);ks[s]=ka
 return out,ks
def low_base(body,geo):
 # Actual lower skin envelope at old base mount XY. Keep old real floor
 # tracks. Original generated cushion had 4cm thickness. Structural top
 # must leave that minimum below adult underside, not float above pelvis.
 base=geo['Base'];rails=geo['BaseRails'];track=geo['FloorTracks'];top0=float(base[:,:,2].max());bottom=float(base[:,:,2].min());tracktop=float(track[:,:,2].max());ph=TriangleHash(body,3.)
 pts=np.unique(np.round(np.concatenate([base.reshape(-1,3),rails.reshape(-1,3)])[:,:2],4),axis=0);hits=[]
 for x,y in pts:
  z=ph.vertical_hits(float(x),float(y));z=z[(z>tracktop)&(z<60.)]
  if len(z):hits.append([float(min(z)),float(x),float(y)])
 if not hits:raise ValueError('No actual lower surface over existing frame footprint')
 limiting=min(hits);newtop=limiting[0]-4.0-.25
 if newtop<tracktop+2.:raise ValueError(f'No physically thick base support between floor track {tracktop} and body underside {limiting}')
 bb=base.copy();bb[:,:,2]=bottom+(bb[:,:,2]-bottom)*(newtop-bottom)/(top0-bottom)
 rr=rails.copy();z0,z1=float(rr[:,:,2].min()),float(rr[:,:,2].max());rr[:,:,2]=tracktop+(rr[:,:,2]-z0)*(newtop-tracktop)/(z1-z0)
 proof=dict(old_base_bottom=bottom,old_base_top=top0,source_track_top=tracktop,new_base_top=newtop,new_rail_range=[float(rr[:,:,2].min()),float(rr[:,:,2].max())],minimum_body_raycast=limiting,body_ray_samples=len(hits),source_foam_thickness_cm=4.,support_clearance_cm=.25,base_track_contact=len(TriangleHash(track,3.).intersection_pairs(bb)),rail_base_contact=len(TriangleHash(bb,3.).intersection_pairs(rr)),rail_track_contact=len(TriangleHash(track,3.).intersection_pairs(rr)))
 return bb,rr,proof
def arm_natural(P,B,H,s,wr,w):
 cl,u,l,n=[x+'_'+s for x in ('clavicle','upperarm','forearm','hand')];a=H+B@r[u];cg=H+B@r[cl];span=w-a;d=np.linalg.norm(span);D=unit(span);L1,L2=33.9,27.2;aa=(L1*L1-L2*L2+d*d)/(2*d);radius=np.sqrt(max(0,L1*L1-aa*aa));c=a+aa*D
 if not 6.7<d<61.1:return None
 down=-B@ax;U=unit(down-D*np.dot(down,D));V=unit(np.cross(D,U));lateral=B@Y*(-1 if s=='R'else 1);PA=wr@unit(r['finger_2_1_'+s]-r[n]);Across=wr@unit(r['finger_3_1_'+s]-r['finger_0_1_'+s])
 # Analytic equality candidates on elbow circle. Real mild outward upper
 # arm direction ~5deg; observed road driving abducts to18deg, only use
 # that as a directional prior, existing joint ROM unchanged.
 def roots(vec,bound):
  z=np.array([radius*(U@vec),radius*(V@vec)]);t=bound-(c@vec);n0=np.linalg.norm(z)
  if abs(t)>n0 or n0<1.e-8:return []
  f=np.arctan2(z[1],z[0]);al=np.arccos(np.clip(t/n0,-1.,1.));return [f-al,f+al]
 angles=[0.]+roots(lateral,a@lateral+L1*np.sin(np.radians(5.)))+roots(lateral,a@lateral)+roots(lateral,a@lateral+L1*np.sin(np.radians(18.)))+roots(PA,w@PA-L2*np.cos(np.radians(60.)))
 opts=[]
 for th in angles:
  e=c+radius*(np.cos(th)*U+np.sin(th)*V);ab=(e-a)@lateral;wa=angle(w-e,PA);el=angle(a-e,w-e)
  if ab<-.02 or ab>L1*np.sin(np.radians(18.))+.02 or wa>60.0001 or not 15<=el<=150:continue
  score=abs(ab-L1*np.sin(np.radians(5.)))+.01*e[2]+.005*wa
  ru=align(r[l]-r[u],e-a);rl=align(r[n]-r[l],w-e);along=unit(w-e);RefV=unit(r['finger_3_1_'+s]-r['finger_0_1_'+s]);pp=lambda x:unit(x-along*np.dot(x,along));tw=np.clip(signed_axis(along,pp(rl@RefV),pp(Across)),-70,70);rl=axis_rot(along,tw)@rl;ha=unit(e-a);rn=ru@unit(np.cross(r[l]-r[u],r[n]-r[l]));en=unit(np.cross(e-a,w-e));roll=np.clip(signed_axis(ha,rn,en)-.45*tw,-45,45);ru=axis_rot(ha,roll)@ru
  p0={cl:(B,cg),u:(ru,a),l:(rl,e)};opts.append((score,p0,dict(elbow=el,wrist=wa,outward_cm=float(ab),abduction_proxy_deg=float(np.degrees(np.arcsin(ab/L1))),shoulder=a.tolist(),elbow_pos=e.tolist(),wrist_pos=w.tolist(),lengths=[float(np.linalg.norm(e-a)),float(np.linalg.norm(w-e))])))
 return min(opts,key=lambda x:x[0])if opts else None
def main():
 name='cayman';P,geo,meta,Q,W,local,log=read_road_neutral(name);pr=json.loads((p/'v21-cayman-real-station-analytic-proof.json').read_text());H=np.asarray(pr['H']);W1=np.asarray(pr['new_W']);Q1=np.asarray(pr['new_Q']);root=np.asarray(pr['root']);N,B=base_angles(P,25.,H);N,knees=leg_pose(N,P,H);lower=deform_skin(M21,N)[I21[np.isin(tags,['Rhip','Lhip','Rleg','Lleg'])]]
 bb,rr,bp=low_base(lower,geo);print('BASE',bp,flush=True)
 oldsource=source_rod(root,W,4.59,16,1.);err,idx=match(oldsource,geo['trim']);assert max(err)<1.e-3 and len(set(idx))==len(oldsource);keep=np.ones(len(geo['trim']),bool);keep[idx]=False;trim=geo['trim'][keep];shaft=source_rod(root,W1,4.59,16,1.);wheel=local@Q1.T+W1
 g={k:v for k,v in geo.items()if k not in ('Cushion','Back','Head','Base','BaseRails','trim','wheel')};g.update(Base=bb,BaseRails=rr,trim=trim,shaft=shaft,wheel=wheel);meta.update(brake=scalar(log,'brake_input'),gas=scalar(log,'gas_input'));g=controls(name,g,meta)
 geom={k:TriangleHash(v,5.)for k,v in g.items()};hw=TriangleHash(np.concatenate([geo['shell'],geo['glass'],trim]),5.)
 mount_checks=dict(new_base_hard=len(hw.intersection_pairs(bb)),new_rails_hard=len(hw.intersection_pairs(rr)),new_shaft_outer=len(TriangleHash(np.concatenate([g['shell'],g['glass']]),5.).intersection_pairs(shaft)),new_shaft_dash_attach=len(TriangleHash(trim,3.).intersection_pairs(shaft)),wheel_shaft_attach=len(TriangleHash(wheel,3.).intersection_pairs(shaft)))
 print('MOUNT',mount_checks,flush=True)
 profile=json.loads((p/'runtime-road-v2-fit-export-null/exact-glove-v17-cayman-batch.json').read_text())['hands'];S=Solver(m,local);arms={}
 for s in 'RL':
  J=unpack(profile[s]);stat=S.stats(J,s);assert S.score(stat)==(0,0,0);gp={n:(Q1@R,W1+Q1@v)for n,(R,v)in J.items()};wr,w=gp['hand_'+s];q=arm_natural(N,B,H,s,wr,w)
  if q is None:
   out=dict(status='REJECT natural arm reach/ROM',side=s,base=bp,mount=mount_checks,station=pr,knees=knees);(p/'v21-cayman-real-station-neutral-proof.json').write_text(json.dumps(out,indent=2));print(out,flush=True);return
  N.update(q[1]);N.update(gp);arms[s]=q[2]
 v=deform_skin(M21,N);t=v[I21];tor=t[np.isin(tags,['T','Rhip','Lhip','Rleg','Lleg'])];h=TriangleHash(tor,3.);self0={}
 for s in 'RL':
  arm=t[tags==s];pairs=h.intersection_pairs(arm);d=[]
  for i,j in pairs:
   a,_=measure(arm[i],tor[j],1.);b,_=measure(tor[j],arm[i],1.);d.append(max(a,b))
  self0[s]=dict(pairs=len(d),max_depth_cm=max(d,default=0.),over_point3=sum(x>.3 for x in d))
 armarm=len(TriangleHash(t[tags=='R'],3.).intersection_pairs(t[tags=='L']));legleg=len(TriangleHash(t[np.isin(tags,['Rhip','Rleg'])],3.).intersection_pairs(t[np.isin(tags,['Lhip','Lleg'])]));hard={k:len(q.intersection_pairs(t))for k,q in geom.items()};v17=deform_skin(m,N);retain=np.isin(m.materials,[3,4,5,6,7])|((m.materials==2)&np.all(np.isin(dom[m.triangles],['head','neck']),axis=1));parts=v17[m.triangles[retain]];rh={k:len(q.intersection_pairs(parts))for k,q in geom.items()}
 ok=all(q['max_depth_cm']<=.3 for q in self0.values())and not armarm and not legleg and not any(hard.values())and not any(rh.values())and not mount_checks['new_base_hard']and not mount_checks['new_rails_hard']and not mount_checks['new_shaft_outer']and mount_checks['new_shaft_dash_attach']>0
 out=dict(status='NEUTRAL CANDIDATE, seat/shift/travel/actual turn remain'if ok else'REJECT',arms=arms,knees=knees,base=bp,mount=mount_checks,station=pr,self0=self0,opposite_arm=armarm,leg_leg=legleg,hard=hard,retained_hard=rh,pose=enc(N),limitation='Exact V21 corrected garment and immutable V17 gloves/head/boots, neutral static only; source old foam excluded, new base must eventually carry new approved cushion and real seatback. OEM exact travel unavailable.')
 (p/'v21-cayman-real-station-neutral-proof.json').write_text(json.dumps(out,indent=2));print({k:v for k,v in out.items()if k!='pose'},flush=True)
 if ok:np.savez_compressed(p/'v21-cayman-real-station-low-frame-candidate.npz',Base=bb,BaseRails=rr,FloorTracks=geo['FloorTracks'],shaft=shaft,wheel=wheel)
if __name__=='__main__':main()
