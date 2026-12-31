"""Source GLB skin-weight paddle motion fixture for the Crest human rig.
Uses actual bone weights, existing shift cue timing and stock paddle blade.
Kept independent of UE and sim; no future-frame data or control mutation.
"""
import argparse,json,math,struct
from pathlib import Path
from driver_fit_geometry import load_glb,buffer
from driver_grip_fit import signed
from driver_paddle_fit import signed_gap,rot_z

def ease(a,b,t):
    u=max(0,min(1,(t-a)/(b-a)));return u*u*(3-2*u)
def rotation(p,c,deg):return tuple(x+y for x,y in zip(rot_z(tuple(x-y for x,y in zip(p,c)),math.radians(deg)),c))

def main():
    p=argparse.ArgumentParser();p.add_argument('path',type=Path);p.add_argument('summary',type=Path);p.add_argument('fit',type=Path);p.add_argument('out',type=Path);p.add_argument('--amps',type=float,nargs='+',default=[15,20,25,30,35,40,45]);a=p.parse_args()
    d,b=load_glb(a.path);s=json.loads(a.summary.read_text());origin=s['pelvis_vehicle_cm'];w=next(x['legacy']['wheel'] for x in json.loads(a.fit.read_text()) if 'crest' in x['source']);off=[x-y for x,y in zip(origin,w)];pr=next(p for p in d['meshes'][0]['primitives'] if d['materials'][p['material']]['name']=='Glove_Leather');pts=[(100*x+off[0],-100*z+off[1],100*y+off[2]) for x,y,z in buffer(d,b,pr['attributes']['POSITION'])]
    def vec4(i):
        a=d['accessors'][i];v=d['bufferViews'][a['bufferView']];st=struct.Struct('<'+{5126:'f',5121:'B',5123:'H'}[a['componentType']]*4);offset=v.get('byteOffset',0)+a.get('byteOffset',0);return [st.unpack_from(b,offset+j*v.get('byteStride',st.size)) for j in range(a['count'])]
    joints=vec4(pr['attributes']['JOINTS_0']);weights=vec4(pr['attributes']['WEIGHTS_0']);names=[d['nodes'][i]['name'] for i in d['skins'][0]['joints']];centers={v['name']:tuple(100*x+y for x,y in zip(v['head'],off)) for v in s['bones']};items={}
    for side in (-1,1):
        suffix='_R' if side>0 else '_L';moving={f'finger_{i}_3{suffix}' for i in (2,3)}
        # Preextract moving vertices and unchanged baseline. The latter do not
        # respond to finger rotations but can intersect the moving blade.
        items[side]=[(q,[(names[j],z) for j,z in zip(js,ws) if z>0]) for q,js,ws in zip(pts,joints,weights) if q[1]*side>0]
    rows=[]
    for amp in a.amps:
        agg={'amp_deg':amp,'paddle_min_gap_cm':1000.,'paddle_inside_gt_0_3':0,'full_pull_min_contact':100000,'full_pull_samples':0,'rim_min_gap_cm':1000.,'rim_inside_gt_0_3':0,'tested_samples':0}
        for side in (-1,1):
            suffix='_R' if side>0 else '_L';moving={f'finger_{i}_3{suffix}' for i in (2,3)}
            for age in [i*.5 for i in range(21)]:
                pull=ease(-.1,2.05,age)*(1-ease(2.65,7.15,age));curl=ease(-.35,1.25,age)*(1-ease(3.1,9.30,age));rot=-side*amp*pull
                # Rotate distal phalanx by actual paddle pull. Other digits and
                # all palms stay on the rim (no whole hand teleport).
                gaps=[];rims=[]
                for q,js in items[side]:
                    move=[(n,w0) for n,w0 in js if n in moving]
                    if move:
                        deformed=list(q)
                        for n,w0 in move:
                            v=rotation(q,centers[n],rot);deformed=[a0+w0*(b0-c0) for a0,b0,c0 in zip(deformed,v,q)]
                        q=tuple(deformed)
                    gaps.append(signed_gap(q,side,pull))
                    if move:
                        g=signed(*q,side)
                        if g is not None:rims.append(g)
                agg['tested_samples']+=1;agg['paddle_min_gap_cm']=min(agg['paddle_min_gap_cm'],min(gaps));agg['paddle_inside_gt_0_3']+=sum(x<-.30 for x in gaps)
                if pull>.80:agg['full_pull_samples']+=1;agg['full_pull_min_contact']=min(agg['full_pull_min_contact'],sum(-.30<=x<=.50 for x in gaps))
                if rims:agg['rim_min_gap_cm']=min(agg['rim_min_gap_cm'],min(rims));agg['rim_inside_gt_0_3']+=sum(x<-.30 for x in rims)
        rows.append(agg)
    a.out.write_text(json.dumps(rows,indent=2),encoding='utf8');print(json.dumps(rows))
if __name__=='__main__':main()
