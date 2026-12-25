"""Check that the exported rear lens, LED and seat all follow the shipped body."""
from pathlib import Path
import json
import sys
import numpy as np

from check_gt3_openings import facing_depth, load_glb


def samples(triangles, count=260):
    # Barycentres are deliberately off triangle edges.
    return triangles[np.linspace(0, len(triangles)-1, min(count,len(triangles)),dtype=int)].mean(axis=1)


def depth_candidates(triangles, coords):
    lo, hi = coords[:,1:].min(axis=0)-.01, coords[:,1:].max(axis=0)+.01
    return triangles[(triangles.max(axis=1)[:,1:]>=lo).all(axis=1)&
                     (triangles.min(axis=1)[:,1:]<=hi).all(axis=1)]


def clearance(q, triangles):
    ray=q.copy()
    ray[0]=-5.
    return facing_depth(triangles, ray, 0, -1)-(q[0]+5.)


def nearest(points, triangles):
    """Distance to the closest body face. The photo-measured lamps turn onto the
    side of the car, where a gap measured straight along the car says nothing about it."""
    out=[]
    a,b,c=triangles[:,0],triangles[:,1],triangles[:,2]
    n=np.cross(b-a,c-a)
    area=(n*n).sum(axis=1)
    keep=area>1e-16
    a,b,c,n,area=a[keep],b[keep],c[keep],n[keep],area[keep]
    for p in points:
        flat=(((p-a)*n).sum(axis=1)/area)[:,None]*n
        q=p-flat
        side=[(np.cross(v-u,q-u)*n).sum(axis=1)>=0 for u,v in ((a,b),(b,c),(c,a))]
        best=np.where(np.all(side,axis=0),np.linalg.norm(flat,axis=1),np.inf).min()
        for u,v in ((a,b),(b,c),(c,a)):
            e=v-u
            t=np.clip(((p-u)*e).sum(axis=1)/np.maximum((e*e).sum(axis=1),1e-18),0.,1.)[:,None]
            best=min(best,np.linalg.norm(p-u-t*e,axis=1).min())
        out.append(best)
    return np.array(out)


def report(path, strict):
    mesh=load_glb(path)
    body=mesh('body')
    lens=mesh('rear_lamp_covers')
    emitter=mesh('rear_lamps')
    bezels=mesh('rear_lamp_housings_bezels')
    out={}
    for label,part in (('cover',lens),('emitter',emitter),('seat',bezels)):
        points=samples(part)
        candidate=depth_candidates(body,points)
        gap=np.array([clearance(q,candidate) for q in points])
        out[label]={k:float(v) for k,v in zip(('min','median','p95','max'),np.quantile(gap,[0.,.5,.95,1.]))}
        out[label]['probes']=len(points)
        if strict and label in ('cover','emitter'):
            assert np.isfinite(gap).all(), (path,label,'unsupported')
            if path.stem.endswith(('ridge','flare','crest','mesa','ion')):
                gap=nearest(points,body)
                out[label]['nearest_max']=float(gap.max())
                assert gap.max()<.012, (path,label,out[label])
            assert np.quantile(gap,.98)<.012, (path,label,out[label])
        if strict and label=='seat':
            assert ((gap<-.002)&(gap>-.032)).mean()>=.10, (path,label,out[label])
    points=samples(emitter)
    candidate=depth_candidates(lens,points)
    gaps=np.array([clearance(q,candidate) for q in points])
    out['behind_lens']=int((gaps<-.0003).sum())
    out['emitter_probes']=len(points)
    if strict: assert out['behind_lens']>=.97*len(points), (path,out)
    # Source coordinates are meters, not display pixels.
    return out


if __name__=='__main__':
    current=Path(sys.argv[1]).resolve()
    baseline=Path(sys.argv[2]).resolve() if len(sys.argv)>2 else None
    stats={}
    for name in ('crest','flare','ridge','mesa','ion'):
        target=f'gt_grid_{name}.glb'
        if baseline:
            print(name,'old',report(baseline/target,False),flush=True)
        stats[name]=report(current/target,True)
        print(name,'new',stats[name],flush=True)
    (current/'tail-check.json').write_text(json.dumps(stats,indent=2)+'\n',encoding='utf8')
