"""Source-geometry helmet clearance with proposed adult pose and current Crest roof.
Static and bounded source motion, not a UE cooked asset or runtime proof."""
import argparse,json,math,sys,itertools
from pathlib import Path
from driver_fit_geometry import load_glb,buffer,mesh,tri_envelope
from statistics import median

def rotate(a,axis,deg):
    c,s=math.cos(math.radians(deg)),math.sin(math.radians(deg));x,y,z=a
    return (x,y*c-z*s,y*s+z*c) if axis==0 else (x*c+z*s,y,-x*s+z*c) if axis==1 else (x*c-y*s,x*s+y*c,z)
def main():
    ap=argparse.ArgumentParser();ap.add_argument('car',type=Path);ap.add_argument('driver',type=Path);ap.add_argument('summary',type=Path);ap.add_argument('out',type=Path);a=ap.parse_args()
    cd,cb=load_glb(a.car);roof=tri_envelope(mesh(cd,cb,'glass')[1]);md,mb=load_glb(a.driver);summary=json.loads(a.summary.read_text());h=summary['pelvis_vehicle_cm'];neck=next(b['head'] for b in summary['bones'] if b['name']=='head');neck=[v*100 for v in neck]
    pts=[]
    for p in md['meshes'][0]['primitives']:
        if md['materials'][p['material']]['name'] in ('Helmet_Ceramic','Dark_Visor'):
            pts += [(100*x,-100*z,100*y) for x,y,z in buffer(md,mb,p['attributes']['POSITION'])]
    # Use extrema and nominal head orientation. Torso lean and local head
    # rotation approximately follow the runtime's joint-centric rule.
    rows=[]
    for pitch,yaw,roll in [(0,0,0)]+list(itertools.product((-15.,15.),(-30.,30.),(-12.,12.))):
        gaps=[]
        for pt in pts:
            v=tuple(x-y for x,y in zip(pt,neck));v=rotate(rotate(rotate(v,0,roll),1,pitch),2,yaw);p0=tuple(x+y+z for x,y,z in zip(h,neck,v));z=roof(p0[0],p0[1]);
            if z>-500:gaps.append(z-p0[2])
        rows.append({'angles_deg':[pitch,yaw,roll],'checked':len(gaps),'min_gap_cm':min(gaps) if gaps else None,'inside_0_3cm':sum(g<-.3 for g in gaps)})
    result={'source':str(a.car),'model':str(a.driver),'vertices':len(pts),'rows':rows,'warning':'helmet shell+visor source vertices only; no cage, torso lean/translation, runtime import or actual motion collision guarantee'};a.out.write_text(json.dumps(result,indent=2));print(json.dumps(result))
if __name__=='__main__':main()
