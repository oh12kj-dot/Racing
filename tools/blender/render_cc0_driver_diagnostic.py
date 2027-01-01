"""Short genuine Blender render of the assembled clothed diagnostic GLB."""
import bpy,sys,json,time,hashlib
from pathlib import Path
from mathutils import Vector
p=Path(sys.argv[sys.argv.index('--')+1]);t=time.monotonic()
src=p/'single-178-clothed-official-candidate-v3.glb'
assert src.is_file()
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(src))
meshes=[o for o in bpy.context.scene.objects if o.type=='MESH'];rig=[o for o in bpy.context.scene.objects if o.type=='ARMATURE']
assert len(rig)==1 and len(rig[0].data.bones)==50
tri=0;verts=[]
for o in meshes:
    o.data.calc_loop_triangles();tri+=len(o.data.loop_triangles)
    verts.extend(o.matrix_world@v.co for v in o.data.vertices)
assert tri==15668
lo=Vector([min(x[i]for x in verts)for i in range(3)]);hi=Vector([max(x[i]for x in verts)for i in range(3)])
center=(lo+hi)*.5
s=bpy.context.scene;s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=12;s.cycles.use_denoising=True
s.render.threads_mode='FIXED';s.render.threads=2;s.render.resolution_x=800;s.render.resolution_y=920;s.render.resolution_percentage=100
s.world=bpy.data.worlds.new('Neutral studio');s.world.use_nodes=True;s.world.node_tree.nodes.get('Background').inputs[0].default_value=(.12,.14,.17,1.);s.world.node_tree.nodes.get('Background').inputs[1].default_value=.7
def point(o,target):o.rotation_euler=(Vector(target)-o.location).to_track_quat('-Z','Y').to_euler()
def area(loc,power,size):
    bpy.ops.object.light_add(type='AREA',location=loc);o=bpy.context.object;o.data.energy=power;o.data.shape='DISK';o.data.size=size;point(o,center)
area((2.8,-2.5,2.4),420,2.7);area((2.2,2.4,1.1),280,2.1);area((-2.6,-.2,2.3),450,2.3)
# Neutral floor visually grounds the actual shoe sole. No other authored
# figure, clothes, helmet, or pose are composited or substituted.
bpy.ops.mesh.primitive_plane_add(size=20,location=(0,0,lo.z-.002));floor=bpy.context.object;mat=bpy.data.materials.new('Studio floor');mat.diffuse_color=(.16,.18,.21,1.);floor.data.materials.append(mat)
bpy.ops.object.camera_add();c=bpy.context.object;s.camera=c;c.data.type='ORTHO';c.data.ortho_scale=(hi.z-lo.z)*1.12
for name,loc in [('three-quarter',(3.3,-2.8,1.0)),('side',(0.,-4.5,.55))]:
    c.location=loc;point(c,center);s.render.filepath=str(p/f'official-clothed-neutral-{name}.png');bpy.ops.render.render(write_still=True)
pr=dict(source_sha256=hashlib.sha256(src.read_bytes()).hexdigest(),source=src.name,triangles=tri,bones=50,bounds_m=[list(lo),list(hi)],seconds=round(time.monotonic()-t,3),engine='Blender Cycles CPU',threads=2,samples=12,resolution=[800,920],limitation='Neutral diagnostic standing A pose, not actual seat/road performance or final model approval.')
(p/'official-clothed-neutral-render-proof.json').write_text(json.dumps(pr,indent=2));print(json.dumps(pr))
