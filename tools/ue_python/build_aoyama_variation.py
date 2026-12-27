"""Bake the varied turf and gravel as copies of the finished ground and surface materials.

The two source materials are never changed: -SimAppNoGroundVariation uses them. Run after
build_aoyama_ground.py and build_aoyama_surfaces.py. The variation depends on world position only.
"""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import unreal as u

m=u.MaterialEditingLibrary
lib=u.EditorAssetLibrary
ROOT="/Game/Spike/Materials"

# Value noise in metres. It settles to its mean before a cell gets smaller than about two pixels, so
# distant and oblique views do not sparkle.
NOISE='''
struct FVary
{
    float Hash(float2 C)
    {
        uint2 Q=uint2(int2(C));
        uint N=(Q.x*1597334677u)^(Q.y*3812015801u);
        N=(N^(N>>15u))*2246822519u;
        N=(N^(N>>13u))*3266489917u;
        return float((N^(N>>16u))&0xffffu)/65535.;
    }
    float At(float2 P,float Pixel)
    {
        float2 C=floor(P), F=P-C;
        F=F*F*(3.-2.*F);
        float V=lerp(lerp(Hash(C),Hash(C+float2(1.,0.)),F.x),lerp(Hash(C+float2(0.,1.)),Hash(C+float2(1.,1.)),F.x),F.y);
        return lerp(V,.5,smoothstep(.22,.60,Pixel));
    }
};
FVary Vary;
'''

GROUND=NOISE+'''
float2 Step=max(abs(ddx(UVm)),abs(ddy(UVm)));
float Pixel=max(Step.x,Step.y);
// A bent coordinate keeps the lattice of the noise out of sight.
float2 Bent=UVm+(clumps.rg-.47)*7.;
float2 Turned=across+(meadow.gr-.47)*5.;
float Keep=GroundVariation*(1.-.7*mask);
float Dry=smoothstep(.47,.74,Vary.At(Bent/27.,Pixel/27.)*.62+Vary.At(Turned/11.,Pixel/11.)*.38);
float Lush=smoothstep(.50,.74,Vary.At(Turned/14.+37.,Pixel/14.)*.66+Vary.At(Bent/6.+11.,Pixel/6.)*.34)*(1.-Dry);
float Bare=smoothstep(.60,.78,Vary.At(Bent/7.5+71.,Pixel/7.5)*.60+Vary.At(Turned/3.1+5.,Pixel/3.1)*.40+(thatch.r-.47)*.30);
field=lerp(field,field*float3(1.50,1.20,.92),Dry*Keep);
field=lerp(field,field*float3(.66,.80,.70),Lush*Keep);
// Earth takes the brightness of the land around it, so the dark far slopes do not break out in pale spots.
float Land=saturate(dot(Tint.rgb,float3(.30,.59,.11))/.080);
field=lerp(field,float3(.118,.084,.050)*Land,Bare*(.30+.42*Land)*Keep);
'''

GRAVEL_GRAIN=NOISE+'''
float2 Step=max(abs(ddx(p)),abs(ddy(p)));
float Pixel=max(Step.x,Step.y);
float Gravel=stone*GroundVariation;
float3 big=Texture2DSample(Grain,GrainSampler,rotated/413.).rgb;
float Coarser=smoothstep(.40,.68,Vary.At(p/640.,Pixel/640.)*.6+Vary.At(rotated/1700.,Pixel/1700.)*.4);
fine=lerp(fine,big,Gravel*Coarser*.85);
'''

GRAVEL_COLOR='''
float Pale=Vary.At(p/1300.+19.,Pixel/1300.)*.65+Vary.At(rotated/410.+7.,Pixel/410.)*.35;
float Damp=smoothstep(.54,.76,Vary.At(rotated/2300.+43.,Pixel/2300.)*.7+Vary.At(p/520.+3.,Pixel/520.)*.3);
col*=1.+Gravel*((Pale-.5)*1.05-Damp*.40);
'''


def build(source,target,edits):
    if lib.does_asset_exist(target):
        assert lib.delete_asset(target),target
    mat=lib.duplicate_asset(source,target)
    assert mat,target
    shade=m.get_material_property_input_node(mat,u.MaterialProperty.MP_BASE_COLOR)
    assert isinstance(shade,u.MaterialExpressionCustom),source
    code=shade.get_editor_property("code").replace("\r\n","\n")
    for mark,after,text in edits:
        assert code.count(mark)==1,(source,mark)
        code=code.replace(mark,mark+text if after else text+mark)
    # Adding an input rebuilds the pins, so put the existing links back by name.
    inputs=list(shade.get_editor_property("inputs"))
    names=[str(i.get_editor_property("input_name")) for i in inputs]
    links=list(m.get_inputs_for_material_expression(mat,shade))
    assert len(links)==len(names) and all(links),(names,links)
    extra=u.CustomInput()
    extra.set_editor_property("input_name","GroundVariation")
    shade.set_editor_property("inputs",inputs+[extra])
    amount=m.create_material_expression(mat,u.MaterialExpressionScalarParameter,-900,0)
    amount.set_editor_property("parameter_name","GroundVariation")
    amount.set_editor_property("default_value",1.)
    for node,pin in zip(links+[amount],names+["GroundVariation"]):
        assert m.connect_material_expressions(node,"",shade,pin),pin
    shade.set_editor_property("code",code)
    m.recompile_material(mat)
    assert lib.save_loaded_asset(mat,False)
    u.log(f"AOYAMA_VARIATION_MATERIAL_SAVED {target}")


build(f"{ROOT}/M_AoyamaGround",f"{ROOT}/M_AoyamaGroundVaried",
      [("value=lerp(value,1.,mask*.7);",False,GROUND)])
build(f"{ROOT}/Aoyama/M_AoyamaSurface",f"{ROOT}/Aoyama/M_AoyamaGravelVaried",
      [("float2 rotated=float2(.822*p.x-.569*p.y,.569*p.x+.822*p.y);",True,GRAVEL_GRAIN),
       ("col*=1.+stone*(grit*.99+zone*.38);",True,GRAVEL_COLOR)])
