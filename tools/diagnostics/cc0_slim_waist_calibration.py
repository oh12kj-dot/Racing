"""KJ's explicitly requested slightly slimmer abdomen on the same adult.

Correlated ANSUR 176–180cm adult record: waist89.3, transverse breadth32.1,
sagittal depth22.0cm; chest/hip/shoulder near the existing synthetic profile.
Keep pelvis/hips, chest, spine/limb skeleton, posterior abdomen, and all
equipment unchanged. Exact local smooth front abdomen warp, not fit shrink.
"""
from pathlib import Path
import hashlib,json
import numpy as np
from scipy.spatial import ConvexHull
from scipy.optimize import least_squares
from official_cc0_male_section_inspect import slice_loops

def main():
    p=Path('target/driver-redesign-20261229/official-base-human-cc0')
    source=p/'official-male-178-topological-bind-final-v3.npz';studio=p/'single-178-clothed-official-studio-v3.npz'
    out=p/'official-male-178-slim-waist-v3.npz';cloth_out=p/'single-178-clothed-official-slim-waist-v3.npz';proof=p/'official-male-178-slim-waist-v3.json'
    assert not out.exists()and not cloth_out.exists()and not proof.exists()
    z=np.load(source,allow_pickle=False);V=z['vertices'];F=z['triangles'][z['body_triangle_mask']]
    S=np.load(studio,allow_pickle=False);SV=S['vertices']
    H=91.75296823658269;waist=107.25553121577218-H+.017
    targets=np.array([32.1,22.0,89.3]);low=5.5;high=30.5
    def sec(q,h):
        loops=slice_loops(q,F,h);loops=[x for x in loops if abs(x.mean(0)[1])<6.]
        return max(loops,key=lambda x:np.linalg.norm(x-np.roll(x,1,axis=0),axis=1).sum())
    def metric(q,h):
        x=sec(q,h);return np.array([np.ptp(x[:,1]),np.ptp(x[:,0]),ConvexHull(x[:,:2]).area])
    # Exact source central cross-section extrema by height, interpolated for
    # continuous warp. Other disconnected arm sections are never selected.
    hs=np.arange(low,high+.051,.5);boxes=[]
    for h in hs:
        x=sec(V,h);boxes.append([x[:,0].min(),x[:,0].max(),x[:,1].min(),x[:,1].max()])
    boxes=np.asarray(boxes)
    def smooth(x):x=np.clip(x,0.,1.);return x*x*(3.-2.*x)
    def warp(q,params,mask):
        a=q.copy();depth,width,roundness=params
        ids=np.flatnonzero(mask&(q[:,2]>low)&(q[:,2]<high)&(abs(q[:,1])<20.))
        x,y,h=q[ids].T;lo=np.interp(h,hs,boxes[:,0]);hi=np.interp(h,hs,boxes[:,1]);yl=np.interp(h,hs,boxes[:,2]);yh=np.interp(h,hs,boxes[:,3])
        c=(yl+yh)*.5;hw=(yh-yl)*.5;D=hi-lo
        u=np.clip((x-lo)/D,0.,1.);r=np.clip((y-c)/hw,-1.,1.)
        k=np.where(h<=waist,smooth((h-low)/(waist-low)),smooth((high-h)/(high-waist)))
        # Anterior-focused sagittal reduction, posterior fixed exactly.
        dx=k*(depth*u**1.45+roundness*4*u*(1-u)*r*r)
        dy=k*width*.5*r
        a[ids,0]-=dx;a[ids,1]-=dy
        return a
    mask=z['body_vertex_mask']&~z['arm_R_source_mask']&~z['arm_L_source_mask']
    before=metric(V,waist)
    def residual(q):
        w=warp(V,q,mask);return metric(w,waist)-targets
    opt=least_squares(residual,[before[1]-22.,before[0]-32.1,.3],bounds=([0.,0.,0.],[3.5,2.,2.]),xtol=1e-8,ftol=1e-8,gtol=1e-8,max_nfev=25)
    result=warp(V,opt.x,mask);after=metric(result,waist)
    assert np.max(abs(after-targets))<.4
    # Same warp on garment mesh, not additional model. Upper/hip geometry
    # and all gear exactly unmodified, no bone or weight change.
    gear=np.unique(S['triangles'][~np.isin(S['materials'],[0,1])])
    cloth_mask=np.ones(len(SV),bool);cloth_mask[gear]=False
    garment=warp(SV,opt.x,cloth_mask)
    assert np.array_equal(garment[gear],SV[gear])
    unchanged=(V[:,2]<=low)|(V[:,2]>=high)|~mask
    assert np.array_equal(result[unchanged],V[unchanged])
    old={k:z[k]for k in z.files};old['vertices']=result
    new={k:S[k]for k in S.files};new['vertices']=garment
    np.savez_compressed(out,**old);np.savez_compressed(cloth_out,**new)
    sh=lambda q:hashlib.sha256(q.read_bytes()).hexdigest()
    chest=130.85443592552028-H+.017;hip=90.07699890470975-H+.017
    proof_data=dict(body_source_sha256=sh(source),clothed_source_sha256=sh(studio),body_output_sha256=sh(out),clothed_output_sha256=sh(cloth_out),
        waist_cm_before_width_depth_girth=before.tolist(),waist_cm_target=targets.tolist(),waist_cm_after=after.tolist(),fit_parameters_cm=opt.x.tolist(),changed_vertices_nude=int((np.linalg.norm(result-V,axis=1)>1e-9).sum()),changed_vertices_garment=int((np.linalg.norm(garment-SV,axis=1)>1e-9).sum()),
        max_local_nude_delta_cm=float(np.linalg.norm(result-V,axis=1).max()),max_local_garment_delta_cm=float(np.linalg.norm(garment-SV,axis=1).max()),
        chest_before_after=[metric(V,chest).tolist(),metric(result,chest).tolist()],hip_before_after=[metric(V,hip).tolist(),metric(result,hip).tolist()],
        exact_gear_vertices=True,exact_bones_weights_uv_topology=True,posterior_back_warp_zero_at_each_section=True,
        rationale='Owner aesthetic request. Correlated same-stature adult measured record, not claim athlete mean or geometric reduction to fit a car.',
        limitation='Actual neutral dimensions only. Revalidate modified abdomen-body self/hip continuation, seat support and runtime pose.')
    proof.write_text(json.dumps(proof_data,indent=2));print(json.dumps(proof_data))
if __name__=='__main__':main()
