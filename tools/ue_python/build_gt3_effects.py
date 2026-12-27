"""Author two dedicated Race Spectator FX materials (editor only)."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import unreal as u
folder='/Game/Spike/CarEffects'
mel=u.MaterialEditingLibrary
tools=u.AssetToolsHelpers.get_asset_tools()

def asset(name):
    path=f'{folder}/{name}'
    if u.EditorAssetLibrary.does_asset_exist(path):
        m=u.EditorAssetLibrary.load_asset(path)
        mel.delete_all_material_expressions(m)
        return m
    return tools.create_asset(name,folder,u.Material,u.MaterialFactoryNew())

def scalar(m,name,value,x,y):
    n=mel.create_material_expression(m,u.MaterialExpressionScalarParameter,x,y)
    n.set_editor_property("parameter_name",name)
    n.set_editor_property("default_value",value)
    return n

def save(m):
    mel.recompile_material(m)
    if not u.EditorAssetLibrary.save_loaded_asset(m,False):
        raise RuntimeError("could not save "+m.get_name())

lamp=asset('M_GT3TailLens')
lamp.set_editor_property('shading_model',u.MaterialShadingModel.MSM_UNLIT)
lamp.set_editor_property('two_sided',True)
color=mel.create_material_expression(lamp,u.MaterialExpressionVectorParameter,-520,-70)
color.set_editor_property('parameter_name','LampColor')
color.set_editor_property('default_value',u.LinearColor(0.67,0.008,0.021,1.0))
level=scalar(lamp,'LampEmission',0.25,-520,80)
mult=mel.create_material_expression(lamp,u.MaterialExpressionMultiply,-260,0)
assert mel.connect_material_expressions(color,'RGB',mult,'A')
assert mel.connect_material_expressions(level,'',mult,'B')
assert mel.connect_material_property(mult,'',u.MaterialProperty.MP_EMISSIVE_COLOR)
save(lamp)

heat=asset('M_GT3ExhaustHaze')
heat.set_editor_property('blend_mode',u.BlendMode.BLEND_TRANSLUCENT)
heat.set_editor_property('shading_model',u.MaterialShadingModel.MSM_DEFAULT_LIT)
heat.set_editor_property('two_sided',True)
heat.set_editor_property('refraction_method',u.RefractionMode.RM_PIXEL_NORMAL_OFFSET)
uv=mel.create_material_expression(heat,u.MaterialExpressionTextureCoordinate,-570,-160)
time=scalar(heat,'ReplayTime',0.0,-570,-10)
gain=scalar(heat,'HeatAmount',0.65,-570,130)
def custom(desc,source,position,output=u.CustomMaterialOutputType.CMOT_FLOAT1):
    n=mel.create_material_expression(heat,u.MaterialExpressionCustom,*position)
    n.set_editor_property('description',desc)
    n.set_editor_property('output_type',output)
    inputs=[]
    for name in ('UV','Clock','Gain'):
        i=u.CustomInput()
        i.set_editor_property('input_name',name)
        inputs.append(i)
    n.set_editor_property('inputs',inputs)
    n.set_editor_property('code',source)
    for v,s in zip((uv,time,gain),('UV','Clock','Gain')):
        assert mel.connect_material_expressions(v,'',n,s)
    return n
refraction=custom('Convection distortion',
'''float2 p=UV*2.0-1.0;
float envelope=saturate(1.0-dot(p,p));
float phase=Clock*10.0;
float drift=sin(UV.x*25.0+UV.y*11.0-phase)
           *cos(UV.y*22.0+UV.x*14.0+phase*0.83);
float n=envelope*envelope*Gain*0.17;
return normalize(float3(n*drift,n*cos(UV.x*19.0-phase)*0.62,1.0));''',(-310,-160),u.CustomMaterialOutputType.CMOT_FLOAT3)
opacity=custom('Soft elliptical window',
'''float2 p=UV*2.0-1.0;
float envelope=saturate(1.0-dot(p,p));
return Gain*envelope*0.058;''',(-310,130))
assert mel.connect_material_property(refraction,'',u.MaterialProperty.MP_NORMAL)
assert mel.connect_material_property(scalar(heat,'RefractionGain',2.0,-100,-90),'',u.MaterialProperty.MP_REFRACTION)
assert mel.connect_material_property(opacity,'',u.MaterialProperty.MP_OPACITY)
save(heat)
u.log('GT3_FX_MATERIALS_SAVED')
