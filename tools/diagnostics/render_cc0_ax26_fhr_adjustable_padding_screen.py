"""Source mesh comparison of rejected adjustable FHR pad visual candidate."""
from pathlib import Path
import json,hashlib,numpy as np
from PIL import Image,ImageDraw,ImageFont
p=Path('target/driver-redesign-20261229/official-base-human-cc0');z=np.load(p/'cc0-ax26-fhr-adjustable-padding-screen-samples.npz');proof=json.loads((p/'cc0-ax26-fhr-adjustable-padding-screen-proof.json').read_text())
F=lambda n,b=False:ImageFont.truetype('C:/Windows/Fonts/arial'+('bd' if b else '')+'.ttf',n)
img=Image.new('RGB',(1270,675),'#eff3f6');d=ImageDraw.Draw(img);d.text((16,14),'AX26 | detachable FHR padding, one bounded screen',font=F(29,True),fill='#13263c');d.text((16,57),'Same rigid yoke shell, same padding width and thickness. Source geometry only; no safety certification.',font=F(18),fill='#526274')
for i,kind in enumerate(['pad_original','pad_shift']):
 panel=Image.new('RGB',(600,453),'#f7f9fc');dr=ImageDraw.Draw(panel);proj=lambda v:np.asarray(v)[...,[1,0]]*np.array([14,-14])+np.array([300,255])
 for side in 'RL':
  for tri in z['shell_'+side]:
   pp=proj(tri);dr.polygon([tuple(q) for q in pp],fill='#aab7c4')
  for tri in z[kind+'_'+side]:
   pp=proj(tri);dr.polygon([tuple(q) for q in pp],fill='#4c86a1')
  # fixed shell outline from actual source bounds for the relevant short overlap region
  if i:
   sg=1 if side=='L' else -1;p0=proj([-.4,sg*12,0]);p1=proj([-.4,sg*12.8,0]);dr.line([tuple(p0),tuple(p1)],fill='#e14c3d',width=5)
 x=18+i*626;img.paste(panel,(x,110));d.text((x,81),'Original separable pad' if i==0 else 'Intact pad shifted outward 8 mm',font=F(23,True),fill='#13263c');
 if i==0:d.text((x,575),'Negative yaw: 8 bare-neck intersections',font=F(20,True),fill='#ad3428')
 else:d.text((x,575),'Negative yaw: 20 bare-neck intersections',font=F(20,True),fill='#ad3428')
d.text((20,625),'Blue: pad. Gray: fixed shell. Red: shift marker. Driver and other components omitted in diagram.',font=F(18),fill='#43586b');dest=p/'cc0-ax26-fhr-adjustable-padding-screen.png';img.save(dest);print(dest,hashlib.sha256(dest.read_bytes()).hexdigest())
