"""R8 exact column + active pedal endpoints with fixed adult legs.
Independent of runtime geometry interpolation; all brake/gas endpoints checked.
"""
from road_r8_column_clearance import *
from road_knee_clearance import setup,skin_subset
def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[5];rest=m.rest;wp=load_profile(rf,5);_,parts=load_export(rf/'cockpit.txt.fit-export.05.bin')
 source=root/'ue/Source/RaceSpectator/RoadR8LowSeat.inl';out=[]
 endpoints=[('brake0',49.579724,-39.02),('brake1',53.153425,-39.02),('gas0',51.121203,-27.10),('gas1',51.571016,-27.10)]
 for tag in ('neutral','turn'):
  log=(p/'runtime-road-r8-loaded-back'/f'cockpit.txt.r8-{tag}').read_text();ps,leg,ids,ix,geo,hh,err,ntri=setup(m,rest,parts,f,log,'L')
  geo['wheel']+=np.array([1.,0.,3.]);hh['wheel']=TriangleHash(geo['wheel'],cell=5.)
  for key,n in (('Cushion','seat_cushion'),('Back','seat_back')):hh[n]=TriangleHash(seat_mesh(source,key),cell=5.)
  # Active pedal geometry already exact in separate pedal calibration; source
  # neutral pedal mesh is not appropriate at full travel.
  hh.pop('pedal_neutral',None)
  h0=ps[leg[0]][1];rows=[]
  for name,x,y in endpoints:
   ankle=np.array([x,y,29.6526342]);span=unit(ankle-h0)
   for deg in (-15.,-10.,-5.,0.,5.,10.,15.,20.):
    pole=axis_rot(span,deg)@np.array([0.,.12,1.]);sol=chain(h0,ankle,pole,43.5,43.)
    if sol is None:continue
    k,ang=sol;c=dict(ps);a,b,d=leg;c[a]=(align(rest[b]-rest[a],k-h0),h0);c[b]=(align(rest[d]-rest[b],ankle-k),k);c[d]=(np.eye(3),ankle);tri=skin_subset(m,ids,c)[ix]
    counts={key:len(g.intersection_pairs(tri)) for key,g in hh.items()}
    rows.append(dict(pedal=name,pole=deg,knee=ang,counts=counts))
  out.append(dict(tag=tag,rows=rows));print(tag,'passing',[(x['pedal'],x['pole']) for x in rows if not sum(x['counts'].values())],flush=True)
 (p/'r8-column-pedal-combined-exact.json').write_text(json.dumps(out,indent=2))
if __name__=='__main__':main()


