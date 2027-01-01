import argparse,hashlib,json,math,struct
from pathlib import Path
from driver_fit_geometry import load_glb
p=argparse.ArgumentParser();p.add_argument('old',type=Path);p.add_argument('new',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
def add(a,b):return tuple(x+y for x,y in zip(a,b))
def sub(a,b):return tuple(x-y for x,y in zip(a,b))
def mul(a,t):return tuple(x*t for x in a)
def dot(a,b):return sum(x*y for x,y in zip(a,b))
def unit(a):return mul(a,1/math.sqrt(dot(a,a)))
def cross(a,b):return (a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0])
def sizes(v):return [max(x[i] for x in v)-min(x[i] for x in v) for i in range(3)]
def read(d,b,i):
 a=d['accessors'][i];v=d['bufferViews'][a['bufferView']];s=struct.Struct('<'+{5126:'f',5121:'B',5123:'H',5125:'I'}[a['componentType']]*{'VEC3':3,'VEC4':4,'SCALAR':1}[a['type']]);off=v.get('byteOffset',0)+a.get('byteOffset',0);return [s.unpack_from(b,off+j*v.get('byteStride',s.size)) for j in range(a['count'])]
def measure(model):
 d,b=load_glb(model);g=json.loads(model.with_name(model.stem+'-geometry.json').read_text());bones={r['name']:r for r in g['bones']};names=[d['nodes'][i]['name'] for i in d['skins'][0]['joints']];out={'sha256':hashlib.sha256(model.read_bytes()).hexdigest(),'triangle_count':g['triangles'],'bone_count':g['bone_count']}
 for side in ('L','R'):
  B=lambda n:mul(tuple(bones[n+'_'+side]['head']),100);T=lambda n:mul(tuple(bones[n+'_'+side]['tail']),100);S,E,W,M=B('upperarm'),B('forearm'),B('hand'),B('finger_2_1');u=unit(sub(M,W));row=sub(B('finger_3_1'),B('finger_0_1'));v=unit(sub(row,mul(u,dot(u,row))));n=cross(u,v);palm=[];pts=[]
  for pr in d['meshes'][0]['primitives']:
   if d['materials'][pr['material']]['name']!='Glove_Leather':continue
   attrs=pr['attributes'];vs=read(d,b,attrs['POSITION']);js=read(d,b,attrs['JOINTS_0']);ws=read(d,b,attrs['WEIGHTS_0'])
   for (x,y,z),j,w in zip(vs,js,ws):
    if (-z<0)!=(side=='L'):continue
    pt=sub((100*x,-100*z,100*y),W);q=(dot(pt,u),dot(pt,v),dot(pt,n));pts.append(q)
    if names[j[max(range(4),key=lambda i:w[i])]]=='hand_'+side:palm.append(q)
  fingers=[]
  for i in range(4):
   L=[math.dist(B(f'finger_{i}_{j}'),T(f'finger_{i}_{j}')) for j in range(1,4)];P=math.dist(B(f'finger_{i}_1'),W);fingers.append({'phalanges_cm':L,'curled_bone_chain_cm':sum(L),'wrist_to_mcp_cm':P,'unfolded_proxy_cm':P+sum(L)})
  section=[q for q in palm if -1<=q[0]<=1];out[side]={'shoulder_elbow_cm':math.dist(S,E),'elbow_wrist_cm':math.dist(E,W),'middle_mcp_palm_length_cm':math.dist(M,W),'middle_unfolded_proxy_cm':fingers[2]['unfolded_proxy_cm'],'row_deviation_from_perpendicular_deg':abs(math.degrees(math.asin(dot(u,unit(row))))),'mcp_row_breadth_cm':math.dist(B('finger_0_1'),B('finger_3_1')),'glove_palm_width_thickness_cm':sizes(palm)[1:],'wrist_width_thickness_cm':sizes(section)[1:],'curled_glove_bounds_cm':sizes(pts),'fingers':fingers}
 out['unchanged_equipment_hashes']={}
 for pr in d['meshes'][0]['primitives']:
  mat=d['materials'][pr['material']]['name']
  if mat.startswith('Boot_') or mat in ('Helmet_Ceramic','Dark_Visor'):
   fields={k:hashlib.sha256(repr(read(d,b,pr['attributes'][k])).encode()).hexdigest() for k in ('POSITION','JOINTS_0','WEIGHTS_0','NORMAL')};fields['indices']=hashlib.sha256(repr(read(d,b,pr['indices'])).encode()).hexdigest();out['unchanged_equipment_hashes'][mat]=fields
 return out
old,new=measure(a.old),measure(a.new);out={'old':old,'new':new,'helmet_boot_exact_geometry_skin_indices':old['unchanged_equipment_hashes']==new['unchanged_equipment_hashes']};a.out.write_text(json.dumps(out,indent=2),encoding='utf8');print(json.dumps({'old':old['L'],'new':new['L'],'helmet_boot_exact':out['helmet_boot_exact_geometry_skin_indices']},indent=2))
