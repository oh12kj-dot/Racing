"""Crest stock paddle blade vs actual adult glove; source-space geometric test.
The bevel/octagon section reproduces GT3CabinShapes.inl Enclosure. Positive
separation computed from local outer planes; excludes thin marking box/hinge.
"""
import argparse,json,math
from pathlib import Path
from driver_fit_geometry import load_glb,buffer

def rot_x(p,r):
    x,y,z=p;c,s=math.cos(r),math.sin(r);return x,y*c-z*s,y*s+z*c

def rot_z(p,r):
    x,y,z=p;c,s=math.cos(r),math.sin(r);return x*c-y*s,x*s+y*c,z

def signed_gap(p,side,pull):
    pivot=(3.25,side*5.2,2.25);q=rot_z(tuple(x-y for x,y in zip(p,pivot)),math.radians(-side*12.5*pull));q=tuple(x+y-z for x,y,z in zip(q,pivot,(3.24,side*8.8,2.21)));x,y,z=rot_x(q,side*.23)
    inset=.23*.72*min(1,max(0,(abs(z)-(3.25-.23))/.23));hx=.49-inset;hy=2.45-inset;k=min(.56,min(hx,hy)*.75)
    return max(abs(x)-hx,abs(y)-hy,abs(z)-3.25,(abs(x)+abs(y)-(hx+hy-k))/math.sqrt(2))

def main():
    p=argparse.ArgumentParser();p.add_argument('path',type=Path);p.add_argument('summary',type=Path);p.add_argument('fit',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    d,b=load_glb(a.path);origin=json.loads(a.summary.read_text())['pelvis_vehicle_cm'];w=next(x['legacy']['wheel'] for x in json.loads(a.fit.read_text()) if 'crest' in x['source']);off=[x-y for x,y in zip(origin,w)];pr=next(p for p in d['meshes'][0]['primitives'] if d['materials'][p['material']]['name']=='Glove_Leather');pts=[(100*x+off[0],-100*z+off[1],100*y+off[2]) for x,y,z in buffer(d,b,pr['attributes']['POSITION'])];out={}
    for side in (-1,1):
        out[str(side)]=[]
        for pull in (0.,.25,.50,.75,1.):
            gaps=[signed_gap(p,side,pull) for p in pts if p[1]*side>0];out[str(side)].append({'pull':pull,'min_gap_cm':min(gaps),'inside_gt_0_3':sum(x<-.30 for x in gaps),'contact_band':sum(-.3<=x<=.5 for x in gaps)})
    result={'by_side':out,'warning':'glove unchanged at all pulls; diagnostic before finger motion, source blade only; rest contact and penetration must be distinguished'};a.out.write_text(json.dumps(result,indent=2));print(json.dumps(result))
if __name__=='__main__':main()
