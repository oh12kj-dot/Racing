"""Exact finite triangle surface-to-surface minimum for GR86 selected endpoint boot contact."""
from road_gr86_oem_upright_shoe import *

def edge_dist(A,B):
    # A and B are unique edge arrays Nx2x3/Mx2x3. Distance candidate
    # interior-interior only; all endpoint alternatives covered by
    # bidirectional point-to-triangle distances.
    h=10.;a=A[:,0];u=A[:,1]-a;b=B[:,0];v=B[:,1]-b
    out=np.inf
    for k in range(0,len(A),64):
        p=a[k:k+64,None,:];q=b[None,:,:];U=u[k:k+64,None,:];V=v[None,:,:];W=p-q
        aa=np.sum(U*U,axis=-1);bb=np.sum(U*V,axis=-1);cc=np.sum(V*V,axis=-1);dd=np.sum(U*W,axis=-1);ee=np.sum(V*W,axis=-1);D=aa*cc-bb*bb
        ok=D>1.e-12;den=np.where(ok,D,1.);s=(bb*ee-cc*dd)/den;t=(aa*ee-bb*dd)/den;good=ok&(s>=0)&(s<=1)&(t>=0)&(t<=1)
        if good.any():out=min(out,float(np.min(np.linalg.norm((W+s[...,None]*U-t[...,None]*V)[good],axis=-1))))
    return out

def exact_gap(A,B):
    def edges(t):return np.concatenate([t[:,[0,1]],t[:,[1,2]],t[:,[2,0]]])
    d1=float(point_surface_dist(A.reshape(-1,3),B).min());d2=float(point_surface_dist(B.reshape(-1,3),A).min());d3=edge_dist(edges(A),edges(B))
    return [d1,d2,d3,min(d1,d2,d3)]

def main():
 p=Path('target/driver-redesign-20261229'); m=load_v15(p/'driver-crest-v17-anatomical.glb'); proof=json.loads((p/'road-gr86-oem-diagram-upright-finite-contact-screen.json').read_text());out=[]
 for q in proof['records']:
  k=q['pedal'];u=q['u'];c,pv,t,half,tilt=proof['layout'][str(k)];c,pv=np.asarray(c),np.asarray(pv);pad,face,N=plate(c,half,tilt);Q=rot_y(t*u);face=(face-pv)@Q.T+pv;pad=(pad-pv)@Q.T+pv;rel,tv,ix=boot_geom(m,q['side']);boot=(tv@rot_y(-q['pitch']).T+np.asarray(q['ankle']))[ix]
  res=dict(pedal=k,u=u,exact_front_gap=exact_gap(boot,face),exact_whole_pad_gap=exact_gap(boot,pad),crossings=len(TriangleHash(pad,2.).intersection_pairs(boot)));print(res,flush=True);out.append(res)
 (p/'road-gr86-oem-diagram-upright-finite-exact-face-distance.json').write_text(json.dumps(out,indent=2))
if __name__=='__main__':main()
