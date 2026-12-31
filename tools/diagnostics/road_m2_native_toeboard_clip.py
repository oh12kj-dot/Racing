"""Generate M2 exact post-Tuck toe-block candidate; preserve original winding and smooth side normals."""
from road_m2_mounted_pedals import *
from road_molded_seat import load_skin

def main():
 p=Path('target/driver-redesign-20261229');_,parts=load_export(p/'runtime-road-m2-cayman-seat-export/cockpit.txt.fit-export.03.bin');a=parts[2][41146:41202];t,info=make_pocket(parts[2]);b=np.concatenate([a[18:],t[len(parts[2])-18:]]);ar=np.linalg.norm(np.cross(b[:,1]-b[:,0],b[:,2]-b[:,0]),axis=1);b=b[ar>np.sqrt(1.e-13)];assert len(b)==94 and np.array_equal(b[:38],a[18:]);h=TriangleHash(b,3.);old=TriangleHash(a,3.);rows=[]
 for n in ('neutral','hold','negative','positive','gas','brake','return'):
  x=load_skin(p/'runtime-road-m2-mounted-actual'/f'cockpit.txt.skin-export-m2-{n}.bin');q=h.intersection_pairs(x);o=old.intersection_pairs(x);rows.append(dict(event=n,old_unclipped=len(o),post_tuck_clipped=len(q)))
 assert all(not x['post_tuck_clipped']for x in rows)
 # Original FMesh.Tri uses winding opposite to material vertex normal. Keep exact
 # winding. Angle-weighted smooth outer side normals only; end cap/return planar.
 normals=-np.cross(b[:,1]-b[:,0],b[:,2]-b[:,0]);normals/=np.linalg.norm(normals,axis=1)[:,None];N=np.repeat(normals[:,None,:],3,axis=1);side=[i for i in range(38)if np.ptp(b[i,:,0])>1.];acc={}
 for i in side:
  for j in range(3):
   x=b[i,j];a0=unit(b[i,(j+1)%3]-x);a1=unit(b[i,(j+2)%3]-x);w=np.arccos(np.clip(np.dot(a0,a1),-1,1));k=tuple(np.round(x,6));acc[k]=acc.get(k,np.zeros(3))+w*normals[i]
 for i in side:
  for j in range(3):N[i,j]=unit(acc[tuple(np.round(b[i,j],6))])
 # Verify normals are oriented so FMesh.Tri won't swap originally retained winding.
 assert all(np.dot(np.cross(b[i,1]-b[i,0],b[i,2]-b[i,0]),N[i].sum(0))<=1.e-9 for i in range(len(b)))
 lines=['// M2 exact original post-Tuck RFIT toe-block + clipped driver opening.','// Already TUCKED: never call Form.Tuck on this candidate again.','inline void M2ToePocket(FMesh& M,FColor Paint)','{','    static const FVector P[]={']+['        FVector('+','.join(f'{v:.8f}'for v in q)+'),'for q in b.reshape(-1,3)]+['    };','    static const FVector Normals[]={']+['        FVector('+','.join(f'{v:.8f}'for v in q)+'),'for q in N.reshape(-1,3)]+['    };','    for(int32 I=0;I<94;++I)','    {','        const int32 K=M.P.Num();for(int32 J=0;J<3;++J)M.Vertex(P[3*I+J],Normals[3*I+J],Paint);M.Tri(K,K+1,K+2);','    }','}'];(p/'RoadM2ToePocketPostTuckSmoothCandidate.inl').write_text('\n'.join(lines)+'\n');d=dict(original_faces=56,unchanged_faces=38,clipped_rear_and_returns=56,candidate_faces=94,smooth_outer_side_faces=len(side),rows=rows,note='Do not Tuck already post-Tuck RFIT candidate. Actual old toe counts match native exact. Raw original 38 face coordinates and winding unchanged; angle-weighted normals on outer sides, planar caps & returns.');(p/'road-m2-native-toeboard-exact-clip-proof.json').write_text(json.dumps(d,indent=2));print(d)
if __name__=='__main__':main()
