"""Isolated Hand Posing 0.1.1 compatibility/one-solve experiment for the existing Formula right hand.
No source anatomy or product modification. GPL add-on is loaded in-memory from a pinned project-local tree.
The disposable bridge implements the documented Rigify names and transforms; it is not a generated Rigify rig.
"""
from pathlib import Path
import bpy, numpy as np, json, hashlib, sys, time, traceback
from mathutils import Matrix, Vector
start=time.monotonic()
args=sys.argv[sys.argv.index('--')+1:]; d=Path(args[0]); t=Path(args[1]); ref=d/'real-f1-wheel-reference'; out=t/'trial-result.json'
try:
    assert not out.exists(), 'trial report exists'
    src=d/'cc0-connected-R-hand-neutral-shell-bind-candidate.npz'; wheel_src=ref/'photo-metrology-wheel-polished-candidate.npz'; palm_src=ref/'photo-metrology-wheel-connected-right-transfer-proof.json'
    z=np.load(src,allow_pickle=False); w=np.load(wheel_src,allow_pickle=False); names=list(z['names']); r=z['rest_positions']; v=z['vertices']; f=z['triangles']; j=z['joints']; weights=z['weights']
    P=json.loads(palm_src.read_text(encoding='utf8'))['pose']['hand_R']; H=np.array(P['rotation_from_reference']); W=np.array(P['position_cm']); wrist=names.index('hand_R')
    C=np.diag([1.,-1.,1.]); conv=lambda a: np.asarray(a)@C.T*.01
    # The retained-failure analysis measured original positive flexion as 0.97--1.00 opposite the real rim.
    # Invert only that erroneous roll/pad convention, retaining a reproducible old trial mode.
    corrected='--correct-flexion' in args[2:]
    pz=np.array(json.loads((d/'cc0-hand-topology-current-glove-feasibility.json').read_text())['R']['basis'])[:,2]; palmar=Vector((-1 if corrected else 1)*C@pz).normalized()
    labels=('f_pinky','f_ring','f_middle','f_index','thumb'); source_labels=('finger_0','finger_1','finger_2','finger_3','thumb'); mapping={wrist:'hand_ik.R'}
    for src_label,lab in zip(source_labels,labels):
        for k in (1,2,3):mapping[names.index(f'{src_label}_{k}_R')]=f'{lab}.{k:02}.R'
    used=set(int(x) for x in j[weights>1e-8]);assert used==set(mapping) and len(used)==16
    grp={i:('DEF-hand.R' if i==wrist else 'DEF-'+mapping[i]) for i in used}
    bpy.ops.wm.read_factory_settings(use_empty=True)
    A=bpy.data.armatures.new('Disposable skin calibration bridge'); arm=bpy.data.objects.new('Hand Posing compatible control trial',A);bpy.context.collection.objects.link(arm);bpy.context.view_layer.objects.active=arm;arm.select_set(True);bpy.ops.object.mode_set(mode='EDIT')
    def add(name,h,e,parent=None,roll=None,deform=False):
        b=A.edit_bones.new(name);b.head=Vector(conv(h));b.tail=Vector(conv(e));b.use_deform=deform
        if parent:b.parent=A.edit_bones[parent]
        if roll is not None:b.align_roll(roll)
        return b
    end_by={}; mid=names.index('finger_2_1_R');end_by[wrist]=r[mid];
    add('upper_arm_parent.R',r[wrist],r[mid],roll=palmar)
    add('hand_ik.R',r[wrist],r[mid],parent='upper_arm_parent.R',roll=palmar);add('palm_bridge.R',r[wrist],r[mid],parent='hand_ik.R',roll=palmar)
    add(grp[wrist],r[wrist],r[mid],roll=palmar,deform=True)
    rad=json.loads((d/'cc0-connected-R-hand-radiographic-joint-map-proof.json').read_text())['digits']
    digit_names=('little','ring','middle','index','thumb')
    for src_label,lab,dig in zip(source_labels,labels,digit_names):
        ids=[names.index(f'{src_label}_{k}_R') for k in (1,2,3)]
        for k,i in enumerate(ids):
            if k<2:end=r[ids[k+1]]
            else:
                direction=r[i]-r[ids[k-1]];direction/=np.linalg.norm(direction);end=r[i]+direction*float(rad[dig]['terminal_external_cm'])
            end_by[i]=end;parent='palm_bridge.R' if k==0 else mapping[ids[k-1]]
            add(mapping[i],r[i],end,parent=parent,roll=palmar);add(grp[i],r[i],end,roll=palmar,deform=True)
    bpy.ops.object.mode_set(mode='OBJECT');arm.show_in_front=True;arm.data.display_type='STICK';arm.pose.bones['upper_arm_parent.R']['IK_FK']=0.
    for i in used:
        c=arm.pose.bones[grp[i]].constraints.new('COPY_TRANSFORMS');c.target=arm;c.subtarget=mapping[i];c.target_space='POSE';c.owner_space='POSE'
    def mesh_obj(name,verts,faces):
        m=bpy.data.meshes.new(name);m.from_pydata(conv(verts).tolist(),[],np.asarray(faces)[:,[0,2,1]].tolist());m.update();o=bpy.data.objects.new(name,m);bpy.context.collection.objects.link(o);return o
    hand=mesh_obj('Exact existing adult connected hand shell',v,f)
    for i in used:hand.vertex_groups.new(name=grp[i])
    for k in range(len(v)):
        for i,a in zip(j[k],weights[k]):
            if a>1e-8:hand.vertex_groups[grp[int(i)]].add([k],float(a),'REPLACE')
    mod=hand.modifiers.new('Exact source skin','ARMATURE');mod.object=arm;mod.use_deform_preserve_volume=False
    tri=w['triangles']; rubber=tri[w['groups']=='rubber_grip_R'];assert len(rubber)>100
    def tri_obj(name,T):
        V,I=np.unique(T.reshape(-1,3),axis=0,return_inverse=True);return mesh_obj(name,V,I.reshape(-1,3))
    full=tri_obj('Unaltered measured 280 mm wheel',tri);target=tri_obj('Right grip surface - original measured triangles',rubber);full.hide_render=True;target.hide_render=True
    # Test exact original skin placement before executing the extension.
    rot=C@H@C.T;pos=conv(W)-rot@conv(r[wrist]);D=Matrix.Translation(Vector(pos))@Matrix(rot.tolist()).to_4x4();arm.pose.bones['hand_ik.R'].matrix=D@arm.data.bones['hand_ik.R'].matrix_local;bpy.context.view_layer.update()
    def eval_hand():
        q=hand.evaluated_get(bpy.context.evaluated_depsgraph_get()); m=q.to_mesh();vv=np.array([list(q.matrix_world@a.co) for a in m.vertices]);q.to_mesh_clear();return vv
    expected=conv((v-r[wrist])@H.T+W);initial=eval_hand();err=float(np.max(np.linalg.norm(initial-expected,axis=1)));assert err<.00005,f'bridge initial vertex error {err}'
    # The add-on's positive surface normal must point outward. Closed rubber source must be positive volume in right-handed Blender coordinates.
    rr=conv(rubber[:,[0,2,1],:]);volume=float(np.einsum('ni,ni->n',rr[:,0],np.cross(rr[:,1],rr[:,2])).sum()/6);assert volume>0,f'grip normal/winding invalid: {volume}'
    # Independent sign check at the proved starting wrist position; do not run solver if rejected.
    from mathutils.bvhtree import BVHTree
    tree=BVHTree.FromPolygons([target.matrix_world@v.co for v in target.data.vertices],[tuple(p.vertices) for p in target.data.polygons]); graph=bpy.context.evaluated_depsgraph_get(); ae=arm.evaluated_get(graph); axis_alignment={}
    for lab in labels[:4]:
        m=ae.pose.bones[f'{lab}.01.R'].matrix;loc,_,_,_=tree.find_nearest(m.translation);axis_alignment[lab]=float(m.to_3x3().col[2].normalized().dot((loc-m.translation).normalized()))
    if corrected:assert min(axis_alignment.values())>.90, f'corrected axis sign still invalid: {axis_alignment}'
    # Load only the released runtime modules, no persistent preference change or installation.
    module_root=next((t/'src').iterdir());sys.path.insert(0,str(module_root));import hand_posing as hp
    hp.register();assert hp.__version__=='0.1.1'
    calib=hp.HandCalibration(bpy.context,arm,'R',hand).capture();assert len(calib['fingers'])==15 and len(calib['support'])>=4
    solver=hp.retrieve_snap_solver(bpy.context,arm,'R');status='SUCCESS';error=None
    try:solver.snap(target,keyframe=True)
    except (ValueError,RuntimeError,KeyError) as e:status='REJECTED';error=str(e)
    bpy.context.view_layer.update(); final=eval_hand(); out_cm=final@C.T*100
    evaluated=arm.evaluated_get(bpy.context.evaluated_depsgraph_get()); wrist_actual=np.array(evaluated.pose.bones['DEF-hand.R'].matrix.translation)@C.T*100
    # Weight correspondence, full wheel and candidate persisted for independent collision checks outside Blender.
    np.savez(t/'trial-result.npz',vertices=out_cm,triangles=f,initial_vertices=initial@C.T*100,wheel=tri,wheel_groups=w['groups'],wrist_initial=W,wrist_actual=wrist_actual)
    target.hide_set(True);full.hide_render=False;hand.data.materials.append(bpy.data.materials.new('Glove diagnostic'));bpy.context.scene['trial_status']=status
    hp.unregister();bpy.ops.wm.save_as_mainfile(filepath=str(t/'trial-result.blend'),compress=True)
    res={'ok':True,'solver_status':status,'solver_error':error,'adapter_initial_error_mm':err*1000,'calibrated_fingers':len(calib['fingers']),'palm_support_cells':len(calib['support']),'grip_triangles':len(rubber),'full_wheel_triangles':len(tri),'wrist_move_cm':float(np.linalg.norm(W-wrist_actual)),'pinned_commit':'aea96dc55eaca480d5d9b56bef61be8df534b957','seconds':round(time.monotonic()-start,3),'axis_mode':'corrected' if corrected else 'original','initial_positive_flexion_toward_grip_dot':axis_alignment,'scope':'Disposable matching-name control bridge, not a generated Rigify rig; one local rubber grip solve; no body alteration or product integration.'}
except Exception as e:res={'ok':False,'error':repr(e),'trace':traceback.format_exc(),'seconds':round(time.monotonic()-start,3)}
out.write_text(json.dumps(res,indent=2),encoding='utf8')
if not res['ok']:raise RuntimeError(res['error'])
