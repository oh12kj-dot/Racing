"""Update only the installed GT3 paint and exterior material instances."""
import json
import os
from pathlib import Path
import sys
import traceback

import unreal as u

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_livery import build_livery_material
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"ue_build"))
from distribution import load_manifest


PARTS = {
    "M_Carbon": (["rear_wing", "rear_wing_stays", "rear_diffuser_fins"], (.019,.021,.025,1.), .18,.40),
    "M_RearCarbonSill": (["rear_diffuser_fins", "rear_diffuser"], (.027,.030,.034,1.), .18,.39),
    "M_RearChannel": (["rear_diffuser", "rear_valence_back"], (.018,.021,.025,1.), .12,.58),
    "M_GridExhaust": (["exhaust_surrounds"], (.245,.229,.203,1.), .86,.32),
    "M_WheelRim": (["wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"], (.041,.044,.048,1.), .81,.32),
    "M_Tyre": (["wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"], (.022,.024,.026,1.), .0,.89),
}


def run():
    paint=build_livery_material(u)
    lib=u.EditorAssetLibrary
    editor=u.get_editor_subsystem(u.EditorActorSubsystem)
    level=u.get_editor_subsystem(u.LevelEditorSubsystem)
    changed=set()
    cars=set()
    manifest=load_manifest()
    assert level.load_level(manifest["play_map"])
    for actor in editor.get_all_level_actors():
        if not isinstance(actor,u.StaticMeshActor):
            continue
        owner=next((str(t) for t in actor.tags if str(t).startswith("SimCar_")),None)
        if not owner:
            continue
        c=actor.static_mesh_component
        mesh=c.static_mesh
        if not mesh:
            continue
        part=mesh.get_name()
        if part=="body":
            cars.add(owner)
        for i, slot in enumerate(mesh.static_materials):
            name=str(slot.material_slot_name)
            if name not in PARTS:
                continue
            parts,color,metal,rough=PARTS[name]
            if part not in parts:
                continue
            mat=c.get_material(i)
            if not isinstance(mat,u.MaterialInstanceConstant):
                continue
            path=mat.get_path_name()
            if path in changed:
                continue
            ml=u.MaterialEditingLibrary
            ml.set_material_instance_vector_parameter_value(mat,"BaseColorFactor",u.LinearColor(*color))
            ml.set_material_instance_scalar_parameter_value(mat,"MetallicFactor",metal)
            ml.set_material_instance_scalar_parameter_value(mat,"RoughnessFactor",rough)
            if not lib.save_loaded_asset(mat):
                raise RuntimeError(f"Unable to save {path}")
            changed.add(path)
    assert len(cars)==manifest["grid_count"]
    assert any("M_GridExhaust" in x for x in changed),changed
    return dict(ok=True,paint=paint,models=len(manifest["models"]),cars=len(cars),assets=sorted(changed))


try:
    result=run()
except Exception:
    result=dict(ok=False,error=traceback.format_exc())
Path(os.environ["RACE_GRID_FINISH_REPORT"]).write_text(json.dumps(result,indent=2),encoding="utf8")
