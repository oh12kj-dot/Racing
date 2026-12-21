from pathlib import Path
from PIL import Image,ImageDraw,ImageFont
import numpy as np,json
d=Path('native-mc-arch-from-523-01');real=Image.open('../racing-sol-road-metrology/whole-r8/mc_side_basis.jpg').convert('RGB')
def f(n):return ImageFont.truetype("C:/Windows/Fonts/meiryo.ttc",n)
sheet=Image.new('RGB',(1260,790),'#111820');z=ImageDraw.Draw(sheet)
z.text((23,9),'Maserati MC20  |  スポーク越しに見えたボディ色を検証',font=f(29),fill='white')
for x,n in [(24,'実車写真・純正ホイール'),(440,'修正前・ゲーム実機'),(850,'修正候補・ゲーム実機')]:z.text((x,70),n,font=f(20),fill='white')
summary={}
for j,(name,cx,cy,xp) in enumerate([('front_angle',202,169,192),('rear_angle',297,168,532)]):
 yy=110+j*290
 # preserve image aspect AND full aperture margin
 if j==0:label='前輪'
 else:label='後輪'
 z.text((25,yy),label,font=f(16),fill='#a9c9dc')
 for i,k in enumerate(['reference','stock','candidate']):
  if i==0: box=(xp-82,156-62,xp+82,156+58);im=real.crop(box)
  else:
   im=Image.open(d/k/('m3_mc_wheelhouse_'+name+'.png')).convert('RGB')
   coords=[(360,110),(365,115),(350,98)] if j==0 else [(175,100),(140,105),(160,115)]
   a=np.array(im).astype(int)
   for ix,(X,Y) in enumerate(coords):
    t=a[4*Y-8:4*Y+8,4*X-8:4*X+8,:]
    fl=(t[:,:,1]-t[:,:,0]>35)&(t[:,:,2]-t[:,:,0]>35)&(np.abs(t[:,:,1]-t[:,:,2])<28)&(t[:,:,1]>65)
    summary.setdefault(name,{}).setdefault(k,[]).append([X,Y,round(float(fl.mean()),3),np.median(t,axis=(0,1)).tolist()])
   im=im.crop((4*(cx-109),4*(cy-116),4*(cx+109),4*(cy+45))).copy()
  im.thumbnail((399,247),Image.Resampling.LANCZOS)
  if i==0:im=im.resize((338,247),Image.Resampling.LANCZOS)
  sheet.paste(im,(26+410*i,yy+34))
z.text((22,710),'比較範囲はホイールハウス内の見え方です。実車とゲームのカメラ角度、ホイール意匠、塗色は異なります。',font=f(16),fill='#d6e1ea')
z.text((22,741),'旧ゲーム画像と新候補は同じ車・同じフレーム・同じカメラ。デスクトップには未反映。',font=f(16),fill='#d6e1ea')
sheet.save(d/'MC20-wheel-housing-native-comparison.jpg',quality=93)
print(json.dumps(summary))
