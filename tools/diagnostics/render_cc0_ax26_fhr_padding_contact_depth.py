"""Overlay existing actual-source contact triangles on unchanged pad geometry."""
from pathlib import Path
import hashlib,json,numpy as np
from PIL import Image,ImageDraw,ImageFont
p=Path('target/driver-redesign-20261229/official-base-human-cc0');g=np.load(p/'cc0-ax26-fhr-adjustable-padding-screen-samples.npz');s=np.load(p/'cc0-ax26-fhr-padding-contact-depth-samples.npz');rows=json.loads((p/'cc0-ax26-fhr-padding-contact-depth-proof.json').read_text())['rows'];F=lambda n,b=False:ImageFont.truetype('C:/Windows/Fonts/arial'+('bd' if b else '')+'.ttf',n)
img=Image.new('RGB',(1240,650),'#eff3f6');d=ImageDraw.Draw(img);d.text((18,14),'AX26 | soft pad contact, depth and location',font=F(28,True),fill='#13263c');d.text((18,54),'Actual source geometry at recorded steering extremes. Side view: forward right, height up.',font=F(19),fill='#526274')
for i,(label,side) in enumerate([('negative','L'),('positive','R')]):
 panel=Image.new('RGB',(590,442),'#f9fbfd');dr=ImageDraw.Draw(panel)
 def proj(t):return np.asarray(t)[...,[0,2]]*np.array([40.,-40.])+np.array([410.,2520.])
 pad=g['pad_original_'+side];pad=pad[(pad[:,:,0].max(1)>-8.5)&(pad[:,:,0].min(1)<-2.)]
 for t in pad:dr.polygon([tuple(a) for a in proj(t)],fill='#89a6ba')
 for k,c in [('clothed','#deb465'),('bare','#d3453b')]:
  for t in s[label+'_'+k]:dr.polygon([tuple(a) for a in proj(t)],fill=c,outline='#99805c' if k=='clothed' else '#a62c25')
 x=16+i*612;img.paste(panel,(x,112));d.text((x,80),'Left turn • -5.92°' if i==0 else 'Right turn • +6.62°',font=F(22,True),fill='#13263c');v=[r for r in rows if r['label']==label]
 d.text((x,562),f"Max local face-normal depth: suit {v[0]['max_local_signed_depth_cm']*10:.2f}mm / skin {v[1]['max_local_signed_depth_cm']*10:.2f}mm",font=F(18,True),fill='#243e52')
 d.text((x,588),f"Sampled vertical depth from underside: suit {v[0]['max_vertical_into_pad_from_underside_cm']*10:.2f}mm",font=F(18),fill='#526274')
d.text((18,624),'Blue: original pad. Gold: suit hit triangles. Red: bare anatomy hit triangles. Projected surfaces, not force or product imagery.',font=F(17),fill='#43586b');dest=p/'cc0-ax26-fhr-padding-contact-depth.png';img.save(dest);print(dest,hashlib.sha256(dest.read_bytes()).hexdigest())
