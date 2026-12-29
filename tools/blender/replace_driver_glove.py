"""Replace only the authored glove primitive in V15 GLB with neutral skin.

Keep original skeleton, all non-glove accessors/materials/images and binary
bytes; append the replacement skin's accessor data and use the original glove
material. This permits exact isolation of the local hand topology trial.
"""
from __future__ import annotations
import argparse,copy,hashlib,json,struct
from pathlib import Path

def read(path):
    data=path.read_bytes()
    if len(data)<12 or struct.unpack_from("<4sII",data)!=(b"glTF",2,len(data)):
        raise ValueError("not a GLB2")
    chunks={};off=12
    while off<len(data):
        n,k=struct.unpack_from("<I4s",data,off);off+=8
        if k in chunks or off+n>len(data):raise ValueError("invalid GLB chunk")
        chunks[k]=data[off:off+n];off+=n
    if off!=len(data) or set(chunks)!={b"JSON",b"BIN\0"}:raise ValueError("unsupported GLB chunks")
    return json.loads(chunks[b"JSON"]),chunks[b"BIN\0"]

def glove(d):
    if len(d["meshes"])!=1 or len(d["skins"])!=1 or len(d["buffers"])!=1:raise ValueError("unexpected asset layout")
    prim=d["meshes"][0]["primitives"]
    found=[i for i,x in enumerate(prim) if d["materials"][x["material"]]["name"]=="Glove_Leather"]
    if len(found)!=1:raise ValueError("expected single glove primitive")
    return found[0],prim[found[0]]

def load_skin(d):
    skin=d["skins"][0]
    return [d["nodes"][i] for i in skin["joints"]]

def main():
    p=argparse.ArgumentParser();p.add_argument("base",type=Path);p.add_argument("glove",type=Path);p.add_argument("out",type=Path);p.add_argument("report",type=Path);a=p.parse_args()
    root=Path(__file__).resolve().parents[2]
    if any(not q.resolve().is_relative_to(root) for q in (a.base,a.glove,a.out,a.report)):raise ValueError("all assets must be within Racing")
    if a.out.exists() or a.report.exists():raise ValueError("output exists; preserve old evidence")
    d,old=read(a.base);g,new=read(a.glove)
    if load_skin(d)!=load_skin(g):raise ValueError("joint transforms/hierarchy differ")
    i,base=glove(d);_,replacement=glove(g)
    if set(base["attributes"])!=set(replacement["attributes"]) or base.get("mode",4)!=replacement.get("mode",4):raise ValueError("primitive layout differs")
    buf=bytearray(old);old_doc=copy.deepcopy(d);maps={}
    def remap(k):
        acc=copy.deepcopy(g["accessors"][k])
        if "sparse" in acc:raise ValueError("sparse accessors unsupported")
        view_index=acc["bufferView"]
        if view_index not in maps:
            view=copy.deepcopy(g["bufferViews"][view_index])
            if view["buffer"]!=0:raise ValueError("external buffer")
            start=view.get("byteOffset",0);length=view["byteLength"];end=start+length
            if end>len(new):raise ValueError("invalid bufferView")
            while len(buf)%4:buf.append(0)
            view["byteOffset"]=len(buf);buf.extend(new[start:end]);maps[view_index]=len(d["bufferViews"]);d["bufferViews"].append(view)
        acc["bufferView"]=maps[view_index];d["accessors"].append(acc);return len(d["accessors"])-1
    out=copy.deepcopy(replacement);out["material"]=base["material"]
    out["attributes"]={key:remap(idx) for key,idx in replacement["attributes"].items()}
    out["indices"]=remap(replacement["indices"]);d["meshes"][0]["primitives"][i]=out
    assert len(buf)>=len(old) and buf[:len(old)]==old
    assert all(x==y for k,(x,y) in enumerate(zip(old_doc["meshes"][0]["primitives"],d["meshes"][0]["primitives"])) if k!=i)
    assert d["accessors"][:len(old_doc["accessors"])]==old_doc["accessors"]
    assert d["bufferViews"][:len(old_doc["bufferViews"])]==old_doc["bufferViews"]
    for key in ("nodes","skins","materials","textures","images","scenes"):assert d.get(key)==old_doc.get(key)
    d["buffers"][0]["byteLength"]=len(buf)
    while len(buf)%4:buf.append(0)
    js=json.dumps(d,separators=(",",":"),ensure_ascii=True).encode();js+=b" "*((-len(js))%4)
    data=struct.pack("<4sII",b"glTF",2,12+8+len(js)+8+len(buf))+struct.pack("<I4s",len(js),b"JSON")+js+struct.pack("<I4s",len(buf),b"BIN\0")+buf
    a.out.write_bytes(data);report={"base_sha256":hashlib.sha256(a.base.read_bytes()).hexdigest(),"geometry_sha256":hashlib.sha256(a.glove.read_bytes()).hexdigest(),"output_sha256":hashlib.sha256(data).hexdigest(),"identical_original_binary_prefix_bytes":len(old),"identical_non_glove_primitives":len(d["meshes"][0]["primitives"])-1,"same_bones_materials":True,"old_glove_vertices":old_doc["accessors"][base["attributes"]["POSITION"]]["count"],"new_glove_vertices":d["accessors"][out["attributes"]["POSITION"]]["count"],"size_bytes":len(data)}
    a.report.write_text(json.dumps(report,indent=2)+"\n",encoding="utf8")
    print(json.dumps(report))
if __name__=="__main__":main()
