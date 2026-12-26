"""MC20 painted near-arch vs dark tub: per-triangle first-hit diagnostic (cm).

Only examines the wheel bands of the near painted flank and molded tub.
Pose is an explicit nominal zero-steer, static wheel, *not* a replay wheel
transform. Evidence of the rendered symptom is the paired native capture.
"""
from math import *
from pathlib import Path
import numpy as np
import re
from audit_mc20_wheelhouse import PANEL
UE=Path(__file__).resolve().parents[1]/'ue/Source/RaceSpectator'
ART=(UE/'RoadDb11Mc20Art.h').read_text(encoding='utf-8')
def array(s, name):
    hit=re.search(r'\b'+name+r'\[\]\s*=\s*\{(.*?)\};',s,re.S)
    return [tuple(map(float,p.split(','))) for p in re.findall(r'\{([0-9.,\s-]+)\}',hit[1])]


def sat(x): return min(1.,max(0.,x))
def ease(t):
    t=sat(t)
    return t*t*(3.-2.*t)
def lerp(a,b,t): return a+(b-a)*t
def bell(t): return exp(-t*t)
def slope(a,b): return 2.*a*b/(a+b) if a*b>0. else 0.
def rows(a,q):
    i=1
    while i<len(a)-1 and a[i][0]<q: i+=1
    l,r=a[i-1],a[i]
    dx=r[0]-l[0]
    t=sat((q-l[0])/dx)
    out=[]
    for k in range(1,len(l)):
        A,B=l[k],r[k]
        D=(B-A)/dx
        U=D if i==1 else slope(D,(A-a[i-2][k])/(l[0]-a[i-2][0]))
        V=D if i==len(a)-1 else slope(D,(a[i+1][k]-B)/(a[i+1][0]-r[0]))
        MA,MB=U*dx,V*dx
        out.append(A+t*(MA+t*(3.*(B-A)-2.*MA-MB+t*(-2.*(B-A)+MA+MB))))
    return tuple(out)



S=array(ART,'McSide')
C=(UE/'RoadDb11Mc20Skin.h').read_text(encoding="utf-8")
assert 'const double LowerReturn=Mc?.066*Ease((WheelD-ArchRadius)/7.):.066;' in C
assert 'const double ArchLift=(Arch(Q,S.Sill)-S.Sill)*FMath::Pow(A,12.);' in C

def ty(q):return 33.975 if q>=0 else 34.55
def wall(q,v,new):
    # The sampled bands are within neither nose nor tail die radius. McChannelDraw
    # is zero there, as are End, LowerTuck and related bumper terms.
    u=-1.;r=ty(q);d=abs(abs(q)-135.);rArch=r+3.75
    lr=.066*ease((d-rArch)/7.) if new else .066
    ry=lerp(.188,.146,ease((v-.58)/.35));rz=.208 if v>.5 else lr
    fz=sat(1.-min(1.-v,v)/rz)*ease(rz/.071) if rz>1e-6 else 0.
    cut=1.-1./sqrt(1.+fz*fz);u+=ry*cut;v+=(-1. if v>.5 else 1.)*rz*fz*cut
    w,s,b,m=rows(S,q);a=abs(u);top=r+sqrt(max(0.,rArch**2-d*d))
    arch=lerp(s,top,ease((rArch-d)/3.8))
    mid=bell((q+13.)/93.)
    width=w-1.07*(v-.60)**2-5.8*mid*bell((v-.31)/.24)+1.57*mid*bell((v-.065)/.092)+1.54*mid*bell((v-.76)/.20)
    deck=lerp(m,b,a*a)+1.94*bell((a-.824)/.12)*bell((q-149.)/66.)+.76*bell((a-.577)/.102)*bell((q-114.)/62.)
    deck-=1.21*bell((a-.451)/.096)*ease((q-85.)/16.)*ease((216.-q)/21.)
    deck-=3.72*bell((a-.774)/.163)*ease((q-173.)/42.)*ease((232.-q)/11.)
    deck+=1.12*bell((a-.886)/.107)*bell((q-156.)/30.)
    return q,u*width,lerp(s+(arch-s)*a**12,deck,v)
def mesh(rows):
    a=np.asarray(rows);return np.concatenate([np.stack([a[:-1,:-1],a[1:,:-1],a[:-1,1:]],2).reshape(-1,3,3),np.stack([a[1:,:-1],a[1:,1:],a[:-1,1:]],2).reshape(-1,3,3)])
def paint(q,new):
    # Densely sample near-flank only, strictly outside lower intake/rocker spans.
    return mesh([[wall(x,t,new) for t in np.linspace(0,1,16)] for x in np.linspace(q-32.,q+32.,65)])
def tub(i):
    span,deep,ceilg,fall=PANEL[i];q=[135.,-135.][i];start=(46.,52.)[i];end=(57.,46.)[i]
    def p(x,t):
        a=abs(x-q)/(start if x<q else end);bot=12.6+6.5*a*a;top=ceilg-fall*a*a
        return x,-(deep-.94*sin(pi*t)*(1.-.54*a*a)),lerp(bot,top,t)
    return mesh([[p(x,t) for t in np.linspace(0,1,13)] for x in np.linspace(q-start,q+end,23)])
def nearest(tri,e,d):
    a=tri[:,0];u=tri[:,1]-a;v=tri[:,2]-a;h=np.cross(d,v);det=(u*h).sum(1)
    good=abs(det)>1e-9;div=np.where(good,det,1.);s=e-a;f=(s*h).sum(1)/div;k=np.cross(s,u);j=(k*d).sum(1)/div;t=(k*v).sum(1)/div
    valid=good&(f>=-1e-8)&(j>=-1e-8)&(f+j<=1+1e-8)&(t>0)
    return min(t[valid],default=float('inf'))
def run():
    out={}
    for i,q in enumerate((135.,-135.)):
        r=ty(q);track=(84.05,82.45)[i];half=(12.25,15.25)[i]
        orig=wall(q,0.,False);new=wall(q,0.,True)
        stock,cand=paint(q,False),paint(q,True);liner=tub(i)
        front='front' if not i else 'rear'
        print(front,'axle painted lower-edge X/Y/Z:',np.round(orig,3),'=>',np.round(new,3),'top of tyre',round(2*r,3))
        assert orig[2]<r+18 and abs(new[2]-(2*r+3.75))<1e-7
        # At/above mid-side and beyond the return feather all datums unchanged.
        assert max(np.linalg.norm(np.subtract(wall(x,v,True),wall(x,v,False))) for x in np.linspace(q-32.,q+32.,15) for v in (.10,.30,.60,.86,1.))<1.e-8
        assert np.linalg.norm(np.subtract(wall(q+50.,0.,True),wall(q+50.,0.,False)))<1.e-8
        for name,E in [('local_native_pose',((250,-340,81),(-251,-361,87))[i]),('datum_side',(q,-1000.,r+12.))]:
            eye=np.array(E,float);hit=[0,0,0,0];tried=0
            for rr in (18.,20.,22.,24.):
                for deg in range(34,147,3):
                    theta=radians(deg);P=np.array((q+rr*cos(theta),-(track+half-.85),r+rr*sin(theta)))
                    ray=P-eye;T=nearest(liner,eye,ray)
                    if not isfinite(T):continue
                    tried+=1
                    for h,tri in enumerate((stock,cand)):
                        if nearest(tri,eye,ray)<T:hit[h]+=1
                        else:hit[h+2]+=1
            print(front,name,'near paint before dark liner:',hit[0],'=>',hit[1],'of',tried)
            assert hit[0]>tried*.35 and hit[1]==0 and tried>120
            out[front+'_'+name]={'sampled':tried,'old_near_paint':hit[0],'new_near_paint':hit[1]}
    return out
if __name__=='__main__':run()
