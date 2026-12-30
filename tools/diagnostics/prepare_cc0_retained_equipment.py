"""Preserve source-authored racing equipment + UV provenance for one new body.

No body/weight/seat modifications: V22 corrected rigid equipment is carried as
the exact indexed subset, with old authored materials and UVs traced to V17.
This does not prove the new garment interfaces or seated fit.
"""
import argparse, hashlib, json
from pathlib import Path
import numpy as np
from road_v2_geometry import _load_glb, _accessor, load_v15

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument('--root',type=Path,default=Path('target/driver-redesign-20261229'))
    a=ap.parse_args(); p=a.root.resolve()
    project=Path(__file__).resolve().parents[2]
    assert p.is_relative_to(project)
    source=p/'driver-crest-v17-anatomical.glb'
    canonical=p/'v22-single-adult-whole-neutral-bootfit.npz'
    out=p/'official-base-human-cc0/retained-equipment-uv.npz'
    proof=out.with_suffix('.json')
    assert out.parent.is_dir() and not out.exists() and not proof.exists()
    d,blob=_load_glb(source); m=load_v15(source)
    z=np.load(canonical,allow_pickle=False)
    retained=z['retained_original_source_face_ids']
    n=len(z['triangles'])-len(retained)
    original_triangles=m.triangles[retained]
    ids, ix=np.unique(original_triangles,return_inverse=True)
    eq_tris=z['triangles'][n:]
    eq_ids=np.unique(eq_tris)
    assert np.array_equal(eq_tris,ix.reshape(-1,3)+eq_ids[0])
    assert np.array_equal(eq_ids,np.arange(eq_ids[0],eq_ids[0]+len(ids)))
    assert np.array_equal(m.materials[retained],z['materials'][n:])
    assert tuple(z['names'])==m.names and tuple(z['parent_names'])==m.parent_names
    assert np.array_equal(m.joints[ids],z['joints'][eq_ids])
    assert np.array_equal(m.weights[ids],z['weights'][eq_ids])
    node=next(i for i in d['nodes'] if 'mesh' in i and 'skin' in i)
    uv=np.concatenate([_accessor(d,blob,i['attributes']['TEXCOORD_0'])
                      for i in d['meshes'][node['mesh']]['primitives']])
    assert len(uv)==len(m.vertices) and uv.shape[1]==2
    # All original GLB texture coordinates, including seam splits, remain exact.
    materials=z['materials'][n:]
    assert set(np.unique(materials))==set([2,3,4,5,6,7])
    sha=lambda x:hashlib.sha256(x.read_bytes()).hexdigest()
    np.savez_compressed(out,vertices=z['vertices'][eq_ids],triangles=eq_tris-eq_ids[0],
        original_source_face_ids=retained,original_source_vertex_ids=ids,
        original_canonical_vertex_ids=eq_ids,uv=uv[ids],materials=materials,
        joints=z['joints'][eq_ids],weights=z['weights'][eq_ids],
        names=z['names'],parent_names=z['parent_names'],rest_positions=z['rest_positions'],
        canonical_component_axes=z['canonical_component_axes'])
    report=dict(source_glb_sha256=sha(source),canonical_npz_sha256=sha(canonical),
        output_sha256=sha(out),source_material_names=[i['name'] for i in d['materials']],
        exact_source_vertex_uv_joint_weights=True,triangle_winding_and_original_ids_exact=True,
        retained_vertices=len(ids),retained_triangles=len(eq_tris),
        authoring_note='UE component rest centimeters; exact source GLB UVs; no CC0 material, geometry or textures here.',
        limitation='Only equipment UV/geometry provenance. New body garment cuff, boot and collar contacts and seated fit require independent validation.')
    proof.write_text(json.dumps(report,indent=2),encoding='utf8')
    print(json.dumps(report))
if __name__=='__main__':
    main()
