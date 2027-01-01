"""Driver glove fit to current Crest steering grip cross-section (static, source-space).
Checks every exported glove vertex against the exact 16-edge linearly interpolated
sections from GT3CabinControls.inl; excludes wheel spokes/thumb buttons.
Coordinates glTF X forward, Y up, -Z right, converted to cm. Pure geometry test.
"""
import argparse,math,json,struct,hashlib
from pathlib import Path
from driver_fit_geometry import load_glb,buffer
Z_ROWS=(-6.1,-5.6,-4.8,-3.6,-2.,0.,1.7,3.4,4.65,5.22,5.57)
def row(z,side):
    end=abs(z+.25)**4/5.87**4;radius=1.35+.31*(z/5.9)**2-.57*end
    return [(.32*z+radius*1.17*math.cos(k*math.pi/8),side*(12.18-1.55*end)+radius*math.sin(k*math.pi/8)) for k in range(16)]
def polygon(z,side):
    if not Z_ROWS[0]<=z<=Z_ROWS[-1]:return None
    i=next(i for i in range(len(Z_ROWS)-1) if Z_ROWS[i]<=z<=Z_ROWS[i+1]);q=(z-Z_ROWS[i])/(Z_ROWS[i+1]-Z_ROWS[i]);a,b=row(Z_ROWS[i],side),row(Z_ROWS[i+1],side)
    return [(x+(u-x)*q,y+(v-y)*q) for (x,y),(u,v) in zip(a,b)]
def signed(x,y,z,side):
    p=polygon(z,side)
    if p is None:return None
    outside=False;distance=float('inf')
    for (a,b),(c,d) in zip(p,p[1:]+p[:1]):
        ux,uy=c-a,d-b;v=x-a;w=y-b
        if ux*w-uy*v<0:outside=True
        t=max(0,min(1,(u:=ux*v+uy*w)/(ux*ux+uy*uy)))
        distance=min(distance,math.hypot(v-t*ux,w-t*uy))
    return distance if outside else -distance

def check(path,summary,fit):
    doc,data=load_glb(path);origin=json.loads(summary.read_text())['pelvis_vehicle_cm'];crest=next(x for x in json.loads(fit.read_text()) if 'crest' in x['source']);wheel=crest['legacy']['wheel'];offset=[a-b for a,b in zip(origin,wheel)]
    model=doc['meshes'][0];prim=next(p for p in model['primitives'] if doc['materials'][p['material']]['name']=='Glove_Leather')
    points=[(100*x+offset[0],-100*z+offset[1],100*y+offset[2]) for x,y,z in buffer(doc,data,prim['attributes']['POSITION'])]
    by={}
    for side in (-1,1):
        scores=[signed(x,y,z,side) for x,y,z in points if y*side>0];scores=[v for v in scores if v is not None]
        by[str(side)]={'vertices_tested':len(scores),'min_gap_cm':min(scores),'interpenetrated_0_3cm':sum(v<-.3 for v in scores),'within_0_5cm_of_rim':sum(-.3<=v<=.5 for v in scores),'median_gap_cm':sorted(scores)[len(scores)//2]}
    return {'source':str(path),'source_sha256':hashlib.sha256(path.read_bytes()).hexdigest(),'wheel_center_cm':wheel,'section_source':'GT3CabinControls.inl:480-494','by_side':by,'limits':'cross-section signed horizontal distance only, excludes spokes/endcap/tilt motion, not full collision'}
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('path',type=Path);p.add_argument('summary',type=Path);p.add_argument('fit',type=Path);p.add_argument('out',type=Path);a=p.parse_args();result=check(a.path,a.summary,a.fit);a.out.write_text(json.dumps(result,indent=2),encoding='utf8');print(json.dumps(result))
