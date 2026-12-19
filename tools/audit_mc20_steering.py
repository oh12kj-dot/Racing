"""Two original MC20 coupe photos; apparent ratios are not model dimensions."""
from pathlib import Path
from math import exp,pi,sin,cos,hypot
S=(Path(__file__).resolve().parents[1]/'ue/Source/RaceSpectator/RoadMc20Steering.h').read_text()
def run():
    assert 'R=15.65' in S and 'Knob(-.97,S*7.43,-4.31)' in S
    assert '+.65*FMesh::Round' in S and '*(1.65+.82*Ease(T))' in S
    radial=1.43+.16*exp(-(.14/.27)**2);old=2*(15.65+1.46);new=2*(15.65+radial)
    # Both 730x411 working images; 05 is oblique, so the control ratio is
    # directional only. Endpoints picked on the same projected horizontal axis.
    for cam,span,dist in [('OEM 02 fit',508-91,395-219),('OEM 05 oblique',425-157,365-262)]:
        target=dist/span;b=(2*10.25)/old;a=(2*7.43)/new
        print('%s: apparent centre spacing/wheel span %.3f; model %.3f -> %.3f'%(cam,target,b,a))
        assert abs(a-target)<abs(b-target)
    print('02 selector drop / rim width: photo %.3f, old %.3f, new %.3f'%
          ((268-213)/(508-91),(.56+1.88)/old,(.37+4.31)/new))
    print('02 selector diameter / width: photo %.3f..%.3f, old rod diameter %.3f, new %.3f'%
          (29/(508-91),33/(508-91),1.64/old,2.5/new))
    for a in [-pi/2,pi/2,0,pi]:
        sn,cs=sin(a),cos(a);d=-cs-.64;hinge=0 if d<-.06 else d if d>.06 else (d+.06)**2/.24
        v=(15.65*sn,15.65*(cs+.5*hinge));oldv=(15.65*sn,15.65*(cs if cs>=-.64 else -.64+(cs+.64)*.5))
        assert hypot(v[0]-oldv[0],v[1]-oldv[1])<1e-8
if __name__=='__main__':run()
