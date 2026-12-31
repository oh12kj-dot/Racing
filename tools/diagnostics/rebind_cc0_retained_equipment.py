"""Rigidly rebind proven protective equipment from V22 A to CC0 anatomical A.

No glove shape or weights change; only the explicitly documented side-specific
proper rotation and wrist translation alter glove rest. Non-hand equipment
requires byte-equal bone references, and retained geometry is unchanged.
"""
import argparse,hashlib,json
from pathlib import Path
import numpy as np

def main():
    p=Path('target/driver-redesign-20261229/official-base-human-cc0')
    ap=argparse.ArgumentParser();ap.add_argument('--body',default='official-male-178-calibrated');ap.add_argument('--out',default='calibrated-retained-equipment');a=ap.parse_args()
    assert Path(a.body).name==a.body and Path(a.out).name==a.out
    body=p/(a.body+'.npz')
    report=body.with_suffix('.json')
    gear=p/'retained-equipment-uv.npz'
    out=p/(a.out+'.npz'); proof=out.with_suffix('.json')
    assert not out.exists() and not proof.exists()
    z=np.load(body,allow_pickle=False);g=np.load(gear,allow_pickle=False)
    r=json.loads(report.read_text())
    assert np.array_equal(z['names'],g['names']) and np.array_equal(z['parent_names'],g['parent_names'])
    vn=g['vertices'].copy(); names=z['names'];j=g['joints'];w=g['weights']
    n=lambda s:int(np.where(names==s)[0][0])
    used_names=names[j];records={};changed=np.zeros(len(vn),bool)
    for side in ('R','L'):
        mask=np.char.endswith(used_names,'_'+side)&(np.char.startswith(used_names,'finger_')|np.char.startswith(used_names,'thumb_')|np.char.startswith(used_names,'hand_'))
        ids=np.flatnonzero(np.all((w<1e-9)|mask,axis=1))
        assert len(ids)>0
        q=r['equipment_old_V22_to_new_hand'][side];rot=np.asarray(q['rotation']);ow=np.asarray(q['old_wrist']);nw=np.asarray(q['new_wrist'])
        assert abs(np.linalg.det(rot)-1)<1e-8 and np.max(abs(rot@rot.T-np.eye(3)))<1e-8
        assert np.max(abs(ow-g['rest_positions'][n('hand_'+side)]))<1e-9
        assert np.max(abs(nw-z['rest_positions'][n('hand_'+side)]))<1e-9
        jids=np.unique(j[ids][w[ids]>1e-9])
        rest_err=float(np.max(abs((g['rest_positions'][jids]-ow)@rot.T+nw-z['rest_positions'][jids])))
        assert rest_err<1e-7
        # Rotation axes in old A and new A may have different roll definitions;
        # component-space pose rotation is transformed explicitly as in proof.
        vn[ids]=(vn[ids]-ow)@rot.T+nw;changed[ids]=True
        rec=np.flatnonzero((g['materials']==3)&np.all(np.isin(g['triangles'],ids),axis=1))
        a=g['vertices'][g['triangles'][rec]];b=vn[g['triangles'][rec]]
        edge_err=float(np.max(abs(np.linalg.norm(a-np.roll(a,1,axis=1),axis=2)-np.linalg.norm(b-np.roll(b,1,axis=1),axis=2))))
        assert edge_err<1e-7
        records[side]=dict(vertices=len(ids),faces=len(rec),joint_center_rigid_transfer_cm=rest_err,max_edge_length_delta_cm=edge_err,rotation_deg=float(np.degrees(np.arccos(np.clip((np.trace(rot)-1.)/2.,-1.,1.)))))
    gloves=np.unique(g['triangles'][g['materials']==3]);assert np.array_equal(np.flatnonzero(changed),gloves)
    foot_records={}
    # An anatomically wider A stance translates the ankle, but the true
    # boot mesh and its local axes/skin/foot contact remain unchanged.
    for side in ('R','L'):
        idx=n('foot_'+side);ids=np.flatnonzero(np.all((w<1e-9)|(j==idx),axis=1));assert len(ids)>0 and not changed[ids].any()
        assert np.array_equal(g['canonical_component_axes'][idx],z['canonical_component_axes'][idx])
        delta=z['rest_positions'][idx]-g['rest_positions'][idx]
        vn[ids]+=delta;changed[ids]=True
        rec=np.flatnonzero(np.isin(g['materials'],[4,5])&np.all(np.isin(g['triangles'],ids),axis=1))
        assert len(rec)>0
        old=g['vertices'][g['triangles'][rec]];new=vn[g['triangles'][rec]]
        e=float(np.max(abs(np.linalg.norm(old-np.roll(old,1,axis=1),axis=2)-np.linalg.norm(new-np.roll(new,1,axis=1),axis=2))))
        assert e<1e-7;foot_records[side]=dict(vertices=len(ids),faces=len(rec),ankle_translation_cm=delta.tolist(),max_edge_length_delta_cm=e)
    assert np.array_equal(np.flatnonzero(changed),np.unique(g['triangles'][np.isin(g['materials'],[3,4,5])]))
    other=np.unique(j[~changed][w[~changed]>1e-9])
    assert np.array_equal(g['rest_positions'][other],z['rest_positions'][other])
    assert np.array_equal(g['canonical_component_axes'][other],z['canonical_component_axes'][other])
    assert np.array_equal(vn[~changed],g['vertices'][~changed])
    data={k:g[k] for k in g.files};data.update(vertices=vn,rest_positions=z['rest_positions'],canonical_component_axes=z['canonical_component_axes'])
    np.savez_compressed(out,**data)
    sha=lambda q:hashlib.sha256(q.read_bytes()).hexdigest()
    pr=dict(source_body_sha256=sha(body),source_gear_sha256=sha(gear),output_sha256=sha(out),records=records,foot_records=foot_records,all_non_hand_non_foot_vertices_and_reference_bones_exact=True,uv_and_weights_exact=True,
        limitation='Rest transfer only; actual garment cuff, helmet/neck, boot/leg fit and held contacts require new full skin proof.')
    proof.write_text(json.dumps(pr,indent=2));print(json.dumps(pr))
if __name__=='__main__':main()
