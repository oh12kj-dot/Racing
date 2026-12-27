"""One cooked card material: road spray, lockups, windscreen beading. No external assets."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import unreal as u

root="/Game/Spike/Materials"
name="M_RaceSoftPuff"
lib=u.MaterialEditingLibrary
asset=u.EditorAssetLibrary.load_asset(f"{root}/{name}") if u.EditorAssetLibrary.does_asset_exist(f"{root}/{name}") else \
    u.AssetToolsHelpers.get_asset_tools().create_asset(name,root,u.Material,u.MaterialFactoryNew())
lib.delete_all_material_expressions(asset)
asset.set_editor_property("blend_mode",u.BlendMode.BLEND_TRANSLUCENT)
asset.set_editor_property("two_sided",True)
asset.set_editor_property("shading_model",u.MaterialShadingModel.MSM_UNLIT)
def expr(cls, x, y, **kw):
    e=lib.create_material_expression(asset,cls,x,y)
    for k,v in kw.items(): e.set_editor_property(k,v)
    return e
uv=expr(u.MaterialExpressionTextureCoordinate,-600,-85)
color=expr(u.MaterialExpressionVertexColor,-600,30)
glass=expr(u.MaterialExpressionScalarParameter,-600,145,parameter_name="GlassBead",default_value=0.)
# Translucent depth fade is important when the lowest side of a sprite intersects asphalt.
fade=expr(u.MaterialExpressionDepthFade,-365,240,fade_distance_default=18.)
def fn(code,out,y,inputs):
    e=expr(u.MaterialExpressionCustom,-180,y,code=code,output_type=out)
    names=[]
    for label,_,_ in inputs:
        i=u.CustomInput(); i.set_editor_property("input_name",label); names.append(i)
    e.set_editor_property("inputs",names)
    for label,source,slot in inputs:
        assert lib.connect_material_expressions(source,slot,e,label),label
    return e
opacity=fn("""
float2 p=2.0*UV-1.0;
float radius=length(p);
float fray=sin(p.x*14.1+p.y*8.7)*sin(p.y*10.0-p.x*6.0)*.12+
           sin(p.y*23.0+p.x*18.0)*.045;
float fog=pow(saturate((1-radius+fray)*.98),1.55)*lerp(.72,1,saturate(p.y*.5+.5));
float bead=(.28*(1-smoothstep(.55,.90,radius)) +
           .62*smoothstep(.46,.71,radius)*(1-smoothstep(.72,.99,radius)));
float streak=pow(saturate(1-abs(p.x)),1.35)*smoothstep(0.0,.25,UV.y)*(1-smoothstep(.50,1.,UV.y));
return TintA * (Glass>2.5 ? streak : Glass>1.5 ? .97 : lerp(fog*Fade,bead,saturate(Glass)));
""",u.CustomMaterialOutputType.CMOT_FLOAT1,-120,[("UV",uv,""),("TintA",color,"A"),("Fade",fade,""),("Glass",glass,"")])
rgb=fn("""
float2 p=2.0*UV-1.0;
float h=length(p-float2(-.37,-.41));
float peak=.85*(1-smoothstep(.075,.26,h));
float edge=smoothstep(.55,.82,length(p));
float3 bead=Tint*lerp(.24,.64,edge)+peak*float3(.62,.73,.8);
return Glass>1.5 ? Tint : lerp(Tint,bead,saturate(Glass));
""",u.CustomMaterialOutputType.CMOT_FLOAT3,90,[("UV",uv,""),("Tint",color,""),("Glass",glass,"")])
assert lib.connect_material_property(rgb,"",u.MaterialProperty.MP_EMISSIVE_COLOR)
assert lib.connect_material_property(opacity,"",u.MaterialProperty.MP_OPACITY)
lib.recompile_material(asset)
assert u.EditorAssetLibrary.save_loaded_asset(asset,False)
