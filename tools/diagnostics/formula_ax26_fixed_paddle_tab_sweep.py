"""Discriminating full-travel fixed tab sweep before any distal linkage routing."""
from formula_ax26_native_paddle_exact_audit import *
def main():
 p=Path('target/driver-redesign-20261229');geom.PARTS.update(paddle_R=12,paddle_L=13);_,parts=load_export(p/'runtime-formula-paddle-native/formula-paddle-fit-export.22.bin');raw=(parts[7]-np.array([44,0,56.8]))@rot_y(-9.);rear=raw[:256].copy();f=np.clip((rear[:,:,0]-1.32)/(2.92-1.32),0,1);rear[:,:,1]*=1-f*(1-6.2/10.14);wheel=np.concatenate([rear,raw[256:]]);g=TriangleHash(wheel,2.);result={}
 for s,sg in [('R',-1),('L',1)]:
  P=np.array([3.6,sg*6.4,2.09]);pad=np.array([1.1,sg*12.,3.05]);hx=.11;hy=hz=.48
  tab=loft([(pad[0]-hx,.9*hy,pad[2]-.9*hz,pad[2]+.9*hz,pad[1]),(pad[0],hy,pad[2]-hz,pad[2]+hz,pad[1]),(pad[0]+hx,.9*hy,pad[2]-.9*hz,pad[2]+.9*hz,pad[1])],.45,14);rows=[]
  for phase in np.arange(0,1.0001,.0625):
   R=axis_rot([0,0,1],sg*10.6*phase);a=(tab-P)@R.T+P;pairs=g.intersection_pairs(a);ids=np.unique(pairs[:,1])if len(pairs)else np.array([],int);rec=dict(phase=float(phase),tab_wheel=len(pairs),hub_face_ids=ids.tolist(),all_hub=bool(all(ids<256)),tab_center_cm=((pad-P)@R.T+P).tolist())
   if len(ids):
    rec['hub_faces_actual_fixed_bounds_cm']=[wheel[ids].min((0,1)).tolist(),wheel[ids].max((0,1)).tolist()]
    rec['crossing_tab_triangle_bounds_cm']=[a[pairs[:,0]].min((0,1)).tolist(),a[pairs[:,0]].max((0,1)).tolist()]
   rows.append(rec)
  first=next((r for r in rows if r['tab_wheel']),None);result[s]=dict(first_collision=first,full_pull=rows[-1],samples=rows);print(s,'first',first,'end',rows[-1],flush=True)
 (p/'formula-ax26-fixed-paddle-tab-sweep.json').write_text(json.dumps(dict(results=result,limitations='Exact fixed tab swept native wheel with previous rear cover only; no linkage change because tab itself independently fails. Full nonintersecting path cannot exist with fixed tab/pivot/cover.'),indent=2))
if __name__=='__main__':main()