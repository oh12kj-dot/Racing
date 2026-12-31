"""Verify adult garment and boots against proposed fixed seat contact surfaces.
Uses exact v2 panel two-triangle interpolation, source space only.
"""
import argparse,math,re,json
from pathlib import Path
from driver_fit_geometry import load_glb,buffer
p=argparse.ArgumentParser();p.add_argument('model',type=Path);p.add_argument('header',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
s=a.header.read_text(encoding='utf8').split('Back[10][5]=')[1].split('};')[0];rows=[list(map(float,re.findall(r'-?\d+\.\d+|-?\d+',line))) for line in s.splitlines() if re.search(r'\{[-\d]',line)];assert len(rows)==10 and all(len(r)==5 for r in rows)
c=math.cos(math.radians(20));s=math.sin(math.radians(20))
def rear(x,y,z):return (x*c+z*s,y,-x*s+z*c)
def face(y,z):
    r=(z-3)/5;c=(y+16)/8;i=min(int(r),8);j=min(int(c),3);u=r-i;v=c-j;a,b,c,d=rows[i][j],rows[i][j+1],rows[i+1][j],rows[i+1][j+1];return a+(c-a)*u+(d-c)*v if u>=v else a+(b-a)*v+(d-b)*u
md,mb=load_glb(a.model);cloth=[];boots=[]
for pr in md['meshes'][0]['primitives']:
    mat=md['materials'][pr['material']]['name'];pos=[(100*x,-100*z,100*y) for x,y,z in buffer(md,mb,pr['attributes']['POSITION'])]
    if mat=='Graphite_Aramid':cloth+=pos
    elif mat.startswith('Boot'):boots+=pos
pts=[rear(*p) for p in cloth];gaps=[x-face(y,z) for x,y,z in pts if -16<=y<=16 and 3<=z<=48];cg=[z+11.2 for x,y,z in cloth if -12<=x<=34 and abs(y)<=18.2];bg=[z+22.45 for x,y,z in boots if 49<=x<=73 and abs(y)<=15.2]
res={'seatback':{'tested':len(gaps),'min_gap_cm':min(gaps),'penetrated_gt_0_3cm':sum(x<-.3 for x in gaps)},'seat_cushion_plane':{'tested':len(cg),'min_gap_cm':min(cg),'penetrated_gt_0_3cm':sum(x<-.3 for x in cg)},'heelrest':{'tested':len(bg),'min_gap_cm':min(bg),'penetrated_gt_0_3cm':sum(x<-.3 for x in bg)},'warning':'rest mesh vertices only, source-space plane panels; not full foam/shell/sill/cooked motion'};a.out.write_text(json.dumps(res,indent=2));print(json.dumps(res))
