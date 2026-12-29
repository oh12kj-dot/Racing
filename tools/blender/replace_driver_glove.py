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
    p=argparse.ArgumentParser();p.add_argument("base",type=Path);p.add_argument("glove",type=Path);p.add_argument("out",type=Path);p.add_argument("report",type=Path);p.add_argument("--anatomical-hand",action="store_true");a=p.parse_args()
    root=Path(__file__).resolve().parents[2]
    if any(not q.resolve().is_relative_to(root) for q in (a.base,a.glove,a.out,a.report)):raise ValueError("all assets must be within Racing")
    if a.out.exists() or a.report.exists():raise ValueError("output exists; preserve old evidence")
    d,old=read(a.base);g,new=read(a.glove)
    old_joints,new_joints=load_skin(d),load_skin(g)
    if d["skins"][0]["joints"]!=g["skins"][0]["joints"] or len(old_joints)!=50 or [x["name"] for x in old_joints]!=[x["name"] for x in new_joints]:
        raise ValueError("joint identity differs")
    changed=[k for k,(x,y) in enumerate(zip(old_joints,new_joints)) if x!=y]
    if not a.anatomical_hand and changed:raise ValueError("joint transforms differ")
    if a.anatomical_hand:
        if len(changed)!=30 or any(not old_joints[k]["name"].startswith(("finger_","thumb_")) for k in changed):raise ValueError("unexpected anatomical joint changes")
        for k in changed:
            x,y=old_joints[k],new_joints[k];keys={"translation","rotation","scale","matrix"}
            if {i:v for i,v in x.items() if i not in keys}!={i:v for i,v in y.items() if i not in keys}:raise ValueError("joint hierarchy differs")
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
    # If anatomical reference changed, transplant only digit bone local
    # transforms and their 30 inverse bind matrices, preserving the old
    # hand/wrist/arm/body matrices exactly. No non-glove vertex may be
    # influenced by a changed digit bone.
    if changed:
        def accessor_bytes(doc,blob,k,step):
            acc=doc["accessors"][k];v=doc["bufferViews"][acc["bufferView"]]
            if "sparse" in acc or v["buffer"]!=0 or v.get("byteStride",step)!=step:raise ValueError("unsupported accessor layout")
            start=v.get("byteOffset",0)+acc.get("byteOffset",0);return blob[start:start+step*acc["count"]]
        for k,primitive in enumerate(d["meshes"][0]["primitives"]):
            if k==i:continue
            jo=d["accessors"][primitive["attributes"]["JOINTS_0"]]
            we=d["accessors"][primitive["attributes"]["WEIGHTS_0"]]
            jf={5121:("B",4),5123:("H",8)};wf={5126:("f",16),5121:("B",4),5123:("H",8)}
            jfmt,jstep=jf[jo["componentType"]];wfmt,wstep=wf[we["componentType"]]
            js=accessor_bytes(d,old,primitive["attributes"]["JOINTS_0"],jstep);ws=accessor_bytes(d,old,primitive["attributes"]["WEIGHTS_0"],wstep)
            for j in range(jo["count"]):
                inds=struct.unpack_from("<4"+jfmt,js,j*jstep);weights=struct.unpack_from("<4"+wfmt,ws,j*wstep)
                if any(ind in changed and weight>0 for ind,weight in zip(inds,weights)):raise ValueError("non-glove primitive uses changed digit")
        ib=d["skins"][0]["inverseBindMatrices"];ng=g["skins"][0]["inverseBindMatrices"]
        for doc,k in ((d,ib),(g,ng)):
            ac=doc["accessors"][k]
            if ac["type"]!="MAT4" or ac["componentType"]!=5126 or ac["count"]!=50:raise ValueError("unexpected bind matrices")
        matrices=bytearray(accessor_bytes(d,old,ib,64));fresh=accessor_bytes(g,new,ng,64)
        for k in changed:
            matrices[k*64:(k+1)*64]=fresh[k*64:(k+1)*64]
            d["nodes"][d["skins"][0]["joints"][k]]=copy.deepcopy(new_joints[k])
        while len(buf)%4:buf.append(0)
        d["bufferViews"].append({"buffer":0,"byteOffset":len(buf),"byteLength":len(matrices)});buf.extend(matrices)
        d["accessors"].append({"bufferView":len(d["bufferViews"])-1,"componentType":5126,"count":50,"type":"MAT4"})
        d["skins"][0]["inverseBindMatrices"]=len(d["accessors"])-1
    out=copy.deepcopy(replacement);out["material"]=base["material"]
    out["attributes"]={key:remap(idx) for key,idx in replacement["attributes"].items()}
    out["indices"]=remap(replacement["indices"]);d["meshes"][0]["primitives"][i]=out
    assert len(buf)>=len(old) and buf[:len(old)]==old
    assert all(x==y for k,(x,y) in enumerate(zip(old_doc["meshes"][0]["primitives"],d["meshes"][0]["primitives"])) if k!=i)
    assert d["accessors"][:len(old_doc["accessors"])]==old_doc["accessors"]
    assert d["bufferViews"][:len(old_doc["bufferViews"])]==old_doc["bufferViews"]
    for key in ("materials","textures","images","scenes"):assert d.get(key)==old_doc.get(key)
    if not changed:assert d["nodes"]==old_doc["nodes"] and d["skins"]==old_doc["skins"]
    else:assert all(x==y for k,(x,y) in enumerate(zip(load_skin(old_doc),load_skin(d))) if k not in changed)
    d["buffers"][0]["byteLength"]=len(buf)
    while len(buf)%4:buf.append(0)
    js=json.dumps(d,separators=(",",":"),ensure_ascii=True).encode();js+=b" "*((-len(js))%4)
    data=struct.pack("<4sII",b"glTF",2,12+8+len(js)+8+len(buf))+struct.pack("<I4s",len(js),b"JSON")+js+struct.pack("<I4s",len(buf),b"BIN\0")+buf
    a.out.write_bytes(data);report={"base_sha256":hashlib.sha256(a.base.read_bytes()).hexdigest(),"geometry_sha256":hashlib.sha256(a.glove.read_bytes()).hexdigest(),"output_sha256":hashlib.sha256(data).hexdigest(),"identical_original_binary_prefix_bytes":len(old),"identical_non_glove_primitives":len(d["meshes"][0]["primitives"])-1,"same_non_digit_bones_materials":True,"changed_digit_joints":len(changed),"old_glove_vertices":old_doc["accessors"][base["attributes"]["POSITION"]]["count"],"new_glove_vertices":d["accessors"][out["attributes"]["POSITION"]]["count"],"size_bytes":len(data)}
    a.report.write_text(json.dumps(report,indent=2)+"\n",encoding="utf8")
    print(json.dumps(report))
if __name__=="__main__":main()
