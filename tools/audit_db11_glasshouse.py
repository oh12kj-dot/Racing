"""Analytic audit of the DB11 AMR rear roof and quarter glass. No UE needed."""
from math import atan2, copysign, cos, degrees, exp, hypot, pi, radians, sin, sqrt
from pathlib import Path
import json
import re

ROOT=Path(__file__).resolve().parents[1]
UE=ROOT/'ue/Source/RaceSpectator'
DOC=json.loads((ROOT/'docs/road-metrology/r8/exterior_camera_working.json').read_text(encoding="utf-8"))
ART=(UE/'RoadDb11Mc20Art.h').read_text(encoding='utf-8-sig')
CUT=(UE/'RoadDb11Glasshouse.h').read_text(encoding='utf-8-sig')
SKIN=(UE/'RoadDb11Mc20Skin.h').read_text(encoding='utf-8-sig')


def array(s, name):
    hit=re.search(r'\b'+name+r'\[\]\s*=\s*\{(.*?)\};',s,re.S)
    return [tuple(map(float,p.split(','))) for p in re.findall(r'\{([0-9.,\s-]+)\}',hit[1])]


S=tuple(array(ART,'DbSide'))
R=[(q,foot,top,h) for q,_,foot,top,h in array(ART,'DbRoof')]
C=array(CUT,'DbQuarterTail')
H=array((UE/'DriverWear.h').read_text(encoding='utf-8-sig'),'Rings')
CFG=re.search(r'Bell\(\(Q\+([\d.]+)\)/([\d.]+)\)\*Ease\(\(-Q-20\.\)/36\.\)',SKIN)
CENTRE,WIDTH=map(float,CFG.groups())
PINCH=float(re.search(r'([\d.]+)\*DbRearDraw;',SKIN)[1])
POWER=float(re.search(r'1\.\+([\d.]+)\*DbRearDraw',SKIN)[1])
CAP=float(re.search(r'Mc\?0\.:([\d.]+)\*Crown\*Bell',SKIN)[1])


def sat(x): return min(1.,max(0.,x))
def ease(t):
    t=sat(t)
    return t*t*(3.-2.*t)
def lerp(a,b,t): return a+(b-a)*t
def bell(t): return exp(-t*t)
def slope(a,b): return 2.*a*b/(a+b) if a*b>0. else 0.
def sub(a,b): return tuple(x-y for x,y in zip(a,b))
def add(a,b): return tuple(x+y for x,y in zip(a,b))
def mul(a,t): return tuple(x*t for x in a)
def dot(a,b): return sum(x*y for x,y in zip(a,b))
def norm(a): return sqrt(dot(a,a))
def unit(a): return mul(a,1./norm(a))
def cross(a,b): return (a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0])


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


def body(q,u):
    w,_,belt,mid=rows(S,q)
    a=abs(u)
    mid_g=bell((q+23.)/93.)
    # Roof refers only to the top skin (v=1) between Q=-174 and +72,
    # outside both front and rear press rolls. No wheel-arch term survives.
    width=w-1.07*.4**2-3.9*mid_g*bell(.69/.24)+1.45*mid_g*bell(.935/.092)+.98*mid_g*bell(.24/.20)
    h=lerp(mid,belt,a*a)+1.42*bell((a-.824)/.12)*bell((q-123.)/66.)+1.66*bell((a-.577)/.102)*bell((q-114.)/62.)
    h-=.94*bell((a-.509)/.096)*ease((q-89.)/16.)*ease((222.-q)/21.)
    h-=3.07*bell((a-.774)/.163)*ease((q-173.)/42.)*ease((245.-q)/11.)
    h+=1.35*bell((a-.886)/.107)*bell((q-156.)/30.)
    return q,u*width,h


def roof(q,u,new,cap=True):
    foot,top,h=rows(R,q)
    crown=(4.2+.68*bell((q-26.)/28.))*ease((q+174.)/24.)*ease((72.-q)/27.)
    run=ease((q+174.)/19.)*ease((72.-q)/20.)
    curve=(-3.1 if q<0. else 6.55)*ease((abs(q)-12.)/63.)*run
    pinch=bell((q+CENTRE)/WIDTH)*ease((-q-20.)/36.) if new else 0.
    top-=PINCH*pinch
    w=rows(S,q)[0]
    side=copysign(1.,u)
    a=abs(u)
    fade=sat((a-.72)/.087)
    t=a/.72
    lift=(CAP*crown*bell((q+116.)/43.)*ease((-q-20.)/36.)) if new and cap else 0.
    lift*=t**3 if a<=.72 else 1.-3.*fade**2+2.*fade**3+(3.*.087/.72)*(fade-2.*fade**2+fade**3)
    if q<=-173.999 or q>=71.999:
        return body(q,foot*u/w)
    if a<=.72:
        t=a/.72; p=body(q,foot*u/w)
        return lerp(p[0],q+curve*t*t,run),side*lerp(abs(p[1]),top*t,run),lerp(p[2],h-crown*t*t,run)+lift
    bond=body(q,side*foot/w)
    corner=tuple(lerp(x,y,run) for x,y in zip(body(q,side*.72*foot/w),(q+curve,side*top,h-crown)))
    t=(a-.72)/.28
    wing=.085*t+.915*t**(1.+POWER*pinch)
    bow=sin(pi*t)*run
    return lerp(corner[0],bond[0],t),lerp(corner[1],bond[1],wing)+side*2.35*bow,lerp(corner[2],bond[2],t)+1.75*bow+lift


def project(k,p):
    D=DOC[k]['model_guess']
    eye=D['camera_eye_cm']; px,py=D['pp_px']; f=D['focal_px']; r=radians(D['roll_deg'])
    F=unit(sub((0.,0.,55.),eye)); R=unit(cross((0.,0.,1.),F)); U=cross(F,R)
    A=add(mul(R,cos(r)),mul(U,sin(r))); B=sub(mul(U,cos(r)),mul(R,sin(r)))
    d=sub(p,eye); scale=f/dot(d,F)
    return (px+scale*dot(d,A))*1320./1042.,(py-scale*dot(d,B))*1320./1042.


def post(u):
    t=sat((u-C[0][0])/(C[-1][0]-C[0][0]))
    return lerp(C[0][1],C[-1][1],t)-.46*sin(pi*t)



def silhouette():
    # 14 additional outline points per frame, selected apart from the
    # five pane targets. Coordinates are on the camera fit's 1042 canvas.
    outline={
        'db_side':((369,309),(397,291),(429,276),(464,263),(496,253),(527,248),(564,245),
                   (600,247),(640,249),(678,253),(720,258),(759,264),(799,272),(836,282)),
        'db_hold':((379,284),(408,268),(441,255),(473,249),(511,247),(553,246),(599,246),
                   (637,249),(672,254),(703,262),(742,274),(770,286),(799,298),(823,309)),
    }
    # Bin contour predictions once per view. Use the same fit and support
    # for all three versions; resolution is enough to detect ~2px regression.
    for k,obs in outline.items():
        out=[]
        for stage in range(3):
            sky=[1e8]*1043
            for j in range(985):
                q=-174.+.25*j
                for i in range(58):
                    u=min(1.,-1.+.035*i)
                    x,y=mul(project(k,roof(q,u,stage>0,stage==2)),1042./1320.)
                    xi=round(x)
                    if 0<=xi<len(sky):
                        sky[xi]=min(y,sky[xi])
            r=[sky[x]-y for x,y in obs]
            assert max(r)<100.
            out.append(sqrt(dot(r,r)/len(r)))
        print(k,'held-aside whole roof RMS old/width-only/crowned:',*(round(y,2) for y in out))
        assert out[2]<out[0]+.55

def z_at_xy(x,y,new):
    q=x
    for _ in range(3):
        lo,hi=0.,1.
        for _ in range(18):
            u=(lo+hi)/2.
            if abs(roof(q,-u,new)[1])>abs(y): hi=u
            else: lo=u
        p=roof(q,-(hi+lo)/2.,new)
        q+=x-p[0]
    return p[2]


def helmet():
    # Full authored shell ring plus 0.51 visor build, 0.29 uplift. Use
    # the exact UE rotator axes with ±17° yaw and ± modeled driver shift.
    result=[]
    for fore in (-1.48,0.,1.48):
        for across in (-1.32,0.,1.32):
            pitch=radians(-3.-1.82*fore); roll=radians(-1.8*across)
            cp,sp=cos(pitch),sin(pitch); cr,sr=cos(roll),sin(roll)
            for yaw in (-17.,0.,17.):
                cy,sy=cos(radians(yaw)),sin(radians(yaw))
                X=(cp*cy,cp*sy,sp)
                Y=(sr*sp*cy-cr*sy,sr*sp*sy+cr*cy,-sr*cp)
                Z=(-(cr*sp*cy+sr*sy),cy*sr-cr*sp*sy,cr*cp)
                for ht,nose,aft,hw in H:
                    if ht<6.: continue
                    for j in range(16):
                        a=pi*j/8.
                        b,c=copysign(abs(cos(a))**.92,cos(a)),copysign(abs(sin(a))**.92,sin(a))
                        p=add((-34.+fore,-37.+across,108.+.29),
                              add(add(mul(X,(nose+aft)/2.+((nose-aft)/2.+.51)*b),
                                      mul(Y,(hw+.51)*c)),mul(Z,ht)))
                        result.append(p)
    result=[min(z_at_xy(x,y,m)-z for x,y,z in result) for m in (False,True)]
    print('modeled helmet-to-roof minimum (cm), old/new:',*(round(x,3) for x in result))
    assert result[-1]>1.9 and result[-1]>=result[0]-.25


def main():
    marks=(
        ('front upper',(859,347),(624,352),(-63,.746),C[0][::-1]),
        ('front lower',(828,405),(586,402),(-63,.965),C[-1][::-1]),
        ('tail',(969,382),(682,391),(-120,.965),C[5][::-1]),
        ('upper sweep',(913,356),(652,367),(-87,.746),C[2][::-1]),
        ('lower sweep',(898,394),(648,398),(-87,.965),C[8][::-1]),
    )
    for k,j in (('db_side',1),('db_hold',2)):
        er=[[],[]]
        for mark in marks:
            for n in (0,1):
                q,u=mark[3+n]
                p=roof(q,-u,bool(n))
                pr=project(k,p); d=norm(sub(pr,mark[j])); er[n].append(d)
                print(k,mark[0],('old','new')[n],tuple(round(x,2) for x in pr),round(d,2))
        rms=lambda a:sqrt(dot(a,a)/len(a))
        print(k,'RMS px old/new:',*(round(rms(a),2) for a in er))
        assert rms(er[1])<10. and rms(er[1])<.5*rms(er[0])
    a=roof(C[0][1],-C[0][0],True); b=roof(C[-1][1],-C[-1][0],True)
    print('B seam rakes fore/aft from vertical by',round(degrees(atan2(b[0]-a[0],a[2]-b[2])),2),'deg')
    gap=[]
    for j in range(1536):
        u=lerp(C[0][0],C[-1][0],j/1535.)
        gap.append(post(u)-rows(C,u)[0])
    assert min(gap)>-1e-10 and max(gap)>41.
    X=[-152.+132.*k/132 for k in range(132)]
    half=1e-3
    dy=[]; jac=[]
    for q in X:
        for u in (.255+.743*k/80 for k in range(81)):
            dq=mul(sub(roof(q+half,-u,True),roof(q-half,-u,True)),.5/half)
            du=mul(sub(roof(q,-(u+half),True),roof(q,-(u-half),True)),.5/half)
            dy.append(-du[1]); jac.append(-cross(dq,du)[2])
    print('positive aft quarter transverse derivative/jacobian',round(min(dy),2),round(min(jac),2))
    assert min(dy)>12. and min(jac)>10.
    for q in [-174,-166,-140,-108,-96,-45,-20,0,32,72]:
        assert norm(sub(roof(q,-1.,True),roof(q,-1.,False)))<1e-9
    assert all(roof(q,-u,True)==roof(q,-u,False) for q in (-20.,-5.,15.,35.,72.) for u in (.3,.71,.76,.95))
    helmet()
    silhouette()


if __name__=='__main__':
    main()
