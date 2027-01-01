"""M2 held reach 5-degree partial upper skins: exact local lumbar cloth follow-up."""
from road_m2_mounted_cushion_union import *
from road_molded_seat import seat_mesh

def main():
 p=Path('target/driver-redesign-20261229');H=np.array([-36.,-37.,49.2853]);src=Path('ue/Source/RaceSpectator/RoadM2MoldedSeat.inl').read_text();g=read_grid(src,'M2MoldedBack');v,i=closed_grid(g,[-1,0,0],4.);t=v[i]
 partial=np.load(p/'road-m2-held-reach-lean5-partial-skins.npy');actual=[load_skin(p/'runtime-road-m2-mounted-actual'/f'cockpit.txt.skin-export-m2-{n}.bin')for n in ('neutral','hold','negative','positive','gas','brake','return')]
 a=np.load(p/'road-m2-mounted-mixed-lower-skins.npy',mmap_mode='r');b=np.load(p/'road-m2-mounted-waist-mixed-skins.npy',mmap_mode='r');orig=[load_skin(p/'runtime-road-seat-exact-skin'/f'cockpit.txt.skin-export-m2-{n}.bin')for n in ('neutral','hold','return')]
 # Exact hit extent x[-50.75,-50.07], y[-40.02,-33.14], z[50.56,56.04].
 # Room for 1 ring neighbouring interpolation and rigid back thickness.
 lo=np.array([-58.,-46.,45.]);hi=np.array([-45.,-28.,61.]);crop=lambda x:x[np.all(x.max(1)>=lo,axis=1)&np.all(x.min(1)<=hi,axis=1)];u=dedup(np.concatenate([crop(a.reshape(-1,3,3)),crop(b.reshape(-1,3,3)),*[crop(x)for x in orig],*[crop(x)for x in actual],*[crop(x)for x in partial]]));bh=TriangleHash(u,3.)
 initial=[len(TriangleHash(t,3.).intersection_pairs(x))for x in partial];assert initial==[19,21],initial
 ng,nt,rec=seat_mesh(g,0,4.,bh,u,.25);ng=lower_lipschitz(ng,0,1.10);v,i=closed_grid(ng,[-1,0,0],4.);nt=v[i];d=g[:,:,0]-ng[:,:,0]
 moved=np.any(abs(nt-t)>1e-8,axis=(1,2));assert np.all(nt[moved].reshape(-1,3)>=lo-1e-6) and np.all(nt[moved].reshape(-1,3)<=hi+1e-6),'local relief escapes union ROI'
 # All unchanged faces inherit prior full proof. Explicit hard and full actual
 # seven+new two checks on revised entire back; support measured same samples.
 _,parts=load_export(p/'runtime-road-m2-cayman-seat-export/cockpit.txt.fit-export.03.bin');trim,_=make_pocket(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],trim]),5.);nh=TriangleHash(nt,3.)
 sup0=[support(x,t,H,'Back')for x in actual];sup1=[support(x,nt,H,'Back')for x in actual]
 summary=dict(initial=initial,remaining=[len(nh.intersection_pairs(x))for x in partial],actual7=[len(nh.intersection_pairs(x))for x in actual],union_region_remaining=len(bh.intersection_pairs(nt)),hard=len(hard.intersection_pairs(nt)),max_relief=float(d.max()),moved_nodes=int((d>1e-5).sum()),changed_faces=int(moved.sum()),affected_z=[float(g[d>1e-5,2].min()),float(g[d>1e-5,2].max())]if np.any(d>1e-5)else[],support_before=sup0,support_after=sup1,projection=rec,limitations='Failed frame local partial body only; other arm/head/legs absent. Preserves all exact prior body surfaces via unchanged faces + cropped complete old union within affected face bounds.')
 (p/'road-m2-held-reach-lean5-lumbar-proof.json').write_text(json.dumps(summary,indent=2));print(summary,flush=True)
 if any(summary['remaining']+summary['actual7'])or summary['union_region_remaining']or summary['hard']or summary['max_relief']>.25 or any(y['face_area_cm2']<.9*x['face_area_cm2']for x,y in zip(sup0,sup1)):return
 ss='\n'+'\n'.join('    FVector('+','.join(f'{v:.7f}'for v in q)+'),'for q in ng.reshape(-1,3))+'\n';(p/'RoadM2HeldReachLean5LumbarCandidate.inl').write_text(re.sub(r'(M2MoldedBackSurface\[\]=\{).*?(\};)',lambda m:m[1]+ss+m[2],src,count=1,flags=re.S))
if __name__=='__main__':main()
