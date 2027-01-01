"""GR86 exact normal first-bad skin/wheel classification and one low-seat posture."""
from road_roof_seat_pose import *
from road_knee_clearance import parse_pose
from road_molded_seat import load_skin
import struct
def read_actual(path):
 data=path.read_bytes();magic,ver,fam,count=struct.unpack_from('<IIii',data);off=16;parts={}
 for _ in range(count):
  k,n=struct.unpack_from('<ii',data,off);off+=8;parts[k]=np.frombuffer(data,dtype='<f4',count=n*9,offset=off).reshape(-1,3,3);off+=36*n
 assert off==len(data);return parts
def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[8];b=p/'runtime-road-camaro-gr86-partition';_,parts=load_export(b/'cockpit.txt.fit-export.08.bin');wheel0=(parts[7]-f['wheel'])@rot_y(14.);hard0=TriangleHash(merged(parts,(1,3)),5.);trim=TriangleHash(parts[2],5.);floor=TriangleHash(parts[2],5.);fl={}
 for x in (-45.,-30.,-15.,10.,30.,50.):
  fl[str(x)]=[float(max(q)) if len(q:=floor.vertical_hits(x,y)[(floor.vertical_hits(x,y)>=14)&(floor.vertical_hits(x,y)<=25)]) else None for y in (20.,28.,37.,46.,54.)]
 print('floor exact rays y20,28,37,46,54',fl,flush=True)
 for car in (1,2):
  path=p/f'runtime-road-bounded-reach-actual/cockpit.txt.skin-export-first-bad-{car}';log=path.read_text();Q,ps,err=parse_pose(log,r);skin=read_actual(path.with_suffix(path.suffix+'.bin'));wc=wheel0@Q.T+f['wheel'];wh=TriangleHash(wc,3.);allskin=skin[20];hits=wh.intersection_pairs(allskin);region={k:len(wh.intersection_pairs(skin[k])) for k in (21,22,23,24,25)};print('actual',car,len(hits),region,'bounds',[allskin[np.unique(hits[:,0])].reshape(-1,3).min(0).tolist(),allskin[np.unique(hits[:,0])].reshape(-1,3).max(0).tolist()] if len(hits)else [],'wheel count',len(wc),flush=True)
if __name__=='__main__':main()

