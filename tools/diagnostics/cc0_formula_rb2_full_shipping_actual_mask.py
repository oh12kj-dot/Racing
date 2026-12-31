"""Shipping VCARB03: actual source geometry, exact body/controls, protected exterior.
Recompute the internal mask instead of relocating Development raw indices."""
import numpy as np,struct,json,sys,collections,functools
from pathlib import Path
p=Path('target/driver-redesign-20261229');q=p/'hand-posing-axis-corrected/real-grip-reference';sys.path[:0]=[str(p/'formula-team-origin-design'),'tools/diagnostics'];from road_v2_geometry import TriangleHash
src=p/'rb2-shipping-source-capture/user'
def load(slot):
 d=(src/f'official-rb2-source-{slot}.bin').read_bytes();magic,version,s,nr,nf=struct.unpack_from('<IIiii',d);assert(magic,version,s)==(0x31534252,1,slot);assert len(d)==20+74*nr+76*nf
 return np.frombuffer(d,dtype=np.dtype([('kind','<u2'),('p','<f8',(3,3))]),count=nr,offset=20),np.frombuffer(d,dtype=np.dtype([('root','<u4'),('p','<f8',(3,3))]),count=nf,offset=20+74*nr)
raw,f=load(10);G=f['p'];parents=f['root'];loG=G.min(1);hiG=G.max(1)
prefix=Path('tools/diagnostics/cc0_formula_team_rb_cavity_screen.py').read_text(encoding='utf8').split('for deg in (-33,0,33):')[0];sys.argv=['diag','--slot','10','--wheel-x','38','--wheel-z','59.5','--elbow','5','--knee','9.5','--foot-z','5.2','--foot-x','0'];e={};exec(compile(prefix,'pose','exec'),e);ns=e['ns'];ns['BASE']=ns['axis_rot']([0.,1.,0.],-25.)
def pose_tri(deg,br,ga):
 pose,qr,_=e['team_pose'](deg)
 for i,(side,press,stroke) in enumerate((('R',br,3.),('L',ga,10.))):
  if press==0:continue
  h,k,a=[v+'_'+side for v in ('thigh','shin','foot')];H,K,A=[pose[v][1] for v in (h,k,a)];th=press*stroke;rad=np.radians(th);rot=ns['axis_rot']([0.,1.,0.],th);pivot=np.array([115.751694,(-1 if i==0 else 1)*9.,21.2+e['FootZ']]);axis=rot@np.array([.8660254037844387,0,.5]);minz=21.2+e['FootZ']-np.sin(rad)*1.020329733592007e-6+.8*np.cos(rad);slip=(22.+e['FootZ']-minz)/axis[2];An=pivot+rot@(A-pivot)+slip*axis
  L1=np.linalg.norm(K-H);L2=np.linalg.norm(A-K);D=np.linalg.norm(An-H);U=(An-H)/D;along=(L1*L1-L2*L2+D*D)/(2*D);C=H+U*along;P=K-H-U*np.dot(K-H,U);Kn=C+np.sqrt(L1*L1-along*along)*ns['unit'](P)
  pose[h]=(ns['align'](K-H,Kn-H)@pose[h][0],H);pose[k]=(ns['align'](A-K,An-Kn)@pose[k][0],Kn);pose[a]=(rot@pose[a][0],An)
 B=ns['baseActual']+ns['deform_skin'](ns['oldM'],pose)-ns['baseS'];H=ns['WHEEL'];V=np.concatenate([B[ns['keepv']],H+ns['approved']@qr.T,H+(ns['approved']@ns['M'].T)@qr.T]);return V[ns['Fnew']],e['wheel']@qr.T+H
poses=[];roots=set(np.frombuffer((q/'team05-shipping-roots.fcr').read_bytes(),dtype='<u4',offset=8).tolist())
def hits(A,G=G,loG=loG,hiG=hiG):
 lo=A.min((0,1));hi=A.max((0,1));ix=np.flatnonzero(np.all(hiG>=lo,1)&np.all(loG<=hi,1));pairs=TriangleHash(G[ix],3.).intersection_pairs(A);return ix[pairs[:,1]]
for deg in(-66,-45,-33,0,33,45,66):
 for br,ga in ((0,0),(1,0),(0,1),(1,1)):
  T,W=pose_tri(deg,br,ga);I=hits(T);J=hits(W);roots.update(map(int,parents[I]));roots.update(map(int,parents[J]));poses.append((deg,br,ga,I,J));print('actual',deg,br,ga,len(I),len(J),flush=True)
# Same verified lining topology and added whole old column roots.
dd=(q/'team05-full-extended-lining.fcl').read_bytes();_,nn,j,nv=struct.unpack_from('<IIII',dd);assert j==1;rail=np.frombuffer(dd,'<f8',nv*3,16).reshape(nv,3);d=(p/'official-base-human-cc0/formula-raised-neutral-parametric-parts-closure-rail-terminal.fc0r').read_bytes();off=12
for i in range(2):
 nn,nv,ni,h=struct.unpack_from('<IIIQ',d,off);off+=20;name=d[off:off+nn].decode();off+=nn+24*nv;faces=np.frombuffer(d,'<u4',ni,off).reshape(-1,3);off+=4*ni
liner=rail[faces];roots.update(map(int,parents[hits(liner)]));roots.update(map(int,np.flatnonzero(raw['kind']==13)))
rb=raw['p'];hx=TriangleHash(rb[:,:,[0,2,1]],3.);hz=TriangleHash(rb,4.)
sort=np.argsort(parents,kind='stable');start=np.searchsorted(parents[sort],np.arange(len(raw)+1))
allowed={10,11,13,20,21,30,31,34,35,46};selected=[];protected=[]
for i in sorted(roots):
 k=int(raw[i]['kind']);t=raw[i]['p'];reason=k not in allowed
 if not reason and k not in (11,13):
  c=G[sort[start[i]:start[i+1]]];pts=np.unique(np.round(np.concatenate([t,t.mean(0)[None],c.reshape(-1,3),c.mean(1)]),5),axis=0)
  for v in pts:
   hh=hx.vertical_hits(v[0],v[2]);hh=hh[hh*np.sign(v[1])>=0];outer=max(abs(hh),default=-1.);zz=hz.vertical_hits(v[0],v[1]);bottom=min(zz,default=1e9)
   if (outer>=0 and abs(v[1])>=outer-.05) or (bottom<1e8 and v[2]<=bottom+.05):reason=True;break
 if reason:protected.append(i)
 else:selected.append(i)
rows=[];rem=np.isin(parents,selected)
for deg,br,ga,I,J in poses:
 row={'angle':deg,'brake':br,'gas':ga,'body':dict(collections.Counter(map(int,raw['kind'][parents[I[~rem[I]]]]))),'wheel':dict(collections.Counter(map(int,raw['kind'][parents[J[~rem[J]]]])))}
 rows.append(row);print('retained',row,flush=True)
fnv=lambda a:functools.reduce(lambda h,b:((h^b)*0x100000001b3)&0xffffffffffffffff,a,0xcbf29ce484222325)
meta=[]
for slot in (10,11):
 R,F=load(slot);assert np.array_equal(R[selected]['kind'],raw[selected]['kind']) and np.array_equal(R[selected]['p'],raw[selected]['p'])
 wire=b''.join(struct.pack('<IH9d',i,int(R[i]['kind']),*R[i]['p'].ravel()) for i in selected)
 meta.append({'slot':slot,'raw':len(R),'final':len(F),'removed':int(np.isin(F['root'],selected).sum()),'hash':f'{fnv(wire):016x}'})
out={'meta':meta,'roots':selected,'protected':protected,'poses':rows}
(q/'rb2-full-shipping-source-actual-mask-proof.json').write_text(json.dumps(out,indent=2));print('mask',len(selected),'protected',len(protected),meta)
if all(not x['body'] and not x['wheel'] for x in rows):
 roots=selected;w=b''.join(struct.pack('<IH9d',i,int(raw[i]['kind']),*raw[i]['p'].ravel()) for i in roots);B=struct.pack('<II',0x31524346,len(roots))+np.asarray(roots,dtype='<u4').tobytes()
 (q/'team05-full-shipping-roots.fcr').write_bytes(B);(q/'team05-full-shipping-native-witness.fco').write_bytes(w);print('PACKAGED HARD SOURCE PASS',f'{fnv(B):016x}')
else: print('PACKAGED HARD SOURCE FAIL; no shipping whitelist written')