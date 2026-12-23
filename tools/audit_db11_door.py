"""Static, wheel-registered AMR door study; no native framebuffer is sampled."""
from pathlib import Path
from math import hypot, sqrt
import audit_db11_glasshouse as g

code=(g.UE/'RoadDb11Door.h').read_text(encoding="utf-8")
R=g.array(code,'DbDoorRear'); F=g.array(code,'DbDoorFront'); H=g.array(code,'DbDoorFloor')
fit={'aft':[(833,414),(837,429),(839,444),(836,462),(826,487),(808,527),(789,557),(778,568),(770,574)],
     'fore':[(450,418),(442,426),(439,443),(437,463),(439,493),(441,519),(446,548),(451,569),(461,580)],
     'sill':[(461,580),(540,579),(625,577),(700,575),(770,574)],'handle':[(778,454)]}
hold={'aft':[(570,416),(561,429),(553,442),(549,454),(544,468),(540,480),(537,497),(534,520),(533,530)],
      'fore':[(402,424),(395,438),(391,453),(392,465),(394,480),(399,500),(405,525),(407,534)],
      'handle':[(522.5,452)]}
def sheet(q,u,v):
    # Exact EuroRoad FSkin::Point for central DB11 stations away from the
    # nose/arch. Code shares body longitudinal sections and press constants.
    r=.244 if v>.5 else .066
    ry=g.lerp(.173,.142,g.ease((v-.58)/.35))
    fy=g.sat(1.-(1.-u)/ry)
    fz=g.sat(1.-min(v,1.-v)/r)*g.ease(r/.071)
    cut=1.-1./sqrt(max(1.,fy*fy+fz*fz))
    u-=ry*fy*cut;v+=(-1. if v>.5 else 1.)*r*fz*cut
    w,s,b,m=g.rows(g.S,q); mid=g.bell((q+23.)/93.)
    y=w-1.07*(v-.60)**2-3.9*mid*g.bell((v-.31)/.24)+1.45*mid*g.bell((v-.065)/.092)+.98*mid*g.bell((v-.76)/.20)
    z=g.body(q,u)[2]
    return (q,-y*u,g.lerp(s,z,v))
def wall(q,v):return sheet(q,1.,v)
def points(name,new):
    def T(RR,t):return g.rows(RR,t)[0]
    if name=='handle':
        if not new:return [wall(-48,.835)]
        v=.817;q=g.lerp(T(R,v),T(F,v),.147)
        return [wall(q,g.lerp(T(H,q),1.,v))]
    line=[]
    for i in range(401):
        t=i/400.
        if not new:
            q=(-82. if name=='aft' else 69.)+6.6*t;v=.14+.81*t
        else:
            q=T(R if name=='aft' else F,t) if name!='sill' else g.lerp(R[0][1],F[0][1],t)
            v=T(H,q) if name=='sill' else g.lerp(T(H,q),1.,t)
        line.append(wall(q,v))
    if new and name!='sill':
        # Boundary from existing side shoulder seam to near its roof-sheet bond.
        for i in range(81):
            u=.12+.88*i/80.
            q=g.lerp(-68.5,-74.3,u) if name=='aft' else g.lerp(66.8,65.,u)
            foot=g.rows(g.R,q)[0];w=g.rows(g.S,q)[0]
            line.append(sheet(q,g.lerp(foot/w,1.,u),1.))
    return line
def rms(cam,marks,curve):
    projected=[g.project(cam,p) for p in curve]
    errs=[min(hypot(a-x,b-y) for a,b in projected) for x,y in marks]
    return sqrt(sum(x*x for x in errs)/len(errs))
def audit():
    ans={}
    for cam,marks in [('db_side',fit),('db_hold',hold)]:
        for name,px in marks.items():
            old=None if name=='sill' else rms(cam,px,points(name,False))
            new=rms(cam,px,points(name,True))
            print('%-8s %-7s %2d points | %s -> %.2f px'%
                  (cam,name,len(px),'absent' if old is None else '%.2f'%old,new))
            ans[cam,name]=new
            if old is not None: assert new<old, (cam,name,old,new)
    assert ans['db_hold','fore']<6 and ans['db_hold','handle']<16
    return ans
if __name__=='__main__':audit()
