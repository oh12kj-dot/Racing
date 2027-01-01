"""Bounded neutral/full-selector palm support sweep, RoadHumanV2 08e61bc1.
Source-equivalent contact anchor and limb lengths; approximates logged neutral
body/load/steer with zero gaze/load. No geometry or runtime gate claim.
"""
from road_v2_fit_search import *
import csv

def run(f,rest,h,tilt,side,knob,reach,station_angle,extra_roll,knob_angle):
    sign=1. if side=='L' else -1.;R=rot_y(-tilt);up=lambda n:h+R@rest[n]
    u,l,w=[n+'_'+side for n in ('upperarm','forearm','hand')]; s=up(u);cl=up('clavicle_'+side)
    refgrip=np.array([37.,sign*12.18,54.2281923]);mid='finger_2_1_'+side
    U=unit(rest[mid]-rest[w]);V=unit(rest['finger_3_1_'+side]-rest['finger_0_1_'+side]);N=np.cross(U,V)*(-1 if sign>0 else 1)
    refpad=rest[w]+5.265*U-2.184*N
    wheelQ=rot_y(14.);station=axis_rot([1,0,0],sign*station_angle);D=wheelQ@station@rot_y(-math.degrees(math.atan(.32)))
    rim=f['wheel']+wheelQ@station@np.array([0,sign*f['radius'],0]);axis=unit(wheelQ@station@np.array([0,0,1.]));project=lambda p:unit(p-axis*np.dot(p,axis))
    roll=float(np.clip(signed_axis(axis,project(D@unit(refgrip-rest[w])),project(unit(rim-s))),-35,35))+extra_roll
    D=axis_rot(axis,roll)@D
    probe=rim+axis*np.dot(D@(refpad-refgrip),axis);x,y,z=wheelQ.T@(probe-f['wheel']); r=np.hypot(y,z);uu,vv=y/r,z/r
    thumb=math.exp(-((abs(vv)-.264)/.167)**2) if f['family']==0 else 0.; rr=16.92+.38*uu*uu if f['family']==7 else f['radius'];a=1.48 if f['family']==7 else 1.77+.28*thumb;b=1.47 if f['family']==7 else a
    center=f['wheel']+wheelQ@np.array([-.327*thumb,rr*uu,rr*vv]);rad=wheelQ@np.array([0,uu,vv]);ax=wheelQ@np.array([1,0,0]);tan=np.cross(rad,ax);n=unit(D@N-np.dot(D@N,tan)*tan)
    radius=1/math.sqrt((np.dot(n,ax)/a)**2+(np.dot(n,rad)/b)**2);support=center+n*(radius+.08)
    if reach==1:
        approach=unit(knob-s);dorsal=unit(np.array([0,0,1.])-approach*approach[2]);k=math.radians(knob_angle);A=approach*math.cos(k)+dorsal*math.sin(k);Nnew=dorsal*math.cos(k)-approach*math.sin(k);O=align(U,A);D=axis_rot(A,signed_axis(A,O@N,Nnew))@O;radius=1/math.sqrt(sum((Nnew/np.array([3.01,3.16,3.36]))**2));support=knob+Nnew*(radius+.08)
    at=lambda n:support+D@(rest[n]-refpad);across=D@V;U0=D@U; best=None
    for pro in (0.,5.):
      SQ=axis_rot(R@np.array([0,0,1.]),-sign*pro);shoulder=cl+SQ@(s-cl)
      for pole in (-.45,-.20,.12):
        P=np.array([-.42,sign*pole,-1.]);w0=at(w);sol=bounded_chain(shoulder,w0,P,33.9,27.2)
        if sol is None:continue
        along=unit(w0-sol[1]);raw=math.degrees(math.atan2(np.dot(along,np.cross(U0,across)),np.dot(along,U0)));pal=np.clip(-.8*raw,-20,20);t0,t1,t2=[f'thumb_{i}_{side}' for i in (1,2,3)];tr=np.linalg.norm(rest[t0]-rest[t1])+np.linalg.norm(rest[t1]-rest[t2])-.03
        for _ in range(5):
            if np.linalg.norm(support+axis_rot(across,pal)@(at(t0)-support)-at(t2))<=tr:break
            pal*=.5
        PQ=axis_rot(across,pal); wrist=support+PQ@(w0-support);sol=bounded_chain(shoulder,wrist,P,33.9,27.2)
        if sol is None:continue
        root,e,el,err=sol;wa=angle(wrist-e,PQ@U0);score=wa+100*err+max(0,el-145)*3+max(0,20-el)*3+abs(pole+.25)*4+pro*.6
        if best is None or score<best[0]:best=(score,el,wa,err,pro,pole,pal,support.tolist(),wrist.tolist(),roll,root,e,PQ@D)
    return best

def main():
    root=Path(__file__).resolve().parents[2]; p=root/'target/driver-redesign-20261229';fit=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');rest={r['name']:np.array([float(r[k+'_cm']) for k in 'xyz']) for r in csv.DictReader((p/'runtime-v15-scapula/cockpit.txt.bones.csv').open())}
    cases=[(0,'R',[-28,-37,50.35],25,[4,0,56],0,10),(0,'L',[-28,-37,50.35],25,[4,0,56],0,10),(7,'R',[-36,37,52.2],0,[5.75,-4.1,62.107],0,18),(7,'L',[-36,37,52.2],0,[5.75,-4.1,62.107],0,18),(7,'R',[-36,37,52.2],0,[5.75,-4.1,62.107],1,18),(7,'R',[-36,37,52.2],0,[3.05,-4.1,62.181],1,18),(7,'R',[-36,37,52.2],0,[.631,-4.1,61.546],1,18)]
    for id,side,h,tilt,k,reach,station in cases:
        h=np.array(h);k=np.array(k);base=run(fit[id],rest,h,tilt,side,k,reach,station,0,33);rows=[]
        for sa in ([station] if reach else [station-10,station-5,station,station+5,station+10]):
            for ro in ([0] if reach else [-30,-20,-10,0,10,20,30]):
                for ka in ([23,28,33,38,43,48,53,58,63] if reach else [33]):
                    t=run(fit[id],rest,h,tilt,side,k,reach,sa,ro,ka)
                    if t and t[1]<=145 and t[2]<=45 and t[3]<=.3:rows.append((t[2]+.15*abs(sa-station)+.1*abs(ro)+.1*abs(ka-33),sa,ro,ka,t))
        rows.sort(key=lambda r:r[0]);print(NAMES[id],side,'reach',reach,'knob',k,'baseline',base[:4] if base else None,'feasible',len(rows),'top',[(x[0],x[1],x[2],x[3],x[4][:10]) for x in rows[:3]],flush=True)
if __name__=='__main__':main()
