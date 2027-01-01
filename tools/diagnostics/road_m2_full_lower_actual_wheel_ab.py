"""Same-frame old/new M2 actual full lower skin wheel crossing attribution."""
from road_roof_seat_pose import *
from road_knee_clearance import parse_pose,skin_subset

def main():
 p=Path.cwd()/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[3];_,parts=load_export(p/'runtime-road-m2-cayman-seat-export/cockpit.txt.fit-export.03.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;H=np.array([-36.,-37.,49.2853]);p0={'pelvis':(np.eye(3),H+r['pelvis'])};ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];lower=['pelvis']+[x+'_'+s for s in ('L','R')for x in ('thigh','shin','foot')];ok=np.sum(np.isin(ns[m.joints],lower)*m.weights,axis=1)>.99999;tr=m.triangles[np.all(ok[m.triangles],axis=1)];ids,ix=np.unique(tr,return_inverse=True);ix=ix.reshape(-1,3);sides=np.array(['R' if (np.char.endswith(dom[tri],'_R')).any() else 'L' if (np.char.endswith(dom[tri],'_L')).any() else 'P' for tri in tr]);print('lower',len(tr),flush=True);wl=(parts[7]-f['wheel'])@rot_y(14.);rows=[]
 for ev,wanted in [('neutral',232),('hold',248),('return',232)]:
  out=[];qs=[];poses=[]
  for kind,folder in [('old','runtime-road-molded-seat-group'),('new','runtime-road-gtr-m2-loaded-skin')]:
   s=(p/folder/f'cockpit.txt.m2-{ev}').read_text();Q,act,e=parse_pose(s,r);act['pelvis']=p0['pelvis'];v=skin_subset(m,ids,act)[ix];wheel=TriangleHash(wl@Q.T+f['wheel'],2.5);hit=wheel.intersection_pairs(v);d={k:int(np.sum(sides[hit[:,0]]==k))for k in ('R','L','P')};bounds=[v[np.unique(hit[:,0])].min((0,1)).tolist(),v[np.unique(hit[:,0])].max((0,1)).tolist()];rec=dict(kind=kind,lower_wheel=len(hit),split=d,bounds=bounds,reference_error=e);out.append(rec);qs.append(Q);poses.append(act)
  delta={n:float(np.linalg.norm(poses[0][n][1]-poses[1][n][1]))for n in poses[0]if n in poses[1]};rotation_delta={n:float(np.max(abs(poses[0][n][0]-poses[1][n][0])))for n in poses[0]if n in poses[1]};row=dict(event=ev,new_native_total=wanted,old_new=out,actual_q_delta=float(np.max(abs(qs[0]-qs[1]))),changed_bone_positions={n:d for n,d in delta.items()if d>.00001},changed_bone_rotations={n:d for n,d in rotation_delta.items()if d>.00001});rows.append(row);print(row,flush=True)
 (p/'road-m2-full-lower-actual-wheel-ab-proof.json').write_text(json.dumps(rows,indent=2));
if __name__=='__main__':main()

