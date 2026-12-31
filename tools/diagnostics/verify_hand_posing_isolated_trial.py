"""Independent full-wheel and visual check of one isolated Hand Posing result."""
from pathlib import Path
import sys,time,json,numpy as np
from PIL import Image,ImageDraw,ImageFont
P=Path('target/driver-redesign-20261229');D=P/'official-base-human-cc0';R=D/'real-f1-wheel-reference';t=P/(sys.argv[1] if len(sys.argv)>1 else 'hand-posing-isolated'); now=time.monotonic()
sys.path[:0]=[str(P),str(Path('tools/diagnostics'))]
from road_v2_geometry import TriangleHash
from road_exact_glove_fit import point_surface_dist
from gt3_v17pairpose_actual_analysis import vector_exact_pairs
TriangleHash.intersection_pairs=vector_exact_pairs
from formula_cc0_wheel_anchored_trajectory import BASEQ
from anatomical_hand_grip_gate import anatomical_pad_metrics, geometric_grip_gate
z=np.load(D/'cc0-connected-R-hand-neutral-shell-bind-candidate.npz'); A=np.load(t/'trial-result.npz'); original=np.load(R/'photo-metrology-wheel-polished-candidate.npz'); X=A['vertices']; F=A['triangles']; T=X[F]; T0=A['initial_vertices'][F]; wheel=A['wheel']; groups=A['wheel_groups']; assert np.array_equal(wheel,original['triangles']); assert np.array_equal(F,z['triangles']); h=TriangleHash(wheel,2.)
pairs=h.intersection_pairs(T); init=h.intersection_pairs(T0);selfpairs=lambda a:[(i,j) for i,j in TriangleHash(a,1.).intersection_pairs(a) if i<j and not np.intersect1d(F[i],F[j]).size]; S=selfpairs(T);S0=selfpairs(T0); names=np.array(z['names']);dom=names[z['joints'][np.arange(len(X)),z['weights'].argmax(1)]]
contacts={}
for j,lab in enumerate(('little','ring','middle','index','thumb','palm')):
 ix=np.flatnonzero(dom=='hand_R') if lab=='palm' else np.flatnonzero(np.char.startswith(dom,'thumb_' if lab=='thumb' else f'finger_{j}_')); near=h.query(X[ix].min(0)-3,X[ix].max(0)+3);ds=point_surface_dist(X[ix],wheel[near]);contacts[lab]={'min_cm':float(ds.min()),'within_3mm':int(sum(ds<=.3))}
ed=np.unique(np.sort(np.column_stack([F.ravel(),np.roll(F,-1,axis=1).ravel()]),axis=1),axis=0);rat=np.linalg.norm(X[ed[:,1]]-X[ed[:,0]],axis=1)/np.linalg.norm(z['vertices'][ed[:,1]]-z['vertices'][ed[:,0]],axis=1)
N=np.load(D/'official-male-178-slim-waist-v3.npz');NF=N['triangles'];reg=N['regions'];nude=np.load(D/'cc0-ax26-photo-rearshift-lower-cloth-corrected-candidate.npz')['nude_vertices'];low=np.flatnonzero(N['body_triangle_mask']&np.any(np.char.find(reg[NF],'thigh')>=0,axis=1));th=TriangleHash((nude[NF[low]]-np.array([46.,0.,54.8]))@BASEQ,3.); thigh=len(th.intersection_pairs(T))
pad_source=json.loads((D/'cc0-connected-R-hand-actual-wheel-pad-targets.json').read_text()); pad_ids={name:int(pad_source[name]['new_pad_vertex']) for name in ('little','ring','middle','index','thumb')}; pad_metrics=anatomical_pad_metrics(X,F,wheel[groups=='rubber_grip_R'],pad_ids); geometric_pass=geometric_grip_gate(pad_metrics,wheel_pairs=len(pairs),self_pairs=len(S),thigh_pairs=thigh)
result={'anatomical_pad_contacts':pad_metrics,'geometric_grip_gate_pass':geometric_pass,'full_wheel_crossing_pairs':len(pairs),'initial_open_hand_crossing_pairs':len(init),'wheel_groups':{str(k):int(sum(groups[pairs[:,1]]==k))for k in np.unique(groups[pairs[:,1]])},'self_pairs':len(S),'initial_self_pairs':len(S0),'new_self_pairs':len(set(S)-set(S0)),'nude_thigh_pairs':thigh,'contacts':contacts,'edge_length_ratio_range':[float(rat.min()),float(rat.max())],'seconds':round(time.monotonic()-now,3),'accepted':False,'scope':'Static source candidate only; visual, full arm and motion pending. Do not classify contacts as accepted solely on local add-on success.'}; (t/'independent-full-wheel-proof.json').write_text(json.dumps(result,indent=2),encoding='utf8');print(json.dumps(result),flush=True)
# Reuse the established exact triangle rasterizer, not a new generated or composited hand.
source=(P/'cc0_ax26_new_wheel_true_mcp_independent_grip_render.py').read_text(encoding='utf-8-sig');hand=T;T=np.concatenate([wheel,hand]);C=np.concatenate([original['colors'],np.tile([176,172,157],(len(hand),1))]);unit=lambda v:v/max(np.linalg.norm(v),1e-12);exec(source[source.index('def render('):source.index('N=680;')]);N=680;O=Image.new('RGB',(N*2,N+78),(234,235,236));dr=ImageDraw.Draw(O);font=ImageFont.load_default(size=22);small=ImageFont.load_default(size=18);dr.text((20,10),'Hand Posing 0.1.1 | original adult hand and measured Formula wheel',font=font,fill='#161719')
for i,(cam,title) in enumerate([([-1,-.35,.15],'Driver-facing oblique'),([1,-.55,.12],'Rear finger articulation')]):O.paste(render(cam,N),(i*N,40));dr.text((i*N+20,40),title,font=small,fill='#161719')
dr.text((20,N+49),f'Independent full-wheel crossings: {len(pairs)} | source hand, actual geometry only (not UE or release).',font=small,fill='#333');O.save(t/'trial-actual-mesh-views.png')
