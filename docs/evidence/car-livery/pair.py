import sys
from PIL import Image, ImageDraw
def pair(a,b,out,label=''):
    A=Image.open(a).convert('RGB'); B=Image.open(b).convert('RGB')
    w=950; h=int(A.height*w/A.width)
    A=A.resize((w,h),Image.LANCZOS); B=B.resize((w,h),Image.LANCZOS)
    im=Image.new('RGB',(w*2+6,h),(255,0,255)); im.paste(A,(0,0)); im.paste(B,(w+6,0))
    d=ImageDraw.Draw(im); d.text((8,6),'BEFORE '+label,fill=(255,255,0)); d.text((w+14,6),'AFTER '+label,fill=(255,255,0))
    im.save(out)
if __name__=='__main__':
    for wx in ('dry','rain'):
        for c in (1,2,3,4,5):
            for ang in ('front','left','rear','aftleft'):
                pair(f'before-{wx}/m3_car{c}_{ang}.png',f'after-{wx}/m3_car{c}_{ang}.png',f'images/{wx}_car{c}_{ang}.png',f'{wx} car{c} {ang}')
        for t in ('12','30','48','66','84','100'):
            pair(f'before-dir-{wx}/m3_dir_{t}.png',f'after-dir-{wx}/m3_dir_{t}.png',f'images/dir_{wx}_{t}.png',f'{wx} director t={t}')
