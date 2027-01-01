"""Import the original single-rig adult GLB into a PRIVATE UE project only.
Run inside UnrealEditor-Cmd Python commandlet after private Content is prepared.
Never run against an existing/shared Content junction. No source assets edited.
"""
import json,os,stat,traceback
from pathlib import Path
import unreal as u
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md

root=Path(os.environ['RACE_DRIVER_PRIVATE_PROJECT']).resolve()
asset=Path(os.environ['RACE_DRIVER_GLB']).resolve()
report=Path(os.environ['RACE_DRIVER_IMPORT_REPORT']).resolve()
expected=Path(u.Paths.project_dir()).resolve()
if expected!=root or root.name!='ue' or root.parent.name!='wt-driver-redesign':
    raise RuntimeError(f'Wrong project: {expected} != {root}')
content=root/'Content'
if content.stat(follow_symlinks=False).st_file_attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT:
    raise RuntimeError('Private Content is required; refusing to write a junction')
if not asset.is_relative_to(root.parent/'target') or not report.is_relative_to(root.parent/'target'):
    raise RuntimeError('GLB/report must stay in this worktree target')
try:
    variant=os.environ.get('RACE_DRIVER_VARIANT','')
    if variant not in ('','anatomical','mc20-pad'):raise RuntimeError('Invalid private asset variant')
    folder='/Game/DriverRedesign20261229'+{'':'','anatomical':'/Anatomical','mc20-pad':'/AnatomicalMC20'}[variant]
    task=u.AssetImportTask()
    task.filename=str(asset);task.destination_path=folder
    task.automated=True;task.save=True;task.replace_existing=False
    u.AssetToolsHelpers.get_asset_tools().import_asset_tasks([task])
    paths=list(task.imported_object_paths)
    imported=[u.EditorAssetLibrary.load_asset(path) for path in paths]
    models=[a for a in imported if isinstance(a,u.SkeletalMesh)]
    assert len(models)==1,[(a.get_name(),a.get_class().get_name()) for a in imported if a]
    mesh=models[0];skeleton=mesh.get_editor_property('skeleton');assert skeleton is not None
    dest=folder+{'':'/DriverCrestAdult','anatomical':'/DriverCrestAdultAnatomical','mc20-pad':'/DriverCrestAdultMC20Pad'}[variant]
    if str(mesh.get_path_name()).split('.')[0]!=dest:
        assert not u.EditorAssetLibrary.does_asset_exist(dest)
        assert u.EditorAssetLibrary.rename_asset(str(mesh.get_path_name()),dest)
        mesh=u.EditorAssetLibrary.load_asset(dest)
    assert isinstance(mesh,u.SkeletalMesh) and u.EditorAssetLibrary.save_loaded_asset(mesh)
    assert all(str(x).startswith(folder+'/') for x in paths),paths
    report.write_text(json.dumps({'ok':True,'source':str(asset),'mesh':mesh.get_path_name(),'skeleton':skeleton.get_path_name(),'assets':[str(x) for x in paths]},indent=2),encoding='utf8')
except Exception as e:
    report.write_text(json.dumps({'ok':False,'error':str(e),'trace':traceback.format_exc()},indent=2),encoding='utf8')
    raise
