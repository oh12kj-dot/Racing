"""Projection on the actual photographed edge, not the invisible aperture's bbox."""
from math import radians,sqrt
from audit_camaro_zl1_fascia import skin,rims,camera,NOSE
from pathlib import Path
axial=[(325,194,607),(339,186,615),(352,185,619),(366,187,617),(379,189,615),
       (393,193,611),(408,197,606),(425,202,601),(434,205,598)]
quarter=[(427,106),(432,108),(437,110),(442,111),(447,111),(452,109),(457,107),
         (462,106),(467,104),(472,102),(477,100),(482,98),(487,96),(492,94)]
A=camera((1000,0,105),(400,295),2830,mirror=True)
H=camera((493.1782348769,-927.1835691961,49.9900408122),(532.8613905881,414.689905903),
         2225.2054994958,radians(-.9243423355))
def crosses(samples,y):
    crossing=[]
    for (x1,y1),(x2,y2) in zip(samples,samples[1:]+samples[:1]):
        if y1<=y<y2 or y2<=y<y1:crossing.append(x1+((y-y1)/(y2-y1))*(x2-x1))
    return min(crossing),max(crossing)
def rms(errors):return sqrt(sum(x*x for x in errors)/len(errors))
def audit():
    header=(Path(__file__).resolve().parents[1]/'ue/Source/RaceSpectator/RoadGmArt.h').read_text(encoding="utf-8")
    assert 'MouthRail=2.5*Ease((A-.38)/.19)*Ease((.714-A)/.082)' in header
    assert 'U*=.924+.076*V+.055*Bell((V+.35)/.75)' in header
    results=[]
    for key,shape,form in [('old',False,False),('axial alone',True,False),('two camera',True,True)]:
        pts=[skin(NOSE,u,v,True,form) for u,v in rims(2,True,shape)]
        front=[A(p) for p in pts];qtr=[H(p) for p in pts]
        ax=[e for y,x,z in axial for e in (crosses(front,y)[0]-x,crosses(front,y)[1]-z)]
        ob=[crosses(qtr,y)[1]-x for y,x in quarter]
        results.append((rms(ax),rms(ob)))
        print('%s: nine axial rows %.2f; fourteen near rail rows %.2f; signed oblique range %.2f..%.2f px'%
              (key,rms(ax),rms(ob),min(ob),max(ob)))
    assert results[-1][0]<results[-2][0] and results[-1][1]<min(x[1] for x in results[:-1])
    # Effect confined to the quarter ahead of wheel arch. Eye, glazing,
    # indicator and wheel bounds independent of the lower fascia press.
    for k in (0,1):
        assert max(abs(skin(NOSE,u,v,True,False)[0]-skin(NOSE,u,v,True,True)[0])
                   for u,v in rims(k,True))<1e-6
    corners=[abs(skin(NOSE,u,v,True,False)[0]-skin(NOSE,u,v,True,True)[0])
             for u,v in rims(3,True)]
    print('Near cooler surround max longitudinal change, cm:',round(max(corners),2))
    assert max(corners)<1.6
if __name__=='__main__':audit()
