import bpy, sys, json, time
from pathlib import Path
from mathutils import Vector
p=Path(sys.argv[sys.argv.index('--')+1]); version=sys.argv[sys.argv.index('--')+2];t=time.monotonic()
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(p/f'driver-crest-{version}.glb'))
s=bpy.context.scene
s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=8;s.cycles.use_denoising=True
s.render.threads_mode='FIXED';s.render.threads=2;s.render.resolution_x=640;s.render.resolution_y=640;s.render.resolution_percentage=100
s.world=bpy.data.worlds.new('Neutral studio');s.world.color=(.32,.32,.32)
def point(o,target):o.rotation_euler=(Vector(target)-o.location).to_track_quat('-Z','Y').to_euler()
def area(loc,power,size):
 bpy.ops.object.light_add(type='AREA',location=loc);o=bpy.context.object;o.data.energy=power;o.data.shape='DISK';o.data.size=size;point(o,(.2,0,.24))
area((1.6,1.1,2.5),160,2);area((-.9,-1.2,1.6),105,1.4);area((-.7,1.1,.8),70,1)
bpy.ops.object.camera_add();c=bpy.context.object;s.camera=c;c.data.type='ORTHO';c.data.ortho_scale=1.65
for name,loc in [('three-quarter',(2.1,2.5,1.45)),('side',(.02,3.0,.72))]:
 c.location=loc;point(c,(.15,0,.22));s.render.filepath=str(p/f'driver-crest-{version}-{name}.png');bpy.ops.render.render(write_still=True)
(p/f'render-preview-{version}.json').write_text(json.dumps({'seconds':round(time.monotonic()-t,3),'engine':'Cycles CPU','threads':2,'resolution':640,'samples':8,'source':f'driver-crest-{version}.glb'}))
