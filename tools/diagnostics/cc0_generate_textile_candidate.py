"""Source-only material A/B candidate; no asset import or geometry writes."""
from pathlib import Path
import hashlib,io,json
import numpy as np
from PIL import Image,ImageDraw
from road_v2_geometry import _load_glb
D=Path('target/driver-redesign-20261229/official-base-human-cc0')
src=D/'single-178-clothed-official-revised-v9.glb'
sha=lambda x:hashlib.sha256(x).hexdigest()
assert sha(src.read_bytes())=='6c505106016803bd5c8a074efa955703ea82213ef24bf35683671632ca5a1240'
g,b=_load_glb(src)
O=D/'textile-aramid-matte-candidate';O.mkdir(exist_ok=True)
n=128
rng=np.random.default_rng(17820261230)
freq=np.fft.fftfreq(n)*n
x,y=np.meshgrid(freq,freq)
r=np.sqrt(x*x+y*y)
# Periodic boundaries by Fourier construction. Broad spectral band and weak
# orthogonal anisotropy imply fine irregular warp/weft, not a visible lattice.
band=np.exp(-.5*((r-18)/5.5)**2)
band[(r<8)|(r>35)]=0
band*=.72+.28*np.cos(2*np.arctan2(y,x))**2
def field():
 f=np.fft.ifft2(np.fft.fft2(rng.normal(size=(n,n)))*band).real
 return f/f.std()
h=field(); c=.72*h+.694*field();c/=c.std()
# Normal slope derived from height via periodic central differences.
dx=(np.roll(h,-1,axis=1)-np.roll(h,1,axis=1))*.5
dy=(np.roll(h,-1,axis=0)-np.roll(h,1,axis=0))*.5
v=np.stack([-dx*.095,-dy*.095,np.ones_like(h)],axis=2)
v/=np.linalg.norm(v,axis=2,keepdims=True)
normal=np.rint((v+1)*127.5).astype(np.uint8)
def oldimage(name):
 i=next(a for a in g['images']if a['name']==name)
 q=g['bufferViews'][i['bufferView']]; z=b[q.get('byteOffset',0):q.get('byteOffset',0)+q['byteLength']]
 return np.asarray(Image.open(io.BytesIO(z)).convert('RGB')),sha(z)
def stats(a):
 a=a.astype(float);return dict(mean=a.mean((0,1)).tolist(),std=a.std((0,1)).tolist(),min=a.min((0,1)).tolist(),max=a.max((0,1)).tolist())
def spectral(a):
 F=np.abs(np.fft.fft2(a.astype(float)-a.mean()))**2;F[0,0]=0
 return dict(max_bin_fraction=float(F.max()/F.sum()),power_below_8=float(F[r<8].sum()/F.sum()),power_8_to_35=float(F[(r>=8)&(r<=35)].sum()/F.sum()))
proof=dict(source_glb_sha256=sha(src.read_bytes()),material_slots=[0,1],tile_cm=.8,design_note='Self-authored approximation; not measured manufacturer reflectance or yarn. Existing UVs and all other geometry/materials unchanged. Broad randomized fine aramid warp/weft field; no phase-locked lattice. Source-only PNGs, UE A/B pending.',candidate_normal_scale=.23,previous_normal_scale=.65,materials={})
show=[]
for slot,base,mean,amp in [(0,'Graphite_Aramid',[42,44,47],[1.7,1.7,1.8]),(1,'Scarlet_Aramid',[114,10,8],[3,.50,.40])]:
 color=np.rint(np.clip(np.array(mean)+c[:,:,None]*np.array(amp),0,255)).astype(np.uint8)
 rec={}
 for role,arr,oldnm in [('color',color,base+'_woven'),('normal',normal,base+'_fabric_normal')]:
  old,os=oldimage(oldnm)
  p=O/(base+'_MatteCandidate_'+role+'.png');Image.fromarray(arr).save(p)
  rec[role]=dict(file=p.name,sha256=sha(p.read_bytes()),old_sha256=os,new=stats(arr),old=stats(old),new_spectrum=spectral(arr[:,:,0]),old_spectrum=spectral(old[:,:,0]))
  show.append((base,role,old,arr))
 proof['materials'][str(slot)]=dict(name=base,parameter_names={'color':'BaseColorTexture','normal':'NormalTexture','normal_scale':'NormalScale'},roughness_unchanged=g['materials'][slot]['pbrMetallicRoughness']['roughnessFactor'],metallic_unchanged=g['materials'][slot]['pbrMetallicRoughness']['metallicFactor'],**rec)
(O/'material-candidate-proof.json').write_text(json.dumps(proof,indent=2),'utf-8')
im=Image.new('RGB',(640,4*170),(30,30,30));draw=ImageDraw.Draw(im)
for i,(base,role,old,arr) in enumerate(show):
 for j,(label,t) in enumerate([('CURRENT',old),('CANDIDATE',arr)]):
  draw.text((j*320+8,i*170+5),f'{base} {role} {label}',fill='white')
  im.paste(Image.fromarray(t).resize((256,128),Image.Resampling.NEAREST),(j*320+8,i*170+30))
im.save(O/'source-material-ab.png')
print(json.dumps(proof,indent=2))

