"""Evidence check for the narrow local release. NO UE/build/install on any path."""
from pathlib import Path
from argparse import ArgumentParser
import subprocess,hashlib,json,shutil
h=Path(__file__).resolve().parent;w=h.parent/'combined-narrow-0e';base='0e34794d'; candidate='8f0999e7'; gmref='8974ac86';euro='1c241ea2'
def git(*args):return subprocess.check_output(['git','-C',str(w),*args],text=True).strip()
def chk(x,s):
 if not x: raise SystemExit(s)
def sha(f):
 with f.open('rb') as t:return hashlib.file_digest(t,'sha256').hexdigest()
a=ArgumentParser();a.add_argument('--archive',type=Path);a.add_argument('--keep-pa',action='store_true');v=a.parse_args()
chk(git('rev-parse','HEAD')==git('rev-parse',candidate) and not git('status','--porcelain'),'dirty or moved source')
prefix='ue/Source/RaceSpectator/'
eu=['RoadDb11AmrBinnacle.h','RoadDb11AmrSteering.h','RoadDb11Door.h','RoadDb11Glasshouse.h','RoadDb11Mc20Assembly.h','RoadDb11Mc20Cabin.h','RoadDb11Mc20Skin.h']
gm=['RoadCamaroLampPress.inl','RoadGmArt.h']
paths=git('diff','--name-only',base,'HEAD').splitlines();runtime=[p for p in paths if not p.startswith(('docs/','tools/audit_','tools/qa_euro_native/'))]
chk(set(runtime)==set(prefix+n for n in gm+eu),'unexpected runtime input')
for n in gm+eu:
 p=prefix+n
 ref=gmref if n in gm else euro
 chk(git('rev-parse',ref+':'+p)==git('rev-parse','HEAD:'+p),'evidence mismatch '+n)
 if n not in ('RoadDb11Mc20Cabin.h',):
  chk(git('rev-parse',gmref+':'+p)==git('rev-parse','HEAD:'+p),'combined native capture mismatch '+n)
# Cabin hunk strictly excluded unqualified MC-only steering; DB path still returns same called function.
p=prefix+'RoadDb11Mc20Cabin.h'
base_txt=git('show',base+':'+p);cur=git('show','HEAD:'+p);old=git('show',gmref+':'+p)
before='inline FMesh EuroSteering(bool Mc)';after='inline FMesh EuroReadout'
cblock=cur.split(before)[1].split(after)[0];bblock=base_txt.split(before)[1].split(after)[0]
chk('if(!Mc) return EuroRoad::DbAmrSteering();' in cblock and 'EuroRoad::DbAmrSteering()' in old.split(before)[1].split(after)[0],'dispatch mismatch')
mcbranch=bblock
for a0,b0 in [('const double R=Mc?15.65:16.25','constexpr double R=15.65'),('(Mc?.50:.82)','.50'),('Mc?EuroRoad::Soft:Hide','EuroRoad::Soft'),('Mc?6.61:4.98','6.61'),('Mc?1.52:2.30','1.52'),('Mc?6.05:7.4','6.05'),('Mc?5.78:7.11','5.78'),('Mc?Ruby:EuroRoad::Under','Ruby')]:
 chk(a0 in mcbranch,'old branch changed: '+a0);mcbranch=mcbranch.replace(a0,b0)
chk(cblock.split('FMesh M;')[1].split()==mcbranch.split('FMesh M;')[1].split(),'MC installed steering unexpectedly touched')
edges=git('diff','--unified=0',gmref,'HEAD','--',p);chk(edges.count('\n@@')==2,'unreviewed historical cabin hunk')
audiojson=h/'audio-0e34794d.json';chk(sha(audiojson)=='d946eb442066a29bcda79ae187f9fc295a567aa3cb2ffbbe303ef2091f3ad041','audio lock manifest changed')
files=json.loads(audiojson.read_text());chk(len(files)==3007,'audio count')
oldarc=Path(json.loads((Path.home()/'racing-weather-damage-native-0e34794d/archive-verification.json').read_text(encoding='utf-8-sig'))['archive'])
oa=oldarc/'RaceSpectator/SimAssets/Audio'
print('exact',candidate,': 8 identical mixed native blobs; MC-only steering retained, DB dispatch/mesh identical. 0 extra runtime files. Baseline 3007 audio names/hashes frozen.')
if v.archive is not None:
 f=v.archive.resolve(); chk(f.parent.parent==(w/'target/app1').resolve() and f.parent.name.startswith('package_Shipping_') and f.name=='Windows','isolated package only')
 chk((f/'SOURCE_COMMIT.txt').read_text(encoding='utf-8-sig').strip()==git('rev-parse',candidate),'archive not candidate')
 chk(sha(f/'RaceSpectator/Binaries/Win64/sim_ffi.dll')=='6b5cdaa59eaf6fc435cce2adcb057cfe153679cbbde6f24c1b693db7de7c1755','wrong weather/simulation DLL')
 n=f/'RaceSpectator/SimAssets/Audio'; seen={p.name for p in n.iterdir() if p.is_file()}; chk(seen==set(files),'audio inventory missing or extra')
 bad=[key for key in files if sha(n/key)!=files[key]]
 chk(not set(bad)-{'green.wav','finish.wav'},'non-PA audio changed '+str(bad))
 if v.keep_pa:
  for key in bad:
   chk(sha(oa/key)==files[key],'prior PA hash mismatch');shutil.copyfile(oa/key,n/key);chk(sha(n/key)==files[key],'PA restore failed')
 else:chk(not bad,'PA mismatch; explicit --keep-pa restores only the original hash-pinned two PA cues')
 print('verified ALL 3007 audio paths and hashes, unchanged weather FFI, isolated stamping; retained prior PA when needed:',bad)
else:chk(not v.keep_pa,'no archive')
