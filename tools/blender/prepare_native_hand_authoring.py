"""Prepare the existing connected adult right-hand shell as an editable native Blender rig.

This is a visual authoring fixture, not a new adult, a new grip result, or a product asset.
Keep the proven wheel and palm placement. Start the fingers in their anatomical rest
configuration rather than another rejected automatic contact solution. The Blender
armature is checked against the source skin transform and can be posed directly.
"""
from pathlib import Path
import bpy, numpy as np, json, hashlib, sys, time
from mathutils import Matrix, Vector

start=time.monotonic()
d=Path(sys.argv[sys.argv.index('--')+1]); ref=d/'real-f1-wheel-reference'
src=d/'cc0-connected-R-hand-neutral-shell-bind-candidate.npz'
wheel_src=ref/'photo-metrology-wheel-polished-candidate.npz'
palm_src=ref/'photo-metrology-wheel-connected-right-transfer-proof.json'
proof=ref/'native-editable-right-hand-authoring-proof.json'
out=ref/'native-editable-right-hand-authoring.blend'
try:
    assert not out.exists() and not proof.exists(), 'authoring fixture already exists'
    z=np.load(src,allow_pickle=False); w=np.load(wheel_src,allow_pickle=False)
    names=list(z['names']); parents=list(z['parent_names']); r=z['rest_positions']; v=z['vertices']; f=z['triangles']; j=z['joints']; weights=z['weights'];
    P=json.loads(palm_src.read_text(encoding='utf-8'))['pose']['hand_R']; H=np.array(P['rotation_from_reference']); W=np.array(P['position_cm']); wrist=names.index('hand_R')
    assert np.allclose(H@H.T,np.eye(3),atol=1e-6) and np.linalg.det(H)>.999
    assert np.allclose(weights.sum(1),1,atol=1e-5)
    # UE/wheel centimetres to Blender's right-handed metre coordinates.
    C=np.diag([1.,-1.,1.]); conv=lambda a: np.asarray(a)@C.T*.01
    used={int(x) for x in j[weights>1e-8]}; need=set(used)
    for i in list(used):
        while parents[i]:
            i=names.index(parents[i]);need.add(i)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    arm_data=bpy.data.armatures.new('Existing adult hand skeleton'); arm=bpy.data.objects.new('Editable adult hand',arm_data);bpy.context.collection.objects.link(arm)
    bpy.context.view_layer.objects.active=arm;arm.select_set(True);bpy.ops.object.mode_set(mode='EDIT')
    for i in sorted(need):
        n=names[i];b=arm_data.edit_bones.new(n);b.head=Vector(conv(r[i]));children=[k for k,p in enumerate(parents) if p==n and k in need]
        if children:
            k=max(children,key=lambda k:np.linalg.norm(r[k]-r[i]));end=r[k]
        elif parents[i]:
            q=r[i]-r[names.index(parents[i])];end=r[i]+q*.65
        else:end=r[i]+[0,0,1]
        if np.linalg.norm(end-r[i])<1e-6:end=r[i]+[0,0,1]
        b.tail=Vector(conv(end))
        if parents[i] and parents[i] in arm_data.edit_bones:b.parent=arm_data.edit_bones[parents[i]]
    bpy.ops.object.mode_set(mode='OBJECT');arm.show_in_front=True;arm.data.display_type='STICK'
    mesh=bpy.data.meshes.new('Connected anatomical hand shell');mesh.from_pydata(conv(v).tolist(),[],f[:,[0,2,1]].tolist());mesh.update();hand=bpy.data.objects.new('Existing connected hand shell',mesh);bpy.context.collection.objects.link(hand)
    for i in used:hand.vertex_groups.new(name=names[i])
    for k in range(len(v)):
        for i,a in zip(j[k],weights[k]):
            if a>1e-8:hand.vertex_groups[names[int(i)]].add([k],float(a),'REPLACE')
    mod=hand.modifiers.new('Exact source skin weights','ARMATURE');mod.object=arm;mod.use_deform_preserve_volume=False
    mat=bpy.data.materials.new('Diagnostic racing glove');mat.diffuse_color=(.16,.17,.19,1);hand.data.materials.append(mat)
    # Unaltered measured wheel triangles, with deterministic deduplicated vertices.
    tri=w['triangles'];vv,ix=np.unique(tri.reshape(-1,3),axis=0,return_inverse=True);wf=ix.reshape(-1,3)[:,[0,2,1]]
    wm=bpy.data.meshes.new('Measured wheel surface');wm.from_pydata(conv(vv).tolist(),[],wf.tolist());wm.update();wo=bpy.data.objects.new('280 mm measured Formula wheel',wm);bpy.context.collection.objects.link(wo)
    wm0=bpy.data.materials.new('Wheel inspection material');wm0.diffuse_color=(.045,.05,.06,1);wo.data.materials.append(wm0)
    # Single rigid palm transform preserves every source point and native joint length.
    rot=C@H@C.T; pos=conv(W)-rot@conv(r[wrist]); D=Matrix.Translation(Vector(pos))@Matrix(rot.tolist()).to_4x4()
    for pb in arm.pose.bones:
        pb.matrix=D@pb.bone.matrix_local
        bpy.context.view_layer.update()
    deps=bpy.context.evaluated_depsgraph_get(); q=hand.evaluated_get(deps);qmesh=q.to_mesh(); actual=np.array([list(q.matrix_world@a.co) for a in qmesh.vertices]);q.to_mesh_clear()
    expected=conv((v-r[wrist])@H.T+W);err=float(np.max(np.linalg.norm(actual-expected,axis=1)))
    assert err<.00005, f'native armature skin transform differs by {err} m'
    for o in bpy.context.selected_objects:o.select_set(False)
    arm.select_set(True);bpy.context.view_layer.objects.active=arm
    # Pose authoring viewport deliberately highlights the same source palm and individual joints.
    bpy.context.scene['authoring_scope']='Existing connected hand + exact wheel; open digits, editable pose, not grip acceptance';bpy.context.scene.unit_settings.system='METRIC';bpy.context.scene.unit_settings.scale_length=1
    bpy.context.scene.tool_settings.use_keyframe_insert_auto=False
    bpy.ops.wm.save_as_mainfile(filepath=str(out),compress=True)
    res={'ok':True,'source_sha256':{x.name:hashlib.sha256(x.read_bytes()).hexdigest() for x in (src,wheel_src,palm_src)},'blend_sha256':hashlib.sha256(out.read_bytes()).hexdigest(),'same_adult_hand_vertices':len(v),'same_adult_hand_triangles':len(f),'skin_bones':len(used),'editable_bone_count':len(need),'wheel_triangles':len(tri),'max_native_source_error_mm':err*1000,'palm_position_cm':W.tolist(),'blender_version':bpy.app.version_string,'seconds':round(time.monotonic()-start,3),'limitation':'Open fingers deliberately not an accepted grasp. Native editable hand authoring only, no product or new anatomy.'}
except Exception as e:
    import traceback;res={'ok':False,'error':repr(e),'trace':traceback.format_exc()}
proof.write_text(json.dumps(res,indent=2),encoding='utf-8')
if not res['ok']:raise RuntimeError(res['error'])
