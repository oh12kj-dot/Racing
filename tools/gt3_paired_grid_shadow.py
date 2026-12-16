"""Grid authoring shadow: preserve the native slot and actual quintic hold."""
import json
from pathlib import Path
import numpy as np
from gt3_lane_geometry_shadow import (
    authored_envelopes, evaluate, geometry_points, non_actuated_brake_need,
    side_fit, smooth_bounded,
)
from gt3_stale_lane_postmortem import samples as return7
from scipy.interpolate import CubicSpline

def native_new(f,d,local,track_length,rigid_pair=False):
    st=f[:,0]
    signed=(st+.5*track_length)%track_length-.5*track_length
    ease=np.clip((signed-280.)/180.,0.,1.)
    ease=ease**3*(10.-15.*ease+6.*ease**2)
    ref,lo,hi,old_c,d_i,raw,rl,rh,clipped,table=d.T
    hw=local['hw']
    reserve_lo=np.maximum(rl,-f[:,10]+hw+.25)
    reserve_hi=np.minimum(rh,f[:,9]-hw-.25)
    if rigid_pair:
        lo=np.maximum(lo,reserve_lo+abs(d_i)); hi=np.minimum(hi,reserve_hi-abs(d_i))
    upper_width=min(np.min((hi-lo)/4.),np.min((reserve_hi-reserve_lo)/4.))
    w=min(upper_width,local['need'])
    ordinary=dict(width=w,lo=reserve_lo,hi=reserve_hi)
    if w<=0:raise ValueError('no track-wide width for constrained paired route')
    c=smooth_bounded(ref,lo,hi,w)
    curves=[]
    for sign in (1,-1):
        target=clipped[0] if sign==1 else 2*old_c[0]-clipped[0]
        fixed=target*(1-ease)+(old_c+sign*d_i)*ease
        corrected=target*(1-ease)+(c+sign*d_i)*ease
        fixed=np.clip(fixed,rl,rh)
        desired=smooth_bounded(corrected,ordinary['lo'],ordinary['hi'],w)
        if rigid_pair:
            desired=target*(1.-ease)+(c+sign*d_i)*ease
        # Trim must not move a grid slot or change native hold. This retains
        # the same quintic, including zero first/second derivatives at 280m.
        amended=fixed*(1.-ease)+desired*ease
        curves.append((fixed,amended))
    return curves,ordinary

def phase(x,x0,native_ds=5.):
    return ((x-x0)/native_ds)%1.

def patch_native(st,nominal,amended,x):
    """Apply only the native table delta; same 5m Catmull-Rom evaluation."""
    delta=(amended-nominal)[::5]
    def fn(s,j=0):
        s=np.asarray(s)
        i=np.clip(np.floor((s-st[0])/5).astype('int'),0,len(delta)-2)
        a,b,c,d=[delta[np.clip(i+k,0,len(delta)-1)] for k in (-1,0,1,2)]
        u=phase(s,st[0])
        result=(b+.5*u*((-a+c)+u*((2*a-5*b+4*c-d)+u*(-a+3*b-3*c+d))))
        if j==1:result=.1*((-a+c)+2*u*(2*a-5*b+4*c-d)+3*u*u*(-a+3*b-3*c+d))
        if j==2:result=.02*(2*(2*a-5*b+4*c-d)+6*u*(-a+3*b-3*c+d))
        return x(s,j)+result
    return fn

def main():
    import sys
    for p in [q for q in sys.argv[1:] if q!='--rigid']:
        print('TRACE',p)
        f,d=geometry_points(p,660)
        raws=list(return7(p))
        local_data=json.loads((Path(__file__).parent/'fixtures/gt3_lane_clamp_42.json').read_text(encoding='utf8'))
        _k,vals,_clear,_span,fr,_peers=local_data['origins']['1560']
        budget=authored_envelopes(np.array(local_data['f']),np.array(local_data['authoring']),vals,np.array(fr))
        budget['hw']=vals[6]
        L=json.loads(Path('assets/tracks/aoyama_ring.frames.json').read_text(encoding='utf8'))['length']
        pair,result=native_new(f,d,budget,L,rigid_pair='--rigid' in sys.argv)
        print('global width',result['width'],'required locally',budget['need'])
        st=f[:,0]
        a,b=pair
        for sec in [(-50,280),(280,460),(460,925),(925,980),(980,1084)]:
            x0,x1=np.asarray(sec)+L
            i=(st>=x0)&(st<=x1)
            print('phase',sec,'changes',tuple(round(float(np.max(abs(q[1][i]-q[0][i]))),5) for q in pair),
              'separation',tuple(round(float(np.min(a[j][i]-b[j][i])),5) for j in (0,1)))
        old=CubicSpline(st,f[:,1]); chosen=patch_native(st,*a,old)
        for row in raws:
            k,vals,clear,span,*_=row
            vals=vals.copy()
            if vals[0]<1100:vals[0]+=L
            if not st[0]<=vals[0]<=st[-1]-70:continue
            this=(k,vals,clear,span,*row[4:])
            fit=side_fit(f,old,chosen,this)
            if k in (240,480,660,810,900,960,1020,1080,1140,1200,1260,1530,1560,1656,1662,1668,1680):
                physical=side_fit(f,old,chosen,this,ordinary=False)
                print('peer',k,round(vals[0]-L,2),'native clear',clear,fit['margin'],physical['margin'],fit['paint'],fit['veto'],fit['shape_delta'])
            if k==1560:
                need=non_actuated_brake_need(f,chosen,this)
                print('joint speed demand',need)
                if isinstance(need[0],float):
                    trial=side_fit(f,old,chosen,this,hmax=2.4,brake=need[0])
                    print('joint 2.4 witness',trial)
        for index,(stock,new) in enumerate(pair):
            base=CubicSpline(st,f[:,1] if index==0 else stock)
            changed=patch_native(st,stock,new,base)
            print('knot world',index,evaluate(f,base,changed,start=L+925.,end=L+980.))
if __name__=='__main__':main()
