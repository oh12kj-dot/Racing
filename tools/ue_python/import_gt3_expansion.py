import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
from pathlib import Path
from collections import Counter,defaultdict
import json,os,traceback,unreal as u
d=Path(os.environ["RACE_GT3_EXPANSION_DIR"]).resolve()
level=u.get_editor_subsystem(u.LevelEditorSubsystem)
actors=u.get_editor_subsystem(u.EditorActorSubsystem)
lib=u.EditorAssetLibrary
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'ue_build'))
from distribution import load_manifest, model_count
manifest=load_manifest()
source=manifest['base_map']
dest=manifest['play_map']
res={}
def imported(name):
    task=u.AssetImportTask()
    task.filename=str(d/f'gt_grid_{name}.glb')
    task.destination_path='/Game/GT3Expansion'
    task.automated=True
    task.save=True
    task.replace_existing=True
    u.AssetToolsHelpers.get_asset_tools().import_asset_tasks([task])
    arr=[lib.load_asset(path) for path in task.imported_object_paths]
    meshes={a.get_name():a for a in arr if isinstance(a,u.StaticMesh)}
    must=set(manifest['required_vehicle_parts'])
    # Asset names vary only if a generator removes a required presentation part.
    assert must<=meshes.keys() and len(meshes)>=35,(name,sorted(meshes))
    assert all(f'gt_grid_{name}' in a.get_path_name() for a in meshes.values())
    return meshes
try:
    new={n:imported(n) for n in manifest['models'] if n not in manifest['base_models']}
    if not lib.does_asset_exist(dest):
        assert lib.duplicate_asset(source,dest), dest
    assert level.load_level(dest)
    groups=defaultdict(list)
    for a in actors.get_all_level_actors():
        if isinstance(a,u.StaticMeshActor):
            tag=next((str(t) for t in a.tags if str(t).startswith('SimCar_')),None)
            if tag:
                groups[int(tag[7:])].append(a)
    assert len(groups)==manifest['grid_count']
    counts=Counter()
    for i,group in sorted(groups.items()):
        n=manifest['grid_cycle'][i%len(manifest['grid_cycle'])]
        if n not in new:
            counts[n]+=1
            continue
        donor={a.static_mesh_component.static_mesh.get_name():a for a in group if a.static_mesh_component.static_mesh}
        ref=donor['body']
        ref_loc,ref_rot,ref_tags=ref.get_actor_location(),ref.get_actor_rotation(),list(ref.tags)
        fallback={}
        materials={}
        for k,a in donor.items():
            c=a.static_mesh_component
            materials[k]={str(x.material_slot_name):c.get_material(j) for j,x in enumerate(c.static_mesh.static_materials)}
            fallback.update(materials[k])
        for k,a in donor.items():
            if k not in new[n]:
                assert actors.destroy_actor(a),k
        for k,m in new[n].items():
            a=donor.get(k)
            if a is None:
                a=actors.spawn_actor_from_class(u.StaticMeshActor,ref_loc,ref_rot)
                assert a is not None,k
                a.tags=ref_tags
                a.set_actor_label(f'SpikeCar_{i:02d}_{k}')
            c=a.static_mesh_component
            c.set_mobility(u.ComponentMobility.MOVABLE)
            if c.static_mesh!=m:
                assert c.set_static_mesh(m)
            c.set_collision_enabled(u.CollisionEnabled.NO_COLLISION)
            # Established glass and carbon parents carry the production render settings.
            for j,x in enumerate(m.static_materials):
                slot=str(x.material_slot_name)
                material=materials.get(k,{}).get(slot) or fallback.get(slot)
                if material:
                    c.set_material(j,material)
        counts[n]+=1
    assert counts==model_count(manifest),counts
    assert level.save_current_level()
    res={'ok':True,'counts':dict(counts),'parts':{k:sorted(v) for k,v in new.items()}}
except Exception:
    res={'ok':False,'error':traceback.format_exc()}
Path(os.environ.get('RACE_GRID_EXPANSION_REPORT',str(d/'level-result.json'))).write_text(json.dumps(res,indent=2),encoding='utf-8')
