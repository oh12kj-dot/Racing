"""Private material-only A/B import. Run only by explicit coordinated commandlet.

Creates only new textures + MICs under TextileProof in private Content.
Never changes the skeletal mesh, the original MICs, original textures or LODs.
Native A/B must override slots 0/1 transiently on the SAME skeletal component.
"""
from pathlib import Path
import hashlib,json,os,stat
import unreal as u
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md

root=Path(os.environ['RACE_DRIVER_PRIVATE_PROJECT']).resolve()
assert Path(u.Paths.project_dir()).resolve()==root and root.name=='ue' and root.parent.name=='wt-driver-redesign'
assert not (root/'Content').stat(follow_symlinks=False).st_file_attributes&stat.FILE_ATTRIBUTE_REPARSE_POINT
D=root.parent/'target/driver-redesign-20261229/official-base-human-cc0'
src=D/'textile-aramid-matte-candidate'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
proof=json.loads((src/'material-candidate-proof.json').read_text())
assert sha(D/'single-178-clothed-official-revised-v9.glb')==proof['source_glb_sha256']=='6c505106016803bd5c8a074efa955703ea82213ef24bf35683671632ca5a1240'
base='/Game/DriverRedesign20261229/OfficialCC0Final'
orig=base+'/single-178-clothed-official-revised-v9'
dest='/Game/DriverRedesign20261229/TextileProof'
lib=u.EditorAssetLibrary; mlib=u.MaterialEditingLibrary
# UE5.8 MaterialEditingLibrary.cpp setters unconditionally return false even
# after Set*ParameterValueEditorOnly+UpdateMaterialInstance. Readback is the
# authoritative verification. Explicit one-time resume can retain exactly the
# two physical Graphite texture packages written by the first failed attempt.
partial=root/'Content/DriverRedesign20261229/TextileProof'
resume=os.environ.get('RACE_DRIVER_TEXTILE_RESUME','')=='exact-two'
known_partial={
    'Textures/Graphite_Aramid_MatteCandidate_color.uasset':'a63a3a5c38c99da46fb1f9cd8716e153fbea916be72c839391f555f0ce21ce6a',
    'Textures/Graphite_Aramid_MatteCandidate_normal.uasset':'31b1f9db1dede4f80c9edf814664fcde29ac4218f02a4256df5b34e46959eb00',
}
if resume:
    assert partial.is_dir()
    assert {x.relative_to(partial).as_posix():sha(x)for x in partial.rglob('*')if x.is_file()}==known_partial,'Unexpected partial package; no overwrite or deletion'
else:
    assert not partial.exists() and not lib.does_directory_exist(dest),'Refuse overwrite previous test'
setter_returns=[]

mesh=lib.load_asset(base+'/DriverAdultOfficial');assert isinstance(mesh,u.SkeletalMesh)
slots=list(mesh.get_editor_property('materials'));assert len(slots)==8
oldfiles=sorted((root/'Content/DriverRedesign20261229/OfficialCC0Final').rglob('*.uasset'))
oldhash={str(p):sha(p)for p in oldfiles}
results={}
for k in ('0','1'):
 spec=proof['materials'][k];name=spec['name']
 path=orig+'/Materials/'+name
 old=lib.load_asset(path);assert isinstance(old,u.MaterialInstanceConstant)
 assert slots[int(k)].get_editor_property('material_interface')==old,(k,slots[int(k)])
 created={}
 for role,suffix in [('color','_woven'),('normal','_fabric_normal')]:
  rec=spec[role];p=src/rec['file'];assert sha(p)==rec['sha256']
  baseline=lib.load_asset(orig+'/Textures/'+name+suffix);assert isinstance(baseline,u.Texture2D)
  props=('compression_settings','srgb','filter','address_x','address_y','mip_gen_settings','lod_group','flip_green_channel')
  if resume and k=='0':
   rel='Textures/'+p.stem+'.uasset';assert rel in known_partial and sha(partial/rel)==known_partial[rel]
   tex=lib.load_asset(dest+'/Textures/'+p.stem);assert isinstance(tex,u.Texture2D)
   assert all(tex.get_editor_property(prop)==baseline.get_editor_property(prop)for prop in props),'Prior texture sampling mismatch'
  else:
   t=u.AssetImportTask();t.filename=str(p);t.destination_path=dest+'/Textures';t.automated=True;t.save=False;t.replace_existing=False
   u.AssetToolsHelpers.get_asset_tools().import_asset_tasks([t])
   paths=list(t.imported_object_paths);assert len(paths)==1 and str(paths[0]).startswith(dest+'/Textures/')
   tex=lib.load_asset(paths[0]);assert isinstance(tex,u.Texture2D)
   for prop in props:tex.set_editor_property(prop,baseline.get_editor_property(prop))
   assert lib.save_loaded_asset(tex)
  assert bool(tex.get_editor_property('srgb'))==(role=='color')
  created[role]=tex
  rec['native_path']=str(tex.get_path_name());rec['native_sampling']={prop:str(tex.get_editor_property(prop))for prop in props}
 mic=lib.duplicate_asset(path,dest+'/Materials/'+name+'_MatteCandidate');assert isinstance(mic,u.MaterialInstanceConstant)
 P=spec['parameter_names']
 assert mlib.get_material_instance_texture_parameter_value(old,P['color'])==lib.load_asset(orig+'/Textures/'+name+'_woven')
 assert mlib.get_material_instance_texture_parameter_value(old,P['normal'])==lib.load_asset(orig+'/Textures/'+name+'_fabric_normal')
 old_strength=float(mlib.get_material_instance_scalar_parameter_value(old,P['normal_scale']))
 assert abs(old_strength-.65)<.0001,old_strength
 for role in ('color','normal'):
  setter_returns.append([name,role,bool(mlib.set_material_instance_texture_parameter_value(mic,P[role],created[role]))])
 setter_returns.append([name,'normal_scale',bool(mlib.set_material_instance_scalar_parameter_value(mic,P['normal_scale'],float(proof['candidate_normal_scale'])))])
 mlib.update_material_instance(mic)
 for role in ('color','normal'):
  assert mlib.get_material_instance_texture_parameter_value(mic,P[role])==created[role]
 assert abs(float(mlib.get_material_instance_scalar_parameter_value(mic,P['normal_scale']))-.23)<.0001
 assert lib.save_loaded_asset(mic)
 results[k]=dict(asset=str(mic.get_path_name()),original=str(old.get_path_name()),source=spec,normal_scale=.23,original_normal_scale=old_strength)
# Same physical footwear, two visual choices only. No skeletal asset duplicates.
shoe=json.loads((src/'shoe-material-candidate-proof.json').read_text())
assert shoe['source_glb_sha256']==proof['source_glb_sha256']
for variant,colorfn,colorsha,rub in [('MatteCandidate',shoe['candidate_texture'],shoe['candidate_sha256'],shoe['materials']['5']['new_linear_factor']),('WhiteCandidate',shoe['white_texture'],shoe['white_sha256'],shoe['white_linear_rubber'])]:
    records={}
    for k,name in [(4,'Boot_Suede'),(5,'Boot_Rubber')]:
        path=orig+'/Materials/'+name
        old=lib.load_asset(path);assert isinstance(old,u.MaterialInstanceConstant)
        assert slots[k].get_editor_property('material_interface')==old
        mic=lib.duplicate_asset(path,dest+'/Materials/'+name+'_'+variant);assert isinstance(mic,u.MaterialInstanceConstant)
        if k==4:
            p=src/colorfn;assert sha(p)==colorsha
            baseline=lib.load_asset(orig+'/Textures/'+shoe['materials']['4']['original_texture_path_suffix']);assert isinstance(baseline,u.Texture2D)
            assert mlib.get_material_instance_texture_parameter_value(old,'BaseColorTexture')==baseline
            t=u.AssetImportTask();t.filename=str(p);t.destination_path=dest+'/Textures';t.automated=True;t.save=False;t.replace_existing=False
            u.AssetToolsHelpers.get_asset_tools().import_asset_tasks([t])
            paths=list(t.imported_object_paths);assert len(paths)==1 and str(paths[0]).startswith(dest+'/Textures/')
            tex=lib.load_asset(paths[0]);assert isinstance(tex,u.Texture2D)
            for prop in ('compression_settings','srgb','filter','address_x','address_y','mip_gen_settings','lod_group','flip_green_channel'):
                tex.set_editor_property(prop,baseline.get_editor_property(prop))
            assert tex.get_editor_property('srgb') and lib.save_loaded_asset(tex)
            setter_returns.append([name,variant,bool(mlib.set_material_instance_texture_parameter_value(mic,'BaseColorTexture',tex))])
            mlib.update_material_instance(mic)
            assert mlib.get_material_instance_texture_parameter_value(mic,'BaseColorTexture')==tex
            record=dict(texture=str(tex.get_path_name()),sha256=colorsha)
        else:
            oldv=mlib.get_material_instance_vector_parameter_value(old,'BaseColorFactor')
            assert max(abs(a-b)for a,b in zip([oldv.r,oldv.g,oldv.b,oldv.a],shoe['materials']['5']['old_linear_factor']))<1e-5
            setter_returns.append([name,variant,bool(mlib.set_material_instance_vector_parameter_value(mic,'BaseColorFactor',u.LinearColor(*rub)))])
            mlib.update_material_instance(mic)
            newv=mlib.get_material_instance_vector_parameter_value(mic,'BaseColorFactor')
            assert max(abs(a-b)for a,b in zip([newv.r,newv.g,newv.b,newv.a],rub))<1e-5
            record=dict(linear_factor=rub)
        assert lib.save_loaded_asset(mic)
        records[str(k)]=dict(asset=str(mic.get_path_name()),original=str(old.get_path_name()),**record)
    results[variant]=records
assert oldhash=={str(p):sha(p)for p in oldfiles},'Original source packages unexpectedly changed'
assert [m.get_editor_property('material_interface')for m in mesh.get_editor_property('materials')]==[m.get_editor_property('material_interface')for m in slots]
if resume:assert all(sha(partial/rel)==expected for rel,expected in known_partial.items())
report=dict(ok=True,resumed_exact_two=resume,ue58_setter_return_values=setter_returns,source_glb_sha256=proof['source_glb_sha256'],source_mesh=str(mesh.get_path_name()),original_packages_unchanged=len(oldhash),slots=results,limitation='Private source material import only. Same-mesh native capture A/B not executed here.')
(src/'native-material-import-proof.json').write_text(json.dumps(report,indent=2),encoding='utf8')
