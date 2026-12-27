"""UE commandlet: build all required cooked content and audit the expanded grid."""
from __future__ import annotations
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import json
from collections import Counter, defaultdict
import os
from pathlib import Path
import runpy
import sys
import traceback

import unreal

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "ue_build")]
from distribution import load_manifest, material_packages, model_count, model_assets


def main():
    target = Path(os.environ["UE_SPIKE_SUMMARY"])
    args = json.loads(os.environ["UE_SPIKE_ARGS"])
    glb = Path(args["glb"])
    m = load_manifest()
    stages = []
    settings = {
        "RACE_DIST_VEHICLES": str(glb),
        "RACE_GT3_EXPANSION_DIR": str(glb),
        "RACE_GT3_OPENINGS_DIR": str(glb),
        "RACE_GT3_WHEEL_FIT": "1",
        "RACE_AGGREGATE_PNG": args["aggregate"],
    }
    os.environ.update(settings)

    def stage(script, *argv, report_var=None):
        report = glb.parent / "editor" / f"{Path(script).stem}.json"
        report.parent.mkdir(parents=True, exist_ok=True)
        report.unlink(missing_ok=True)
        os.environ["UE_SPIKE_ARGS"] = json.dumps(argv)
        os.environ["UE_SPIKE_SUMMARY"] = str(report)
        if report_var:
            os.environ[report_var] = str(report)
        unreal.log(f"DISTRIBUTION: {script}")
        try:
            runpy.run_path(str(HERE / script), run_name="__main__")
        except SystemExit as stop:
            if stop.code not in (0, None):
                raise RuntimeError(f"{script} failed (code {stop.code}); see {report}") from stop
        if report_var or script in ("import_vehicle.py","build_scene.py","sync_vehicle_parts.py","tune_grid_materials.py"):
            if not report.exists():
                raise RuntimeError(f"{script} did not write its result: {report}")
            data = json.loads(report.read_text(encoding="utf8"))
            if data.get("ok") is not True:
                raise RuntimeError(f"{script} failed; see {report}: {data.get('error')}")
        stages.append(script)

    try:
        if not args["skip_import"]:
            stage("import_vehicle.py", "--grid", str(glb))
            stage("build_scene.py")
            stage("sync_vehicle_parts.py")
            stage("tune_grid_materials.py")
            stage("import_gt3_expansion.py", report_var="RACE_GRID_EXPANSION_REPORT")
            stage("import_gt3_openings.py", report_var="RACE_GT3_OPENINGS_REPORT")
            stage("finish_grid_materials.py", report_var="RACE_GRID_FINISH_REPORT")
        from build_livery import build_livery_material
        build_livery_material(unreal, "/Game/Spike/Materials/M_RaceNumberV2")
        for script, packages in m["materials"].items():
            report_var = {"build_aoyama_surfaces.py": "RACE_SURFACE_REPORT",
                          "build_aoyama_structure.py": "RACE_STRUCTURE_REPORT"}.get(script)
            stage(script, report_var=report_var)
            require_assets([f"/Game/Spike/{p}" for p in packages])
        require_assets(material_packages(m))
        for name in m["models"]:
            require_assets(model_assets(m, name))
        audit = audit_grid(m)
        target.write_text(json.dumps({"ok": True, "stages": stages, "grid":audit},indent=2),encoding="utf8")
    except Exception:
        target.write_text(json.dumps({"ok":False,"stages":stages,"error":traceback.format_exc()},indent=2),
                          encoding="utf8")
        raise
    finally:
        os.environ["UE_SPIKE_SUMMARY"] = str(target)


def require_assets(packages):
    lib = unreal.EditorAssetLibrary
    missing = [name for name in packages if not lib.does_asset_exist(name) or lib.load_asset(name) is None]
    if missing:
        raise RuntimeError("Missing/unloadable assets: " + ", ".join(missing))


def audit_grid(m):
    levels = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
    actors = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    assert levels.load_level(m["play_map"]), m["play_map"]
    groups = defaultdict(list)
    for actor in actors.get_all_level_actors():
        if not isinstance(actor, unreal.StaticMeshActor):
            continue
        tags = [str(t) for t in actor.tags if str(t).startswith("SimCar_")]
        if tags:
            if len(tags) != 1:
                raise RuntimeError(f"ambiguous car actor: {actor.get_path_name()}")
            mesh = actor.static_mesh_component.static_mesh
            if not mesh:
                raise RuntimeError(f"car {tags[0]} has a missing mesh")
            groups[int(tags[0].removeprefix("SimCar_"))].append(mesh)
    if set(groups) != set(range(m["grid_count"])):
        raise RuntimeError(f"wrong grid indices: {sorted(groups)}")
    actual = Counter()
    for idx, group in sorted(groups.items()):
        family = m["grid_cycle"][idx % len(m["grid_cycle"])]
        names = Counter(mesh.get_name() for mesh in group)
        issues = [part for part in m["required_vehicle_parts"] if names[part] != 1]
        if issues:
            raise RuntimeError(f"car {idx} requires exactly one of {issues}; got {names}")
        wrong_family = [mesh.get_path_name() for mesh in group
                        if f"/gt_grid_{family}/" not in mesh.get_path_name()]
        if wrong_family:
            raise RuntimeError(f"car {idx} should use {family}, has {wrong_family}")
        actual[family] += 1
    if actual != model_count(m):
        raise RuntimeError(f"wrong model counts: {actual}")
    return {"cars": len(groups), "models":dict(actual)}


if __name__=="__main__":
    main()
