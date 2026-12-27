"""Author M_CourseSmoke (sunlit smoke and dust puff) and M_CourseStreak (spark, stone) (editor only).
Unlit translucent: the light is worked out here from the sun and sky the app passes in, on a puff taken as part of
a ball. UV1 of a puff = (its own number 0..1, age 0..1); UV1.x of a streak = brightness. Presentation only."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import unreal as u
mel=u.MaterialEditingLibrary; lib=u.EditorAssetLibrary; X=u
folder='/Game/Spike/Materials'
def material(name):
    path=f'{folder}/{name}'
    if lib.does_asset_exist(path):
        m=lib.load_asset(path); mel.delete_all_material_expressions(m)
    else:
        m=u.AssetToolsHelpers.get_asset_tools().create_asset(name,folder,u.Material,u.MaterialFactoryNew())
    m.set_editor_property('blend_mode',u.BlendMode.BLEND_TRANSLUCENT)
    m.set_editor_property('shading_model',u.MaterialShadingModel.MSM_UNLIT)
    m.set_editor_property('two_sided',True)
    return m
def expr(m,cls,x,y,**kw):
    e=mel.create_material_expression(m,cls,x,y)
    for k,v in kw.items(): e.set_editor_property(k,v)
    return e
def custom(m,y,out,code,pins,note):
    e=expr(m,u.MaterialExpressionCustom,-250,y,code=code,output_type=out,description=note)
    ins=[]
    for k,_,_ in pins:
        i=u.CustomInput(); i.set_editor_property('input_name',k); ins.append(i)
    e.set_editor_property('inputs',ins)
    for k,src,slot in pins: assert mel.connect_material_expressions(src,slot,e,k),k
    return e
F1=u.CustomMaterialOutputType.CMOT_FLOAT1; F3=u.CustomMaterialOutputType.CMOT_FLOAT3

m=material('M_CourseSmoke')
uv=expr(m,u.MaterialExpressionTextureCoordinate,-800,-200)
info=expr(m,u.MaterialExpressionTextureCoordinate,-800,-80,coordinate_index=1)
vc=expr(m,u.MaterialExpressionVertexColor,-800,40)
face=expr(m,u.MaterialExpressionVertexNormalWS,-800,180)
def vec(k,v,y): return expr(m,u.MaterialExpressionVectorParameter,-800,y,parameter_name=k,default_value=u.LinearColor(*v))
sun=vec('ToSun',(0,.77,.64,0),300); light=vec('SunLight',(3.8,3.6,3.6,0),480); sky=vec('SkyLight',(.7,.8,1.,0),660)
fade=expr(m,u.MaterialExpressionDepthFade,-800,840,fade_distance_default=35.)
# Billows: two octaves of value noise, turned and moved by the puff's own number, slowly unfolding with age.
shape=custom(m,-150,F3,'''
struct FN { static float H(float2 p){ p=frac(p*float2(.1031,.1130)+.17); p+=dot(p,p.yx+33.33); return frac((p.x+p.y)*p.x*7.13); }
  static float V(float2 p){ float2 i=floor(p),f=frac(p); f=f*f*(3-2*f);
    return lerp(lerp(H(i),H(i+float2(1,0)),f.x),lerp(H(i+float2(0,1)),H(i+float2(1,1)),f.x),f.y); } };
float2 p=2*UV-1;
float t=Info.x*6.2831853+Info.y*(Info.x-.5)*1.6;
float2 q=float2(p.x*cos(t)-p.y*sin(t),p.x*sin(t)+p.y*cos(t));
float2 o=float2(Info.x*61.7,Info.x*37.3);
float a=FN::V(q*(1.9-.35*Info.y)+o),b=FN::V(q*(4.7-1.0*Info.y)+o.yx+11.);
float n=a*.66+b*.34;
float r=length(p);
float body=saturate(1.06-r-.62*(.62-n)*smoothstep(.1,.8,r));
return float3(saturate(pow(body,1.7)*1.65),n,Info.y);
''',[('UV',uv,''),('Info',info,'')],'Billowing outline')
alpha=custom(m,-20,F1,'return saturate(Shape.x*lerp(.70,1.12,Shape.y)*A)*Fade;',[('Shape',shape,''),('A',vc,'A'),('Fade',fade,'')],'Opacity')
rgb=custom(m,150,F3,'''
float2 p=2*UV-1;
float3 F=normalize(Face);
float3 S=normalize(cross(float3(0,0,1),F)+float3(1e-4,0,0));
float3 U=cross(F,S);
float2 b=(p*.8+(Shape.y-.5)*float2(.5,.7))*lerp(.95,.45,saturate(Shape.z*2.));      // old smoke is one bank, not balls
float3 N=normalize(S*b.x+U*b.y+F*sqrt(saturate(1.05-dot(b,b))));
float3 L=normalize(ToSun.xyz);
float lit=saturate((dot(N,L)+.45)/1.45);
lit*=lerp(.72,1.,saturate(p.y*.5+.6));                         // the lower side is under the rest of the cloud
float through=pow(saturate(dot(-F,L)),5)*(1-.7*A)*.55;          // thin smoke against the sun glows
float up=.62+.38*N.z;
return Tint*(Sun*(lit*.82+through+.06)+Sky*up)*lerp(.86,1.06,Shape.y);
''',[('UV',uv,''),('Face',face,''),('Shape',shape,''),('ToSun',sun,''),('Sun',light,''),('Sky',sky,''),('Tint',vc,''),('A',vc,'A')],'Sun side, sky side')
assert mel.connect_material_property(rgb,'',u.MaterialProperty.MP_EMISSIVE_COLOR)
assert mel.connect_material_property(alpha,'',u.MaterialProperty.MP_OPACITY)
mel.recompile_material(m); assert lib.save_loaded_asset(m,False)

m=material('M_CourseStreak')
uv=expr(m,u.MaterialExpressionTextureCoordinate,-800,-200)
info=expr(m,u.MaterialExpressionTextureCoordinate,-800,-80,coordinate_index=1)
vc=expr(m,u.MaterialExpressionVertexColor,-800,40)
c=custom(m,0,F3,'return Tint*Info.x;',[('Tint',vc,''),('Info',info,'')],'Brighter than white')
a=custom(m,150,F1,'float x=abs(2*UV.x-1); return saturate((1-x)*2.2)*smoothstep(0,.35,UV.y)*(1-smoothstep(.92,1.,UV.y))*A;',[('UV',uv,''),('A',vc,'A')],'Soft edge and tail')
assert mel.connect_material_property(c,'',u.MaterialProperty.MP_EMISSIVE_COLOR)
assert mel.connect_material_property(a,'',u.MaterialProperty.MP_OPACITY)
mel.recompile_material(m); assert lib.save_loaded_asset(m,False)
u.log('COURSE_SMOKE_SAVED')
