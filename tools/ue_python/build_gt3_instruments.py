"""Author the dynamic analogue-to-digital GT3 telemetry screen."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import unreal as u
mel=u.MaterialEditingLibrary
folder='/Game/Spike/Instruments'
name='M_GT3Instruments'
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
names=['UV','Speed','Rpm','Gas','Brake']
inputs=[]
for j,k in enumerate(names):
    i=u.CustomInput()
    i.set_editor_property('input_name',k)
    inputs.append(i)
    if j:
        p=mel.create_material_expression(mat,u.MaterialExpressionScalarParameter,-650,j*85)
        p.set_editor_property('parameter_name',k)
        p.set_editor_property('default_value',0.)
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
        const int keys[63]={
            17,18,20,24,20,18,17, 17,27,21,21,17,17,17, 1,1,2,4,8,16,16,
            17,17,17,31,17,17,17, 30,17,17,30,20,18,17, 30,17,17,30,16,16,16,
            31,4,4,4,4,4,4, 30,17,17,30,17,17,30, 14,17,16,23,17,17,14
        };
        row=keys[ch*7+q.y];
        return (row >> (4-q.x)) & 1;
    }
};
FScreen s;
float2 p=UV;
float aa=clamp(max(fwidth(p.x),fwidth(p.y))*.50,.002,.019);
float3 outc=float3(.006,.013,.018);
for(int j=0;j<12;++j)
{
    float x=.062+j*.0796;
    float show=s.box(p,float2(x,.139),float2(.034,.055),aa);
    float on=step((j+.45)/12.0,Rpm);
    float3 col=j<8?float3(.055,.65,.32):(j<10?float3(.96,.45,.054):float3(1.15,.105,.04));
    outc+=show*lerp(col*.13,col,on);
}
float sp=floor(clamp(Speed,0,399)+.5);
for(int j=0;j<3;++j)
{
    float dv=j==0 ? floor(sp/100) : (j==1 ? floor(fmod(sp,100)/10) : fmod(sp,10));
    if(j==2 || sp>= (j==0 ? 100 : 10))
        outc+=float3(.73,1.0,1.19)*s.digit((p-float2(.069+j*.173,.283))/float2(.16,.455),int(dv),aa*3.0);
}
float lbl=0;
for(int j=0;j<4;++j)
    lbl+=s.glyph((p-float2(.18+j*.061,.802))/float2(.05,.114),j);
outc+=lbl*float3(.27,.54,.67);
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
u.log('GT3_INSTRUMENTS_MATERIAL_SAVED')
