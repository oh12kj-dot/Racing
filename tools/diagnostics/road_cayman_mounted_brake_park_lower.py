"""Cayman modeled mounted package lower-skin static motion corridor; seat union only after hard/wheel feasibility."""
from road_cayman_mounted_pedals import *

def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[4];_,parts=load_export(p/'runtime-road-m2-cayman-seat-export/cockpit.txt.fit-export.04.bin');trim,_=make_pocket(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],trim]),5.);fixedmesh=np.load(p/'road-cayman-mounted-pedal-brake-forward-meshes.npz');fixed=TriangleHash(np.concatenate([fixedmesh[f'Mount{k}']for k in (0,1,2)]),3.);proof=json.loads((p/'road-cayman-mounted-pedal-brake-forward-proof.json').read_text());pd=proof['pedals'];H=np.array([-24.,-37.,49.2853]);ns=np.array(m.names);names=ns[m.joints];dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];lower=['pelvis']+[x+'_'+s for s in ('L','R')for x in ('thigh','shin','foot')];ok=np.sum(np.isin(names,lower)*m.weights,axis=1)>.99999;tr=m.triangles[np.all(ok[m.triangles],axis=1)];ids,ix=np.unique(tr,return_inverse=True);ix=ix.reshape(-1,3);wl=(parts[7]-f['wheel'])@rot_y(14.);wheels=[TriangleHash(wl@(rot_y(14)@axis_rot([1,0,0],a)).T+f['wheel'],2.5)for a in (-30.,0.,30.)];sides={}
 for side in ('R','L'):
  mask=np.sum(np.isin(names,[x+'_'+side for x in ('thigh','shin','foot')])*m.weights,axis=1)>.99999;tt=m.triangles[np.all(mask[m.triangles],axis=1)];si,sj=np.unique(tt,return_inverse=True);sides[side]=(si,sj.reshape(-1,3))
 def op(k,t):
  x=proof['layout'][str(k)];pv=np.array(x['pivot']);return (fixedmesh[f'Pedal{k}']-pv)@rot_y(x['travel']*t).T+pv
 def ank(k,t):
  rs=pd[str(k)];i=min(19,int(t*20));u=t*20-i;a=np.array(rs[i]['ankle'])*(1-u)+np.array(rs[i+1]['ankle'])*u;return a,rs[0]['pitch']
 def leg(s,ankle,pitch):
  h=H+r['thigh_'+s];k,ang=chain(h,ankle,np.array([0.,-.12 if s=='R' else .12,1.]),43.5,43.);ps={f'thigh_{s}':(align(r[f'shin_{s}']-r[f'thigh_{s}'],k-h),h),f'shin_{s}':(align(r[f'foot_{s}']-r[f'shin_{s}'],ankle-k),k),f'foot_{s}':(rot_y(-pitch),ankle)};i,j=sides[s];return ps,skin_subset(m,i,ps)[j],ang
 park=np.array([54.,-54.5,24.03567349646038]);pitch=2.5;safe=min(ank(k,t)[0][0]for k in (1,2)for t in (0.,1.))-.55;sm=lambda t:np.clip(t,0,1)**2*(3-2*np.clip(t,0,1));rows=[];skins=[]
 def test(label,cl,br,ga,L,R):
  l,lt,la=leg('L',*L);r0,rt,ra=leg('R',*R);ps={'pelvis':(np.eye(3),H+r['pelvis'])};ps.update(l);ps.update(r0);t=skin_subset(m,ids,ps)[ix];q=dict(label=label,knees=[ra,la],hard=len(hard.intersection_pairs(t)),fixed=len(fixed.intersection_pairs(t)),wheel=[len(g.intersection_pairs(t))for g in wheels],interleg=len(TriangleHash(lt,3.).intersection_pairs(rt)),pedals=[len(TriangleHash(op(k,a),2.).intersection_pairs(t))for k,a in enumerate((cl,br,ga))]);q['pass']=not(q['hard']+q['fixed']+sum(q['wheel'])+q['interleg']+sum(q['pedals'])) and max(ra,la)<=160.;rows.append(q);skins.append(t.astype(np.float32));return q
 # Fixed physical control endpoints and three original actual input phases.
 for cl,L,R in [(0.,ank(2,0.),(park,pitch)),(1.,ank(2,.7075),ank(0,1.)),(0.,ank(2,.6091),(park,pitch))]:print(test('actual-inspired',cl,0.,0. if cl==0 and len(rows)==0 else .7075 if cl==1 else .6091,L,R),flush=True)
 for k in (1,2):
  for t in (0.,1.):
   q=test('endpoint'+str(k),0.,t if k==1 else 0.,t if k==2 else 0.,ank(k,t),(park,pitch));print(q,flush=True)
 # Failure closes before 84 additional paths; no seat candidate if hard corridor fails.
 if all(q['pass']for q in rows):
  for k in (0,1,2):
   for t in np.linspace(0,1,21):
    q=test('travel'+str(k),t if k==0 else 0.,t if k==1 else 0.,t if k==2 else 0.,ank(2,0.)if k==0 else ank(k,t),ank(0,t)if k==0 else (park,pitch))
    if not q['pass']:print('FAILED',q,flush=True);break
   if not rows[-1]['pass']:break
  for pr in ((0.,1.) if rows[-1]['pass'] else ()):
   g,gp=ank(2,pr);b,bp=ank(1,pr)
   for t in np.linspace(0,1,21):
    u=sm((t-.25)/.5);x=g[0]+(safe-g[0])*sm(t/.25)if t<.25 else safe+(b[0]-safe)*sm((t-.75)/.25)if t>.75 else safe;A=np.array([x,g[1]+(b[1]-g[1])*u,g[2]+(b[2]-g[2])*u]);q=test('transfer',0.,pr,pr,(A,gp+(bp-gp)*u),(park,pitch))
    if not q['pass']:print('FAILED',q,flush=True);break
   if not rows[-1]['pass']:break
  for u in (np.linspace(0,1,11) if rows[-1]['pass'] else ()):
   a,ap=ank(0,0.);q=test('clutch-approach',0.,0.,0.,ank(2,0.),(park+(a-park)*sm(u),ap))
 result=dict(park=park.tolist(),safe=safe,rows=rows,pass_hard_corridor=all(q['pass']for q in rows));print('rows',len(rows),'bad',len([q for q in rows if not q['pass']]),flush=True);(p/'road-cayman-mounted-brake-park-corridor-proof.json').write_text(json.dumps(result,indent=2));
 if result['pass_hard_corridor']:np.save(p/'road-cayman-mounted-brake-park-lower-skins.npy',np.asarray(skins))
if __name__=='__main__':main()

