"""Bake the material of the spectators' information screens: a dark panel lit by the picture drawn at run time."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import unreal as u

m=u.MaterialEditingLibrary
lib=u.EditorAssetLibrary
name,folder="M_VenueScreen","/Game/Spike/Materials"
path=f"{folder}/{name}"
mat=lib.load_asset(path) if lib.does_asset_exist(path) else u.AssetToolsHelpers.get_asset_tools().create_asset(
    name,folder,u.Material,u.MaterialFactoryNew())
assert mat
m.delete_all_material_expressions(mat)
picture=m.create_material_expression(mat,u.MaterialExpressionTextureSampleParameter2D,-600,0)
picture.set_editor_property("parameter_name","Picture")
picture.set_editor_property("texture",lib.load_asset("/Engine/EngineResources/Black"))
picture.set_editor_property("sampler_type",u.MaterialSamplerType.SAMPLERTYPE_COLOR)
bright=m.create_material_expression(mat,u.MaterialExpressionScalarParameter,-600,260)
bright.set_editor_property("parameter_name","Brightness")
bright.set_editor_property("default_value",1.)
light=m.create_material_expression(mat,u.MaterialExpressionMultiply,-300,60)
assert m.connect_material_expressions(picture,"RGB",light,"A")
assert m.connect_material_expressions(bright,"",light,"B")
assert m.connect_material_property(light,"",u.MaterialProperty.MP_EMISSIVE_COLOR)
for i,(prop,value) in enumerate(((u.MaterialProperty.MP_BASE_COLOR,.012),(u.MaterialProperty.MP_ROUGHNESS,.55),
                                 (u.MaterialProperty.MP_SPECULAR,.3),(u.MaterialProperty.MP_METALLIC,0.))):
    n=m.create_material_expression(mat,u.MaterialExpressionConstant,-300,220+i*80)
    n.set_editor_property("r",value)
    assert m.connect_material_property(n,"",prop)
m.recompile_material(mat)
assert lib.save_loaded_asset(mat,False)
u.log("VENUE_SCREEN_MATERIAL_SAVED")
