"""Author Road Sport body clear coat and glazing without touching the race trims."""
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
import unreal as u
from build_gt3_daylight import angular

mel = u.MaterialEditingLibrary
lib = u.EditorAssetLibrary
props = u.MaterialProperty
Mat = u.MaterialExpression

def make(name):
    folder = "/Game/Spike/Materials"
    path = folder + "/" + name
    if lib.does_asset_exist(path):
        mat = lib.load_asset(path)
        mel.delete_all_material_expressions(mat)
    else:
        mat = u.AssetToolsHelpers.get_asset_tools().create_asset(
            name, folder, u.Material, u.MaterialFactoryNew())
    return mat, path

def node(mat, kind, x, y, **kw):
    n = mel.create_material_expression(mat, kind, x, y)
    for k, v in kw.items():
        n.set_editor_property(k, v)
    return n

def link(a, b, port, output=""):
    if not mel.connect_material_expressions(a, output, b, port):
        raise RuntimeError(f"cannot connect pin {port}")

def output(a, prop, name=""):
    if not mel.connect_material_property(a, name, prop):
        raise RuntimeError(f"cannot connect property {prop}")

def scalar(m, name, value, y):
    return node(m, u.MaterialExpressionScalarParameter, -780, y,
                parameter_name=name, default_value=value)

def constant(m, value, y):
    return node(m, u.MaterialExpressionConstant, -420, y, r=value)

def color(m, name, value, y):
    return node(m, u.MaterialExpressionVectorParameter, -780, y,
                parameter_name=name, default_value=u.LinearColor(*value, 1.))

def mask(m, src, rgb, y):
    n = node(m, u.MaterialExpressionComponentMask, 190, y,
             r=rgb, g=rgb, b=rgb, a=not rgb)
    link(src, n, "")
    return n

def save(m, path):
    mel.recompile_material(m)
    if not lib.save_loaded_asset(m, only_if_is_dirty=False):
        raise RuntimeError("could not save " + path)
    u.log("ROAD_SURFACE_READY " + path)

def paint():
    m, path = make("M_RoadAutoCoat")
    m.set_editor_property("shading_model", u.MaterialShadingModel.MSM_CLEAR_COAT)
    m.set_editor_property("use_material_attributes", True)
    # Body meshes use safe outward-facing tessellation but seams and arches
    # are visible from both sides when a spectator noses close to them.
    m.set_editor_property("two_sided", True)
    pigment=color(m,"BaseColor",(.24,.24,.24),-380)
    light=angular(u,m, """
// Soft fill from openings / horizon only; no fake clear-coat highlight.
return Pigment * irradiance * .18;
""", {"Pigment":pigment})
    attrs=node(m,u.MaterialExpressionMakeMaterialAttributes,530,80)
    link(pigment,attrs,"BaseColor","RGB")
    link(light,attrs,"EmissiveColor")
    for name,val,pos in [
        ("Metallic",.13,30),("Roughness",.28,140),("Specular",.43,240),
        ("ClearCoat",.82,330),("ClearCoatRoughness",.125,440)
    ]:
        link(scalar(m,name,val,pos),attrs,name)
    output(attrs,props.MP_MATERIAL_ATTRIBUTES)
    save(m,path)

def glass():
    m,path=make("M_RoadLaminatedGlass")
    m.set_editor_property("two_sided",True)
    m.set_editor_property("blend_mode",u.BlendMode.BLEND_TRANSLUCENT)
    m.set_editor_property("shading_model",u.MaterialShadingModel.MSM_DEFAULT_LIT)
    m.set_editor_property("translucency_lighting_mode",
                          u.TranslucencyLightingMode.TLM_SURFACE_PER_PIXEL_LIGHTING)
    tint=color(m,"GlassTint",(.11,.128,.129),30)
    output(tint,props.MP_BASE_COLOR,"RGB")
    output(constant(m,.08,120),props.MP_ROUGHNESS)
    output(constant(m,.5,210),props.MP_SPECULAR)
    cam=node(m,u.MaterialExpressionCameraPositionWS,-1170,-290)
    typ=u.MaterialPositionTransformSource
    local=node(m,u.MaterialExpressionTransformPosition,-960,-290,
               transform_source_type=typ.TRANSFORMPOSSOURCE_WORLD,
               transform_type=typ.TRANSFORMPOSSOURCE_LOCAL)
    link(cam,local,"")
    # Use the camera's actual position in the car instead of winding. The
    # mirrored shells' left/right triangles do not have a common front-face sign.
    light=angular(u,m, """
float3 p = abs(LocalEye - float3(-20.0,0.0,85.0));
float outside = smoothstep(1.0,1.12,max(max(p.x/132.0,p.y/75.0),p.z/61.0));
float f = .04 + .96*edge;
float opacity = lerp(.031,.215,outside) + f*lerp(.056,.31,outside);
float3 radiance = field * f * lerp(.055,.58,outside);
return float4(min(radiance / max(.095,opacity),.64), opacity);
""", {"LocalEye":local},alpha=True)
    output(mask(m,light,True,-235),props.MP_EMISSIVE_COLOR)
    output(mask(m,light,False,-110),props.MP_OPACITY)
    save(m,path)

if __name__ == "__main__":
    paint()
    glass()
