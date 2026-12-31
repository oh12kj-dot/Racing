"""V18 source-loft feasibility: actual torso and separate sleeve skin before
local patch transplant. No V17 fused topology, no authoring dimensions change."""
from gt3_style1_4_grounded_package import *
from road_v2_geometry import SkinModel
from pathlib import Path
# Reconstruct exact source primitive using the prior source-lineage script.
src=Path('tools/diagnostics/gt3_v18_loft_lineage.py').read_text()
exec(src[src.index('B=lambda'):src.index('# Local exact finite source-face distance')])
def smooth(x):
 x=np.clip(x,0.,1.);return x*x*(3.-2.*x)
def segdist(p,a,b):
 t=np.clip(np.dot(p-a,b-a)/np.dot(b-a,b-a),0,1);return np.linalg.norm(p-(a+(b-a)*t))
def mesh(s,T):
 v,ix=np.unique(np.round(T.reshape(-1,3),8),axis=0,return_inverse=True);F=ix.reshape(-1,3)
 J=[];WT=[]
 for p0 in v:
  ww=np.zeros(len(m.names))
  if s in 'RL':
   a,b,c=[r[x+'_'+s]for x in ('upperarm','forearm','hand')];d1=segdist(p0,a,b);d2=segdist(p0,b,c);u=smooth(.5+(d1-d2)/7.);tt=np.dot(p0-a,unit(b-a));cl=1.-smooth(tt/8.0)
   ww[m.names.index('clavicle_'+s)]=cl;ww[m.names.index('upperarm_'+s)]=(1.-cl)*(1.-u);ww[m.names.index('forearm_'+s)]=(1.-cl)*u
  else:
   names0=['pelvis','spine_lower','spine_upper','chest'];axis=unit(r['neck']-r['pelvis']);u=np.dot(p0-r['pelvis'],axis);ss=np.array([np.dot(r[n]-r['pelvis'],axis)for n in names0]);k=np.clip(np.searchsorted(ss,u)-1,0,len(ss)-2);f=smooth((u-ss[k])/(ss[k+1]-ss[k]));ww[m.names.index(names0[k])]=1.-f;ww[m.names.index(names0[k+1])]=f
  j=np.argsort(ww)[-4:][::-1];w=ww[j];w/=w.sum();J.append(j);WT.append(w)
 return SkinModel(v,F,np.asarray(J),np.asarray(WT),m.names,m.rest_positions,m.parent_names,np.zeros(len(F),int))
models={k:mesh(k,v)for k,v in shells.items()}
q=json.loads((p/'gt3-style4-mounted-pedal-deeper-proof.json').read_text());U=json.loads((p/'gt3-style4-reclined-outboard-proof.json').read_text());L={}
for k in (0,1):L.update({n:(np.asarray(x['rotation_from_reference']),np.asarray(x['position_cm']))for n,x in q['records'][str(k)]['rows'][0]['pose'].items()})
_,_,W0,A,Sc,g=read_gt3(p/'runtime-gt3-allfit-export/cockpit.allfit.4.bin');hard={k:TriangleHash(g[k],5.)for k in ('body','glass','roll_cage','cabin_sill_join')};W=np.asarray(q['W']);wl=g['wheel_neutral']-W0
rows=[]
for rec in U:
 P={n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in rec['upper_poses'].items()};ps={**P,**L};ts={k:deform_skin(mm,ps)[mm.triangles]for k,mm in models.items()};wh=TriangleHash(wl@axis_rot([1,0,0],rec['angles']).T+W,3.);hh=TriangleHash(ts['T'],3.);o={}
 for s in 'RL':
  mm=models[s];a0=r['upperarm_'+s];b0=r['forearm_'+s];ax=unit(b0-a0);# shoulder overlap is intentional only proximal 8cm.
  f0=(mm.vertices[mm.triangles]-a0)@ax;band=np.any(f0>8.,axis=1);tt=ts[s][band];pair=hh.intersection_pairs(tt);o[s]=dict(full_shoulder_and_body=len(hh.intersection_pairs(ts[s])),true_distal_torso=len(pair),hard={k:len(ch.intersection_pairs(tt))for k,ch in hard.items()},wheel=len(wh.intersection_pairs(tt)),bounds=[tt[np.unique(pair[:,0])].min((0,1)).tolist(),tt[np.unique(pair[:,0])].max((0,1)).tolist()]if len(pair)else[])
 rows.append(dict(angle=rec['angles'],sleeves=o));print(rows[-1],flush=True)
(p/'gt3-v18-source-loft-feasibility.json').write_text(json.dumps(rows,indent=2));np.savez_compressed(p/'gt3-v18-source-loft-geometry.npz',**{k+'_'+a:getattr(mm,a)for k,mm in models.items()for a in ('vertices','triangles','joints','weights')})
