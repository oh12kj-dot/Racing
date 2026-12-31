"""One anatomy-capsule ranked arm-plane choice against V19 actual skin.
No pose offsets or control relocation; exact hand/wrist targets and ROM."""
from gt3_style1_4_grounded_package import *
from road_v2_geometry import SkinModel
from road_molded_seat import clip_polygon
from road_knee_clearance import parse_pose
import re
src=Path('tools/diagnostics/gt3_style4_self_depth_area.py').read_text();exec(src[src.index('def clip_negative'):src.index('def report')])
z=np.load(p/'gt3-v19-transplant-garment-candidate.npz');M=SkinModel(z['vertices'],z['triangles'],z['joints'],z['weights'],m.names,m.rest_positions,m.parent_names,np.zeros(len(z['triangles']),int));tag=z['tags']
def decode(P):return {n:(np.asarray(x['rotation_from_reference']),np.asarray(x['position_cm']))for n,x in P.items()}
def body_pose(log,H):
 Q,P,er=parse_pose(log,r);pr=list(map(float,re.search(r'selected_pro=([-0-9.]+),([-0-9.]+)',log).groups()));s='R'if pr[0]<=pr[1]else'L';sg=-1. if s=='R'else 1.;B=P['clavicle_'+s][0]@axis_rot([0,0,1],sg*min(pr));C=P['clavicle_'+s][1];base=r['clavicle_'+s];P['pelvis']=(np.eye(3),H+r['pelvis'])
 for n in ('spine_lower','spine_upper','chest'):P[n]=(B,C+B@(r[n]-base))
 return Q,P
ax0=unit(r['neck']-r['pelvis']);length=np.linalg.norm(r['neck']-r['pelvis']);Y0=np.array([0.,1.,0.]);X0=np.cross(ax0,Y0);rows=[(-.155,5,4.2),(-.133,10.1,7.7),(-.103,13.3,10.8),(-.07,15.7,12.8),(0,17.4,13.9),(.12,16.9,12.8),(.25,15.3,11.2),(.34,15.1,11.2),(.44,15.8,12.3),(.56,16.9,13.3),(.68,17.8,13.5),(.80,18.4,12.3),(.89,19,11),(.96,18.2,10.1),(1.015,15.5,8.8),(1.065,12.4,7.7),(1.105,8.6,6.3),(1.14,6,5.2)]
R=np.array(rows)
def capsule_clear(S,E,W,h,B):
 # Physical elliptical torso at every axial level, original source radii;
 # first 10cm upper attachment excluded, distal sleeve radius source.
 p=[];rs=[]
 for t in np.linspace(.30,1,12):p.append(S+t*(E-S));rs.append(np.interp(t,[.3,.62,.88,1.],[5.6,5.,4.8,4.2]))
 for t in np.linspace(0.,1.,12):p.append(E+t*(W-E));rs.append(np.interp(t,[0.,.1,.6,1.],[4.2,4.5,3.9,2.9]))
 P=(np.asarray(p)-h)@B;tt=P@ax0/length;rad=P-(tt*length)[:,None]*ax0;dist=np.linalg.norm(rad,axis=1);uy=(rad@Y0)/np.maximum(dist,1e-8);uz=(rad@X0)/np.maximum(dist,1e-8);ry=np.interp(tt,R[:,0],R[:,1]);rz=np.interp(tt,R[:,0],R[:,2]);radius=1./np.sqrt((uy/ry)**2+(uz/rz)**2+1e-12);valid=(tt>=R[0,0])&(tt<=R[-1,0]);c=dist-radius-np.array(rs);return float(min(c[valid]))if valid.any()else 999.
def classify(t):
 tor=t[np.isin(tag,['T','lower','stitch'])];h=TriangleHash(tor,3.);out={}
 for side in 'RL':
  arm=t[tag==side];p=h.intersection_pairs(arm);rr=[]
  for i,j in p:
   a1,_=measure(arm[i],tor[j],1.);a2,_=measure(tor[j],arm[i],1.);rr.append(max(a1,a2))
  out[side]=dict(pairs=len(rr),over_point3=int(sum(x>.3 for x in rr)),max_depth=max(rr,default=0.))
 return out
def candidate(label,P,H):
 B,h0=P['spine_lower'];h=h0-B@r['spine_lower'];out=dict(P);opts={}
 for side in 'RL':
  wr,w=P['hand_'+side];u=P['upperarm_'+side][1];e=P['forearm_'+side][1];old=capsule_clear(u,e,w,h,B);cand=[]
  for pro in (0.,5.):
   for y in (-.45,-.2,.1,.35,.6):
    for x in (-.42,-.10,.25):
     aa=arm_pose(r,side,h,B,w,wr,pro,y,x)
     if aa is None:continue
     clear=capsule_clear(aa[6],aa[7],w,h,B);# fixed physical dimensions/no range change
     cand.append((clear-.015*aa[3],clear,aa,pro,y,x))
  if not cand:return dict(label=label,failed=side+' no legal capsule candidate')
  _,clear,aa,pro,y,x=max(cand,key=lambda z:z[0]);out.update(aa[0]);opts[side]=dict(old_capsule_clearance_cm=old,new_capsule_clearance_cm=clear,elbow=aa[2],wrist=aa[3],pro=pro,pole=y,polex=x)
 old=deform_skin(M,P)[M.triangles];new=deform_skin(M,out)[M.triangles];cnt={k:[len(v.intersection_pairs(old)),len(v.intersection_pairs(new))]for k,v in H.items()};return dict(label=label,options=opts,baseline_self=classify(old),candidate_self=classify(new),hard_before_after=cnt)
rows=[]
ion=json.loads((p/'gt3-style4-reclined-outboard-proof.json').read_text());lo=json.loads((p/'gt3-style4-mounted-pedal-deeper-proof.json').read_text());L={}
for k in (0,1):L.update(decode(lo['records'][str(k)]['rows'][0]['pose']))
_,_,W0,A,Sc,g=read_gt3(p/'runtime-gt3-allfit-export/cockpit.allfit.4.bin');H={k:TriangleHash(g[k],5.)for k in ('body','glass','roll_cage','cabin_sill_join')};W=np.asarray(lo['W']);wl=g['wheel_neutral']-W0
for rec in ion:
 P={**decode(rec['upper_poses']),**L};h=dict(H);h['wheel']=TriangleHash(wl@axis_rot([1,0,0],rec['angles']).T+W,3.);q=candidate('Ion '+str(rec['angles']),P,h);rows.append(q);print(q,flush=True)
crest=json.loads((p/'crest-v17-native-fullbody-turn-proposal.json').read_text());_,_,W0,A,Sc,g=read_gt3(p/'runtime-gt3-allfit-export/cockpit.allfit.0.bin');H={k:TriangleHash(g[k],5.)for k in ('body','glass','roll_cage','cabin_sill_join')}
for rec in crest:
 if 'pose'not in rec:continue
 P=decode(rec['pose']);q=candidate('Crest '+rec['label'],P,H);rows.append(q);print(q,flush=True)
base=p/'runtime-road-approx-seven-focused-physical';_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.15.bin');parts[2]=parts[2].copy();parts[2][21317:21317+160]=np.load(p/'midengined-carpet-recessed-terminal-candidates.npz')['15'];parts[2][32053:32053+72]=np.load(p/'midengined-15-actual-lean-column.npy');H={k:TriangleHash(t,5.)for k,t in [('shell',parts[1]),('trim',parts[2]),('glass',parts[3])]};seat=np.load(p/'midengined-15-final-seat-diagnostic.npz');H.update({k:TriangleHash(seat[k],3.)for k in ('Cmesh','Bmesh','Hmesh','mounts')});wl=(parts[7]-np.array([22.,-37.,72.]))@rot_y(14.)
for frame in (1264,1266,805):
 log=(base/f'cockpit.txt.car-23-{frame}').read_text();Q,P=body_pose(log,np.array([-9.,-37.,38.35]));h=dict(H);h['wheel']=TriangleHash(wl@Q.T+np.array([18.,-37.,75.]),3.);q=candidate('Revuelto '+str(frame),P,h);rows.append(q);print(q,flush=True)
(p/'gt3-v19-capsule-ranked-arm-proof.json').write_text(json.dumps(rows,indent=2))
