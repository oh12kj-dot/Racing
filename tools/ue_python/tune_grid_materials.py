import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import sys, json, os, traceback
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
out = os.environ.get("UE_SPIKE_SUMMARY"); res={"ok":False}
try:
    import unreal
    from build_livery import build_livery_material
    res["livery"]=build_livery_material(unreal)
    lib=unreal.EditorAssetLibrary; ml=unreal.MaterialEditingLibrary
    # (material, base colour, scalar overrides)
    tune = {
        "M_WheelRim": ((0.030, 0.030, 0.034, 1.0), {"MetallicFactor": 0.85, "RoughnessFactor": 0.36}),
        # Tinted non-metallic polycarbonate. A chrome-like side window
        # reflected the bright ground as a solid band at broadcast angles.
        "M_Glass": ((0.019, 0.030, 0.041, 0.72), {"MetallicFactor": 0.0, "RoughnessFactor": 0.105}),
        "M_LampCoverClear": ((0.34, 0.38, 0.44, 0.16), {"MetallicFactor": 0.0, "RoughnessFactor": 0.04}),
        "M_LampCoverRed": ((0.55, 0.012, 0.018, 0.42), {"MetallicFactor": 0.0, "RoughnessFactor": 0.05}),
        "M_GridReflector": ((0.30, 0.32, 0.36, 1.0), {"MetallicFactor": 0.85, "RoughnessFactor": 0.16}),
        "M_Carbon": ((0.016, 0.019, 0.024, 1.0), {"RoughnessFactor": 0.30}),
        "M_Tyre": ((0.034, 0.034, 0.036, 1.0), {"RoughnessFactor": 0.92}),
    }
    done=[]
    for v in ("gt_grid_crest","gt_grid_flare","gt_grid_ridge"):
        for name,(color,scalars) in tune.items():
            path=f"/Game/Spike/Vehicles/{v}/Materials/{name}"
            a=lib.load_asset(path)
            if a is None:
                res.setdefault("missing",[]).append(path); continue
            if name in ("M_Glass","M_LampCoverClear","M_LampCoverRed"):
                # glass must blend: the importer picks an opaque clear-coat parent, so switch to a translucent one
                for cand in ("MI_Default_Blend_DS","MI_Default_Blend"):
                    par=unreal.load_object(None,f"/InterchangeAssets/gltf/MaterialInstances/{cand}.{cand}")
                    if par:
                        a.set_editor_property("parent",par); res.setdefault("glass_parent",cand); break
            ml.set_material_instance_vector_parameter_value(a,"BaseColorFactor",unreal.LinearColor(*color))
            for k,val in scalars.items():
                ml.set_material_instance_scalar_parameter_value(a,k,val)
            lib.save_asset(path); done.append(path)
    res["tuned"]=len(done)
    translucent_ok = "glass_parent" in res
    res["ok"]=translucent_ok
    if not translucent_ok: res["error"]="no translucent parent material found; glass would stay opaque"
except Exception: res["error"]=traceback.format_exc()
open(out,"w").write(json.dumps(res,indent=1))
