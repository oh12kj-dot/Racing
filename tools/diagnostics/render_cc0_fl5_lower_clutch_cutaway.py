"""FL5 V9 lower-only, four existing source samples. Not a UE screenshot or a new sim run."""
from pathlib import Path
import hashlib,json,re,numpy as np
from PIL import Image,ImageDraw,ImageFont
p=Path('target/driver-redesign-20261229/official-base-human-cc0')
asset=p/'single-178-clothed-official-revised-v9.npz'
poses=p/'cc0-road-civic-lower-causal-clutch-recorded-source-poses.npz'
proof=p/'cc0-road-civic-lower-causal-clutch-recorded-source-proof.json'
control=Path('ue/Source/RaceSpectator/RoadCivicApproxControls.inl')
z=np.load(asset); s=np.load(poses); data=json.loads(proof.read_text()); code=control.read_text()
f=z['triangles']; lower=(z['weights']*(z['joints']>=44)).sum(1)
keep=lower[f].mean(1)>.65; f=f[keep]; m=z['materials'][keep]
assert len(f)==11499
def values(name):
    text=re.search(r'\b'+name+r'\[\]=\{(.*?)\};',code,re.S).group(1)
    return np.array([[float(k) for k in a] for a in re.findall(r'FVector\(([-\d.]+),([-\d.]+),([-\d.]+)\)',text)]).reshape(-1,3,3)
def pivot(k):return np.array([float(r) for r in re.search(r'CivicApproxPedal'+str(k)+r'Pivot=FVector\(([-\d.]+),([-\d.]+),([-\d.]+)\)',code).groups()])
def angle(k):return float(re.search(r'CivicApproxPedal'+str(k)+r'Travel=([-\d.]+);',code).group(1))
ped=[values('CivicApproxPedal'+str(i)+'Triangles') for i in range(3)]
mount=[values('CivicApproxMount'+str(i)+'Triangles') for i in range(3)]
def unit(x):return np.asarray(x)/np.linalg.norm(x)
def turn(v,c,deg):
    q=np.deg2rad(deg); C,S=np.cos(q),np.sin(q); R=np.array([[C,0,S],[0,1,0],[-S,0,C]])
    return (v-c)@R.T+c
font=lambda n,b=False:ImageFont.truetype('C:/Windows/Fonts/arial'+('bd' if b else '')+'.ttf',n)
ss=[x for x in data['samples'] if x['label'].startswith('recorded-')]; assert len(ss)==4
colors=np.array([[72,78,89],[226,225,217],[91,94,102],[104,116,123],[63,74,85],[73,75,80]],float)
def render(q):
    pressures=[q.get('clutch_pressure_est',0),q['brake_input'],q['gas_input']]
    # Crop to lower skin and native authored actual controls; trim omitted as cutaway to reveal motion.
    geom=[s[q['label']][f]]
    mat=[np.choose(m==4,[np.where(m==5,2,0),1])]
    # material 4/5 flat color visualization, not photometric UE shading
    for i in range(3):
        geom.extend([turn(ped[i],pivot(i),angle(i)*pressures[i]),mount[i]])
        mat.extend([np.full(len(ped[i]),3 if i<2 else 4),np.full(len(mount[i]),5)])
    a=np.concatenate(geom); mat=np.concatenate(mat)
    eye=unit([-0.22,-0.62,0.76]); right=unit(np.cross([0.,0.,1.],eye)); up=unit(np.cross(eye,right))
    view=np.stack([right,up,eye],axis=1); vv=(a-[59,37,42])@view
    W,H=850,510; k=8.4; pix=vv[...,:2]*[k,-k]+[W/2,H/2+7]
    normal=np.cross(a[:,1]-a[:,0],a[:,2]-a[:,0]);normal/=np.maximum(np.linalg.norm(normal,axis=1)[:,None],1e-10)
    diffuse=.50+.43*np.abs(normal@unit([-0.4,-0.4,1]))
    color=np.uint8(np.clip(colors[mat]*diffuse[:,None],0,255))
    img=Image.new('RGB',(W,H),'#e8edf2'); d=ImageDraw.Draw(img)
    # painter order exactly follows projected triangle centers. Cutaway source model, flat lighting.
    for j in np.argsort(vv[:,:,2].mean(1)):
        d.polygon([tuple(t) for t in pix[j]],fill=tuple(color[j]))
    return img
images=[]
for q in ss:
    img=render(q)
    panel=Image.new('RGB',(850,586),'#ffffff');panel.paste(img,(0,44))
    d=ImageDraw.Draw(panel)
    label={0:'00  Rest',417:'01  Clutch approach',418:'02  Clutch starts pressing',428:'03  Clutch fully pressed'}[q['frame']]
    d.text((16,7),f'{label}   |   recorded frame {q["frame"]}',font=font(24,True),fill='#172235')
    d.text((16,559),f'Clutch estimated {q["clutch_pressure_est"]*100:.1f}%   |   Actual accelerator {q["gas_input"]*100:.1f}%   |   Actual brake {q["brake_input"]*100:.1f}%',font=font(18),fill='#172235')
    path=p/f'fl5-current-adult-clutch-cutaway-{q["frame"]}.png';panel.save(path)
    images.append((panel,path))
out=Image.new('RGB',(1740,1300),'#e1e6ec');d=ImageDraw.Draw(out)
d.text((20,12),'Honda Civic FL5 | Current single-adult model: manual clutch foot movement',font=font(31,True),fill='#172235')
d.text((20,50),'Actual source mesh + native authored pedals. Recorded gear event; clutch pressure is estimated. Cutaway visualization, not UE capture.',font=font(19),fill='#526377')
for i,(img,path) in enumerate(images):out.paste(img,(10+i%2*870,88+i//2*594))
d.text((20,1279),'Source samples only; no interpolation or return-cycle claim. Upper body and hands omitted; whole-driver motion not yet approved.',font=font(17),fill='#526377')
dest=p/'fl5-current-adult-clutch-cutaway-four-samples.png';out.save(dest)
sha=lambda x:hashlib.sha256(x.read_bytes()).hexdigest()
manifest={'scope':'CPU flat-material actual V9 posed lower mesh and native authored exact pedal/mount triangles only; existing source frames and pressure assignments, no synthetic intermediate, no UE render or whole driver fit; trim omitted for visibility. Original material image not claimed.','inputs':{str(x):sha(x) for x in (asset,poses,proof,control)},'frames':[q['frame'] for q in ss],'triangles':len(f),'outputs':{str(x):sha(x) for _,x in images}|{str(dest):sha(dest)}}
(p/'fl5-current-adult-clutch-cutaway-manifest.json').write_text(json.dumps(manifest,indent=2)); print(json.dumps(manifest,indent=2))
