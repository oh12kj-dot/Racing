from pathlib import Path
import numpy as np
p=Path('mc-alloy/tools/audit_mc20_window_alloy.py');z=np.load('mc_3windows.npz')
def pts(k):return repr(z[k].round(4).tolist())
s='''"""OEM white MC20 coupe alloy: geometry/heldout projection witness, not a render.
Source coordinates: Maserati exterior-01 side working crop 755x294 and original
hero desktop 1500x844. The side upper left-wheel group sets the contour. The
other two side groups are checks. Forequarter uses one wheel phase but no
per-polygon translation, rotation, scale or individual fit.
"""
import re
from pathlib import Path
import numpy as np
D=Path(__file__).resolve().parents[1]/'ue/Source/RaceSpectator'
src=(D/'RoadMc20WindowAlloy.inl').read_text()
assert 'J<3' in src and 'S==2?CutFace:DarkCast' in src
P=np.array([[float(x),float(y)] for x,y in re.findall(r'{([-+.0-9]+),([-+.0-9]+)}',src.split('McWindow[] = {')[1].split('};')[0])]);N=len(P);assert N==19
def curve(t):
 t=np.asarray(t);i=np.floor(t).astype(int);s=(t%1)[:,None]
 A=P[i%N];B=P[(i+1)%N];U=(P[(i+1)%N]-P[(i-1)%N])*.27;V=(P[(i+2)%N]-A)*.27
 return A*(1+s*s*(2*s-3))+U*(s*(1-s)*(1-s))+B*(s*s*(3-2*s))+V*(s*s*(s-1))
def rot(a):
 a=np.radians(a);return np.array([[np.cos(a),np.sin(a)],[-np.sin(a),np.cos(a)]])
sc=np.array([192.2,159.4]);sb=np.array([[35.5,-.5],[.5,-34.5]])
fc=np.array([694.4,502.7]);fb=np.array([[67.1,9.1],[-8.5,-77.5]])
ax=np.array('''+pts('check')+''')
left=np.array('''+pts('check_l')+''')
right=np.array('''+pts('check_r')+''')
oblique=np.array('''+pts('fit')+''')
def err(A,V):return np.sqrt(np.mean(np.min(np.sum((V[None,:]-A[:,None])**2,axis=2),axis=1)))
lp=curve(np.arange(N*3)/3.);smooth=np.concatenate([a+(b-a)*np.arange(20)[:,None]/20. for a,b in zip(lp,np.roll(lp,-1,0))])
def projection(c,b,a):return (smooth@rot(a))@b.T+c
side=[err(k,projection(sc,sb,ang)) for ang,k in [(0,ax),(120,left),(240,right)]]
hero=[(float(err(oblique,projection(fc,fb,a))),a) for a in np.arange(-15,16,.25)]
error,phase=min(hero)
assert max(side)<2.6 and error<4.,(side,error)
print('3 independent physical windows per wheel, using 19 boundary stations and 57 machined spans; side RMS',np.round(side,2),'px')
print('Forequarter upper cut RMS %.2f px (recorded best rigid wheel phase %.2f deg, no shape warping)'%(error,phase))
T=np.arange(N*3)/3.;Q=curve(T);D0=curve(T+.002)-curve(T-.002);D0=D0/np.linalg.norm(D0,axis=1)[:,None];Out=np.stack([-D0[:,1],D0[:,0]],axis=1)
R=np.linalg.norm(Q,axis=1);L=25.26
offsets=np.array([-1.03,-.70,-.43,.20,.60,1.14]);depths=np.array([3.66,1.78,1.06,.99,1.38,3.55])
rings=Q[:,None,:]*L+Out[:,None,:]*offsets[None,:,None];rad=np.linalg.norm(rings,axis=2)
assert rad.max()<L+.35 and rad.min()>6.,(rad.min(),rad.max())
# All five profile strips remain continuous, non-inverted in the wheel plane;
# the outward band is allowed to merge deliberately into the metal barrel.
cross=lambda a,b:a[:,0]*b[:,1]-a[:,1]*b[:,0]
for j in range(5):
 A,B=rings[:,j],rings[:,j+1];v,w=np.roll(A,-1,axis=0),np.roll(B,-1,axis=0)
 assert np.min(cross(v-A,B-A))>0 and np.min(cross(w-v,B-v))>0
# Face/carrier not a filled disc: a complete visible angular wheel window must remain open.
middle=np.array([0,.660])*L
def inside(points,X):
 v=np.roll(points,-1,0);mask=(points[:,1]>X[1])!=(v[:,1]>X[1])
 a,b=points[mask],v[mask];x=a[:,0]+(X[1]-a[:,1])*(b[:,0]-a[:,0])/(b[:,1]-a[:,1]);return sum(x>X[0])%2
assert inside(rings[:,0,:],middle)
# For all 360 wheel angles, a radiant swept rear/front fixed caliper cannot meet
# a rail or web when their circumferential swept r/y envelopes are separated.
yy=depths[None,:]+.93*(1.-np.clip(R,0,1))[:,None];minima=[]
for rotor in [19.3,17.85]:
 tr=np.linspace(0,1,121);al=np.linspace(0,2*np.pi,121);rt,ph=np.meshgrid(tr,al,indexing='ij');tall=.62+.38*np.sin(np.pi*rt)
 RR=rotor-.46+tall*2.51*np.sign(np.cos(ph))*abs(np.cos(ph))**.55
 DEP=7.74-tall*3.38*np.sign(np.sin(ph))*abs(np.sin(ph))**.63
 # Conservative: face deepest point among rail and web in the corresponding radial interval ±0.1 cm.
 low=999.
 for rr in np.arange(14.5,22.5,.12):
  cal=DEP[abs(RR-rr)<.12]
  if not len(cal):continue
  rail=yy[np.abs(rad-rr)<.77]
  t=(rr-4.22)/(L-.62-4.22);web=2.95+.45*(2*t-1)**2+1.23
  low=min(low,cal.min()-max(web,rail.max() if rail.size else 0))
 minima.append(low)
assert min(minima)>.08,minima
print('Front/rear wheel rail/web vs fixed caliper swept radial supports, sampled min axial separation cm:',np.round(minima,3))
'''
p.write_text(s,encoding='utf8')
