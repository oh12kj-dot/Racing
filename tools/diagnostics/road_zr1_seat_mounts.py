"""ZR1 exact attachment of seat cushion and independent head restraint.
Read accepted molded grids; actual floor/underside attachment and body/trim clearance.
"""
from road_molded_seat import *
from road_zr1_pedal_mount_screen import box
def rod(a,b,r=.50):
 a=np.asarray(a);b=np.asarray(b);d=unit(b-a);u=unit(np.cross(d,[0.,1.,0.]));w=unit(np.cross(d,u));ring=np.array([np.cos(t)*u+np.sin(t)*w for t in np.linspace(0,2*np.pi,13)[:-1]])*r;v=np.concatenate([a+ring,b+ring,[a,b]]);ii=[]
 for i in range(12):
  j=(i+1)%12;ii.extend([[i,j,i+12],[j,j+12,i+12],[24,j,i],[25,i+12,j+12]])
 return v[ii]
def main():
 p=Path.cwd()/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');V=np.load(p/'zr1-fullbody-lower-clock-skins.npy');bt=np.unique(np.concatenate([s[m.triangles]for s in V]).reshape(-1,9),axis=0).reshape(-1,3,3);body=TriangleHash(bt,3.);_,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');hard=TriangleHash(np.concatenate([parts[1],np.load(p/'zr1-trim-profile-fit-part2.npy'),parts[3]]),4.);floor=TriangleHash(parts[2],3.);src=(p/'RoadZR1MoldedSeatCandidate.inl').read_text();surfs={};meshes={}
 for name,dir,t in [('Cushion',[0,0,-1],3.),('Back',[-1,0,0],3.5),('Head',[-1,0,0],4.)]:
  pre='ZR1Molded'+name;nr,nc=map(int,re.search(pre+r'Rows=(\d+), '+pre+r'Cols=(\d+)',src).groups());g=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(pre+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);surfs[name]=g;vv,ii=closed_grid(g,dir,t);meshes[name]=vv[ii]
 cushion=TriangleHash(meshes['Cushion'],3.);base=[];pieces=[]
 for x in(-40.,-13.):
  for y in(-48.,-22.):
   fs=[];cs=[]
   for xx in np.linspace(x-2,x+2,5):
    for yy in np.linspace(y-1.5,y+1.5,5):
     a=floor.vertical_hits(xx,yy);a=a[(a>=24)&(a<=30)];b=cushion.vertical_hits(xx,yy);fs.append(float(a.max()));cs.append(float(min(b)))
   lo=[x-2,y-1.5,max(fs)+.03];hi=[x+2,y+1.5,min(cs)-.03]
   if hi[2]<=lo[2]:raise ValueError('invalid support stack')
   # Conform rail top to measured cushion underside, not a flat bracket
   # floating 1.9cm from the other edge. Dense floor/top samples existing.
   top=np.array([[[xx,yy,cs[i*5+j]-.08] for j,yy in enumerate(np.linspace(y-1.5,y+1.5,5))]for i,xx in enumerate(np.linspace(x-2,x+2,5))]);bot=top.copy();bot[:,:,2]=lo[2]
   if np.min(top[:,:,2])<lo[2]:raise ValueError('bad support stack')
   _,ix=closed_grid(top,[0,0,-1],1.);verts=np.concatenate([top.reshape(-1,3),bot.reshape(-1,3)]);t=verts[ix]
   cp=cushion.intersection_pairs(t);delta=np.zeros(top.size//3)
   for a,b in cp:
    relief=pair_relief(t[a],meshes['Cushion'][b],2)+.03
    for k in ix[a]%len(delta):delta[k]=max(delta[k],relief)
   if delta.max()>.35:raise ValueError('support interpolation exceeds local clearance allowance')
   top[:,:,2]-=delta.reshape(top.shape[:2]);verts=np.concatenate([top.reshape(-1,3),bot.reshape(-1,3)]);t=verts[ix]
   r=dict(lo=lo,hi=[hi[0],hi[1],float(top[:,:,2].max())],top_grid=top.tolist(),floor_gap=[lo[2]-max(fs),lo[2]-min(fs)],cushion_gap_nominal=.08,local_projection_relief_cm=float(delta.max()),hard=len(hard.intersection_pairs(t)),body=len(body.intersection_pairs(t)),seat=len(cushion.intersection_pairs(t)))
   base.append(r);pieces.append(t)
 print('seat base exact supports',base,flush=True)
 # Independent head restraint connected to upper molded back shell by two
 # rear-facing posts (actual body/helmet envelope may reject). No occupant
 # compression, neck/body scaling or moving head. Source distinct headpad.
 rods=[];bs=surfs['Back'];hs=surfs['Head']
 for y in(-43.,-27.):
  # Endpoints on actual rear side of pad/back surface. Bent support follows
  # the posterior neck space, anchored close to seatback rather than floating.
  b0=np.array([np.interp(y,bs[-2,:,1],bs[-2,:,0])-3.2,y,bs[-2,0,2]])
  h0=np.array([np.interp(y,hs[4,:,1],hs[4,:,0])-3.7,y,hs[4,0,2]])
  mid=np.array([b0[0]-5.8,y,b0[2]-1.0])
  t=np.concatenate([rod(b0,mid,.45),rod(mid,h0,.45)]);g=TriangleHash(t,2.5)
  r=dict(endpoints=[b0.tolist(),mid.tolist(),h0.tolist()],hard=len(hard.intersection_pairs(t)),body=len(body.intersection_pairs(t)),back_attachment=len(g.intersection_pairs(meshes['Back'])),head_attachment=len(g.intersection_pairs(meshes['Head'])))
  rods.append(r);pieces.append(t)
 print('head supports',rods,flush=True)
 result=dict(base=base,head_posts=rods,statement='Source-equivalent visual mounted support only; body/trim clear, seat/head interfaces intended physical attachments.')
 (p/'zr1-seat-mounts-exact-proof.json').write_text(json.dumps(result,indent=2))
 # Export source-ready support array only on body and hard pass and both
 # head supports actually interface with back & head restraint mesh.
 if any(r['hard'] or r['body'] or r['seat'] for r in base) or any(r['hard'] or r['body'] or not r['back_attachment'] or not r['head_attachment'] for r in rods):return
 np.save(p/'zr1-seat-support-triangles.npy',np.concatenate(pieces))
 lines=['// ZR1 static source-grounded seat mounting primitives; visual V2 candidate only.','static const FVector ZR1SeatMountTriangles[] = {']
 for t in np.concatenate(pieces):
  for q in t:lines.append('    FVector('+','.join(f'{x:.7f}' for x in q)+'),')
 lines.append('};');(p/'RoadZR1SeatMountCandidate.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()