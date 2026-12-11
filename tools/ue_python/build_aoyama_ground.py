"""Bake the deterministic, distance-filtered Aoyama verge / rough grass surface."""
import unreal as u

lib=u.MaterialEditingLibrary
path="/Game/Spike/Materials/M_AoyamaGround"
ml=u.EditorAssetLibrary
mat=ml.load_asset(path) if ml.does_asset_exist(path) else u.AssetToolsHelpers.get_asset_tools().create_asset(
    "M_AoyamaGround","/Game/Spike/Materials",u.Material,u.MaterialFactoryNew())
assert mat
lib.delete_all_material_expressions(mat)
color=lib.create_material_expression(mat,u.MaterialExpressionVertexColor,-520,-100)
coord=lib.create_material_expression(mat,u.MaterialExpressionTextureCoordinate,-520,80)
shade=lib.create_material_expression(mat,u.MaterialExpressionCustom,-230,30)
shade.set_editor_property("output_type",u.CustomMaterialOutputType.CMOT_FLOAT3)
instruct=[]
for field in ("Tint","UVm"):
    obj=u.CustomInput()
    obj.set_editor_property("input_name",field)
    instruct.append(obj)
shade.set_editor_property("inputs",instruct)
shade.set_editor_property("code",'''
struct TurfLayer
{
    float Hash(float2 Cell) {
        float3 H=frac(float3(Cell.xyx)*float3(.1031,.1030,.0973));
        H += dot(H,H.yzx+33.33);
        return frac((H.x+H.y)*H.z);
    }
    float Noise(float2 P) {
        float2 I=floor(P), S=frac(P);
        S=S*S*(3.-2.*S);
        return lerp(lerp(Hash(I),Hash(I+float2(1.,0.)),S.x),
                    lerp(Hash(I+float2(0.,1.)),Hash(I+1.),S.x),S.y);
    }
};
TurfLayer L;
float Footprint=max(length(ddx(UVm)),length(ddy(UVm)));
float Broad=L.Noise(UVm*0.28+17.29);
float Tuft=L.Noise(UVm*1.28+10.42);
float Grains=L.Noise(UVm*10.1+33.16);
float AA=(1.0-smoothstep(.16,.72,Footprint));
float FineAA=(1.0-smoothstep(.027,.09,Footprint));
float Shade=0.88+Broad*.23+(Tuft-.5)*.22*AA+(Grains-.5)*.18*FineAA;
float3 TurfColor=Tint.rgb*Shade;
float Dust=smoothstep(.63,.92,Broad)*Tuft*.08*AA;
return lerp(TurfColor,TurfColor*float3(1.28,1.02,.68),Dust);
''')
assert lib.connect_material_expressions(color,"",shade,"Tint")
assert lib.connect_material_expressions(coord,"",shade,"UVm")
assert lib.connect_material_property(shade,"",u.MaterialProperty.MP_BASE_COLOR)
for i,(prop,value) in enumerate((
    (u.MaterialProperty.MP_ROUGHNESS,.97),(u.MaterialProperty.MP_SPECULAR,.24),
    (u.MaterialProperty.MP_METALLIC,0.))):
    n=lib.create_material_expression(mat,u.MaterialExpressionConstant,-215,260+i*95)
    n.set_editor_property("r",value)
    assert lib.connect_material_property(n,"",prop)
lib.recompile_material(mat)
assert ml.save_loaded_asset(mat,False)
u.log("AOYAMA_GROUND_MATERIAL_SAVED")
