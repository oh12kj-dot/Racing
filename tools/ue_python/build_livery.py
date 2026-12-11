"""Build the paint material for projection of race markings in mesh-local space."""
from pathlib import Path

LIVERY_MATERIAL = "/Game/Spike/Materials/M_RaceNumber"

# Rows of a seven-pixel motorsport numeral. The shader decodes one 5-bit row
# per pixel so all 24 cars can share one material and one scalar parameter.
DIGITS = (
    ("01110", "11011", "11011", "11011", "11011", "11011", "01110"),
    ("00110", "01110", "00110", "00110", "00110", "00110", "01111"),
    ("01110", "11011", "00011", "00110", "01100", "11000", "11111"),
    ("11110", "00011", "00011", "01110", "00011", "00011", "11110"),
    ("00111", "01111", "11011", "11011", "11111", "00011", "00011"),
    ("11111", "11000", "11000", "11110", "00011", "11011", "01110"),
    ("01110", "11000", "11000", "11110", "11011", "11011", "01110"),
    ("11111", "00011", "00011", "00110", "00110", "01100", "01100"),
    ("01110", "11011", "11011", "01110", "11011", "11011", "01110"),
    ("01110", "11011", "11011", "01111", "00011", "00011", "01110"),
)
CLASS = (
    ("01111", "11000", "11000", "11011", "11011", "11011", "01110"),  # G
    ("11111", "00100", "00100", "00100", "00100", "00100", "00100"),  # T
    DIGITS[3],
)


def build_livery_material(unreal):
    library = unreal.EditorAssetLibrary
    editing = unreal.MaterialEditingLibrary
    material = library.load_asset(LIVERY_MATERIAL) if library.does_asset_exist(LIVERY_MATERIAL) else (
        unreal.AssetToolsHelpers.get_asset_tools().create_asset(
            "M_RaceNumber", "/Game/Spike/Materials", unreal.Material, unreal.MaterialFactoryNew()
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

    row_bits = ", ".join(str(int(row, 2)) for glyph in DIGITS + CLASS for row in glyph)
    shader = Path(__file__).with_name("race_number.hlsl").read_text(encoding="utf-8")
    space = unreal.MaterialPositionTransformSource
    world = expression(unreal.MaterialExpressionWorldPosition, -780, -320)
    local = expression(unreal.MaterialExpressionTransformPosition, -600, -320,
                       transform_source_type=space.TRANSFORMPOSSOURCE_WORLD,
                       transform_type=space.TRANSFORMPOSSOURCE_LOCAL)
    if not editing.connect_material_expressions(world, "", local, ""):
        raise RuntimeError("could not transform race paint to mesh-local space")
    inputs = {
        "P": local,
        "Paint": vector("BaseColorFactor", (0.3, 0.3, 0.3, 1.0), -180),
        "Trim": vector("LiveryTrim", (0.8, 0.1, 0.05, 1.0), -40),
        "CarNumber": scalar("LiveryNumber", 1, 110),
    }
    custom_inputs = []
    for name in inputs:
        custom_input = unreal.CustomInput()
        custom_input.set_editor_property("input_name", name)
        custom_inputs.append(custom_input)
    graph = expression(unreal.MaterialExpressionCustom, -30, 0,
                       code=shader.replace("GLYPH_ROWS", row_bits),
                       output_type=unreal.CustomMaterialOutputType.CMOT_FLOAT3,
                       inputs=custom_inputs)
    for name, node in inputs.items():
        if not editing.connect_material_expressions(node, "", graph, name):
            raise RuntimeError(f"could not connect race paint input {name}")
    # The engine sets the four legacy scalar parameters per car. Remap the
    # effective values here rather than relying on defaults the runtime overrides.
    def remap(name, default, y, code):
        item = unreal.CustomInput()
        item.set_editor_property("input_name", "Raw")
        result = expression(unreal.MaterialExpressionCustom, 100, y, code=code,
                            output_type=unreal.CustomMaterialOutputType.CMOT_FLOAT1,
                            inputs=[item])
        if not editing.connect_material_expressions(scalar(name, default, y), "", result, "Raw"):
            raise RuntimeError(f"could not connect painted finish input {name}")
        return result

    attributes = expression(unreal.MaterialExpressionMakeMaterialAttributes, 390, 100)
    for node, target in (
        (graph, "BaseColor"),
        (remap("MetallicFactor", .30, 300, "return clamp(.055 + .35*Raw, .055, .24);"), "Metallic"),
        (remap("RoughnessFactor", .29, 450, "return clamp(.77*Raw + .045, .19, .38);"), "Roughness"),
        (remap("ClearCoatFactor", .45, 600, "return saturate(.27 + .92*Raw);"), "ClearCoat"),
        (scalar("PaintSpecular", .38, 680), "Specular"),
        (scalar("ClearCoatRoughnessFactor", 0.0, 750), "ClearCoatRoughness"),
    ):
        if not editing.connect_material_expressions(node, "", attributes, target):
            names = editing.get_material_expression_input_names(attributes)
            raise RuntimeError(f"could not connect race paint output {target}; pins: {names}")
    if not editing.connect_material_property(attributes, "", unreal.MaterialProperty.MP_MATERIAL_ATTRIBUTES):
        raise RuntimeError("could not connect race paint material attributes")
    editing.recompile_material(material)
    if not library.save_asset(LIVERY_MATERIAL):
        raise RuntimeError(f"could not save {LIVERY_MATERIAL}")
    return {"asset": LIVERY_MATERIAL}
