"""Cook the cabin's carbon, painted metal, fabric and matte polymer finish."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import unreal as u
m=u.MaterialEditingLibrary
folder='/Game/Spike/Materials'
name='M_GT3CabinStable'
path=f'{folder}/{name}'
if u.EditorAssetLibrary.does_asset_exist(path):
    mat=u.EditorAssetLibrary.load_asset(path)
    m.delete_all_material_expressions(mat)
else:
    mat=u.AssetToolsHelpers.get_asset_tools().create_asset(name,folder,u.Material,u.MaterialFactoryNew())
mat.set_editor_property('two_sided',True)
vc=m.create_material_expression(mat,u.MaterialExpressionVertexColor,-650,-60)
uv=m.create_material_expression(mat,u.MaterialExpressionTextureCoordinate,-650,80)
c=m.create_material_expression(mat,u.MaterialExpressionCustom,-330,-50)
c.set_editor_property('output_type',u.CustomMaterialOutputType.CMOT_FLOAT4)
inputs=[]
for key in ('Paint','UVCm','SurfaceAlpha'):
    n=u.CustomInput()
    n.set_editor_property('input_name',key)
    inputs.append(n)
c.set_editor_property('inputs',inputs)
c.set_editor_property('code',"""
float rough=SurfaceAlpha;
float carbon=1.0-step(.0018,abs(rough-215.0/255.0));
float fabric=1.0-step(.0018,abs(rough-240.0/255.0));
// Two crossing thread families, in cm. Smooth bias changes over the
// two-over/two-under repeat rather than aliased binary thread masks.
float2 p=float2(UVCm.x+UVCm.y,UVCm.x-UVCm.y)*1.24;
float fw=max(length(ddx(p)),length(ddy(p)));
float weaveAA=1.0-smoothstep(.15,.48,fw);
float2 tow=cos(p*6.283185);
float lift=sin((p.x-p.y)*1.570796);
float twill=lerp(tow.x,tow.y,.5+.46*lift);
float weave=(.62*twill+.38*lift)*weaveAA;
float2 grain=UVCm*float2(2.05,2.65);
float grainRate=max(length(ddx(grain)),length(ddy(grain)));
float grainAA=1.0-smoothstep(.10,.36,grainRate);
float thread=sin(grain.x*6.283185)*sin(grain.y*6.283185)*grainAA;
float3 col=Paint.rgb*(1.+carbon*weave*.23+fabric*thread*.115);
rough=lerp(max(rough,.36),.54+weave*.055,carbon);
rough=lerp(rough,.91+.035*thread,fabric);
return float4(col,rough);
""")
assert m.connect_material_expressions(vc,'',c,'Paint')
assert m.connect_material_expressions(uv,'',c,'UVCm')
assert m.connect_material_expressions(vc,'A',c,'SurfaceAlpha')
rgb=m.create_material_expression(mat,u.MaterialExpressionComponentMask,20,-70)
rgb.set_editor_property('r',True); rgb.set_editor_property('g',True)
rgb.set_editor_property('b',True); rgb.set_editor_property('a',False)
assert m.connect_material_expressions(c,'',rgb,'')
assert m.connect_material_property(rgb,'',u.MaterialProperty.MP_BASE_COLOR)
# The movable cab cannot use a baked GI map. Approximate sky return from
# the openings using the lit-side geometric normal. Only the cabin finish
# receives this term. No light actor, exposure adjustment or display boost.
normal=m.create_material_expression(mat,u.MaterialExpressionPixelNormalWS,0,-420)
eye=m.create_material_expression(mat,u.MaterialExpressionCameraVectorWS,0,-555)
bounce=m.create_material_expression(mat,u.MaterialExpressionCustom,260,-190)
bounce.set_editor_property('output_type',u.CustomMaterialOutputType.CMOT_FLOAT3)
inputs=[]
for key in ('TrimColor','Facing','ViewDir','Finish'):
    inp=u.CustomInput()
    inp.set_editor_property('input_name',key)
    inputs.append(inp)
bounce.set_editor_property('inputs',inputs)
bounce.set_editor_property('code',"""
float sky=saturate(.5+.5*Facing.z);
float3 hemi=lerp(float3(.155,.144,.137),float3(1.03,1.085,1.17),sky*sky);
// The printed switch film is the only backlit finish. The cloth
// returns a broad soft edge through its fibres instead of metallic shine.
float legend=1.-step(.0018,abs(Finish-19./255.));
float cloth=1.-step(.0018,abs(Finish-240./255.));
float carbon=1.-step(.0018,abs(Finish-215./255.));
float edge=pow(1.-saturate(abs(dot(ViewDir,Facing))),3.);
float3 soft=cloth*(.006+.023*edge)+carbon*(.003+.014*edge);
return hemi*TrimColor/(1.+3.85*TrimColor)+soft+legend*TrimColor*.82;
""")
assert m.connect_material_expressions(rgb,'',bounce,'TrimColor')
assert m.connect_material_expressions(normal,'',bounce,'Facing')
assert m.connect_material_expressions(eye,'',bounce,'ViewDir')
assert m.connect_material_expressions(vc,'A',bounce,'Finish')
assert m.connect_material_property(bounce,'',u.MaterialProperty.MP_EMISSIVE_COLOR)
mask=m.create_material_expression(mat,u.MaterialExpressionComponentMask,20,80)
mask.set_editor_property('r',False); mask.set_editor_property('g',False)
mask.set_editor_property('b',False); mask.set_editor_property('a',True)
assert m.connect_material_expressions(c,'',mask,'')
assert m.connect_material_property(mask,'',u.MaterialProperty.MP_ROUGHNESS)
# Only the dedicated bolt/rail/switch alloy finishes are conductive.
# Helmet paint (103-114), rubber, powder coat and fabric stay dielectric.
alloy=m.create_material_expression(mat,u.MaterialExpressionCustom,20,220)
alloy.set_editor_property('output_type',u.CustomMaterialOutputType.CMOT_FLOAT1)
slot=u.CustomInput()
slot.set_editor_property('input_name','Finish')
alloy.set_editor_property('inputs',[slot])
alloy.set_editor_property('code','return .72*step(114.5,Finish*255.)*(1.-step(131.5,Finish*255.));')
assert m.connect_material_expressions(vc,'A',alloy,'Finish')
assert m.connect_material_property(alloy,'',u.MaterialProperty.MP_METALLIC)
spec=m.create_material_expression(mat,u.MaterialExpressionConstant,40,300)
spec.set_editor_property('r',.28)
assert m.connect_material_property(spec,'',u.MaterialProperty.MP_SPECULAR)
m.recompile_material(mat)
assert u.EditorAssetLibrary.save_loaded_asset(mat,False)
u.log('GT3_CABIN_SURFACES_SAVED')
