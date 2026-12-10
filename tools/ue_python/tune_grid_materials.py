import sys, json, os, traceback
sys.path.insert(0, "C:/AI/App_Dev/Racing/tools/ue_python")
out = os.environ.get("UE_SPIKE_SUMMARY"); res={"ok":False}
try:
    import unreal
    from build_livery import build_livery_material
    res["livery"]=build_livery_material(unreal)
    lib=unreal.EditorAssetLibrary; ml=unreal.MaterialEditingLibrary
    # (material, base colour, scalar overrides)
    tune = {
        "M_WheelRim": ((0.030, 0.030, 0.034, 1.0), {"MetallicFactor": 0.85, "RoughnessFactor": 0.36}),
        "M_Glass": ((0.004, 0.006, 0.009, 1.0), {"MetallicFactor": 0.0, "RoughnessFactor": 0.06, "ClearCoatFactor": 0.9}),
        "M_Carbon": ((0.016, 0.019, 0.024, 1.0), {"RoughnessFactor": 0.30}),
        "M_Tyre": ((0.034, 0.034, 0.036, 1.0), {"RoughnessFactor": 0.92}),
    }
    done=[]
    for v in ("gt_grid_crest","gt_grid_flare","gt_grid_ridge"):
        for name,(color,scalars) in tune.items():
            path=f"/Game/Spike/Vehicles/{v}/Materials/{name}"
            a=lib.load_asset(path)
            ml.set_material_instance_vector_parameter_value(a,"BaseColorFactor",unreal.LinearColor(*color))
            for k,val in scalars.items():
                ml.set_material_instance_scalar_parameter_value(a,k,val)
            lib.save_asset(path); done.append(path)
    res["tuned"]=len(done); res["ok"]=True
except Exception: res["error"]=traceback.format_exc()
open(out,"w").write(json.dumps(res,indent=1))
