"""Generate the spectator-only afterfire material (Unreal editor)."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import unreal as u
mel = u.MaterialEditingLibrary
folder = '/Game/Spike/Afterfire'
name = 'M_GT3Afterfire'
path = f'{folder}/{name}'
if u.EditorAssetLibrary.does_asset_exist(path):
    mat = u.EditorAssetLibrary.load_asset(path)
    mel.delete_all_material_expressions(mat)
else:
    mat = u.AssetToolsHelpers.get_asset_tools().create_asset(name, folder, u.Material, u.MaterialFactoryNew())
mat.set_editor_property('blend_mode', u.BlendMode.BLEND_ADDITIVE)
mat.set_editor_property('shading_model', u.MaterialShadingModel.MSM_UNLIT)
mat.set_editor_property('two_sided', True)

def node(kind, x, y):
    return mel.create_material_expression(mat, kind, x, y)

def param(name, default, y):
    p = node(u.MaterialExpressionScalarParameter, -650, y)
    p.set_editor_property('parameter_name', name)
    p.set_editor_property('default_value', default)
    return p

uv = node(u.MaterialExpressionTextureCoordinate, -650, -140)
life, power, phase = param('Life', .4, -30), param('Power', .8, 90), param('Phase', 0., 200)
flame = node(u.MaterialExpressionCustom, -315, -100)
flame.set_editor_property('output_type', u.CustomMaterialOutputType.CMOT_FLOAT3)
inp = []
for label in ('UV', 'Life', 'Power', 'Phase'):
    i = u.CustomInput()
    i.set_editor_property('input_name', label)
    inp.append(i)
flame.set_editor_property('inputs', inp)
flame.set_editor_property('code', """
float y = UV.y;  // zero at the pipe, one at the tip
float envelope = pow(saturate(1.0-y),0.72)*(0.52+0.48*sin(y*3.14159));
float jitter = sin(y*16.0+Phase-Life*11.0)*0.29 + sin(y*24.0+Phase*2.0+Life*9.0)*0.12;
float x = abs((UV.x*2.0-1.0)-jitter*y);
float body = smoothstep(0.0,0.29,envelope-x)*smoothstep(0.0,0.09,y);
float core = smoothstep(0.04,0.45,envelope*0.72-x)*(1.0-y);
float hot = saturate(core*2.15);
float3 edge = lerp(float3(1.5,0.12,0.012),float3(2.8,0.84,0.095),body);
float3 col = lerp(edge,float3(4.5,2.75,0.95),hot);
col = lerp(col,float3(0.28,0.55,2.0),0.70*(1.0-smoothstep(0.05,0.24,y)));
return body * col * Power * pow(saturate(1.0-Life),0.8);
""")
for source, label in zip((uv,life,power,phase), ('UV','Life','Power','Phase')):
    assert mel.connect_material_expressions(source,'',flame,label)
assert mel.connect_material_property(flame,'',u.MaterialProperty.MP_EMISSIVE_COLOR)
mel.recompile_material(mat)
assert u.EditorAssetLibrary.save_loaded_asset(mat,False)
u.log('GT3_AFTERFIRE_MATERIAL_SAVED')
