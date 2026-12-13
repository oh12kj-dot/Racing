"""Cook the cabin's carbon, painted metal, fabric and matte polymer finish."""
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
// Continuous weave and pixel-footprint filtering. A discontinuous floor/frac
// pattern under a narrow highlight shimmers on the moving cockpit camera.
float2 p=UVCm*1.55;
float fw=max(length(ddx(p)),length(ddy(p)));
float weaveAA=1.0-smoothstep(.115,.40,fw);
float2 stripe=cos(p*6.283185);
float weave=(stripe.x*stripe.y+.55*cos((p.x+p.y)*3.141593))*weaveAA;
float2 grain=UVCm*float2(2.05,2.65);
float thread=sin(grain.x*6.283185)*sin(grain.y*6.283185);
float grainRate=max(length(ddx(grain)),length(ddy(grain)));
float grainAA=1.0-smoothstep(.10,.34,grainRate);
float3 col=Paint.rgb*lerp(1.0,1.0+weave*.065,carbon)*lerp(1.0,1.0+thread*.055*grainAA,fabric);
rough=lerp(max(rough,.36),.63+weave*.019,carbon);
rough=lerp(rough,.89,fabric);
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
# Simulate the skylight bounced from floor and door liners when the forward
# renderer cannot integrate the enclosed cockpit. Preserve dye and weave;
# clamp the peak below .022 linear so pale gloves and LEDs cannot bloom.
bounce=m.create_material_expression(mat,u.MaterialExpressionCustom,260,-190)
bounce.set_editor_property('output_type',u.CustomMaterialOutputType.CMOT_FLOAT3)
base=u.CustomInput()
base.set_editor_property('input_name','TrimColor')
bounce.set_editor_property('inputs',[base])
bounce.set_editor_property('code','return TrimColor * float3(.159,.165,.177) / (1.0 + 8.3 * TrimColor);')
assert m.connect_material_expressions(rgb,'',bounce,'TrimColor')
assert m.connect_material_property(bounce,'',u.MaterialProperty.MP_EMISSIVE_COLOR)
mask=m.create_material_expression(mat,u.MaterialExpressionComponentMask,20,80)
mask.set_editor_property('r',False); mask.set_editor_property('g',False)
mask.set_editor_property('b',False); mask.set_editor_property('a',True)
assert m.connect_material_expressions(c,'',mask,'')
assert m.connect_material_property(mask,'',u.MaterialProperty.MP_ROUGHNESS)
v=m.create_material_expression(mat,u.MaterialExpressionConstant,40,190)
v.set_editor_property('r',.04)
assert m.connect_material_property(v,'',u.MaterialProperty.MP_METALLIC)
spec=m.create_material_expression(mat,u.MaterialExpressionConstant,40,300)
spec.set_editor_property('r',.28)
assert m.connect_material_property(spec,'',u.MaterialProperty.MP_SPECULAR)
m.recompile_material(mat)
assert u.EditorAssetLibrary.save_loaded_asset(mat,False)
u.log('GT3_CABIN_SURFACES_SAVED')
