import bpy, sys, json
from mathutils import Vector
from mathutils.bvhtree import BVHTree
argv=sys.argv[sys.argv.index("--")+1:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=argv[0])
g=[o for o in bpy.data.objects if o.type=='MESH' and o.name.split('.')[0]=='glass'][0]
vs=[g.matrix_world@v.co for v in g.data.vertices]; fs=[tuple(p.vertices) for p in g.data.polygons]
bvh=BVHTree.FromPolygons(vs,fs)
def hits(p,d):
    n=0; o=p+d*1e-4
    while True:
        h=bvh.ray_cast(o,d)
        if h[0] is None: return n
        n+=1; o=h[0]+d*1e-4
        if n>40: return n
def inside(p):
    votes=sum(hits(p,d)%2==1 for d in (Vector((0,0,1)),Vector((0,1,0)),Vector((0,-1,0)),Vector((1,0,0)),Vector((-1,0,0))))
    return votes>=3
out={}
zs=[v.z for v in vs]; out["glass_z_range"]=[round(min(zs),3),round(max(zs),3)]
for o in bpy.data.objects:
    if o.type!='MESH': continue
    n=o.name.split('.')[0]
    if n not in ('roll_cage','cockpit_seat','cockpit_dash','steering_wheel','dash_display','seat_harness'): continue
    bad=[]
    for v in o.data.vertices:
        p=o.matrix_world@v.co
        if p.z>out["glass_z_range"][0]+0.12 and not inside(p): bad.append((round(p.x,2),round(p.y,2),round(p.z,2)))
    # Above the beltline the glazing is the only cover: anything outside there is visible.
    visible=[b for b in bad if b[2] > 0.85]
    out[n]={"outside":len(bad),"visible_outside":len(visible),"sample":sorted(set(bad))[:8]}
open(argv[1],"w").write(json.dumps(out))
