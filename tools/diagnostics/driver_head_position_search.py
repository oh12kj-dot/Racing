"""Search restrained 178cm head position against retained Crest source roof/cage.
Only shifts the existing head geometry as a diagnostic; regenerate full body at
selected measured occupant pose and repeat all checks before adoption."""
import argparse,json,math,itertools
from pathlib import Path
from collections import defaultdict
from driver_fit_geometry import load_glb,mesh,buffer,bounds,tri_envelope
from driver_cage_fit import cells,intersect
p=argparse.ArgumentParser();p.add_argument('car',type=Path);p.add_argument('model',type=Path);p.add_argument('summary',type=Path);p.add_argument('out',type=Path);p.add_argument('--anatomical-extremes',action='store_true');a=p.parse_args()
cd,cb=load_glb(a.car);_,cage=mesh(cd,cb,'roll_cage');_,glass=mesh(cd,cb,'glass');idx=defaultdict(list);boxes=[bounds(t) for t in cage]
for i,b in enumerate(boxes):
    for k in cells(b):idx[k].append(i)
# Spatially bucket roof triangles for exact barycentric lookup of each mesh vertex.
roof_cells=defaultdict(list)
for t in glass:
    bb=bounds(t)
    for x in range(math.floor(bb[0][0]/5),math.floor(bb[1][0]/5)+1):
        for y in range(math.floor(bb[0][1]/5),math.floor(bb[1][1]/5)+1):roof_cells[(x,y)].append(t)
roof={k:tri_envelope(v) for k,v in roof_cells.items()}
def height(x,y):
    fn=roof.get((math.floor(x/5),math.floor(y/5)));return fn(x,y) if fn else -1000
md,mb=load_glb(a.model);summary=json.loads(a.summary.read_text());h=summary['pelvis_vehicle_cm'];head=summary['head_vehicle_cm'];points=[];tris=[]
for pr in md['meshes'][0]['primitives']:
    if md['materials'][pr['material']]['name'] not in ('Helmet_Ceramic','Dark_Visor'):continue
    pos=[(100*x+h[0]-head[0],-100*z+h[1]-head[1],100*y+h[2]-head[2]) for x,y,z in buffer(md,mb,pr['attributes']['POSITION'])];ix=[v[0] for v in buffer(md,mb,pr['indices'])];points+=pos;tris += [tuple(pos[ix[j+i]] for i in range(3)) for j in range(0,len(ix),3)]
def test(center,meshtris=tris):
    intersections=0;closest=None
    for tri in meshtris:
        t=tuple(tuple(v[i]+center[i] for i in range(3)) for v in tri);bb=bounds(t);cand={v for k in cells(bb) for v in idx.get(k,())}
        for i in cand:
            b=boxes[i]
            if any(bb[1][k]<b[0][k] or bb[0][k]>b[1][k] for k in range(3)):continue
            u=cage[i]
            if any(intersect(x,y,u) for x,y in zip(t,t[1:]+t[:1])) or any(intersect(x,y,t) for x,y in zip(u,u[1:]+u[:1])):intersections+=1
    return intersections
rows=[]
for angle in (18.,20.,22.,24.,26.,28.):
    exact=head[0] # untouched, not previous miniature pose
    hx=h[0]-70.5*math.sin(math.radians(angle));hy=h[1]
    # For a static source helmet, use a 3cm vertical margin above mesh, not a sphere guess.
    zs=[height(hx+x,hy+y)-z for x,y,z in points];zs=[z for z in zs if z>-500]
    if len(zs)<len(points)*.95:continue
    for drop in (0.,2.,4.,6.,8.,10.):
        hz=min(zs)-3.-drop;pelz=hz-70.5*math.cos(math.radians(angle));n=test((hx,hy,hz))
        rows.append({'recline_deg':angle,'drop_below_roof_fit_cm':drop,'pelvis':[h[0],hy,pelz],'head':[hx,hy,hz],'cage_intersections':n,'roof_gap_cm':3.+drop,'pelvis_above_glb_floor_cm':pelz-10.2,'proposed_floor_above_glb_floor_cm':pelz-23.-10.2})
def rot(v,ax,ang):
    x,y,z=v;c,s=math.cos(math.radians(ang)),math.sin(math.radians(ang))
    return (x,y*c-z*s,y*s+z*c) if ax==0 else (x*c+z*s,y,-x*s+z*c) if ax==1 else (x*c-y*s,x*s+y*c,z)
for r in rows:
    if r['cage_intersections'] or r['proposed_floor_above_glb_floor_cm']<1.:continue
    a0=math.radians(r['recline_deg']);q=r['pelvis'];hc=r['head'];neck=(q[0]-48.5*math.sin(a0)-1.8,q[1],q[2]+48.5*math.cos(a0)+7.8);n=tuple(x-y for x,y in zip(neck,hc))
    results=[]
    pitch_range=(-15.,15.) if a.anatomical_extremes else (-5.,5.)
    roll_range=(-12.,12.) if a.anatomical_extremes else (-6.,6.)
    for pitch,yaw,roll in itertools.product(pitch_range,(-30.,30.),roll_range):
        def trans(v):
            t=tuple(x-y for x,y in zip(v,n));t=rot(rot(rot(t,0,roll),1,pitch),2,yaw);return tuple(x+y for x,y in zip(t,n))
        t=[tuple(trans(v) for v in tr) for tr in tris];g=[]
        for v in points:
            x,y,z=trans(v);g.append(height(hc[0]+x,hc[1]+y)-hc[2]-z)
        results.append((test(hc,t),min(g)))
    r['rotated_cage_intersections']=sum(x[0] for x in results);r['rotated_min_roof_gap_cm']=min(x[1] for x in results)
a.out.write_text(json.dumps(rows,indent=2));print(json.dumps([r for r in rows if 'rotated_cage_intersections' in r]))
