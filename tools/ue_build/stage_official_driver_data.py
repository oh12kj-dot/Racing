"""Stage exact private driver data into project Content for an opt-in packaged beta.
Never copy unrelated run outputs or change generated source assets. Manifest SHA
checks are deterministic; inputs remain in original task-local locations.
"""
from pathlib import Path
import hashlib,json,shutil
root=Path(__file__).resolve().parents[2];target=root/'target';dest=root/'ue'/'Content'/'OfficialDriverData'
base=Path('driver-redesign-20261229');a=base/'official-base-human-cc0';b=base/'hand-posing-axis-corrected'/'real-grip-reference'
files=[a/'formula-raised-neutral-parametric-parts-closure-rail-terminal.fc0r',a/'real-f1-wheel-reference'/'photo-metrology-wheel-private-matte.fwv',
 a/'cc0-crest-native-diagnostic-replay.json',a/'cc0-crest-connected-hand-replay.json',a/'gt3-connected-hand-style-profiles.json',b/'approved-grip-native-replay-full-range.json',
 b/'rb-approved-grip-preview.json',b/'rb-lining-preview.fcl',b/'mcl-approved-grip-preview.json',b/'mcl-lining-preview.fcl']
for t in (1,4,5,6,7,8,9):
 for suf in ('-extended-pose.json','-extended-lining.fcl','-extended-roots.fcr'):files.append(b/(f'team{t:02d}'+suf))
for t in range(11):files.append(b/f'team{t:02d}-native-witness.fco')
files.extend([b/'team05-shipping-roots.fcr',b/'team05-shipping-native-witness.fco'])
for t in range(11):
 for suf in ('-extended-pose.json','-extended-lining.fcl','-roots.fcr','-native-witness.fco'):files.append(b/(f'team{t:02d}-full'+suf))
files.extend([b/'team05-full-shipping-roots.fcr',b/'team05-full-shipping-native-witness.fco'])
def hashfile(p):return hashlib.sha256(p.read_bytes()).hexdigest()
for f in files:
 assert (target/f).is_file(),f
manifest=[]
for f in files:
 src=target/f;dst=dest/f;dst.parent.mkdir(parents=True,exist_ok=True);sha=hashfile(src)
 if not dst.exists() or hashfile(dst)!=sha:shutil.copyfile(src,dst)
 assert hashfile(dst)==sha
 manifest.append({'relative':f.as_posix(),'bytes':dst.stat().st_size,'sha256':sha})
(dest/'manifest.json').write_text(json.dumps({'scope':'opt-in official adult runtime beta, not production acceptance','files':manifest},indent=2),encoding='utf8')
print('staged',len(manifest),'files',sum(m['bytes'] for m in manifest),'bytes')