"""Exact rigid mounts for proved independent M2/Cayman molded seats."""
from road_molded_seat import *

def read_grid(src,prefix):
    n,k=map(int,re.search(prefix+r'Rows=(\d+), '+prefix+r'Cols=(\d+)',src).groups());g=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(prefix+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(n,k,3);return g

def rod(a,b,r):
    a=np.asarray(a);b=np.asarray(b);v=unit(b-a);e=unit(np.cross(v,[0,1,0]));f=np.cross(v,e);angle=np.arange(12)*2*np.pi/12;rr=r*(np.cos(angle)[:,None]*e+np.sin(angle)[:,None]*f);V=np.vstack([a+rr,b+rr,a,b]);I=[]
    for i in range(12):
        j=(i+1)%12;I +=[[i,j,i+12],[j,j+12,i+12],[24,j,i],[25,i+12,j+12]]
    return V[np.asarray(I)]

def main():
    p=Path.cwd()/'target/driver-redesign-20261229';base=p/'runtime-road-m2-cayman-seat-export';capture=p/'runtime-road-seat-exact-skin';result=[]
    for fam,name,fn in [(3,'M2','RoadM2MoldedSeatCandidateV2.inl'),(4,'Cayman','RoadCaymanMoldedSeatLocalCandidate.inl')]:
        src=(p/fn).read_text();pref=name+'Molded';cush=read_grid(src,pref+'Cushion');back=read_grid(src,pref+'Back');head=read_grid(src,pref+'Head');baseg=read_grid(src,pref+'Base');S=rot_y(-30.) if fam==4 else np.eye(3);H=np.array([-24.,-37.,49.2853]) if fam==4 else np.array([-36.,-37.,49.2853]);BL=(back-H)@S+H;HL=(head-H)@S+H;dx=H[0]+36.
        parts={};qa={};skin=[load_skin(capture/f'cockpit.txt.skin-export-{name.lower()}-{t}.bin') for t in ('neutral','hold','return')];body=[TriangleHash(s,3.) for s in skin];_,g=load_export(base/f'cockpit.txt.fit-export.{fam:02}.bin');hard=TriangleHash(merged(g,(1,2,3)),5.)
        # Narrow pair of rails under seat pad. Upper surface follows exact molded
        # underside (4cm padding), bottom overlaps the original-footprint base.
        railtris=[];mincontact=[]
        for yy in (-44.,-30.):
            xx=np.linspace(-48.+dx,-20.+dx,18);yv=np.linspace(yy-1.7,yy+1.7,4);top=np.zeros((len(xx),len(yv),3))
            for i,x in enumerate(xx):
                for j,y in enumerate(yv):
                    z=float(np.interp(x,cush[:,0,0],[np.interp(y,row[:,1],row[:,2]) for row in cush]))-4.;top[i,j]=[x,y,z+.015];mincontact.append(z)
            v,ix=closed_grid(top,[0,0,-1],1.);v[len(top.reshape(-1,3)):,2]=34.36;railtris.append(v[ix])
        parts['BaseRails']=np.concatenate(railtris)
        # Molded upper seat shell bridges the behind-body support frame to the
        # headrest pad. BMW separate head restraint uses two genuine vertical
        # posts embedded into the upper bridge. Cayman integral Sport Seats
        # Plus uses a continuous molded neck bridge, not exposed adjustable posts.
        ys=np.linspace(-10.,10.,17);dy=H[1];z0=87.5 if fam==3 else 97.;z1=95.7 if fam==3 else 106.;zs=np.linspace(z0,z1,15);bridge=np.zeros((len(zs),len(ys),3));bmid=BL.shape[1]//2;hmid=HL.shape[1]//2
        for i,z in enumerate(zs):
            w=(z-z0)/(z1-z0);sm=w*w*(3-2*w)
            for j,y0 in enumerate(ys):
                y=dy+y0;bx=float(np.interp(z0,BL[:,bmid,2],[np.interp(y,row[:,1],row[:,0]) for row in BL]))-2.9;hx=float(np.interp(y,HL[0,:,1],HL[0,:,0]))-1.1;bridge[i,j]=[bx+(hx-bx)*sm,y,z]
        v,ix=closed_grid(bridge,[-1,0,0],2.9);parts['UpperBridge']=((v-H)@S.T+H)[ix]
        if fam==3:
            posts=[]
            for y in (dy-7.,dy+7.):
                x=float(np.interp(y,HL[0,:,1],HL[0,:,0]))-2.0;posts.append(rod([x,y,94.7],[x,y,99.2],.65))
            parts['HeadPosts']=np.concatenate(posts)
        # Exact geometry plus mechanical anchor checks. The socket overlaps its
        # upper shell and seat foam intentionally; only human/hard collision tested.
        for k,t in parts.items():
            q=dict(triangles=len(t),frame_crossings=[len(b.intersection_pairs(t)) for b in body],hard=len(hard.intersection_pairs(t)),bounds=[t.reshape(-1,3).min(0).tolist(),t.reshape(-1,3).max(0).tolist()]);qa[k]=q;print(name,k,q,flush=True)
        anchors=dict(cushion_underside_range_cm=[min(mincontact),max(mincontact)],base_top_cm=34.4,rail_bottom_cm=34.36,rail_foam_overlap_cm=.015,bridge_local_z=[z0,z1],bridge_bottom_front_inside_back_cm=2.9,bridge_top_front_inside_head_cm=1.1,head_padded_depth_cm=4.,head_post_embedded_z=[94.7,99.2] if fam==3 else None)
        rec=dict(family=name,source=fn,components=qa,anchors=anchors);result.append(rec)
        if all(not x['hard'] and not any(x['frame_crossings']) for x in qa.values()):
            lines=['// Actual-skin verified molded seat mounting triangle soups in car coordinates.']
            for k,t in parts.items():
                prefix=pref+k;lines +=[f'static constexpr int32 {prefix}TriangleCount={len(t)};',f'static const FVector {prefix}Triangles[]={{']+['    FVector('+','.join(f'{v:.7f}' for v in x)+'),' for x in t.reshape(-1,3)]+['};']
            (p/f'Road{name}MoldedSeatMounts.inl').write_text('\n'.join(lines)+'\n')
    (p/'road-molded-seat-mounts-proof.json').write_text(json.dumps(result,indent=2))
if __name__=='__main__':main()
