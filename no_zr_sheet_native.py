from pathlib import Path
from PIL import Image,ImageDraw,ImageFont,ImageOps
import numpy as np
D=Path(__file__).resolve().parent;O=D/'native-nonzr-8e5a-01';Q=D.parent/'racing-sol-road-metrology'
def F(n,b=False):return ImageFont.truetype('C:/Windows/Fonts/meiryo'+('b' if b else '')+'.ttc',n)
bg='#111b27'; canvas=Image.new('RGB',(1320,1740),bg);draw=ImageDraw.Draw(canvas)
def txt(x,y,t,n,c,b=False):draw.text((x,y),t,font=F(n,b),fill=c)
txt(32,18,'市販車3台｜実車写真と、同一フレームでの改修前後',35,'#f0f4f7',True)
txt(33,76,'右2列はUnrealの実描画（開発版）。左右でカメラ・再生フレーム・明るさ補正を固定。実車写真の画角・光は別です。',18,'#c2cfdd')
for x,n,t in [(34,'01','実車参考写真'),(464,'02','改修前（現在の車体ソース）'),(894,'03','改修後（未配信）')]:
 txt(x,124,n,18,'#5fd7be',True);txt(x+40,116,t,22,'#f0f4f7',True)
def add(i,title,key,rf,rbox,abox,notes):
 y=171+i*302;txt(33,y,title,24,'#f1f7f7',True)
 paths=[Q/rf,O/'stock'/f'm3_{key}.png',O/'candidate'/f'm3_{key}.png']
 for j,path in enumerate(paths):
  img=Image.open(path).convert('RGB'); box=rbox if j==0 else abox
  if box is not None:img=img.crop(box)
  if j:
   img=Image.fromarray((255*(np.asarray(img)/255.)**.78).astype(np.uint8))
  cell=(404,184);img=ImageOps.contain(img,cell,Image.Resampling.LANCZOS)
  X=34+430*j;Y=y+46;draw.rounded_rectangle((X,Y,X+cell[0],Y+cell[1]),6,fill='#253445')
  canvas.paste(img,(X+(cell[0]-img.width)//2,Y+(cell[1]-img.height)//2))
 txt(34,y+236,notes,18,'#b9cad5')
add(0,'Aston Martin DB11 AMR｜ドアと後部側窓','db_side_registered','db11_interior_review/db11-2.jpg',(397,288,928,611),(365,285,1590,911),'旧モデルの平行な縦線が、下端につながる曲線に。ハンドル周りと後部側窓も変更。実車は同一個体の写真 #2。')
add(1,'DB11 AMR｜メーターの奥行き','db_driver_side_dials','db11_interior_review/db11-23.jpg',None,(582,458,1382,1058),'平らな板から円形ベゼルと奥まった左右表示へ。ハンドルのリムで上部が隠れるため、この画角で全表示は検証できません。')
add(2,'Chevrolet Camaro ZL1 1LE｜フロントバンパー','cam_fascia_axis','whole-r8/cam_front_basis.jpg',(0,143,800,520),(400,391,1515,923),'下側グリルの角の丸みと奥行きを変更。実車の鋭い光学部品、六角メッシュ、ボンネットの起伏はまだ一致しません。')
add(3,'Maserati MC20 Coupé｜ステアリング','mc_passenger_seated','refs/mc_interior_02-desktop.jpg',None,(0,335,1000,1030),'右は実際の助手席カメラ。赤い突起を廃止し、リムとスイッチの内寄り配置を修正。ドライバーの手で一部は隠れます。')
add(4,'MC20｜未解消：前輪の奥に残るボディ色','mc_wheelhouse_front_angle','whole-r8/mc_side_basis.jpg',(125,125,255,224),(540,362,1060,916),'ホイール上半分に残る水色は実写と異なります。内張りを追加しただけでは消えていないため、この項目は不合格です。')
txt(32,1690,'実車：Aston Martin of Greenwich／Cars & Bids（2024 ZL1 1LE 6MT）／Maserati公式  •  2026-12-19',17,'#a4b6c9')
canvas.save(O/'ROAD3-native-A-B-vs-real.jpg',quality=92)

