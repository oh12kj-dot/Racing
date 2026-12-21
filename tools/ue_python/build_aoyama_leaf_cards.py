"""Import the unmodified Poly Haven atlas and build the runtime leaf-card material."""
from pathlib import Path

import unreal as u


SOURCE = Path(__file__).resolve().parents[2] / "assets" / "foliage"
FOLDER = "/Game/Spike/Materials/Aoyama"
NAME = "M_AoyamaFrondCards"
assets = u.EditorAssetLibrary
editing = u.MaterialEditingLibrary
tools = u.AssetToolsHelpers.get_asset_tools()


def import_texture(name, srgb, compression):
    source = SOURCE / f"{name}.png"
    if not source.is_file():
        raise FileNotFoundError(source)
    task = u.AssetImportTask()
    task.filename = str(source)
    task.destination_path = FOLDER
    task.automated = True
    task.replace_existing = True
    task.save = True
    tools.import_asset_tasks([task])
    texture = assets.load_asset(f"{FOLDER}/{name}")
    assert texture and task.imported_object_paths, source
    texture.set_editor_property("srgb", srgb)
    texture.set_editor_property("compression_settings", compression)
    texture.set_editor_property("address_x", u.TextureAddress.TA_CLAMP)
    texture.set_editor_property("address_y", u.TextureAddress.TA_CLAMP)
    assert assets.save_loaded_asset(texture, False)
    return texture


color = import_texture("T_AoyamaLeafDiffuse", True, u.TextureCompressionSettings.TC_DEFAULT)
mask = import_texture("T_AoyamaLeafOpacity", False, u.TextureCompressionSettings.TC_MASKS)
material = assets.load_asset(f"{FOLDER}/{NAME}") if assets.does_asset_exist(f"{FOLDER}/{NAME}") else (
    tools.create_asset(NAME, FOLDER, u.Material, u.MaterialFactoryNew()))
assert material
editing.delete_all_material_expressions(material)
material.set_editor_property("blend_mode", u.BlendMode.BLEND_MASKED)
material.set_editor_property("two_sided", True)
material.set_editor_property("shading_model", u.MaterialShadingModel.MSM_DEFAULT_LIT)
material.set_editor_property("opacity_mask_clip_value", 0.40)


def sample(texture, kind, y):
    expression = editing.create_material_expression(material, u.MaterialExpressionTextureSample, -500, y)
    expression.set_editor_property("texture", texture)
    expression.set_editor_property("sampler_type", kind)
    return expression


diffuse = sample(color, u.MaterialSamplerType.SAMPLERTYPE_COLOR, -200)
opacity = sample(mask, u.MaterialSamplerType.SAMPLERTYPE_MASKS, 160)
roughness = editing.create_material_expression(material, u.MaterialExpressionConstant, -250, 400)
roughness.set_editor_property("r", 0.97)
leaf_color = editing.create_material_expression(material, u.MaterialExpressionCustom, -220, -180)
leaf_color.set_editor_property("output_type", u.CustomMaterialOutputType.CMOT_FLOAT3)
photo = u.CustomInput()
photo.set_editor_property("input_name", "Photo")
leaf_color.set_editor_property("inputs", [photo])
# Map the photo's tonal detail into VenueLandscape's LeafDark–LeafLight
# linear palette. Clamp bright veins to the same range as solid foliage.
leaf_color.set_editor_property("code", """
float Tone = smoothstep(0.07, 0.32, Photo.g);
return lerp(float3(0.035, 0.072, 0.023), float3(0.063, 0.099, 0.035), Tone);
""")
specular = editing.create_material_expression(material, u.MaterialExpressionConstant, -250, 280)
specular.set_editor_property("r", 0.0)
assert editing.connect_material_expressions(diffuse, "RGB", leaf_color, "Photo")
assert editing.connect_material_property(leaf_color, "", u.MaterialProperty.MP_BASE_COLOR)
assert editing.connect_material_property(specular, "", u.MaterialProperty.MP_SPECULAR)
assert editing.connect_material_property(opacity, "R", u.MaterialProperty.MP_OPACITY_MASK)
assert editing.connect_material_property(roughness, "", u.MaterialProperty.MP_ROUGHNESS)
editing.recompile_material(material)
assert assets.save_loaded_asset(material, False)
u.log("AOYAMA_LEAF_CARD_MATERIAL_SAVED")

