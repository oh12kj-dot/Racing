from PIL import Image,ImageDraw
from urllib.request import urlopen
from pathlib import Path
from io import BytesIO
url='https://customer-cuf69xprmkaqooxd.cloudflarestream.com/ddc4fe46e5432c6bcabeea1e7b2bb4ed/thumbnails/thumbnail.jpg'
out=Path('cam-exterior-vid');out.mkdir(exist_ok=True)
s=Image.new('RGB',(450,342));dd=ImageDraw.Draw(s)
for i,t in enumerate((0,2,4,6,8,10,14,19,25)):
 try:
  r=urlopen(f'{url}?time={t}s&width=960',timeout=5)
  im=Image.open(BytesIO(r.read())).convert('RGB');im.save(out/f'{t:02}.jpg',quality=91);im.thumbnail((149,95));s.paste(im,((i%3)*150,(i//3)*114));dd.text(((i%3)*150+3,(i//3)*114+95),str(t),fill='white')
 except Exception as e:print(t,str(e)[:120])
s.save(out/'contact.jpg',quality=77)

