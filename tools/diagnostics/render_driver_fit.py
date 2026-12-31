"""Render source-derived GT3 Crest adult/legacy fit cross-section, in centimeters.
Not a UE screenshot and not full collision validation."""
import json,sys,math
from pathlib import Path
from PIL import Image,ImageDraw,ImageFont
p=Path(sys.argv[1]);a=next(x for x in json.loads((p/'adult-fit-178.json').read_text()) if 'crest' in x['source']);d=json.loads((p/'driver-crest-v3.json').read_text());h=a['legacy']['hip'];wh=a['legacy']['wheel'];q=d['pelvis_vehicle_cm'];head=d['head_vehicle_cm'];f=d['fitted']['R']
img=Image.new('RGB',(1200,760),'#eff2f5');draw=ImageDraw.Draw(img);font=ImageFont.truetype('C:/Windows/Fonts/arial.ttf',22);small=ImageFont.truetype('C:/Windows/Fonts/arial.ttf',17);big=ImageFont.truetype('C:/Windows/Fonts/arialbd.ttf',31);bold=ImageFont.truetype('C:/Windows/Fonts/arialbd.ttf',21)
draw.text((38,22),'Crest: adult driver needs a different interior contact layout',font=big,fill='#172235');draw.text((40,61),'Measured source-space geometry (cm) — not an actual UE camera image',font=font,fill='#4b596b')
x0,z0=45,696;k=3.8
xy=lambda x,z:(x0+(x+105)*k,z0-z*k)
for z in range(0,141,20):
 x,y=xy(-95,z);draw.line([xy(-95,z),xy(65,z)],fill='#d6dce4',width=1);draw.text((x-28,y-10),str(z),font=small,fill='#5f6b7c')
for x in range(-80,61,20):
 draw.line([xy(x,0),xy(x,140)],fill='#e2e6eb');xx,yy=xy(x,0);draw.text((xx-13,yy+8),str(x),font=small,fill='#5f6b7c')
def line(points,color,width=4):draw.line([xy(x,z) for x,z in points],fill=color,width=width,joint='curve')
def ball(x,z,r,fill,outline=None):
 cx,cy=xy(x,z);rr=r*k;draw.ellipse((cx-rr,cy-rr,cx+rr,cy+rr),fill=fill,outline=outline,width=2)
def pt(v):return(q[0]+v[0]*100,q[2]+v[2]*100)
# source floor and proposed occupant region
line([(-75,10.2),(45,10.2)],'#8290a2',4);line([(-70,h[2]-18),(33,h[2]-18)],'#bb3f33',5)
line([(-65,h[2]-2.25),(h[0]+13,h[2]-2.25)],'#bb3f33',8)
line([(-66,q[2]-12),(q[0]+19,q[2]-12)],'#268160',8)
ball(wh[0],wh[2],12,'#dce2ea','#435265')
# Legacy skeletal simplified physical landmarks (drawn as segments only)
old='#c44b3e';new='#23648a'
line([(h[0],h[2]),(h[0]-3,h[2]+18),(h[0]-3.2,h[2]+34)],old,7)
ball(h[0],h[2],1.8,old);ball(h[0]-3.2,h[2]+34,12.65,None,old)
line([(h[0],h[2]),(h[0]+30,h[2]+2),(h[0]+57,h[2]-8)],old,6);ball(h[0]+57,h[2]-8,1.8,old)
line([pt(f['hip']),pt(f['knee']),pt(f['ankle'])],new,9);line([pt(f['ankle']),(q[0]+83.4,q[2]-14.8)],new,9);line([(q[0],q[2]),pt(f['shoulder']),(head[0],head[2])],new,8);line([pt(f['shoulder']),pt(f['elbow']),pt(f['wrist']),pt(f['grip'])],new,7)
ball(head[0],head[2],14.5,None,new);ball(q[0],q[2],2,new);ball(*pt(f['knee']),1.5,new)
# Annotate measured vertical differences
lx=740;draw.rounded_rectangle((lx,115,1167,677),radius=12,fill='white',outline='#d5dce5',width=2)
for i,(lab,txt,col) in enumerate([('Legacy miniature', 'Pelvis 71.45 cm',old),('Adult 178 cm', 'Pelvis 43.87 cm',new),('Required pelvis drop', '27.58 cm',new),('Legacy generated floor', '53.45 cm',old),('Adult pelvis beneath floor', '9.58 cm; lower body intersects',old),('Legacy ankle', '63.45 cm (19.58 above hip)',old),('Proposed ankle', '27.87 cm (16 below hip)',new),('Original GLB floor', '10.20 cm — retained', '#59697a')]):
 y=135+i*63;draw.text((lx+20,y),lab,font=bold,fill=col);draw.text((lx+20,y+27),txt,font=small,fill='#253548')
draw.text((x0,107),'Legacy (red) / adult proposal (blue)',font=font,fill='#172235');draw.text((x0,132),'Green: proposed seat underside; grey: original GLB floor',font=small,fill='#4b596b')
img.save(p/'crest-fit-comparison.png')
