"""Blender-side deterministic driver LOD candidate generation.
Run only via existing MSIX launcher in isolated Racing target. No UE edits.
"""
import bpy,bmesh,sys,json,time,traceback,math
from pathlib import Path
from mathutils import Vector
from mathutils.bvhtree import BVHTree

def mesh_tri(o):
    o.data.calc_loop_triangles()
    return len(o.data.loop_triangles)

def normalize(o,allowed):
    # Decimate's interpolated existing source vertex groups only. Never invent
    # an influence or mix across unrelated nearby limbs to repair a hole.
    groups={g.index:g.name for g in o.vertex_groups}
    rows=[];max_before=0.
    for v in o.data.vertices:
        old=[(groups[g.group],float(g.weight)) for g in v.groups if groups[g.group] in allowed and g.weight>1.e-7]
        old=sorted(old,key=lambda x:(-x[1],x[0]))[:4]
        total=sum(x[1] for x in old)
        if total<=0 or not math.isfinite(total):raise RuntimeError('unweighted vertex after reduction')
        max_before=max(max_before,abs(total-1.));rows.append((v.index,[(n,w/total)for n,w in old]))
    for g in list(o.vertex_groups):
        if g.name not in allowed:o.vertex_groups.remove(g)
    for g in o.vertex_groups:g.remove(list(range(len(o.data.vertices))))
    by={g.name:g for g in o.vertex_groups}
    for i,row in rows:
        for n,w in row:by[n].add([i],w,'REPLACE')
    return max_before

def material_counts(o):
    names=[x.name for x in o.data.materials]
    o.data.calc_loop_triangles();r={}
    for t in o.data.loop_triangles:
        n=names[t.material_index];r[n]=r.get(n,0)+1
    return r

def prepare_far(o,rig):
    # Far specimen only: head/helmet, shoulders and upper chest. Retain the
    # original full 50-bone rig even if its distal weights become unused.
    names=[g.name for g in o.vertex_groups];local=rig.matrix_world.inverted()@o.matrix_world
    kept={'head','neck','clavicle_L','clavicle_R','chest','spine_upper'}
    # Upper shoulder sleeves taper at first 14cm, never scale the anatomy.
    arm={s:rig.data.bones['upperarm_'+s].head_local.copy()for s in ('L','R')}
    def keep_vertex(v):
        w=sum(g.weight for g in v.groups if names[g.group] in kept)
        if w>.35:return True
        X=local@v.co
        for s,H in arm.items():
            if (X-H).length<=.14 and any(names[g.group]=='upperarm_'+s and g.weight>.2 for g in v.groups):return True
        return False
    bm=bmesh.new();bm.from_mesh(o.data);bm.verts.ensure_lookup_table();bm.faces.ensure_lookup_table()
    keep=[keep_vertex(v)for v in o.data.vertices];mats=[m.name for m in o.data.materials]
    drop=[]
    for f in bm.faces:
        mat=mats[f.material_index]
        if mat.startswith('Helmet')or mat=='Dark_Visor':continue
        if not any(keep[v.index] for v in f.verts):drop.append(f)
    bmesh.ops.delete(bm,geom=drop,context='FACES')
    loose=[v for v in bm.verts if not v.link_faces]
    if loose:bmesh.ops.delete(bm,geom=loose,context='VERTS')
    bm.to_mesh(o.data);bm.free();o.data.update()

def surface_error(o,source):
    # Closest sampled original vertex to reduced mesh surface, and vice versa.
    # Deterministic geometric evidence, not close-up skinned collision proof.
    oldv,oldf=source
    newv=[v.co.copy() for v in o.data.vertices];o.data.calc_loop_triangles()
    newf=[tuple(t.vertices)for t in o.data.loop_triangles]
    B=BVHTree.FromPolygons(newv,newf,all_triangles=True);A=BVHTree.FromPolygons(oldv,oldf,all_triangles=True)
    def stats(V,tree):
        x=sorted(float(tree.find_nearest(v)[3])*100. for v in V if tree.find_nearest(v)[0] is not None)
        if not x:raise RuntimeError('empty surface')
        return {'samples':len(x),'p50_cm':x[len(x)//2],'p95_cm':x[int(.95*(len(x)-1))],'max_cm':x[-1]}
    return {'source_to_lod':stats(oldv,B),'lod_to_source':stats(newv,A)}

def make(src,out,level):
    start=time.monotonic();bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.render.threads_mode='FIXED';bpy.context.scene.render.threads=2
    bpy.ops.import_scene.gltf(filepath=str(src))
    rigs=[o for o in bpy.context.scene.objects if o.type=='ARMATURE'];meshes=[o for o in bpy.context.scene.objects if o.type=='MESH' and any(m.type=='ARMATURE' and m.object in rigs for m in o.modifiers)]
    if len(meshes)!=1 or len(rigs)!=1:raise RuntimeError('expected original one mesh and rig')
    o,rig=meshes[0],rigs[0];allowed={b.name for b in rig.data.bones}
    if len(allowed)!=50:raise RuntimeError('unexpected skeleton')
    before=material_counts(o)
    if level==2:prepare_far(o,rig)
    o.data.calc_loop_triangles()
    src_geom=([v.co.copy()for v in o.data.vertices],[tuple(t.vertices)for t in o.data.loop_triangles])
    initial=mesh_tri(o);target=9200 if level==1 else 1830
    # Single deterministic shape-preserving quadric collapse. Retain material
    # assignments and normalize the surviving existing source skin weights.
    # Object transform and the entire armature remain unchanged.
    bpy.ops.object.select_all(action='DESELECT');o.select_set(True);bpy.context.view_layer.objects.active=o
    dec=o.modifiers.new('DriverLOD','DECIMATE');dec.decimate_type='COLLAPSE';dec.ratio=min(1.,target/initial);dec.use_collapse_triangulate=True
    bpy.ops.object.modifier_move_up(modifier=dec.name)
    bpy.ops.object.modifier_apply(modifier=dec.name)
    weight_error=normalize(o,allowed);tri=mesh_tri(o);budget=10000 if level==1 else 2000
    if not(0<tri<=budget):raise RuntimeError(f'budget {tri}>{budget}')
    after=material_counts(o)
    if level==1 and set(before)!=set(after):raise RuntimeError('lost material primitive in mid LOD')
    if level==2 and not {'Helmet_Ceramic','Dark_Visor','Helmet_Trim'}.issubset(after):raise RuntimeError('lost helmet material')
    err=surface_error(o,src_geom)
    bpy.ops.object.select_all(action='DESELECT');rig.select_set(True);o.select_set(True);bpy.context.view_layer.objects.active=rig
    bpy.ops.export_scene.gltf(filepath=str(out),export_format='GLB',use_selection=True,export_animations=False,export_yup=True)
    return {'source':str(src),'raw_export':str(out),'level':level,'bones':len(allowed),'bone_names':sorted(allowed),'triangles':tri,
            'pre_reduction_tris':initial,'vertices':len(o.data.vertices),'source_material_tris':before,'lod_material_tris':after,
            'max_pre_normalization_weight_error':weight_error,'rest_surface_error':err,'seconds':time.monotonic()-start}

def main():
    a=sys.argv[sys.argv.index('--')+1:];root=Path(a[0]).resolve();out=Path(a[1]).resolve();report=out/'blender-lod-summary.json'
    project=Path(__file__).resolve().parents[2]
    if not root.is_relative_to(project/'target') or not out.is_relative_to(root) or out.exists()==False or report.exists():raise RuntimeError('target-only fresh output directory required')
    rows=[]
    try:
        for name in a[2:]:
            src=root/name
            for level in (1,2):
                dest=out/(src.stem+f'-lod{level}-blender.glb')
                if dest.exists():raise RuntimeError('would overwrite '+str(dest))
                rows.append(make(src,dest,level))
        report.write_text(json.dumps({'ok':True,'rows':rows},indent=2),encoding='utf8')
    except Exception:
        report.write_text(json.dumps({'ok':False,'rows':rows,'error':traceback.format_exc()},indent=2),encoding='utf8')
        raise
if __name__=='__main__':main()
