"""Exact source triangle intersection between adult model and retained cage.
Grid broadphase and segment/triangle narrowphase, no UE startup. Tangential or
coplanar contact does not prove penetration; actual skinned motion still needed.
"""
import argparse,itertools,json,math
from pathlib import Path
from collections import defaultdict
from driver_fit_geometry import load_glb,mesh,buffer,bounds,actual_ue_triangles

def sub(a,b):return tuple(x-y for x,y in zip(a,b))
def dot(a,b):return sum(x*y for x,y in zip(a,b))
def cross(a,b):return (a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0])
def intersect(p,q,tri):
    a,b,c=tri;d=sub(q,p);e1=sub(b,a);e2=sub(c,a);h=cross(d,e2);f=dot(e1,h)
    if abs(f)<1e-9:return False
    s=sub(p,a);u=dot(s,h)/f
    if not 0<=u<=1:return False
    v=dot(d,cross(s,e1))/f
    if v<0 or u+v>1:return False
    t=dot(e2,cross(s,e1))/f
    return 0<t<1

def cells(b,k=5):
    a,c=b;return itertools.product(*(range(math.floor(x/k),math.floor(y/k)+1) for x,y in zip(a,c)))
def main():
    ap=argparse.ArgumentParser();ap.add_argument('car',type=Path);ap.add_argument('driver',type=Path);ap.add_argument('summary',type=Path);ap.add_argument('out',type=Path);ap.add_argument('--material');ap.add_argument('--actual-ue-csv',type=Path);a=ap.parse_args()
    cd,cb=load_glb(a.car);_,cage=mesh(cd,cb,'roll_cage');cage=actual_ue_triangles(a.actual_ue_csv,'cage') if a.actual_ue_csv else cage;index=defaultdict(list);boxes=[bounds(t) for t in cage]
    for i,b in enumerate(boxes):
        for cell in cells(b):index[cell].append(i)
    md,mb=load_glb(a.driver);h=json.loads(a.summary.read_text())['pelvis_vehicle_cm'];res={};examples=[]
    for p in md['meshes'][0]['primitives']:
        material=md['materials'][p['material']]['name']
        if a.material and material!=a.material:continue
        pos=[(100*x+h[0],-100*z+h[1],100*y+h[2]) for x,y,z in buffer(md,mb,p['attributes']['POSITION'])];ix=[v[0] for v in buffer(md,mb,p['indices'])];n=0;total=0
        for j in range(0,len(ix),3):
            t=tuple(pos[ix[j+i]] for i in range(3));box=bounds(t);candidates={v for c in cells(box) for v in index.get(c,())}
            for i in candidates:
                b=boxes[i]
                if any(box[1][k]<b[0][k] or box[0][k]>b[1][k] for k in range(3)):continue
                total+=1;u=cage[i]
                if any(intersect(x,y,u) for x,y in zip(t,t[1:]+t[:1])) or any(intersect(x,y,t) for x,y in zip(u,u[1:]+u[:1])):
                    n+=1
                    if len(examples)<10:examples.append({'material':material,'driver_triangle':t,'cage_triangle':u})
        res[material]={'triangle_pairs_tested':total,'intersections':n}
    result={'source':str(a.actual_ue_csv or a.car),'model':str(a.driver),'cage_triangles':len(cage),'by_material':res,'examples':examples,'warning':'source rest pose, triangle surfaces only, excludes generated cage stays, coplanar/tangent and fully contained bodies, no UE world transforms'};a.out.write_text(json.dumps(result,indent=2));print(json.dumps(result))
if __name__=='__main__':main()
