"""tools/ue_python/sync_vehicle_parts.py

Runs INSIDE the Unreal Editor (-run=pythonscript). Brings the already-built level in step with the
imported vehicle meshes: build_scene.py places one StaticMeshActor per part ONCE, so a part added to the
Blender build later (roll cage, seat, dash, lamp housings, ...) is imported as an asset but never appears
in the app. For every car group (tag SimCar_NN) this spawns the missing parts at the car's transform,
with the same tags and mobility, and saves the level. Parts already placed are left alone.

It also REMOVES parts that the current Blender build no longer produces (actors and assets), judged from
build/vehicles/<model>.summary.json.

Usage: UnrealEditor-Cmd.exe <uproject> -run=pythonscript -script=sync_vehicle_parts.py
Env: UE_SPIKE_SUMMARY = JSON result path.
"""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import json
import os
import traceback

import unreal

LEVEL = "/Game/Spike/Maps/L_Spike"
VEHICLES = "/Game/Spike/Vehicles"
SUMMARY_DIR = os.environ.get("RACE_DIST_VEHICLES", os.path.join(os.path.dirname(__file__), "..", "..", "build", "vehicles"))


def main():
    res = {"ok": False}
    try:
        unreal.EditorLoadingAndSavingUtils.load_map(LEVEL)
        eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
        lib = unreal.EditorAssetLibrary

        models = {}
        for path in lib.list_assets(VEHICLES, recursive=True):
            folder = path[len(VEHICLES) + 1:].split("/", 1)[0]
            if not folder.startswith("gt_grid_") or "/StaticMeshes/" not in path:
                continue
            obj = lib.load_asset(path)
            if isinstance(obj, unreal.StaticMesh):
                models.setdefault(folder, {})[path.rsplit("/", 1)[-1].split(".")[0]] = obj

        cars = {}
        for actor in eas.get_all_level_actors():
            if not isinstance(actor, unreal.StaticMeshActor):
                continue
            tag = next((str(t) for t in actor.tags if str(t).startswith("SimCar_")), None)
            if tag:
                cars.setdefault(tag, []).append(actor)

        valid = {}
        for model in models:
            with open(f"{SUMMARY_DIR}/{model}.summary.json", encoding="utf-8") as f:
                valid[model] = set(json.load(f)["parts"])
        # Stale assets are deleted only AFTER the level has been fixed up and saved, so a failure part-way
        # never leaves the level pointing at deleted meshes.
        stale_assets = []
        for model, parts in models.items():
            for part in sorted(set(parts) - valid[model]):
                stale_assets.append((model, part))
                del parts[part]

        spawned = 0
        removed_actors = 0
        per_car = {}
        for tag, actors in sorted(cars.items()):
            mesh_path = None
            for a in actors:
                mesh = a.static_mesh_component.static_mesh
                if mesh:
                    mesh_path = mesh.get_path_name()
                    break
            model = mesh_path[len(VEHICLES) + 1:].split("/", 1)[0] if mesh_path else None
            if model not in models:
                raise RuntimeError(f"{tag}: cannot resolve model from {mesh_path}")
            ref = actors[0]
            ref_location, ref_rotation, ref_tags = ref.get_actor_location(), ref.get_actor_rotation(), list(ref.tags)
            for a in list(actors):
                mesh = a.static_mesh_component.static_mesh
                if mesh is None or mesh.get_name() not in valid[model]:
                    eas.destroy_actor(a)
                    actors.remove(a)
                    removed_actors += 1
            placed = {a.static_mesh_component.static_mesh.get_name() for a in actors}
            idx = tag[len("SimCar_"):]
            added = []
            for part, mesh in sorted(models[model].items()):
                if part in placed:
                    continue
                new = eas.spawn_actor_from_class(unreal.StaticMeshActor, ref_location, ref_rotation)
                if new is None:
                    raise RuntimeError(f"spawn failed for {tag} {part}")
                new.set_actor_label(f"SpikeCar_{idx}_{part}")
                new.static_mesh_component.set_static_mesh(mesh)
                new.static_mesh_component.set_mobility(unreal.ComponentMobility.MOVABLE)
                new.tags = ref_tags
                spawned += 1
                added.append(part)
            per_car[tag] = {"model": model, "before": len(actors), "added": len(added)}
            res.setdefault("added_parts", sorted(added) if added else res.get("added_parts", []))
        if not unreal.EditorLoadingAndSavingUtils.save_current_level():
            raise RuntimeError("save_current_level failed; stale assets were not deleted")
        removed_assets = []
        for model, part in stale_assets:
            if lib.delete_asset(f"{VEHICLES}/{model}/StaticMeshes/{part}"):
                removed_assets.append(f"{model}/{part}")
            else:
                res.setdefault("delete_failed", []).append(f"{model}/{part}")
        res["removed_assets"] = removed_assets
        res.update(ok=True, spawned=spawned, removed_actors=removed_actors, cars=len(cars), per_car=per_car)
    except Exception:
        res["error"] = traceback.format_exc()
    with open(os.environ["UE_SPIKE_SUMMARY"], "w", encoding="utf-8") as f:
        json.dump(res, f, indent=1)


main()
