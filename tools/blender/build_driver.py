"""Original adult racing driver: connected suit skin, explicit bone centers,
curled gloves and separate fitted protective equipment. Blender 5.x.
No external assets, no texture downloads. Inputs/output only inside Racing.
Usage: blender-launcher.exe --background --factory-startup --python build_driver.py -- --profile ... --fit ... --out ... --summary ...
"""
from __future__ import annotations
import argparse,json,math,sys,time
from pathlib import Path
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

V=Vector
TAU=2*math.pi
def v(x):return V(x)
def lerp(a,b,t):return a+(b-a)*t
def norm(q):return q.normalized()

def joint(a,b,l1,l2,bend):
    u=b-a;d=u.length
    if not abs(l1-l2)<d<l1+l2:raise ValueError(f"unreachable limb {d:.4f} vs {l1:.3f}+{l2:.3f}")
    u.normalize()
    q=bend-u*bend.dot(u)
    if q.length<1e-6:raise ValueError("degenerate bend axis")
    x=(l1*l1-l2*l2+d*d)/(2*d)
    return a+u*x+norm(q)*math.sqrt(max(0,l1*l1-x*x))

def make_mesh(name,verts,faces,mat):
    data=bpy.data.meshes.new(name);data.from_pydata(verts,[],faces);data.update()
    obj=bpy.data.objects.new(name,data);bpy.context.collection.objects.link(obj)
    if mat:data.materials.append(mat)
    for p in data.polygons:p.use_smooth=True
    return obj

def frame(tangent,hint):
    u=hint-tangent*hint.dot(tangent)
    if u.length<1e-5:u=V((0,1,0))-tangent*tangent.y
    u.normalize();return u,tangent.cross(u).normalized()

def loft(name,rows,mat,n=32,hint=V((0,1,0)),wrinkle=0.0,cap=True):
    # Each row: center, lateral/secondary radii, fold amplitude. Normal frames
    # preserve true length; gently asymmetric muscle and cloth cross sections.
    verts=[];faces=[]
    for j,(c,a,b,fold) in enumerate(rows):
        if j==0:t=norm(rows[1][0]-c)
        elif j==len(rows)-1:t=norm(c-rows[j-1][0])
        else:t=norm(rows[j+1][0]-rows[j-1][0])
        u,w=frame(t,hint)
        for k in range(n):
            th=TAU*k/n
            # Three broad cloth gathers, tapering at joints. No random state.
            wave=1+fold*(.62*math.sin(3*th+j*.83)+.25*math.sin(7*th-j*.27))
            v0=c+u*(a*math.cos(th)*wave)+w*(b*math.sin(th)*(1+wrinkle*math.cos(2*th)))
            verts.append(v0)
    for j in range(len(rows)-1):
        for k in range(n):
            a=j*n+k;b=j*n+(k+1)%n;faces.append((a,b,b+n,a+n))
    if cap:faces += [tuple(reversed(range(n))),tuple(range((len(rows)-1)*n,len(rows)*n))]
    return make_mesh(name,verts,faces,mat)

def tube(name,points,radii,mat,n=10):
    return loft(name,[(v(p),r,r,0) for p,r in zip(points,radii)],mat,n=n)

def span_rows(a,b,radii):
    return [(lerp(a,b,t),r1,r2,w) for t,r1,r2,w in radii]

def material(name,base,roughness,metal=0.0,coat=0.0):
    m=bpy.data.materials.new(name);m.use_nodes=True;m.diffuse_color=(*base,1)
    b=m.node_tree.nodes.get("Principled BSDF")
    b.inputs["Base Color"].default_value=(*base,1);b.inputs["Roughness"].default_value=roughness
    b.inputs["Metallic"].default_value=metal;b.inputs["Coat Weight"].default_value=coat
    return m

def textile(name,color):
    m=material(name,color,.80)
    # Embedded repeating micro-weave; all procedural pixels self-authored.
    N=128
    image=bpy.data.images.new(name+"_woven",width=N,height=N,alpha=True)
    pix=[]
    for y in range(N):
        for x in range(N):
            yarn=.86+.075*math.cos(TAU*x/8)+.055*math.cos(TAU*y/8)+.02*math.sin(TAU*(x+y)/16)
            pix.extend([max(0,min(1,c*yarn)) for c in color]+[1.])
    image.pixels.foreach_set(pix);image.pack()
    nd=m.node_tree.nodes;node=nd.new("ShaderNodeTexImage");node.image=image
    m.node_tree.links.new(node.outputs["Color"],nd.get("Principled BSDF").inputs["Base Color"])
    # Tangent normal texture from derivative of a self-authored crossing yarn
    # height field; exported glTF normal map, no proprietary textile/image.
    normal=bpy.data.images.new(name+"_fabric_normal",width=N,height=N,alpha=True)
    normal.colorspace_settings.name="Non-Color";pixels=[]
    for y in range(N):
        for x in range(N):
            dx=-.21*math.sin(TAU*x/8)+.035*math.cos(TAU*(x+y)/16)
            dy=-.17*math.sin(TAU*y/8)+.035*math.cos(TAU*(x+y)/16)
            n=norm(V((-dx,-dy,1.)))
            pixels.extend([.5+.5*n.x,.5+.5*n.y,.5+.5*n.z,1.])
    normal.pixels.foreach_set(pixels);normal.pack()
    tex=nd.new("ShaderNodeTexImage");tex.image=normal
    normal_node=nd.new("ShaderNodeNormalMap");normal_node.inputs["Strength"].default_value=.65
    m.node_tree.links.new(tex.outputs["Color"],normal_node.inputs["Color"])
    m.node_tree.links.new(normal_node.outputs["Normal"],nd.get("Principled BSDF").inputs["Normal"])
    return m

def uv(obj,scale=18.):
    layer=obj.data.uv_layers.new(name="UVMap")
    for poly in obj.data.polygons:
        n=poly.normal
        for idx in poly.loop_indices:
            p=obj.data.vertices[obj.data.loops[idx].vertex_index].co
            if abs(n.z)>.7:u,w=p.x,p.y
            elif abs(n.x)>abs(n.y):u,w=p.y,p.z
            else:u,w=p.x,p.z
            layer.data[idx].uv=(u*scale,w*scale)

def segmented_bone(name,a,b,parent=None):return (name,a,b,parent)

def create_armature(bones):
    datab=bpy.data.armatures.new("DriverSkeleton");arm=bpy.data.objects.new("DriverRig",datab)
    bpy.context.collection.objects.link(arm);bpy.context.view_layer.objects.active=arm;arm.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    for name,a,b,parent in bones:
        e=datab.edit_bones.new(name);e.head=a;e.tail=b
        if parent:
            e.parent=datab.edit_bones[parent]
            e.use_connect=(e.parent.tail-e.head).length<1e-5
    bpy.ops.object.mode_set(mode="OBJECT");arm.select_set(False)
    return arm

def point_segment(p,a,b):
    d=b-a;t=max(0.,min(1.,(p-a).dot(d)/d.length_squared))
    return (p-a-d*t).length

def bind(obj,arm,bones,rigid=None,allowed=None):
    mod=obj.modifiers.new("Skin","ARMATURE");mod.object=arm;obj.parent=arm
    bones=[b for b in bones if allowed is None or b[0] in allowed]
    groups={b[0]:obj.vertex_groups.new(name=b[0]) for b in bones}
    if rigid:
        groups[rigid].add(range(len(obj.data.vertices)),1.,"REPLACE");return
    parents={b[0]:b[3] for b in bones}
    for vertex in obj.data.vertices:
        scores=sorted((point_segment(vertex.co,a,b),name) for name,a,b,_ in bones)
        d,n=scores[0]; weights=[(n,1.)]
        # Blend only adjacent bones around joints, not spatially close unrelated limbs.
        for e,m in scores[1:]:
            if parents.get(m)==n or parents.get(n)==m:
                if e-d<.07:
                    blend=.5*max(0.,1-(e-d)/.07)
                    weights=[(n,1-blend),(m,blend)]
                break
        for name,w in weights:groups[name].add([vertex.index],w,"REPLACE")

def apply(obj,mod):
    bpy.context.view_layer.objects.active=obj;obj.select_set(True)
    bpy.ops.object.modifier_apply(modifier=mod.name);obj.select_set(False)

def merge_suit(parts,cloth,accent,bones,arm):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in parts:obj.select_set(True)
    bpy.context.view_layer.objects.active=parts[0];bpy.ops.object.join()
    obj=bpy.context.object;obj.name="Continuous_FireSuit_Skin"
    # Fuse shoulder/hip/elbow/knee overlapping cross-sections into one continuous
    # surface, then smooth only the voxel micro steps and reduce triangulation.
    obj.data.remesh_voxel_size=.0085
    bpy.ops.object.voxel_remesh()
    mod=obj.modifiers.new("SurfaceRelax","SMOOTH");mod.factor=.7;mod.iterations=4;apply(obj,mod)
    mod=obj.modifiers.new("SuitBudget","DECIMATE");mod.ratio=min(1.,25000/max(1,len(obj.data.polygons)*2));apply(obj,mod)
    obj.data.materials.clear();obj.data.materials.append(cloth);obj.data.materials.append(accent)
    # A continuous textile surface. Do not assign face-by-face color
    # bands on a remesh: it produces serrated cloth boundaries.
    for f in obj.data.polygons:
        f.use_smooth=True
    uv(obj)
    bind(obj,arm,bones,allowed={n for n,_,_,_ in bones if not any(s in n for s in ("finger","thumb","hand","head","foot","toe"))})
    return obj

def suit_detail(suit,arm,bones,limbs,shoulder,pelvis,trim,accent):
    # Stitch/zipper landmarks projected to the actual continuous cloth surface.
    # Nearest surface is sampled on the final mesh, not primitive envelopes.
    bvh=BVHTree.FromPolygons([p.co for p in suit.data.vertices],[tuple(f.vertices) for f in suit.data.polygons],all_triangles=False)
    def project(p,offset=.0015):
        q,n,_,d=bvh.find_nearest(p)
        if q is None or d>.09:raise ValueError("unreachable garment seam")
        return q+n*offset
    def seam(name,pts,mat,r=.0018,allow=None,offset=.0015):
        path=[project(p,offset) for p in pts]
        obj=tube(name,path,[r]*len(path),mat,n=6)
        bind(obj,arm,bones,allowed=allow)
    spine={"pelvis","spine_lower","spine_upper","chest"}
    # Front zipper on the upper torso; no strap spanning free air.
    seam("Front_Zipper",[lerp(pelvis,shoulder,.51+.49*i/23)+V((.135,0,0)) for i in range(24)],trim,.0037,spine)
    for suf,(side,sh,elbow,wrist,grip,hip,knee,ankle,toe) in limbs.items():
        # Long stitched outer seams and contrasting shoulder piping.
        upper=[lerp(sh,elbow,i/14)+V((0,side*(.065-.019*i/14),0)) for i in range(15)]
        lower=[lerp(elbow,wrist,i/14)+V((0,side*(.047-.02*i/14),0)) for i in range(1,15)]
        seam("Sleeve_Outer_Seam_"+suf,upper+lower,accent,.00065,{"clavicle_"+suf,"upperarm_"+suf,"forearm_"+suf},offset=.00025)
        thigh=[lerp(hip,knee,.18+.82*i/14)+V((0,side*(.097-.044*i/14),0)) for i in range(15)]
        shin=[lerp(knee,ankle,i/14)+V((0,side*(.054-.020*i/14),0)) for i in range(1,15)]
        seam("Trouser_Outer_Seam_"+suf,thigh+shin,trim,.0021,{"pelvis","thigh_"+suf,"shin_"+suf})

def helmet(head,arm,bones,mat,visor,trim):
    # Full-face helmet with elliptical skull, purpose-shaped chin/jaw and a
    # swept rear crown. No exposed facial geometry, no logos.
    rows=[(-.139,.073,.089,.012),(-.125,.101,.124,.024),(-.101,.116,.145,.026),
          (-.069,.122,.147,.016),(-.027,.124,.143,.004),(.018,.123,.143,-.002),
          (.059,.114,.137,-.002),(.096,.093,.115,-.008),(.125,.061,.081,-.018),(.144,.009,.013,-.030)]
    rings=[];verts=[];faces=[];n=48
    for z,w,x,shift in rows:
        rr=[]
        for j in range(n):
            a=TAU*j/n
            # Cosine asymmetry chin at front, broad face and rounded rear.
            xx=shift+x*math.cos(a)*(1.04 if math.cos(a)>0 else .93)
            rr.append(head+V((xx,w*math.sin(a),z)))
        rings.append(rr);verts+=rr
    for i in range(len(rows)-1):
        for k in range(n):a=i*n+k;b=i*n+(k+1)%n;faces.append((a,b,b+n,a+n))
    faces += [tuple(reversed(range(n))),tuple(range((len(rows)-1)*n,len(rows)*n))]
    shell=make_mesh("Helmet_Shell",verts,faces,mat);bind(shell,arm,bones,rigid="head")
    # Visor panel conforms to crown and cheeks; shape defined by temple angle.
    pts=[];fs=[]
    for i in range(7):
        t=i/6
        for j in range(39):
            a=-1.29+2.58*j/38
            z=-.043+.099*t+.012*math.cos(a)-.008*(1-math.cos(a))*t
            # Offset the exact interpolated shell surface instead of intersecting it.
            j0=next(k for k in range(len(rows)-1) if rows[k][0]<=z<=rows[k+1][0])
            r0,r1=rows[j0],rows[j0+1];q=(z-r0[0])/(r1[0]-r0[0])
            w,rx,shift=[r0[k]+(r1[k]-r0[k])*q for k in range(1,4)]
            x=shift+(rx*1.04+.0035)*math.cos(a)
            y=(w+.0035)*math.sin(a)
            pts.append(head+V((x,y,z)))
    for i in range(6):
        for j in range(38):k=i*39+j;fs.append((k,k+1,k+40,k+39))
    panel=make_mesh("Smoked_Optical_Visor",pts,fs,visor)
    # Two shaped chin intake details following the existing shell contour;
    # no oversized protrusions or changes to the measured head envelope.
    for side in (-1,1):
        vent=[];faces=[]
        for i,z in enumerate((-.105,-.099,-.092,-.086)):
            for j in range(11):
                a=side*(.07+.35*j/10)
                k=next(k for k in range(len(rows)-1) if rows[k][0]<=z<=rows[k+1][0]);r0,r1=rows[k],rows[k+1];q=(z-r0[0])/(r1[0]-r0[0])
                w,rx,shift=[r0[k]+(r1[k]-r0[k])*q for k in range(1,4)]
                vent.append(head+V((shift+(rx*1.04+.0016)*math.cos(a),(w+.0016)*math.sin(a),z)))
                if i and j:
                    k=i*11+j;faces.append((k,k-1,k-12,k-11))
        obj=make_mesh("Helmet_ChinVent_"+str(side),vent,faces,trim);bind(obj,arm,bones,rigid="head")
    # Dark perimeter gasket follows the visor surface.
    bind(panel,arm,bones,rigid="head")
    for k,edge in enumerate([pts[:39],pts[-39:],pts[::39],pts[38::39]]):
        obj=tube("Visor_Gasket_"+str(k),edge,[.0022]*len(edge),trim,n=8);bind(obj,arm,bones,rigid="head")
    for s in [-1,1]:
        center=head+V((.011,s*.125,.011))
        # Small fastener and visor pivot, not a head-joint sphere.
        obj=loft("Visor_Pivot_"+str(s),[(center+V((0,s*d,0)),r,r,0) for d,r in [(0,.012),(.005,.013),(.007,.008)]],trim,n=20,hint=V((1,0,0)))
        bind(obj,arm,bones,rigid="head")

# Crest stock grip is an elliptical 16-sided section at 11 z heights.
# Its centerline moves in x/y with z. Model the actual existing profile, not
# a circular torus; solve gloved finger centers outside the source section.
GRIP_Z=(-.061,-.056,-.048,-.036,-.020,0.,.017,.034,.0465,.0522,.0557)
# Anatomical palm and graduated curved digits, fit to the measured stock rim.
# Pinky/ring/middle/index: radii in metres; three joint angles following rim.
FINGER_RADII=((.0070,.0064,.0055,.0043),(.0083,.0076,.0068,.0048),(.0088,.0079,.0070,.0050),(.0084,.0077,.0068,.0049))
FINGER_CURVE=((-0.017,1.1,.3,-.4),(.0065,1.1,.1,-.7),(.025,1.6,.6,-.2),(.041,2.7,1.7,1.0))
def palm_layout(wheel,side):
    # True MCP row is perpendicular to the wrist-middle ray. The middle MCP
    # is outside the stock grip, with realistic palm length and finger spacing.
    u=norm(V((.70441603,-side*.06162842,.70710678)))
    across=V((-.69212001,-side*.28052843,.66503661))
    across=norm(across-u*across.dot(u))
    middle=wheel+V((-.030,side*.151,.02472))
    wrist=middle-u*.117
    return wrist,middle,u,across

def finger_chain(wheel,side,i,anatomical=False):
    wrist,middle,u,across=palm_layout(wheel,side)
    root=middle+across*((i-2)*.020)
    z,*angles=FINGER_CURVE[i];r=FINGER_RADII[i]
    fitted=[root]+[finger_point(wheel,side,z,a,r[j+1]) for j,a in enumerate(angles)]
    if not anatomical:return fitted
    # SAME measured three segment lengths and MCP row as V15. Neutral
    # anatomical extension with slight resting curl/fan; each MCP/PIP/DIP
    # now has a meaningful flexion plane independent of the GT3 wheel.
    lengths=[(b-a).length for a,b in zip(fitted,fitted[1:])]
    palmar=u.cross(across).normalized()*side
    ext=norm(u+across*((i-2)*.035))
    pts=[root]
    for length,flex in zip(lengths,(4.,8.,12.)):
        a=math.radians(flex);pts.append(pts[-1]+length*norm(ext*math.cos(a)+palmar*math.sin(a)))
    return pts

def thumb_chain(wheel,side,anatomical=False):
    wrist,middle,u,across=palm_layout(wheel,side)
    root=middle-u*.045+across*.025
    fitted=[root,wheel+V((-.042,side*.132,.016)),wheel+V((-.022,side*.112,.022)),finger_point(wheel,side,.025,3.85,.0062)]
    if not anatomical:return fitted
    # Independent thumb CMC at radial base of palm, not attached near MCP
    # row. Retain the measured three segment lengths; splayed neutral
    # reference for true opposition and abduction around the CMC.
    lengths=[(b-a).length for a,b in zip(fitted,fitted[1:])]
    palmar=u.cross(across).normalized()*side
    pts=[wrist+u*.030+across*.026]
    for length,(a,b,c) in zip(lengths,((.60,.77,.16),(.73,.60,.31),(.80,.48,.36))):
        pts.append(pts[-1]+length*norm(u*a+across*b+palmar*c))
    return pts

def grip_section(z,side):
    def row(z):
        end=(abs(z+.0025)/.0587)**4;r=.0135+.0031*(z/.059)**2-.0057*end
        return .32*z,side*(.1218-.0155*end),r
    i=next((i for i in range(len(GRIP_Z)-1) if GRIP_Z[i]<=z<=GRIP_Z[i+1]),None)
    if i is None:return None
    a,b=GRIP_Z[i:i+2];t=(z-a)/(b-a);return tuple(x+(y-x)*t for x,y in zip(row(a),row(b)))

def finger_point(wheel,side,z,angle,radius):
    cx,cy,r=grip_section(z,side)
    sa=math.sin(angle)*side;ca=math.cos(angle)
    normal=norm(V((ca/1.17,sa,0)))
    return wheel+V((cx+r*1.17*ca,cy+r*sa,z))+normal*(radius+.0017)

def fit_glove_surface(obj,wheel,side):
    # The glove's soft fabric must not penetrate the exact cross-section.
    # Correct only contacting vertices, not the skeleton or human dimensions.
    max_shift=0.
    for vtx in obj.data.vertices:
        p=vtx.co-wheel;section=grip_section(p.z,side)
        if section is None:continue
        cx,cy,r=section
        polygon=[V((cx+r*1.17*math.cos(k*TAU/16),cy+r*math.sin(k*TAU/16),p.z)) for k in range(16)]
        inside=True;best=None
        for a,b in zip(polygon,polygon[1:]+polygon[:1]):
            q=b-a;d0=p-a
            if q.x*d0.y-q.y*d0.x<0:inside=False
            hit=a+q*max(0.,min(1.,d0.dot(q)/q.length_squared));d=(p-hit).length
            if best is None or d<best[0]:best=(d,hit,norm(V((q.y,-q.x,0))))
        if inside:
            d,hit,n=best;vtx.co=wheel+hit+n*.0006;max_shift=max(max_shift,d+.0006)
    return max_shift

def neutral_palm(side,wrist,middle,u,across,mat,suffix):
    # Neutral hand skin, independent of any steering wheel. Keep V15 adult
    # MCP breadth and length. Dorsal/central palmar thickness at MCP is
    # 26-34mm; thenar/hypothenar pads are raised separately. Mid-palm hollow
    # is intentional, not a globally shrunken hand. Wrist ring matches suit.
    # Each row: t, half breadth, dorsal depth, central palmar depth, pad rise.
    rows=[(0.,.030,.0235,.0235,0.),(.20,.033,.021,.018,.003),
          (.45,.038,.0178,.016,.006),(.70,.044,.016,.016,.005),
          (.90,.043,.015,.014,.003),(1.02,.039,.013,.013,.001)]
    n=26;verts=[];faces=[];normal=u.cross(across).normalized()
    for t,a,d,p,pad in rows:
        c=lerp(wrist,middle,t)
        for k in range(n):
            angle=TAU*k/n;x=math.cos(angle);y=math.sin(angle)
            # u×across points toward palmar side for R, mirrored for L.
            palmar=y*side>0.;lobe=max(math.exp(-((x-.58)/.30)**2),.82*math.exp(-((x+.60)/.29)**2))
            depth=(p+pad*lobe) if palmar else d
            verts.append(c+across*(a*x)+normal*(depth*y))
    for j in range(len(rows)-1):
        for k in range(n):
            a=j*n+k;b=j*n+(k+1)%n;faces.append((a,b,b+n,a+n))
    faces += [tuple(reversed(range(n))),tuple(range((len(rows)-1)*n,len(rows)*n))]
    return make_mesh("Glove_Palm_"+suffix,verts,faces,mat)

def closest_segment(p,a,b):
    axis=b-a;t=max(0.,min(1.,(p-a).dot(axis)/axis.length_squared))
    return a+axis*t,t

def neutral_proximal_web(obj,own,others):
    # Fixed adjacent adult finger centre-lines may approach one another at
    # MCP web. Flatten ONLY facing soft-glove surfaces at real proximity,
    # preserving all other surfaces and bone/phalange dimensions. No fusion
    # of distal fingers or overlap hidden by a stock-wheel projection.
    max_shift=0.
    for vertex in obj.data.vertices:
        p=vertex.co;cur,t=closest_segment(p,own[0],own[1])
        if t>.65:continue
        for other in others:
            q,ot=closest_segment(cur,other[0],other[1])
            if ot>.70:continue
            sep=q-cur
            if not .0001<sep.length<.021:continue
            normal=sep.normalized()
            # Mid-plane of the two proximal centre-lines; slight separation
            # of glove surfaces represents soft-tissue contact without mesh
            # penetration. Falloff avoids a step at the distal web transition.
            mid=(cur+q)*.5
            excess=(p-mid).dot(normal)+.00015
            if excess>0:
                before=p.copy();p-=normal*excess
                max_shift=max(max_shift,(p-before).length)
        vertex.co=p
    return max_shift

def glove(side,wrist,grip,wheel,arm,bones,glove_mat,trim,neutral=False,anatomical=False):
    suffix="R" if side>0 else "L";hand="hand_"+suffix
    wrist,middle,u,across=palm_layout(wheel,side)
    # ANSUR II 176–180cm male: hand width 8.9cm, circumference 21.4cm,
    # wrist circumference 17.7cm. Authored thin glove allowances, not a fist balloon.
    rows=[(lerp(wrist,middle,t),a,b,0.) for t,a,b in [(0.,.030,.0235),(.20,.033,.023),(.45,.038,.022),(.70,.044,.020),(.90,.043,.017),(1.02,.039,.013)]]
    obj=neutral_palm(side,wrist,middle,u,across,glove_mat,suffix) if neutral else loft("Glove_Palm_"+suffix,rows,glove_mat,n=26,hint=across);uv(obj)
    shifts=[0. if neutral else fit_glove_surface(obj,wheel,side)];bind(obj,arm,bones,rigid=hand)
    for i in range(4):
        key=f"finger_{i}_"; pts=finger_chain(wheel,side,i,anatomical);rad=FINGER_RADII[i]
        z,*angles=FINGER_CURVE[i];centers=[];radii=[]
        # Neutral skin follows the fixed anatomical phalange axes, not a
        # wheel-dependent projected surface; existing seated skeleton remains.
        if neutral:
            for j in range(3):
                for k in range(4):
                    f=k/4;centers.append(lerp(pts[j],pts[j+1],f));radii.append(lerp(rad[j],rad[j+1],f))
        else:
            for k in range(4):
                f=k/4;centers.append(lerp(pts[0],pts[1],f));radii.append(rad[0]+(rad[1]-rad[0])*f)
            for j in range(2):
                for k in range(4):
                    f=k/4;a=angles[j]+(angles[j+1]-angles[j])*f
                    r=rad[j+1]+(rad[j+2]-rad[j+1])*f
                    centers.append(finger_point(wheel,side,z,a,r));radii.append(r)
        centers.append(pts[-1]);radii.append(rad[-1]);obj=tube(f"Glove_Finger_{i}_{suffix}",centers,radii,glove_mat,n=12)
        if neutral:shifts.append(neutral_proximal_web(obj,pts,[finger_chain(wheel,side,j,anatomical) for j in (i-1,i+1) if 0<=j<4]))
        else:shifts.append(fit_glove_surface(obj,wheel,side))
        bind(obj,arm,bones,allowed={f"{key}{j}_{suffix}" for j in range(1,4)})
    pts=thumb_chain(wheel,side,anatomical)
    obj=tube("Glove_Thumb_"+suffix,pts,[.0100,.0090,.0076,.0062],glove_mat,n=14);shifts.append(0. if neutral else fit_glove_surface(obj,wheel,side));bind(obj,arm,bones,allowed={f"thumb_{j}_{suffix}" for j in range(1,4)})
    return max(shifts)
def boot(ankle,foot_axis,suffix,arm,bones,mat,sole):
    # Low racing boot: long heel/forefoot, flat sole, tapered rounded toe.
    f=norm(foot_axis);up=V((0,0,1));front=ankle+f*.045
    rows=[(ankle-f*.052,.04,.035,0),(ankle-f*.025,.052,.05,0),(front,.054,.065,.01),
          (ankle+f*.12,.052,.043,.012),(ankle+f*.19,.046,.028,.008),(ankle+f*.218,.025,.017,0)]
    obj=loft("Boot_Upper_"+suffix,rows,mat,n=26);bind(obj,arm,bones,rigid="foot_"+suffix)
    rows=[(c-up*.030,a*1.02,.010,0) for c,a,b,w in rows]
    obj=loft("Boot_Sole_"+suffix,rows,sole,n=24);bind(obj,arm,bones,rigid="foot_"+suffix)

def main():
    ap=argparse.ArgumentParser()
    for k in ("profile","fit","out","summary"):ap.add_argument("--"+k,type=Path,required=True)
    ap.add_argument("--preview",type=Path,default=None)
    ap.add_argument("--pose",type=Path,default=None)
    ap.add_argument("--neutral-glove",action="store_true",help="Anatomical skin independent of GT3 wheel; fixed adult skeleton")
    ap.add_argument("--anatomical-hand",action="store_true",help="Neutral MCP/PIP/DIP and independent thumb CMC; retain adult lengths and all non-hand joints")
    args=ap.parse_args(sys.argv[sys.argv.index("--")+1:])
    if args.anatomical_hand:args.neutral_glove=True
    started=time.monotonic()
    profile=json.loads(args.profile.read_text(encoding="utf-8-sig"));d=profile["rig_dimensions_m"]
    data=json.loads(args.fit.read_text());crest=next(x for x in data if x["source"]=="gt_grid_crest.glb")
    candidate=min((x for x in crest["adult_trials"] if x["reach_ok"] and x["occupant_above_original_floor"]),key=lambda x:abs(x["pelvis"][0]-crest["legacy"]["hip"][0]))
    if args.pose:
        candidate=json.loads(args.pose.read_text(encoding="utf8"));assert candidate["source"]==crest["source"]
    origin=v(candidate["pelvis"])/100.;legacy=v(crest["legacy"]["hip"])/100.
    wheel=v(crest["legacy"]["wheel"])/100.-origin
    head=v(candidate["head"])/100.-origin
    shoulder=v(candidate["shoulder_mid"])/100.-origin
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system="METRIC";bpy.context.scene.unit_settings.scale_length=1.
    cloth=textile("Graphite_Aramid",(0.085,.103,.134));accent=textile("Scarlet_Aramid",(.52,.045,.037))
    glove_mat=material("Glove_Leather",(.038,.042,.048),.67)
    boot_mat=material("Boot_Suede",(.045,.047,.052),.88);sole=material("Boot_Rubber",(.018,.019,.020),.91)
    shell=material("Helmet_Ceramic",(.81,.82,.84),.24,.05,.36)
    visor=material("Dark_Visor",(.012,.028,.043),.18,.32,.5);trim=material("Helmet_Trim",(.024,.026,.031),.58)
    pelvis=V((0,0,0));low=lerp(pelvis,shoulder,.26);mid=lerp(pelvis,shoulder,.56);upper=lerp(pelvis,shoulder,.86)
    neck=shoulder+V((-.018,0,.078))
    bones=[segmented_bone("pelvis",pelvis,low),segmented_bone("spine_lower",low,mid,"pelvis"),segmented_bone("spine_upper",mid,upper,"spine_lower"),
           segmented_bone("chest",upper,shoulder,"spine_upper"),segmented_bone("neck",shoulder,neck,"chest"),segmented_bone("head",neck,head+V((0,0,.11)),"neck")]
    limbs={};fitted={}
    for side,suf in [(-1,"L"),(1,"R")]:
        sh=shoulder+V((0,side*d["shoulder_joint_breadth"]/2,0))
        grip=wheel+V((.0045,side*.1205,.014))
        wrist,_,_,_=palm_layout(wheel,side)
        elbow=joint(sh,wrist,d["upper_arm_joint"],d["forearm_joint"],V((-.42,side*.03,-1.)))
        hip=pelvis+V((0,side*d["hip_joint_breadth"]/2,0))
        # PROPOSED ergonomic v2-only pedal package, not current cabin.
        # Existing foot anchor follows the miniature H and raises the ankle
        # 19.58 cm above adult pelvis. Lower it to a physically seated pose;
        # preserve 61 cm reach and the measured adult bone lengths.
        ankle=V((.61,side*.095,-.16))
        knee=joint(hip,ankle,d["thigh_joint"],d["shin_joint"],V((0,side*.14,1.)))
        toe=ankle+V((.224,0,.012))
        limbs[suf]=(side,sh,elbow,wrist,grip,hip,knee,ankle,toe)
        bones += [segmented_bone("clavicle_"+suf,shoulder,sh,"chest"),segmented_bone("upperarm_"+suf,sh,elbow,"clavicle_"+suf),segmented_bone("forearm_"+suf,elbow,wrist,"upperarm_"+suf),segmented_bone("hand_"+suf,wrist,grip,"forearm_"+suf),
                  segmented_bone("thigh_"+suf,hip,knee,"pelvis"),segmented_bone("shin_"+suf,knee,ankle,"thigh_"+suf),segmented_bone("foot_"+suf,ankle,toe,"shin_"+suf)]
        for i,z in enumerate([-.031,-.010,.011,.032]):
            pts=finger_chain(wheel,side,i,args.anatomical_hand)
            for j in range(3):bones.append(segmented_bone(f"finger_{i}_{j+1}_{suf}",pts[j],pts[j+1],"hand_"+suf if j==0 else f"finger_{i}_{j}_{suf}"))
        pts=thumb_chain(wheel,side,args.anatomical_hand)
        for j in range(3):bones.append(segmented_bone(f"thumb_{j+1}_{suf}",pts[j],pts[j+1],"hand_"+suf if j==0 else f"thumb_{j}_{suf}"))
        fitted[suf]={"shoulder":list(sh),"elbow":list(elbow),"wrist":list(wrist),"grip":list(grip),"hip":list(hip),"knee":list(knee),"ankle":list(ankle),"bone_lengths_m":[(elbow-sh).length,(wrist-elbow).length,(knee-hip).length,(ankle-knee).length]}
    arm=create_armature(bones)
    axis=norm(shoulder-pelvis)
    torso_rows=[]
    for t,w,h,fold in [(-.155,.050,.042,0),(-.133,.101,.077,.008),(-.103,.133,.108,.010),(-.07,.157,.128,.015),(0,.174,.139,.025),(.12,.169,.128,.025),
                       (.25,.153,.112,.028),(.34,.151,.112,.03),(.44,.158,.123,.02),(.56,.169,.133,.02),
                       (.68,.178,.135,.016),(.80,.184,.123,.02),(.89,.190,.110,.02),(.96,.182,.101,.014),(1.015,.155,.088,.009),
                       (1.065,.124,.077,.006),(1.105,.086,.063,0),(1.14,.060,.052,0)]:
        torso_rows.append((pelvis+(shoulder-pelvis)*t,w,h,fold))
    parts=[loft("Torso_Pelvis",torso_rows,cloth,n=48)]
    for suf,(side,sh,elbow,wrist,grip,hip,knee,ankle,toe) in limbs.items():
        # Arm and leg clothing: muscle-shaped cross sections, narrowing toward
        # joints; gathers around bent elbow/knee; union forms continuous skin.
        u=span_rows(lerp(sh,shoulder,.035),elbow,[(-.14,.020,.025,0),(-.10,.034,.043,.004),(-.055,.046,.054,.007),(0,.052,.059,.009),(.08,.055,.061,.014),(.17,.054,.059,.017),(.30,.051,.056,.018),(.46,.048,.053,.018),(.62,.046,.050,.021),(.76,.043,.047,.028),(.88,.044,.048,.075),(.96,.041,.044,.05),(.99,.039,.042,.04)])
        f=span_rows(elbow,wrist,[(.025,.040,.042,.045),(.10,.043,.045,.065),(.19,.046,.047,.05),(.30,.045,.047,.035),(.45,.041,.043,.03),(.60,.036,.039,.025),(.75,.032,.034,.018),(.90,.030,.029,.04),(1.05,.030,.027,0)])
        parts += [loft("Arm_"+suf,u+f,cloth,n=32)]
        # Trapezius/deltoid transition follows the measured shoulder breadth.
        # Extend the cloth over the upper shoulder from collar to acromion;
        # avoid a spherical-looking isolated sleeve cap without thickening biceps.
        shoulder_bridge=[(shoulder+V((-.012,side*y,z)),rx,rz,0.008)
                         for y,z,rx,rz in [(.035,.031,.043,.026),(.065,.029,.060,.032),
                             (.105,.025,.070,.036),(.145,.018,.072,.039),(.178,.010,.066,.040),
                             (.202,.002,.049,.036),(.220,-.008,.024,.024)]]
        parts += [loft("Trapezius_Deltoid_"+suf,shoulder_bridge,cloth,n=28,hint=V((1,0,0)))]
        t=span_rows(hip,knee,[(-.205,.028,.035,0),(-.18,.047,.056,.005),(-.145,.068,.077,.008),(-.098,.085,.094,.015),(-.045,.095,.103,.018),(.025,.099,.105,.02),(.14,.096,.102,.025),(.25,.091,.097,.022),(.36,.087,.092,.025),(.57,.077,.085,.03),(.76,.067,.075,.04),(.92,.058,.065,.09),(1.0,.053,.058,.04)])
        l=span_rows(knee,ankle,[(0.06,.054,.060,.045),(.20,.061,.063,.03),(.36,.063,.065,.02),(.58,.051,.054,.015),(.78,.040,.041,.02),(.94,.034,.033,.03),(1.04,.034,.031,0)])
        parts += [loft("Leg_"+suf,t+l,cloth,n=36)]
    suit=merge_suit(parts,cloth,accent,bones,arm)
    suit_detail(suit,arm,bones,limbs,shoulder,pelvis,trim,accent)
    # Collar sleeve and neck-protection yoke, chest harness (cloth/webbing).
    collar=loft("High_Collar",[(shoulder+axis*.018,.083,.066,0),(neck,.061,.052,0),(neck+V((0,0,.036)),.059,.051,0)],trim,n=32);bind(collar,arm,bones,allowed={"neck","chest"})
    for side,suf in [(-1,"L"),(1,"R")]:
        sh=limbs[suf][1];a=shoulder+V((.04,side*.116,.012));b=mid+V((.121,side*.083,0));c=pelvis+V((.13,side*.043,.035))
        strap=loft("Shoulder_Webbing_"+suf,[(a,.027,.004,0),(lerp(a,b,.48),.027,.004,0),(b,.025,.004,0),(c,.024,.004,0)],trim,n=8)
        bind(strap,arm,bones,allowed={"pelvis","spine_lower","spine_upper","chest"})
        fitted[suf]["maximum_glove_surface_fit_m"]=glove(side,limbs[suf][3],limbs[suf][4],wheel,arm,bones,glove_mat,trim,neutral=args.neutral_glove,anatomical=args.anatomical_hand)
        boot(limbs[suf][7],limbs[suf][8]-limbs[suf][7],suf,arm,bones,boot_mat,sole)
    helmet(head,arm,bones,shell,visor,trim)
    # Count exact exported triangulation and skin validity.
    objects=[o for o in bpy.context.scene.objects if o.type=="MESH"]
    triangles=sum(sum(len(f.vertices)-2 for f in o.data.polygons) for o in objects)
    assert triangles<=40000,(triangles,len(bones));assert len(bones)<=70
    for obj in objects:
        assert len(obj.modifiers)==1 and obj.modifiers[0].type=="ARMATURE"
        assert all(abs(sum(g.weight for g in x.groups)-1)<1e-4 for x in obj.data.vertices),obj.name
    args.out.parent.mkdir(parents=True,exist_ok=True)
    # Unreal imports one skeletal mesh rather than one skin asset for every
    # piece of clothing. Preserve original material slots and vertex weights;
    # the connected cloth and separate protective equipment share one rig.
    source_objects=len(objects)
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:obj.select_set(True)
    bpy.context.view_layer.objects.active=suit
    bpy.ops.object.join()
    model=bpy.context.object;model.name="DriverCrestAdult";objects=[model]
    assert len(model.modifiers)==1 and model.modifiers[0].type=="ARMATURE"
    assert all(abs(sum(g.weight for g in v.groups)-1)<1e-4 for v in model.data.vertices)
    assert sum(len(f.vertices)-2 for f in model.data.polygons)==triangles
    bpy.ops.object.select_all(action="DESELECT")
    arm.select_set(True);model.select_set(True)
    bpy.context.view_layer.objects.active=arm
    bpy.ops.export_scene.gltf(filepath=str(args.out),export_format="GLB",use_selection=True,export_animations=False,export_yup=True)
    summary={"ok":True,"neutral_glove":args.neutral_glove,"anatomical_hand":args.anatomical_hand,"blender_version":bpy.app.version_string,"source_fit":crest["source"],"pelvis_vehicle_cm":candidate["pelvis"],"head_vehicle_cm":candidate["head"],"recline_deg":candidate.get("recline_deg",28.),
             "bones":[{"name":n,"head":list(a),"tail":list(b),"parent":p} for n,a,b,p in bones],"bone_count":len(bones),
             "triangles":triangles,"vertices":sum(len(o.data.vertices) for o in objects),"objects":len(objects),"authored_parts":source_objects,
             "fitted":fitted,"body_mesh":suit.name,"body_faces":len(suit.data.polygons),
             "limitations":["Independent asset, proposed lower pedal and footwell only, no UE import or actual car fit yet.","Bone geometry is seated rest pose; skin weights are adjacent bone interpolation; deform and collision tests pending."],
             "seconds":round(time.monotonic()-started,3)}
    args.summary.write_text(json.dumps(summary,indent=2),encoding="utf8")
if __name__=="__main__":
    try:main()
    except Exception as e:
        import traceback
        argv=sys.argv[sys.argv.index("--")+1:]
        if "--summary" in argv:
            Path(argv[argv.index("--summary")+1]).write_text(json.dumps({"ok":False,"error":str(e),"trace":traceback.format_exc()},indent=2),encoding="utf8")
        raise
