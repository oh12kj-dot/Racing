"""CPU raster of the actual diagnostic GLB for project-local visual inspection.

No new geometry, image synthesis service, compositor or UE screenshot claim.
Reads the GLB POSITION/NORMAL/UV/indices and embedded source material textures.
An ordinary directional-light approximation aids shape inspection.
"""
from pathlib import Path
import hashlib,io,json,time,sys
import numpy as np
from PIL import Image
sys.path.insert(0,str(Path(__file__).resolve().parent))
from road_v2_geometry import _load_glb,_accessor

def unit(x):
    return x/max(np.linalg.norm(x),1e-12)

def main():
    p=Path('target/driver-redesign-20261229/official-base-human-cc0')
    variant='studio' if '--studio' in sys.argv else 'candidate'; src=p/('single-178-clothed-official-'+variant+'-v3.glb');t0=time.monotonic();d,b=_load_glb(src)
    n=next(x for x in d['nodes'] if 'mesh' in x and 'skin' in x)
    assert len(d['skins'][n['skin']]['joints'])==50
    images={}
    for i,x in enumerate(d['images']):
        bv=d['bufferViews'][x['bufferView']];off=bv.get('byteOffset',0);data=b[off:off+bv['byteLength']]
        images[i]=np.asarray(Image.open(io.BytesIO(data)).convert('RGB'),float)/255.
    def texture(i):
        return images[d['textures'][i]['source']]
    P=[];N=[];UV=[];F=[];M=[];length=0
    for x in d['meshes'][n['mesh']]['primitives']:
        a=x['attributes'];v=_accessor(d,b,a['POSITION']).astype(float)[:,[0,2,1]]*100.;nn=_accessor(d,b,a['NORMAL']).astype(float)[:,[0,2,1]]
        uv=_accessor(d,b,a['TEXCOORD_0']).astype(float);f=_accessor(d,b,x['indices']).reshape(-1,3).astype(int)
        P.append(v);N.append(nn);UV.append(uv);F.append(f+length);M.extend([x['material']]*len(f));length+=len(v)
    P=np.concatenate(P);N=np.concatenate(N);UV=np.concatenate(UV);F=np.concatenate(F);M=np.asarray(M)
    assert len(F) in (15668,16006) and np.isfinite(P).all()
    lo=P.min(0);hi=P.max(0);center=(lo+hi)*.5
    W,H=800,920
    for label,direction in [('three-quarter',(3.,-2.5,0.7)),('side',(0.,-1.,.035))]:
        eye=unit(np.array(direction));right=unit(np.cross([0.,0.,1.],eye));up=unit(np.cross(eye,right))
        scale=(hi[2]-lo[2])*1.12/H
        Q=(P-center)@np.column_stack([right,up,eye]);Q[:,:2]/=scale;Q[:,0]+=W*.5;Q[:,1]=H*.5-Q[:,1]
        Y,X=np.mgrid[:H,:W];dist=((X-W*.5)/(W*.85))**2+((Y-H*.46)/(H*.84))**2
        level=np.clip(.115+.055*(1.-dist),.10,.19);rgb=np.stack([level*.95,level,level*1.10],axis=2)*255.
        depth=np.full((H,W),-np.inf)
        key=unit(eye*.7+np.array([.4,-.3,1.]));fill=unit(np.array([-.4,.7,.5]));rim=unit(np.array([-.8,-.4,.5]))
        for f,k in zip(F,M):
            q=Q[f];x0=max(0,int(np.floor(q[:,0].min())));x1=min(W-1,int(np.ceil(q[:,0].max())));y0=max(0,int(np.floor(q[:,1].min())));y1=min(H-1,int(np.ceil(q[:,1].max())))
            if x1<x0 or y1<y0:continue
            a,b0,c=q[:,:2];D=(b0[1]-c[1])*(a[0]-c[0])+(c[0]-b0[0])*(a[1]-c[1])
            if abs(D)<1e-9:continue
            yy,xx=np.mgrid[y0:y1+1,x0:x1+1];xx=xx+.5;yy=yy+.5
            u=((b0[1]-c[1])*(xx-c[0])+(c[0]-b0[0])*(yy-c[1]))/D
            v=((c[1]-a[1])*(xx-c[0])+(a[0]-c[0])*(yy-c[1]))/D;w=1.-u-v
            dep=u*q[0,2]+v*q[1,2]+w*q[2,2];buf=depth[y0:y1+1,x0:x1+1]
            mask=(u>=-1e-7)&(v>=-1e-7)&(w>=-1e-7)&(dep>buf)
            if not mask.any():continue
            B=np.column_stack([u[mask],v[mask],w[mask]]);nn=B@N[f];nn/=np.maximum(np.linalg.norm(nn,axis=1)[:,None],1e-12)
            # Outward source normals, diffuse plus roughness-driven highlight.
            mat=d['materials'][int(k)];m=mat.get('pbrMetallicRoughness',{});base=np.asarray(m.get('baseColorFactor',[1.,1.,1.,1.])[:3])
            if 'baseColorTexture'in m:
                im=texture(m['baseColorTexture']['index']);qUV=B@UV[f];ii=(np.floor(qUV[:,0]*im.shape[1]).astype(int)%im.shape[1]);jj=(np.floor(qUV[:,1]*im.shape[0]).astype(int)%im.shape[0]);col=im[jj,ii]*base
            else:col=np.repeat(base[None],len(B),axis=0)
            diffuse=.45+.65*np.maximum(nn@key,0.)+.21*np.maximum(nn@fill,0.)+.16*np.maximum(nn@rim,0.)
            rough=float(m.get('roughnessFactor',.6));metal=float(m.get('metallicFactor',0.));h=unit(key+eye)
            spec=(.10+.25*metal)*np.power(np.maximum(nn@h,0.),max(3.,2./max(rough,.08)**2))
            cc=np.clip(col*diffuse[:,None]+spec[:,None],0.,1.)*255.
            rgb[y0:y1+1,x0:x1+1][mask]=cc;buf[mask]=dep[mask]
        Image.fromarray(np.uint8(np.clip(rgb,0,255))).save(p/f'official-clothed-neutral-cpu-{variant}-{label}.png',optimize=True)
    proof=dict(source_sha256=hashlib.sha256(src.read_bytes()).hexdigest(),triangles=len(F),vertices=len(P),bones=50,bounds_cm=[lo.tolist(),hi.tolist()],render_seconds=round(time.monotonic()-t0,3),renderer='CPU actual GLB mesh z-buffer/texture/directional light; not Blender/UE',resolution=[W,H],limitation='Neutral A posture only, no claim of final seated fit or motion.')
    (p/f'official-clothed-neutral-cpu-{variant}-proof.json').write_text(json.dumps(proof,indent=2));print(json.dumps(proof))
if __name__=='__main__':main()
