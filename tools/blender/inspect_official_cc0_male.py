"""Read one pinned official Blender Studio CC0 male mesh data-block only.
Preserve original vertices, polygons, loop triangles, corner UV and IDs.
No other data block appended, no project blend write, no user prefs.
"""
import bpy,numpy as np,json,hashlib,sys
from pathlib import Path
d=Path(sys.argv[sys.argv.index('--')+1]);f=d/'human_base_meshes-pinned.blend'
assert hashlib.sha256(f.read_bytes()).hexdigest()=='70d8b693009819383c3da1fc92965e3c6b260a41c4de2b18c900fc9bf1deef26'
try:
 with bpy.data.libraries.load(str(f),link=False,assets_only=False) as (src,dst):
  names=list(src.meshes);assert 'Human Male Realistic' in names,names
  dst.meshes=['Human Male Realistic']
 mesh=dst.meshes[0];assert mesh.name=='Human Male Realistic'
 mesh.calc_loop_triangles()
 V=np.array([list(v.co)for v in mesh.vertices],np.float64)
 T=np.array([list(t.vertices)for t in mesh.loop_triangles],np.int32)
 TL=np.array([list(t.loops)for t in mesh.loop_triangles],np.int32)
 P=np.array([t.polygon_index for t in mesh.loop_triangles],np.int32)
 E=np.array([list(e.vertices)for e in mesh.edges],np.int32)
 LV=np.array([x.vertex_index for x in mesh.loops],np.int32)
 LS=np.array([p.loop_start for p in mesh.polygons],np.int32);LT=np.array([p.loop_total for p in mesh.polygons],np.int32)
 UVs={}
 for uv in mesh.uv_layers:UVs['UV_'+uv.name]=np.asarray([list(x.uv)for x in uv.data],np.float32)
 if not UVs:raise ValueError('Source UV absent')
 np.savez_compressed(d/'official-male-source-raw.npz',vertices=V,triangles=T,triangle_loops=TL,triangle_polygon_ids=P,edges=E,loop_vertex_ids=LV,polygon_loop_start=LS,polygon_loop_total=LT,original_vertex_ids=np.arange(len(V),dtype=np.int32),original_polygon_ids=np.arange(len(LS),dtype=np.int32),**UVs)
 out=dict(ok=True,asset='Human Male Realistic',source_SHA256=hashlib.sha256(f.read_bytes()).hexdigest(),blender=bpy.app.version_string,vertices=len(V),edges=len(E),polygons=len(LS),triangles=len(T),polygon_corner_counts={int(k):int(v)for k,v in zip(*np.unique(LT,return_counts=True))},UV_layers=list(UVs),bounds_raw=[V.min(0).tolist(),V.max(0).tolist()],extent_raw=np.ptp(V,axis=0).tolist(),material_names=[m.name if m else None for m in mesh.materials],attributes=[{'name':a.name,'domain':a.domain,'data_type':a.data_type}for a in mesh.attributes],asset_scope='Only exact requested male mesh data-block loaded; other source names inspected but not appended. Source ground/orientation explicit in later calibration.')
except Exception as e:
 import traceback;out=dict(ok=False,error=repr(e),trace=traceback.format_exc())
(d/'official-male-source-raw.json').write_text(json.dumps(out,indent=2),encoding='utf-8')
