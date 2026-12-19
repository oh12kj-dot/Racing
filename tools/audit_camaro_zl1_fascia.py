"""Two-photo numerical witness for the 2024 Camaro ZL1 1LE nose, no dependencies.

Not a render or photogrammetric certificate. The frontal camera is a width-
anchored pinhole approximation; the oblique camera was independently
estimated from both rims in road-metrology/r8. No reference image is copied.
"""
from math import cos, sin, exp, sqrt, pi, copysign

S = (
    (-244,94.,99.),(-221,95.10,99.),(-176,95.20,99.),(-140.55,95.25,101.),
    (-102,95.21,99.),(-64,93.,93.),(-22,91.6,92.),(32,91.6,93.),
    (70,92.9,94.),(102,94.8,94.5),(140.55,95.20,95.),
    (176,95.12,92.4),(204,93.8,88.8),(239.2,92.9,82.),
)
NOSE = 239.2
OLD = ((-.746,.885,.191,.096,-.11,.51),(0.,.875,.523,.066,0.,.46),
       (0.,.394,.649,.268,0.,.42),(-.794,.363,.135,.177,-.34,.52))
NEW = ((-.780,.8765,.2035,.1008,.270,.700),(0.,.889,.530,.0877,0.,.431),
       (0.,.414,.651,.277,0.,.35),(-.822,.378,.150,.190,-.104,.35))
PANEL = ((-1.,-.545,.720,1.),(-.545,.545,.720,1.),
         (-.652,.652,.088,.720),(-1.,-.652,.088,.720))
NAMES = ('lamp','mail slot','main mouth','near corner')
REF_A = ((85,227,240,290),(211,589,247,287),(183,620,315,453),(65,175,336,427))
REF_H = {0: (121,217,370,403), 3: (114,206,437,495)}

def sat(t): return min(1.,max(0.,t))
def ease(t):
    t = sat(t)
    return t*t*(3-2*t)
def bell(t): return exp(-t*t)
def lerp(a,b,t): return a+(b-a)*t
def dot(a,b): return sum(x*y for x,y in zip(a,b))
def minus(a,b): return tuple(x-y for x,y in zip(a,b))
def unit(v): return tuple(x/sqrt(dot(v,v)) for x in v)
def cross(a,b):
    return (a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0])

def body(q):
    i = 1
    while i < len(S)-1 and q > S[i][0]:
        i += 1
    a,b,p,n = S[i-1],S[i],S[max(0,i-2)],S[min(len(S)-1,i+1)]
    span = b[0]-a[0]
    t = sat((q-a[0])/span)
    return tuple(
        (2*t**3-3*t*t+1)*a[k]+(t**3-2*t*t+t)*span*(b[k]-p[k])/(b[0]-p[0])
        +(-2*t**3+3*t*t)*b[k]+(t**3-t*t)*span*(n[k]-a[k])/(n[0]-a[0])
        for k in (1,2)
    )

def run(q):
    t = sat((q-178.2)/61.)
    if t < .12:
        return t*t/(.24*.88)
    if t > .88:
        return 1.-(1.-t)**2/(.24*.88)
    return (t-.06)/.88

def skin(q,u,v,new,rail=True):
    ry = lerp(.143,.095,ease((v-.58)/.35))
    rz = .157 if v>.5 else .061
    fx = sat(1.-(NOSE-q)/15.7)
    fy = sat(1.-(1.-abs(u))/ry)
    fz = sat(1.-min(1.-v,v)/rz)*ease(rz/.071)
    cut = 1.-1./max(1.,sqrt(fx*fx+fy*fy+fz*fz))
    q -= 15.7*fx*cut
    u -= copysign(ry*fy*cut,u)
    v += (-1. if v>.5 else 1.)*rz*fz*cut
    a = abs(u)
    w,h = body(q)
    arch = bell((q-140.55)/59.)+bell((q+140.55)/57.)
    deck = h-4.3*a**4+1.8*arch*bell((a-.82)/.22)+3.1*bell(a/.45)*bell((q-138.)/80.)
    roll = 13.*a**4+3.*(v-.59)**2+4.*bell((a-.9)/.25)*(1.-v)**2
    side = w-5.*(1.-v)**2+bell(q/118.)*(-2.5*bell((v-.44)/.27)+2.*bell((v-.14)/.14))*a*a
    draw = 0.
    if new:
        d = ease((v-.53)/.21)
        draw = run(q)*ease((a-.29)/.63)*(36.4*d+26.5*(1.-d)*ease(v/.19)+.95*ease((.29-v)/.23))
        if rail:
            draw -= run(q)*2.5*ease((a-.38)/.19)*ease((.714-a)/.082)*ease((v-.107)/.17)*ease((.716-v)/.12)
        draw -= 2.45*ease((q-181.)/52.)*bell((v-.734)/.063)*(1.-.4*ease((a-.65)/.35))
    return q-ease((q-176.55)/(NOSE-176.55))*roll-draw, u*side, 15.+v*(deck-15.)

def rims(k,new,mouth_shoulder=True):
    c,d,w,h,tilt,power = (NEW if new else OLD)[k]
    if k==2 and new and mouth_shoulder: power=.24
    s = copysign(1.,c)
    for i in range(1440):
        a = 2*pi*i/1440
        x,y = cos(a),sin(a)
        r = (abs(x)**(2/power)+abs(y)**(2/power))**(-power/2)
        x,y = x*r,y*r
        if k == 0:
            p = s*x
            if new:
                x -= s*.142*(1.-y)*.5*p*p
                y = y*(.94+.06*p)-.055*(1.-p*p)*(1.-y*y)
            else:
                y *= .86+.14*p
                y += .13*(1.-abs(x))**2*(1.-y*y)
        elif k == 2:
            x *= .924+.076*y+(.055*bell((y+.35)/.75) if new and mouth_shoulder else 0.)
        elif k == 3:
            x += s*.11*y*(1.-x*x)
            y *= .94+.047*x*s
        yield c+w*x,d+h*(y+tilt*x)

def camera(eye,pp,focal,roll=0.,mirror=False):
    fwd = unit(minus((0,0,55),eye))
    right = unit(cross((0,0,1),fwd))
    up = cross(fwd,right)
    ax = tuple(cos(roll)*x+sin(roll)*y for x,y in zip(right,up))
    ay = tuple(cos(roll)*y-sin(roll)*x for x,y in zip(right,up))
    def project(p):
        t = minus(p,eye)
        scale = focal/dot(t,fwd)
        return pp[0]+(-1. if mirror else 1.)*scale*dot(t,ax),pp[1]-scale*dot(t,ay)
    return project

def box(a):
    x,y=zip(*a)
    return min(x),max(x),min(y),max(y)

def rmse(x,y): return sqrt(sum((a-b)**2 for a,b in zip(x,y))/len(x))

def main():
    a = camera((1000,0,105),(400,295),2830,mirror=True)
    h = camera((493.1782348769,-927.1835691961,49.9900408122),
               (532.8613905881,414.689905903),2225.2054994958,-.9243423355*pi/180)
    s = camera((-82.2365551136,-570.4542881544,36.4527018051),
               (367.7188307400,294.8334749185),826.7640751663,.24002159315*pi/180)
    for k,name in enumerate(NAMES):
        uv = tuple(rims(k,True))
        u,v = zip(*uv)
        A,B,L,H = PANEL[k]
        pad = min(min(u)-A,B-max(u),min(v)-L,H-max(v))
        assert pad > .010, (name,pad)
        old = [skin(NOSE,u,v,False) for u,v in rims(k,False)]
        new = [skin(NOSE,u,v,True) for u,v in uv]
        x,y,z=zip(*new)
        print(name,pad,
              'XYZ cm',*[tuple(round(t,2) for t in (min(c),max(c))) for c in (x,y,z)])
        print('axial',REF_A[k],*[tuple(round(t,1) for t in box(map(a,pts))) for pts in (old,new)],
              'RMS',*[round(rmse(REF_A[k],box(map(a,pts))),2) for pts in (old,new)])
        if k in REF_H:
            print('fore 3Q',REF_H[k],*[tuple(round(t,1) for t in box(map(h,pts))) for pts in (old,new)],
                  'RMS',*[round(rmse(REF_H[k],box(map(h,pts))),2) for pts in (old,new)])
        if k == 0:
            # The front and bottom edges of the narrow strip are strongly
            # foreshortened; the independently picked visible extent is x39-62.
            print('side witness x39-62',*[tuple(round(t,1) for t in box(map(s,pts))) for pts in (old,new)])
    arch_difference=max(abs(skin(q,u,v,True)[0]-skin(q,u,v,False)[0])
                       for q in (103.75,135.,160.,177.35)
                       for u in (-1.,-.9,.9,1.) for v in (.0,.17,.45,.75,1.))
    assert arch_difference < 1e-8, arch_difference
    # This coordinate test only applies to the press before end-roll
    # singularities; use end and deck finite cross products for those.
    m = min((skin(q+.02,u,v,True)[0]-skin(q-.02,u,v,True)[0])/.04
            for q in (178.2+59*j/160 for j in range(161))
            for u in (i/30 for i in range(29)) for v in (k/25 for k in range(26)))
    assert m > .015, m
    min_lamp_depth = min(skin(NOSE,u,v,True)[0] for u,v in rims(0,True))
    assert min_lamp_depth-3.2 > 177.35, min_lamp_depth
    print('arch fixed',arch_difference,'longitudinal derivative',round(m,4),
          'lamp shell to undeformed arch (cm)',round(min_lamp_depth-3.2-177.35,3))
    front = min(cross(minus(skin(NOSE,u+.001,v,True),skin(NOSE,u-.001,v,True)),
                      minus(skin(NOSE,u,v+.001,True),skin(NOSE,u,v-.001,True)))[0]/.000004
                for u in (i/45 for i in range(-44,45)) for v in (.02+.96*k/32 for k in range(33)))
    assert front > 500., front
    wing = []
    for t in (.01*j for j in range(101)):
        p=skin(NOSE-20.8*t,1.,.174+.039*t,True)
        # The rim is only 0.28cm inward of this exact analytic root.
        wing.append((p[0],p[1],p[2]))
    print('ahead fascia projected area Jacobian',round(front,3),
          'wing root X/Z cm',round(min(t[0] for t in wing),2),
          round(max(t[0] for t in wing),2),round(min(t[2] for t in wing),2),
          round(max(t[2] for t in wing),2))

if __name__=='__main__':
    main()
