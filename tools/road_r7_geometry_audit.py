"""Lightweight R7 shape sanity checks; not a substitute for native A/B.

Run from any working directory. No optional packages or reference image
downloads. Cam stem is swept across its complete represented motion;
front and rear aperture measurements use the exact UE harmonic
station tangent. The ZR arch and MC wheel tests use conservative bounds.
"""
import re, math,csv
from pathlib import Path
P=Path(__file__).resolve().parents[1] / "ue/Source/RaceSpectator"
def row(file,key,fields=3):
    txt=(P/file).read_text(encoding='utf8').split(key+'[]=')[1].split(';')[0]
    return [tuple(map(float,t.split(','))) for t in re.findall(r'\{([^{}]+)\}',txt)]
def S(a,b):return 2*a*b/(a+b) if a*b>0 else 0.
def C(R,x,i):
    k=0
    while k+2<len(R) and x>R[k+1][0]:k+=1
    A,B=R[k],R[k+1];span=B[0]-A[0];t=max(0.,min(1.,(x-A[0])/span)); u=B[i]-A[i];d=u/span
    ma=span*S(d,(A[i]-R[k-1][i])/(A[0]-R[k-1][0])) if k else span*d
    mb=span*S(d,(R[k+2][i]-B[i])/(R[k+2][0]-B[0])) if k+2<len(R) else span*d
    return A[i]+t*(ma+t*(3*u-2*ma-mb+t*(-2*u+ma+mb)))
def L(a,b,N=16384):return (a+i/N*(b-a) for i in range(N+1))
A=row('RoadZr1SideIntake.inl','ZrIntakeRows')
g=[C(A,x,2)-C(A,x,1) for x in L(A[0][0],A[-1][0])]
assert min(g[1:-1])>0
# Conservative 79 cm deck bound in the overlap above rear arch:
# actual rear section at X-105..-96 is about 86..91 cm.
arch=[C(A,x,1)-(35.295+math.sqrt(39.2**2-(x+136.15)**2)-13.)/(79.-13.) for x in L(-105.,-96.96)]
assert min(arch)>.08
P1=row('RoadDb11Mc20Art.h','DbMouth')
P2=row('RoadDb11Mc20Art.h','DbCooler')
bridge=[C(P1,x,1)-C(P2,x,2) for x in L(0.,.743)]
assert min(bridge)>.035
# Existing shift transform: Rotate about the right axis; local collar center
# approximately (.61,-4.65..-5.39) relative to fixed knob. Intersect the
# swept stem centreline with those collar heights, subtract the shaft radius.
minimum=2.
for theta in L(-.139,.139,256):
 c,s=math.cos(theta),math.sin(theta)
 tX=c*(-.44)+s*4.6+.44
 tZ=-s*(-.44)+c*4.6-4.6
 for z,r in ((-4.65,2.00),(-5.39,1.65)):
  local=(z-tZ)/(c+.11*s)
  x=(-.11*c+s)*local+tX
  minimum=min(minimum,r-1.34/c-abs(x-.61))
assert minimum>.15
# Steering rim 15.65 cm plus <=1.46 cm actual tube, arc offsets <0.42.
# Grip X23 plus -14-degree pitch plus 0.42 tube bound still leaves shroud.
sep=(36.7-1.822-.073*9.0)-(23.+.42+17.11*math.sin(math.radians(14))+1.46)
assert sep>4.9
print(f'ZR1 throat normalized min {min(g[1:-1]):.6f}, arch clearance min normalized {min(arch):.6f}')
print(f'DB11 normalized separation to lower grille min {min(bridge):.5f}')
print(f'Camaro conservative collar-to-shifted shaft clearance >{minimum:.4f} cm')
print(f'MC20 steering wheel to brow X conservative design gap >{sep:.3f} cm')
