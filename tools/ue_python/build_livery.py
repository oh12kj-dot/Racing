"""Build the paint material for projection of race markings in mesh-local space."""
from pathlib import Path

LIVERY_MATERIAL = "/Game/Spike/Materials/M_RaceNumber"

def build_livery_material(unreal, asset_path=LIVERY_MATERIAL):
    library = unreal.EditorAssetLibrary
    editing = unreal.MaterialEditingLibrary
    folder, name = asset_path.rsplit("/", 1)
    material = library.load_asset(asset_path) if library.does_asset_exist(asset_path) else (
        unreal.AssetToolsHelpers.get_asset_tools().create_asset(
            name, folder, unreal.Material, unreal.MaterialFactoryNew()
        )
    )
    editing.delete_all_material_expressions(material)
    material.set_editor_property("two_sided", True)
    material.set_editor_property("shading_model", unreal.MaterialShadingModel.MSM_CLEAR_COAT)
    material.set_editor_property("use_material_attributes", True)

    def expression(kind, x, y, **properties):
        expr = editing.create_material_expression(material, kind, x, y)
        for name, value in properties.items():
            expr.set_editor_property(name, value)
        return expr

    def scalar(name, value, y):
        return expression(unreal.MaterialExpressionScalarParameter, -420, y,
                          parameter_name=name, default_value=value)

    def vector(name, value, y):
        return expression(unreal.MaterialExpressionVectorParameter, -420, y,
                          parameter_name=name, default_value=unreal.LinearColor(*value))

    shader = Path(__file__).with_name("race_number.hlsl").read_text(encoding="utf-8")
    space = unreal.MaterialPositionTransformSource
    world = expression(unreal.MaterialExpressionWorldPosition, -780, -320)
    local = expression(unreal.MaterialExpressionTransformPosition, -600, -320,
                       transform_source_type=space.TRANSFORMPOSSOURCE_WORLD,
                       transform_type=space.TRANSFORMPOSSOURCE_LOCAL)
    if not editing.connect_material_expressions(world, "", local, ""):
        raise RuntimeError("could not transform race paint to mesh-local space")
    # Surface normal in the mesh frame (Z up): picks the up-facing bonnet and rear deck.
    pixel_normal = expression(unreal.MaterialExpressionPixelNormalWS, -780, -200)
    local_normal = expression(unreal.MaterialExpressionTransform, -600, -200,
                              transform_source_type=unreal.MaterialVectorCoordTransformSource.TRANSFORMSOURCE_WORLD,
                              transform_type=unreal.MaterialVectorCoordTransform.TRANSFORM_LOCAL)
    if not editing.connect_material_expressions(pixel_normal, "", local_normal, ""):
        raise RuntimeError("could not transform the race paint normal to mesh-local space")
    inputs = {
        "P": local,
        "NLocal": local_normal,
        "Paint": vector("BaseColorFactor", (0.3, 0.3, 0.3, 1.0), -180),
        "Trim": vector("LiveryTrim", (0.8, 0.1, 0.05, 1.0), -40),
        "CarNumber": scalar("LiveryNumber", 1, 110),
        # Roof number frame (x centre, crown height, plate length), cm; Shell is 1 on the
        # cabin shell (roof and pillars), which carries the roof number but no flank stripes.
        "Roof": vector("LiveryRoof", (-40.0, 117.0, 64.0, 0.0), 240),
        "Shell": scalar("LiveryShell", 0.0, 330),
    }
    custom_inputs = []
    for name in inputs:
        custom_input = unreal.CustomInput()
        custom_input.set_editor_property("input_name", name)
        custom_inputs.append(custom_input)
    graph = expression(unreal.MaterialExpressionCustom, -30, 0,
                       code=shader,
                       output_type=unreal.CustomMaterialOutputType.CMOT_FLOAT4,
                       inputs=custom_inputs)
    for name, node in inputs.items():
        if not editing.connect_material_expressions(node, "", graph, name):
            raise RuntimeError(f"could not connect race paint input {name}")
    # The engine sets the four legacy scalar parameters per car. Remap the
    # effective values here rather than relying on defaults the runtime overrides.
    # 0 in the dry, 1 on a wet-race car (the engine sets it per car). Wet paint is a thin
    # film: darker pigment, lower roughness, deeper clear coat and a stronger sky return.
    wet = scalar("RainWet", 0.0, 840)

    def remap(name, default, y, code):
        item = unreal.CustomInput()
        item.set_editor_property("input_name", "Raw")
        wet_item = unreal.CustomInput()
        wet_item.set_editor_property("input_name", "Wet")
        result = expression(unreal.MaterialExpressionCustom, 100, y, code=code,
                            output_type=unreal.CustomMaterialOutputType.CMOT_FLOAT1,
                            inputs=[item, wet_item])
        if not editing.connect_material_expressions(scalar(name, default, y), "", result, "Raw"):
            raise RuntimeError(f"could not connect painted finish input {name}")
        if not editing.connect_material_expressions(wet, "", result, "Wet"):
            raise RuntimeError(f"could not connect wetness to {name}")
        return result

    # The print is a thin matte film over painted metal, not pigment
    # underneath the clear. The same mask, including rounded corners
    # and antialiasing, drives all three optical properties.
    color = expression(unreal.MaterialExpressionComponentMask, 250, -140,
                       r=True, g=True, b=True, a=False)
    coverage = expression(unreal.MaterialExpressionComponentMask, 250, 0,
                          r=False, g=False, b=False, a=True)
    for channel in (color, coverage):
        assert editing.connect_material_expressions(graph, "", channel, "")

    def film(node, value, y):
        target = expression(unreal.MaterialExpressionLinearInterpolate, 400, y, const_b=value)
        assert editing.connect_material_expressions(node, "", target, "A")
        assert editing.connect_material_expressions(coverage, "", target, "Alpha")
        return target

    from build_gt3_daylight import angular
    # Broad daylight return only. Real-time shading still supplies scene
    # detail, the sun highlight and shadows. Let the printed number retain
    # diffuse return in shade, but almost no clear-coat reflection.
    indirect = angular(unreal, material, """
float3 diffuse = Pigment*irradiance*.88*(1.-.14*Wet);
float3 reflected = field*(.032+.104*edge)*(1.+1.1*Wet);
return diffuse + reflected*lerp(1.,.16,Print);
""", {"Pigment":color, "Print":coverage, "Wet":wet})
    # Wet pigment looks deeper: the film darkens the diffuse colour a little.
    base_item = unreal.CustomInput()
    base_item.set_editor_property("input_name", "C")
    wet_base = unreal.CustomInput()
    wet_base.set_editor_property("input_name", "Wet")
    darkened = expression(unreal.MaterialExpressionCustom, 400, -200,
                          code="return C*(1.-.14*Wet);",
                          output_type=unreal.CustomMaterialOutputType.CMOT_FLOAT3,
                          inputs=[base_item, wet_base])
    assert editing.connect_material_expressions(color, "", darkened, "C")
    assert editing.connect_material_expressions(wet, "", darkened, "Wet")
    attributes = expression(unreal.MaterialExpressionMakeMaterialAttributes, 640, 100)
    for node, target in (
        (darkened, "BaseColor"),
        (indirect, "EmissiveColor"),
        (film(remap("MetallicFactor", .30, 300, "return clamp(.055 + .35*Raw, .055, .24);"), 0.012, 300), "Metallic"),
        (film(remap("RoughnessFactor", .29, 450, "return clamp(.77*Raw + .045, .19, .38)*(1.-.45*Wet);"), 0.435, 450), "Roughness"),
        (film(remap("ClearCoatFactor", .45, 600, "return lerp(saturate(.27 + .92*Raw),1.,.55*Wet);"), 0.075, 600), "ClearCoat"),
        (scalar("PaintSpecular", .38, 680), "Specular"),
        (remap("ClearCoatRoughnessFactor", .09, 750, "return clamp(Raw, .085, .23)*(1.-.5*Wet);"), "ClearCoatRoughness"),
    ):
        if not editing.connect_material_expressions(node, "", attributes, target):
            names = editing.get_material_expression_input_names(attributes)
            raise RuntimeError(f"could not connect race paint output {target}; pins: {names}")
    if not editing.connect_material_property(attributes, "", unreal.MaterialProperty.MP_MATERIAL_ATTRIBUTES):
        raise RuntimeError("could not connect race paint material attributes")
    editing.recompile_material(material)
    if not library.save_asset(asset_path):
        raise RuntimeError(f"could not save {asset_path}")
    return {"asset": asset_path}
