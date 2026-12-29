import json,math,struct,hashlib
from pathlib import Path
from driver_fit_geometry import load_glb
p=Path(__file__).resolve().parents[2]/"target"/"driver-redesign-20261229"
def read(d,b,i):
 a=d['accessors'][i];v=d['bufferViews'][a['bufferView']];fmt={5126:'f',5121:'B',5123:'H',5125:'I'}[a['componentType']];n={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4}[a['type']]
 s=struct.Struct('<'+fmt*n);off=v.get('byteOffset',0)+a.get('byteOffset',0);stride=v.get('byteStride',s.size)
 return [s.unpack_from(b,off+j*stride) for j in range(a['count'])]
def sub(a,b):return tuple(x-y for x,y in zip(a,b))
def dot(a,b):return sum(x*y for x,y in zip(a,b))
def norm(a):return math.sqrt(dot(a,a))
def cross(a,b):return (a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0])
def unit(a):return tuple(v/norm(a) for v in a)
def measure(version):
 model=p/f'driver-crest-{version}.glb'
 d,b=load_glb(model);g=json.loads((p/f'driver-crest-{version}.json').read_text())
 pr=d['meshes'][0]['primitives'][0];a=pr['attributes'];vs=[(x,-z,y) for x,y,z in read(d,b,a['POSITION'])]
 names=[d['nodes'][i]['name'] for i in d['skins'][0]['joints']]
 joints=read(d,b,a['JOINTS_0']);weights=read(d,b,a['WEIGHTS_0']);dominant=[names[j[max(range(4),key=lambda i:w[i])]] for j,w in zip(joints,weights)]
 out={'bounds_m':[[min(x[i] for x in vs) for i in range(3)],[max(x[i] for x in vs) for i in range(3)]],'triangle_count':g['triangles'],'bone_count':g['bone_count'],'parts':{}}
 for side in ('L','R'):
  o=g['fitted'][side]
  for name,start,end in [('upperarm','shoulder','elbow'),('forearm','elbow','wrist'),('thigh','hip','knee'),('shin','knee','ankle')]:
   s,e=o[start],o[end];delta=sub(e,s);leng=norm(delta);u=unit(delta);t=unit(cross(u,(0,1,0)));w=unit(cross(u,t))
   rows=[]
   ix=[i[0] for i in read(d,b,pr['indices'])]
   # Intersect the actual triangular garment with each normal plane.
   # Find the first boundary on each radial ray from the bone centre;
   # weight assignment alone can wrongly include torso points.
   for f in (.35,.50,.65,.80):
    origin=tuple(s[i]+f*delta[i] for i in range(3));segments=[]
    for k in range(0,len(ix),3):
     qq=[sub(vs[ix[k+j]],origin) for j in range(3)];zz=[dot(q,u) for q in qq]
     if min(zz)>0 or max(zz)<0:continue
     hits=[]
     for j in range(3):
      r=(j+1)%3
      if (zz[j]>0)==(zz[r]>0):continue
      h=zz[j]/(zz[j]-zz[r]);q=tuple(qq[j][i]+h*(qq[r][i]-qq[j][i]) for i in range(3))
      hits.append((dot(q,t),dot(q,w)))
     if len(hits)==2:segments.append(hits)
    radii=[]
    for k in range(72):
     theta=2*math.pi*k/72;a,b0=math.cos(theta),math.sin(theta);hits=[]
     for P,Q in segments:
      ex,ey=Q[0]-P[0],Q[1]-P[1];det=a*ey-b0*ex
      if abs(det)<1.e-12:continue
      r=(P[0]*ey-P[1]*ex)/det;h=(P[0]*b0-P[1]*a)/det
      if r>0 and 0<=h<=1:hits.append(r)
     if not hits:break
     radii.append(min(hits))
    if len(radii)!=72:continue
    points=[(r*100*math.cos(2*math.pi*i/72),r*100*math.sin(2*math.pi*i/72)) for i,r in enumerate(radii)]
    circumference=sum(math.dist(a,b) for a,b in zip(points,points[1:]+points[:1]))
    widths=[max(q[i] for q in points)-min(q[i] for q in points) for i in (0,1)]
    rows.append({'fraction':f,'cross_width_cm':widths,'sampled_section_circumference_cm':circumference,'valid_local_limb_section':max(radii)<(.12 if name in ('upperarm','forearm') else .16),'max_radius_cm':max(radii)*100})
   out['parts'][name+'_'+side]=rows
 out['equipment_geometry']={}
 for pr in d['meshes'][0]['primitives'][3:]:
  name=d['materials'][pr['material']]['name']
  keys=['POSITION','JOINTS_0','WEIGHTS_0','NORMAL']
  out['equipment_geometry'][name]={k:hashlib.sha256(repr(read(d,b,pr['attributes'][k])).encode()).hexdigest() for k in keys}
  out['equipment_geometry'][name]['indices']=hashlib.sha256(repr(read(d,b,pr['indices'])).encode()).hexdigest()
 return out,g['bones']
old,ob=measure('v9');new,nb=measure('v13-geometry');assert ob==nb;assert old['equipment_geometry']==new['equipment_geometry']
report={'old':old,'new':new,'all_50_bone_records_exact':True,'all_protective_equipment_geometry_skin_indices_exact':True,
'reference':{'photo_front':'https://www.alpinestars.com/cdn/shop/files/3354024_213_GP_TECH_V4_SUIT_FIA_FR.jpg?v=1763653848','photo_back':'https://eu.alpinestars.com/cdn/shop/files/3354024_213_GP_TECH_V4_SUIT_FIA_BA.jpg?v=1764941353&width=2048','photo_oblique':'https://gb.alpinestars.com/cdn/shop/files/3354024_213_GP_TECH_V4_SUIT_FIA_FS.jpg?v=1773763811&width=3840','seat_photo':'https://www.gran-turismo.com/images/c/i119PWUfVWJlV.jpg','front_thumbnail_512_pixel_manual_approx':{'shoulder_width_px':157,'upper_arm_width_px':30,'forearm_width_px':21,'hips_width_px':128,'waist_width_px':110},'note':'Approximate visible posed contours, not a scan or calibrated 3D dimensions; direct photo delivery 429, browser search thumbnail observed. Human bones constrained by ANSUR II. Circumference from section rays along actual triangle/plane intersection; non-isolated torso-crossing slices marked invalid.'}}
(p/'v13-anatomical-comparison.json').write_text(json.dumps(report,indent=2),encoding='utf8')
for name in ('upperarm_R','forearm_R','thigh_R','shin_R'):
 print(name,'old:',[(q['fraction'],[round(x,2) for x in q['cross_width_cm']],round(q['sampled_section_circumference_cm'],2)) for q in old['parts'][name]],'new:',[(q['fraction'],[round(x,2) for x in q['cross_width_cm']],round(q['sampled_section_circumference_cm'],2)) for q in new['parts'][name]])
print('width',100*(old['bounds_m'][1][1]-old['bounds_m'][0][1]),100*(new['bounds_m'][1][1]-new['bounds_m'][0][1]))
