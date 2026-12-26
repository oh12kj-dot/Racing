"""Create compact procedural race-wear materials. No photo textures or plugins."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import unreal as u

ROOT = "/Game/Spike/Materials"
L = u.MaterialEditingLibrary
A = u.AssetToolsHelpers.get_asset_tools()

def asset(name, decal=False):
    path = f"{ROOT}/{name}"
    if u.EditorAssetLibrary.does_asset_exist(path):
        m = u.EditorAssetLibrary.load_asset(path)
        L.delete_all_material_expressions(m)
    else:
        m = A.create_asset(name, ROOT, u.Material, u.MaterialFactoryNew())
    if not m:
        raise RuntimeError(path)
    m.set_editor_property("material_domain", u.MaterialDomain.MD_DEFERRED_DECAL if decal else u.MaterialDomain.MD_SURFACE)
    m.set_editor_property("blend_mode", u.BlendMode.BLEND_TRANSLUCENT if decal else u.BlendMode.BLEND_MASKED)
    return m

def node(m, kind, x, y, **kw):
    expr = L.create_material_expression(m, kind, x, y)
    for k, v in kw.items():
        expr.set_editor_property(k, v)
    return expr

def scalar(m, name, value, y):
    return node(m, u.MaterialExpressionScalarParameter, -530, y, parameter_name=name, default_value=value)

def tint(m, name, value, y):
    return node(m, u.MaterialExpressionVectorParameter,-530,y,parameter_name=name,default_value=u.LinearColor(*value))

def op(m, shades, code):
    custom = node(m, u.MaterialExpressionCustom, -235, -50, code=code,
                  description="Sparse race deposits; irregular blotches", output_type=u.CustomMaterialOutputType.CMOT_FLOAT1)
    inputs=[]
    for name, expr in shades:
        i=u.CustomInput()
        i.set_editor_property("input_name", name)
        inputs.append(i)
    custom.set_editor_property("inputs",inputs)
    for name, expr in shades:
        assert L.connect_material_expressions(expr,"",custom,name)
    return custom

def output(m, expr, which, slot=""):
    assert L.connect_material_property(expr,slot,which), f"{m.get_name()} {which}"

def save(m):
    L.recompile_material(m)
    if not u.EditorAssetLibrary.save_loaded_asset(m, False):
        raise RuntimeError("unable to save " + m.get_name())

m=asset("M_RaceGrime", True)
uv=node(m,u.MaterialExpressionTextureCoordinate,-530,-220)
cover=scalar(m,"Coverage",0.,-80)
pattern=scalar(m,"Pattern",0.,50)
seed=scalar(m,"Seed",0.,180)
opacity=op(m, [("UV",uv),("Coverage",cover),("Pattern",pattern),("Seed",seed)], """
float2 f=UV*2-1;
float E=saturate((1-dot(f,f))*1.5);
// Irregular blotches from three octaves of value noise: a dot lattice reads as a
// printed pattern on bodywork, not as dirt. Scuffs (pattern 3) are long streaks.
float2 scale=Pattern<0.5 ? float2(9,6) : (Pattern<1.5?float2(8,4):(Pattern<2.5?float2(6,5):float2(2,14)));
float2 p=UV*scale+float2(Seed,Seed*.739);
float n=0, weight=.57;
for(int octave=0; octave<3; ++octave)
{
    float2 g=floor(p), f2=frac(p);
    f2=f2*f2*(3-2*f2);
    float4 h=frac(sin(float4(dot(g,float2(127.1,311.7)), dot(g+float2(1,0),float2(127.1,311.7)),
        dot(g+float2(0,1),float2(127.1,311.7)), dot(g+float2(1,1),float2(127.1,311.7))))*43758.5453);
    n+=weight*lerp(lerp(h.x,h.y,f2.x), lerp(h.z,h.w,f2.x), f2.y);
    weight*=.5;
    p=p*2.7+19.19;
}
float body=Pattern<0.5 ? .22 : (Pattern<1.5 ? .34 : (Pattern<2.5 ? .24 : .48));
return saturate(Coverage*E*body*(.25+1.5*smoothstep(.3,.75,n)));
""")
output(m, tint(m,"DirtTint",(.03,.025,.02,1),340),u.MaterialProperty.MP_BASE_COLOR,"RGB")
output(m, scalar(m,"WearRoughness",.83,465),u.MaterialProperty.MP_ROUGHNESS)
output(m, opacity, u.MaterialProperty.MP_OPACITY)
save(m)

for name, marbles in (("M_RaceRubberDeposit", False), ("M_RaceRubberMarbles",True)):
    m=asset(name)
    # Explicit asset usage ensures the Shipping shaders are present for ISM.
    m.set_editor_property("used_with_instanced_static_meshes", True)
    uv=node(m,u.MaterialExpressionTextureCoordinate,-540,-220)
    variant=scalar(m,"Fragments",float(marbles),-80)
    opacity=op(m,[("UV",uv),("Fragments",variant)],"""
float2 f=UV*2-1;
float2 sz=Fragments>0.5?float2(9,9):float2(32,12);
float2 p=UV*sz;
float2 g=floor(p);
float3 j=frac(float3(g.x,g.y,g.x)*.1031);
j+=dot(j,j.yzx+33.33);
float hash=frac((j.x+j.y)*j.z);
float2 d=frac(p)-float2(.33+.25*hash,.25+.44*hash);
float E=1-dot(f*float2(.97,1.06),f*float2(.97,1.06));
if(Fragments>0.5) {
    return (hash>.71 && E>.03 && dot(d*float2(1.,.77),d*float2(1.,.77))<.024+hash*.013)?1.:0.;
}
float braid=abs(f.y+.19*(f.x*f.x-.5)+(.5-hash)*.12);
return (E>.045 && braid<.51+hash*.23 && hash>.20 && abs(d.y)<.36)?1.:0.;
""")
    color=(.014,.014,.013,1) if marbles else (.023,.0235,.024,1)
    output(m,tint(m,"RubberColour",color,170),u.MaterialProperty.MP_BASE_COLOR,"RGB")
    output(m,scalar(m,"RubberRoughness",.91,300),u.MaterialProperty.MP_ROUGHNESS)
    output(m,opacity,u.MaterialProperty.MP_OPACITY_MASK)
    save(m)

# Soft streak: multiplies the road under it, so it needs no light of its own and has no hard cut-out edge.
m=asset("M_RaceRubberStreak")
m.set_editor_property("blend_mode",u.BlendMode.BLEND_MODULATE)
m.set_editor_property("shading_model",u.MaterialShadingModel.MSM_UNLIT)
m.set_editor_property("used_with_instanced_static_meshes",True)
uv=node(m,u.MaterialExpressionTextureCoordinate,-540,-220)
pos=node(m,u.MaterialExpressionWorldPosition,-540,-80)
dark=node(m,u.MaterialExpressionPerInstanceCustomData,-540,60,data_index=0,const_default_value=.5)
grain=node(m,u.MaterialExpressionTextureObject,-540,200,
           texture=u.EditorAssetLibrary.load_asset(f"{ROOT}/Aoyama/T_AoyamaAggregate"),sampler_type=u.MaterialSamplerType.SAMPLERTYPE_MASKS)
keep=op(m,[("UV",uv),("WorldCm",pos),("Dark",dark),("Grain",grain)],"""
// UV.x along the streak, UV.y across the tread.
float2 f=UV*2.-1.;
float b=Texture2DSample(Grain,GrainSampler,WorldCm.xy/1519.).g;
float across=1.-smoothstep(.55,1.,abs(f.y));
// Long uneven ends: neighbouring samples melt into one streak.
float along=1.-smoothstep(.30,1.,abs(f.x)+(b-.5)*.5);
// The tread shoulders press hardest; the aggregate lets the road show through.
float shoulder=.82+.18*smoothstep(.25,.62,abs(f.y));
float g=Texture2DSample(Grain,GrainSampler,WorldCm.xy/176.).r;
float cover=across*along*shoulder*(.55+.45*smoothstep(.30,.62,b))*lerp(1.06,.84,smoothstep(.35,.75,g));
return 1.-saturate(cover*lerp(.20,.58,saturate(Dark)));
""")
output(m,keep,u.MaterialProperty.MP_EMISSIVE_COLOR)
save(m)

u.log("RACE_SURFACE_FX_MATERIALS_SAVED")
