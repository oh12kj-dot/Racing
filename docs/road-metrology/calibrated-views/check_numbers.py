"""Run in the table directory with Python 3.10+; no third-party dependencies or photographs.
Verifies raw/held coordinate convention, signs, principal points, and prediction residuals.
Not a renderer, not a test of fit to a particular game's geometry or materials.
"""
from math import radians,sin,cos,sqrt,hypot
from pathlib import Path
import csv
def rows(name):
    with open(Path(__file__).with_name(name+'.csv'), encoding='utf-8-sig') as f:return list(csv.DictReader(f))
def vals(d,names):
    return tuple(float(d[k]) for k in names.split())
def project(xyz,c,zref=70):
    X,Y,Z=xyz;Z-=zref
    yaw,pitch,roll,D,S,u,v=vals(c,'native_yaw pitch native_roll distance_cm px_per_cm native_origin_u origin_v')
    a,b,r=map(radians,[yaw,pitch,roll])
    # Split vector into camera-right / down / axial before applying roll.
    vx=Y*cos(a)-X*sin(a);along=X*cos(a)+Y*sin(a)
    vy=along*sin(b)-Z*cos(b);vz=D-along*cos(b)-Z*sin(b)
    x=vx*cos(r)-vy*sin(r);y=vx*sin(r)+vy*cos(r)
    f=D*S
    if c['native_principal_u']:
        px,py=vals(c,'native_principal_u native_principal_v')
        dx=u-px;dy=v-py;length=sqrt(dx*dx+dy*dy+f*f)
        ax=dx/length;ay=dy/length;az=f/length
        # Minimal rotation from optical axis to origin ray.
        dot=ax*x+ay*y
        x,y,vz=x+ax*(vz-dot/(1+az)),y+ay*(vz-dot/(1+az)),az*vz-dot
        u,v=px,py
    assert vz>0
    return u+f*x/vz,v+f*y/vz
def check():
    cams=rows('cameras')+rows('s650r_cameras')
    raw=rows('landmarks')+rows('s650r_landmarks')
    lookup={(w['source_id'],w['landmark']):vals(w,'x_px y_px') for w in raw}
    assert len(raw)==len(lookup)
    totals=[]
    for tag in sorted(set(z['tag'] for z in cams)):
        cc={c['solver_camera']:c for c in cams if c['tag']==tag}
        geo={p['name']:vals(p,'X_cm Y_abs_cm Z_cm') for p in rows(tag+'_held_tri')}
        obs=rows(tag+'_held_obs')
        fit=set();test={};max_err=0
        for p in obs:
            c=cc[p['view']]
            X,Y,Z=geo[p['name']]
            u,v,sgn,du,dv=vals(p,'u v sgn_Y projected_minus_u projected_minus_v')
            if int(c['solve_mirror']):u=int(c['width_px'])-1-u;sgn*=-1;du*=-1
            key=(c['source_id'],'registered.'+p['name']+('.neg' if sgn<0 else '.pos'))
            a,b=lookup[key]
            assert hypot(a-u,b-v)<1e-4, (tag,key,'actual vs raw',u,v,a,b)
            uu,vv=project((X,Y*sgn,Z),c)
            e=hypot(uu-u-du,vv-v-dv);max_err=max(e,max_err)
            assert e<.002,(tag,key,'independent projection vs export',du,dv,uu-u,vv-v)
            if int(p['holdout']):test[p['name']]=max(test.get(p['name'],0),hypot(uu-u,vv-v))
            else:fit.add(p['name'])
        values=sorted(test.values())
        def pct(q):
            r=(len(values)-1)*q;i=int(r)
            return values[i]+(r-i)*(values[min(i+1,len(values)-1)]-values[i])
        ref=next(t for t in rows('checks') if t['tag']==tag)
        assert len(test)==int(ref['n_distinct_held_points'])
        assert abs(pct(.50)-float(ref['med_px']))<.006
        assert abs(pct(.90)-float(ref['p90_px']))<.006
        totals.append((len(cc),len(geo),len(obs),len(test)))
        print(f'{tag:6} {len(cc)} cameras; {len(geo)} anchors; {len(obs)} obs; {len(test)} held names; med/p90 {pct(.5):.2f}/{pct(.9):.2f} px; roundtrip disagreement <{max_err+1e-7:.5f} px')
    print('TOTAL cameras, anchors, sparse observations, distinct reserved anchors:',[sum(x) for x in zip(*totals)])
    print('TOTAL traces (including sparse observations), angles:',len(raw),len(rows('angles')))
if __name__=='__main__':check()
