"""One authored photo-metrology steering wheel visual, no logos/CAD, no runtime edits."""
from pathlib import Path
import numpy as np,json,hashlib
from PIL import Image,ImageDraw,ImageFont
P=Path('target/driver-redesign-20261229');D=P/'official-base-human-cc0';R=D/'real-f1-wheel-reference';M=json.loads(Path('docs/driver/ax26-photo-wheel-metrology-20261230.json').read_text(encoding='utf-8-sig'));s=28/932;sr=28/780
# Local X front negative, Y/Z from selected front view; rear hub and silhouette imply axis y600 ±12px.
front=lambda a:np.c_[(np.asarray(a,float)[:,0]-500)*s,(600-np.asarray(a,float)[:,1])*s]
rear=lambda a:np.c_[(500-np.asarray(a,float)[:,0])*sr,(598-np.asarray(a,float)[:,1])*sr]
T=[];C=[];G=[]
def emit(t,col,g):
 a=np.asarray(t,float).reshape(-1,3,3);T.extend(a);C.extend([col]*len(a));G.extend([g]*len(a))
def area(q):return np.sum(q[:,0]*np.roll(q[:,1],-1)-q[:,1]*np.roll(q[:,0],-1))/2
def cross(a,b):return float(a[0]*b[1]-a[1]*b[0])
def ear(q):
 if area(q)<0:raise ValueError('winding')
 left=list(range(len(q)));out=[]
 while len(left)>3:
  ok=False
  for j,k in enumerate(left):
   a,b,c=left[j-1],k,left[(j+1)%len(left)];p,v,w=q[[a,b,c]];den=cross(v-p,w-p)
   if den<1e-9:continue
   z=[i for i in left if i not in (a,b,c)];inside=False
   for i in z:
    x=q[i];u=cross(v-p,x-p);r=cross(w-v,x-v);ss=cross(p-w,x-w)
    if min(u,r,ss)>1e-9:inside=True;break
   if inside:continue
   out.append([a,b,c]);left.pop(j);ok=True;break
  if not ok:raise ValueError(f'earclip failed {left}')
 out.append(left);return np.asarray(out)
def loft(q,stations,col,g):
 q=np.asarray(q,float)
 if area(q)<0:q=q[::-1]
 f=ear(q);cen=q.mean(0);rings=[np.c_[np.full(len(q),x),cen+(q-cen)*scale] for x,scale in stations];ts=[]
 ts.extend(rings[0][f[:,::-1]]);ts.extend(rings[-1][f])
 for a,b in zip(rings,rings[1:]):
  for i in range(len(q)):
   j=(i+1)%len(q);ts.extend([[a[i],a[j],b[j]],[a[i],b[j],b[i]]])
 emit(ts,col,g)
def mirror_left(p):return p+[(1000-x,y) for x,y in p[-2:0:-1]]
# Full silhouette source masks central carbon body and separate molded rubber on each side.
# Both windows remain visible; no fake closed bottom crossbar. Exact measured contour points.
leftbody=[(500,239),(320,239),(270,234),(233,220),(190,219),(165,225),(125,250),(100,287),(86,309),(118,319),(145,340),(168,356),(181,352),(197,344),(213,343),(229,350),(240,362),(238,395),(237,444),(225,464),(205,470),(199,546),(206,578),(217,622),(234,645),(249,654),(300,670),(500,671)]
# Hull mounting overlap at upper and middle connection is intentional: rubber physically wraps carbon structural neck.
leftgrip=[(86,309),(60,359),(45,411),(35,481),(34,542),(49,615),(69,691),(73,724),(71,747),(83,756),(126,740),(144,713),(147,688),(132,624),(127,586),(133,563),(147,550),(199,546),(205,472),(203,462),(174,459),(156,447),(148,427),(151,406),(162,373),(181,352),(145,340),(118,319)]
carbon=[46,48,49];rubber=[27,29,31];metal=[111,114,116];dark=[15,17,20];glass=[13,24,29]
loft(front(mirror_left(leftbody)),[(-1.65,.965),(-1.35,1),(1.15,.99),(1.55,.94)],carbon,'carbon_shell')
for side in (-1,1):
 q=front(leftgrip);q[:,0]*=side*-1
 loft(q,[(-1.95,.81),(-1.65,.94),(-1.05,1),(.55,1),(1.35,.95),(1.65,.78)],rubber,'rubber_grip_R' if side<0 else 'rubber_grip_L')
def rect(x0,y0,x1,y1,r=0):
 if r<=0:return [(x0,y0),(x1,y0),(x1,y1),(x0,y1)]
 return [(x0+r,y0),(x1-r,y0),(x1,y0+r),(x1,y1-r),(x1-r,y1),(x0+r,y1),(x0,y1-r),(x0,y0+r)]
def frontplate(box,x0,x1,col,g,corner=12):loft(front(rect(*box,corner)),[(x0,1),(x1,1)],col,g)
frontplate([301,268,701,517],-1.91,-1.60,dark,'screen_bezel',18)
# Published 4.3in active diagonal and frontal screen ratio. Actual UI neutral dark glass, no copied brand/label.
w=9.7/s;h=4.8/s;frontplate([500-w/2,403-h/2,500+w/2,403+h/2],-2.02,-1.90,glass,'display_glass',4)
def cylinder(c,axis,r,length,col,g,ns=18):
 a=np.asarray(axis,float);a/=np.linalg.norm(a);vec=np.array([0,0,1.]) if abs(a[2])<.9 else np.array([0,1.,0]);u=np.cross(a,vec);u/=np.linalg.norm(u);v=np.cross(a,u);ang=np.arange(ns)*2*np.pi/ns;p=np.asarray(c);l=p-length/2*a+r*(np.cos(ang)[:,None]*u+np.sin(ang)[:,None]*v);h=l+length*a;ts=[]
 for i in range(ns):
  j=(i+1)%ns;ts.extend([[l[i],l[j],h[j]],[l[i],h[j],h[i]],[p-length/2*a,l[j],l[i]],[p+length/2*a,h[i],h[j]]])
 emit(ts,col,g)
def fr_cyl(px,x,r,l,col,g,axis=(1.,0,0),ns=20):
 y,z=front([px])[0];cylinder([x,y,z],axis,r,l,col,g,ns)
colors=[[225,191,35],[93,71,151],[25,182,171],[235,109,32],[211,50,46],[53,60,64],[27,158,210],[108,75,165],[224,205,37],[187,193,194],[31,164,97],[58,65,67]]
for i,px in enumerate(M['front']['front_buttons_px']):
 fr_cyl(px,-1.86,.69,.42,dark,'button_bezel');fr_cyl(px,-2.15,.50,.34,colors[i],f'front_button_{i:02d}')
for i,px in enumerate(M['front']['three_rotaries_px']):
 fr_cyl(px,-1.82,1.35,.26,[63,67,68],'rotary_index_ring');fr_cyl(px,-2.23,.95,.75,[[220,185,38],[104,79,159],[37,177,155]][i],f'lower_rotary_{i}',ns=12)
 for a in range(12):
  th=a*2*np.pi/12;off=np.array([np.cos(th),np.sin(th)])*1.12/s;fr_cyl(np.asarray(px)+off,-2.0,.065,.07,[167,173,173],'generic_rotary_tick',ns=8)
# Six distinct rollers set transverse to front face, geometry modeled rather than painted.
for i,px in enumerate(M['front']['six_rollers_px']):
 axis=(0,1,0) if i<2 else (0,0,1);r=.42 if i<2 else .45;length=1.54 if i<2 else 1.26
 fr_cyl(px,-1.83,r+.13,length+.12,dark,'roller_socket',axis,14);fr_cyl(px,-2.07,r,length,[[191,48,42],[45,137,205],[222,147,45],[222,147,45],[171,177,179],[58,132,80]][i],f'roller_{i}',axis,14)
# Twenty-one visible physical LED locations only. Official product specifies 25 total; four unverified locations are deliberately not invented.
for i,x in enumerate(np.linspace(360,642,15)):
 fr_cyl((x,277),-2.04,.20,.10,[36,42,44],'led_shift',ns=10)
for x in (314,688):
 for y in (310,329,349):fr_cyl((x,y),-2.04,.19,.10,[38,45,47],'led_status',ns=10)
# Rear source has a mono-style shifter (one rocker shape), stepped asymmetric clutch assembly and quick-release flange.
# These are preview meshes, not source claim of installed race shaft/electronics or actuation stroke.
loft(rear(M['rear']['mono_shifter_px']),[(2.05,.95),(2.25,1),(2.76,1),(2.90,.95)],[64,66,67],'rear_mono_gear_rocker')
cylinder([2.04,0,5.46],[1,0,0],.73,1.15,metal,'rear_rocker_pivot')
loft(rear(M['rear']['hub_flange_px']),[(2.12,.88),(2.38,1),(2.92,.97)],[65,69,72],'rear_hub_flange')
cylinder([3.04,0,0],[1,0,0],2.34,1.23,dark,'rear_column_hub',28)
cylinder([3.72,0,0],[1,0,0],1.72,.51,metal,'rear_shaft_mating',28)
for px in M['rear']['rear_buttons_px']:
 y,z=rear([px])[0];cylinder([1.70,y,z],[1,0,0],.76,.43,dark,'rear_thumb_button')
for name,poly in [('rear_clutch_wide',[(188,548),(251,547),(276,566),(307,593),(355,630),(397,636),(406,676),(391,710),(339,709),(264,690),(226,664),(188,614)]),('rear_clutch_narrow',[(723,545),(785,546),(799,566),(799,697),(785,720),(747,720),(723,700)]),('rear_clutch_linkage',[(397,636),(469,654),(593,648),(725,623),(736,666),(703,690),(519,718),(465,720),(407,701)])]:
 loft(rear(poly),[(2.2,.95),(2.45,1),(3.35,.98),(3.53,.91)],[37,39,42],name)
# Reference connector visible at rear; generic no brand/pin-copy. Mounting interface separate from shaft.
y,z=rear([M['rear']['connector_px']])[0];cylinder([2.35,y,z],[1,0,0],1.06,1.28,metal,'rear_connector_bezel');cylinder([3.02,y,z],[1,0,0],.74,.15,dark,'rear_connector_face')
T=np.asarray(T);C=np.asarray(C,np.uint8);G=np.asarray(G);print('candidate',len(T),'bounds',np.ptp(T,axis=(0,1)),flush=True)
np.savez_compressed(R/'photo-metrology-wheel-candidate.npz',triangles=T,colors=C,groups=G,front_origin_px=np.array([500,600]),front_cm_per_px=s,reference_width_cm=28.)
# Actual source measured geometry and candidate output (source-only). Full candidate with all separate parts.
proof=dict(reference=M,depth_photo_approx_cm={'shell':[2,2.8],'grip':[2.5,3.5],'front_to_rear_assembly':[4.5,6.0],'uncertainty':1.5},candidate_extent_cm=np.ptp(T,axis=(0,1)).tolist(),led_published_total=25,led_photo_visible_modeled=21,led_unverified_locations_omitted=4,triangles=len(T),groups={k:int((G==k).sum()) for k in np.unique(G)},source_hashes={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(R.glob('mercf1wheel*'))},design_limitation='Author-created visual approximation of original team-CAD licensed replica photographs. All geometry generated from explicit photo landmarks and measured 28cm width. Axial depth + true hub offset estimated with uncertainty; vehicle physics unaffected; actual new hand pose and rear actuator travel must be verified before runtime; no logos or protected textures copied.')
(R/'photo-metrology-wheel-candidate-proof.json').write_text(json.dumps(proof,indent=2))


