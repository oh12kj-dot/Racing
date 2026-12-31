"""Read the retained failed Hand Posing scene: exact bone and skin transforms, no new candidate."""
import bpy, numpy as np, json, sys,time
from pathlib import Path
from mathutils import Vector
start=time.monotonic(); t=Path(sys.argv[sys.argv.index('--')+1]); dst=t/'retained-rig-analysis.json'
try:
 bpy.ops.wm.open_mainfile(filepath=str(t/'trial-result.blend'),load_ui=False,use_scripts=False)
 arm=bpy.data.objects['Hand Posing compatible control trial']; hand=bpy.data.objects['Exact existing adult connected hand shell']; bpy.context.view_layer.update(); graph=bpy.context.evaluated_depsgraph_get(); A=arm.evaluated_get(graph)
 bones={}
 for b in A.pose.bones:
  R=b.bone.matrix_local; M=b.matrix; B=arm.pose.bones[b.name].matrix_basis
  bones[b.name]={'parent':b.parent.name if b.parent else None,'rest':np.array(R).tolist(),'pose':np.array(M).tolist(),'basis':np.array(B).tolist(),'length_m':b.bone.length,'scale':list(b.scale),'location_m':list(b.location),'rotation_quat':list(b.rotation_quaternion)}
 q=hand.evaluated_get(graph); mesh=q.to_mesh(); verts=np.array([list(q.matrix_world@v.co) for v in mesh.vertices]);q.to_mesh_clear(); orig=np.load(t/'trial-result.npz'); source=orig['vertices']@np.diag([1.,-1.,1.])*.01; err=float(np.max(np.linalg.norm(verts-source,axis=1)));assert err<.000001,err
 res={'ok':True,'same_retained_surface_error_mm':err*1000,'bones':bones,'seconds':round(time.monotonic()-start,4)}
except Exception as e:
 import traceback;res={'ok':False,'error':repr(e),'trace':traceback.format_exc()}
dst.write_text(json.dumps(res,indent=2),encoding='utf8');print(res.get('ok'))
if not res['ok']:raise RuntimeError(res['error'])
