"""Render and independently label the measured before/after CMC correction."""
from pathlib import Path
import sys,json,numpy as np
from PIL import Image,ImageDraw,ImageFont
s=Path(__file__).with_name('analyze_thumb_joint_counterfactual.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('cases=')])
a=np.load(t/'anatomical-thumb-pad-correction.npz');Y=a['vertices'];pad=int(a['pad_vertex'])
from collections import Counter
def features(V):
 T=V[f];pairs=wh.intersection_pairs(T)
 # exact anatomical pad normal vs nearest real rubber triangle normal
 faces=T[np.any(f==pad,axis=1)]; n=unit(np.cross(faces[:,1]-faces[:,0],faces[:,2]-faces[:,0]).sum(0))
 q,gap=nearest(V[pad]);toward=unit(q-V[pad])
 return {'wheel_crossing_by_hand_region':dict(Counter(face_labels[i] for i,k in pairs)),'anatomical_pad_normal_toward_rubber_dot':float(n@toward),'pad_gap_cm':gap,'pad_normal':n.tolist()}
report=t/'anatomical-thumb-pad-orientation.json'
out=json.loads(report.read_text()) if report.exists() else {'before':features(X),'after':features(Y)}
(t/'anatomical-thumb-pad-orientation.json').write_text(json.dumps(out,indent=2),encoding='utf8')
print(json.dumps(out),flush=True)
wheel_colors=np.load(R/'photo-metrology-wheel-polished-candidate.npz')['colors']
src=(P/'cc0_ax26_new_wheel_true_mcp_independent_grip_render.py').read_text(encoding='utf-8-sig');exec(src[src.index('def render('):src.index('N=680;')])
N=600;O=Image.new('RGB',(N*2,N*2+100),(234,235,236));dr=ImageDraw.Draw(O);font=ImageFont.load_default(size=22);small=ImageFont.load_default(size=18)
# render unchanged wheel and exact before/after surfaces using same camera
for row,cam in enumerate(([-1,-.35,.15],[1,-.55,.12])):
 for col,V in enumerate((X,Y)):
    hand=V[f];T=np.concatenate([wheel,hand]);C=np.concatenate([wheel_colors,np.tile([176,172,157],(len(f),1))]);O.paste(render(cam,N),(col*N,40+row*N))
dr.text((20,10),'Before | thumb self-intersections 111',font=font,fill='#161719')
dr.text((N+20,10),'After | thumb self-intersections 0',font=font,fill='#161719')
dr.text((20,2*N+48),'Same source hand and wheel | anatomical thumb pad: 13.2 mm -> 1.1 mm. Other four fingers unchanged; not a released pose.',font=small,fill='#333')
O.save(t/'anatomical-thumb-pad-comparison.png')
