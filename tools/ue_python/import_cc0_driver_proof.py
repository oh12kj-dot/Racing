"""Private UE proof import of the single revised official driver.

Never write shared/junction Content, overwrite previous assets, or change
product presets. Existing geometry/skin source SHA is verified before import.
"""
from pathlib import Path
import os,json,hashlib,traceback,stat
import unreal as u

root=Path(os.environ['RACE_DRIVER_PRIVATE_PROJECT']).resolve()
asset=Path(os.environ['RACE_DRIVER_GLB']).resolve()
report=Path(os.environ['RACE_DRIVER_IMPORT_REPORT']).resolve()
expected=os.environ['RACE_DRIVER_ASSET_SHA'].lower()
if Path(u.Paths.project_dir()).resolve()!=root or root.name!='ue' or root.parent.name!='wt-driver-redesign':
    raise RuntimeError('Wrong private project')
if (root/'Content').stat(follow_symlinks=False).st_file_attributes&stat.FILE_ATTRIBUTE_REPARSE_POINT:
    raise RuntimeError('Shared Content refused')
if not asset.is_relative_to(root.parent/'target') or not report.is_relative_to(root.parent/'target'):
    raise RuntimeError('Files must remain inside private project')
if hashlib.sha256(asset.read_bytes()).hexdigest()!=expected:
    raise RuntimeError('Source SHA mismatch')
variant=os.environ.get('RACE_DRIVER_IMPORT_VARIANT','')
if variant not in ('','final'):raise RuntimeError('Invalid private asset variant')
folder='/Game/DriverRedesign20261229/OfficialCC0'+('Final' if variant=='final' else '')
dest=folder+'/DriverAdultOfficial'
if u.EditorAssetLibrary.does_directory_exist(folder):
    raise RuntimeError('Candidate destination already exists; preserve previous result')
try:
    task=u.AssetImportTask();task.filename=str(asset);task.destination_path=folder
    task.automated=True;task.save=True;task.replace_existing=False
    u.AssetToolsHelpers.get_asset_tools().import_asset_tasks([task])
    paths=list(task.imported_object_paths);assert paths and all(str(x).startswith(folder+'/')for x in paths)
    objects=[u.EditorAssetLibrary.load_asset(x)for x in paths]
    models=[x for x in objects if isinstance(x,u.SkeletalMesh)]
    assert len(models)==1,[x.get_class().get_name()for x in objects if x]
    mesh=models[0];skel=mesh.get_editor_property('skeleton');assert skel
    if str(mesh.get_path_name()).split('.')[0]!=dest:
        assert u.EditorAssetLibrary.rename_asset(str(mesh.get_path_name()),dest)
        mesh=u.EditorAssetLibrary.load_asset(dest)
    assert isinstance(mesh,u.SkeletalMesh)
    morphs=mesh.get_editor_property('morph_targets')
    names=[str(x.get_name())for x in morphs]
    assert len(names)==3 and set(names)=={'CrestHipSeated15','CrestBrakeDelta','CrestGasDelta'},names
    bones=[str(x)for x in skel.get_reference_pose().get_bone_names()]
    assert len(bones) in (50,51),bones
    subsys=u.get_editor_subsystem(u.SkeletalMeshEditorSubsystem)
    assert subsys
    assert u.EditorAssetLibrary.save_loaded_asset(mesh)
    result=dict(ok=True,source_sha256=expected,source=str(asset),mesh=mesh.get_path_name(),skeleton=skel.get_path_name(),
        bone_count=len(bones),bone_names=bones,morph_target_names=names,lod_count=subsys.get_lod_count(mesh),
        lod0_vertices=subsys.get_num_verts(mesh,0),lod0_sections=subsys.get_num_sections(mesh,0),
        material_slots=[str(x.get_editor_property('material_slot_name'))for x in mesh.get_editor_property('materials')],
        assets=[str(x)for x in paths],limitation='Private import only; native render, morph dynamic geometry, actual car and LOD proof pending.')
    report.write_text(json.dumps(result,indent=2),encoding='utf8')
except Exception:
    report.write_text(json.dumps(dict(ok=False,error=traceback.format_exc(),source_sha256=expected),indent=2),encoding='utf8')
    raise
