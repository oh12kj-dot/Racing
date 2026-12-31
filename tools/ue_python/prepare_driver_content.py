"""Make a private tracked-content-only copy in the driver-redesign worktree.
By default report plan; --prepare replaces ONLY the worktree-owned Content
junction after verifying every size/hash against the canonical manifest. Does not
write through a junction or alter the shared content. No deletion of assets.
"""
import argparse,hashlib,json,os,shutil,stat
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--prepare',action='store_true');args=p.parse_args()
root=Path(__file__).resolve().parents[2]
assert root.name=='wt-driver-redesign' and root.parent.name=='build' and root.parent.parent.name=='Racing'
cont=root/'ue'/'Content';manifest=json.loads((root/'tools/ue_build/content-manifest.json').read_text(encoding='utf8'))['files']
assert len(manifest)>0
reparse=cont.lstat().st_file_attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT
if not reparse:raise SystemExit('Content is not the expected worktree junction; refusing operation')
source=cont.resolve();assert source.is_relative_to(root.parent.parent/'build'/'shared')
print(json.dumps({'source':str(source),'destination':str(cont),'files':len(manifest),'bytes':sum(v[0] for v in manifest.values()),'execute':args.prepare}))
if not args.prepare:raise SystemExit(0)
# Verify entire source before any destination creation. All relative paths must be inside canonical source.
for rel,(size,digest) in manifest.items():
    f=(source/rel).resolve();assert f.is_relative_to(source) and f.is_file()
    assert f.stat().st_size==size and hashlib.sha256(f.read_bytes()).hexdigest().lower()==digest.lower(),rel
scratch=root/'ue'/'Content_driver_private_preparing'
assert not scratch.exists()
scratch.mkdir()
for rel,(size,digest) in manifest.items():
    dest=(scratch/rel).resolve();assert dest.is_relative_to(scratch)
    dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(source/rel,dest)
    assert dest.stat().st_size==size and hashlib.sha256(dest.read_bytes()).hexdigest().lower()==digest.lower(),rel
# Remove the junction itself, never follow it. Recheck identity, then rename
# the completed private copy. Leave the staging copy on error for inspection.
assert cont.resolve()==source and cont.lstat().st_file_attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT
os.rmdir(cont);os.rename(scratch,cont)
assert not (cont.lstat().st_file_attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT)
print('Private Content prepared, all manifest bytes verified')
