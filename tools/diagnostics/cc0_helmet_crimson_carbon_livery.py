"""Original premium racing livery, geometry/rig unchanged; self-authored texture only."""
from pathlib import Path
import numpy as np
from scipy.interpolate import PchipInterpolator
from PIL import Image
import hashlib,json
D=Path('target/driver-redesign-20261229/official-base-human-cc0')
gear=D/'helmet-studio-realstyle-v6-gear.npz'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
assert sha(gear)=='5901bb352dadf032f35bef799ff3ac7054299ec0917eec6ae9e4dc5d92e8df21'
N=1024;y,x=np.mgrid[0:N,0:N];U=(x+.5)/N;V=(y+.5)/N
theta=2*np.pi*U-np.pi;z=V*26.9-12.5;k=np.abs(theta)
# Plain-weave surface color simulation with a restrained 2x2 twill pattern. 
# Cell scale ~4.5mm around the main shell, not photographic transfer.
uu=U*176;vv=V*98;i=np.floor(uu).astype(int);j=np.floor(vv).astype(int);fu=uu-i;fv=vv-j
weft=((i-j)%4)<2
profile=np.where(weft,np.sin(np.pi*fu),np.sin(np.pi*fv))
cross=np.where(weft,np.sin(np.pi*fv),np.sin(np.pi*fu))
value=.105+.038*profile+.013*cross
base=np.stack([.97*value,value,1.055*value],2)
# Physical-coordinate stripe on the crown: horizontal y band, not a UV pole pinwheel.
w=PchipInterpolator([-12.5,-10.1,-6.9,-2.7,1.8,5.9,9.6,12.5,14.05],[10.1,11.6,12.2,12.4,12.3,11.4,9.3,6.1,0])(np.clip(z,-12.5,14.05))
w=np.where(z>12.5,6.1*np.sqrt(np.maximum(0.,1-((np.clip(z,12.5,14.05)-12.5)/1.55)**2)),w)
Y=np.abs(w*np.sin(theta))
# Sweep lower speed band around front/chin and sides with two tapered wing-shaped ends.
center=-8.0+6.2*(1-np.cos(k))/2
width=.98+.60*np.sin(k)**2
dist=np.abs(z-center)-width
# Clean antialiased ~0.15cm border, dark gap for precision.
def smooth_inside(d,aa=.065):
    a=np.clip(.5-d/(2*aa),0,1);return a*a*(3-2*a)
lower_red=smooth_inside(dist)
lower_pin=np.clip(smooth_inside(dist-.27)-smooth_inside(dist-.075),0,1)
# Width 4.5cm across the dome; silver double pinline follows stripe margins.
# Front starts above the visor with a pointed chevron, rear continues lower.
front_start=6.3+1.25*Y/2.4
rear_start=3.55+1.5*Y/2.4
start=np.where(np.cos(theta)>=0,front_start,rear_start)
crown_d=np.maximum(Y-2.35,start-z)
crown_red=smooth_inside(crown_d)
crown_pin=np.clip(smooth_inside(crown_d-.27)-smooth_inside(crown_d-.08),0,1)
# Distinct clear-coated burgundy field and fine platinum-gray keyline.
red=np.stack([.63+.10*profile+.02*cross,.070+.025*profile,.105+.025*profile],2)
silver=np.empty_like(base);silver[:]=[.68,.70,.73]
# Keep subtle carbon beneath red lacquer by preserving the tow response.
maskred=np.maximum(lower_red,crown_red)
pin=np.maximum(lower_pin,crown_pin)*(1-maskred)
rgb=base*(1-maskred[:,:,None])+red*maskred[:,:,None]
rgb=rgb*(1-pin[:,:,None])+silver*pin[:,:,None]
out=D/'helmet-studio-crimson-carbon-livery-v7.png'
Image.fromarray(np.uint8(np.clip(rgb*255,0,255))).save(out,optimize=True)
mat=json.loads((D/'helmet-studio-realstyle-v6-materials.json').read_text())
mat['shell'].update(baseColorTexture=out.name,roughnessFactor=.20,clearcoatFactor=.65,clearcoatRoughnessFactor=.12)
mat['visor'].update(baseColorFactor=[.027,.037,.055,1],roughnessFactor=.075,clearcoatFactor=.8)
mat['reference']='https://www.bellracing.com/paintshop/; original unbranded paint graphic, no sampled manufacturer image or logo'
mat['provenance']='Self-authored procedural 2x2 graphite carbon tow pattern, original crimson lacquer speed band and crown stripe, fine platinum gray pinlines. Solid visual smoked shield, not optical simulation. Unchanged v6 actual physical head mesh.'
mat['asset_sha256']=sha(gear);mat['texture_sha256']=sha(out)
(D/'helmet-studio-crimson-carbon-livery-v7-materials.json').write_text(json.dumps(mat,indent=2))
pr=dict(mesh_sha256=sha(gear),texture_sha256=sha(out),dimensions_px=[N,N],painted_red_pixel_fraction=float(np.mean(maskred)),keyline_pixel_fraction=float(np.mean(pin)),carbon_available_fraction=float(np.mean((1-maskred)*(1-pin))),unchanged_geometry=True,unchanged_uv=True,unchanged_rig=True,reuse_v6_head_and_cabin_proofs=True)
(D/'helmet-studio-crimson-carbon-livery-v7-proof.json').write_text(json.dumps(pr,indent=2));print(json.dumps(pr,indent=2))
