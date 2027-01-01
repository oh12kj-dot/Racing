"""Pack one source-verified photo-metrology wheel and supported shaft/bearing.
Private diagnostic target only; no current product mesh or driver changes.
"""
from pathlib import Path
import hashlib, json, struct, sys
MATTE = sys.argv[1:] == ["--matte"]
assert not sys.argv[1:] or MATTE
import numpy as np
P=Path('target/driver-redesign-20261229/official-base-human-cc0/real-f1-wheel-reference')
W=P/'photo-metrology-wheel-polished-candidate.npz'; S=P/'photo-metrology-wheel-supported-column-alternative.npz'
assert hashlib.sha256(W.read_bytes()).hexdigest()=='ade644c06b6cf192661fb1c057b9a9b805e7da57606d59d99296597d0f023539'
w=np.load(W,allow_pickle=False);s=np.load(S,allow_pickle=False)
T=w['triangles'];N=w['normals'];C=w['colors'];G=w['groups'];assert T.shape==(20872,3,3) and N.shape==T.shape and C.shape==(len(T),3)
assert np.isfinite(T).all() and np.isfinite(N).all() and np.max(abs(np.linalg.norm(N,axis=2)-1))<1e-7
assert np.allclose(np.ptp(T,axis=(0,1)),[6.58,28,16.13304721030043],atol=1e-9)
# Source-specific finish index, same stable Racing cabin material convention.
def finish(g):
 if g.startswith('rubber_grip'):return 233 if MATTE else 240
 if g in ('carbon_shell','rear_mono_gear_rocker','rear_clutch_narrow','rear_clutch_wide','rear_clutch_linkage'):return 215
 if g in ('display_glass',):return 40
 if 'fastener' in g or 'mating' in g or 'connector_bezel' in g or 'flange' in g:return 119
 if g.startswith(('front_button','lower_rotary','roller_')) and g!='roller_socket':return 98
 return 126
A=np.array([finish(g) for g in G],np.uint8);RGBA=np.c_[C,A]
# Each triangle: three vertices(position XYZ, unit normal XYZ), RGBA face color.
dt=np.dtype([('verts','<f8',(3,6)),('color','u1',(4,))],align=False)
r=np.empty(len(T),dt);r['verts']=np.concatenate([T,N],axis=2);r['color']=RGBA
B=bytearray(struct.pack('<4I',0x31565746,1,len(T),2))+r.tobytes()
sections=[]
for name,part in [('column_shaft','shaft'),('column_bearing','bearing')]:
 t=s[part].copy();assert np.isfinite(t).all()
 vol=np.sum(np.einsum('ij,ij->i',t[:,0],np.cross(t[:,1],t[:,2])))/6
 if vol<0:t=t[:,::-1,:]
 # UE winding is clockwise when viewed from outward normal. MakeCC0Piece
 # expects C cross B. Source reference is unchanged geometrically.
 t=t[:,::-1,:].copy();v,i=np.unique(t.reshape(-1,3),axis=0,return_inverse=True);i=i.astype('<u4')
 b=name.encode('ascii');B+=struct.pack('<3I',len(b),len(v),len(i))+b+v.astype('<f8').tobytes()+i.tobytes()
 sections.append(dict(name=name,vertices=len(v),indices=len(i),triangles=len(t)))
H=0xcbf29ce484222325
for x in B:H=((H^x)*0x100000001b3)&0xffffffffffffffff
out=P/('photo-metrology-wheel-private-matte.fwv' if MATTE else 'photo-metrology-wheel-private.fwv');assert not out.exists();out.write_bytes(B)
manifest=dict(path=out.name,source_wheel_sha256=hashlib.sha256(W.read_bytes()).hexdigest(),source_column_sha256=hashlib.sha256(S.read_bytes()).hexdigest(),sha256=hashlib.sha256(B).hexdigest(),fnv=f'{H:016x}',bytes=len(B),wheel_triangles=len(T),columns=sections,finish_indices='source colors + explicit Racing stable cabin vertex alpha; new diagnostic only')
(P/('photo-metrology-wheel-private-matte-package.json' if MATTE else 'photo-metrology-wheel-private-package.json')).write_text(json.dumps(manifest,indent=2),encoding='utf-8');print(json.dumps(manifest,indent=2))
