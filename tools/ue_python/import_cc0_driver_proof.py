"""Private UE proof import of the single revised official driver.

Never write shared/junction Content, overwrite previous assets, or change
product presets. Existing geometry/skin source SHA is verified before import.
"""
from pathlib import Path
import os,json,hashlib,traceback,stat
import unreal as u
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md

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
if variant not in ('','final','formula-signed-diagnostic','formula-raised-neutral-diagnostic','formula-approved-grip','formula-approved-grip-v2'):raise RuntimeError('Invalid private asset variant')
formula_diag=variant=='formula-signed-diagnostic'
raised_diag=variant=='formula-raised-neutral-diagnostic'
approved_grip=variant in ('formula-approved-grip','formula-approved-grip-v2')
revision=variant=='formula-approved-grip-v2'
if approved_grip:
    q=root.parent/'target/driver-redesign-20261229/hand-posing-axis-corrected/real-grip-reference'
    stem='single-178-approved-grip-v2' if revision else 'single-178-approved-grip'
    assert asset==q/(stem+'.glb')
    assembled=q/(stem+'-source.npz')
    e=json.loads((q/(stem+'-export.json')).read_text(encoding='utf8'))
    assert hashlib.sha256(assembled.read_bytes()).hexdigest()==e['candidate_sha256']
    assert e['output_sha256']==expected and e['bones']==50
    assert set(e['morph_names'])=={'CrestHipSeated15','CrestBrakeDelta','CrestGasDelta','FormulaRaisedNeutral'}
if formula_diag:
    # Exact finite source samples only; this is not a continuous or product rig.
    assert expected=='71df90d23c903bcf97e89a5fec8ea416078301f96b68c575281fafcd4a08858b'
if raised_diag:
    # Verify assembly source physical gate and export identity. This path is
    # only the exact raised frozen diagnostic, never a generic importer.
    cc=root.parent/'target/driver-redesign-20261229/official-base-human-cc0'
    assert asset==cc/'single-178-clothed-official-v9-formula-raised-neutral-diagnostic.glb'
    assembled=cc/'single-178-clothed-official-v9-formula-raised-neutral-diagnostic.npz'
    a=json.loads(assembled.with_suffix('.json').read_text(encoding='utf8'));e=json.loads((cc/'single-178-clothed-official-v9-formula-raised-neutral-diagnostic-export.json').read_text(encoding='utf8'))
    assert a['diagnostic_frozen_only'] is True and a['continuous_motion_passed'] is False and a['all_other_geometry_rig_uv_equipment_exact'] is True
    assert hashlib.sha256(assembled.read_bytes()).hexdigest()==a['output_sha256']==e['candidate_sha256'] and e['output_sha256']==expected
folder='/Game/DriverRedesign20261229/OfficialCC0'+('FormulaSignedDiagnostic' if formula_diag else 'FormulaRaisedDiagnostic' if raised_diag else ('FormulaApprovedGripV2Diagnostic' if revision else 'FormulaApprovedGripDiagnostic') if approved_grip else 'Final' if variant=='final' else '')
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
    required={'CrestHipSeated15','CrestBrakeDelta','CrestGasDelta'}
    if formula_diag:
        required|={'FormulaHipSeatedNeutral','FormulaUpperNeutral'}|{f'FormulaUpper{sign}{round(k*33/16*100):04d}' for sign in ('Left','Right') for k in range(1,17)}
    if raised_diag or approved_grip:required.add('FormulaRaisedNeutral')
    assert len(names)==len(required) and set(names)==required,names
    if formula_diag or raised_diag or approved_grip:
        # Reuse the exact existing private native suit and KJ-selected shoe
        # material instances rather than create additional proof textures.
        # Other imported slots are left identical to their GLB material source.
        slots=list(mesh.get_editor_property('materials'));assert len(slots)==8
        names_expected=['Graphite_Aramid','Scarlet_Aramid','Helmet_Trim','Glove_Leather','Boot_Suede','Boot_Rubber','Helmet_Ceramic','Dark_Visor']
        assert [str(x.get_editor_property('material_slot_name'))for x in slots]==names_expected
        folder_m='/Game/DriverRedesign20261229/TextileProof/Materials/'
        replace={0:'Graphite_Aramid_MatteCandidate',1:'Scarlet_Aramid_MatteCandidate',4:'Boot_Suede_WhiteCandidate',5:'Boot_Rubber_WhiteCandidate'}
        for k,v in replace.items():
            mat=u.EditorAssetLibrary.load_asset(folder_m+v);assert isinstance(mat,u.MaterialInstanceConstant)
            slots[k].set_editor_property('material_interface',mat)
        mesh.set_editor_property('materials',slots)
        assert [str(mesh.get_editor_property('materials')[k].get_editor_property('material_interface').get_name()) for k in replace]==list(replace.values())
    bones=[str(x)for x in skel.get_reference_pose().get_bone_names()]
    assert len(bones) in (50,51),bones
    subsys=u.get_editor_subsystem(u.SkeletalMeshEditorSubsystem)
    assert subsys
    assert u.EditorAssetLibrary.save_loaded_asset(mesh)
    result=dict(ok=True,source_sha256=expected,source=str(asset),mesh=mesh.get_path_name(),skeleton=skel.get_path_name(),
        bone_count=len(bones),bone_names=bones,morph_target_names=names,lod_count=subsys.get_lod_count(mesh),
        lod0_vertices=subsys.get_num_verts(mesh,0),lod0_sections=subsys.get_num_sections(mesh,0),
        material_slots=[str(x.get_editor_property('material_slot_name'))for x in mesh.get_editor_property('materials')],
        assets=[str(x)for x in paths],diagnostic_exact_samples_only=formula_diag or raised_diag or approved_grip,material_interfaces=[str(x.get_editor_property('material_interface').get_path_name())for x in mesh.get_editor_property('materials')],limitation='Private import only; native render, morph dynamic geometry, actual car and LOD proof pending.')
    report.write_text(json.dumps(result,indent=2),encoding='utf8')
except Exception:
    report.write_text(json.dumps(dict(ok=False,error=traceback.format_exc(),source_sha256=expected),indent=2),encoding='utf8')
    raise
