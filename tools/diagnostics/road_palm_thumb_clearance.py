"""Final thumb-specific correction after palm-constrained grip diagnosis.
Only measured thumb conflicts (actual collision pairs, all other digits clear)
are addressed. Fixed CMC root at palm, exact segment length, small opposition
and flex rotations; verifies both actual wheel sides independently.
"""
from road_rim_batch_fit import *

def fix_thumb(S,p,s,deadline):
    m=S.m;rest=m.rest;H,W=p['hand_'+s];a,b,c=S.groups[s]['thumb'];R0,A=p[a];R1,B=p[b];R2,C=p[c];v1=rest[b]-rest[a];v2=rest[c]-rest[b];u=unit(H@(rest['finger_2_1_'+s]-rest['hand_'+s]));v=unit(H@(rest['finger_3_1_'+s]-rest['finger_0_1_'+s]));v=unit(v-u*np.dot(u,v));n=np.cross(u,v)*(1 if s=='R' else -1);long=unit(B-A);axis=unit(np.cross(n,long));tri=m.triangles[np.any(np.isin(S.dom[m.triangles],[a,b,c]),axis=1)&np.all(np.isin(S.dom[m.triangles],list(p)),axis=1)];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3);other=[TriangleHash(S.mesh(p,s,k),cell=1.) for k in GROUPS[1:5]]
    def score(x):
        xx=skin_subset(m,ids,x);cross=len(S.hash.intersection_pairs(xx[ix]));g=S.gap(skin_subset(m,S.vid[s,'thumb'],x));mesh=S.mesh(x,s,'thumb');selfc=sum(len(t.intersection_pairs(mesh)) for t in other);return (cross+10*selfc,g['near_le_0_3']==0,max(0,g['min_gap_cm']-.3),-g['near_le_0_3'])
    best=score(p),p,None;tested=0
    for spread in (0,-5,5,-10,10):
     for flex in (0,-5,5,-10,10):
      for joint in (0,-5,5,-10,10):
        if time.monotonic()>deadline:return best, tested
        D=axis_rot(n,spread)@axis_rot(axis,flex);E=axis_rot(D@axis,joint);q0=D@R0;q1=E@D@R1;q2=E@D@R2;B1=A+q0@v1;C1=B1+q1@v2
        if angle(B1-A,C1-B1)>95:continue
        x=dict(p);x.update({a:(q0,A),b:(q1,B1),c:(q2,C1)});g=score(x);tested+=1
        if g<best[0]:best=g,x,(spread,flex,joint)
        if best[0][0]==0 and not best[0][1]:return best,tested
    return best,tested

def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',required=True,type=Path);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');Q=rot_y(14.);old=json.loads((wp/'exact-palm-constrained-v17-refine.json').read_text())['results'];start=time.monotonic();out=[]
    for r in old:
        id=r['family_id'];_,parts=load_export(wp/f'cockpit.txt.fit-export.{id:02}.bin');S=Solver(m,(parts[7]-fits[id]['wheel'])@Q);hands={};adjust={}
        for side,h in r['hands'].items():
            pose={n:(np.array(x['rotation_from_reference']),np.array(x['position_cm'])) for n,x in h['wheel_local_joints'].items()};best,n=fix_thumb(S,pose,side,min(start+75,time.monotonic()+18));rec=S.stats(best[1],side);hands[side]=rec;adjust[side]={'angles_deg':best[2],'tested':n,'local_score':best[0]};print(r['family'],side,S.score(rec),adjust[side],flush=True)
        ok=all(S.score(v)==(0,0,0) for v in hands.values());row=dict(family=r['family'],family_id=id,geometric_pass=ok,hands=hands,thumb_adjustments=adjust);out.append(row)
        if ok:
            with (a.out.parent/f'exact-glove-v17-{r["family"].lower()}-palm-constrained.json').open('x',encoding='utf8') as f:json.dump(row,f,indent=2)
    with a.out.open('x',encoding='utf8') as f:json.dump(dict(results=out,seconds=time.monotonic()-start,limitations='Static exact hands only, no runtime/cabin/arm pass.'),f,indent=2)
if __name__=='__main__':main()