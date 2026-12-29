"""Development QA only: enable cage CPU readback in the private driver Content.
Must restore these exact recorded original bytes before any Shipping cook.
No shared/canonical asset or old prototype is accessed or modified.
"""
import hashlib,json,os,stat,shutil
from pathlib import Path
import unreal as u
root=Path(os.environ['RACE_DRIVER_PRIVATE_PROJECT']).resolve();content=root/'Content'
assert root==Path(u.Paths.project_dir()).resolve() and root.parent.name=='wt-driver-redesign'
assert not (content.stat(follow_symlinks=False).st_file_attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT)
assert os.environ.get('RACE_DRIVER_DEV_QA')=='1', 'explicit Development QA only'
out=root.parent/'target'/'driver-redesign-20261229'/'dev-cage-cpu-access-backup'
assert not out.exists(), 'restore existing QA backup first'
paths=u.EditorAssetLibrary.list_assets('/Game',recursive=True,include_folder=False)
assets=[]
for path in paths:
    if 'gt_grid_crest' in str(path).lower() and str(path).rsplit('/',1)[-1].split('.')[-1].lower()=='roll_cage':
        item=u.EditorAssetLibrary.load_asset(path)
        if isinstance(item,u.StaticMesh):assets.append(item)
assert len(assets)==1,[x.get_path_name() for x in assets]
cage=assets[0];package=str(cage.get_path_name()).split('.')[0]
assert package.startswith('/Game/')
asset_base=content/package[len('/Game/'):];original=asset_base.with_suffix('.uasset').resolve()
assert original.is_relative_to(content) and original.exists()
manifest=json.loads((root.parent/'tools/ue_build/content-manifest.json').read_text(encoding='utf8'))['files']
records=[];out.mkdir(parents=True)
for ext in ('.uasset','.uexp','.ubulk'):
    p=asset_base.with_suffix(ext).resolve()
    if not p.exists():continue
    r=p.relative_to(content).as_posix();assert r in manifest
    sha=hashlib.sha256(p.read_bytes()).hexdigest();assert sha.lower()==manifest[r][1].lower()
    dest=out/p.name;shutil.copyfile(p,dest);assert hashlib.sha256(dest.read_bytes()).hexdigest()==sha
    records.append({'relative':r,'backup':dest.name,'sha256':sha})
(out/'restore.json').write_text(json.dumps({'purpose':'Development QA only; restore before Shipping cook','files':records},indent=2),encoding='utf8')
cage.set_editor_property('allow_cpu_access',True);assert u.EditorAssetLibrary.save_loaded_asset(cage)
print('Development QA only cage CPU access enabled; restore before Shipping')
