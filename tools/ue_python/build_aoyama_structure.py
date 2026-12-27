"""Bake the world-space triplanar weathering material for venue structures.

Run inside the Unreal Editor commandlet. Shares the existing Aoyama aggregate
map: R is bias-free albedo/roughness noise, G/B are signed height slopes.
The C++ caller supplies each authored base colour, roughness and mode.
"""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
from pathlib import Path
import json, os, traceback
import unreal as u

folder = "/Game/Spike/Materials/Aoyama"
name = "M_AoyamaStructure"
default_report = Path(__file__).resolve().parents[2] / "build" / "aoyama-structure" / "editor.json"
report = Path(os.environ.get("RACE_STRUCTURE_REPORT", str(default_report)))
m = u.MaterialEditingLibrary
lib = u.EditorAssetLibrary
try:
    texture = lib.load_asset(f"{folder}/T_AoyamaAggregate")
    assert texture, "T_AoyamaAggregate is missing; run build_aoyama_surfaces.py first"
    path = f"{folder}/{name}"
    if lib.does_asset_exist(path):
        mat = lib.load_asset(path)
        m.delete_all_material_expressions(mat)
    else:
        mat = u.AssetToolsHelpers.get_asset_tools().create_asset(
            name, folder, u.Material, u.MaterialFactoryNew())
    assert mat

    pos = m.create_material_expression(mat, u.MaterialExpressionWorldPosition, -900, -260)
    nrm = m.create_material_expression(mat, u.MaterialExpressionVertexNormalWS, -900, -90)
    grain = m.create_material_expression(mat, u.MaterialExpressionTextureObject, -900, 90)
    grain.set_editor_property("texture", texture)
    grain.set_editor_property("sampler_type", u.MaterialSamplerType.SAMPLERTYPE_MASKS)

    def vector(name_, default, y):
        e = m.create_material_expression(mat, u.MaterialExpressionVectorParameter, -900, y)
        e.set_editor_property("parameter_name", name_)
        e.set_editor_property("default_value", u.LinearColor(*default))
        return e

    def scalar(name_, default, y):
        e = m.create_material_expression(mat, u.MaterialExpressionScalarParameter, -900, y)
        e.set_editor_property("parameter_name", name_)
        e.set_editor_property("default_value", default)
        return e

    tint = vector("BaseColor", (.44, .45, .43, 1.0), 260)
    rough = scalar("Roughness", .88, 470)
    metallic = scalar("Metallic", 0.0, 560)
    mode = scalar("Mode", 0.0, 650)
    weather = scalar("Weather", 1.0, 740)

    custom = m.create_material_expression(mat, u.MaterialExpressionCustom, -360, 20)
    custom.set_editor_property("output_type", u.CustomMaterialOutputType.CMOT_FLOAT3)
    inputs = []
    for field in ("Tint", "WorldCm", "WorldN", "Grain", "Mode", "Weather", "BaseRough"):
        obj = u.CustomInput()
        obj.set_editor_property("input_name", field)
        inputs.append(obj)
    custom.set_editor_property("inputs", inputs)
    outputs = []
    for out_name, typ in (("MicroNormal", u.CustomMaterialOutputType.CMOT_FLOAT3),
                          ("SurfaceRoughness", u.CustomMaterialOutputType.CMOT_FLOAT1)):
        obj = u.CustomOutput()
        obj.set_editor_property("output_name", out_name)
        obj.set_editor_property("output_type", typ)
        outputs.append(obj)
    custom.set_editor_property("additional_outputs", outputs)
    custom.set_editor_property("code", r'''
// World-space triplanar weathering for venue structures. Mode 0 = concrete
// or plaster (formwork lift lines, rain streaks, stronger mottling);
// Mode 1 = painted cladding or metal (subtle variation only).
float3 N = abs(WorldN);
N = N * N; N = N * N;
N /= max(N.x + N.y + N.z, 1e-4);
float3 p = WorldCm;

// Coarse mottling. Vertical planes stretch the sample along Z for rain streaks.
float3 cXY = Texture2DSample(Grain, GrainSampler, p.xy / 190.0).rgb;
float3 cXZ = Texture2DSample(Grain, GrainSampler, float2(p.x / 190.0, p.z / 760.0)).rgb;
float3 cYZ = Texture2DSample(Grain, GrainSampler, float2(p.y / 190.0, p.z / 760.0)).rgb;
float3 coarse = cXY * N.z + cXZ * N.y + cYZ * N.x;

// Fine grain at a 34 cm tile, isotropic on every plane.
float3 fXY = Texture2DSample(Grain, GrainSampler, p.xy / 34.0).rgb;
float3 fXZ = Texture2DSample(Grain, GrainSampler, p.xz / 34.0).rgb;
float3 fYZ = Texture2DSample(Grain, GrainSampler, p.yz / 34.0).rgb;
float3 fine = fXY * N.z + fXZ * N.y + fYZ * N.x;

float concrete = 1.0 - step(0.5, Mode);
float painted = 1.0 - concrete;
float vert = saturate(1.0 - abs(WorldN.z));
float mottle = coarse.r - 0.5;
float grain = fine.r - 0.5;
// Dark vertical rain streaks where the stretched noise dips, on walls only.
float streak = saturate((0.58 - coarse.r) * 3.2 + (coarse.g - 0.5) * 0.8) * vert;
// Horizontal formwork lift lines on concrete walls, antialiased by screen rate.
float zc = p.z / 122.0;
float lift = abs(frac(zc + 0.5) - 0.5);
float seam = (1.0 - smoothstep(0.0, 0.008 + fwidth(zc) * 1.5, lift)) * vert * concrete;

float amount = saturate(Weather);
float colMod = 1.0 + (mottle * (1.60 * concrete + 0.55 * painted)
                    + grain * (0.75 * concrete + 0.24 * painted)) * amount;
float3 col = Tint.rgb * colMod;
col *= 1.0 - streak * (0.34 * concrete + 0.12 * painted) * amount;
col *= 1.0 - seam * 0.30 * amount;
col *= 1.0 + grain * 0.10 * concrete * amount;

MicroNormal = normalize(float3((fine.gb - 0.5) * (1.05 * concrete + 0.30 * painted) * amount, 1.0));
SurfaceRoughness = saturate(BaseRough
    + (coarse.r - 0.5) * (0.42 * concrete + 0.14 * painted) * amount
    + (fine.r - 0.5) * (0.24 * concrete + 0.08 * painted) * amount
    + streak * 0.08 * amount
    - seam * 0.10 * amount);
return col;
''')
    for e, n in ((tint, "Tint"), (pos, "WorldCm"), (nrm, "WorldN"), (grain, "Grain"),
                 (mode, "Mode"), (weather, "Weather"), (rough, "BaseRough")):
        assert m.connect_material_expressions(e, "", custom, n), n
    for output, prop in (("", u.MaterialProperty.MP_BASE_COLOR),
                         ("MicroNormal", u.MaterialProperty.MP_NORMAL),
                         ("SurfaceRoughness", u.MaterialProperty.MP_ROUGHNESS)):
        assert m.connect_material_property(custom, output, prop), (output, prop)
    assert m.connect_material_property(metallic, "", u.MaterialProperty.MP_METALLIC)
    spec = m.create_material_expression(mat, u.MaterialExpressionConstant, 5, 210)
    spec.set_editor_property("r", .30)
    assert m.connect_material_property(spec, "", u.MaterialProperty.MP_SPECULAR)
    m.recompile_material(mat)
    assert lib.save_loaded_asset(mat, False)
    report.parent.mkdir(parents=True, exist_ok=True)
    report.write_text(json.dumps({"ok": True, "path": path, "texture": texture.get_path_name(), "lookups": 6}))
except Exception:
    report.parent.mkdir(parents=True, exist_ok=True)
    report.write_text(json.dumps({"ok": False, "error": traceback.format_exc()}))
    raise
