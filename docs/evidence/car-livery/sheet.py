import sys
from PIL import Image, ImageDraw
# usage: sheet.py out.png cols cellw img1 img2 ...
out=sys.argv[1]; cols=int(sys.argv[2]); cw=int(sys.argv[3]); paths=sys.argv[4:]
ims=[]
for p in paths:
    im=Image.open(p).convert('RGB'); sc=cw/im.width; im=im.resize((cw,int(im.height*sc)),Image.LANCZOS)
    d=ImageDraw.Draw(im); d.text((6,4),p.split('/')[-2][:14]+' '+p.split('/')[-1][3:-4],fill=(255,255,0)); ims.append(im)
rows=(len(ims)+cols-1)//cols; ch=ims[0].height
sheet=Image.new('RGB',(cols*cw+(cols-1)*4,rows*ch+(rows-1)*4),(255,0,255))
for i,im in enumerate(ims): sheet.paste(im,((i%cols)*(cw+4),(i//cols)*(ch+4)))
sheet.save(out)
