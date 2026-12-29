"""Original PBR paint/fabric pass for the measured V9 racing-driver GLB.
No geometry, skin, joints, normals, indices, or transforms are changed.
Requires existing Pillow, writes only supplied project target. No photo assets.
"""
import argparse, hashlib, io, json, math, struct
from pathlib import Path
from PIL import Image

def sha(b): return hashlib.sha256(b).hexdigest()
def smooth(lo,hi,v):
    t=max(0.,min(1.,(v-lo)/(hi-lo)))
    return t*t*(3-2*t)
def mix(a,b,t):return tuple(x+(y-x)*t for x,y in zip(a,b))
def oval(x,y,cx,cy,rx,ry):return math.hypot((x-cx)/rx,(y-cy)/ry)
def ring(v,at,width):return 1-smooth(0,width,abs(v-at))
def sat(c):return int(max(0,min(255,c))+.5)
def seg(x,y,a,b):
    dx,dy=b[0]-a[0],b[1]-a[1];t=max(0.,min(1.,((x-a[0])*dx+(y-a[1])*dy)/(dx*dx+dy*dy)))
    return math.hypot(x-a[0]-t*dx,y-a[1]-t*dy),t
# The color design is original, not ref-photo pixels or trademarks.
BODY=(-.27,.66,-.20,.57)
GLOVE=(.23,.42,.45,.615)
BOOT=(.55,.84,-.23,-.08)
HELM=(-.39,-.05,.51,.82)
BOUNDS={0:BODY,3:GLOVE,4:BOOT,5:BOOT,6:HELM,7:HELM}
def body(x,y,i,j):
    # Mid-tone charcoal technical cloth, lighter cut shoulder panels.
    col=(78,90,104)
    shoulder=oval(x,y,-.153,.475,.128,.073)
    ep=1-smooth(.79,1.01,shoulder);col=mix(col,(145,153,163),ep)
    shoulder_seam=ring(shoulder,.94,.038)
    # Dark, ribbed flex inserts at measured elbow and knee joint centres.
    e=oval(x,y,.1069,.2582,.074,.064);k=oval(x,y,.3823,.2025,.095,.075)
    flex=max(1-smooth(.72,1.0,e),1-smooth(.72,1.0,k))
    col=mix(col,(47,53,63),flex)
    rib=math.sin((x*.75+y)*2*math.pi/.011)
    # Broad original-cut thigh panel and inset seam along leg segment.
    d,t=seg(x,y,(.10,.03),(.34,.17))
    thigh=(1-smooth(.042,.050,d))*smooth(0,.13,t)*(1-smooth(.87,1,t))
    col=mix(col,(130,137,145),thigh*.82)
    seam=ring(d,.047,.0045)*smooth(0,.12,t)*(1-smooth(.88,1,t))
    # Cuff and lower leg construction, restrained burgundy color bands.
    d2,t2=seg(x,y,(.1069,.2582),(.2576,.4843))
    cuff=(1-smooth(.052,.065,d2))*smooth(.80,.87,t2)
    col=mix(col,(120,34,39),cuff*.8)
    waist=1-smooth(.023,.035,abs(y-.09))* (1 if x<.095 else 0)
    if x<.095:col=mix(col,(63,72,82),waist*.8)
    waistline=ring(y,.115,.0036) if x<.095 else 0.
    stitch=max(shoulder_seam,seam,waistline)*(.48+.52*(1 if (i//3+j//3)%2 else 0))
    col=mix(col,(209,206,199),stitch*.55)
    # Cloth twill and nonuniform shallow creases. No geometry displacement.
    weave=math.cos((i+j)*math.pi*.61)*math.cos((i-j)*math.pi*.44)
    fold=flex*(.52+.48*rib)+.17*math.sin((x*.8-y)*2*math.pi/.039)*math.sin(y*2*math.pi/.13)
    intensity=1+.045*weave+.10*fold-.08*flex
    return tuple(c*intensity for c in col),.20*weave+.9*flex*rib+.65*stitch+.22*fold
def glove(x,y,i,j):
    c=(43,50,61)
    # Broad sewn handback patch, gauntlet cuff and dark grippy fingertips.
    patch=1-smooth(.75,1.,oval(x,y,.339,.548,.044,.041))
    c=mix(c,(86,96,106),patch)
    cuff=1-smooth(.260,.280,x);c=mix(c,(137,43,49),cuff)
    seam=ring(oval(x,y,.339,.548,.044,.041),.89,.10)
    dots=(1 if (i%7 in (1,2) and j%7 in (1,2)) else 0)
    c=mix(c,(183,183,173),seam*.45);c=mix(c,(33,39,44),dots*.55*(1-patch))
    return c,.22*math.sin(i*1.6)*math.sin(j*1.6)+.6*seam+.7*dots
def boot(x,y,i,j):
    c=(76,83,91)
    # Suede panel toe cap, heel reinforcement, and lacing stitches rendered in relief.
    toe=smooth(.742,.788,x);heel=1-smooth(.583,.604,x)
    c=mix(c,(43,49,53),max(toe,heel))
    seam=max(ring(x,.762,.004),ring(x,.602,.004))
    lace=ring(y,-.121-.11*(x-.65),.0038)*(smooth(.61,.63,x)*(1-smooth(.70,.72,x)))
    laces=lace*(.36+.64*(1 if i%9<5 else 0))
    c=mix(c,(177,180,175),seam*.5+laces*.45)
    grain=.1*math.sin(i*2.4)*math.cos(j*2.8)
    return c,grain+.6*seam+.9*laces
def sole(x,y,i,j):
    ribs=.5+.5*math.sin(x*2*math.pi/.017)
    return (33+9*ribs,36+9*ribs,40+9*ribs),.65*ribs
def helmet(x,y,i,j):
    # Original graphite-and-pearl shell; painted diagonal shield, subtle gloss.
    c=(218,222,224)
    line=y-.656+.29*(x+.23)
    crown=smooth(-.012,.001,line);c=mix(c,(43,54,67),crown*.86)
    stripe=ring(line,-.014,.0045);c=mix(c,(148,33,42),stripe)
    edge=ring(line,-.019,.0016);c=mix(c,(180,187,193),edge*.85)
    # Small nonbranded vent mask aligned to upper-front shell, not fabricated holes.
    vent=1-smooth(.85,1.0,oval(x,y,-.145,.755,.032,.008))
    slat=.6+.4*math.sin(x*2*math.pi/.008)
    c=mix(c,(45,52,60),vent*slat)
    return c,.025*math.sin(i*.8)*math.sin(j*.9)+.28*vent
def visor(x,y,i,j):
    # Low-tint reflective polycarbonate, slight optical gradient rather than black plate.
    f=smooth(.635,.733,y);return mix((31,46,55),(86,110,120),f*.65),0.
FUN={0:body,3:glove,4:boot,5:sole,6:helmet,7:visor}
def texture(kind,bounds,n):
    x0,x1,y0,y1=bounds;rgb=[];height=[]
    for j in range(n):
        y=y1-(y1-y0)*j/(n-1)
        for i in range(n):
            x=x0+(x1-x0)*i/(n-1);c,h=FUN[kind](x,y,i,j)
            rgb.extend(sat(v) for v in c);height.append(h)
    col=Image.frombytes('RGB',(n,n),bytes(rgb));normal=bytearray()
    for j in range(n):
        for i in range(n):
            dx=(height[j*n+min(i+1,n-1)]-height[j*n+max(i-1,0)])*.34
            dy=(height[min(j+1,n-1)*n+i]-height[max(j-1,0)*n+i])*.34
            l=math.sqrt(1+dx*dx+dy*dy);normal.extend((sat(127.5-127.5*dx/l),sat(127.5+127.5*dy/l),sat(127.5+127.5/l)))
    norm=Image.frombytes('RGB',(n,n),normal)
    def png(img):
        s=io.BytesIO();img.save(s,format='PNG',compress_level=6);return s.getvalue()
    return png(col),png(norm)
def main():
    ap=argparse.ArgumentParser()
    for key in ('source','out','report'):ap.add_argument('--'+key,type=Path,required=True)
    a=ap.parse_args();src=a.source.read_bytes();assert sha(src) in ('157c0e9c1debfd63c29fdd2a47496edcee8d6e1e8bb428c7bb98b09c7a8514e1','fe455633980afaf848448e48b35f2c9e015d4796147e94b74b4ee7e92e1d2549','844b5f63983cc3478cbcb23e75689d3374d6f0c2f103f86ddd69491727a8cc9f','fcf3ed591b1f30a9bafd057b1c97361551598eb8c16456268f3b71fb753e9dde','86812f7d2b4aff011bc5c44767b5f1909c7b2d5698dbd44bb83db6b155448eeb','79e33c0e4420ffcf79a0624916ad1eb4f0d2705cac71c5ff77d3590f4db51281')
    jl=struct.unpack_from('<I',src,12)[0];doc=json.loads(src[20:20+jl]);bl=struct.unpack_from('<I',src,20+jl)[0];data=bytearray(src[28+jl:28+jl+bl]);original=bytes(data)
    def view(buf,target=None):
        while len(data)%4:data.append(0)
        d={'buffer':0,'byteOffset':len(data),'byteLength':len(buf)}
        if target:d['target']=target
        i=len(doc['bufferViews']);doc['bufferViews'].append(d);data.extend(buf);return i
    def append_image(b,name):
        img=len(doc['images']);doc['images'].append({'bufferView':view(b),'mimeType':'image/png','name':name})
        idx=len(doc['textures']);doc['textures'].append({'source':img,'sampler':0});return idx
    def accessor(i):
        x=doc['accessors'][i];w=doc['bufferViews'][x['bufferView']];off=w.get('byteOffset',0)+x.get('byteOffset',0)
        assert x['componentType']==5126 and x['type']=='VEC3'
        stride=w.get('byteStride',12);return [struct.unpack_from('<3f',data,off+j*stride) for j in range(x['count'])]
    proof=[]
    for p in doc['meshes'][0]['primitives']:
        kind=p['material'];m=doc['materials'][kind]
        before=dict(p['attributes'])
        if kind in FUN:
            bounds=BOUNDS[kind];x0,x1,y0,y1=bounds
            # x/y are the exact glTF positions (authored X/Z), not new mesh positions.
            uv=[((x-x0)/(x1-x0),1-(y-y0)/(y1-y0)) for x,y,z in accessor(before['POSITION'])]
            assert all(0<=u<=1 and 0<=v<=1 for u,v in uv)
            i=len(doc['accessors']);doc['accessors'].append({'bufferView':view(b''.join(struct.pack('<2f',*p) for p in uv),34962),'componentType':5126,'count':len(uv),'type':'VEC2'})
            p['attributes']['TEXCOORD_0']=i
            b,n=texture(kind,bounds,768 if kind==0 else 256)
            color=append_image(b,m['name']+'_PBR_Color');normal=append_image(n,m['name']+'_PBR_Relief')
            pm=m['pbrMetallicRoughness'];pm.pop('baseColorFactor',None);pm['baseColorTexture']={'index':color}
            if kind!=7:m['normalTexture']={'index':normal,'scale':.8 if kind==0 else .55}
            pm['roughnessFactor']={0:.72,3:.62,4:.81,5:.86,6:.25,7:.17}[kind]
        elif kind==1:
            # Existing authored outer seam unchanged geometrically.
            m['pbrMetallicRoughness']['roughnessFactor']=.72
        else:m['pbrMetallicRoughness']['baseColorFactor']=[.085,.088,.092,1]
        proof.append({'material':m['name'],'attributes_preserved':all(p['attributes'][k]==v for k,v in before.items() if k!='TEXCOORD_0'),'indices':p['indices']})
    assert data[:len(original)]==original and all(p['attributes_preserved'] for p in proof)
    doc['buffers'][0]['byteLength']=len(data)
    jb=json.dumps(doc,separators=(',',':'),ensure_ascii=False).encode();jb+=b' '*((-len(jb))%4);data+=b'\0'*((-len(data))%4)
    out=struct.pack('<4sII',b'glTF',2,12+8+len(jb)+8+len(data))+struct.pack('<I4s',len(jb),b'JSON')+jb+struct.pack('<I4s',len(data),b'BIN\0')+data
    a.out.write_bytes(out);a.report.write_text(json.dumps({'source_sha256':sha(src),'out_sha256':sha(out),'original_binary_bytes':len(original),'all_original_binary_bytes_unchanged':True,'material_and_uv_only':True,'primitives':proof,'images_added':12,'triangle_count':sum(doc['accessors'][p['indices']]['count']//3 for p in doc['meshes'][0]['primitives']),'bone_count':50},indent=2),encoding='utf8')
if __name__=='__main__':main()
