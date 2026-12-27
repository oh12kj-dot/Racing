"""Author M_DustPuff: an unlit translucent soft puff for run-off dust and tyre smoke (editor only).
Per-vertex colour supplies the tint (RGB) and the opacity (A); the material adds a soft round,
slightly ragged window. Presentation only."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import unreal as u
folder='/Game/Spike/Materials'
mel=u.MaterialEditingLibrary
tools=u.AssetToolsHelpers.get_asset_tools()
path=folder+'/M_DustPuff'
if u.EditorAssetLibrary.does_asset_exist(path):
    m=u.EditorAssetLibrary.load_asset(path); mel.delete_all_material_expressions(m)
else:
    m=tools.create_asset('M_DustPuff',folder,u.Material,u.MaterialFactoryNew())
m.set_editor_property('blend_mode',u.BlendMode.BLEND_TRANSLUCENT)
m.set_editor_property('shading_model',u.MaterialShadingModel.MSM_UNLIT)
m.set_editor_property('two_sided',True)
vc=mel.create_material_expression(m,u.MaterialExpressionVertexColor,-600,0)
uv=mel.create_material_expression(m,u.MaterialExpressionTextureCoordinate,-600,200)
n=mel.create_material_expression(m,u.MaterialExpressionCustom,-300,200)
n.set_editor_property('description','Soft ragged puff window')
n.set_editor_property('output_type',u.CustomMaterialOutputType.CMOT_FLOAT1)
i=u.CustomInput(); i.set_editor_property('input_name','UV')
n.set_editor_property('inputs',[i])
n.set_editor_property('code','''float2 p=UV*2.0-1.0;
float r=dot(p,p);
float a=atan2(p.y,p.x);
float rag=0.14*sin(a*5.0+UV.x*7.0)+0.09*sin(a*9.0-UV.y*5.0);
float env=saturate(1.0-r*(1.0+rag));
return env*env;''')
assert mel.connect_material_expressions(uv,'',n,'UV')
mul=mel.create_material_expression(m,u.MaterialExpressionMultiply,-80,200)
assert mel.connect_material_expressions(n,'',mul,'A')
assert mel.connect_material_expressions(vc,'A',mul,'B')
assert mel.connect_material_property(vc,'',u.MaterialProperty.MP_EMISSIVE_COLOR)
assert mel.connect_material_property(mul,'',u.MaterialProperty.MP_OPACITY)
mel.recompile_material(m)
assert u.EditorAssetLibrary.save_loaded_asset(m,False)
u.log('DUST_PUFF_SAVED')
