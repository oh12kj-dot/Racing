"""Shared bare aero laminate, not cockpit trim, lamp shrouds or painted GRP."""
CARBON_SLOTS = {
    "rear_wing": "M_Carbon",
    "rear_wing_stays": "M_Carbon",
    "rear_wing_endplate_l": "M_Carbon",
    "rear_wing_endplate_r": "M_Carbon",
    "front_splitter": "M_Carbon",
    "front_canards": "M_Carbon",
    "rocker_blades": "M_Carbon",
    "rear_diffuser": "M_RearChannel",
    "rear_diffuser_fins": "M_RearCarbonSill",
}

# The exported aero parts have no consistent texel density. Project in
# local centimetres along the dominant surface plane, not in world space.
# Resolve the two-over/two-under pattern only when a pixel can resolve a
# tow. Full-distance pixels receive the average, not a sparkling checker.
LAMINATE = """
float3 dx=ddx(P), dy=ddy(P);
float3 n=abs(cross(dx,dy));
float3 s=n.z>=max(n.x,n.y) ? float3(1,0,0) : (n.y>=n.x ? float3(1,0,0) : float3(0,1,0));
float3 t=n.z>=max(n.x,n.y) ? float3(0,1,0) : float3(0,0,1);
float3 u=(s+t)*1.68359, v=(s-t)*1.68359;
float2 p=float2(dot(P,u),dot(P,v));
float2 du=float2(dot(dx,u),dot(dx,v)), dv=float2(dot(dy,u),dot(dy,v));
float cover=1.0-smoothstep(.13,.45,max(length(du),length(dv)));
float over=sin((p.x-p.y)*1.5707963);
float2 tow=cos(p*6.2831853);
float fibre=lerp(tow.x,tow.y,.5+.48*over);
float bias=cover*(.60*fibre+.40*over);
return float4(float3(.021,.024,.028)*(1.+.22*bias),.365+.062*bias);
"""


def build_composite(u):
    folder, name = "/Game/Spike/CarEffects", "M_GT3WovenCarbon"
    lib, mel = u.EditorAssetLibrary, u.MaterialEditingLibrary
    path = folder + "/" + name
    if lib.does_asset_exist(path):
        mat = lib.load_asset(path)
        mel.delete_all_material_expressions(mat)
    else:
        mat = u.AssetToolsHelpers.get_asset_tools().create_asset(
            name, folder, u.Material, u.MaterialFactoryNew())
    mat.set_editor_property("two_sided", True)
    mat.set_editor_property("shading_model", u.MaterialShadingModel.MSM_DEFAULT_LIT)

    def expr(kind, x, y, **props):
        result = mel.create_material_expression(mat, kind, x, y)
        for key, value in props.items():
            result.set_editor_property(key, value)
        return result

    space = u.MaterialPositionTransformSource
    world = expr(u.MaterialExpressionWorldPosition, -980, -230)
    local = expr(u.MaterialExpressionTransformPosition, -760, -230,
                 transform_source_type=space.TRANSFORMPOSSOURCE_WORLD,
                 transform_type=space.TRANSFORMPOSSOURCE_LOCAL)
    assert mel.connect_material_expressions(world, "", local, "")
    item = u.CustomInput()
    item.set_editor_property("input_name", "P")
    weave = expr(u.MaterialExpressionCustom, -540, -230, code=LAMINATE,
                 output_type=u.CustomMaterialOutputType.CMOT_FLOAT4, inputs=[item])
    assert mel.connect_material_expressions(local, "", weave, "P")
    prop = u.MaterialProperty
    for rgb, output, y in ((True, prop.MP_BASE_COLOR, -280), (False, prop.MP_ROUGHNESS, -160)):
        mask = expr(u.MaterialExpressionComponentMask, -300, y, r=rgb, g=rgb, b=rgb, a=not rgb)
        assert mel.connect_material_expressions(weave, "", mask, "")
        assert mel.connect_material_property(mask, "", output)
    for val, output, y in ((.0, prop.MP_METALLIC, -40), (.39, prop.MP_SPECULAR, 75)):
        assert mel.connect_material_property(expr(u.MaterialExpressionConstant, -300, y, r=val), "", output)
    # The same broad sky as the adjacent clear coat, but softened by
    # the rough resin; avoid a black cutout through the shaded wing stays.
    from build_gt3_daylight import angular
    coat = angular(u,mat, """
return irradiance*.019 + lerp(field,irradiance,.39)*(.013+.032*edge);
""")
    assert mel.connect_material_property(coat, "", prop.MP_EMISSIVE_COLOR)
    mel.set_base_material_usage(mat, u.MaterialUsage.MATUSAGE_NANITE, True)
    mel.recompile_material(mat)
    assert lib.save_loaded_asset(mat, only_if_is_dirty=False), path
    return mat
