"""Package exact 28 independently inspected visible restraint components; not full6point."""
import argparse, hashlib, json, struct
from pathlib import Path
import numpy as np
from assemble_formula_raised_native_parts import orient,fnv

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root",type=Path)
    d=parser.parse_args().root
    src=d/"cc0-ax26-raised-fhr-visible-source-parts.npz"
    manifest=d/"cc0-ax26-raised-fhr-visible-source-manifest.json"
    m=json.loads(manifest.read_text())["parts"]
    z=np.load(src);assert len(m)==len(z.files)==28 and set(m)==set(z.files)
    data=bytearray(struct.pack("<III",0x48304346,1,len(m)));specs=[]
    for name,row in m.items():
        t=z[name];assert len(t)==row["faces"] and hashlib.sha256(t.tobytes()).hexdigest()==row["sha256"]
        v,ix=np.unique(t.reshape(-1,3),axis=0,return_inverse=True)
        assert np.array_equal(v[ix].reshape(t.shape),t)
        f,flip=orient(name,v,ix.reshape(-1,3));payload=v.astype("<f8").tobytes()+f.astype("<u4").tobytes();h=fnv(payload)
        n=name.encode();data+=struct.pack("<IIIQ",len(n),len(v),f.size,h)+n+payload
        material="alloy" if name.startswith("post_plate") else row["material"]
        specs.append(dict(name=name,vertices=len(v),indices=f.size,fnv=f"{h:016x}",material=material,faces=len(f),winding_flips=flip))
    out=d/"formula-raised-visible-fhr.fc0h";out.write_bytes(data)
    q=dict(path=out.name,sha256=hashlib.sha256(data).hexdigest(),fnv=f"{fnv(data):016x}",bytes=len(data),
           parts=specs,source_sha256=hashlib.sha256(src.read_bytes()).hexdigest(),manifest_sha256=hashlib.sha256(manifest.read_bytes()).hexdigest(),scope="fixed visible upper/lap only, no hidden/sub/full sixpoint or real safety claim")
    (d/"formula-raised-visible-fhr-package.json").write_text(json.dumps(q,indent=2));print(json.dumps(q,indent=2))
if __name__=="__main__":
    main()
