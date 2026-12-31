"""UE5.8 private native reducer proof for one imported official driver.

Do not execute without coordination. This creates exactly one private diagnostic
duplicate skeletal mesh and one private LOD settings asset. The imported source,
all shared/project master assets and original LOD0 are not modified/saved.
Python report is provisional: native triangle/LOD0 exact/morph delta proof required.
"""
from pathlib import Path
import os,json,hashlib,stat,traceback,struct
import unreal as u
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md

ROOT=Path(os.environ["RACE_DRIVER_PRIVATE_PROJECT"]).resolve()
PROOF=Path(os.environ["RACE_DRIVER_LOD_IMPORT_REPORT"]).resolve()
OUT=Path(os.environ["RACE_DRIVER_LOD_PROOF_REPORT"]).resolve()
VARIANT=os.environ.get("RACE_DRIVER_LOD_VARIANT","v7")
if VARIANT not in ("v7","final","formula-approved-grip-v2"):raise RuntimeError("unrecognized explicitly authorized private LOD variant")
FOLDER="/Game/DriverRedesign20261229/"+({"v7":"OfficialCC0LODProof","final":"OfficialCC0FinalLODProof","formula-approved-grip-v2":"OfficialCC0FormulaGripV2LODProof"}[VARIANT])
SOURCE="/Game/DriverRedesign20261229/"+({"v7":"OfficialCC0/","final":"OfficialCC0Final/","formula-approved-grip-v2":"OfficialCC0FormulaApprovedGripV2Diagnostic/"}[VARIANT])+"DriverAdultOfficial"
DEST=FOLDER+"/DriverAdultOfficialLODProof"
SETTINGS=FOLDER+"/DriverAdultOfficialLODSettings"
MORPHS={"CrestHipSeated15","CrestBrakeDelta","CrestGasDelta"}
if VARIANT=="formula-approved-grip-v2":MORPHS.add("FormulaRaisedNeutral")
GRIP_SHA="d9a627867973c550f444f169ec4ef47d8c97010640e5949fd767bf56c9bb9c82"
FINAL_SHA="6c505106016803bd5c8a074efa955703ea82213ef24bf35683671632ca5a1240"
EXPECTED_SHA=("cc3e032de3d628317cae3a1fb3d472fd03f5671a043d752ebf5080cd9ea20cca" if VARIANT=="v7" else os.environ["RACE_DRIVER_ASSET_SHA"].lower())
if VARIANT=="final" and EXPECTED_SHA!=FINAL_SHA:raise RuntimeError("final approved GLB SHA mismatch")
if VARIANT=="formula-approved-grip-v2" and EXPECTED_SHA!=GRIP_SHA:raise RuntimeError("approved formula grip GLB SHA mismatch")
if len(EXPECTED_SHA)!=64 or any(c not in "0123456789abcdef" for c in EXPECTED_SHA):raise RuntimeError("expected final GLB SHA missing or invalid")
SOURCE_TRIANGLES=0
EXPECTED_VERTICES=0
TARGETS={1:(9800,.19,.02),2:(1900,.055,.01)}
R={"ok":False,"variant":VARIANT,"phase":"initial","native_proof_required":True,"source":SOURCE,"destination":DEST,"settings":SETTINGS}

def save_report():
    OUT.write_text(json.dumps(R,indent=2),encoding="utf8")
def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
def glb_triangles(asset):
    # Validate the exact single skinned triangle source; this is metadata only,
    # native triangle counts are still separately required.
    data=asset.read_bytes()
    magic,version,total=struct.unpack_from("<III",data,0)
    if magic!=0x46546c67 or version!=2 or total!=len(data):raise RuntimeError("invalid GLB header")
    n,kind=struct.unpack_from("<II",data,12)
    if kind!=0x4e4f534a:raise RuntimeError("invalid GLB JSON chunk")
    d=json.loads(data[20:20+n].decode("utf8"))
    meshes={node["mesh"] for node in d["nodes"] if "mesh" in node and "skin" in node}
    if len(meshes)!=1 or len(d["skins"])!=1 or len(d["skins"][0]["joints"])!=50:raise RuntimeError("unexpected source rig/mesh count")
    primitives=d["meshes"][next(iter(meshes))]["primitives"]
    if any(q.get("mode",4)!=4 or "indices" not in q for q in primitives):raise RuntimeError("unexpected source primitives")
    counts=[int(d["accessors"][q["indices"]]["count"]) for q in primitives]
    if any(x%3 for x in counts):raise RuntimeError("bad source index count")
    return sum(counts)//3

def root_guard():
    global SOURCE_TRIANGLES,EXPECTED_VERTICES
    if Path(u.Paths.project_dir()).resolve()!=ROOT or ROOT.name!="ue" or ROOT.parent.name!="wt-driver-redesign":
        raise RuntimeError("wrong private project")
    if (ROOT/"Content").stat(follow_symlinks=False).st_file_attributes&stat.FILE_ATTRIBUTE_REPARSE_POINT:
        raise RuntimeError("shared Content refused")
    if not all(p.is_relative_to(ROOT.parent/"target") for p in (PROOF,OUT)):
        raise RuntimeError("non-project proof path")
    if OUT.exists():raise RuntimeError("refuse overwriting previous report")
    report=json.loads(PROOF.read_text(encoding="utf8"))
    asset=Path(report["source"]).resolve()
    if not asset.is_relative_to(ROOT.parent/"target") or not report["ok"] or report["source_sha256"]!=EXPECTED_SHA or sha(asset)!=EXPECTED_SHA:
        raise RuntimeError("source import/GLB hash mismatch")
    if report["mesh"].split(".")[0]!=SOURCE or report["bone_count"]!=50 or set(report["morph_target_names"])!=MORPHS or report["lod_count"]!=1 or not isinstance(report["lod0_vertices"],int) or report["lod0_vertices"]<=0 or (VARIANT=="v7" and report["lod0_vertices"]!=21442):
        raise RuntimeError("source import metadata mismatch")
    SOURCE_TRIANGLES=glb_triangles(asset)
    EXPECTED_VERTICES=report["lod0_vertices"]
    if VARIANT=="v7" and SOURCE_TRIANGLES!=33444:raise RuntimeError("v7 source triangle count mismatch")
    if SOURCE_TRIANGLES>40000:raise RuntimeError("source triangle budget exceeded")
    R.update(glb_sha256=EXPECTED_SHA,source_triangles=SOURCE_TRIANGLES,expected_imported_lod0_vertices=EXPECTED_VERTICES)
    return report
def bones(mesh):
    return [str(x)for x in mesh.get_editor_property("skeleton").get_reference_pose().get_bone_names()]
def morphs(mesh):
    return sorted(str(x.get_name())for x in mesh.get_editor_property("morph_targets"))
def state(mesh,s):
    n=s.get_lod_count(mesh)
    return dict(path=mesh.get_path_name(),skeleton=mesh.get_editor_property("skeleton").get_path_name(),bones=bones(mesh),morphs=morphs(mesh),
      materials=[str(x.get_editor_property("material_slot_name"))for x in mesh.get_editor_property("materials")],
      lods=[dict(index=i,vertices=s.get_num_verts(mesh,i),sections=s.get_num_sections(mesh,i),material_slots=[s.get_lod_material_slot(mesh,i,j)for j in range(s.get_num_sections(mesh,i))])for i in range(n)])
def source_file(asset):
    return ROOT/"Content"/(asset.removeprefix("/Game/")+".uasset")
def get(obj,key):
    return obj.get_editor_property(key)
def setp(obj,key,val):
    obj.set_editor_property(key,val)

def model_info(mesh,index):
    # UE 5.8 SourceModels array items are reflected copies. READ ONLY.
    # PyWrapperArray::GetItem defaults PythonizeProperty to Copy, and
    # FSkeletalMeshSourceModel C++ copy is deleted. Never assign this array.
    return get(mesh,"source_models")[index]
def read_settings(mesh,index):
    m=model_info(mesh,index);r=get(m,"reduction_settings")
    return dict(max_triangles=int(get(r,"max_num_of_triangles")),criterion=str(get(r,"termination_criterion")),remap_morph_targets=bool(get(r,"remap_morph_targets")),base_lod=int(get(r,"base_lod")),screen=float(get(get(m,"screen_size"),"default")),hysteresis=float(get(m,"lod_hysteresis")),bones_removed=len(get(m,"bones_to_remove")),max_influences=int(get(r,"max_bones_per_vertex")))
def make_group(mesh,i):
    m=model_info(mesh,i);r=get(m,"reduction_settings")
    group=u.SkeletalMeshLODGroupSettings()
    if i==0:
        # Copy ONLY the copyable reduction group fields, not SourceModel geometry.
        setp(group,"reduction_settings",r)
        setp(group,"screen_size",get(m,"screen_size"))
        setp(group,"lod_hysteresis",get(m,"lod_hysteresis"))
        setp(group,"weight_of_prioritization",get(m,"weight_of_prioritization"))
        setp(group,"allow_mesh_deformer",get(m,"allow_mesh_deformer"))
        setp(group,"bake_pose",get(m,"bake_pose"))
        if len(get(m,"bones_to_remove")) or len(get(m,"bones_to_prioritize")) or len(get(m,"sections_to_prioritize")):
            raise RuntimeError("unexpected LOD0 bone/section overrides; preserve source")
        return group
    goal,size,hyst=TARGETS[i]
    # New reduction settings struct is copyable and has public reflected fields.
    r=u.SkeletalMeshOptimizationSettings()
    setp(r,"termination_criterion",u.SkeletalMeshTerminationCriterion.SMTC_ABS_NUM_OF_TRIANGLES)
    setp(r,"max_num_of_triangles",goal)
    setp(r,"num_of_triangles_percentage",goal/SOURCE_TRIANGLES)
    setp(r,"base_lod",0)
    setp(r,"remap_morph_targets",True)
    setp(r,"max_bones_per_vertex",4)
    setp(r,"enforce_bone_boundaries",True)
    setp(r,"volume_importance",1.)
    setp(r,"recalc_normals",False)
    for field in ("silhouette_importance","texture_importance","shading_importance","skinning_importance"):
        setp(r,field,u.SkeletalMeshOptimizationImportance.SMOI_HIGH)
    setp(group,"reduction_settings",r)
    setp(group,"screen_size",u.PerPlatformFloat(default=size))
    setp(group,"lod_hysteresis",hyst)
    # Keep all 50 named bones at both LODs. Preserve physically important skin
    # channels by priority, but don't lock entire section geometry.
    priority=[u.Name(b)for b in bones(mesh)if b.startswith(("hand_","finger_","thumb_","thigh_","shin_","foot_","pelvis"))]
    setp(group,"bones_to_prioritize",priority)
    setp(group,"weight_of_prioritization",1.)
    return group
def verify_readback(mesh):
    rows=[read_settings(mesh,i)for i in (1,2)]
    for i,row in enumerate(rows,1):
        goal,size,hyst=TARGETS[i]
        if row["max_triangles"]!=goal or "ABS_NUM_OF_TRIANGLES" not in row["criterion"] or not row["remap_morph_targets"] or row["base_lod"]!=0 or abs(row["screen"]-size)>1.e-6 or abs(row["hysteresis"]-hyst)>1.e-6 or row["bones_removed"] or row["max_influences"]!=4:
            raise RuntimeError(f"actual SourceModel settings do not match private LOD group {i}: {row}")
    return rows

def main():
    report=root_guard()
    s=u.get_editor_subsystem(u.SkeletalMeshEditorSubsystem)
    if not s:raise RuntimeError("SkeletalMeshEditorSubsystem unavailable")
    if u.EditorAssetLibrary.does_directory_exist(FOLDER):
        raise RuntimeError("proof destination exists; preserve previous result")
    original=u.EditorAssetLibrary.load_asset(SOURCE)
    if not isinstance(original,u.SkeletalMesh):raise RuntimeError("missing original mesh")
    before=state(original,s)
    old_file=source_file(SOURCE)
    if not old_file.is_file():raise RuntimeError("source UAsset path missing")
    old_sha=sha(old_file)
    R.update(original_before=before,original_uasset_sha_before=old_sha,phase="preflight")
    save_report()
    if before["bones"]!=report["bone_names"] or set(before["morphs"])!=MORPHS or len(before["lods"])!=1 or before["lods"][0]["vertices"]!=EXPECTED_VERTICES:
        raise RuntimeError("current source mesh changed")
    if original.get_editor_property("mesh_clothing_assets"):raise RuntimeError("unexpected cloth binding")
    dup=u.EditorAssetLibrary.duplicate_asset(SOURCE,DEST)
    if not isinstance(dup,u.SkeletalMesh):raise RuntimeError("duplicate failed")
    R["duplicate_before"]=state(dup,s)
    # Create absent destination LODs first. Engine 5.8 adding autogenerated LODs
    # can copy prior LOD reduction settings, so attach exact private settings
    # only after all source-model slots exist.
    R["phase"]="create_default_lod_slots";save_report()
    if not s.regenerate_lod(dup,3,False,False) or s.get_lod_count(dup)!=3:
        raise RuntimeError("native default LOD generation failed")
    groups=[make_group(dup,i)for i in range(3)]
    factory=u.DataAssetFactory()
    setp(factory,"data_asset_class",u.SkeletalMeshLODSettings)
    settings=u.AssetToolsHelpers.get_asset_tools().create_asset("DriverAdultOfficialLODSettings",FOLDER,u.SkeletalMeshLODSettings,factory)
    if not isinstance(settings,u.SkeletalMeshLODSettings):raise RuntimeError("private LOD settings data asset creation failed")
    setp(settings,"lod_groups",groups)
    # Blueprint setter in SkeletalMesh.h maps to SetLODSettings which calls
    # SetLODSettingsToMesh; reflected readback below is mandatory before reduction.
    dup.lod_settings=settings # generated Python descriptor invokes the actual BlueprintSetter
    R["phase"]="settings_attached";save_report()
    R["settings_before_reduce"]=verify_readback(dup)
    R["phase"]="native_reduce";save_report()
    if not s.regenerate_lod(dup,3,False,False):
        raise RuntimeError("native reduction failed")
    R["settings_after_reduce"]=verify_readback(dup)
    after=state(dup,s)
    R["duplicate_after"]=after
    R["original_after"]=state(original,s)
    if R["original_after"]!=before or sha(old_file)!=old_sha:
        raise RuntimeError("original changed: refuse further saves")
    if after["skeleton"]!=before["skeleton"] or after["bones"]!=before["bones"] or after["morphs"]!=before["morphs"] or after["materials"]!=before["materials"] or after["lods"][0]!=before["lods"][0]:
        raise RuntimeError("LOD0 metadata, skeleton or morph names changed")
    if len(after["lods"])!=3 or not (0<after["lods"][2]["vertices"]<after["lods"][1]["vertices"]<after["lods"][0]["vertices"]):
        raise RuntimeError("LOD vertex count invalid")
    # Python lacks actual morph delta counts and triangles in this project;
    # record success only as generation, NOT final LOD acceptance.
    R["phase"]="saving_private_duplicate";save_report()
    if not u.EditorAssetLibrary.save_loaded_asset(settings) or not u.EditorAssetLibrary.save_loaded_asset(dup):
        raise RuntimeError("private proof asset save failed")
    R.update(ok=True,phase="generated_pending_native",original_uasset_sha_after=sha(old_file),private_duplicate_uasset_sha=sha(source_file(DEST)),private_settings_uasset_sha=sha(source_file(SETTINGS)),native_proof_required=True,
      limitations="No actual triangle count or per-LOD morph delta evidence from Python. Require native DriverLODMetadata::BaseEqual, actual RenderSections and UMorphTarget counts/delta validation.")
    if R["original_uasset_sha_after"]!=old_sha:raise RuntimeError("original changed on disk")
    save_report()

try:
    main()
except Exception:
    R.update(ok=False,error=traceback.format_exc())
    if OUT.is_relative_to(ROOT.parent/"target") and OUT.parent.is_dir():
        # In an existing report, refuse overwriting prior proof.
        if not OUT.exists() or R["phase"]!="initial":save_report()
    raise
