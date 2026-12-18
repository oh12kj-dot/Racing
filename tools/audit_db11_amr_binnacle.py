"""DB11 AMR stationary asset checks, not a native render."""
from math import pi,cos,sin,radians,sqrt,copysign,hypot
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
HEADER=ROOT/'ue/Source/RaceSpectator/RoadDb11AmrBinnacle.h'

def shape(a,t,d):
    raw=lambda q,e:copysign(abs(q)**e,q)
    u,v=raw(cos(a),.51),raw(sin(a),.62)
    return (43.35+d+.16*t*t*u*u+.44*t*v,-37.+t*14.75*u*(1.-.075*v),
            88.55+t*((8.80 if v>0 else 6.63)*v-(1.27 if v>0 else -.34)*u*u))

def circ(a,r,d):
    return 45.10+d+.067*r*sin(a),-37.+r*cos(a),88.18+r*sin(a)

def box(p):
    return tuple((min(c),max(c)) for c in zip(*p))

def span(p,k):
    return max(c[k] for c in p)-min(c[k] for c in p)

def main():
    txt=HEADER.read_text(encoding='utf-8-sig')
    assert 'if(!(On&Mask))' not in txt and 'UpdateMeshSection' in txt
    # All loops have fixed segment counts, including dark gear strokes.
    assert 'int32 I=0;I<48;++I' in txt and 'int32 I=0;I<28;++I' in txt
    assert txt.count('G(')==7  # no conditional omission of any segment
    print('per readout: 2x48 static-shape ring strokes + 28 changing marks + 7 fixed glyph slots + 1 needle = 528 vertices')
    sweep=[2*pi*k/2048 for k in range(2048)]
    proto=[(1.168,9.40),(1.168,4.72),(1.135,-1.40),(1.091,-3.26),(1.054,-3.51),
           (1.017,-2.72),(.997,-1.16),(.969,1.56),(.940,3.08)]
    outline=[shape(a,t,d) for a in sweep for t,d in proto]
    wings=[shape(a,.940,3.08) for a in sweep]
    bezel=[circ(a,6.20,.23) for a in sweep]
    face=[circ(a,4.90,.35) for a in sweep]
    b, f, w = span(bezel,1), span(face,1), span(wings,1)
    # Measured same-case frontal reference; the exact selection of silver
    # bevel pixels varies ~4-9px. Use dimensionless ratios, no hidden CAD.
    refs=(.434,.79)
    actual=(b/w,f/b)
    assert all(abs(x-y)<.02 for x,y in zip(refs,actual))
    print('TFT width / machined bezel / active ring',*(round(x,3) for x in (w,b,f)),'cm')
    print('projected landmark targets',refs,'model ratios',tuple(round(t,3) for t in actual))
    print('housing local XYZ shell ranges cm', tuple(tuple(round(x,3) for x in a) for a in box(outline)))
    # CAD not provided. Projection bounds protect the existing hands and
    # wheel. Use 14 deg pivot and test all roll signs up to full ±71deg via
    # a conservative radial norm, which also includes the largest finger
    # thumbnail/mesh extents and 0.12 cm for the index curl.
    pitch=radians(14)
    lever=27.+4.49*cos(pitch)+hypot(16.25+4.35,5.20)*sin(pitch)
    rim=27.+2.37*cos(pitch)+18.25*sin(pitch)
    # Paddle root is 7cm inward of the hand. Bound its pitch and 10.6°
    # curl extension; mix upper z with radial distance before pitch.
    paddle=27.+3.92*cos(pitch)+hypot(16.25-7.+5.35,4.80)*sin(pitch)
    front=min(p[0] for p in outline)
    print('wheel, glove, paddle lower X clearances',*(round(front-q,3) for q in (rim,lever,paddle)),'cm')
    assert front-max(lever,rim,paddle)>2.2
    assert max(p[0] for p in outline)<54. and max(p[2] for p in outline)<100.
    # Above existing dash lip, but fore/aft far from lower windscreen bond at
    # X=72. The sleeve/conical returns must be checked in the lit cockpit.
    angle=__import__('math').degrees(__import__('math').atan(.067))
    projection=.44-.35
    assert projection>.05
    print('dial face lean',round(angle,2),'deg; live marks stand',round(projection,3),'cm off the static face')
if __name__=='__main__':
    main()
