from PIL import Image,ImageFont,ImageDraw,ImageOps,ImageEnhance
from pathlib import Path
import sys,math
import numpy as np
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE/'candidate/tools'))
import audit_db11_door as db, audit_camaro_zl1_mouth as cam
Q=Path(r'C:\Users\oh12k\racing-sol-road-metrology')
O=(253,111,146);N=(20,226,205);P=(255,200,67)
fg='#eaf1f7'; dim='#b7c7d9'; label='#64ddce'
def font(px,b=False):return ImageFont.truetype('C:/Windows/Fonts/'+('meiryob.ttc' if b else 'meiryo.ttc'),px)
def txt(x,y,t,size,col=fg,b=False):draw.text((x,y),t,font=font(size,b),fill=col,stroke_width=0)
def refroi(photo,box,out):
 im=photo.convert('RGB').copy();refd=ImageDraw.Draw(im);width=max(2,int(im.width/295))
 refd.rectangle(box,outline=P,width=width)
 return ImageOps.contain(im,out,Image.Resampling.LANCZOS)
def cropview(photo,box,out):return ImageOps.fit(photo.crop(box),out,method=Image.Resampling.LANCZOS)
def poly(di,poly,color,wd,step=0):
 if not step:di.line(poly,fill=color,width=wd,joint='curve');return
 for a,b in zip(poly,poly[1:]):pass
 # Dash length in source pixels, independent of analytic sampling frequency.
 dist=0
 for (ax,ay),(bx,by) in zip(poly,poly[1:]):
  ln=math.hypot(bx-ax,by-ay);n=max(1,math.ceil(ln))
  for j in range(n):
   l=ln/n
   if int(dist/step)%2==0:
    di.line((ax+(bx-ax)*j/n,ay+(by-ay)*j/n,ax+(bx-ax)*(j+1)/n,ay+(by-ay)*(j+1)/n),fill=color,width=wd)
   dist+=l
def cross(d,x,y,c,r=2):d.line((x-r,y,x+r,y),fill=c,width=1);d.line((x,y-r,x,y+r),fill=c,width=1)
def circ(d,x,y,r,c,wd=2):d.ellipse((x-r,y-r,x+r,y+r),outline=c,width=wd)
def add_panel(y,title,left,right,tag,line1,line2,credit):
 x0=48;cw=532;ch=265
 txt(x0,y,title,29,fg,True);txt(x0+698,y+9,tag,16,label,True)
 txt(x0,y+50,'実車写真（黄色枠：拡大範囲）',17,dim);txt(646,y+50,'同じ実車写真への比較線',17,dim)
 Y=y+83
 draw.rounded_rectangle((x0,Y,x0+cw,Y+ch),12,fill='#192536')
 img.paste(left,(x0+(cw-left.width)//2,Y+(ch-left.height)//2));img.paste(right,(646,Y))
 txt(x0,Y+ch+12,line1,20,fg,True);txt(x0,Y+ch+47,line2,17,dim);txt(x0,Y+ch+78,credit,15,'#8ca1b6')
img=Image.new('RGB',(1226,1580),'#101b29');draw=ImageDraw.Draw(img)
txt(48,28,'市販車3台｜実車写真と形状の比較',41,fg,True)
txt(48,99,'ゲーム画面ではありません。モデルの座標を実車写真の上で比較しています。',21,dim)
for x,c,t in [(50,O,'修正前'),(245,N,'修正後'),(460,P,'実車の採寸点')]:
 draw.line((x,163,x+29,163),fill=c,width=4);txt(x+39,145,t,21,c)
size=(532,265)
photo=Image.open(Q/'db11_interior_review/db11-4.jpg').convert('RGB');box=(336,390,610,550);over=photo.copy();d=ImageDraw.Draw(over)
for name in ('aft','fore'):
 for new,col in ((False,O),(True,N)):
  w=db.points(name,new)
  for segment in (w[:401],w[401:]):
   if len(segment)>1:poly(d,[db.g.project('db_hold',p) for p in segment],col,2,0 if new else 4)
 for x,y in db.hold[name]:cross(d,x,y,P)
for new,col in ((False,O),(True,N)):
 x,y=db.g.project('db_hold',db.points('handle',new)[0]);circ(d,x,y,3.4,col)
x,y=db.hold['handle'][0];cross(d,x,y,P,3)
add_panel(202,'01  Aston Martin DB11 AMR',refroi(photo,box,size),cropview(over,box,size),'ドア輪郭・ハンドル',
 '斜め写真での輪郭のずれ：前縁 10.25 → 3.19 px ／ 後縁 21.60 → 12.11 px',
 '側面写真で形を決め、別の写真で確認。ハンドルの中心にはまだ 15.25 px のずれがあります。','写真：Aston Martin of Greenwich（2019 DB11 AMR、同一個体の写真 #4）')
photo=Image.open(Q/'whole-r8/cam_hold_basis.jpg').convert('RGB');box=(25,412,206,502);over=photo.copy();d=ImageDraw.Draw(over)
for form,col in [(False,O),(True,N)]:
 pts=[cam.H(cam.skin(cam.NOSE,u,v,True,form)) for u,v in cam.rims(2,True,True)]
 curve=[(cam.crosses(pts,y)[1],y) for y in np.arange(426.,493.,.3)]
 poly(d,curve,col,1,2 if not form else 0)
for y,x in cam.quarter:cross(d,x,y,P,1)
add_panel(655,'02  Chevrolet Camaro ZL1 1LE',refroi(photo,box,size),cropview(over,box,size),'下部グリルの手前側の縁',
 '斜め写真14点でのずれ：6.31 → 2.41 px ／ 正面写真18点：4.88 → 4.29 px',
 '正面の幅だけでなく、縁の前後位置を修正。斜め写真も今回の調整に使用しました。','写真：Cars & Bids（2024 ZL1 1LE、6速MT）')
photo=Image.open(Q/'refs/mc_interior_02-desktop.jpg').convert('RGB').resize((730,411),Image.Resampling.LANCZOS);box=(157,180,457,330);over=photo.copy();d=ImageDraw.Draw(over)
for b,col in ((False,O),(True,N)):
 sx=(20.5/(2*(15.65+1.46))) if not b else (14.86/(2*(15.65+1.43+.16*math.exp(-(.14/.27)**2))))
 sz=(2.44/(2*(15.65+1.46))) if not b else (4.68/(2*(15.65+1.43+.16*math.exp(-(.14/.27)**2))))
 dx=417*sx/2;y=213+417*sz
 for x in [304-dx,304+dx]:circ(d,x,y,4,col,2)
for x in [219,395]:cross(d,x,268,P,4)
add_panel(1108,'03  Maserati MC20 Coupé',refroi(photo,box,size),cropview(over,box,size),'ハンドルの左右スイッチ',
 'ボタン間隔 ÷ ハンドル全幅：実車 0.422 ／ 修正前 0.599 → 修正後 0.432',
 'この段だけは透視投影ではなく、実車のリム幅と中央を基準にした位置比較です。','写真：Maserati（初期型 MC20 Coupé、純正インテリア写真 #02）')
img.save(HERE/'ROAD-3cars-photo-metrology-20261219.jpg',quality=93,optimize=True)
im=img.copy();im.thumbnail((460,600));im.save('sheet-thumb.jpg')
