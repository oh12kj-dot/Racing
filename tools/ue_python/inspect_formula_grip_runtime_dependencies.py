"""Read-only package closure of the approved F1 driver LOD candidate, private project only.
No migration/cook or content-manifest changes. Reports dependencies and runtime binary inputs.
"""
import unreal as u
from pathlib import Path
import os,json,hashlib,stat
root=Path(os.environ['RACE_DRIVER_PRIVATE_PROJECT']).resolve();out=Path(os.environ['RACE_DRIVER_DEPENDENCY_REPORT']).resolve()
assert Path(u.Paths.project_dir()).resolve()==root and root.parent.name=='wt-driver-redesign'
assert out.is_relative_to(root.parent/'target') and not out.exists()
assert not (root/'Content').stat(follow_symlinks=False).st_file_attributes&stat.FILE_ATTRIBUTE_REPARSE_POINT
mesh='/Game/DriverRedesign20261229/OfficialCC0FormulaGripV2LODProof/DriverAdultOfficialLODProof';reg=u.AssetRegistryHelpers.get_asset_registry()
opt=u.AssetRegistryDependencyOptions();opt.set_editor_property('include_hard_package_references',True);opt.set_editor_property('include_soft_package_references',True);opt.set_editor_property('include_searchable_names',False);opt.set_editor_property('include_soft_management_references',False);opt.set_editor_property('include_hard_management_references',False)
pending=[mesh];seen=set();rows=[];engine=set();other=set();missing=[];edges=[]
hard_opt=u.AssetRegistryDependencyOptions();hard_opt.set_editor_property("include_hard_package_references",True);hard_opt.set_editor_property("include_soft_package_references",False);hard_opt.set_editor_property("include_searchable_names",False);hard_opt.set_editor_property("include_soft_management_references",False);hard_opt.set_editor_property("include_hard_management_references",False)
while pending:
 pkg=pending.pop()
 if pkg in seen:continue
 seen.add(pkg);assert len(seen)<400,'unexpected dependency expansion'
 if pkg.startswith('/Game/'):
  f=root/'Content'/(pkg[len('/Game/'):] + '.uasset')
  if not f.is_file():missing.append(pkg);continue
  files=[f]+[v for ext in ('.uexp','.ubulk') if (v:=f.with_suffix(ext)).is_file()]
  rows.append({'package':pkg,'files':[{'relative':str(v.relative_to(root/'Content')).replace('\\','/'),'bytes':v.stat().st_size,'sha256':hashlib.sha256(v.read_bytes()).hexdigest()} for v in files]})
  deps={str(x) for x in (reg.get_dependencies(u.Name(pkg),opt) or [])};hard={str(x) for x in (reg.get_dependencies(u.Name(pkg),hard_opt) or [])}
  edges.extend({"parent":pkg,"dependency":x,"hard":x in hard} for x in sorted(deps))
  pending.extend(deps)
 elif pkg.startswith(('/Engine/','/Script/')):engine.add(pkg)
 else:other.add(pkg)
base=root.parent/'target/driver-redesign-20261229';payloads=[base/'hand-posing-axis-corrected/real-grip-reference/approved-grip-native-replay-full-range.json',base/'official-base-human-cc0/formula-raised-neutral-parametric-parts-closure-rail-terminal.fc0r',base/'official-base-human-cc0/real-f1-wheel-reference/photo-metrology-wheel-private-matte.fwv'];payload=[{'file':str(v.relative_to(root.parent/'target')).replace('\\','/'),'bytes':v.stat().st_size,'sha256':hashlib.sha256(v.read_bytes()).hexdigest()} for v in payloads]
missing_edges=[e for e in edges if e['dependency'] in missing];missing_hard=[e for e in missing_edges if e['hard']]
report={'ok':not missing_hard,'scope':'read-only candidate package dependency closure; no asset changes or runtime/cook proof. Engine/plugin dependencies not copied. FHR/head motion and all-car integration remain outstanding.','root_package':mesh,'game_packages':sorted(rows,key=lambda x:x['package']),'engine_or_script':sorted(engine),'outside_game_engine':sorted(other),'missing_game_packages':missing,'missing_edges':missing_edges,'missing_hard':missing_hard,'runtime_private_inputs':payload,'total_game_bytes':sum(f['bytes'] for r in rows for f in r['files']),'total_runtime_bytes':sum(v['bytes'] for v in payload)}
out.write_text(json.dumps(report,indent=2),encoding='utf8');print('F1 candidate closure',len(rows),'packages',report['total_game_bytes'],'bytes',len(missing),'missing',len(other),'other namespaces',report['total_runtime_bytes'],'runtime bytes')
assert not missing_hard
