"""Author Road Sport body clear coat and glazing without touching the race trims."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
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
    field_gain=scalar(m,"CoatSkyReturn",1.,-610)
    light=angular(u,m, """
// The cooked daylight path has no per-vehicle environment probe. Account
// only for broad skylight reflected in the clear film, not a second sun.
// Reserve more of the energy for specular return at grazing angles,
// especially on dark paint where a coloured fill loses the panel shape.
// No painted stripe, cubemap of another venue or noise in screen space.
float3 body = Pigment * irradiance * (.164-.062*edge);
float weight = saturate(.021 + .195*edge);
return body + field * weight * clamp(FieldGain,0.,1.35);
""", {"Pigment":pigment,"FieldGain":field_gain})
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
    privacy=scalar(m,"SideGlassOpacity",.407,315)
    light=angular(u,m, """
float3 p = abs(LocalEye - float3(-20.0,0.0,85.0));
float outside = smoothstep(1.0,1.12,max(max(p.x/132.0,p.y/75.0),p.z/61.0));
float f = .04 + .96*edge;
// The rake distinguishes the clear windscreen and hatch from the
// more upright door panes. All optics use their own covers, not this tint.
// Preserve both the driver's and passenger's original inside transmission.
float upright = 1.-smoothstep(.34,.66,abs(n.z));
float tint = lerp(.293,clamp(SideOpacity,.29,.52),upright);
float opacity = lerp(.031,tint,outside) + f*lerp(.056,.32,outside);
float3 radiance = field * f * lerp(.055,.66,outside);
return float4(min(radiance / max(.095,opacity),.64), opacity);
""", {"LocalEye":local,"SideOpacity":privacy},alpha=True)
    output(mask(m,light,True,-235),props.MP_EMISSIVE_COLOR)
    output(mask(m,light,False,-110),props.MP_OPACITY)
    save(m,path)

if __name__ == "__main__":
    paint()
    glass()
