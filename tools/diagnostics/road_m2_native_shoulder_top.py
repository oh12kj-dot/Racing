"""M2 actual mounted package rear shoulder top relief and post-Tuck toe correction."""
from road_m2_mounted_cushion_union import *
from road_molded_seat import seat_mesh

def main():
 p=Path('target/driver-redesign-20261229');H=np.array([-36.,-37.,49.2853]);_,parts=load_export(p/'runtime-road-m2-cayman-seat-export/cockpit.txt.fit-export.03.bin');trim,_=make_pocket(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],trim]),5.);s=Path('ue/Source/RaceSpectator/RoadM2MoldedSeat.inl').read_text();ms=Path('ue/Source/RaceSpectator/RoadM2MoldedSeatMounts.inl').read_text();g=read_grid(s,'M2MoldedBack');v,i=closed_grid(g,[-1,0,0],4.);t=v[i];nms=('neutral','hold','negative','positive','gas','brake','return');actual=[load_skin(p/'runtime-road-m2-mounted-actual'/f'cockpit.txt.skin-export-m2-{n}.bin')for n in nms];others=[]
 for n in ('Head',):
  gd=read_grid(s,'M2Molded'+n);v,i=closed_grid(gd,[-1,0,0],4.);others.append(v[i])
 for n in ('UpperBridge','HeadPosts'):
  ss=re.search('M2Molded'+n+r'Triangles\[\]=\{(.*?)\};',ms,re.S)[1];others.append(np.array([list(map(float,x))for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',ss)]).reshape(-1,3,3))
 a=np.load(p/'road-m2-mounted-mixed-lower-skins.npy',mmap_mode='r');b=np.load(p/'road-m2-mounted-waist-mixed-skins.npy',mmap_mode='r');orig=[load_skin(p/'runtime-road-seat-exact-skin'/f'cockpit.txt.skin-export-m2-{n}.bin')for n in ('neutral','hold','return')];lo=t.min((0,1))-[3,0,0];hi=t.max((0,1))+[3,0,0];crop=lambda x:x[np.all(x.max(1)>=lo,axis=1)&np.all(x.min(1)<=hi,axis=1)];u=dedup(np.concatenate([crop(a.reshape(-1,3,3)),crop(b.reshape(-1,3,3)),*[crop(x)for x in orig],*[crop(x)for x in actual]]));bh=TriangleHash(u,3.);before=[len(TriangleHash(t,3.).intersection_pairs(x))for x in actual];assert before==[0,0,64,45,0,0,0],before;ng,nt,rec=seat_mesh(g,0,4.,bh,u,1.75);ng=lower_lipschitz(ng,0,1.10);v,i=closed_grid(ng,[-1,0,0],4.);nt=v[i];residual=bh.intersection_pairs(nt);
 assert len(residual)==5,len(residual)
 ng,nt,rec2=seat_mesh(ng,0,4.,bh,u,.5);ng=lower_lipschitz(ng,0,1.10);v,i=closed_grid(ng,[-1,0,0],4.);nt=v[i];d=g[:,:,0]-ng[:,:,0];newhash=TriangleHash(np.concatenate([nt]+others),3.);summary=dict(initial=before,remaining=[len(newhash.intersection_pairs(x))for x in actual],union_remaining=len(bh.intersection_pairs(nt)),hard=len(hard.intersection_pairs(nt)),max_relief=float(d.max()),moved=int((d>.00001).sum()),affected_z=[float(g[d>.00001,2].min()),float(g[d>.00001,2].max())]if np.any(d>.00001)else[],support_before=[support(x,t,H,'Back')for x in actual],support_after=[support(x,nt,H,'Back')for x in actual],projection=rec,residual_projection=rec2);print(summary,flush=True);(p/'road-m2-native-shoulder-top-proof.json').write_text(json.dumps(summary,indent=2))
 if any(summary['remaining'])or summary['union_remaining']or summary['hard']or summary['max_relief']>1.75 or any(y['face_area_cm2']<.9*x['face_area_cm2']for x,y in zip(summary['support_before'],summary['support_after'])):return
 ss='\n'+'\n'.join('    FVector('+','.join(f'{v:.7f}'for v in q)+'),'for q in ng.reshape(-1,3))+'\n';(p/'RoadM2MountedSeatNativeRefinedCandidate.inl').write_text(re.sub(r'(M2MoldedBackSurface\[\]=\{).*?(\};)',lambda m:m[1]+ss+m[2],s,count=1,flags=re.S))
if __name__=='__main__':main()

