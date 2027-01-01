"""CPU raster of the actual diagnostic GLB for project-local visual inspection.

No new geometry, image synthesis service, compositor or UE screenshot claim.
Reads the GLB POSITION/NORMAL/UV/indices and embedded source material textures.
An ordinary directional-light approximation aids shape inspection.
"""
from pathlib import Path
import argparse,hashlib,io,json,time,sys
import numpy as np
from PIL import Image
sys.path.insert(0,str(Path(__file__).resolve().parent))
from road_v2_geometry import _load_glb,_accessor

def unit(x):
    return x/max(np.linalg.norm(x),1e-12)

def main():
    p=Path('target/driver-redesign-20261229/official-base-human-cc0')
    ap=argparse.ArgumentParser();ap.add_argument('--studio',action='store_true');ap.add_argument('--crest-pose',action='store_true');ap.add_argument('--asset');ap.add_argument('--tag');ap.add_argument('--focus',choices=['full','waist','helmet'],default='full');ap.add_argument('--view',choices=['three-quarter','side','both'],default='both');args=ap.parse_args()
    if args.asset:assert Path(args.asset).name==args.asset and args.asset.endswith('.glb')
    variant=args.tag or ('studio' if args.studio else 'candidate');src=p/(args.asset or ('single-178-clothed-official-'+variant+'-v3.glb'));assert Path(variant).name==variant
    t0=time.monotonic();d,b=_load_glb(src)
    n=next(x for x in d['nodes'] if 'mesh' in x and 'skin' in x)
    assert len(d['skins'][n['skin']]['joints'])==50
    images={}
    for i,x in enumerate(d['images']):
        bv=d['bufferViews'][x['bufferView']];off=bv.get('byteOffset',0);data=b[off:off+bv['byteLength']]
        images[i]=np.asarray(Image.open(io.BytesIO(data)).convert('RGB'),float)/255.
    def texture(i):
        return images[d['textures'][i]['source']]
    P=[];N=[];UV=[];F=[];M=[];JO=[];WE=[];length=0
    for x in d['meshes'][n['mesh']]['primitives']:
        a=x['attributes'];v=_accessor(d,b,a['POSITION']).astype(float)[:,[0,2,1]]*100.;nn=_accessor(d,b,a['NORMAL']).astype(float)[:,[0,2,1]]
        uv=_accessor(d,b,a['TEXCOORD_0']).astype(float);f=_accessor(d,b,x['indices']).reshape(-1,3).astype(int)
        P.append(v);N.append(nn);UV.append(uv);JO.append(_accessor(d,b,a['JOINTS_0']).astype(int));WE.append(_accessor(d,b,a['WEIGHTS_0']).astype('f4'));F.append(f+length);M.extend([x['material']]*len(f));length+=len(v)
    P=np.concatenate(P);N=np.concatenate(N);UV=np.concatenate(UV);F=np.concatenate(F);M=np.asarray(M)
    assert len(F)<40000 and np.isfinite(P).all()
    pose_source=None
    seated=args.crest_pose
    if seated:
        assert variant=='studio'
        pose_source=p/'single-178-clothed-studio-crest-hip-morph-candidate.npz';Z=np.load(pose_source,allow_pickle=False)
        j0=np.concatenate(JO);w0=np.concatenate(WE)
        def key(v,j,w):return (tuple(np.round(v,5)),tuple(j),tuple(w.astype('f4')))
        maps={}
        # Quantize to the exact exported float32 position in meters, then
        # recover source index by rest coordinate and exact joint weights.
        vv=(Z['vertices'][:,[0,2,1]]*.01).astype('f4').astype(float)[:,[0,2,1]]*100.
        for i,(v,j,w)in enumerate(zip(vv,Z['joints'],Z['weights'])):maps.setdefault(key(v,j,w),[]).append(i)
        ii=[]
        for v,j,w in zip(P,j0,w0):
            choices=maps[key(v,j,w)];a=Z['actual_pose_positions'][choices];assert np.max(abs(a-a[0]))<1e-5;ii.append(choices[0])
        P=Z['actual_pose_positions'][ii]
        # Actual posed geometry normals; glTF winding after UE reflection
        # reverses. Preserve true posed silhouette, including the morph.
        q=P[F];face=-np.cross(q[:,1]-q[:,0],q[:,2]-q[:,0]);N=np.zeros_like(P)
        for k in range(3): np.add.at(N,F[:,k],face)
        N/=np.maximum(np.linalg.norm(N,axis=1)[:,None],1.e-12)
        # Add only genuine measured seat and physical wheel/pedal triangles,
        # not an invented cockpit or UI. Old incompatible trim omitted and
        # source role explicitly stated in the proof.
        seat=np.load(p/'cc0-crest-final-fixed-bucket-candidate.npz'); controls=np.load(p.parent/'crest-v22-low-fixed-seat-neutral-candidate.npz')
        d['materials'].extend([dict(name='diagnostic actual seat',pbrMetallicRoughness=dict(baseColorFactor=[.16,.17,.19,1.],roughnessFactor=.8)),dict(name='diagnostic actual wheel/pedal',pbrMetallicRoughness=dict(baseColorFactor=[.20,.20,.21,1.],roughnessFactor=.45))])
        for arr,k in [(seat[x],8)for x in ('cushion','back','head','rails','mounts')]+[(controls[x],9)for x in ('wheel','pedal_0','pedal_1','mount_0','mount_1')]:
            start=len(P);xyz=arr.reshape(-1,3);nn=np.cross(arr[:,1]-arr[:,0],arr[:,2]-arr[:,0]);nn/=np.maximum(np.linalg.norm(nn,axis=1)[:,None],1e-12);P=np.concatenate([P,xyz]);N=np.concatenate([N,np.repeat(nn,3,axis=0)]);UV=np.concatenate([UV,np.zeros((len(xyz),2))]);F=np.concatenate([F,np.arange(start,start+len(xyz)).reshape(-1,3)]);M=np.r_[M,np.full(len(arr),k)]
    lo=P.min(0);hi=P.max(0);center=(lo+hi)*.5
    W,H=800,920
    # Compare original and revised actual adult under exactly the same camera.
    # Fixed reference bounds from the previous approved diagnostic figure.
    if not seated:
        center=np.array([2.7172953,-.0000014,-.9388834]);view_height=181.1058462*1.12
        if args.focus=='waist':center=np.array([1.5,0.,19.]);view_height=56.
        if args.focus=='helmet':center=np.array([2.8,0.,75.5]);view_height=38.
    for label,direction in ([('three-quarter',(1.9,-3.,1.3)),('side',(0.,-1.,.02))] if seated else [('three-quarter',(3.,-2.5,0.7)),('side',(0.,-1.,.035))]):
        if args.view!='both' and label!=args.view:continue
        eye=unit(np.array(direction));right=unit(np.cross([0.,0.,1.],eye));up=unit(np.cross(eye,right))
        scale=max((hi[2]-lo[2])*1.12/H,(hi[0]-lo[0])*1.12/W) if seated else view_height/H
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
                im=texture(m['baseColorTexture']['index']);qUV=B@UV[f];ii=(np.floor(qUV[:,0]*im.shape[1]).astype(int)%im.shape[1]);jj=(np.floor(qUV[:,1]*im.shape[0]).astype(int)%im.shape[0]);col=np.power(im[jj,ii],2.2)*base
            else:col=np.repeat(base[None],len(B),axis=0)
            diffuse=.45+.65*np.maximum(nn@key,0.)+.21*np.maximum(nn@fill,0.)+.16*np.maximum(nn@rim,0.)
            rough=float(m.get('roughnessFactor',.6));metal=float(m.get('metallicFactor',0.));h=unit(key+eye)
            spec=(.10+.25*metal)*np.power(np.maximum(nn@h,0.),max(3.,2./max(rough,.08)**2))
            coat=mat.get('extensions',{}).get('KHR_materials_clearcoat',{});strength=float(coat.get('clearcoatFactor',0.));cr=max(.08,float(coat.get('clearcoatRoughnessFactor',.1)))
            if strength>0:
                cos=np.maximum(nn@eye,0.);reflection=2.*cos[:,None]*nn-eye
                # Two broad studio softboxes; analytic clear-coat approximation.
                k1=unit(np.array([.8,-.4,1.]));k2=unit(np.array([-.2,.8,.7]));env=np.exp(-((1.-reflection@k1)/(.09+cr))**2)+.55*np.exp(-((1.-reflection@k2)/(.12+cr))**2)
                fresnel=.04+.96*(1.-cos)**5;spec+=strength*(.22*env+.45*np.power(np.maximum(nn@h,0.),max(3.,2./cr**2)))*(.28+fresnel)
            linear=np.clip(col*diffuse[:,None]+spec[:,None],0.,1.)
            cc=np.power(linear,1./2.2)*255.
            rgb[y0:y1+1,x0:x1+1][mask]=cc;buf[mask]=dep[mask]
        Image.fromarray(np.uint8(np.clip(rgb,0,255))).save(p/f'official-clothed-{'crest-seated' if seated else 'neutral'}-cpu-{variant}-{args.focus}-{label}.png',optimize=True)
    proof=dict(source_sha256=hashlib.sha256(src.read_bytes()).hexdigest(),triangles=len(F),vertices=len(P),bones=50,bounds_cm=[lo.tolist(),hi.tolist()],render_seconds=round(time.monotonic()-t0,3),renderer='CPU actual GLB mesh z-buffer/texture/directional light; not Blender/UE',resolution=[W,H],pose_source_sha256=(hashlib.sha256(pose_source.read_bytes()).hexdigest() if pose_source else None),limitation=('Actual measured Crest posed mesh + genuine corrected seat/old physical controls. No old incompatible trim, no UE or final motion claim.' if seated else 'Neutral A posture only, no claim of final seated fit or motion.'))
    (p/f'official-clothed-{'crest-seated' if seated else 'neutral'}-cpu-{variant}-{args.focus}-proof.json').write_text(json.dumps(proof,indent=2));print(json.dumps(proof))
if __name__=='__main__':main()
