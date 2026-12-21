from pathlib import Path
from PIL import Image,ImageDraw,ImageFont
p=Path('qa-stock')
font=r'C:\Windows\Fonts\YuGothR.ttc'
f=lambda x: ImageFont.truetype(font,x)
title=f(33); label=f(23); small=f(18)
rows=[('hose','1.95秒｜エアホース接続','車体＋0 cm / 車輪＋0 cm'),
      ('front','4.05秒｜前輪交換','車体＋9 cm / 車輪＋5 cm'),
      ('rear','7.58秒｜後輪交換','車体＋9 cm / 車輪＋5 cm'),
      ('ground','9.23秒｜車体と車輪が接地','車体＋0 cm / 車輪＋0 cm')]
w,h=888,500
out=Image.new('RGB',(w*2+48,2*(h+54)+104),(14,21,29))
d=ImageDraw.Draw(out)
d.text((15,10),'Race Spectator｜ピット作業の検証',font=title,fill=(235,245,250))
d.text((16,56),'初回ピット停車からの経過時間、同一車両・同一カメラ。高さはシミュレーター内の表示差。',font=small,fill=(170,191,202))
for i,(name,caption,info) in enumerate(rows):
 x,y=16+(i%2)*(w+16),93+(i//2)*(h+54)
 image=Image.open(p/f'm3_{name}.png').convert('RGB')
 out.paste(image,(x,y))
 d.text((x+2,y+h+4),caption,font=label,fill=(239,245,251))
 d.text((x+452,y+h+7),info,font=small,fill=(170,191,202))
out.save(p/'Race-Spectator-Airjack-QA.jpg',quality=90,optimize=True)
