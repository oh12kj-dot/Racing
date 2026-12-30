"""Actual pose proof of neutral-construction garment, no source mutation."""
from gt3_style1_4_grounded_package import *
from road_v2_geometry import SkinModel
from road_molded_seat import clip_polygon
from road_knee_clearance import parse_pose
import re
s=Path('tools/diagnostics/gt3_style4_self_depth_area.py').read_text();exec(s[s.index('def clip_negative'):s.index('def report')])
z=np.load(p/'v20-whole-garment-diagnostic.npz');V=z['vertices'];I=z['triangles'];tag=z['tags'];M=SkinModel(V,I,z['joints'],z['weights'],m.names,m.rest_positions,m.parent_names,np.zeros(len(I),int))
def decode(P):return {n:(np.asarray(x['rotation_from_reference']),np.asarray(x['position_cm']))for n,x in P.items()}
def body_pose(log,H):
 Q,P,er=parse_pose(log,r);pr=list(map(float,re.search(r'selected_pro=([-0-9.]+),([-0-9.]+)',log).groups()));s='R'if pr[0]<=pr[1]else'L';sg=-1. if s=='R'else 1.;B=P['clavicle_'+s][0]@axis_rot([0,0,1],sg*min(pr));C=P['clavicle_'+s][1];base=r['clavicle_'+s];P['pelvis']=(np.eye(3),H+r['pelvis'])
 for n in ('spine_lower','spine_upper','chest'):P[n]=(B,C+B@(r[n]-base))
 return Q,P
def depth(t):
 tor=t[np.isin(tag,['T','Rhip','Lhip','Rleg','Lleg'])];h=TriangleHash(tor,3.);out={}
 for side in 'RL':
  arm=t[tag==side];p=h.intersection_pairs(arm);rr=[]
  for i,j in p:
   d1,a1=measure(arm[i],tor[j],1.);d2,a2=measure(tor[j],arm[i],1.);rr.append((max(d1,d2),a1+a2))
  a=np.asarray(rr);out[side]=dict(pairs=len(rr),over_point3=int(np.sum(a[:,0]>.3))if len(a)else 0,depth=float(max(a[:,0]))if len(a)else 0,area_sum=float(sum(a[:,1]))if len(a)else 0)
 return out
def edge(v,rest):
 a=v[I];b=rest[I];e=lambda x:np.linalg.norm(x-np.roll(x,1,axis=1),axis=2);o=e(b);n=e(a);R=np.divide(n,o,out=np.zeros_like(n),where=o>.3)
 return dict(vertices=len(v),max_edge_ratio=float(R.max()),edges_over4=int((R>4).sum()),max_edge_cm=float(n.max()))
def assess(label,v,hard):
 t=v[I];return dict(label=label,strain=edge(v,V),self_depth=depth(t),leg_leg=len(TriangleHash(t[np.isin(tag,['Rhip','Rleg'])],3.).intersection_pairs(t[np.isin(tag,['Lhip','Lleg'])])),hard={k:len(ch.intersection_pairs(t))for k,ch in hard.items()})
rows=[]
for name,v in [('neutral_rest',z['neutral_vertices']),('seated_rest',V)]:
 rec=assess(name,v,{});rows.append(rec);print(rec,flush=True)
ion=json.loads((p/'gt3-style4-reclined-outboard-proof.json').read_text());lo=json.loads((p/'gt3-style4-mounted-pedal-deeper-proof.json').read_text());L={}
for k in (0,1):L.update(decode(lo['records'][str(k)]['rows'][0]['pose']))
_,_,W0,A,Sc,g=read_gt3(p/'runtime-gt3-allfit-export/cockpit.allfit.4.bin');H={k:TriangleHash(g[k],5.)for k in ('body','glass','roll_cage','cabin_sill_join')};W=np.asarray(lo['W']);wl=g['wheel_neutral']-W0
for rec in ion:
 P={**decode(rec['upper_poses']),**L};h=dict(H);h['wheel']=TriangleHash(wl@axis_rot([1,0,0],rec['angles']).T+W,3.);q=assess('Ion '+str(rec['angles']),deform_skin(M,P),h);rows.append(q);print(q,flush=True)
crest=json.loads((p/'crest-v17-native-fullbody-turn-proposal.json').read_text());_,_,W0,A,Sc,g=read_gt3(p/'runtime-gt3-allfit-export/cockpit.allfit.0.bin');H={k:TriangleHash(g[k],5.)for k in ('body','glass','roll_cage','cabin_sill_join')};wl=g['wheel_neutral']-W0
for rec in crest:
 if 'pose'not in rec:continue
 P=decode(rec['pose']);q=assess('Crest '+rec['label'],deform_skin(M,P),H);rows.append(q);print(q,flush=True)
# Road exact actual captured upper/lower spine and arm transforms.
base=p/'runtime-road-approx-seven-focused-physical';_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.15.bin');parts[2]=parts[2].copy();parts[2][21317:21317+160]=np.load(p/'midengined-carpet-recessed-terminal-candidates.npz')['15'];parts[2][32053:32053+72]=np.load(p/'midengined-15-actual-lean-column.npy');H={k:TriangleHash(t,5.)for k,t in [('shell',parts[1]),('trim',parts[2]),('glass',parts[3])]};seat=np.load(p/'midengined-15-final-seat-diagnostic.npz');H.update({k:TriangleHash(seat[k],3.)for k in ('Cmesh','Bmesh','Hmesh','mounts')});wl=(parts[7]-np.array([22.,-37.,72.]))@rot_y(14.)
for frame in (1264,1266,805,806):
 log=(base/f'cockpit.txt.car-23-{frame}').read_text();Q,P=body_pose(log,np.array([-9.,-37.,38.35]));h=dict(H);h['wheel']=TriangleHash(wl@Q.T+np.array([18.,-37.,75.]),3.);q=assess('Revuelto '+str(frame),deform_skin(M,P),h);rows.append(q);print(q,flush=True)
D=p/'runtime-road-approx-eight-focused-physical';f=D/'cockpit.txt.skin-export-car-13-600';log=f.read_text();Q,P,err=parse_pose(log,r);B=P['clavicle_R'][0];C=P['clavicle_R'][1];base=r['clavicle_R'];H=(P['thigh_R'][1]+P['thigh_L'][1])/2.;P['pelvis']=(np.eye(3),H+r['pelvis'])
for n in ('spine_lower','spine_upper','chest'):P[n]=(B,C+B@(r[n]-base))
q=assess('Cayman actual600',deform_skin(M,P),{});rows.append(q);print(q,flush=True)
(p/'v20-whole-garment-actual-pose-proof.json').write_text(json.dumps(rows,indent=2))

