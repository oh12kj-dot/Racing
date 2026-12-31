"""Import tested source LODs into duplicated, private validation skeletal assets.
Do not touch original GLB-derived LOD0 assets. One bounded Editor commandlet.
"""
from pathlib import Path
import os,json,stat,traceback,hashlib
import unreal as u
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
root=Path(os.environ['RACE_DRIVER_PRIVATE_PROJECT']).resolve()
out=Path(os.environ['RACE_DRIVER_LOD_PROOF']).resolve()
source_dir=Path(os.environ['RACE_DRIVER_LOD_SOURCE']).resolve()
report=out/'ue-lod-import-report.json'
rows=[]
def check_path():
    if Path(u.Paths.project_dir()).resolve()!=root or root.parent.name!='wt-driver-redesign':raise RuntimeError('wrong project')
    if (root/'Content').stat(follow_symlinks=False).st_file_attributes&stat.FILE_ATTRIBUTE_REPARSE_POINT:raise RuntimeError('shared Content refused')
    if not out.is_relative_to(root.parent/'target') or not source_dir.is_relative_to(root.parent/'target'):raise RuntimeError('outside target')
def attempt(f):
    try:return f()
    except Exception as e:return {'unsupported_or_error':str(e)}
def metadata(mesh,subsystem):
    n=subsystem.get_lod_count(mesh);skeleton=mesh.get_editor_property('skeleton')
    m=mesh.get_editor_property('materials')
    lod=[]
    for i in range(n):
        secs=subsystem.get_num_sections(mesh,i)
        row={'index':i,'vertices':subsystem.get_num_verts(mesh,i),'sections':secs,
             'screen_size':attempt(lambda:str(mesh.get_editor_property('lod_info')[i].get_editor_property('screen_size'))),
             'material_slots':[subsystem.get_lod_material_slot(mesh,i,j)for j in range(secs)]}
        # GeometryScript is optional. Do not enable/change plugins if absent.
        if hasattr(u,'GeometryScript_MeshAssetFunctions') and hasattr(u,'DynamicMesh'):
            def geometry():
                dyn=u.DynamicMesh();opt=u.GeometryScriptCopyMeshFromAssetOptions()
                req=u.GeometryScriptMeshReadLOD()
                req.set_editor_property('lod_index',i)
                if hasattr(u,'GeometryScriptLODType'):
                    req.set_editor_property('lod_type',u.GeometryScriptLODType.RENDER_DATA)
                result=u.GeometryScript_MeshAssetFunctions.copy_mesh_from_skeletal_mesh(mesh,dyn,opt,req)
                return {'triangles':dyn.get_triangle_count(),'result':str(result)}
            row['render_geometry']=attempt(geometry)
        else:row['render_geometry']='GeometryScript unavailable; native count pending'
        lod.append(row)
    return {'mesh':mesh.get_path_name(),'skeleton':skeleton.get_path_name(),'lod_count':n,'lods':lod,
            'materials':[str(v.get_editor_property('material_slot_name'))for v in m],
            'bounds':attempt(lambda:str(mesh.get_bounds())),
            'reference_bones':attempt(lambda:len(skeleton.get_reference_pose().get_bone_names()))}
def main():
    check_path()
    proof=json.loads((source_dir/'lod-source-proof.json').read_text(encoding='utf8'))
    if not proof.get('ok'):raise RuntimeError('source proof missing or failed')
    expected={Path(row['output']).name:row['output_sha256'] for row in proof['rows']}
    subsystem=u.get_editor_subsystem(u.SkeletalMeshEditorSubsystem)
    if not subsystem:raise RuntimeError('SkeletalMeshEditorSubsystem unavailable')
    root_asset='/Game/DriverRedesign20261229'
    for name,rel,stem in [('DriverV15LODProof','DriverCrestAdult','driver-crest-v15'),('DriverV17LODProof','Anatomical/DriverCrestAdultAnatomical','driver-crest-v17-anatomical'),('DriverMC20PadLODProof','AnatomicalMC20/DriverCrestAdultMC20Pad','driver-crest-v17-mc20-pad')]:
        source=root_asset+'/'+rel;dest=root_asset+'/LODProof/'+name
        if u.EditorAssetLibrary.does_asset_exist(dest):raise RuntimeError('proof asset already exists '+dest)
        original=u.EditorAssetLibrary.load_asset(source)
        if not isinstance(original,u.SkeletalMesh):raise RuntimeError('original missing '+source)
        before=metadata(original,subsystem)
        dup=u.EditorAssetLibrary.duplicate_asset(source,dest)
        if not isinstance(dup,u.SkeletalMesh):raise RuntimeError('private duplication failed')
        row={'source':source,'destination':dest,'original_before':before,'duplicate_before':metadata(dup,subsystem),'imports':[]}
        rows.append(row);report.write_text(json.dumps({'ok':False,'phase':'importing','rows':rows},indent=2))
        for i in (1,2):
            asset=source_dir/(stem+f'-lod{i}.glb')
            if not asset.is_file():raise RuntimeError('LOD file missing')
            if expected.get(asset.name)!=hashlib.sha256(asset.read_bytes()).hexdigest():raise RuntimeError('LOD source hash mismatch')
            result=subsystem.import_lod(dup,i,str(asset))
            row['imports'].append({'index':i,'source':str(asset),'returned':int(result)})
            if int(result)!=i:raise RuntimeError(f'ImportLOD failed {name}/{i}: {result}')
        row['duplicate_after']=metadata(dup,subsystem)
        row['original_after']=metadata(original,subsystem)
        if row['duplicate_after']['lod_count']!=3:raise RuntimeError('expected three LODs')
        if row['duplicate_after']['skeleton']!=before['skeleton']:raise RuntimeError('skeleton identity changed')
        if row['duplicate_after']['lods'][0]['vertices']!=before['lods'][0]['vertices'] or row['duplicate_after']['lods'][0]['sections']!=before['lods'][0]['sections']:raise RuntimeError('LOD0 shape counts changed')
        if not u.EditorAssetLibrary.save_loaded_asset(dup):raise RuntimeError('duplicate save failed')
        report.write_text(json.dumps({'ok':False,'phase':'next_asset','rows':rows},indent=2))
    report.write_text(json.dumps({'ok':True,'rows':rows},indent=2))
try:main()
except Exception:
    report.write_text(json.dumps({'ok':False,'error':traceback.format_exc(),'rows':rows},indent=2))
    raise
