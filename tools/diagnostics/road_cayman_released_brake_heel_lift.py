"""Cayman one physically supported brake release toe-lift test."""
from road_cayman_mounted_pedals import *
from formula_ax26_adult_candidate import rod as source_rod
from formula_ax26_native_paddle_exact_audit import match

def main():
 p=Path('target/driver-redesign-20261229'); m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[4]
 _,parts=load_export(p/'runtime-road-m2-cayman-seat-export/cockpit.txt.fit-export.04.bin');trim,pocket=make_pocket(parts[2])
 oldshaft=source_rod([33,-37,72],[6,-37,74],4.59,16,1.);err,idx=match(oldshaft,trim);assert len(set(idx))==64 and max(err)<1e-4;mask=np.ones(len(trim),bool);mask[idx]=False
 C=f['wheel']+2.*unit(np.array([-27.,0.,2.]));shaft=source_rod([33,-37,72],C,4.59,16,1.);hard=TriangleHash(np.concatenate([parts[1],parts[3],trim[mask],shaft]),5.);floor=TriangleHash(trim,3.)
 fixedmesh=np.load(p/'road-cayman-mounted-pedal-brake-forward-meshes.npz');fixed=TriangleHash(np.concatenate([fixedmesh[f'Mount{k}']for k in (0,1,2)]),3.)
 proof=json.loads((p/'road-cayman-mounted-pedal-brake-forward-proof.json').read_text());pd=proof['pedals'];H=np.array([-22.8,-37.,49.2853])
 ns=np.array(m.names); names=ns[m.joints]; weights=lambda ns0:np.sum(np.isin(names,ns0)*m.weights,axis=1)
 lw=weights([x+'_L'for x in ('thigh','shin','foot')]);rw=weights([x+'_R'for x in ('thigh','shin','foot')]);uw=weights([n for n in m.names if n.startswith(('clavicle_','upperarm_','forearm_','hand_','finger_','thumb_'))])
 tr=m.triangles; low=np.any((lw+rw)[tr]>1e-6,axis=1); ids,ix=np.unique(tr[low],return_inverse=True);ix=ix.reshape(-1,3); L=np.any(lw[tr[low]]>1e-6,axis=1);R=np.any(rw[tr[low]]>1e-6,axis=1);LO=np.all(lw[tr[low]]>.9999,axis=1);RO=np.all(rw[tr[low]]>.9999,axis=1)
 arm=np.any(uw[tr]>1e-6,axis=1);full=np.load(p/'road-cayman-gas-knee-plane--5-skins.npy');assert len(full)==7
 ah=[TriangleHash(full[j][arm],3.)for j in (1,0,2,6)]
 wl=(parts[7]-f['wheel'])@rot_y(14.); wheels=[TriangleHash(wl@(rot_y(14.)@axis_rot([1,0,0],a)).T+C,2.5)for a in (-30.,0.,30.)]
 park=np.array([54.,-54.5,24.03567349646038]);pp=2.5;sm=lambda t:np.clip(t,0,1)**2*(3-2*np.clip(t,0,1))
 def ank(k,t):
  rs=pd[str(k)];i=min(19,int(t*20));u=t*20-i;return np.array(rs[i]['ankle'])*(1-u)+np.array(rs[i+1]['ankle'])*u,rs[0]['pitch']
 safe=min(ank(k,t)[0][0]for k in (1,2)for t in (0.,1.))-.55
 def op(k,t):
  d=proof['layout'][str(k)];pv=np.array(d['pivot']);return(fixedmesh[f'Pedal{k}']-pv)@rot_y(d['travel']*t).T+pv
 def leg(s,A,pitch,delta=0.):
  hip,knee,foot=[x+'_'+s for x in ('thigh','shin','foot')];h=H+r[hip];pole=axis_rot(unit(A-h),delta)@np.array([0.,-.12 if s=='R'else .12,1.]);k,ang=chain(h,A,pole,43.5,43.);return {hip:(align(r[knee]-r[hip],k-h),h),knee:(align(r[foot]-r[knee],A-k),k),foot:(rot_y(-pitch),A)},ang
 heels={}
 for s in ('R','L'):
  rel,_,_=boot_geom(m,s);heels[s]=rel[(rel[:,0]<8)&(rel[:,2]<rel[:,2].min()+1.2)]
 def heel(s,A,pitch):
  v=heels[s]@rot_y(-pitch).T+A;gs=[]
  for pt in v:
   hits=floor.vertical_hits(pt[0],pt[1]);hits=hits[(hits>=13)&(hits<=22)]
   if len(hits):gs.append(float(pt[2]-max(hits)))
  return min(gs,default=-999.),sum(0<=g<=.3 for g in gs)
 rows=[];skins=[]
 def test(label,cl,br,ga,LA,RA,delta,shift=False):
  lp,la=leg('L',*LA,delta);rp,ra=leg('R',*RA);B=rot_y(-27. if shift else -30.);base=rot_y(-30.);hp=H+base@r['spine_lower']-B@r['spine_lower'];ps={n:(B,hp+B@r[n])for n in ('spine_lower','spine_upper','chest')};ps['pelvis']=(np.eye(3),H+r['pelvis']);ps.update(lp);ps.update(rp)
  t=skin_subset(m,ids,ps)[ix];checks=dict(hard=len(hard.intersection_pairs(t)),fixed=len(fixed.intersection_pairs(t)),wheel=[len(g.intersection_pairs(t)) for g in wheels],arm=[len(g.intersection_pairs(t[L]))+len(g.intersection_pairs(t[R]))for g in (ah if shift else ah[:3])],legleg=len(TriangleHash(t[RO],3.).intersection_pairs(t[LO])),pedals=[len(TriangleHash(op(k,a),2.).intersection_pairs(t))for k,a in enumerate((cl,br,ga))]);he=[heel('R',*RA),heel('L',*LA)];q=dict(label=label,pressure=[cl,br,ga],L=LA[0].tolist(),R=RA[0].tolist(),knee_delta=delta,angles=[ra,la],heel=he,counts=checks);q['pass']=not(checks['hard']+checks['fixed']+sum(checks['wheel'])+sum(checks['arm'])+checks['legleg']+sum(checks['pedals'])) and max(ra,la)<=160 and all(-.005<=x[0]<=.3 and x[1]>0 for x in he);rows.append(q);skins.append(t.astype(np.float32));return q
 # One grounded released brake posture: dorsiflexion around heel;
 # heel slide <=2cm forward to extend knee, no physical pedal movement.
 # Start from source boot pitch and exact floor support.
 base,bp=ank(1,0.);pitch=bp+15.;rel,tv,ixb=boot_geom(m,'L')
 heel_local=heels['L'];target=base.copy();target[0]+=2.;rv=rel@rot_y(-pitch).T
 # Use same actual floor contact level and correct height from heel rays.
 target[2]=base[2]+float((heel_local@rot_y(-bp).T)[:,2].min()-(heel_local@rot_y(-pitch).T)[:,2].min())
 h0,_=heel('L',target,pitch);target[2]+=.1-h0
 q=test('brake-released-heel-lift',0.,0.,0.,(target,pitch),(park,pp),-5.)
 face0=fixedmesh['Face1'] if 'Face1' in fixedmesh.files else fixedmesh['Pedal1']
 q['released_gap_cm']=float(point_surface_dist(rv+target,face0).min());q['heel_slide_cm']=2.;q['toe_lift_deg']=15.;q['pass']=bool(q['pass'] and q['released_gap_cm']>0.)
 print(q,flush=True)
 result=dict(H=H.tolist(),wheel=C.tolist(),rows=rows,pass_release=q['pass'],limitation='Dorsiflexed released brake, no sensed pressure, no control geometry or body sizing changes. Active stroke proof still required.')
 (p/'road-cayman-released-brake-heel-lift-proof.json').write_text(json.dumps(result,indent=2))
if __name__=='__main__':main()