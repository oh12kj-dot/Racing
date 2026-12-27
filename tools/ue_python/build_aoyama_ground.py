"""Bake the deterministic, distance-filtered Aoyama verge / rough grass surface."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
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
grass=lib.create_material_expression(mat,u.MaterialExpressionTextureObject,-520,410)
grass.set_editor_property("texture",ml.load_asset("/Game/Spike/Materials/Aoyama/T_AoyamaGrass"))
grass.set_editor_property("sampler_type",u.MaterialSamplerType.SAMPLERTYPE_MASKS)
areas=[]
for i in range(3):
    area=lib.create_material_expression(mat,u.MaterialExpressionVectorParameter,-520,550+i*100)
    area.set_editor_property("parameter_name",f"MownArea{i+1}")
    area.set_editor_property("default_value",u.LinearColor(0,0,0,0))
    areas.append(area)
mown=lib.create_material_expression(mat,u.MaterialExpressionScalarParameter,-520,850)
mown.set_editor_property("parameter_name","MownEnabled")
mown.set_editor_property("default_value",0.)
# Season tone of the mown areas; white keeps the former green.
season=lib.create_material_expression(mat,u.MaterialExpressionVectorParameter,-520,950)
season.set_editor_property("parameter_name","SeasonTone")
season.set_editor_property("default_value",u.LinearColor(1,1,1,1))
wet=lib.create_material_expression(mat,u.MaterialExpressionScalarParameter,-520,1050)
wet.set_editor_property("parameter_name","Wet")
wet.set_editor_property("default_value",0.)
instruct=[]
for field in ("Tint","UVm","Grain","Grass","Area1","Area2","Area3","MownEnabled","SeasonTone","Wet"):
    obj=u.CustomInput()
    obj.set_editor_property("input_name",field)
    instruct.append(obj)
shade.set_editor_property("inputs",instruct)
outputs=[]
for name,typ in (("MicroNormal",u.CustomMaterialOutputType.CMOT_FLOAT3),("SurfaceRoughness",u.CustomMaterialOutputType.CMOT_FLOAT1)):
    output=u.CustomOutput()
    output.set_editor_property("output_name",name)
    output.set_editor_property("output_type",typ)
    outputs.append(output)
shade.set_editor_property("additional_outputs",outputs)
shade.set_editor_property("code",'''
// Broad vegetation variation survives oblique TV views; individual
// tufts fade with their mip levels.
float2 across=float2(.892*UVm.x-.452*UVm.y,.452*UVm.x+.892*UVm.y);
float3 meadow=Texture2DSample(Grain,GrainSampler,UVm/151.).rgb;
float3 clumps=Texture2DSample(Grain,GrainSampler,across/24.).rgb;
float3 thatch=Texture2DSample(Grain,GrainSampler,UVm/3.9).rgb;
float3 blades=Texture2DSample(Grass,GrassSampler,UVm/4.6).rgb;
float value=.94+(meadow.r-.47)*.50+(clumps.r-.47)*.57+(thatch.r-.47)*.69;
float soil=smoothstep(.53,.72,clumps.r+(meadow.r-.47)*.35+(thatch.r-.47)*.23);
float3 field=lerp(Tint.rgb*float3(.87,1.05,.94),Tint.rgb*float3(1.10,1.02,.89),soil);
// Three site-local maintenance areas, in metres. Their axes are supplied by
// the same track frames as the facilities, so the pattern is reproducible.
float2 p1=UVm-Area1.xy, p2=UVm-Area2.xy, p3=UVm-Area3.xy;
float2 a1=float2(cos(Area1.z),sin(Area1.z));
float2 a2=float2(cos(Area2.z),sin(Area2.z));
float2 a3=float2(cos(Area3.z),sin(Area3.z));
float2 q1=float2(dot(p1,a1),dot(p1,float2(-a1.y,a1.x)));
float2 q2=float2(dot(p2,a2),dot(p2,float2(-a2.y,a2.x)));
float2 q3=float2(dot(p3,a3),dot(p3,float2(-a3.y,a3.x)));
float m1=1.-smoothstep(.80,1.,length(q1/float2(38.,24.)));
float m2=1.-smoothstep(.80,1.,length(q2/float2(38.,24.)));
float m3=1.-smoothstep(.80,1.,length(q3/float2(34.,22.)));
float mask=saturate(max(m1,max(m2,m3))*MownEnabled);
float phase1=q1.x*.52, phase2=q2.x*.52, phase3=q3.x*.52;
float mowing=.36*MownEnabled*(m1*sin(phase1)*(1.-smoothstep(.25,1.1,fwidth(phase1)))
    +m2*sin(phase2)*(1.-smoothstep(.25,1.1,fwidth(phase2)))
    +m3*sin(phase3)*(1.-smoothstep(.25,1.1,fwidth(phase3))));
field=lerp(field,lerp(field,float3(.068,.094,.031)*SeasonTone.rgb,.75)*float3(1.09,1.17,1.01),mask);
field*=1.+mask*.08+mowing;
value=lerp(value,1.,mask*.7);
field*=1.+(blades.r-.5)*.25;
MicroNormal=normalize(float3((blades.gb-.5)*.24,1.));
SurfaceRoughness=saturate(lerp(.95,.66,Wet)+(blades.r-.5)*.055);
// Soaked blades and soil are darker and a little shiny.
return field*max(value,.30)*lerp(float3(1.,1.,1.),float3(.60,.66,.60),Wet);
''')
assert lib.connect_material_expressions(color,"",shade,"Tint")
assert lib.connect_material_expressions(grain,"",shade,"Grain")
assert lib.connect_material_expressions(grass,"",shade,"Grass")
assert lib.connect_material_expressions(coord,"",shade,"UVm")
for i,area in enumerate(areas):
    assert lib.connect_material_expressions(area,"",shade,f"Area{i+1}")
assert lib.connect_material_expressions(mown,"",shade,"MownEnabled")
assert lib.connect_material_expressions(season,"",shade,"SeasonTone")
assert lib.connect_material_expressions(wet,"",shade,"Wet")
assert lib.connect_material_property(shade,"",u.MaterialProperty.MP_BASE_COLOR)
assert lib.connect_material_property(shade,"MicroNormal",u.MaterialProperty.MP_NORMAL)
assert lib.connect_material_property(shade,"SurfaceRoughness",u.MaterialProperty.MP_ROUGHNESS)
for i,(prop,value) in enumerate((
    (u.MaterialProperty.MP_SPECULAR,.24),
    (u.MaterialProperty.MP_METALLIC,0.))):
    n=lib.create_material_expression(mat,u.MaterialExpressionConstant,-215,260+i*95)
    n.set_editor_property("r",value)
    assert lib.connect_material_property(n,"",prop)
lib.recompile_material(mat)
assert ml.save_loaded_asset(mat,False)
u.log("AOYAMA_GROUND_MATERIAL_SAVED")
