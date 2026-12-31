"""ZR1 source pedal placement plausibility: actual RFIT floor/toe wall, V17 boot and leg.
Single bounded forward visual bracket candidate, not runtime or OEM CAD proof.
"""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
from road_exact_pedal_face_fit import ray_first_x,nominal
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[9];_,parts=load_export(base/'cockpit.txt.fit-export.09.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;H=np.array([-22.,-35.,42.85]);B=rot_y(-15.);prof=load_profile(base,9);q=test_candidate(f,parts,m,prof,dict(pelvis_cm=H.tolist(),recline_deg=15.),geometry_only=True);baseps=q[3];ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];hard0=merged(parts,(1,2,3));hard=TriangleHash(hard0,5.);floor=TriangleHash(parts[2],3.);wl=(parts[7]-f['wheel'])@rot_y(14.);wh=[TriangleHash(wl@(rot_y(14.)@axis_rot([1.,0.,0.],a)).T+f['wheel'],2.5) for a in (-30.,0.,30.)]
 def leg(side,ank,theta,boot):
  a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=baseps[a][1];sol=chain(hip,ank,np.array([0.,-.12 if side=='R' else .12,1.]),43.5,43.)
  if sol is None:return None
  k0,ang=sol;k=hip+axis_rot(unit(ank-hip),theta)@(k0-hip);ps={a:(align(rest[b]-rest[a],k-hip),hip),b:(align(rest[c]-rest[b],ank-k),k),c:(boot,ank)};weight=np.sum(np.isin(ns[m.joints],[a,b,c])*m.weights,axis=1)>.9999;tr=m.triangles[np.all(weight[m.triangles],axis=1)];ii,ix=np.unique(tr,return_inverse=True);tt=skin_subset(m,ii,ps)[ix.reshape(-1,3)];return tt,k,ang,ps
 def heel_z(rel,x,y):
  heel=rel[(rel[:,0]<8)&(rel[:,2]<rel[:,2].min()+1.2)];vals=[]
  for a in heel:
   zs=floor.vertical_hits(x+a[0],y+a[1]);zs=zs[(zs>=24)&(zs<=30)]
   if len(zs):vals.append(float(zs.max()-a[2]))
  if len(vals)<len(heel)*.8:return None
  z=max(vals)+.10;return z,len(vals),int(np.sum(z-np.array(vals)<=.3)),float(np.max(z-np.array(vals)))
 # 12cm is minimum useful estimated extension to approach a 90deg knee.
 # 16cm leaves ~16cm from shaft pivot to the actual toe wall. No moving wheel.
 report=[];dx=16.; lifts={}; depth=[]
 # Audit floor at actual sweep vertices with 5 travel positions; calibrate the
 # minimum common vertical relocation of the entire pedal + pivot.
 for ped in (1,2):
  centre,half,piv=nominal(f,ped);d=np.array([dx,0,0.]);piv+=d;src=parts[9+ped]+d;observed=[]
  for travel in np.linspace(0,1,5):
   R=rot_y(-12.*travel);op=piv+(src-piv)@R.T;vp=np.unique(op.reshape(-1,3),axis=0);worst=-1e3
   for v in vp:
    if v[2]>30:continue
    z=floor.vertical_hits(v[0],v[1]);z=z[(z>=24)&(z<=30)]
    if len(z):worst=max(worst,float(z.max()-v[2]))
   observed.append(worst)
  lift=float(np.ceil((max(observed)+.15)*10)/10);lifts[ped]=max(0.,lift);depth.append(dict(pedal=ped,source_max_floor_intrusion_cm=max(observed),samples=observed,minimum_lift_cm=lifts[ped]))
 print('exact source floor depths',depth,flush=True)
 for dx in (16.,):
  cases=[];legsets=[];volumes=[]
  for pedal in (1,2):
   centre,half,piv=nominal(f,pedal);d=np.array([dx,0,lifts[pedal]]);piv+=d;centre+=d;src=parts[9+pedal]+d;cc=src.mean(1);face0=src[(abs(cc[:,1]-centre[1])<=half[1]+.7)&(abs(cc[:,2]-centre[2])<=half[2]+.7)];other=TriangleHash(parts[9+(3-pedal)]+np.array([dx,0,lifts[3-pedal]]),2.5);rel=m.vertices[dom=='foot_L']-rest['foot_L'];boottri=m.triangles[np.all(dom[m.triangles]=='foot_L',axis=1)];ids,ix=np.unique(boottri,return_inverse=True);ix=ix.reshape(-1,3);rmesh=m.vertices[ids]-rest['foot_L'];ys=centre[1];endpoints=[]
   for travel in (0.,1.):
    R=rot_y(-12.*travel);op=piv+(src-piv)@R.T;face=piv+(face0-piv)@R.T;gh=TriangleHash(op,2.5);volumes.append(dict(pedal=pedal,travel=travel,hard=int(len(hard.intersection_pairs(op))),bounds=[op.reshape(-1,3).min(0).tolist(),op.reshape(-1,3).max(0).tolist()]))
    # heel floor near actual contact from source neutral: two iterations for
    # small slope correction, exact final floor support checked independently.
    z=33.;x=27.4+dx
    for _ in range(2):
     hh=heel_z(rel,x,ys);z=hh[0];v=rel+np.array([0.,ys,z]);front=v[:,0]>v[:,0].max()-6;xs=ray_first_x(v[front],face);ok=np.isfinite(xs)
     if not ok.any():raise ValueError('no actual pedal face')
     x=float(np.min(xs[ok]-v[front,0][ok]))-.10
    hh=heel_z(rel,x,ys);ank=np.array([x,ys,z]);v=rel+ank;mesh=(rmesh+ank)[ix];gap=point_surface_dist(v,face)
    rec=dict(pedal=pedal,travel=travel,ankle=ank.tolist(),heel=hh,gap=float(gap.min()),active_cross=int(len(gh.intersection_pairs(mesh))),adjacent_cross=int(len(other.intersection_pairs(mesh))),options=[])
    opts=[]
    for theta in (-10.,-15.,-20.,-25.):
     item=leg('L',ank,theta,np.eye(3))
     if item is None:continue
     tt,k,ang,ps=item;check=dict(theta=theta,knee=k.tolist(),angle=ang,hard=int(len(hard.intersection_pairs(tt))),wheel=[int(len(g.intersection_pairs(tt))) for g in wh]);opts.append((check,tt,ps))
    opts.sort(key=lambda a:(a[0]['hard']+sum(a[0]['wheel']),abs(a[0]['theta'])));rec['options']=[a[0] for a in opts];endpoints.append(rec)
    if opts:legsets.append((pedal,travel,opts[0]))
   cases+=endpoints
  # Opposite parked boot must be on true floor, not float; no fictitious clutch.
  parks=[]
  rel=m.vertices[dom=='foot_R']-rest['foot_R']
  for y in (-52.,):
   x=39.+dx/2;hh=heel_z(rel,x,y);ank=np.array([x,y,hh[0]])
   for theta in (10.,15.,20.):
    a=leg('R',ank,theta,np.eye(3))
    if a is None:continue
    tt,k,ang,ps=a;inter=[int(len(TriangleHash(b[2][1],2.5).intersection_pairs(tt))) for b in legsets];checks=dict(ankle=ank.tolist(),theta=theta,heel=hh,knee=k.tolist(),angle=ang,interleg=inter,hard=int(len(hard.intersection_pairs(tt))),wheel=[int(len(g.intersection_pairs(tt))) for g in wh]);parks.append(checks)
  row=dict(dx=dx,lifts=lifts,audited_floor_depth=depth,pedals=cases,volume=volumes,parked=parks);report.append(row)
  print(dx,'pedal',[(a['pedal'],a['travel'],a['ankle'],round(a['gap'],3),a['active_cross'],a['adjacent_cross'],a['options'][0] if a['options'] else None) for a in cases], 'volume',volumes,'park pass',[a for a in parks if not(a['hard']+sum(a['wheel'])+sum(a['interleg']))],flush=True)
  if all(a['gap']<=.3 and not(a['active_cross']+a['adjacent_cross']+a['options'][0]['hard']+sum(a['options'][0]['wheel'])) for a in cases) and all(not a['hard'] for a in volumes) and any(not(a['hard']+sum(a['wheel'])+sum(a['interleg'])) for a in parks):break
 (p/'zr1-pedal-floor-raised-static-screen.json').write_text(json.dumps(dict(results=report,limitations='No mount fabricated: proposed source pedal shaft remains suspended until real-style bracket is measured and built. No whole human seat or dynamic proof. True RFIT floor and existing adult bone lengths unchanged. OEM imagery establishes layout, not dimensions.'),indent=2))
if __name__=='__main__':main()