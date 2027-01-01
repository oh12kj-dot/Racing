"""GR86 suspended pedal visual mount, source toe board contact and complete travel."""
from road_gr86_oem_upright_shoe import *
from road_gr86_upright_contact_distance import exact_gap

def prism(poly,y0,y1):
    a=np.array([[x,y0,z]for x,z in poly]);b=a.copy();b[:,1]=y1;n=len(a);out=[]
    for i in range(1,n-1):out.extend([[a[0],a[i],a[i+1]],[b[0],b[i+1],b[i]]])
    for i in range(n):
        j=(i+1)%n;out.extend([[a[i],a[j],b[i]],[a[j],b[j],b[i]]])
    return np.array(out)
def main():
    p=Path('target/driver-redesign-20261229');pr=json.loads((p/'road-gr86-oem-diagram-upright-finite-contact-screen.json').read_text());board=np.load(p/'road-gr86-oem-diagram-upright-shoe-toeboard.npy')
    # Reproduce exact current lower fascia/vent/loft independently, source face identities.
    _,parts=load_export(p/'runtime-road-camaro-gr86-partition/cockpit.txt.fit-export.08.bin');orig=parts[2];u=orig[:,:,1]/78.22;h=(orig[:,:,2]-49.83+2.96*u*u)/33.89;xx=22.9+5.17*u*u+7.35*(h-.56)**2+7.42*u**4;fas=np.max(abs(orig[:,:,0]-xx),axis=1)<.002
    ids0=np.arange(len(orig));cap=(ids0>=24116)&(ids0<=24133);sel=fas|((ids0>=24116)&(ids0<=24203))|((ids0>=25340)&(ids0<=25385));ease=lambda x:np.clip(x,0,1)**2*(3-2*x)
    def bump(v):
        v=v.copy();x,y,z=v.transpose(2,0,1);v[:,:,0]+=12.*ease((y-10)/7)*ease((68-y)/11)*ease((72-z)/4)*ease((42-x)/10);return v
    def radial(src):
        out=[]
        for a,b,c in src:
            for j in range(16):
                t0=j/16;t1=(j+1)/16;v=a+(b-a)*t0;w=a+(c-a)*t0;v1=a+(b-a)*t1;w1=a+(c-a)*t1
                out.append([v,v1,w1]);out.append([v,w1,w]) if j else None
        return np.array(out)
    tr=orig.copy();tr[sel]=bump(tr[sel]);current=np.concatenate([tr[~cap],bump(radial(orig[cap]))]);tags=np.concatenate([ids0[~cap],np.repeat(ids0[cap],31)]);dashids=((tags>=24116)&(tags<=24203))|((tags>=25340)&(tags<=25800))|np.isin(tags,ids0[fas]);p0=current[dashids].copy();yy=p0[:,:,1];zz=p0[:,:,2];w=ease((yy-10.)/6.)*ease((66.-yy)/8.);dz=np.where((zz>=42.)&(zz<70.),60.+(zz-42.)*10./28.-zz,0.);p0[:,:,2]+=w*dz;current[dashids]=p0
    ww=np.all(np.isin(current[:,:,0],[62.,64.]),axis=1);full=np.concatenate([current[~ww],board]);hard={n:TriangleHash(t,4.)for n,t in [('shell',parts[1]),('trim',full),('glass',parts[3])]}
    groups={};results=[]
    # Ground mounting rear board face X74+.65*(z-20.5), checked against
    # actual triangles. Thin bracket backing with 0.06cm standoff.
    bx=lambda z:74.+.65*(z-20.5)-.06
    for sk,layout in pr['layout'].items():
        k=int(sk);c,pv,a,half,tilt=layout;c,pv=np.asarray(c),np.asarray(pv);y=pv[1]
        # Bulkhead plate conforms to slope; two cheeks frame actual hanging hinge.
        mountplate=prism([(bx(43.)-.45,43.),(bx(43.),43.),(bx(47.),47.),(bx(47.)-.45,47.)],y-1.65,y+1.65)
        poly=[(pv[0]-.15,47.55),(pv[0]+.70,47.55),(bx(43.2)-.40,43.2),(bx(46.8)-.40,46.8),(pv[0]+.75,48.75),(pv[0]-.15,48.75)]
        side0=prism(poly,y-1.35,y-.95);side1=prism(poly,y+.95,y+1.35)
        # Visible spindle with endbuttons outside moving actuator. Hinge contact
        # between spindle & lever is intentional; no fixed plate/cheek crossing.
        spindle=rod(pv+np.array([0.,-1.37,0.]),pv+np.array([0.,1.37,0.]),.38)
        mount=np.concatenate([mountplate,side0,side1]);mh=TriangleHash(mount,3.);t,face,N=plate(c,half,tilt);moving=np.concatenate([t,rod(pv,c+N*half[2],.48)])
        travel=[]
        for u in np.linspace(0.,1.,21):
            Q=rot_y(a*u);op=(moving-pv)@Q.T+pv;travel.append(len(mh.intersection_pairs(op)))
        points=mountplate.reshape(-1,3);gaps=point_surface_dist(points,board);q=dict(pedal=k,mount_hard={n:len(z.intersection_pairs(mount))for n,z in hard.items()},mount_wall_gap=float(gaps.min()),spindle_hard={n:len(z.intersection_pairs(spindle))for n,z in hard.items()},moving_vs_mount=travel)
        print(q,flush=True);results.append(q);groups['Pedal'+str(k)]=moving;groups['Mount'+str(k)]=np.concatenate([mount,spindle])
    (p/'road-gr86-upright-mounted-pedal-support-proof.json').write_text(json.dumps(results,indent=2));np.savez(p/'road-gr86-upright-mounted-pedal-candidate.npz',**groups)
if __name__=='__main__':main()
