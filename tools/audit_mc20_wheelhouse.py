"""MC20 wheelhouse analytical visibility/clearance witness, no engine needed.
Use --poses with the optional archived visual poses to add a real replay control.
"""
import argparse
import json
from pathlib import Path
from math import cos,sin,pi,sqrt

ROOT=Path(__file__).resolve().parent.parent
OP=json.loads((ROOT/'assets/vehicles/road_mc20.spec.json').read_text(encoding="utf-8"))
PANEL=((57.,54.4,76.,16.),(52.,62.4,78.,17.))
MAX_STEER=(.50,0.)
WB=OP['dimensions']['wheelbase']*50
TRACK=[OP['dimensions'][f'track_{p}']*50 for p in ('front','rear')]
SIZE=[(OP['tyre'][p]['radius']*100,OP['tyre'][p]['width']*50)
      for p in ('front','rear')]
CAM=json.loads((ROOT/'docs/road-metrology/r8/exterior_camera_working.json').read_text(encoding="utf-8"))

def visible(eye,through,i):
    span,inboard,ceiling,fall=PANEL[i]; hub=WB if i==0 else -WB
    # Intersection with the sheet: find the molded Y separately at every ray.
    lateral=inboard
    for _ in range(7):
        t=(-lateral-eye[1])/(through[1]-eye[1])
        x=eye[0]+t*(through[0]-eye[0])
        z=eye[2]+t*(through[2]-eye[2])
        a=abs((x-hub)/(46. if (i==0 and x<hub) or (i==1 and x>hub) else span))
        lower=12.6+6.5*a*a
        upper=ceiling-fall*a*a
        if t<=1. or a>1. or not (lower<=z<=upper):return False
        u=(z-lower)/(upper-lower)
        lateral=inboard-.94*sin(pi*u)*(1.-.54*a*a)
    return True

def run(poses=None):
    for i,(r,w) in enumerate(SIZE):
        w+=.05 # exact stock tyre sidewall mesh reaches W+0.05cm near bead
        minimum=min(TRACK[i]-r*abs(sin(MAX_STEER[i]*j/640))-w*cos(MAX_STEER[i]*j/640)
                    for j in range(-640,641))
        area=2*PANEL[i][0]*(PANEL[i][2]-12.6-(PANEL[i][3]+6.5)/3)
        print(('Front','Rear')[i],'full-lock support',round(minimum,3),'cm; panel Y<=',PANEL[i][1],
              'cm; clearance',round(minimum-PANEL[i][1],3),'cm')
        assert minimum-PANEL[i][1]>2.4
        assert area>3500
    for view in ('mc_side','mc_hold'):
        camera=CAM[view]['model_guess']; eye=camera['camera_eye_cm']
        for i,(r,w) in enumerate(SIZE):
            centre=WB if i==0 else -WB
            steer=camera['front_steer_deg']*pi/180 if i==0 else 0
            t=0; visible_t=0; barrel=0
            axis=(-sin(steer),cos(steer),0.)
            dot=lambda a,b:sum(x*y for x,y in zip(a,b))
            hub=(centre,-TRACK[i],r+camera["loaded_offset_cm"])
            inner=tuple(hub[k]+(w-.92)*axis[k] for k in range(3))
            rim_depth=w-.85
            for rr in (18,20,22,24):
                for a in range(17,165):
                    b=a*pi/180
                    lateral=-(TRACK[i]+rim_depth*cos(steer))+rr*cos(b)*sin(steer)
                    x=centre+rim_depth*sin(steer)+rr*cos(b)*cos(steer)
                    z=r+camera['loaded_offset_cm']+rr*sin(b)
                    p=(x,lateral,z)
                    ray=tuple(p[k]-eye[k] for k in range(3))
                    s=dot(tuple(inner[k]-eye[k] for k in range(3)),axis)/dot(ray,axis)
                    uv=tuple(eye[k]+s*ray[k]-inner[k] for k in range(3))
                    # Rays beyond the tyre seat cross the existing rim barrel.
                    if dot(uv,uv)>25.26**2:
                        barrel+=1; continue
                    t+=1
                    visible_t+=visible(eye,p,i)
            print(view,('Front','Rear')[i],'sampled upper spoke rays',visible_t,'/',t,'(+ barrel',barrel,')')
            assert visible_t>=.90*t
    if poses:
        rows=json.loads(Path(poses).read_text(encoding="utf-8"))['rows']
        for j in range(4):
            i=j//2
            r,w=SIZE[i]
            near=min(abs(row['wheels'][j][2])-r*sqrt(max(0.,1.-row['wheels'][j][5]**2))
                     -(w+.05)*abs(row['wheels'][j][5]) for row in rows)
            print(len(rows),'live wheel orientations per axle/side',j,'min clearance',round(near-PANEL[i][1],3),'cm')
            assert near-PANEL[i][1]>4

if __name__=='__main__':
    p=argparse.ArgumentParser(); p.add_argument('--poses'); run(p.parse_args().poses)
