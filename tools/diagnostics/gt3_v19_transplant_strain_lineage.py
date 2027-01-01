from gt3_style1_4_grounded_package import *
from road_v2_geometry import SkinModel
from road_knee_clearance import parse_pose
z=np.load(p/'gt3-v19-transplant-garment-candidate.npz');V=z['vertices'];I=z['triangles'];tag=z['tags'];M=SkinModel(V,I,z['joints'],z['weights'],m.names,m.rest_positions,m.parent_names,np.zeros(len(I),int))
log=(p/'runtime-road-approx-seven-focused-physical/cockpit.txt.car-23-1264').read_text();Q,P,er=parse_pose(log,r);B=P['clavicle_L'][0];C=P['clavicle_L'][1];base=r['clavicle_L'];P['pelvis']=(np.eye(3),np.array([-9.,-37.,38.35])+r['pelvis'])
for n in ('spine_lower','spine_upper','chest'):P[n]=(B,C+B@(r[n]-base))
T=deform_skin(M,P)[I];S=V[I];e=lambda x:np.linalg.norm(x-np.roll(x,1,axis=1),axis=2);a=e(S);b=e(T);rat=np.divide(b,a,out=np.zeros_like(a),where=a>.3);ix=np.unique(np.where(rat>4.)[0]);print('tags',np.unique(tag[ix],return_counts=True))
for i in np.argsort(rat.max(1))[-5:][::-1]:
 print(i,tag[i],I[i],rat[i],a[i],b[i],S[i],[[[m.names[j],round(float(w),3)]for j,w in zip(M.joints[k],M.weights[k])if w>1e-6]for k in I[i]])
