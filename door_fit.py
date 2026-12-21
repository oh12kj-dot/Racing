from pathlib import Path
import sys,math,numpy as np
from scipy.optimize import least_squares
from math import *
sys.path.insert(0,str(Path(__file__).resolve().parent/'candidate'/'tools'))
import audit_db11_glasshouse as g
def wall(q,v,side=-1):
    u=1.;r=.244 if v>.5 else .066; ry=g.lerp(.173,.142,g.ease((v-.58)/.35)); fz=g.sat(1.-min(v,1-v)/r)*g.ease(r/.071)
    k=1.-1./sqrt(1.+fz*fz);u-=ry*k
    v+=(-1 if v>.5 else 1)*r*fz*k
    w,s,b,m=g.rows(g.S,q);md=g.bell((q+23.)/93.); width=w-1.07*(v-.60)**2-3.9*md*g.bell((v-.31)/.24)+1.45*md*g.bell((v-.065)/.092)+.98*md*g.bell((v-.76)/.20)
    h=g.body(q,u)[2]
    rad=35.6 if q>=0 else 35.725; dist=abs(abs(q)-140.25); arc=g.lerp(s,rad+sqrt(max(0.,(rad+3.75)**2-dist**2)),g.ease((rad+3.75-dist)/3.8))
    return np.array([q,side*width*u,g.lerp(s+(arc-s)*u**12,h,v)])
def img(q,v):return np.array(g.project('db_side',wall(q,v)))
def inv(p):
    t=least_squares(lambda x:img(*x)-p,[0,.55],bounds=([-140,0],[140,1]),xtol=1e-12,gtol=1e-12,ftol=1e-12);return t.x,t.fun
picks={'rear':[[833,414],[837,429],[839,444],[836,462],[826,487],[808,527],[789,557],[778,568],[770,574]],'front':[[450,418],[442,426],[439,443],[437,463],[439,493],[441,519],[446,548],[451,569],[461,580]],'floor':[[461,580],[540,579],[625,577],[700,575],[770,574]],'handle':[[753,453],[756,449],[799,450],[803,454],[800,459],[757,458]]}
if __name__=='__main__':
    for name,pts in picks.items():
        print(name)
        for p in pts:
            (q,v),d=inv(np.array(p));print(p,round(q,3),round(v,4),'dy=',round(d[1],1),'z=',round(wall(q,v)[2],1))
    for q in [-82,-70,-60,-42,0,60,67,70]:print('upper',q,img(q,1))
rear=[[0,-49.84],[.04,-52.64],[.1125,-56.57],[.3086,-63.71],[.5644,-70.52],[.7223,-74.03],[.8665,-74.66],[1.,-74.3]]
front=[[0,58.25],[.07,61.80],[.2056,63.37],[.3937,64.62],[.5619,64.90],[.7566,65.49],[.9302,65.68],[1.,65.00]]
floorv=[[-49.84,.2837],[-25.43,.2775],[.66,.2605],[30.27,.2394],[58.25,.2244]]
def vals(A,u):return np.interp(u,*np.array(A).T)
def qp(q,v):
    base=vals(floorv,q);t=(v-base)/(1-base); rr,ff=vals(rear,t),vals(front,t); return (q-rr)/(ff-rr),t
if __name__=='__main__':print('handle chart:',[qp(*inv(np.array(p))[0]) for p in picks['handle']])
