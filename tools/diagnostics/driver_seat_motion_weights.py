"""Seat constraint weights from the exact measured V14 garment vertices.
Preserves existing sample positions; only lumbar-descendant skin weight added."""
import argparse,struct,math,hashlib,json,re
from pathlib import Path
from driver_fit_geometry import load_glb
p=argparse.ArgumentParser()
for k in ('model','header','samples','out','report'):p.add_argument('--'+k,type=Path,required=True)
a=p.parse_args();md,mb=load_glb(a.model)
def read(i):
 acc=md['accessors'][i];bv=md['bufferViews'][acc['bufferView']];fmt={5126:'f',5121:'B',5123:'H',5125:'I'}[acc['componentType']];n={'SCALAR':1,'VEC3':3,'VEC4':4}[acc['type']];s=struct.Struct('<'+fmt*n);off=bv.get('byteOffset',0)+acc.get('byteOffset',0);step=bv.get('byteStride',s.size)
 return [s.unpack_from(mb,off+j*step) for j in range(acc['count'])]
text=a.header.read_text(encoding='utf8').split('Back[10][5]=')[1].split('};')[0];rows=[list(map(float,re.findall(r'-?\d+\.\d+|-?\d+',line))) for line in text.splitlines() if re.search(r'\{[-\d]',line)];assert len(rows)==10
c,s=math.cos(math.radians(20)),math.sin(math.radians(20))
def panel(y,z):
 r=(z-3)/5;col=(y+16)/8;i=min(int(r),8);j=min(int(col),3);u=r-i;v=col-j;A,B,C,D=rows[i][j],rows[i][j+1],rows[i+1][j],rows[i+1][j+1]
 return A+(C-A)*u+(D-C)*v if u>=v else A+(B-A)*v+(D-B)*u
nodes=md['nodes'];joint_names=[nodes[i]['name'] for i in md['skins'][0]['joints']];desc=set()
def walk(i):
 desc.add(nodes[i]['name'])
 for child in nodes[i].get('children',[]):walk(child)
walk(next(i for i,v in enumerate(nodes) if v.get('name')=='spine_lower'))
cells={}
for pr in md['meshes'][0]['primitives']:
 if md['materials'][pr['material']]['name'] not in ('Graphite_Aramid','Scarlet_Aramid'):continue
 attrs=pr['attributes']
 for (px,py,pz),idx,weights in zip(read(attrs['POSITION']),read(attrs['JOINTS_0']),read(attrs['WEIGHTS_0'])):
  x,y,z=100*px,-100*pz,100*py;nx,nz=x*c+z*s,-x*s+z*c
  if not (-16<=y<=16 and 3<=nz<=48):continue
  gap=nx-panel(y,nz);key=(min(7,int((y+16)/4)),min(11,int((nz-3)/4)));weight=sum(w for i,w in zip(idx,weights) if joint_names[i] in desc)
  if key not in cells or gap<cells[key][0]:cells[key]=(gap,(nx,-y,nz),weight,[joint_names[i] for i,w in zip(idx,weights) if w>1e-6])
points=[v for _,v in sorted(cells.items())];old=[tuple(map(float,m)) for m in re.findall(r'FVector\(([-\d.]+),([-\d.]+),([-\d.]+)\)',a.samples.read_text())]
assert len(points)==len(old)==96 and max(math.dist(v[1],p) for v,p in zip(points,old))<1e-6
a.out.write_text('// Actual V14 skin weights for the existing ordered seat sample points.\nstatic constexpr double SeatUpperWeights[]={\n'+''.join('    %.8f,\n'%v[2] for v in points)+'};\n',encoding='utf8')
a.report.write_text(json.dumps({'source_sha256':hashlib.sha256(a.model.read_bytes()).hexdigest(),'samples':len(points),'zero':sum(v[2]<1e-6 for v in points),'one':sum(v[2]>1-1e-6 for v in points),'partial':sum(1e-6<=v[2]<=1-1e-6 for v in points),'point_match_max_cm':max(math.dist(v[1],p) for v,p in zip(points,old)),'sample_joint_names':sorted({n for v in points for n in v[3]})},indent=2),encoding='utf8')
print(a.report.read_text())
