from pathlib import Path
from PIL import Image,ImageDraw,ImageFont
from itertools import islice
import sys,json,numpy as np
d=Path(__file__).resolve().parent;fx=json.loads((d/'nozr_poses.json').read_text());out=d/'native-nonzr-8e5a-01';arm=sys.argv[1] if len(sys.argv)>1 else 'stock'
available=[(k,(out/arm/f'm3_{k}.png')) for k in fx if (out/arm/f'm3_{k}.png').exists()]
if not available:sys.exit(0)
w,h=300,169;S=Image.new('RGB',(3*w,((len(available)+2)//3)*(h+18)),'#152231');draw=ImageDraw.Draw(S)
for i,(name,p) in enumerate(available):
 im=Image.open(p).convert('RGB');j=i//3;k=i%3;S.paste(im.resize((w,h)),(k*w,j*(h+18)+18));draw.text((k*w+4,j*(h+18)+1),name,fill='white')
S.save(out/f'quick-{arm}.jpg')
print(len(available),'captured',arm)
