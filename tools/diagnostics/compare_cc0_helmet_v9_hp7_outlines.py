"""Reference silhouette comparison only; no helmet or game asset change."""
from pathlib import Path
import base64,io,json,hashlib,numpy as np
from scipy.ndimage import label,binary_fill_holes
from PIL import Image,ImageDraw
D=Path('target/driver-redesign-20261229/official-base-human-cc0')
hist=D/'calibration-history'
gear=np.load(D/'helmet-studio-realstyle-v6-gear.npz')
p,t,m=[gear[k]for k in ['vertices','triangles','materials']]
head=list(gear['names']).index('head')
mask=np.all((gear['joints'][t]==head)|(gear['weights'][t]<1e-8),axis=(1,2))
tri=p[t[mask]]
newgear=np.load(D/'helmet-studio-realstyle-v9-gear.npz');newtri=newgear['vertices'][newgear['triangles'][mask]]
lo=tri.min((0,1));hi=tri.max((0,1));height=hi[2]-lo[2]
levels=np.linspace(.005,.995,199)
def model_profile(axis,meshtri):
    rows=[]
    for h in levels:
        z=lo[2]+h*height
        q=meshtri[(meshtri[:,:,2].min(1)<=z)&(meshtri[:,:,2].max(1)>=z)]
        pairs=[]
        for i,j in [(0,1),(1,2),(2,0)]:
            a=q[:,i];b=q[:,j]
            ok=(a[:,2]-z)*(b[:,2]-z)<=0
            den=b[:,2]-a[:,2];ok&=abs(den)>1e-10
            x=a[ok]+((z-a[ok,2])/den[ok])[:,None]*(b[ok]-a[ok]);pairs.extend(x[:,axis])
        A=np.array(pairs)
        # side front left, rear right in public profile
        if axis==0:A=-A;center=-(lo[0]+hi[0])/2
        else:center=(lo[1]+hi[1])/2
        rows.append([(A.min()-center)/height,(A.max()-center)/height])
    return np.asarray(rows)
refs=['SIDE','FRONT','REAR']; urls=['https://www.us.bellracing.com/wp-content/uploads/sites/13/2024/07/HP7-EVO-III_B-1024x1024.jpg','https://www.us.bellracing.com/wp-content/uploads/sites/13/2024/07/HP7-EVO-III_C-1024x1024.jpg','https://www.us.bellracing.com/wp-content/uploads/sites/13/2024/07/HP7-EVO-III_D-1024x1024.jpg']
def image_profile(i):
    raw=base64.b64decode((hist/f'hp7-web-reference-{i}.b64').read_text())
    pix=np.asarray(Image.open(io.BytesIO(raw)).convert('RGB'))
    # Segmentation robust to threshold in white studio photo, largest connected body.
    out={}
    for th in [220,235,245]:
        dark=(pix.min(2)<th)
        lab,n=label(dark);sizes=np.bincount(lab.ravel());sizes[0]=0
        dark=binary_fill_holes(lab==sizes.argmax())
        y,x=np.where(dark);x0,x1,y0,y1=x.min(),x.max(),y.min(),y.max();H=y1-y0;C=(x0+x1)/2
        rows=[]
        for h in levels:
            Y=int(round(y1-h*H));xx=np.where(dark[Y])[0]
            rows.append([(xx.min()-C)/H,(xx.max()-C)/H]if len(xx)else[0,0])
        out[th]=(np.asarray(rows),[int(x0),int(y0),int(x1),int(y1)],float((x1-x0)/H))
    return out,hashlib.sha256(raw).hexdigest(),pix.shape[:2]
report=dict(mesh_sha256=hashlib.sha256((D/'helmet-studio-realstyle-v6-gear.npz').read_bytes()).hexdigest(),mesh_bounds_cm=[lo.tolist(),hi.tolist()],source_photo_uncertainty='Manufacturer product photos, not orthographic CAD; lens, viewing angle and optional exterior duct/accessory silhouette unknown, threshold sensitivity measured separately. Normalize silhouette height, not absolute millimeters. Front and rear include hardware; source photos are referenced only, not distributed product.',views=[])
canvas=Image.new('RGB',(1200,500),(250,250,252));draw=ImageDraw.Draw(canvas)
for i,(label0,url)in enumerate(zip(refs,urls)):
    reference,hash0,shape=image_profile(i);rr,bbox,ratio=reference[235]
    mm=model_profile(0 if i==0 else 1,tri);nn=model_profile(0 if i==0 else 1,newtri)
    points={}
    for h in [.05,.10,.15,.25,.35,.50,.65,.75,.85,.90,.95]:
        j=int(np.argmin(abs(levels-h)));r=rr[j];m=mm[j]
        points[str(h)]={'reference_left_right_per_height':r.tolist(),'model_left_right_per_height':m.tolist(),'reference_width_per_height':float(r[1]-r[0]),'model_width_per_height':float(m[1]-m[0]),'model_minus_reference_width_per_height':float((m[1]-m[0])-(r[1]-r[0])),'v9_left_right_per_height':nn[j].tolist(),'v9_width_per_height':float(nn[j,1]-nn[j,0])}
    row=dict(view=label0,url=url,photo_sha256=hash0,photo_shape_px=list(shape),reference_bbox_235=bbox,reference_width_height_by_threshold={str(k):v[2]for k,v in reference.items()},model_width_height=float((hi[0]-lo[0] if i==0 else hi[1]-lo[1])/height),section_samples=points)
    report["views"].append(row)
    draw.text((i*400+15,12),label0+'  | height-normalized outline',fill=(12,12,20))
    cp=i*400+200;scale=295;base=435
    def path(q):
        return [(cp+scale*x,base-scale*h)for x,h in zip(q[:,0],levels)]+[(cp+scale*x,base-scale*h)for x,h in zip(q[::-1,1],levels[::-1])]
    for h in [.1,.25,.5,.75,.9]:
        Y=base-scale*h;draw.line((i*400+18,Y,i*400+382,Y),fill=(222,222,227),width=1)
    draw.line(path(rr)+path(rr)[:1],fill=(20,80,155),width=3)
    draw.line(path(mm)+path(mm)[:1],fill=(185,29,50),width=2)
    draw.line(path(nn)+path(nn)[:1],fill=(20,135,70),width=3)
    draw.text((i*400+15,455),f'HP7 {ratio:.3f}   V6 {row["model_width_height"]:.3f}',fill=(20,20,28))
draw.text((20,478),'BLUE: official HP7 photo (perspective unknown); RED: V6 mesh; GREEN: V9 corrected mesh. Height-normalized, not OEM CAD.',fill=(20,20,28))
out=D/'helmet-v9-hp7-silhouette-comparison.png';canvas.save(out)
report['comparison_sha256']=hashlib.sha256(out.read_bytes()).hexdigest()
(D/'helmet-v9-hp7-silhouette-comparison.json').write_text(json.dumps(report,indent=2))
for row in report["views"]:
 print(row["view"],row["reference_width_height_by_threshold"],row["model_width_height"])
 for h,r in row['section_samples'].items():print(h,round(r['reference_width_per_height'],3),round(r['model_width_per_height'],3),round(r['model_minus_reference_width_per_height'],3))
