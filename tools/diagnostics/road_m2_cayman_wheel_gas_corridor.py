"""M2/Cayman exact actual right-leg wheel corridor bounded knee pole candidates."""
from road_m2_cayman_gas_contact import *
def main():
 p=Path.cwd()/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb');fits=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'));dir=p/'runtime-road-m2-cayman-seat-export';run=p/'runtime-road-molded-seat-group';_,a=load_export(dir/'cockpit.txt.fit-export.03.bin');_,b=load_export(dir/'cockpit.txt.fit-export.04.bin');old=json.loads((p/'road-m2-cayman-gas-contact-proof.json').read_text())['actual'];rows=[]
 for fam,name,parts in [(3,'M2',a),(4,'Cayman',b)]:
  s=(Path('ue/Source/RaceSpectator')/f'Road{name}MoldedSeat.inl').read_text();mount=(Path('ue/Source/RaceSpectator')/f'Road{name}MoldedSeatMounts.inl').read_text();st=[]
  for n in ('Base','Cushion','Back','Head'):
   pref=name+'Molded'+n;dim=read_grid(s,pref);t=float(re.search(pref+r'Thickness=('+NUM+')',s)[1]);D=[0,0,-1]if n in ('Base','Cushion')else[-1,0,0]if fam==3 else[-.866025404,0,-.5];v,i=closed_grid(dim,D,t);st.append(v[i])
  for n in ('BaseRails','UpperBridge','HeadPosts'):
   mo=re.search(name+'Molded'+n+r'Triangles\[\]=\{(.*?)\};',mount,re.S)
   if mo:st.append(np.array([list(map(float,x))for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',mo[1])]).reshape(-1,3,3))
  seat=TriangleHash(np.concatenate(st),3.);f=fits[fam];wheelLocal=(parts[7]-f['wheel'])@rot_y(14.);hard=TriangleHash(merged(parts,(1,2,3)),5.)
  for ev in ('neutral','hold','return'):
   log=(run/f'cockpit.txt.{name.lower()}-{ev}').read_text();Q,act,e=parse_pose(log,m.rest);h,k,A=[act[n+'_L'][1]for n in ('thigh','shin','foot')];B=act['foot_L'][0];rec=next(x for x in old if x['family']==name and x['event']==ev);ank=np.array(rec.get('new_ankle',A));kn,ang=chain(h,ank,np.array([0,.12,1.]),43.5,43.);_,leg,ii,jj,geo,hs,er,ntri=setup(m,m.rest,parts,f,log,'L');wheel=TriangleHash(wheelLocal@Q.T+f['wheel'],2.5);wUnroll=[TriangleHash(wheelLocal@(rot_y(14.)@axis_rot([1.,0.,0.],a)).T+f['wheel'],2.5)for a in (-30.,30.)];cand=[]
   for t in (-40.,-30.,-20.,-10.,-5.,0.,5.,10.,20.,30.,40.):
    k=h+axis_rot(unit(ank-h),t)@(kn-h);ps=dict(act);ps.update({'thigh_L':(align(m.rest['shin_L']-m.rest['thigh_L'],k-h),h),'shin_L':(align(m.rest['foot_L']-m.rest['shin_L'],ank-k),k),'foot_L':(B,ank)});tt=skin_subset(m,ii,ps)[jj];wc=len(wheel.intersection_pairs(tt));r=dict(theta=t,wheel=wc,hard=len(hard.intersection_pairs(tt)),seat=len(seat.intersection_pairs(tt)),other_leg=len(hs['other_leg'].intersection_pairs(tt)),wheel_other=[len(x.intersection_pairs(tt))for x in wUnroll]);cand.append(r)
   print(name,ev,[(r['theta'],r['wheel'],r['hard'],r['seat'],r['other_leg'],r['wheel_other'])for r in cand],flush=True);rows.append(dict(family=name,event=ev,candidates=cand))
 (p/'road-m2-cayman-wheel-gas-corridor-proof.json').write_text(json.dumps(rows,indent=2))
if __name__=='__main__':main()
