"""Run in the staged Unreal Editor commandlet after baking the PNG.

Two original filtered maps share all pavement and shoulder detail. The C++ caller supplies each authored color and mode.
"""
from pathlib import Path
import json, os, traceback
import unreal as u
folder="/Game/Spike/Materials/Aoyama"
name="M_AoyamaSurface"
raw=Path(__file__).resolve().parents[2]/"build"/"aoyama-road-art-20261211"/"T_AoyamaAggregate.png"
raw=Path(os.environ.get("RACE_AGGREGATE_PNG", str(raw)))
report=Path(os.environ.get("RACE_SURFACE_REPORT", str(raw.with_name("editor.json"))))
m=u.MaterialEditingLibrary
lib=u.EditorAssetLibrary
try:
    def import_map(source):
        # Always replace the previous bake; iterating over an existing project
        # must not accidentally re-package stale textures.
        assert source.exists(), source
        task=u.AssetImportTask()
        task.filename=str(source)
        task.destination_path=folder
        task.automated=True
        task.replace_existing=True
        task.save=True
        u.AssetToolsHelpers.get_asset_tools().import_asset_tasks([task])
        asset=lib.load_asset(f"{folder}/{source.stem}")
        assert asset
        asset.set_editor_property("srgb",False)
        asset.set_editor_property("compression_settings",u.TextureCompressionSettings.TC_MASKS)
        asset.set_editor_property("address_x",u.TextureAddress.TA_WRAP)
        asset.set_editor_property("address_y",u.TextureAddress.TA_WRAP)
        assert lib.save_loaded_asset(asset,False)
        return asset
    texture=import_map(raw)
    relief=import_map(raw.with_name("T_AoyamaDetail.png"))
    service_texture=import_map(raw.with_name("T_AoyamaServiceAggregate.png"))
    import_map(raw.with_name("T_AoyamaGrass.png"))
    path=f"{folder}/{name}"
    if lib.does_asset_exist(path):
        mat=lib.load_asset(path)
        m.delete_all_material_expressions(mat)
    else:
        mat=u.AssetToolsHelpers.get_asset_tools().create_asset(name,folder,u.Material,u.MaterialFactoryNew())
    assert mat
    uv=m.create_material_expression(mat,u.MaterialExpressionTextureCoordinate,-610,220)
    pos=m.create_material_expression(mat,u.MaterialExpressionWorldPosition,-610,-200)
    tex=m.create_material_expression(mat,u.MaterialExpressionTextureObject,-610,45)
    tex.set_editor_property("texture",texture)
    tex.set_editor_property("sampler_type",u.MaterialSamplerType.SAMPLERTYPE_MASKS)
    detail=m.create_material_expression(mat,u.MaterialExpressionTextureObject,-610,340)
    detail.set_editor_property("texture",relief)
    detail.set_editor_property("sampler_type",u.MaterialSamplerType.SAMPLERTYPE_MASKS)
    service=m.create_material_expression(mat,u.MaterialExpressionTextureObject,-610,500)
    service.set_editor_property("texture",service_texture)
    service.set_editor_property("sampler_type",u.MaterialSamplerType.SAMPLERTYPE_MASKS)
    def scalar(p,v,y):
        e=m.create_material_expression(mat,u.MaterialExpressionScalarParameter,-620,y)
        e.set_editor_property("parameter_name",p)
        e.set_editor_property("default_value",v)
        return e
    col=m.create_material_expression(mat,u.MaterialExpressionVectorParameter,-610,-68)
    col.set_editor_property("parameter_name","BaseColor")
    col.set_editor_property("default_value",u.LinearColor(.045,.045,.05,1))
    mode=scalar("SurfaceKind",0,-355)
    rough=scalar("Roughness",.85,-450)
    custom=m.create_material_expression(mat,u.MaterialExpressionCustom,-315,20)
    custom.set_editor_property("output_type",u.CustomMaterialOutputType.CMOT_FLOAT3)
    inputs=[]
    for p in ("Grain","SurfaceDetail","ServiceGrain","WorldCm","TrackUV","Tint","Mode","BaseRough"):
        i=u.CustomInput()
        i.set_editor_property("input_name",p)
        inputs.append(i)
    custom.set_editor_property("inputs",inputs)
    outputs=[]
    for n,t in (("MicroNormal",u.CustomMaterialOutputType.CMOT_FLOAT3),
                ("SurfaceRoughness",u.CustomMaterialOutputType.CMOT_FLOAT1)):
        o=u.CustomOutput()
        o.set_editor_property("output_name",n)
        o.set_editor_property("output_type",t)
        outputs.append(o)
    custom.set_editor_property("additional_outputs",outputs)
    custom.set_editor_property("code","""
float paint=1.0-step(.5,abs(Mode-1.0));
float stripe=1.0-step(.5,abs(Mode-2.0));
float grass=1.0-step(.5,abs(Mode-3.0));
float stone=1.0-step(.5,abs(Mode-4.0));
float racingAsphalt=1.0-step(.5,abs(Mode-7.0));
float serviceRoad=1.0-step(.5,abs(Mode-8.0));
float dust=1.0-step(.5,abs(Mode-6.0));
float2 p=WorldCm.xy;
float microScale=1.0/(176.0+grass*107.0+stone*25.0);
float3 fine=Texture2DSample(Grain,GrainSampler,p*microScale).rgb;
if (serviceRoad > .5) fine=Texture2DSample(ServiceGrain,ServiceGrainSampler,p/120.0).rgb;
float2 rotated=float2(.822*p.x-.569*p.y,.569*p.x+.822*p.y);
float3 coarse=Texture2DSample(Grain,GrainSampler,rotated/(1519.0+grass*322.0)).rgb;
// Fine aggregate fades through texture mips, not analytic hash/floor noise.
float exposed=(fine.r-.5);
float field=(coarse.r-.5);
float modulation=(1.0+exposed*(.50+.54*stone+.20*grass)+field*(.36+.60*grass+.27*stone));
// World-locked samples: independent phases prevent the chip and patch
// boundaries from lining up. All noise and repairs disappear into mipmaps.
float3 local=Texture2DSample(SurfaceDetail,SurfaceDetailSampler,rotated/(242.+grass*32.)).rgb;
// A prefiltered observation of the larger drainage areas, separately
// from the aggregate. Sharp grain belongs in normals, not the water depth.
float3 district=Texture2DSampleBias(Grain,GrainSampler,p/7241.,2.35).rgb;
float2 drift=float2(coarse.r-.5,coarse.b-.5)*3.5 + (district.rg-.5)*128.;
float repair=Texture2DSample(SurfaceDetail,SurfaceDetailSampler,(p+drift)/4291.).r-.502;
float patch=smoothstep(.29,.64,district.r+field*.4)*repair;
float zone=(district.r-.5);
float3 col=Tint.rgb*modulation;
float wet=1.-smoothstep(.60,.74,BaseRough);
// Bleached straw and binder flecks break up the grass/soil transition.
// TrackUV.x on grass is metres from the kerb or road shoulder.
float d=TrackUV.x+field*.93+exposed*.26+zone*.55;
float fringe=1.-smoothstep(.01,.53,d);
float bare=saturate(fringe*.86+smoothstep(.12,.34,zone+field*.65+exposed*.35)*.74);
float cut=1.+.046*sin(1.9*d+.38*zone);
float3 turf=lerp(Tint.rgb*float3(.92,.97,.89)*cut,float3(.129,.086,.045),bare);
turf*=1.+(local.b-.51)*.79+field*.78+zone*.88+exposed*.43;
col=lerp(col,max(turf,.003),grass);
float grit=local.g-.51;
col*=1.+stone*(grit*.99+zone*.38);
col=lerp(col,col*float3(1.06,1.05,1.08),stone*smoothstep(.55,.74,local.g));
// Paint sits on rough concrete. Faint chips expose substrate in grain peaks.
float chip=smoothstep(.535,.79,fine.r+field*.51+zone*.14);
float wear=saturate((chip*.52+max(0.0,field)*.52)*(paint+stripe));
col=lerp(col, float3(.135,.130,.119)*(.91+field*.35), wear);
// Rubber is predominantly a soft, broken change in the asphalt itself.
 // TrackUV.x: signed metres from the observed path. TrackUV.y: deposit tendency.
 // World-space aggregate modulates the edges and the darkest spots independently.
float shift=field*.42+(coarse.b-.5)*.26;
float x=TrackUV.x+shift;
float width=lerp(1.20,1.85,saturate(TrackUV.y+field*.7));
float broad=1.0-smoothstep(.12,width,abs(x));
float breakup=smoothstep(.32,.67,coarse.g+exposed*.16);
float rubberMask=racingAsphalt*TrackUV.y*broad*(.40+.60*breakup);
col*=1.0-rubberMask*.30;
float band=pow(saturate(1.0-abs(TrackUV.x*2.0-1.0)),1.75);
float fade=smoothstep(.02,.15,TrackUV.y)*(1.0-smoothstep(.84,.99,TrackUV.y));
// Loose rubber / dust speckles lighten the asphalt beside the line, strongest in grain peaks.
float dustMask=band*fade*dust*smoothstep(.40,.78,fine.r+field*.34);
col=lerp(col,col*2.3+float3(.010,.010,.009),dustMask*.62);
// Faint dark staining (oil, wear) in large soft patches on bare asphalt only.
float asphalt=saturate(1.0-paint-stripe-grass-stone);
float stain=smoothstep(.60,.84,coarse.g+exposed*.22)*asphalt;
col*=1.0-stain*.24;
// Distinguish newer sealed repairs and weathered aggregate. Do not create
// another racing-line decal or fake tyre decal.
col*=1.+asphalt*(patch*.83+zone*.46+field*.33+exposed*.34);
float film=smoothstep(.37,.65,.46+zone*.93+field*.11-patch*.17);
col*=1.-wet*asphalt*(.036+field*.29+zone*.22);
col*=1.-wet*film*.058;
float normalWeight=.61+.50*stone+.10*grass-.30*paint-.27*stripe-.16*wet;
MicroNormal=normalize(float3((fine.gb-.5)*normalWeight,1.0));
float dry=BaseRough+exposed*.121+field*.097+patch*.15*asphalt+rubberMask*.04+dustMask*.10;
// Break up highlights; keep most damp tarmac satin and only a small
// fraction close to the costly reflection threshold.
SurfaceRoughness=saturate(lerp(dry,.57-film*.084+exposed*.022,wet));
return col;
""")
    for e,n in ((uv,"TrackUV"),(pos,"WorldCm"),(tex,"Grain"),(detail,"SurfaceDetail"),(service,"ServiceGrain"),(col,"Tint"),(mode,"Mode"),(rough,"BaseRough")):
        assert m.connect_material_expressions(e,"",custom,n)
    for output, prop in (("",u.MaterialProperty.MP_BASE_COLOR),
                         ("MicroNormal",u.MaterialProperty.MP_NORMAL),
                         ("SurfaceRoughness",u.MaterialProperty.MP_ROUGHNESS)):
        assert m.connect_material_property(custom,output,prop),(output,prop)
    spec=m.create_material_expression(mat,u.MaterialExpressionConstant,5,210)
    spec.set_editor_property("r",.23)
    assert m.connect_material_property(spec,"",u.MaterialProperty.MP_SPECULAR)
    m.recompile_material(mat)
    assert lib.save_loaded_asset(mat,False)
    report.write_text(json.dumps({"ok":True,"path":path,"texture":texture.get_path_name(),"detail":relief.get_path_name(),"lookups":5}))
except Exception:
    report.write_text(json.dumps({"ok":False,"error":traceback.format_exc()}))
    raise
