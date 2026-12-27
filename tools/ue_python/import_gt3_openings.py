import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
from pathlib import Path
from collections import Counter,defaultdict
import json, os, sys, traceback, unreal as u
here=Path(__file__).resolve().parent
d=Path(os.environ["RACE_GT3_OPENINGS_DIR"]).resolve()
lib=u.EditorAssetLibrary
editor=u.get_editor_subsystem(u.EditorActorSubsystem)
level=u.get_editor_subsystem(u.LevelEditorSubsystem)
sys.path.insert(0,str(here.parent/"ue_build"))
from distribution import load_manifest, model_count
manifest=load_manifest()
families=manifest["models"]
wheel_fit=os.environ.get("RACE_GT3_WHEEL_FIT")=="1"
prefixes=("front_lamp_","main_grille_","front_brake_duct_","bonnet_extractors_","fender_vents_","rear_wheel_duct_","side_duct_","mesa_lower_grille_","headlamp_","rear_lamp_","rear_valence","rear_finish_","rear_diffuser")
# build_scene/import_gt3_expansion already assign these meshes, but
# RaceSpectatorGameMode applies wheelbase/2.75 to all non-wheel actors.
# A wing endplate must receive the same inverse compensation as its wing.
mounted_trim = {"door_handles","door_shutlines","front_canards",
                "rear_wing_endplate_l","rear_wing_endplate_r","rocker_blades"}
def managed(k):
    if wheel_fit and k in mounted_trim:
        return True
    return k in {"body","glass","front_splitter","roof_snorkel","cabin_sill_join","mirror_caps","mirror_glass","mirror_stems","roll_cage","rear_wing","rear_wing_stays","exhaust_surrounds","exhaust_outlets","exhaust_recess_trim","rear_lamps","grille_vanes","intakes","intakes_bezels","fender_vents","side_scoop_bezels","side_scoops"} or k.startswith(prefixes)
def import_glb(name):
    t=u.AssetImportTask(); t.filename=str(d/f"gt_grid_{name}.glb")
    t.destination_path="/Game/GT3WheelFit" if wheel_fit else "/Game/GT3SeatedTailLamps"
    t.automated=True; t.save=True; t.replace_existing=True
    u.AssetToolsHelpers.get_asset_tools().import_asset_tasks([t])
    arr=[lib.load_asset(p) for p in t.imported_object_paths]
    meshes={x.get_name():x for x in arr if isinstance(x,u.StaticMesh) and managed(x.get_name())}
    slots={str(s.material_slot_name) for s in meshes["body"].static_materials}
    assert {"M_Body","M_GridAccent","M_GridDuct","M_GT3ApertureSeal"}<=slots, (name,slots)
    assert {"rear_valence","rear_valence_back","rear_diffuser","rear_diffuser_fins"}<=meshes.keys()
    details=u.get_editor_subsystem(u.StaticMeshEditorSubsystem)
    # Keep the exported lip geometry on critical parts. The automatic Nanite
    # import can simplify thin clipped fans and independent returns differently.
    for key in ("body","exhaust_surrounds","exhaust_outlets","exhaust_recess_trim",
                "side_duct_walls","side_duct_core","rear_lamp_housings",
                "rear_lamp_housings_bezels","rear_lamp_covers","rear_lamps",
                "headlamp_elements","headlamp_covers","headlamp_reflectors",
                "headlamp_housings_bezels","headlamp_housings"):
        if key not in meshes:
            continue
        asset=meshes[key]
        nanite=asset.get_editor_property("nanite_settings")
        u.log(f"GT3 finish {name}/{key} original Nanite: {nanite.get_editor_property('enabled')}")
        nanite.set_editor_property("enabled",False)
        asset.set_editor_property("nanite_settings",nanite)
        assert not asset.get_editor_property("nanite_settings").get_editor_property("enabled"), key
        lib.save_loaded_asset(asset,only_if_is_dirty=False)
    canopy=meshes["glass"]
    canopy.set_editor_property("allow_cpu_access",True)
    lib.save_loaded_asset(canopy,only_if_is_dirty=False)
    # A true opening contains separate mouth, return and downstream core parts.
    required={"body","rear_lamps","rear_lamp_housings","rear_lamp_housings_bezels","rear_lamp_covers","main_grille_walls","main_grille_core","main_grille_fins",
        "front_brake_duct_walls","front_brake_duct_core","front_brake_duct_fins",
        "bonnet_extractors_walls","bonnet_extractors_core",
        "fender_vents_walls","fender_vents_core"}
    if wheel_fit:
        required |= mounted_trim
    assert required<=meshes.keys(), (name,required-meshes.keys(),meshes.keys())
    assert all(f"gt_grid_{name}" in x.get_path_name() for x in meshes.values()),name
    return meshes
result={}
try:
    sys.path.insert(0,str(here))
    from build_livery import build_livery_material
    if not wheel_fit:
        result["paint"]=build_livery_material(u)
    export_wb={n: json.loads((d/f"gt_grid_{n}.summary.json").read_text(encoding="utf-8"))["dimensions_m"]["wheelbase"] for n in families} if wheel_fit else {}
    if wheel_fit:
        assert all(2.4<x<3.0 for x in export_wb.values())
        result["source_wheelbases"]=export_wb
    new={n:import_glb(n) for n in families}
    from build_gt3_optics import build_optical_finishes, finish_for
    from build_gt3_composite import CARBON_SLOTS, build_composite
    optical = build_optical_finishes(u)
    composite = build_composite(u)
    result["aero"] = {}
    result["optics"] = {}
    result["layouts"]={}
    result["mounts"]={}
    for map_path in (manifest["play_map"],manifest["base_map"]):
        mapname=map_path.rsplit("/",1)[-1]
        assert level.load_level(map_path),mapname
        groups=defaultdict(list)
        for a in editor.get_all_level_actors():
            if not isinstance(a,u.StaticMeshActor):continue
            t=next((str(t) for t in a.tags if str(t).startswith("SimCar_")),None)
            if t:groups[int(t[7:])].append(a)
        assert len(groups)==manifest["grid_count"]
        counts=Counter()
        fitted=Counter()
        mounted=Counter()
        aero=Counter()
        scale_change={}
        for i,actors in sorted(groups.items()):
            existing=defaultdict(list)
            mats={}
            for a in actors:
                c=a.static_mesh_component
                m=c.static_mesh
                if not m:continue
                existing[m.get_name()].append(a)
                for j,slot in enumerate(m.static_materials):
                    k=str(slot.material_slot_name)
                    if (k,m.get_name()) not in mats:
                        mats[(k,m.get_name())]=c.get_material(j)
                    if c.get_material(j) != composite:
                        mats.setdefault((k,"*"),c.get_material(j))
            origin=existing["body"][0]
            body_asset=origin.static_mesh_component.static_mesh.get_path_name()
            name=next(n for n in families if "/gt_grid_"+n+"/" in body_asset)
            ref_scale=origin.get_actor_scale3d()
            # The viewer applies physical_wheelbase/2.75 to non-wheel actors.
            # These fitted exterior parts already use physical longitudinal
            # dimensions. Publish them in the same 2.75 m asset frame as the
            # original cockpit so the runtime conversion is applied once.
            if wheel_fit:
                assert abs(ref_scale.y-ref_scale.z)<.001 and ref_scale.y>0.
                ref_scale=u.Vector(ref_scale.y*(2.75/export_wb[name]),ref_scale.y,ref_scale.z)
            ref_location,ref_rotation,ref_tags=origin.get_actor_location(),origin.get_actor_rotation(),list(origin.tags)
            for part,old in existing.items():
                if not managed(part):continue
                if part not in new[name]:
                    for a in old: assert editor.destroy_actor(a),part
            for part,mesh in new[name].items():
                old=existing.get(part,[])
                if old:
                    a=old[0]
                    for extra in old[1:]: assert editor.destroy_actor(extra),part
                else:
                    a=editor.spawn_actor_from_class(u.StaticMeshActor,ref_location,ref_rotation)
                    assert a,part
                    a.tags=ref_tags
                    a.set_actor_label(f"GT3Fit_{i:02d}_{part}")
                trim = wheel_fit and part in mounted_trim
                if trim:
                    old_x = a.get_actor_scale3d().x
                a.set_actor_scale3d(ref_scale)
                if trim:
                    # Record before/after fitted scale, not an inferred asset
                    # size. A repeated clean import may already be corrected.
                    actual = a.get_actor_scale3d()
                    assert abs(actual.x*export_wb[name]/2.75-actual.y)<1.e-5, (i,part)
                    assert abs(actual.x-ref_scale.x)<1.e-5, (i,part)
                    scale_change.setdefault(name, {})[part] = [old_x,actual.x]
                    mounted[part]+=1
                c=a.static_mesh_component
                c.set_mobility(u.ComponentMobility.MOVABLE)
                if c.static_mesh!=mesh: assert c.set_static_mesh(mesh),part
                c.set_collision_enabled(u.CollisionEnabled.NO_COLLISION)
                finish=finish_for(name, part)
                if finish:
                    # Preserve the original GLB slot and mesh names. No
                    # extra components, lights, materials per emitter or
                    # changes to the pedal-driven rear_lamps binding.
                    assert len(mesh.static_materials)==1,(name,part)
                    c.set_material(0,optical[finish])
                    assert c.get_material(0)==optical[finish]
                    c.set_cast_shadow(False)
                    fitted[part]+=1
                    continue
                for j,slot in enumerate(mesh.static_materials):
                    k=str(slot.material_slot_name)
                    # A shared slot name does not make a cockpit part an aero panel.
                    if CARBON_SLOTS.get(part) == k:
                        c.set_material(j,composite)
                        assert c.get_material(j) == composite,(name,part,k)
                        aero[part]+=1
                        continue
                    m=mats.get((k,part)) or mats.get((k,"*"))
                    if m and not k.startswith("M_GT3"):
                        c.set_material(j,m)
            counts[name]+=1
        assert len(fitted)==8 and set(fitted.values())=={manifest["grid_count"]}, (mapname,fitted)
        if wheel_fit:
            assert set(mounted)==mounted_trim and set(mounted.values())=={manifest["grid_count"]}, (mapname,mounted)
            result["mounts"][mapname]={"actors":dict(mounted),"scale_x":scale_change}
        assert set(aero) == {k for k in CARBON_SLOTS if managed(k)}, (mapname,aero)
        assert set(aero.values()) == {manifest["grid_count"]}, (mapname,aero)
        result["aero"][mapname]=dict(aero)
        result["optics"][mapname]=dict(fitted)
        expected=(model_count(manifest) if map_path==manifest["play_map"] else
                  {n:manifest["grid_count"]//len(manifest["base_models"]) for n in manifest["base_models"]})
        assert counts==expected,(mapname,counts)
        assert level.save_current_level(),mapname
        result["layouts"][mapname]=dict(counts)
    result["parts"]={n:sorted(v) for n,v in new.items()}
    result["ok"]=True
except Exception:
    result["ok"]=False
    result["error"]=traceback.format_exc()
Path(os.environ.get("RACE_GT3_OPENINGS_REPORT", str(d/"imported.json"))).write_text(json.dumps(result,indent=2),encoding="utf-8")
