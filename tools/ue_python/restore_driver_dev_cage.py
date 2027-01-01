"""Restore exact private Crest cage bytes after Development QA and before Shipping.
Run host-side only while no UE/Build process is using the worktree. Retain backup.
"""
import hashlib,json,shutil,stat
from pathlib import Path
root=Path(__file__).resolve().parents[2];assert root.name=='wt-driver-redesign' and root.parent.name=='build'
content=root/'ue'/'Content';assert not (content.stat(follow_symlinks=False).st_file_attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT)
out=root/'target'/'driver-redesign-20261229'/'dev-cage-cpu-access-backup';data=json.loads((out/'restore.json').read_text(encoding='utf8'))
expected={row['relative'] for row in data['files']}
base=(content/data['files'][0]['relative']).with_suffix('')
for ext in ('.uasset','.uexp','.ubulk'):
    q=base.with_suffix(ext)
    if q.exists() and q.relative_to(content).as_posix() not in expected:raise RuntimeError(f'Unexpected generated sidecar; inspect and retain before restore: {q}')
for row in data['files']:
    target=(content/row['relative']).resolve();backup=(out/row['backup']).resolve();assert target.is_relative_to(content) and backup.is_relative_to(out)
    assert hashlib.sha256(backup.read_bytes()).hexdigest()==row['sha256']
    shutil.copyfile(backup,target);assert hashlib.sha256(target.read_bytes()).hexdigest()==row['sha256']
print('Original private source cage exact SHA restored; no shared asset change')
