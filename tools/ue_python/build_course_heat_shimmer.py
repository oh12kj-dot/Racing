"""Author M_CourseHeatShimmer: refraction-only hot air above the long straights (editor only).
UV is in metres (along, across). Nothing within 150 m of the camera is bent. Presentation only."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import unreal as u
folder='/Game/Spike/Materials'; name='M_CourseHeatShimmer'
mel=u.MaterialEditingLibrary; lib=u.EditorAssetLibrary
path=f'{folder}/{name}'
if lib.does_asset_exist(path):
    m=lib.load_asset(path); mel.delete_all_material_expressions(m)
else:
    m=u.AssetToolsHelpers.get_asset_tools().create_asset(name,folder,u.Material,u.MaterialFactoryNew())
m.set_editor_property('blend_mode',u.BlendMode.BLEND_TRANSLUCENT)
m.set_editor_property('shading_model',u.MaterialShadingModel.MSM_UNLIT)
m.set_editor_property('two_sided',True)
m.set_editor_property('refraction_method',u.RefractionMode.RM_2D_OFFSET)
def scalar(key,v,y):
    n=mel.create_material_expression(m,u.MaterialExpressionScalarParameter,-700,y)
    n.set_editor_property('parameter_name',key); n.set_editor_property('default_value',v); return n
uv=mel.create_material_expression(m,u.MaterialExpressionTextureCoordinate,-700,-100)
place=mel.create_material_expression(m,u.MaterialExpressionWorldPosition,-700,250)
place.set_editor_property('world_position_shader_offset',u.WorldPositionIncludedOffsets.WPT_CAMERA_RELATIVE)
pins=(('UV',uv),('Clock',scalar('ReplayTime',0.,20)),('Gain',scalar('HeatAmount',1.,130)),('FromCamera',place))
n=mel.create_material_expression(m,u.MaterialExpressionCustom,-330,0)
n.set_editor_property('description','Rising air, in screen widths')
n.set_editor_property('output_type',u.CustomMaterialOutputType.CMOT_FLOAT2)
ins=[]
for key,_ in pins:
    i=u.CustomInput(); i.set_editor_property('input_name',key); ins.append(i)
n.set_editor_property('inputs',ins)
n.set_editor_property('code','''float Far=smoothstep(15000.,38000.,length(FromCamera));
float Edge=smoothstep(0.,2.5,UV.y)*smoothstep(0.,2.5,16.-UV.y);
float2 P=float2(UV.x*.55,UV.y*4.6);
float A=sin(P.x-Clock*5.1+1.7*sin(P.y*.63+Clock*1.3));
float B=sin(P.y+1.9*sin(P.x*.71-Clock*3.7));
float C=sin(P.x*1.93+P.y*1.37-Clock*7.9);
return float2(.62*B+.38*C,.70*A+.30*C)*(Far*Edge*Gain*.0015);''')
for key,src in pins: assert mel.connect_material_expressions(src,'',n,key)
assert mel.connect_material_property(n,'',u.MaterialProperty.MP_REFRACTION)
zero=mel.create_material_expression(m,u.MaterialExpressionConstant,-330,260); zero.set_editor_property('r',0.)
assert mel.connect_material_property(zero,'',u.MaterialProperty.MP_OPACITY)
assert mel.connect_material_property(zero,'',u.MaterialProperty.MP_EMISSIVE_COLOR)
mel.recompile_material(m)
assert lib.save_loaded_asset(m,False)
u.log('COURSE_HEAT_SHIMMER_SAVED')
