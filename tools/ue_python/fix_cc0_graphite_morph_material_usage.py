"""Private one-MIC fix after actual UE5.8 MorphTargets fallback warning.

No shared engine parent or original V9 asset mutation. All earlier textures,
mesh, geometry/UV/morphs, and approved helmet untouched. Run once coordinated.
"""
from pathlib import Path
import os,stat,json,hashlib
import unreal as u
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
root=Path(os.environ['RACE_DRIVER_PRIVATE_PROJECT']).resolve()
assert Path(u.Paths.project_dir()).resolve()==root and root.name=='ue' and root.parent.name=='wt-driver-redesign'
assert not (root/'Content').stat(follow_symlinks=False).st_file_attributes&stat.FILE_ATTRIBUTE_REPARSE_POINT
D=root.parent/'target/driver-redesign-20261229/official-base-human-cc0';report=D/'textile-aramid-matte-candidate'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
assert sha(D/'single-178-clothed-official-revised-v9.glb')=='6c505106016803bd5c8a074efa955703ea82213ef24bf35683671632ca5a1240'
p=root/'Content/DriverRedesign20261229/TextileProof/Materials/Graphite_Aramid_MatteCandidate.uasset'
expected='bd29edb1c932a3fe601b08a8f945a5c2827d152b3720f0037157d0e69f823a36';assert sha(p)==expected
backup=report/'Graphite_Aramid_MatteCandidate-before-morph-usage.uasset'
assert not backup.exists() and not (report/'native-morph-material-usage-proof.json').exists()
backup.write_bytes(p.read_bytes());assert sha(backup)==expected
assets=root/'Content/DriverRedesign20261229'
paths=[x for folder in ('OfficialCC0Final','OfficialCC0FinalLODProof','TextileProof')for x in (assets/folder).rglob('*')if x.is_file() and x!=p]
before={str(x):sha(x)for x in paths}
mlib=u.MaterialEditingLibrary;lib=u.EditorAssetLibrary
path='/Game/DriverRedesign20261229/TextileProof/Materials/Graphite_Aramid_MatteCandidate'
mic=lib.load_asset(path);assert isinstance(mic,u.MaterialInstanceConstant) and str(mic.get_path_name())==path+'.Graphite_Aramid_MatteCandidate'
# Verify the full reflected global material inputs that are changed by the
# earlier source-only textile A/B, plus parent/roughness/metallic.
def inputs(m):
 return dict(parent=m.get_editor_property('parent').get_path_name(),
   color=mlib.get_material_instance_texture_parameter_value(m,'BaseColorTexture').get_path_name(),
   normal=mlib.get_material_instance_texture_parameter_value(m,'NormalTexture').get_path_name(),
   scale=float(mlib.get_material_instance_scalar_parameter_value(m,'NormalScale')),
   roughness=float(mlib.get_material_instance_scalar_parameter_value(m,'RoughnessFactor')),
   metallic=float(mlib.get_material_instance_scalar_parameter_value(m,'MetallicFactor')))
old=inputs(mic)
assert old['color'].endswith('/Graphite_Aramid_MatteCandidate_color.Graphite_Aramid_MatteCandidate_color')
assert old['normal'].endswith('/Graphite_Aramid_MatteCandidate_normal.Graphite_Aramid_MatteCandidate_normal')
assert abs(old['scale']-.23)<1e-5 and abs(old['roughness']-.72)<1e-5 and abs(old['metallic'])<1e-5,old
# UE enum generated snake-case conversion of MATUSAGE_MorphTargets exact name.
usage=u.MaterialUsage.MATUSAGE_MORPH_TARGETS
initial=dict(usage=mlib.has_material_usage(mic,usage),override=mlib.has_material_usage_override(mic,usage))
assert not initial['usage'],initial
# This native wrapper updates only this MIC's base-property overrides and
# marks its own package dirty; not SetBaseMaterialUsage on global parent.
mlib.set_material_usage_override(mic,usage,True,True)
mlib.update_material_instance(mic)
final=dict(usage=mlib.has_material_usage(mic,usage),override=mlib.has_material_usage_override(mic,usage))
assert final==dict(usage=True,override=True),final
assert inputs(mic)==old
assert lib.save_loaded_asset(mic)
assert before=={str(x):sha(x)for x in paths},'Unrelated asset changed'
assert sha(backup)==expected
result=dict(ok=True,usage='MATUSAGE_MorphTargets',slot=0,source_mesh_morph_nonzero=[628,628,628],changed_asset=path,previous_sha256=expected,new_sha256=sha(p),backup=str(backup),unchanged_other_packages=len(paths),previous=initial,final=final,inputs_unchanged=old,limitation='Native game rendering/no fallback warning still pending. No shared parent changes, no other slots modified.')
(report/'native-morph-material-usage-proof.json').write_text(json.dumps(result,indent=2),encoding='utf8')
