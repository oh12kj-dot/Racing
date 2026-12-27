"""Bake the Aoyama solid canopy's inexpensive filtered leaf shapes (no alpha cards)."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import unreal as u

lib=u.MaterialEditingLibrary
base="/Game/Spike/Materials"
ml=u.EditorAssetLibrary
tools=u.AssetToolsHelpers.get_asset_tools()

# The clock and wind of the venue, written by VenueMotion.h from the picture time (never engine time).
motion_path=f"{base}/MPC_VenueMotion"
motion=ml.load_asset(motion_path) if ml.does_asset_exist(motion_path) else tools.create_asset(
    "MPC_VenueMotion",base,u.MaterialParameterCollection,u.MaterialParameterCollectionFactoryNew())
assert motion
if {str(n) for n in motion.get_scalar_parameter_names()}!={"Seconds","PreviousSeconds"}:
    scalars=[]
    for key in ("Seconds","PreviousSeconds"):
        item=u.CollectionScalarParameter()
        item.set_editor_property("parameter_name",key)
        item.set_editor_property("default_value",0.)
        scalars.append(item)
    wind=u.CollectionVectorParameter()
    wind.set_editor_property("parameter_name","Wind")
    wind.set_editor_property("default_value",u.LinearColor(1.,0.,0.,0.))
    motion.set_editor_property("scalar_parameters",scalars)
    motion.set_editor_property("vector_parameters",[wind])
    assert ml.save_loaded_asset(motion,False)

def build(name,sway):
  path=f"{base}/{name}"
  mat=ml.load_asset(path) if ml.does_asset_exist(path) else u.AssetToolsHelpers.get_asset_tools().create_asset(
      name,base,u.Material,u.MaterialFactoryNew())
  assert mat
  lib.delete_all_material_expressions(mat)

  def exp(kind,x,y):
      return lib.create_material_expression(mat,kind,x,y)
  def custom(kind,x,y,names,code):
      n=exp(u.MaterialExpressionCustom,x,y)
      n.set_editor_property("output_type",kind)
      ins=[]
      for i in names:
          pin=u.CustomInput()
          pin.set_editor_property("input_name",i)
          ins.append(pin)
      n.set_editor_property("inputs",ins)
      n.set_editor_property("code",code)
      return n
  def link(source,target,pin):
      assert lib.connect_material_expressions(source,"",target,pin)

  coord=exp(u.MaterialExpressionTextureCoordinate,-680,-170)
  variation=custom(u.CustomMaterialOutputType.CMOT_FLOAT4,-460,-90,("UVm",),'''
struct Canopy
{
    float Hash(float2 Cell) {
        float3 H=frac(float3(Cell.xyx)*float3(.1031,.1030,.0973));
        H += dot(H,H.yzx+33.33);
        return frac((H.x+H.y)*H.z);
    }
    float3 Grad(float2 P) {
        float2 I=floor(P), F=frac(P), S=F*F*(3.-2.*F), D=6.*F*(1.-F);
        float A=Hash(I), B=Hash(I+float2(1.,0.)), C=Hash(I+float2(0.,1.)), D1=Hash(I+1.);
        float L0=lerp(A,B,S.x), L1=lerp(C,D1,S.x);
        return float3(lerp(L0,L1,S.y),D.x*lerp(B-A,D1-C,S.y),D.y*(L1-L0));
    }
};
Canopy L;
float Footprint=max(length(ddx(UVm)),length(ddy(UVm)));
float MacroAA=1.-smoothstep(.23,.95,Footprint);
float LeafAA=1.-smoothstep(.025,.12,Footprint);
float3 N=L.Grad(UVm*2.6);
float3 M=L.Grad(UVm*9.7+17.63);
float Crest=smoothstep(.36,.73,N.x);
float Value=lerp(1.,.53+.87*Crest,MacroAA)+.29*LeafAA*(M.x-.5);
float Tone=MacroAA*(Crest-.38);
float2 Gradient=clamp(N.yz*.33*MacroAA+M.yz*.32*LeafAA,-.74,.74);
return float4(Value,Tone,Gradient);
''')
  link(coord,variation,"UVm")
  tone=exp(u.MaterialExpressionVectorParameter,-640,45)
  tone.set_editor_property("parameter_name","BaseColor")
  tone.set_editor_property("default_value",u.LinearColor(.044,.081,.026,1.))
  col=custom(u.CustomMaterialOutputType.CMOT_FLOAT3,-110,-10,("Tint","Micro","Plant"),'''
float3 LeafTone=1.+Micro.y*float3(.29,.10,-.19);
return Tint.rgb*Plant.rgb*Micro.x*LeafTone;
''')
  link(tone,col,"Tint")
  link(variation,col,"Micro")
  link(exp(u.MaterialExpressionVertexColor,-640,120),col,"Plant")  # one colour per plant; white where a mesh has none
  assert lib.connect_material_property(col,"",u.MaterialProperty.MP_BASE_COLOR)
  normal=custom(u.CustomMaterialOutputType.CMOT_FLOAT3,-100,205,("Micro",),'''
return normalize(float3(Micro.z,Micro.w,1.));
''')
  link(variation,normal,"Micro")
  assert lib.connect_material_property(normal,"",u.MaterialProperty.MP_NORMAL)
  for i,(prop,v) in enumerate((
      (u.MaterialProperty.MP_ROUGHNESS,.97),(u.MaterialProperty.MP_SPECULAR,.18),
      (u.MaterialProperty.MP_METALLIC,0.))):
      n=exp(u.MaterialExpressionConstant,365,320+i*85)
      n.set_editor_property("r",v)
      assert lib.connect_material_property(n,"",prop)
  if sway:
    # Foliage leans and waves with the wind in proportion to its height above the root (UV1: metres, phase).
    # Weight 1 at 12 m; about 15 cm there, millimetres on shrubs, nothing at the root. Fades out 250..450 m
    # from the camera. The shadow pass stays still, so the cached shadows are never redrawn.
    def clock(key):
        n=exp(u.MaterialExpressionCollectionParameter,-1250,500)
        n.set_editor_property("collection",motion)
        n.set_editor_property("parameter_name",key)
        return n
    now=exp(u.MaterialExpressionPreviousFrameSwitch,-1000,520)
    assert lib.connect_material_expressions(clock("Seconds"),"",now,"Current Frame")
    assert lib.connect_material_expressions(clock("PreviousSeconds"),"",now,"Previous Frame")
    plant=exp(u.MaterialExpressionTextureCoordinate,-1000,640)
    plant.set_editor_property("coordinate_index",1)
    place=exp(u.MaterialExpressionWorldPosition,-1000,740)
    place.set_editor_property("world_position_shader_offset",u.WorldPositionIncludedOffsets.WPT_CAMERA_RELATIVE_NO_OFFSETS)
    offset=custom(u.CustomMaterialOutputType.CMOT_FLOAT3,-700,620,("Seconds","Plant","FromCamera","Wind"),'''
float Fade=1.-smoothstep(25000.,45000.,length(FromCamera));
float Weight=pow(saturate(Plant.x/12.),1.5);
float Phase=Plant.y;
float Along=.35+.45*sin(Seconds*.9+Phase)+.20*sin(Seconds*2.3+Phase*2.7+Plant.x*.35);
float Across=.28*sin(Seconds*1.4+Phase*1.7+Plant.x*.22);
return float3(Wind.xy*Along+float2(-Wind.y,Wind.x)*Across,0.)*(15.*Weight*Fade);
''')
    link(now,offset,"Seconds")
    link(plant,offset,"Plant")
    link(place,offset,"FromCamera")
    link(clock("Wind"),offset,"Wind")
    still=exp(u.MaterialExpressionConstant3Vector,-700,820)
    still.set_editor_property("constant",u.LinearColor(0.,0.,0.,0.))
    seen=exp(u.MaterialExpressionShadowReplace,-300,650)
    assert lib.connect_material_expressions(offset,"",seen,"Default")
    assert lib.connect_material_expressions(still,"",seen,"Shadow")
    assert lib.connect_material_property(seen,"",u.MaterialProperty.MP_WORLD_POSITION_OFFSET)
  lib.recompile_material(mat)
  assert ml.save_loaded_asset(mat,False)
  u.log(f"AOYAMA_CANOPY_MATERIAL_SAVED {name}")

# The still canopy stays exactly as it was (-SimAppNoTreeSway uses it).
build("M_AoyamaCanopy",False)
build("M_AoyamaCanopySway",True)
