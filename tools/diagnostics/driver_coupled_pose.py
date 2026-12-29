"""Coupled adult-head source fixture: retained Crest cage/roof and existing GT3
inertial/gaze extremes, with exact seat-contact and arm-reach torso limiter.
Pure geometry, no UE or race. Actual skinned torso/other body parts pending.
"""
import argparse,json,math,itertools
from collections import defaultdict,Counter
from pathlib import Path
from driver_fit_geometry import load_glb,mesh,buffer,bounds,tri_envelope,actual_ue_triangles
from driver_cage_fit import cells,intersect

def add(a,b):return tuple(x+y for x,y in zip(a,b))
def sub(a,b):return tuple(x-y for x,y in zip(a,b))
def mul(a,k):return tuple(x*k for x in a)
def dot(a,b):return sum(x*y for x,y in zip(a,b))
def cross(a,b):return (a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0])
def norm(a):return math.sqrt(dot(a,a))
def unit(a):return mul(a,1/norm(a))
def clamp(x,a,b):return max(a,min(b,x))
def quat(pitch,yaw,roll):
    p,y,r=(math.radians(t)/2 for t in (pitch,yaw,roll));sp,cp=math.sin(p),math.cos(p);sy,cy=math.sin(y),math.cos(y);sr,cr=math.sin(r),math.cos(r)
    return (cr*sp*sy-sr*cp*cy,-cr*sp*cy-sr*cp*sy,cr*cp*sy-sr*sp*cy,cr*cp*cy+sr*sp*sy)
def axis(a,deg):
    a=unit(a);t=math.radians(deg)/2;return (*mul(a,math.sin(t)),math.cos(t))
def rot(q,v):
    t=mul(cross(q[:3],v),2);return add(v,add(mul(t,q[3]),cross(q[:3],t)))
def inverse(q):return (-q[0],-q[1],-q[2],q[3])
def slerp0(q,u):
    t=math.acos(clamp(q[3],-1,1));s=math.sin(t)
    return (0.,0.,0.,1.) if abs(s)<1e-9 else (*mul(q[:3],math.sin(u*t)/s),math.cos(u*t))
def main():
    ap=argparse.ArgumentParser();ap.add_argument('car',type=Path);ap.add_argument('model',type=Path);ap.add_argument('summary',type=Path);ap.add_argument('header',type=Path);ap.add_argument('out',type=Path);ap.add_argument('--actual-ue-csv',type=Path);ap.add_argument('--rail',type=float,nargs=6);a=ap.parse_args()
    import re
    text=a.header.read_text(encoding='utf8').split('Back[10][5]=')[1].split('};')[0];back=[list(map(float,re.findall(r'-?\d+\.\d+|-?\d+',line))) for line in text.splitlines() if re.search(r'\{[-\d]',line)];assert len(back)==10
    def surface(y,z):
        r=clamp((z-3)/5,0,9);c=clamp((y+16)/8,0,4);i=min(int(r),8);j=min(int(c),3);u=r-i;v=c-j;A,B,C,D=back[i][j],back[i][j+1],back[i+1][j],back[i+1][j+1];return A+(C-A)*u+(D-C)*v if u>=v else A+(B-A)*v+(D-B)*u
    cd,cb=load_glb(a.car);_,cage=mesh(cd,cb,'roll_cage');_,glass=mesh(cd,cb,'glass');cage=actual_ue_triangles(a.actual_ue_csv,'cage') if a.actual_ue_csv else cage;glass=actual_ue_triangles(a.actual_ue_csv,'glass') if a.actual_ue_csv else glass;idx=defaultdict(list);boxes=[bounds(t) for t in cage]
    for i,b in enumerate(boxes):
        for k in cells(b):idx[k].append(i)
    roof_cells=defaultdict(list)
    for t in glass:
        bb=bounds(t)
        for x in range(math.floor(bb[0][0]/5),math.floor(bb[1][0]/5)+1):
            for y in range(math.floor(bb[0][1]/5),math.floor(bb[1][1]/5)+1):roof_cells[(x,y)].append(t)
    roofs={k:tri_envelope(v) for k,v in roof_cells.items()}
    def height(x,y):
        fn=roofs.get((math.floor(x/5),math.floor(y/5)));return fn(x,y) if fn else -1000
    md,mb=load_glb(a.model);summary=json.loads(a.summary.read_text());h=summary['pelvis_vehicle_cm'];neck=mul(next(v['head'] for v in summary['bones'] if v['name']=='head'),100);pts=[];indices=[]
    for pr in md['meshes'][0]['primitives']:
        if md['materials'][pr['material']]['name'] not in ('Helmet_Ceramic','Dark_Visor'):continue
        start=len(pts);pts += [sub((100*x,-100*z,100*y),neck) for x,y,z in buffer(md,mb,pr['attributes']['POSITION'])];ix=[v[0]+start for v in buffer(md,mb,pr['indices'])];indices += [tuple(ix[j+i] for i in range(3)) for j in range(0,len(ix),3)]
    seat=axis((0,1,0),-20.);W=(37.,0.,54.2281923);reachmax=math.sqrt(34.5**2+28.**2-2*34.5*28*math.cos(math.radians(150)));results=[];cache={};scales=Counter();examples=[]
    hc=sub(summary['head_vehicle_cm'],h);rings=((-13.9,7.3,8.9,1.2),(-12.5,10.1,12.4,2.4),(-10.1,11.6,14.5,2.6),(-6.9,12.2,14.7,1.6),(-2.7,12.4,14.3,.4),(1.8,12.3,14.3,-.2),(5.9,11.4,13.7,-.2),(9.6,9.3,11.5,-.8),(12.5,6.1,8.1,-1.8),(14.4,.9,1.3,-3.0))
    rail=(tuple(a.rail[:3]),tuple(a.rail[3:])) if a.rail else ((-95.,35.15,115.30),(-25.,39.70,119.80))
    def clears(point,gaze):
        up=rot(inverse(gaze),(0,0,1))
        if max(h[2]+point[2]+dot(up,add(sub(hc,neck),(shift,0,z)))+math.hypot(up[0]*rx*1.04,up[1]*w) for z,w,rx,shift in rings)<=rail[0][2]:return True
        prev=None
        for z,w,rx,shift in rings:
            row=[]
            for k in range(48):
                a=k*math.pi/24;co=math.cos(a);v=add(sub(hc,neck),(shift+rx*co*(1.04 if co>0 else .93),w*math.sin(a),z));row.append(add(add(h,point),rot(gaze,v)))
            if prev:
                for k in range(48):
                    j=(k+1)%48;b=bounds((prev[k],prev[j],row[k],row[j]));
                    if all(b[0][i]<=rail[1][i] and rail[0][i]<=b[1][i] for i in range(3)):return False
            prev=row
        return True
    for steer,fore,side,heave,yaw in itertools.product((-53.,0.,53.),(-2.6,0.,3.2),(-3.4,0.,3.4),(-.58,0.,.58),(-30.,0.,30.)):
        turn=axis((1.,0.,-.32),steer);lean=quat(-fore*1.5,0.,-side*1.85);requested=(fore*.30,side*.32,heave*.35);n=norm(requested);requested=mul(requested,1.6/n) if n>1.6 else requested
        counter=clamp(-side*yaw*.045,0,1.45);pitch=clamp(-fore*1.42,-5,5);roll=clamp(-side*1.55+(1 if side>0 else -1 if side<0 else 0)*counter,-6,6);gaze=quat(pitch,yaw,roll)
        def fits(scale,may_reduce_gaze=False):
            nonlocal gaze,shift,body
            shift=mul(requested,scale);body=slerp0(lean,scale)
            for f in summary['fitted'].values():
                sh=add(shift,rot(body,mul(f['shoulder'],100)));wr=add(W,rot(turn,sub(mul(f['wrist'],100),W)))
                if norm(sub(sh,wr))>reachmax:return False
            for r in range(10):
                for j in range(5):
                    rest=(back[r][j]+.30,-16+8*j,3+5*r);v=rot(inverse(seat),add(shift,rot(body,rot(seat,rest))))
                    if 3<=v[2]<=48 and abs(v[1])<=16 and v[0]<surface(v[1],v[2])-.30:return False
            point=add(shift,rot(body,neck))
            if clears(point,gaze):return True
            if may_reduce_gaze:
                for tilt in (.75,.5,.25,0.):
                    gaze=quat(pitch*tilt,yaw,roll*tilt)
                    if clears(point,gaze):return True
            return False
        shift=body=None
        scale=failed=1.;valid=fits(1.)
        if not valid:
            for candidate in (.75,.5,.25,0.):
                if fits(candidate,candidate==0.):
                    scale=candidate;valid=True;break
                failed=candidate
            assert valid
            for i in range(3):
                mid=(scale+failed)/2
                if fits(mid):scale=mid
                else:failed=mid
            assert fits(scale)
        scales[str(scale)]+=1
        loc=add(h,add(shift,rot(body,neck)));key=tuple(round(v,7) for v in (*loc,*gaze))
        if key not in cache:
            final=[add(loc,rot(gaze,p)) for p in pts];gaps=[height(*p[:2])-p[2] for p in final];roof=min(gaps);pairs=0
            for ii in indices:
                t=tuple(final[i] for i in ii);bb=bounds(t);cand={v for k in cells(bb) for v in idx.get(k,())}
                for i in cand:
                    b=boxes[i]
                    if any(bb[1][k]<b[0][k] or bb[0][k]>b[1][k] for k in range(3)):continue
                    u=cage[i]
                    if any(intersect(x,y,u) for x,y in zip(t,t[1:]+t[:1])) or any(intersect(x,y,t) for x,y in zip(u,u[1:]+u[:1])):
                        pairs+=1
                        if len(examples)<12:examples.append({'cage_triangle':u,'helmet_triangle':t,'neck':loc})
            cache[key]=(pairs,roof)
        pairs,roof=cache[key];results.append({'steer_deg':steer,'fore_cm':fore,'side_cm':side,'heave_cm':heave,'yaw_deg':yaw,'body_scale':scale,'cage_pairs':pairs,'roof_gap_cm':roof})
    report={'samples':len(results),'distinct_poses':len(cache),'scale_counts':dict(scales),'cage_intersected_states':sum(r['cage_pairs']>0 for r in results),'roof_over_0_3cm':sum(r['roof_gap_cm']<-.3 for r in results),'min_roof_gap_cm':min(r['roof_gap_cm'] for r in results),'rows':results,'example_pairs':examples};a.out.write_text(json.dumps(report,indent=2));print(json.dumps({k:v for k,v in report.items() if k not in ('rows','example_pairs')}))
if __name__=='__main__':main()
