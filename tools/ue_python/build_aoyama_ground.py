"""Bake the deterministic, distance-filtered Aoyama verge / rough grass surface."""
import unreal as u

lib=u.MaterialEditingLibrary
path="/Game/Spike/Materials/M_AoyamaGround"
ml=u.EditorAssetLibrary
mat=ml.load_asset(path) if ml.does_asset_exist(path) else u.AssetToolsHelpers.get_asset_tools().create_asset(
    "M_AoyamaGround","/Game/Spike/Materials",u.Material,u.MaterialFactoryNew())
assert mat
lib.delete_all_material_expressions(mat)
color=lib.create_material_expression(mat,u.MaterialExpressionVertexColor,-520,-100)
coord=lib.create_material_expression(mat,u.MaterialExpressionTextureCoordinate,-520,80)
shade=lib.create_material_expression(mat,u.MaterialExpressionCustom,-230,30)
shade.set_editor_property("output_type",u.CustomMaterialOutputType.CMOT_FLOAT3)
grain=lib.create_material_expression(mat,u.MaterialExpressionTextureObject,-520,270)
grain.set_editor_property("texture",ml.load_asset("/Game/Spike/Materials/Aoyama/T_AoyamaAggregate"))
grain.set_editor_property("sampler_type",u.MaterialSamplerType.SAMPLERTYPE_MASKS)
instruct=[]
for field in ("Tint","UVm","Grain"):
    obj=u.CustomInput()
    obj.set_editor_property("input_name",field)
    instruct.append(obj)
shade.set_editor_property("inputs",instruct)
shade.set_editor_property("code",'''
// The broad relief and soil colour survive oblique TV views; individual
// tufts fade with their mip levels. No procedural noise evaluated per hash.
float2 across=float2(.892*UVm.x-.452*UVm.y,.452*UVm.x+.892*UVm.y);
float3 meadow=Texture2DSample(Grain,GrainSampler,UVm/151.).rgb;
float3 clumps=Texture2DSample(Grain,GrainSampler,across/24.).rgb;
float3 thatch=Texture2DSample(Grain,GrainSampler,UVm/3.9).rgb;
float value=.91+(meadow.r-.47)*1.21+(clumps.r-.47)*.82+(thatch.r-.47)*.69;
float soil=smoothstep(.51,.65,meadow.r+(clumps.r-.47)*.69+(thatch.r-.47)*.23);
float3 field=lerp(Tint.rgb*float3(.89,1.,.97),Tint.rgb*float3(1.39,1.03,.78),soil);
return field*max(value,.30);
''')
assert lib.connect_material_expressions(color,"",shade,"Tint")
assert lib.connect_material_expressions(grain,"",shade,"Grain")
assert lib.connect_material_expressions(coord,"",shade,"UVm")
assert lib.connect_material_property(shade,"",u.MaterialProperty.MP_BASE_COLOR)
for i,(prop,value) in enumerate((
    (u.MaterialProperty.MP_ROUGHNESS,.97),(u.MaterialProperty.MP_SPECULAR,.24),
    (u.MaterialProperty.MP_METALLIC,0.))):
    n=lib.create_material_expression(mat,u.MaterialExpressionConstant,-215,260+i*95)
    n.set_editor_property("r",value)
    assert lib.connect_material_property(n,"",prop)
lib.recompile_material(mat)
assert ml.save_loaded_asset(mat,False)
u.log("AOYAMA_GROUND_MATERIAL_SAVED")
