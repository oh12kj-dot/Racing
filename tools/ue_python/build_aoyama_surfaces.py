"""Run in the staged Unreal Editor commandlet after baking the PNG.

Two original filtered maps share all pavement and shoulder detail. The C++ caller supplies each authored color and mode.
"""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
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
    # x: 1 = the photo-matched finish, 0 = the former one (default, so other users keep it).
    # y: share of the large blotches kept, z: aggregate relief. Streak: combing along the direction of travel.
    finish=m.create_material_expression(mat,u.MaterialExpressionVectorParameter,-610,620)
    finish.set_editor_property("parameter_name","Finish")
    finish.set_editor_property("default_value",u.LinearColor(0,1,1,0))
    # Soaked: 1 = the sharper wet finish; RainTime moves the rings of the drops (the app sets it).
    streak=scalar("Streak",0,-545)
    clock=scalar("RainTime",0,-640)
    soak=scalar("Soaked",0,-735)
    custom=m.create_material_expression(mat,u.MaterialExpressionCustom,-315,20)
    custom.set_editor_property("output_type",u.CustomMaterialOutputType.CMOT_FLOAT3)
    inputs=[]
    for p in ("Grain","SurfaceDetail","ServiceGrain","WorldCm","TrackUV","Tint","Mode","BaseRough","Finish","Streak","RainTime","Soaked"):
        i=u.CustomInput()
        i.set_editor_property("input_name",p)
        inputs.append(i)
    custom.set_editor_property("inputs",inputs)
    outputs=[]
    for n,t in (("MicroNormal",u.CustomMaterialOutputType.CMOT_FLOAT3),
                ("SurfaceRoughness",u.CustomMaterialOutputType.CMOT_FLOAT1),
                ("SurfaceSpecular",u.CustomMaterialOutputType.CMOT_FLOAT1)):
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
// Photo-matched finish. Fresh is exactly 0 for the former one, which then keeps every term below unchanged.
float Fresh=step(.5,Finish.x);
float tarmac=Fresh*saturate(1.0-paint-stripe-grass-stone);
float calm=lerp(1.0,Finish.y,tarmac);
float microScale=1.0/(176.0+grass*107.0+stone*25.0);
float3 fine=Texture2DSample(Grain,GrainSampler,p*microScale).rgb;
if (serviceRoad > .5) fine=Texture2DSample(ServiceGrain,ServiceGrainSampler,p/120.0).rgb;
float2 rotated=float2(.822*p.x-.569*p.y,.569*p.x+.822*p.y);
float3 coarse=Texture2DSample(Grain,GrainSampler,rotated/(1519.0+grass*322.0)).rgb;
// Fine aggregate fades through texture mips, not analytic hash/floor noise.
float exposed=(fine.r-.5);
float field=(coarse.r-.5);
float modulation=(1.0+exposed*(.50+.54*stone+.20*grass+.22*tarmac)+field*(.36*calm+.60*grass+.27*stone));
// World-locked samples: independent phases prevent the chip and patch
// boundaries from lining up. All noise and repairs disappear into mipmaps.
float3 local=Texture2DSample(SurfaceDetail,SurfaceDetailSampler,rotated/(242.+grass*32.)).rgb;
// A prefiltered observation of the larger drainage areas, separately
// from the aggregate. Sharp grain belongs in normals, not the water depth.
float3 district=Texture2DSampleBias(Grain,GrainSampler,p/7241.,2.35).rgb;
float2 drift=float2(coarse.r-.5,coarse.b-.5)*3.5 + (district.rg-.5)*128.;
float3 wearTex=Texture2DSample(SurfaceDetail,SurfaceDetailSampler,(p+drift)/4291.).rgb;
float repair=wearTex.r-.502;
float crack=smoothstep(.16,.07,wearTex.r);
// Broad sun-bleach and age mottling, independent of the repairs.
float age=Texture2DSample(Grain,GrainSampler,p/3370.+float2(.37,.61)).r-.5;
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
float ax=abs(x);
float load=saturate(TrackUV.y+field*.55);
// A circuit is driven in along its line even on a straight, so the wheel paths keep a
// floor of deposit (TrackUV.y is ~.04 on a straight and ~.5 under braking); the braking
// and corner deposit adds to it.
float drive=racingAsphalt*saturate(.26+TrackUV.y*1.30);
float width=lerp(1.25,1.95,load);
float broad=1.0-smoothstep(.10,width,ax);
// Two wheel paths (~1.66 m track) plus a softer centre band.
float xl=(x+.84)/.30;
float xr=(x-.84)/.30;
float wheel=max(exp(-xl*xl),exp(-xr*xr));
float breakup=smoothstep(.28,.64,coarse.g+exposed*.18+local.g*.22);
float streak=smoothstep(.44,.74,fine.r+field*.5);
float rubberMask=drive*max(broad*.46,wheel*(.62+.38*load))*lerp(.20+.80*breakup,.55+.45*breakup,Fresh);
// Lock-up flats: harsher short patches where the deposit tendency is high.
rubberMask=saturate(rubberMask+racingAsphalt*smoothstep(.42,.68,TrackUV.y)*wheel*streak*.55);
col*=1.0-rubberMask*.60;
// Away from the line the aggregate is sun-bleached and dusty. That gives the
// rubbered line something to read against, and the lightening is uneven.
float offline=racingAsphalt*smoothstep(1.7,3.8,ax)*(1.0-rubberMask);
float bleach=offline*(.20+.34*calm*smoothstep(.30,.70,coarse.g+exposed*.22+field*.2));
col*=1.0+bleach;
// Loose marbles and dust collect beyond the line, only as fine flecks.
float fleck=offline*smoothstep(.60,.78,fine.r+field*.34)*smoothstep(2.6,5.5,ax);
col=lerp(col,col*1.9+float3(.006,.006,.006),fleck*.30);
float band=pow(saturate(1.0-abs(TrackUV.x*2.0-1.0)),1.75);
float fade=smoothstep(.02,.15,TrackUV.y)*(1.0-smoothstep(.84,.99,TrackUV.y));
// Loose rubber / dust speckles lighten the asphalt beside the line, strongest in grain peaks.
float dustMask=band*fade*dust*smoothstep(.40,.78,fine.r+field*.34);
col=lerp(col,col*2.3+float3(.010,.010,.009),dustMask*.62);
// Faint dark staining (oil, wear) in large soft patches on bare asphalt only.
float asphalt=saturate(1.0-paint-stripe-grass-stone);
float stain=smoothstep(.60,.84,coarse.g+exposed*.22)*asphalt;
col*=1.0-stain*.24*calm;
// Oily drips in the lane centre and broad age patches.
float oil=smoothstep(.60,.80,coarse.r+field*.3)*smoothstep(.42,.62,age+.5)*asphalt*(1.0-rubberMask);
col*=1.0-oil*.20*calm;
// Hairline cracks / sealed seams from the detail map fade into mips at distance.
col*=1.0-crack*.62*asphalt*lerp(1.0,.55,Fresh);
// Distinguish newer sealed repairs and weathered aggregate. Do not create
// another racing-line decal or fake tyre decal.
col*=1.+asphalt*(patch*.83*calm+zone*.46*calm+field*.33*calm+exposed*.34+age*.62*calm);
// Traffic and the paver comb the surface along the direction of travel: narrow streaks across the road
// width that stay nearly constant for tens of metres. The mips remove them with distance.
float run=dot(p,float2(.707,.707));
float combA=Texture2DSample(Grain,GrainSampler,float2(TrackUV.x/3.1,run/9100.)).r-.5;
float combB=Texture2DSample(Grain,GrainSampler,float2(TrackUV.x/11.7+.31,run/23000.)).r-.5;
col*=1.+racingAsphalt*tarmac*Streak*(combA*.55+combB*.80);
// Kerb paint that cars run over: tyre rubber on the road side, dust on the rest.
// On kerbs TrackUV.x is 0 at the road edge and 1 outside, TrackUV.y how close the wheel path comes.
float used=Fresh*paint*saturate(.42+.58*TrackUV.y);
// Crossing wheels leave broken lines at a shallow angle to the kerb, never an even film.
float drag=Texture2DSample(Grain,GrainSampler,float2(TrackUV.x*1.2/1.9+run/4100.,run/5200.)).r;
float smear=used*(1.-smoothstep(.35,1.15,TrackUV.x))*smoothstep(.44,.56,drag+exposed*.18+field*.35+.05*used);
col=lerp(col,float3(.036,.035,.034),smear*.80);
col=lerp(col,float3(.118,.110,.098),Fresh*paint*(.05+.14*smoothstep(.35,.70,coarse.b+field*.4)));
float film=smoothstep(.30,.58,.46+zone*.93+field*.11-patch*.17);
float puddle=smoothstep(.52,.72,.44+zone*1.45+field*.22+local.g*.12-patch*.25);
float lineWet=saturate(rubberMask*1.8);
// Sharper wet finish: standing water lies in the low places with a clear shore, not as a mottle.
float soaked=step(.5,Soaked);
// The shore is a smooth contour (the photo textures gave it torn, blocky edges).
struct FN { static float H(float2 q){ q=frac(q*float2(.1031,.1130)+.17); q+=dot(q,q.yx+33.33); return frac((q.x+q.y)*q.x*7.13); }
  static float V(float2 q){ float2 i=floor(q),f=frac(q); f=f*f*(3.-2.*f);
    return lerp(lerp(H(i),H(i+float2(1,0)),f.x),lerp(H(i+float2(0,1)),H(i+float2(1,1)),f.x),f.y); } };
if (soaked*wet*asphalt>.5)
{
    float2 m=p/100.; m+=(float2(FN::V(m*.31+5.),FN::V(m*.31+41.))-.5)*3.2;
    float pool=FN::V(m*.15)*.52+FN::V(m*.41+7.)*.29+FN::V(m*1.1+3.)*.14+FN::V(m*2.9+19.)*.05;
    puddle=smoothstep(.590,.655,pool);
}
puddle*=1.0-lineWet*lerp(.60,.92,soaked);
col*=1.-wet*asphalt*(.036+field*.29+zone*.22);
col*=1.-wet*film*.058;
col*=1.-wet*asphalt*puddle*.22;
col*=1.-wet*lineWet*lerp(.20,.06,soaked);                 // tyres sweep the line: it dries a shade lighter
col*=lerp(1.,.60+.10*bare,soaked*grass);
col*=lerp(float3(1.,1.,1.),float3(.56,.57,.60),soaked*stone);
float normalWeight=lerp(.61,Finish.z,tarmac)+.50*stone+.10*grass-.30*paint-.27*stripe-.16*wet;
float2 rings=0;
if (soaked*wet>.5)
{
    // Rings of falling drops, one per 26 cm cell and beat; gone before they are smaller than a pixel.
    float near=1.-smoothstep(3.,9.,max(fwidth(p.x),fwidth(p.y)));
    if (near>.01) for (int k=0;k<2;++k)
    {
        float2 q=p/26.+k*float2(.5,.37), cell=floor(q);
        float2 h=frac(sin(float2(dot(cell,float2(127.1,311.7)),dot(cell,float2(269.5,183.3)))+k*7.)*43758.5453);
        float beat=RainTime*1.35+h.x*13.+k*.5, turn=floor(beat), age=beat-turn;
        float2 g=frac(sin(h*61.7+turn*float2(1.37,2.11))*9341.7);
        float2 r=(frac(q)-(.32+.36*g))*26.;
        float far=length(r), front=age*11.;
        rings+=r/max(far,.5)*sin((far-front)*2.1)*exp(-pow((far-front)/1.7,2.))*(1.-age)*near;
    }
    rings*=.16*puddle+.05*film;
}
MicroNormal=normalize(float3((fine.gb-.5)*normalWeight*(1.-.75*soaked*wet*puddle)+rings,1.0));
float dry=BaseRough+exposed*.121+field*.097+patch*.15*asphalt-rubberMask*.07+bleach*.10+dustMask*.10
    +age*.09*asphalt+crack*.10*asphalt-oil*.12*asphalt;
// Damp tarmac stays satin; standing water in the drainage areas turns glossy
// and darkens, which lets the sky and cars reflect in the rain.
float damp=.50+exposed*.03+field*.03-patch*.03-lineWet*.14;
float wetRough=lerp(damp,.16+exposed*.025+field*.02,puddle);
wetRough=lerp(wetRough,lerp(.43+exposed*.05+field*.05+lineWet*.06,.10,puddle),soaked);
SurfaceRoughness=saturate(lerp(dry,wetRough,wet));
SurfaceRoughness=lerp(SurfaceRoughness,.62+exposed*.08,soaked*saturate(grass+stone));
SurfaceRoughness=lerp(SurfaceRoughness,.42+exposed*.08,soaked*stripe);
SurfaceSpecular=lerp(.23,.36,wet*saturate(film*.45+puddle*.55));
return col;
""")
    for e,n in ((uv,"TrackUV"),(pos,"WorldCm"),(tex,"Grain"),(detail,"SurfaceDetail"),(service,"ServiceGrain"),(col,"Tint"),(mode,"Mode"),(rough,"BaseRough"),(finish,"Finish"),(streak,"Streak"),(clock,"RainTime"),(soak,"Soaked")):
        assert m.connect_material_expressions(e,"",custom,n)
    for output, prop in (("",u.MaterialProperty.MP_BASE_COLOR),
                         ("MicroNormal",u.MaterialProperty.MP_NORMAL),
                         ("SurfaceRoughness",u.MaterialProperty.MP_ROUGHNESS),
                         ("SurfaceSpecular",u.MaterialProperty.MP_SPECULAR)):
        assert m.connect_material_property(custom,output,prop),(output,prop)
    m.recompile_material(mat)
    assert lib.save_loaded_asset(mat,False)
    report.write_text(json.dumps({"ok":True,"path":path,"texture":texture.get_path_name(),"detail":relief.get_path_name(),"lookups":5}))
except Exception:
    report.write_text(json.dumps({"ok":False,"error":traceback.format_exc()}))
    raise
