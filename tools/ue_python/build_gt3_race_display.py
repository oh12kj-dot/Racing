"""Author the dynamic analogue-to-digital GT3 telemetry screen."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import unreal as u
mel=u.MaterialEditingLibrary
folder='/Game/Spike/RaceDisplay'
name='M_GT3RaceDisplay'
path=f'{folder}/{name}'
if u.EditorAssetLibrary.does_asset_exist(path):
    mat=u.EditorAssetLibrary.load_asset(path)
    mel.delete_all_material_expressions(mat)
else:
    mat=u.AssetToolsHelpers.get_asset_tools().create_asset(name,folder,u.Material,u.MaterialFactoryNew())
mat.set_editor_property('shading_model',u.MaterialShadingModel.MSM_UNLIT)
mat.set_editor_property('two_sided',True)
uv=mel.create_material_expression(mat,u.MaterialExpressionTextureCoordinate,-650,-160)
custom=mel.create_material_expression(mat,u.MaterialExpressionCustom,-270,0)
custom.set_editor_property('output_type',u.CustomMaterialOutputType.CMOT_FLOAT3)
nodes=[uv]
names=['UV','Speed','Rpm','Gas','Brake','Gear','ClusterStyle']
inputs=[]
for j,k in enumerate(names):
    i=u.CustomInput()
    i.set_editor_property('input_name',k)
    inputs.append(i)
    if j:
        p=mel.create_material_expression(mat,u.MaterialExpressionScalarParameter,-650,j*85)
        p.set_editor_property('parameter_name',k)
        p.set_editor_property('default_value',-99. if k=='Gear' else 0.)
        nodes.append(p)
custom.set_editor_property('inputs',inputs)
custom.set_editor_property('code',"""
struct FScreen
{
    float box(float2 p,float2 c,float2 h,float aa)
    {
        float2 d=abs(p-c)-h;
        return 1.0-smoothstep(-aa,aa,max(d.x,d.y));
    }
    float digit(float2 p,int d,float aa)
    {
        const int map[10]={63,6,91,79,102,109,125,7,127,111};
        int m=map[clamp(d,0,9)];
        float z=0;
        if(m&1) z=max(z,box(p,float2(.50,.11),float2(.32,.063),aa));
        if(m&2) z=max(z,box(p,float2(.83,.30),float2(.07,.147),aa));
        if(m&4) z=max(z,box(p,float2(.83,.70),float2(.07,.147),aa));
        if(m&8) z=max(z,box(p,float2(.50,.89),float2(.32,.063),aa));
        if(m&16) z=max(z,box(p,float2(.17,.70),float2(.07,.147),aa));
        if(m&32) z=max(z,box(p,float2(.17,.30),float2(.07,.147),aa));
        if(m&64) z=max(z,box(p,float2(.50,.50),float2(.32,.063),aa));
        return z;
    }
    float glyph(float2 p,int ch)
    {
        if(any(p<0)||any(p>=1)) return 0;
        int2 q=int2(floor(p*float2(5,7)));
        int row=0;
        const int keys[70]={
            17,18,20,24,20,18,17, 17,27,21,21,17,17,17, 1,1,2,4,8,16,16,
            17,17,17,31,17,17,17, 30,17,17,30,20,18,17, 30,17,17,30,16,16,16,
            31,4,4,4,4,4,4, 30,17,17,30,17,17,30, 14,17,16,23,17,17,14, 17,25,21,19,17,17,17
        };
        row=keys[ch*7+q.y];
        return (row >> (4-q.x)) & 1;
    }
};
FScreen s;
float2 p=UV;
float aa=clamp(max(fwidth(p.x),fwidth(p.y))*.50,.002,.019);
// Different instrument-cluster palettes, with the same live data and
// high-contrast glyphs. No decorative numbers or simulated sensor values.
int layout=clamp(int(round(ClusterStyle)),0,4);
const float3 accent[5]={float3(.25,.96,.61),float3(.15,.51,.92),float3(.12,.76,.96),
                       float3(.39,.52,.96),float3(1.,.72,.09)};
float3 ink=accent[layout];
float3 outc=float3(.006,.013,.018)+ink*.017*(1.-p.y);
float frame=s.box(p,float2(.516,.58),float2(.107,.343),aa)
           -s.box(p,float2(.516,.58),float2(.097,.325),aa);
float rule=s.box(p,float2(.193,.742),float2(.159,.006),aa)
          +s.box(p,float2(.81,.569),float2(.15,.005),aa);
outc+=ink*(.39*frame+.37*rule);
outc+=ink*.22*s.box(p,float2(.50,.946),float2(.47,.009),aa);

for(int j=0;j<12;++j)
{
    float x=.062+j*.0796;
    float show=s.box(p,float2(x,.139),float2(.034,.055),aa);
    float on=step((j+.45)/12.0,Rpm);
    float3 col=j<8?float3(.055,.65,.32):(j<10?float3(.96,.45,.054):float3(1.15,.105,.04));
    float bar=s.box(p,float2(x,.139),float2(.027,.041),aa);
    outc+=show*lerp(col*.09,col*.65,on)+bar*col*on*.47;
    float tick=s.box(p,float2(x,.049),float2(.004,.009+.009*(j%3==0)),aa);
    outc+=tick*ink*.65;
}
float sp=floor(clamp(Speed,0,399)+.5);
for(int j=0;j<3;++j)
{
    float dv=j==0 ? floor(sp/100) : (j==1 ? floor(fmod(sp,100)/10) : fmod(sp,10));
    if(j==2 || sp>= (j==0 ? 100 : 10))
        outc+=float3(.73,1.0,1.19)*s.digit((p-float2(.025+j*.113,.36))/float2(.105,.345),int(dv),aa*3.0);
}
float2 gp=(p-float2(.427,.278))/float2(.18,.594);
float g=round(Gear);
outc+=s.box(p,float2(.516,.58),float2(.103,.326),aa)*float3(.012,.021,.026);
float gd=g==0 ? s.glyph(gp*1.45-.225,9) : (g==-1 ? s.glyph(gp*1.45-.225,4)
    : (g>0 && g<=9 ? s.digit(gp,int(g),aa*2.4) :
       s.box(gp,float2(.50,.50),float2(.28,.027),aa)));
outc+=gd*float3(1.21,1.26,1.22);
float lbl=0;
for(int j=0;j<4;++j)
    lbl+=s.glyph((p-float2(.076+j*.05,.785))/float2(.044,.115),j);
outc+=lbl*lerp(ink,float3(.86,.93,.98),.29);
for(int j=0;j<3;++j)
{
    int ga[3]={6,3,4};
    int br[3]={7,4,0};
    outc+=s.glyph((p-float2(.666+j*.069,.315))/float2(.054,.114),ga[j])*float3(.39,.84,.61);
    outc+=s.glyph((p-float2(.666+j*.069,.601))/float2(.054,.114),br[j])*float3(.92,.42,.26);
}
for(int j=0;j<6;++j)
{
    float x=.673+j*.048;
    float gas=s.box(p,float2(x,.484),float2(.018,.025),aa);
    float brake=s.box(p,float2(x,.781),float2(.018,.025),aa);
    outc+=gas*float3(.052,.62,.29)*lerp(.10,1.,step((j+.43)/6.,Gas));
    outc+=brake*float3(.95,.15,.064)*lerp(.10,1.,step((j+.43)/6.,Brake));
}
return outc;
""")
for node,key in zip(nodes,names):
    assert mel.connect_material_expressions(node,'',custom,key)
assert mel.connect_material_property(custom,'',u.MaterialProperty.MP_EMISSIVE_COLOR)
mel.recompile_material(mat)
assert u.EditorAssetLibrary.save_loaded_asset(mat,False)
u.log('GT3_RACE_DISPLAY_SAVED')
