"""Targeted DB11 inner-thigh transfer cushion clearance; exact eight moving leg skins."""
from road_db11_smooth_transition import *

def main():
    p=Path.cwd()/'target/driver-redesign-20261229';src=(p/'RoadDb11MoldedSeatSmoothedCandidate.inl').read_text();mountsrc=(p/'RoadDb11MoldedSeatSmoothedMounts.inl').read_text();g=read_grid(src,'Db11MoldedCushion');legs=np.load(p/'road-db11-transfer-seat-leg-skins.npy');skins=np.load(p/'road-db11-operator-static-skins.npy',mmap_mode='r');assert legs.shape==(8,5975,3,3) and skins.shape==(12,34668,3,3);old=read_grid(src,'Db11MoldedCushion');union=dedup(np.asarray(legs).reshape(-1,3,3));bh=TriangleHash(union,3.);new,t,rec=seat_mesh(g,2,2.2,bh,union,.75);new=lower_lipschitz(new,2,.95);v,i=closed_grid(new,[0,0,-1],2.2);t=v[i];oldv,oldi=closed_grid(old,[0,0,-1],2.2);oldtri=oldv[oldi];oldhash=TriangleHash(oldtri,3.);newhash=TriangleHash(t,3.);_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.11.bin');hard=TriangleHash(merged(parts,(1,2,3)),5.);orig=TriangleHash(dedup(np.asarray(skins).reshape(-1,3,3)),3.);H=np.array([-21.,-37.,40.35]);move=old[:,:,2]-new[:,:,2];ix=np.unravel_index(np.argmax(move),move.shape)
    result=dict(affected_before=[len(oldhash.intersection_pairs(s)) for s in legs],affected_after=[len(newhash.intersection_pairs(s)) for s in legs],original_body=len(orig.intersection_pairs(t)),hard=len(hard.intersection_pairs(t)),max_lowering_cm=float(move.max()),max_lowering_position=old[ix].tolist(),moved_vertices=int(np.sum(move>1e-8)),max_adjacent_step_cm=float(max(abs(np.diff(new[:,:,2],axis=0)).max(),abs(np.diff(new[:,:,2],axis=1)).max())),central_support=[support(s,t,H,'Cushion') for s in skins],measured_projected_relief=rec);print({k:v for k,v in result.items() if k!='central_support'},'support',min(x['face_area_cm2'] for x in result['central_support']),max(x['face_area_cm2'] for x in result['central_support']),flush=True)
    # Only rails affected by adjusted interface geometry, if anything.
    def rails(g):
        railtris=[];tops=[]
        for yy in (H[1]-7.,H[1]+7.):
            xx=np.linspace(-31.,-4.,18);yv=np.linspace(yy-1.7,yy+1.7,4);top=np.zeros((len(xx),len(yv),3))
            for i,x in enumerate(xx):
                for j,y in enumerate(yv):z=float(np.interp(x,g[:,0,0],[np.interp(y,row[:,1],row[:,2]) for row in g]))-2.2;top[i,j]=[x,y,z+.015]
            v,ix=closed_grid(top,[0,0,-1],1.);v[len(top.reshape(-1,3)):,2]=27.76;railtris.append(v[ix]);tops.append(top)
        return np.concatenate(railtris),np.concatenate(tops)
    newr,nt=rails(new);oldr,ot=rails(old);rd=float(abs(nt-ot).max());rr=dict(changed=rd>1e-8,maximum_interface_delta_cm=rd,transfer_body=len(bh.intersection_pairs(newr)),original_body=len(orig.intersection_pairs(newr)),hard=len(hard.intersection_pairs(newr)),base_top=27.8,rail_bottom=27.76,foam_overlap=.015);result['rails']=rr;print('rails',rr,flush=True);(p/'road-db11-transfer-seat-clearance-proof.json').write_text(json.dumps(result,indent=2))
    if any(result['affected_after']) or result['original_body'] or result['hard'] or rr['transfer_body'] or rr['original_body'] or rr['hard']:return
    # Preserve all unaffected source arrays verbatim.
    text='\n'+'\n'.join('    FVector('+','.join(f'{z:.7f}' for z in q)+'),' for q in new.reshape(-1,3))+'\n';src=re.sub(r'(Db11MoldedCushionSurface\[\]=\{).*?(\};)',lambda m:m[1]+text+m[2],src,count=1,flags=re.S);(p/'RoadDb11MoldedSeatTransferCandidate.inl').write_text(src)
    if rr['changed']:
        text='\n'+'\n'.join('    FVector('+','.join(f'{z:.7f}' for z in q)+'),' for q in newr.reshape(-1,3))+'\n';mountsrc=re.sub(r'(Db11MoldedBaseRailsTriangles\[\]=\{).*?(\};)',lambda m:m[1]+text+m[2],mountsrc,count=1,flags=re.S)
    (p/'RoadDb11MoldedSeatTransferMounts.inl').write_text(mountsrc)
if __name__=='__main__':main()
