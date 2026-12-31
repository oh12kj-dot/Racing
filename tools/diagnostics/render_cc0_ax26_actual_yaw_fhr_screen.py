"""Top-view actual source helmet/restraint geometry for recorded-yaw FHR rejection."""
from pathlib import Path
import json,struct,hashlib,numpy as np
from PIL import Image,ImageDraw,ImageFont
p=Path('target/driver-redesign-20261229/official-base-human-cc0');z=np.load(p/'cc0-ax26-actual-yaw-fhr-screen-samples.npz');proof=json.loads((p/'cc0-ax26-actual-yaw-fhr-screen-proof.json').read_text())
g=p/'runtime-cc0-formula-raised-fhr-visible-pedal/formula-cc0-raised-qa.raised-neutral-pedal.frame2.geometry.bin';b=g.read_bytes();o=16;parts={}
for _ in range(struct.unpack_from('<IIii',b)[3]):
 k,n=struct.unpack_from('<ii',b,o);o+=8;parts[k]=np.frombuffer(b,'<f4',n*9,o).reshape(-1,3,3);o+=n*36
F=lambda n,b=False:ImageFont.truetype('C:/Windows/Fonts/arial'+('bd' if b else '')+'.ttf',n)
img=Image.new('RGB',(1430,665),'#eff3f6');dr=ImageDraw.Draw(img);dr.text((20,15),'AX26 | recorded steering, head-yaw and FHR rejection',font=F(29,True),fill='#13263c');dr.text((20,56),'Native source geometry, offline causal yaw estimate. Nose points up. This is not a UE screenshot.',font=F(19),fill='#526274')
for i,row in enumerate(proof['rows']):
 panel=Image.new('RGB',(456,500),'#f7f9fc');d=ImageDraw.Draw(panel);proj=lambda v:np.asarray(v)[...,[1,0]]*np.array([10,-10])+np.array([228,195])
 for k in (128,129,130):
  for a in parts[k]:
   pp=proj(a);d.polygon([tuple(q) for q in pp],fill='#bdc6ce' if k!=130 else '#7b8d9d',outline=None)
 # Actual helmet source projected over fixed restraint in pale steel; outline visible.
 for a in z[row['label']]:
  pp=proj(a);d.polygon([tuple(q) for q in pp],fill='#577b9a')
 for side,t in row['tethers'].items():
  old=proj(t['post_end_original_cm']);new=proj(t['post_end_moved_cm']);c=proj(t['collar_eye_cm']);d.line([tuple(c),tuple(old)],fill='#f8bf63',width=4);d.line([tuple(old),tuple(new)],fill='#ff4128',width=4);d.ellipse((old[0]-4,old[1]-4,old[0]+4,old[1]+4),fill='#f8bf63');d.ellipse((new[0]-4,new[1]-4,new[0]+4,new[1]+4),fill='#ff4128')
 x=14+i*470;img.paste(panel,(x,115));dr.text((x,85),f"{row['label'].title()} | yaw {row['yaw_deg']:+.2f} deg",font=F(22,True),fill='#13263c');dr.text((x,567),f"FHR hits {sum(row['hard_hits_fixed'].values())} | gap {row['tethers']['R']['fixed_tether_endpoint_gap_cm']:.2f} cm",font=F(20,True),fill='#17633b' if i==0 else '#ae3428')
dr.text((20,630),'Steel blue: helmet. Gray: fixed FHR. Gold: existing tether. Red: displaced helmet attachment. Other parts omitted for diagnosis.',font=F(17),fill='#43586b')
dest=p/'cc0-ax26-actual-yaw-fhr-screen.png';img.save(dest);print(dest,hashlib.sha256(dest.read_bytes()).hexdigest())
