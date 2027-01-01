"""One modest little-finger correction after KJ accepted the rear
candidate as a fallback. Reference: Fanatec photographed grip and Xbox
rear paddles. Keep all other joints and the approved front pose fixed."""
from pathlib import Path
s=Path(__file__).with_name('solve_whole_grasp_rebase.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('opt=least_squares(fun,xinit')])
ref=t/'real-grip-reference';old=json.loads((ref/'rear-photo-spacing-grasp.json').read_text())
x0=np.array(old['candidate_x']);Y0=pose0(x0)
assert np.max(np.linalg.norm(Y0-np.load(ref/'rear-photo-spacing-grasp.npz')['vertices'],axis=1))<1e-4
cam=unit(np.array([1.,-.55,.12]));right=unit(np.cross(cam,[0,0,1]));up=unit(np.cross(right,cam));proj=np.column_stack((right,up))
i=padids['little'];r0=padids['ring'];old2=Y0[i]@proj;ring2=Y0[r0]@proj
# Earlier rear photo fingertip row pitch measured against this adult's
# 1.87cm MCP pitch. Move little halfway toward the photo-aligned row,
# just a few mm, with a shorter reach than the ring; no length changes.
target=old2+.7*(np.array([ring2[0]+.65,ring2[1]-1.7])-old2)
ix=np.arange(6,11);a=x0[ix];lb=np.maximum(lo[ix],a-np.array([10,10,8,8,8]));ub=np.minimum(hi[ix],a+np.array([10,10,8,8,8]))
ids1=chain['little'][0];aff=(weights*np.isin(j,ids1)).sum(1)>1e-9;ff=f[np.any(aff[f],axis=1)];wheelS=SignedSurface(wheel);floor2=np.minimum(.01,wheelS.distance(np.r_[Y0[aff],Y0[ff].mean(1)],k=10)-.005)
def full(v):
 x=x0.copy();x[ix]=v;return x
def obj(v):
 Y=pose0(full(v));pts0=np.r_[Y[aff],Y[ff].mean(1)]
 return np.r_[((Y[i]@proj)-target)*8,(Y[i,0]-Y0[i,0])*3,np.maximum(floor2-wheelS.distance(pts0,k=10),0)*5,(v-a)*.06]
o=least_squares(obj,a,bounds=(lb,ub),x_scale=np.full(5,8.),max_nfev=16,ftol=1e-3,xtol=1e-3)
Y=pose0(full(o.x));m0=exact(Y0);m=exact(Y);row={'before_tip':old2.tolist(),'target_tip':target.tolist(),'after_tip':(Y[i]@proj).tolist(),'ring_tip':ring2.tolist(),'before_gap':float(np.linalg.norm(old2-ring2)),'after_gap':float(np.linalg.norm(Y[i]@proj-ring2)),'max_other_vertex_cm':float(np.max(np.linalg.norm(Y[~aff]-Y0[~aff],axis=1))),'before_exact':m0,'after_exact':m,'candidate_x':full(o.x).tolist(),'seconds':round(time.monotonic()-start,3)}
(ref/'little-photo-final-adjustment.json').write_text(json.dumps(row,indent=2),encoding='utf8')
np.savez_compressed(ref/'little-photo-final-adjustment.npz',vertices=Y,previous_vertices=Y0,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
print('rear gap cm',row['before_gap'],'->',row['after_gap'],'wheel/self',m0['wheel_pairs'],m0['self_pairs'],'->',m['wheel_pairs'],m['self_pairs'],'other delta',row['max_other_vertex_cm'],flush=True)
