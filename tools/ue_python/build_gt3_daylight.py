"""Daylight response for dynamic race-car surfaces on the two Aoyama grids.

Keep this on specific slots: glass also contains opaque pillars and a roof;
the rims share actors with the centre locks. Never replace the brake-light
control or paint the cabin with a glass shader.
"""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
from collections import Counter, defaultdict
from pathlib import Path
import sys

# Coefficients are in scene-linear units at the project's fixed exposure, not
# measured optical constants. This broad sky/ground return is intentionally
# limited (no analytic sun, trees or fake objects); specular scene detail
# still comes from UE. The same function is used for paint, lamps and glazing.
RETURN = """
float3 n = normalize(Facing);
float3 v = normalize(Eye);
float3 r = reflect(-v,n);
float gaze = abs(dot(n,v));
float edge = pow(1.0-saturate(gaze),5.0);
float sky = saturate(0.5 + 0.5*n.z);
float3 irradiance = lerp(float3(.125,.107,.092),float3(.41,.49,.61),sky*sky);
float3 road = lerp(float3(.046,.040,.037),float3(.128,.106,.091),saturate(1.+r.z));
float3 dome = lerp(float3(.92,1.02,1.10),float3(.22,.405,.72),sqrt(saturate(r.z)));
float softness = .025 + min(.12,fwidth(r.z)*.6);
float3 field = lerp(road,dome,smoothstep(-softness,.09+softness,r.z));
"""


def angular(u, mat, code, inputs=None, alpha=False):
    mel = u.MaterialEditingLibrary
    terms = {"Facing": mel.create_material_expression(mat, u.MaterialExpressionPixelNormalWS, -930, -560),
             "Eye": mel.create_material_expression(mat, u.MaterialExpressionCameraVectorWS, -930, -415)}
    terms.update(inputs or {})
    raw = mel.create_material_expression(mat, u.MaterialExpressionCustom, -355, -560)
    pins = []
    for key in terms:
        item = u.CustomInput()
        item.set_editor_property("input_name", key)
        pins.append(item)
    raw.set_editor_property("inputs", pins)
    out = u.CustomMaterialOutputType
    raw.set_editor_property("output_type", out.CMOT_FLOAT4 if alpha else out.CMOT_FLOAT3)
    raw.set_editor_property("code", RETURN + code)
    for key, node in terms.items():
        assert mel.connect_material_expressions(node, "", raw, key), key
    return raw


# Exterior glazing. Dry: a slightly deeper tint and a stronger sky return than the first
# pass (a raked screen reflects roughly 8-12 % toward the horizon, not 5 %). Wet: beaded
# water in the car frame (windscreen plane = y,z), a faint film haze, and drops that melt
# into an average sheen once they are smaller than a pixel. Coefficients are scene-linear
# at the fixed exposure, not measured optics.
GLASS_CODE = """
struct Drops
{
    float Hash(float2 p) { return frac(sin(dot(p,float2(127.1,311.7)))*43758.5453); }
    float2 Hash2(float2 p) { return float2(Hash(p),Hash(p+17.3)); }
    // x: bead coverage, y: specular spot, in a jittered grid cell.
    float2 Layer(float2 uv, float cell, float seed, float density)
    {
        float2 g=uv/cell;
        float2 id=floor(g);
        float2 f=frac(g);
        float on=step(1.-density,Hash(id*1.37+seed+5.));
        float2 c=.25+.5*Hash2(id+seed*3.1);
        float r=.12+.15*Hash(id+seed+9.);
        float2 d=(f-c)/r;
        float cover=on*(1.-smoothstep(.55,1.,dot(d,d)));
        float2 h=(f-c-float2(-.35,.35)*r)/(r*.33);
        float spot=on*cover*(1.-smoothstep(.25,1.,dot(h,h)));
        return float2(cover,spot);
    }
};
float outside = step(0., Side);
float wet = Wet*outside;
float f = .04 + .96*edge;
float2 uv = float2(Local.y, Local.z*1.22);
float foot = max(fwidth(uv.x), fwidth(uv.y));
float cover = 0.;
float spot = 0.;
// Dry exteriors (the common case) skip the drop lattice entirely.
[branch] if (wet > .001)
{
    Drops D;
    float2 fine = D.Layer(uv, 1.9, 1.3, .55);
    float2 big = D.Layer(uv+7.1, 6.2, 4.7, .42);
    float fineVis = 1.-smoothstep(.20,.55,foot/1.9);
    float bigVis = 1.-smoothstep(.20,.55,foot/6.2);
    // The wipers keep the middle of the screen clearer than its edges.
    float keep = lerp(.45,1.,smoothstep(.15,.7,abs(Local.y)/58.));
    cover = saturate(lerp(.045,fine.x,fineVis)+lerp(.09,big.x,bigVis))*keep;
    spot = (lerp(0.,fine.y,fineVis)*.7+lerp(0.,big.y,bigVis))*keep;
}
float alpha = lerp(.095,.34,outside) + f*lerp(.055,.41,outside) + wet*(.045+.40*cover);
float3 coat = field*f*lerp(.10,1.70,outside)*(1.+.8*wet)
            + wet*(cover*field*.42 + spot*float3(.95,.98,1.)*.75);
return float4(min(coat/max(.1,alpha),.9),alpha);
"""


def sidewall(u, mat, base):
    """Mount the moulding and inspection marks around the spinning hub.

    The wheel nodes share a car-space origin, not an axle-local origin.
    Transform both pixel and primitive centre, not global distance to origin.
    """
    mel = u.MaterialEditingLibrary
    loc = u.MaterialPositionTransformSource

    def local(kind, y):
        node = mel.create_material_expression(mat,kind,-1500,y)
        xform = mel.create_material_expression(mat,u.MaterialExpressionTransformPosition,-1250,y)
        xform.set_editor_property("transform_source_type",loc.TRANSFORMPOSSOURCE_WORLD)
        xform.set_editor_property("transform_type",loc.TRANSFORMPOSSOURCE_LOCAL)
        assert mel.connect_material_expressions(node,"",xform,"")
        return xform

    tyre = mel.create_material_expression(mat,u.MaterialExpressionCustom,-670,80)
    nodes = {"Surface":local(u.MaterialExpressionWorldPosition,60),
             "Hub":local(u.MaterialExpressionObjectPositionWS,190),
             "Rubber":base}
    pins = []
    for k in nodes:
        pin = u.CustomInput()
        pin.set_editor_property("input_name", k)
        pins.append(pin)
    tyre.set_editor_property("inputs", pins)
    tyre.set_editor_property("output_type",u.CustomMaterialOutputType.CMOT_FLOAT3)
    tyre.set_editor_property("code", """
float3 rel=Surface-Hub;
float radius=length(rel.xz);
float aa=clamp(.65*fwidth(radius),.05,1.6);
float face=smoothstep(10.5,13.25,abs(rel.y));
float relief=1.-smoothstep(.15-aa,.15+aa,min(abs(radius-25.7),abs(radius-31.95)));
float bevel=1.-smoothstep(.16-aa,.16+aa,min(abs(radius-26.05),abs(radius-32.3)));
// Moulded bead and shoulder are present on both wet and dry compounds.
float3 rubber=Rubber*(1.+face*(relief*.35-bevel*.24));
float fade=face*(1.-smoothstep(.54,1.41,aa));
// A pair of shallow sidewall arcs and a slanted three-bar inspection stamp.
// Neither a texture locked to the road nor an invented real-world sponsor.
float arc=1.-smoothstep(.32-aa,.32+aa,abs(radius-30.65));
float2 axis=float2(.8660254,.5);
float along=dot(axis,rel.xz);
arc*=1.-smoothstep(12.-aa,12.+aa,abs(along));
float x=abs(along)+(radius-28.65)*.34;
float d=min(abs(x-1.2),min(abs(x-3.6),abs(x-6.0)));
float bars=1.-smoothstep(-aa,aa,max(d-.72,abs(radius-28.65)-1.13));
float tag=1.-smoothstep(.64-aa,.64+aa,length(rel.xz-float2(28.55,0.)));
rubber=lerp(rubber,float3(.31,.323,.301),fade*max(.42*arc,.71*bars));
return lerp(rubber,float3(.56,.253,.026),tag*fade);
""")
    for k,node in nodes.items():
        assert mel.connect_material_expressions(node,"",tyre,k), k
    return tyre


def make_finish(u, name, base, metal, rough, reflectance, bounce, glass=False):
    mel, lib, prop = u.MaterialEditingLibrary, u.EditorAssetLibrary, u.MaterialProperty
    folder = "/Game/Spike/CarEffects"
    path = f"{folder}/{name}"
    if lib.does_asset_exist(path):
        mat = lib.load_asset(path)
        mel.delete_all_material_expressions(mat)
    else:
        mat = u.AssetToolsHelpers.get_asset_tools().create_asset(
            name, folder, u.Material, u.MaterialFactoryNew())
    mat.set_editor_property("two_sided", True)
    mat.set_editor_property("shading_model", u.MaterialShadingModel.MSM_DEFAULT_LIT)
    if glass:
        mat.set_editor_property("blend_mode", u.BlendMode.BLEND_TRANSLUCENT)
        mat.set_editor_property("translucency_lighting_mode",
                                u.TranslucencyLightingMode.TLM_SURFACE_PER_PIXEL_LIGHTING)
    color = mel.create_material_expression(mat, u.MaterialExpressionConstant3Vector, -930, -190)
    color.set_editor_property("constant", u.LinearColor(*base, 1.0))
    if name == "M_GT3DaySlick":
        color = sidewall(u,mat,color)
    assert mel.connect_material_property(color, "", prop.MP_BASE_COLOR)
    for idx, (val, channel) in enumerate(((metal, prop.MP_METALLIC),
                                          (rough, prop.MP_ROUGHNESS),
                                          (.42, prop.MP_SPECULAR))):
        node = mel.create_material_expression(mat, u.MaterialExpressionConstant, -320, 122*idx)
        node.set_editor_property("r", val)
        assert mel.connect_material_property(node, "", channel)
    if glass:
        # Surface shading is forward-lit. Do not darken the passenger view
        # to simulate exterior tint. The interior side sees the transmitted
        # world, not a second full-strength sky lobe, and the rain mask is
        # still fitted to this original CPU-readable mesh.
        face = mel.create_material_expression(mat, u.MaterialExpressionTwoSidedSign, -930, -300)
        # RainWet is 0 in the dry and 1 for a wet race (set per car by the engine). The
        # exterior face then carries beaded water; the interior side is unchanged.
        rain = mel.create_material_expression(mat, u.MaterialExpressionScalarParameter, -930, -700)
        rain.set_editor_property("parameter_name", "RainWet")
        rain.set_editor_property("default_value", 0.0)
        world = mel.create_material_expression(mat, u.MaterialExpressionWorldPosition, -1250, -800)
        local = mel.create_material_expression(mat, u.MaterialExpressionTransformPosition, -1050, -800)
        space = u.MaterialPositionTransformSource
        local.set_editor_property("transform_source_type", space.TRANSFORMPOSSOURCE_WORLD)
        local.set_editor_property("transform_type", space.TRANSFORMPOSSOURCE_LOCAL)
        assert mel.connect_material_expressions(world, "", local, "")
        rgba = angular(u, mat, GLASS_CODE, {"Side": face, "Wet": rain, "Local": local}, alpha=True)
        for rgb, channel, y in ((True, prop.MP_EMISSIVE_COLOR, -420), (False, prop.MP_OPACITY, -250)):
            mask = mel.create_material_expression(mat, u.MaterialExpressionComponentMask, -60, y)
            for key in ("r","g","b","a"):
                mask.set_editor_property(key, rgb if key != "a" else not rgb)
            assert mel.connect_material_expressions(rgba, "", mask, "")
            assert mel.connect_material_property(mask, "", channel)
    else:
        # Preserve the imported wheel detail at distance. Commandlet map
        # assignments do not auto-persist material usage for Nanite.
        mel.set_base_material_usage(mat, u.MaterialUsage.MATUSAGE_NANITE, True)
        # A cast magnesium spoke reflects its surroundings even if there
        # is no direct sunlight. A slick has a much broader, weaker lobe.
        reflection = angular(u, mat, f"""
float3 diffuse = Pigment * irradiance * {bounce:.3f};
float3 coarsened = lerp(field,irradiance,{rough:.3f});
return diffuse + coarsened * ({reflectance:.4f}*(.73+1.32*edge));
""", {"Pigment":color})
        assert mel.connect_material_property(reflection, "", prop.MP_EMISSIVE_COLOR)
    mel.recompile_material(mat)
    assert lib.save_loaded_asset(mat, only_if_is_dirty=False), name
    return mat


def finish_slot(part, slot, model=""):
    if model=="gt_grid_ridge" and slot in ("M_GT3Louver","M_GT3CoolerFins"):
        # The real car's ducts are black inside; bright blades read as paper.
        return "Return"
    if part == "glass" and slot == "M_Glass":
        return "Poly"
    if part.startswith("wheel_"):
        return {"M_WheelRim":"Spoke", "M_WheelLock":"Nut"}.get(slot)
    if part.startswith("tyre_") and slot=="M_Tyre":
        return "Slick"
    if part.startswith("brake_disc_") and slot=="M_BrakeDisc":
        return "Rotor"
    if part == "grille_vanes" and slot=="M_GridVane":
        return "Vane"
    if part.endswith("_louvers") and slot=="M_GT3Louver":
        return "Vane"
    if part.endswith("_walls") and slot=="M_GT3DuctReturn":
        return "Return"
    if part in ("rear_valence","rear_valence_back") and slot=="M_RearChannel":
        return "Return"
    if part.endswith("_fins") and slot=="M_GT3CoolerFins":
        return "Vane"
    return None


def assign(u, manifest):
    finishes = {
        "Poly": ((.016,.024,.035),0.,.096,0.,0.,True),
        "Spoke": ((.082,.089,.10),.76,.365,.051,.47),
        "Nut": ((.41,.393,.355),.84,.32,.144,.44),
        "Slick": ((.022,.023,.025),0.,.815,.005,.93),
        "Rotor": ((.156,.153,.149),.67,.52,.044,.53),
        "Vane": ((.098,.101,.109),.59,.41,.024,.55),
        "Return": ((.019,.023,.029),.04,.48,.012,.95),
    }
    built = {key:make_finish(u, "M_GT3Day" + key,*vals) for key,vals in finishes.items()}
    level = u.get_editor_subsystem(u.LevelEditorSubsystem)
    editor = u.get_editor_subsystem(u.EditorActorSubsystem)
    for mp in (manifest["play_map"], manifest["base_map"]):
        assert level.load_level(mp)
        counts = defaultdict(Counter)
        for a in editor.get_all_level_actors():
            if not isinstance(a,u.StaticMeshActor):
                continue
            tag = next((str(t) for t in a.tags if str(t).startswith("SimCar_")),None)
            if tag is None:
                continue
            cmp = a.static_mesh_component
            mesh = cmp.static_mesh
            model = next((p for p in mesh.get_path_name().split("/") if p.startswith("gt_grid_")),"")
            for j,slot in enumerate(mesh.static_materials):
                kind = finish_slot(mesh.get_name(),str(slot.material_slot_name),model)
                if kind:
                    # Only the canopy is translucent. Keep the opaque wheels
                    # and intake meshes on their native rendering path.
                    cmp.set_editor_property("disallow_nanite",kind=="Poly")
                    cmp.set_material(j,built[kind])
                    assert cmp.get_material(j)==built[kind], (tag,kind)
                    counts[tag][kind] += 1
        assert len(counts)==manifest["grid_count"], (mp,counts)
        for tag,cnt in counts.items():
            for kind,qty in (("Poly",1),("Spoke",4),("Slick",4),("Nut",4),("Rotor",4)):
                assert cnt[kind]==qty,(mp,tag,cnt)
            assert cnt["Vane"]>0 and cnt["Return"]>=2,(mp,tag,cnt)
        assert level.save_current_level(),mp
        u.log(f"GT3_DAYLIGHT {mp}: {dict(sum(counts.values(),Counter()))}")


if __name__=="__main__":
    import unreal
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"ue_build"))
    from distribution import load_manifest
    assign(unreal, load_manifest())
