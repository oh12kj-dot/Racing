from pathlib import Path
import hashlib,json,shutil,sys
base=Path.home()/'racing-weather-damage-8e5a1e0e/ue/Content';h=Path(__file__).resolve().parent
target=h.parent/'combined-narrow-0e/ue/Content'
def sha(f):
 with f.open('rb') as s:return hashlib.file_digest(s,'sha256').hexdigest()
mf=h/'weather-cook-source.json';assert sha(mf)=='aa8d275349642803bc29460b12dd0b9a9508dc0b4dde0b49ed3d83bc803b4c0f';records=json.loads(mf.read_text())
def ck(path):assert {p.relative_to(path).as_posix():sha(p) for p in path.rglob('*') if p.is_file()}==records,path
ck(base)
if sys.argv[1:]==['--copy-isolated']:
 if not target.exists():shutil.copytree(base,target)
 ck(target)
print('Weather-source UE Content hash lock: 1217/1217'+(' copied and rechecked' if len(sys.argv)>1 else ' baseline only'))
