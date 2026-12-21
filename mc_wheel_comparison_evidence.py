import sys
from pathlib import Path
import numpy as np
from PIL import Image,ImageDraw,ImageFont
sys.path.insert(0,str(Path('mc-alloy/tools').resolve()));import audit_mc20_window_alloy as F
root=Path('../racing-sol-road-metrology');p=Path('native-mc-arch-from-523-01');jp=lambda n:ImageFont.truetype('C:/Windows/Fonts/meiryo.ttc',n)
out=Image.new('RGB',(1320,595),'#101923');d=ImageDraw.Draw(out)
d.text((20,10),'Maserati MC20  |  ホイールの形状を実車写真から測定',font=jp(31),fill='white')
for i,label in enumerate(['実車・正面寄りの前輪','ゲーム実機・変更前','別角度の実車＋新形状の投影']):
 d.text((20+i*438,77),label,font=jp(19),fill='#e4eaf0')
src=Image.open(root/'refs/mc_hero_mc20_hero_desktop.jpg').convert('RGB').crop((601,398,793,592));src.thumbnail((405,390));src=src.resize((357,362),Image.Resampling.LANCZOS);out.paste(src,(48,125))
src=Image.open(p/'candidate/m3_mc_wheelhouse_front_angle.png').convert('RGB');src=src.crop((525,383,1125,981)).resize((360,360),Image.Resampling.LANCZOS);out.paste(src,(476,126))
im=Image.open(root/'whole-r8/mc_side_basis.jpg').convert('RGB').crop((146,110,239,204)).resize((360,364),Image.Resampling.LANCZOS);dd=ImageDraw.Draw(im)
for angle in [0,120,240]:
 pts=(F.projection(F.sc,F.sb,angle)-[146,110])*np.array([360/93,364/94]);dd.line([tuple(z) for z in pts]+[tuple(pts[0])],fill='#23efb5',width=2)
out.paste(im,(913,124));d.text((20,520),'実車は3つの閉じた窓。現行の5組の枝分かれスポークとは、形状そのものが違います。',font=jp(20),fill='white')
d.text((20,557),'緑は新ソース形状の投影線で、ゲーム画面ではありません。中央は先のフェンダー修正後・ホイール変更前です。',font=jp(17),fill='#b5cad7')
out.save(p/'MC20-alloy-real-stockscreen-projection.jpg',quality=92)
