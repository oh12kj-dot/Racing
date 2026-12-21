
from pathlib import Path
import argparse,hashlib,json,shutil,wave
p=argparse.ArgumentParser();p.add_argument('--source',type=Path,required=True);p.add_argument('--live',type=Path,required=True);p.add_argument('--archive',type=Path,required=True);p.add_argument('--prior-receipt',type=Path,required=True);p.add_argument('--receipt',type=Path,required=True);a=p.parse_args()
src=a.source.resolve(strict=True);live=a.live.resolve(strict=True);out=a.archive.resolve(strict=True)
old='2d715a50f0816558820f61507d07fe6cb3e7929a';cur='047a11c3dee101ebbe0ade5b252c089e049a2171';new='c3179bed51d7520a2dff54037f3ac58fd325bbc2'
marker=lambda d:(d/'SOURCE_COMMIT.txt').read_text().strip()
assert marker(src)==marker(out)==old and marker(live)==cur
sha=lambda p:hashlib.file_digest(p.open('rb'),'sha256').hexdigest()
def inventory(root):return {x.relative_to(root).as_posix():x for x in root.rglob('*') if x.is_file()}
q=json.loads(a.prior_receipt.read_text(encoding='utf-8-sig'));assert q['candidate']==old and Path(q['archive']).resolve()==src
for e in q['files']:
    f=src/e['file']; assert f.stat().st_size==e['bytes'] and sha(f)==e['sha256']
audio='RaceSpectator/SimAssets/Audio'; manifest='speech-manifest.json'; ireland='castnum-nirl-f.wav'
excluded={'calloutsur-13-f.wav','voice-123-v3-m1.wav'}
base,prior,out_audio=[x/audio for x in (src,live,out)]
av,bv,cv=map(inventory,(base,prior,out_audio));assert av.keys()==bv.keys()==cv.keys() and len(av)==3007
base_hash={n:sha(av[n]) for n in av};live_hash={n:sha(bv[n]) for n in bv}
assert {n for n in av if base_hash[n]!=live_hash[n]}==excluded|{manifest,ireland}
def readrows(path):
    raw=path.read_bytes(); text=raw.decode('utf-8-sig'); d=json.JSONDecoder()
    i=text.index('[')+1; rows={}
    while True:
        while text[i] in ', \r\n\t':i+=1
        if text[i]==']':break
        val,j=d.raw_decode(text,i); assert val['file'] not in rows; rows[val['file']]=(val,i,j); i=j
    return raw,text,rows
ur,ut,u=readrows(av[manifest]);vr,vt,v=readrows(bv[manifest]);assert len(u)==len(v)==3000 and u.keys()==v.keys()
assert {n for n in u if u[n][0]!=v[n][0]}==excluded|{ireland}
assert u[ireland][0]['lines'][0]['text']==v[ireland][0]['lines'][0]['text']=='Ireland.'
assert u[ireland][0]['lines'][0]['ja']==v[ireland][0]['lines'][0]['ja']
assert u[ireland][0]['cast_slot']==v[ireland][0]['cast_slot'] and v[ireland][0]['female']
assert 'castnum-nirl.wav' in u and 'castnum-nirl.wav' in av
r=v[ireland][0]
with wave.open(str(bv[ireland]),'rb') as wav:
    assert wav.getframerate()==r['rate']==48000 and wav.getnframes()==r['frames'] and wav.getnchannels()==1 and wav.getsampwidth()==2
assert r['frames']>0 and r['lines'][-1]['end']==r['frames']
(_,u0,u1),(_,v0,v1)=u[ireland],v[ireland]
patched=ut[:u0]+vt[v0:v1]+ut[u1:]; bom=b'\xef\xbb\xbf' if ur.startswith(b'\xef\xbb\xbf') else b''
cv[manifest].write_bytes(bom+patched.encode('utf-8'))
shutil.copy2(bv[ireland],cv[ireland])
_,_,result=readrows(cv[manifest]); assert {n for n in u if u[n][0]!=result[n][0]}=={ireland} and result[ireland][0]==r
assert marker(live)==cur
si,oi=map(inventory,(src,out));assert si.keys()==oi.keys()
excluded_paths={f'{audio}/{manifest}',f'{audio}/{ireland}','SOURCE_COMMIT.txt'}
physical={}
for n in sorted(si):
    if n in excluded_paths: continue
    assert si[n].stat().st_size==oi[n].stat().st_size
    xs,ys=sha(si[n]),sha(oi[n]);assert xs==ys,n
    physical[n]=ys
assert sha(cv[ireland])==live_hash[ireland]
(out/'SOURCE_COMMIT.txt').write_bytes((new+'\r\n').encode('ascii'))
select=[e['file'] for e in q['files']]
receipt={'candidate':new,'archive':str(out),'baseline':cur,'native_from':old,'audio_files_exact':3007,'unaffected_audio_files_byte_identical':3005,
'qualified_archive_receipt':str(a.prior_receipt),'audio_changed':[ireland,manifest],
'approved_Ireland_wav_SHA256':sha(cv[ireland]),'speech_manifest_SHA256':sha(cv[manifest]),
'excluded_live_untracked_audio':sorted(excluded),'audio_source':cur,'notice':'Recomposed archive, not a fresh UAT build. Native, FFI, cooked assets and unaffected files equal qualified 2d715a50.',
'whole_unchanged_files_sha256':physical,
'files':[{'file':n,'bytes':(out/n).stat().st_size,'sha256':sha(out/n)} for n in select]}
a.receipt.write_text(json.dumps(receipt,indent=2)+'\n',encoding='utf8')
print(f'RECOMPOSED {new}, 1 Ireland WAV + its manifest row, {len(physical)} borrowed files compared byte-for-byte')

