"""Overlay the rejected continuous webbing on the retained native FHR collar."""
from pathlib import Path
import hashlib,json,numpy as np
from PIL import Image,ImageDraw,ImageFont
import sys
sys.path.insert(0,'tools/diagnostics')
from road_v2_geometry import TriangleHash
p=Path('target/driver-redesign-20261229/official-base-human-cc0');a=np.load(p/'cc0-ax26-fhr-sliding-tether-candidate-samples.npz');q=json.loads((p/'cc0-ax26-fhr-sliding-tether-candidate-proof.json').read_text());row=q['rows'][0];web=a['neutral_web'];collar=a['collar'];pairs=TriangleHash(collar,3.).intersection_pairs(web);eyes=np.array([[ -21.5678026854802,-7.5,74.19350591715977],[-21.5678026854802,7.5,74.19350591715977]]);ii=np.unique(pairs[:,0]);near=np.min(np.linalg.norm(web[ii,:,None,:]-eyes[None,None,:,:],axis=3),axis=2);bad=ii[near.max(1)>.75];F=lambda n,b=False:ImageFont.truetype('C:/Windows/Fonts/arial'+('bd' if b else '')+'.ttf',n)
img=Image.new('RGB',(1280,660),'#eff3f6');d=ImageDraw.Draw(img);d.text((18,14),'AX26 | one continuous sliding-tether candidate',font=F(30,True),fill='#13263c');d.text((18,56),'Fixed native collar, existing 1cm strap width, original helmet anchors. Neutral pose fails.',font=F(20),fill='#526274')
for i,(title,axes,scale,offset) in enumerate([('Top view',[1,0],[20,-20],[300,-110]),('Rear view',[1,2],[20,-20],[300,1580])]):
 panel=Image.new('RGB',(600,460),'#f9fbfd');dr=ImageDraw.Draw(panel);proj=lambda v:np.asarray(v)[...,axes]*scale+offset
 # retained collar source mesh and exact continuous ribbon.
 for t in collar:dr.polygon([tuple(x) for x in proj(t)],fill='#b8c3ce')
 for t in a['neutral_helmet']:dr.polygon([tuple(x) for x in proj(t)],fill='#6f8ba2')
 for t in web:dr.polygon([tuple(x) for x in proj(t)],fill='#e5b15f')
 for t in web[bad]:dr.polygon([tuple(x) for x in proj(t)],fill='#d3382e',outline='#b52a24')
 x=18+i*625;img.paste(panel,(x,115));d.text((x,85),title,font=F(23,True),fill='#13263c')
d.text((20,588),f"Length {row['total_cm']:.2f} cm | both anchor gaps 0 | body/helmet 0 | collar outside eyes {row['strap_fixed_hard']['130']} hits",font=F(22,True),fill='#a92d24');d.text((20,632),'Gold: ribbon. Red: collar-crossing stripe outside nominal eye passage. Gray: fixed collar. Blue: helmet. Source diagnostic only.',font=F(17),fill='#43586b');dest=p/'cc0-ax26-fhr-sliding-tether-candidate.png';img.save(dest);print(dest,hashlib.sha256(dest.read_bytes()).hexdigest())
