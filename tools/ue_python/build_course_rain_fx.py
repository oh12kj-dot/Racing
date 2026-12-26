"""Author M_CourseLensDrops (rain on a trackside camera) and M_CourseBrakeGlow (hot disc) (editor only).
Both are functions of the parameters the app passes in; no Time node. Presentation only."""
import unreal as u
mel=u.MaterialEditingLibrary; lib=u.EditorAssetLibrary
folder='/Game/Spike/Materials'
def material(name):
    path=f'{folder}/{name}'
    if lib.does_asset_exist(path):
        m=lib.load_asset(path); mel.delete_all_material_expressions(m); return m
    return u.AssetToolsHelpers.get_asset_tools().create_asset(name,folder,u.Material,u.MaterialFactoryNew())
def expr(m,cls,x,y,**kw):
    e=mel.create_material_expression(m,cls,x,y)
    for k,v in kw.items(): e.set_editor_property(k,v)
    return e
def custom(m,code,pins):
    e=expr(m,u.MaterialExpressionCustom,-250,0,code=code,output_type=u.CustomMaterialOutputType.CMOT_FLOAT3)
    ins=[]
    for k,_,_ in pins:
        i=u.CustomInput(); i.set_editor_property('input_name',k); ins.append(i)
    e.set_editor_property('inputs',ins)
    for k,src,slot in pins: assert mel.connect_material_expressions(src,slot,e,k),k
    return e
def scalar(m,k,v,y): return expr(m,u.MaterialExpressionScalarParameter,-800,y,parameter_name=k,default_value=v)

m=material('M_CourseLensDrops')
m.set_editor_property('material_domain',u.MaterialDomain.MD_POST_PROCESS)
m.set_editor_property('blendable_location',u.BlendableLocation.BL_SCENE_COLOR_AFTER_TONEMAPPING)
scene=expr(m,u.MaterialExpressionSceneTexture,-800,-200,scene_texture_id=u.SceneTextureId.PPI_POST_PROCESS_INPUT0)
c=custom(m,'''
struct FN { static float4 H(float2 p){ float4 q=frac(p.xyxy*float4(.1031,.1030,.0973,.1099)); q+=dot(q,q.wzxy+33.33); return frac((q.xxyz+q.yzzw)*q.zywx); } };
float2 V=GetViewportUV(Parameters);
float Asp=View.ViewSizeAndInvSize.x*View.ViewSizeAndInvSize.w;
float2 P=V*float2(Asp,1.);
float Rim=smoothstep(.22,.80,length((V-.5)*float2(1.75,1.55)));   // the middle belongs to the cars
float2 Off=0; float Cover=0,Shade=0;
for(int L=0;L<2;++L)
{
    float S=L==0?5.:9.;
    float2 Base=floor(P*S);
    // A drop (radius up to .19 of a cell, its centre .28 to .72) stays in its own cell and only ever runs down
    // into the next one, so this cell and the one above it hold everything that can reach this pixel.
    for(int I=1;I>=0;--I)
    {
        float2 Cell=Base-float2(0,I);
        float4 A=FN::H(Cell+float2(Rig*17.+L*131.,Rig*7.3));
        float Span=11.+9.*A.w,Beat=Clock/Span+A.z,Turn=floor(Beat),Age=Beat-Turn;
        float4 B=FN::H(Cell+float2(Turn*3.7+Rig*17.+L*57.,Turn*1.9+91.));
        if(B.x>lerp(.05,.60,Rim)) continue;
        float2 C=(Cell+.28+.44*B.yz)/S;
        float R=(.10+.09*B.w*B.w)/S;
        float Run=B.w>.62 ? pow(saturate((Age-.45)/.5),2.)*.55 : 0.;     // the large ones slide down and leave a tail
        C.y+=Run/S;
        float2 D=(P-C)/R;
        if(D.y<0.) D.y/=1.+Run*3.2;
        D.x*=1.+.18*sin(D.y*2.3+A.x*6.);
        float K=smoothstep(1.,.62,length(D))*smoothstep(0.,.012,Age)*(1.-smoothstep(.93,1.,Age))*lerp(.55,1.,Rim);
        Off=lerp(Off,-D*R*1.9,K); Cover=max(Cover,K);
        Shade=lerp(Shade,-D.y*.13-.05*dot(D,D),K);
    }
}
float3 Clean=Scene.rgb;
if(Cover<.004) return Clean;
// Far out of focus: a drop shows a small, soft, upside-down picture.
float2 W=Off/float2(Asp,1.),Q=float2(.0042/Asp,.0042);
float3 Soft=0;
for(int N=0;N<6;++N)
{
    float2 T=float2(cos(N*1.0472),sin(N*1.0472))*Q*(N%2==0?1.:1.9);
    Soft+=SceneTextureLookup(ViewportUVToSceneTextureUV(saturate(V+W+T),14),14,false).rgb;
}
return lerp(Clean,saturate(Soft/6.*(1.+Shade)+.012),Cover*.82);
''',[('Scene',scene,'Color'),('Rig',scalar(m,'Rig',0.,0),''),('Clock',scalar(m,'RainTime',0.,120),'')])
assert mel.connect_material_property(c,'',u.MaterialProperty.MP_EMISSIVE_COLOR)
mel.recompile_material(m); assert lib.save_loaded_asset(m,False)

m=material('M_CourseBrakeGlow')
m.set_editor_property('blend_mode',u.BlendMode.BLEND_ADDITIVE)
m.set_editor_property('shading_model',u.MaterialShadingModel.MSM_UNLIT)
m.set_editor_property('two_sided',True)
uv=expr(m,u.MaterialExpressionTextureCoordinate,-800,-200)
c=custom(m,'''
float r=UV.x,a=UV.y*6.2831853;                                 // 0 at the hat, 1 at the rim
float Pad=exp(-pow((r-.56)/.25,2.));                            // the pads heat the middle of the band most
float Ridge=1.+.05*sin(r*46.)+.035*sin(a*2.+r*5.)+.03*sin(a*5.);
float T=Glow*(.58+.42*Pad)*Ridge;
float3 Red=float3(.85,.030,.002),Orange=float3(1.,.27,.030),Yellow=float3(1.,.55,.14);
float3 C=lerp(Red,Orange,smoothstep(.35,.95,T));
C=lerp(C,Yellow,smoothstep(1.02,1.35,T*Hot));
return C*Gain*pow(max(T,0.),2.2)*smoothstep(0.,.06,r)*(1.-smoothstep(.95,1.,r));
''',[('UV',uv,''),('Glow',scalar(m,'Glow',0.,0),''),('Hot',scalar(m,'Hot',1.,120),''),('Gain',scalar(m,'Gain',9.,240),'')])
assert mel.connect_material_property(c,'',u.MaterialProperty.MP_EMISSIVE_COLOR)
mel.recompile_material(m); assert lib.save_loaded_asset(m,False)
u.log('COURSE_RAIN_FX_SAVED')
