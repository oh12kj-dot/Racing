"""Read-only measurement of released-source GT3 cockpit GLB landmarks.
No UE/Blender startup and no old prototype assets or model files.
Coordinates: glTF +X front, Y up, -Z right; output vehicle cm.
"""
from __future__ import annotations
import argparse, hashlib, json, math, struct
from pathlib import Path
from statistics import mean

def load_glb(path):
    with path.open("rb") as f:
        magic, version, size = struct.unpack("<4sII",f.read(12))
        assert magic==b"glTF" and version==2
        n,t=struct.unpack("<I4s",f.read(8)); assert t==b"JSON"
        doc=json.loads(f.read(n))
        n,t=struct.unpack("<I4s",f.read(8)); assert t==b"BIN\x00"
        data=f.read(n)
    return doc,data

def buffer(doc,data,accessor):
    a=doc["accessors"][accessor]; v=doc["bufferViews"][a["bufferView"]]
    fmt={5126:"f",5121:"B",5123:"H",5125:"I"}[a["componentType"]]
    n={"SCALAR":1,"VEC3":3}[a["type"]]
    s=struct.Struct("<"+fmt*n)
    offset=v.get("byteOffset",0)+a.get("byteOffset",0)
    stride=v.get("byteStride",s.size)
    return [s.unpack_from(data,offset+i*stride) for i in range(a["count"])]

def mesh(doc,data,name):
    node=next(x for x in doc["nodes"] if x.get("name")==name)
    assert not any(k in node for k in ("translation","rotation","scale","matrix")),name
    primitives=doc["meshes"][node["mesh"]]["primitives"]
    points=[]; tris=[]
    for p in primitives:
        assert p.get("mode",4)==4
        pos=[(100*x,-100*z,100*y) for x,y,z in buffer(doc,data,p["attributes"]["POSITION"])]
        ix=[x[0] for x in buffer(doc,data,p["indices"])] if "indices" in p else range(len(pos))
        points+=pos
        tris.extend((pos[ix[i]],pos[ix[i+1]],pos[ix[i+2]]) for i in range(0,len(ix),3))
    return points,tris

def actual_ue_triangles(path,name):
    """Exact UE Editor MeshDescription in the visible seat frame. Reflect UE Y
    into the authored source convention before reusing source geometry fixtures.
    Refuse simplified Nanite fallback or absent samples."""
    import csv
    out=[]
    with Path(path).open(encoding='utf-8-sig') as f:
        for row in csv.DictReader(f):
            if row['mesh']!=name+'_source':continue
            out.append(tuple((float(row[p+'x']),-float(row[p+'y']),float(row[p+'z'])) for p in 'abc'))
    if not out:raise ValueError(f'No full imported UE source triangles: {name}')
    return out


def bounds(points):
    return [[min(v[i] for v in points) for i in range(3)],[max(v[i] for v in points) for i in range(3)]]

def tri_envelope(tris):
    surface=[]
    for a,b,c in tris:
        ux,uy,uz=(b[i]-a[i] for i in range(3))
        vx,vy,vz=(c[i]-a[i] for i in range(3))
        det=ux*vy-uy*vx
        if abs(det)<.0001: continue
        surface.append((a,ux,uy,uz,vx,vy,vz,det,*(bounds([a,b,c]))))
    def height(x,y):
        z=-1000.
        for a,ux,uy,uz,vx,vy,vz,det,lo,hi in surface:
            if not(lo[0]-.001<=x<=hi[0]+.001 and lo[1]-.001<=y<=hi[1]+.001):continue
            m=((x-a[0])*vy-(y-a[1])*vx)/det
            n=(ux*(y-a[1])-uy*(x-a[0]))/det
            if m>=-.0001 and n>=-.0001 and m+n<=1.0001:
                z=max(z,a[2]+m*uz+n*vz)
        return z
    return height

def fseq(a,b,step):
    while a<=b+1e-6:
        yield a;a+=step

def legacy_clearance(height,hip):
    radius,pad=12.65,1.75*.72
    limit=1e3; count=0
    for dx in fseq(-2.60-radius-pad,3.20+radius+pad+1.75*.9,1.75):
        for dy in fseq(-3.40-radius-pad,3.40+radius+pad+1.75*.9,1.75):
            a=max(0.,max(-2.60-dx,dx-3.20)-pad); b=max(0.,abs(dy)-3.40-pad)
            z2=radius**2-a*a-b*b
            if z2<0:continue
            top=height(hip[0]-3.2+dx,hip[1]+dy)
            if top<=-500:continue
            limit=min(limit,top-math.sqrt(z2));count+=1
    return limit,count

def dist(a,b):return math.sqrt(sum((x-y)**2 for x,y in zip(a,b)))
def fit(path):
    doc,data=load_glb(path)
    names=("cockpit_seat","steering_wheel","dash_display","glass","roll_cage","cockpit_floor","cockpit_liner","seat_harness")
    boxes={n:bounds(mesh(doc,data,n)[0]) for n in names}
    sb,wb,db=[boxes[n] for n in names[:3]]
    center=lambda b:[(x+y)/2 for x,y in zip(*b)]
    d,w=center(db),center(wb)
    wheel=[d[0]-10.,w[1],d[2]+1.5]
    hip=[min(max(sb[0][0]+19.,wheel[0]-47.),wheel[0]-37.),wheel[1],sb[0][2]+10.5]
    height=tri_envelope(mesh(doc,data,"glass")[1])
    limit,n=legacy_clearance(height,hip)
    if n<200:limit=min(limit,boxes["glass"][1][2]-12.65-5.5)
    if limit>900:limit=103.
    headlimit=limit-3.25
    hip[2]-=max(0.,hip[2]+34.+.58-headlimit)
    if "flare" in path.stem:wheel[0]-=11.
    legacy_head=[hip[0]-3.2,hip[1],hip[2]+34.]
    # Fictitious driver. Hip->neck/head measured lengths, 28deg recline; no
    # geometry shrink. Fit an inflated helmet sphere past windshield/roof.
    torso_to_shoulder=48.5
    torso_to_head=70.5
    recline=math.radians(28.)
    head_from_hip=[-torso_to_head*math.sin(recline),0,torso_to_head*math.cos(recline)]
    trials=[]
    for dx in fseq(-8.,8.,2.):
        xx=hip[0]+dx
        # envelope limit for 29.5x25x29cm helmet with 3cm safety allowance;
        # use max-height roof samples and a conservatively rounded radius.
        center_x=xx+head_from_hip[0]; limit2=1e3; samples=0
        rad=15.
        for x in fseq(-rad,rad,2.):
            for y in fseq(-rad,rad,2.):
                z=rad**2-x*x-y*y
                if z<0:continue
                top=height(center_x+x,hip[1]+y)
                if top>-500:
                    limit2=min(limit2,top-math.sqrt(z)-3.0);samples+=1
        if samples<40:continue
        pel=[xx,hip[1],limit2-head_from_hip[2]]
        shoulder=[xx-torso_to_shoulder*math.sin(recline),hip[1],pel[2]+torso_to_shoulder*math.cos(recline)]
        # Existing legacy wheel grip and pedal/ankle anchors; physical bone
        # reach test only (not a collision guarantee).
        wrist=[wheel[0]+.45-2.35,wheel[1]+12.05,wheel[2]+1.4-1.2]
        arm_distance=dist([shoulder[0],shoulder[1]+21.085,shoulder[2]],wrist)
        ankle=[hip[0]+57.,hip[1]+7.,hip[2]-8.]
        leg_distance=dist([pel[0],pel[1]+8.5,pel[2]],ankle)
        trials.append(dict(pelvis=pel,shoulder_mid=shoulder,head=[center_x,pel[1],limit2],
            pelvis_drop_from_legacy=hip[2]-pel[2],arm_reach_cm=arm_distance,leg_reach_cm=leg_distance,
            roof_samples=samples,reach_ok=(6<arm_distance<62 and 7<leg_distance<84),
            occupant_above_original_floor=pel[2]-12>boxes["cockpit_floor"][1][2]))
    return dict(source=path.name,sha256=hashlib.sha256(path.read_bytes()).hexdigest(),bounds_cm=boxes,
        legacy=dict(hip=hip,wheel=wheel,head=legacy_head,roof_limit=limit,roof_samples=n,
            shoulder_breadth=25.4,hip_to_shoulder=18.,hip_to_head=34.),
        adult_trials=trials,warning="GLB-derived mesh-local proxy; actual cooked UE bounds, seat-contact, hand and all interior collision still require runtime QA.")

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("source",type=Path);ap.add_argument("out",type=Path)
    args=ap.parse_args()
    rows=[fit(p) for p in sorted(args.source.glob("gt_grid_*.glb"))]
    assert len(rows)==5
    args.out.parent.mkdir(parents=True,exist_ok=True)
    args.out.write_text(json.dumps(rows,indent=2),encoding="utf-8")
    for r in rows:
        q=min(r["adult_trials"],key=lambda x:abs(x["pelvis"][0]-r["legacy"]["hip"][0]))
        print(r["source"],"legacy hip/head",r["legacy"]["hip"],r["legacy"]["head"],"adult pelvis/head",q["pelvis"],q["head"],"drop",round(q["pelvis_drop_from_legacy"],1),"reach",q["reach_ok"])
if __name__=="__main__":main()
