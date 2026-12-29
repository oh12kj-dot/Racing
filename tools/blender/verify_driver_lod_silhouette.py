"""Projected source silhouette comparison (no image/session writes, just summary)."""
from pathlib import Path
import sys,json,math
import numpy as np
from PIL import Image,ImageDraw
from scipy.ndimage import distance_transform_edt
from rebind_driver_lods import read,accessor

def geom(p):
 d,b=read(p);out=[]
 for q in d['meshes'][0]['primitives']:
  v=accessor(d,b,q['attributes']['POSITION']);i=accessor(d,b,q['indices']).reshape(-1,3)
  out.append(v[i])
 return np.concatenate(out)

def screen(T,dir,center,scale):
 # GLB vertical +Y; horizontal camera direction in XZ plane.
 d=np.asarray(dir,float);d/=np.linalg.norm(d);u=np.cross([0,1,0],d)
 R=np.stack([u,[0,-1,0]],axis=1);return ((T-center)@R)*scale+128.

def mask(T):
 im=Image.new('1',(256,256));draw=ImageDraw.Draw(im)
 for t in T:draw.polygon([tuple(x)for x in t],fill=1)
 return np.array(im,dtype=bool)

def compare(A,B):
 both=A&B;union=A|B
 return {'silhouette_iou':float(both.sum()/max(1,union.sum())),
  'reference_px':int(A.sum()),'candidate_px':int(B.sum()),
  'max_missing_px':float(distance_transform_edt(~B)[A].max())if A.any()else 0.,
  'max_added_px':float(distance_transform_edt(~A)[B].max())if B.any()else 0.}

def main():
 p=Path(sys.argv[1]);r=json.loads((p/'lod-source-proof.json').read_text());out=[]
 for row in r['rows']:
  a=geom(Path(row['source']));b=geom(Path(row['output']));center=(a.min((0,1))+a.max((0,1)))*.5
  size=128 if row['level']==1 else 40;scale=size/float(a[:,:,1].max()-a[:,:,1].min())
  z={}
  for name,d in [('front',[1,0,0]),('side',[0,0,1]),('oblique',[1,0,1])]:
   A=mask(screen(a,d,center,scale));B=mask(screen(b,d,center,scale))
   if row['level']==2:
    # Held-out lower body is intentionally omitted; only upper retained
    # silhouette is compared. Real cockpit occlusion remains unverified.
    lo=int(np.ceil(screen(np.asarray(b),d,center,scale)[:,:,1].max()))
    A[lo+1:]=False
   z[name]=compare(A,B)
  out.append({'asset':Path(row['source']).name,'level':row['level'],'projected_body_height_px':size,'views':z})
 (p/'lod-projected-silhouette.json').write_text(json.dumps(out,indent=2));print(json.dumps(out,indent=2))
if __name__=='__main__':main()
