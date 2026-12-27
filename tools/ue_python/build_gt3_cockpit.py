"""Author the vertex-painted cockpit material (editor-only)."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import unreal as u
m=u.MaterialEditingLibrary
folder='/Game/Spike/Cockpit'
name='M_GT3Cockpit'
path=f'{folder}/{name}'
if u.EditorAssetLibrary.does_asset_exist(path):
    mat=u.EditorAssetLibrary.load_asset(path)
    m.delete_all_material_expressions(mat)
else:
    mat=u.AssetToolsHelpers.get_asset_tools().create_asset(name,folder,u.Material,u.MaterialFactoryNew())
mat.set_editor_property('two_sided',True)
vc=m.create_material_expression(mat,u.MaterialExpressionVertexColor,-460,-90)
assert m.connect_material_property(vc,'',u.MaterialProperty.MP_BASE_COLOR)
if not m.connect_material_property(vc,'A',u.MaterialProperty.MP_ROUGHNESS):
    r=m.create_material_expression(mat,u.MaterialExpressionConstant,-460,25)
    r.set_editor_property('r',0.7)
    assert m.connect_material_property(r,'',u.MaterialProperty.MP_ROUGHNESS)
n=m.create_material_expression(mat,u.MaterialExpressionConstant,-460,95)
n.set_editor_property('r',0.05)
assert m.connect_material_property(n,'',u.MaterialProperty.MP_METALLIC)
m.recompile_material(mat)
assert u.EditorAssetLibrary.save_loaded_asset(mat,False)
u.log('GT3_COCKPIT_MATERIAL_SAVED')
