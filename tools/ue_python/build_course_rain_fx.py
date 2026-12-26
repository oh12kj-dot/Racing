"""Author M_CourseLensDrops (rain on a trackside camera) and M_CourseBrakeGlow (hot disc) (editor only).
Both are functions of the parameters the app passes in; no Time node. Presentation only."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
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
# The wheel turns but the pattern must not: the angle is taken in the world, about the middle of the ring.
place=expr(m,u.MaterialExpressionWorldPosition,-1100,400,world_position_shader_offset=u.WorldPositionIncludedOffsets.WPT_CAMERA_RELATIVE)
hub=expr(m,u.MaterialExpressionObjectPositionWS,-1100,520,origin_type=u.PositionOrigin.CAMERA_RELATIVE)
arm=expr(m,u.MaterialExpressionSubtract,-800,440)
assert mel.connect_material_expressions(place,'',arm,'A') and mel.connect_material_expressions(hub,'',arm,'B')
right=expr(m,u.MaterialExpressionConstant3Vector,-1100,640,constant=u.LinearColor(0,1,0,0))
axle=expr(m,u.MaterialExpressionTransform,-800,640,transform_source_type=u.MaterialVectorCoordTransformSource.TRANSFORMSOURCE_LOCAL,transform_type=u.MaterialVectorCoordTransform.TRANSFORM_WORLD)
assert mel.connect_material_expressions(right,'',axle,'')
c=custom(m,'''
float r=UV.x;                                                   // 0 at the hat, 1 at the rim
float3 Y=normalize(Axle),X=normalize(cross(Y,float3(0,0,1))),Z=cross(X,Y);  // right, forward, up
float a=atan2(dot(Arm,Z),dot(Arm,X));                           // from forward towards up; a wheel rolling ahead turns the other way
float Past=frac((Caliper-Half-a)/6.2831853);                    // 0 where the disc leaves the pads, rising with the turn
float Span=1.-Half/3.14159265;                                  // the open part; the rest is under the caliper
float Open=smoothstep(0.,.018,Past)*(1.-smoothstep(Span-.018,Span,Past));
float Arc=.68+.32*exp(-Past*4.5)+.045*sin(a*3.+.8)+.03*sin(a*7.+r*4.);
float Band=exp(-pow((r-.60)/.22,2.));                           // the pads heat the middle of the band most
float T=Glow*(.40+.60*Band)*Arc*(1.+.03*sin(r*46.));
float3 Red=float3(.85,.016,.001),Orange=float3(1.,.15,.012),Yellow=float3(1.,.42,.08);
float3 C=lerp(Red,Orange,smoothstep(.55,1.05,T));
C=lerp(C,Yellow,smoothstep(1.02,1.35,T*Hot));
return C*Gain*.85*pow(max(T,0.),2.2)*Open*smoothstep(.30,.46,r)*(1.-smoothstep(.79,.92,r));
''',[('UV',uv,''),('Glow',scalar(m,'Glow',0.,0),''),('Hot',scalar(m,'Hot',1.,120),''),('Gain',scalar(m,'Gain',9.,240),''),
    ('Caliper',scalar(m,'Caliper',1.5708,-440),''),('Half',scalar(m,'Half',.47,-320),''),('Arm',arm,''),('Axle',axle,'')])
assert mel.connect_material_property(c,'',u.MaterialProperty.MP_EMISSIVE_COLOR)
mel.recompile_material(m); assert lib.save_loaded_asset(m,False)
u.log('COURSE_RAIN_FX_SAVED')

# Water on the windscreen, seen from the seat. UV: centimetres on the glass (x from the car's left, y up).
# Each drop is a small lens: it shows the road and sky upside down, dark where it turns towards the roof.
# The wiper is solved per drop, so the glass is clear behind the blade and fills again with new, finer drops.
m=material('M_CourseScreenWater')
m.set_editor_property('blend_mode',u.BlendMode.BLEND_TRANSLUCENT)
m.set_editor_property('shading_model',u.MaterialShadingModel.MSM_UNLIT)
m.set_editor_property('two_sided',True)
def vector(k,y,v=(0,0,0,0)): return expr(m,u.MaterialExpressionVectorParameter,-800,y,parameter_name=k,default_value=u.LinearColor(*v))
uv=expr(m,u.MaterialExpressionTextureCoordinate,-800,-300)
water=custom(m,'''
struct FN
{
    float4 WA,WB; float2 RA,RB; float Mirror,Width,Clock,Beat;
    float4 H(float2 p){ float4 q=frac(p.xyxy*float4(.1031,.1030,.0973,.1099)); q+=dot(q,q.wzxy+33.33); return frac((q.xxyz+q.yzzw)*q.zywx); }
    float N(float2 p){ float2 i=floor(p),f=frac(p); f=f*f*(3.-2.*f); return lerp(lerp(H(i).x,H(i+float2(1,0)).x,f.x),lerp(H(i+float2(0,1)).x,H(i+1).x,f.x),f.y); }
    // x: seconds since a blade last passed this point, y: the number of that pass, z: distance from the arm's hub (0: never wiped)
    float3 Arm(float2 P,float4 W,float2 R)
    {
        float2 D=P-W.xy; if(Mirror>.5) D.x=Width-P.x-W.x;
        float L=length(D),A=atan2(D.y,D.x);
        if(L<=R.x || L>=R.y || A<=W.z || A>=W.w) return float3(1e4,0,0);
        float S=(A-W.z)/(W.w-W.z),F=(.5-sin(asin(1.-2.*S)/3.))*.5;      // inverse of the blade's smoothstep
        float K1=floor(Beat-F),K2=floor(Beat-1.+F);
        float T1=Beat-F-K1,T2=Beat-1.+F-K2;
        return T1<T2 ? float3(T1,2.*K1,L) : float3(T2,2.*K2+1.,L);
    }
    float3 Wiped(float2 P){ float3 A=Arm(P,WA,RA); if(RB.y>0.){ float3 B=Arm(P,WB,RB); if(B.x<A.x) A=float3(B.x,B.y+.5,B.z); } return A; }
};
FN Fn; Fn.WA=WipeA; Fn.WB=WipeB; Fn.RA=Reach.xy; Fn.RB=Reach.zw; Fn.Mirror=Pane.x; Fn.Width=Pane.y; Fn.Clock=Clock; Fn.Beat=Beat;
float Wind=saturate((Speed-8.)/45.);
float2 Off=0; float Cover=0,Dark=0;
float Px=max(length(ddx(UV)),length(ddy(UV)));             // a pixel, in centimetres
static const float Cells[6]={.42,.55,.83,1.24,2.1,4.3};
for(int L=0;L<6;++L)
{
    float S=Cells[L]*Grow,Rot=.35+L*1.07;
    float2x2 M=float2x2(cos(Rot),-sin(Rot),sin(Rot),cos(Rot));
    float2 P=mul(M,UV)/S,Cell=floor(P);
    float4 A=Fn.H(Cell+L*37.+Seed);
    float2 Rough=mul(Cell+.5,M)*S;
    float3 W=Fn.Wiped(Rough);
    float Since=W.x*Period,Turn=W.y;
    float Life=5.+7.*A.w;
    if(W.x>9e3){ float B=Clock/Life+A.z; Turn=floor(B); Since=(B-Turn)*Life; }
    float4 B=Fn.H(Cell+float2(Turn*5.3+L*91.+Seed,Turn*2.1+17.));
    // Fine drops come back at once, the large ones need the time a blade does not give them.
    float Fill=W.x>9e3 ? (L<3?.85:.60) : (L<2?.78:L==2?.55:L==3?.24:L==4?.06:0.);
    float Born=B.x/max(Fill,.001);
    if(Born>=1.) continue;
    float Age=Since-Born*(W.x>9e3?Life*.55:Period*.9);
    if(Age<0.) continue;
    float R=lerp(.10,.30,B.w*B.w*B.w)*(L>3?1.15:1.);                 // many small, few large
    float2 C=.36+.28*B.yz;
    float2 D=mul(P-Cell-C,M)/R;                                       // back to the axes of the glass
    float4 E=Fn.H(Cell*1.7+float2(L*13.+Turn,Seed+5.));
    float An=atan2(D.y,D.x);
    float Big=saturate((R*S-.10)/.25);
    float Edge=1.+Big*(.16*sin(An*2.+E.x*6.28)+.10*sin(An*3.+E.y*6.28))+.05*sin(An*5.+E.z*6.28);
    D.y/=1.+Big*(.25+.5*E.w);
    float Q=length(D)/Edge;
    float Soft=clamp(Px/(R*S)*1.4,.10,.9);
    float K=(1.-smoothstep(1.-Soft,1.,Q))*smoothstep(0.,.06,Age);
    if(W.x>9e3) K*=1.-smoothstep(.93,1.,Since/Life);
    K*=saturate(R*S/Px*.8);                                           // below a pixel it only tints
    if(K<=.002) continue;
    Off=lerp(Off,-D*(.35+.65*Q*Q),K);
    Dark=lerp(Dark,.10+.62*smoothstep(.55,1.,Q)*saturate(.62+.5*D.y/max(Q,.2)),K);
    Cover=max(Cover,K);
}
// Rivulets where no blade reaches, and the thin film a blade leaves for a moment.
float3 Me=Fn.Wiped(UV);
if(Me.x<9e3)
{
    float T=Me.x*Period,Line=Fn.N(float2(Me.z*7.,Me.y*3.1)),Fine=Fn.N(float2(Me.z*23.,Me.y*1.7+9.));
    float Film=exp(-T*7.)*smoothstep(.52,.80,Line*.65+Fine*.35)*smoothstep(0.,.02,T);
    Off+=float2(.10,-.16)*(Fine-.5)*Film; Dark=max(Dark,.10*Film); Cover=max(Cover,.55*Film);
}
else
{
    float Lane=floor(UV.x/7.5); float4 A=Fn.H(float2(Lane+Seed,3.));
    float X=(Lane+.25+.5*A.x)*7.5+1.1*(Fn.N(float2(UV.y*.16,Lane*9.+Seed))-.5)*2.+.35*(Fn.N(float2(UV.y*.7,Lane*5.))-.5);
    float Flow=Fn.N(float2(UV.y*.11+Clock*lerp(.35,-.9,Wind)*(.5+A.y),Lane*3.+Seed));
    float Wd=.10+.18*A.z*Fn.N(float2(UV.y*.5,Lane)),Q=(UV.x-X)/Wd;
    float K=step(A.w,.55)*(1.-smoothstep(.75,1.,abs(Q)))*smoothstep(.45,.60,Flow)*saturate(Wd/Px*.8);
    Off=lerp(Off,float2(-Q*.7,.15),K); Dark=lerp(Dark,.08+.5*smoothstep(.45,1.,abs(Q))*(Q>0.?1.:.35),K); Cover=max(Cover,K);
}
return float4(Off,Cover,Dark);
''',[('UV',uv,''),('Clock',scalar(m,'RainTime',0.,0),''),('Beat',scalar(m,'WipeBeat',0.,60),''),('Period',scalar(m,'WipePeriod',1.55,120),''),
     ('Speed',scalar(m,'SpeedMps',0.,180),''),('Seed',scalar(m,'Seed',0.,240),''),('Grow',scalar(m,'Grow',1.,1000),''),('WipeA',vector('WipeA',300),'RGBA'),('WipeB',vector('WipeB',500),'RGBA'),
     ('Reach',vector('Reach',700),'RGBA'),('Pane',vector('Pane',900),'RGBA')])
water.set_editor_property('output_type',u.CustomMaterialOutputType.CMOT_FLOAT4)
def mask(src,**ch):
    e=expr(m,u.MaterialExpressionComponentMask,100,0,**{k:k in ch for k in 'rgba'}); assert mel.connect_material_expressions(src,'',e,''); return e
def code(c,out,pins):
    e=custom(m,c,pins); e.set_editor_property('output_type',out); return e
off=mask(water,r=1,g=1); cover=mask(water,b=1); dark=mask(water,a=1)
screen=expr(m,u.MaterialExpressionScreenPosition,-800,1100)
# A drop bends the view by up to about 13 degrees: the picture inside it is upside down and nearly complete.
look=code('return clamp(V+float2(Off.x*.11,-Off.y*.19),.004,.996);',u.CustomMaterialOutputType.CMOT_FLOAT2,[('V',screen,'ViewportUV'),('Off',off,'')])
def scene(cls,where):
    e=expr(m,cls,300,0); assert mel.connect_material_expressions(where,'',e,'UVs') or mel.connect_material_expressions(where,'',e,'Coordinates') or mel.connect_material_expressions(where,'',e,'') ; return e
through=scene(u.MaterialExpressionSceneColor,look); far=scene(u.MaterialExpressionSceneDepth,look)
straight=expr(m,u.MaterialExpressionSceneColor,300,200)
rgb=code('''
// The bent ray left the glass long before the roof or the dashboard: those pixels are not what it sees.
float3 C=lerp(Straight,Through,smoothstep(250.,420.,Depth));
return max(C*(1.-Dark)*1.04,0.);
''',u.CustomMaterialOutputType.CMOT_FLOAT3,[('Through',through,''),('Straight',straight,''),('Depth',far,''),('Dark',dark,'')])
assert mel.connect_material_property(rgb,'',u.MaterialProperty.MP_EMISSIVE_COLOR)
# Trim right behind the glass (pillars, the lip of the dashboard) hides its water: only an open view shows drops.
behind=expr(m,u.MaterialExpressionSceneDepth,300,400); here=expr(m,u.MaterialExpressionPixelDepth,300,500)
seen=code('return Cover*smoothstep(18.,55.,Behind-Here);',u.CustomMaterialOutputType.CMOT_FLOAT1,[('Cover',cover,''),('Behind',behind,''),('Here',here,'')])
assert mel.connect_material_property(seen,'',u.MaterialProperty.MP_OPACITY)
mel.recompile_material(m); assert lib.save_loaded_asset(m,False)
