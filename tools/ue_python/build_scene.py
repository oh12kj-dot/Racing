"""tools/ue_python/build_scene.py

UE-SIDE script. Runs INSIDE UnrealEditor-Cmd via ``-run=pythonscript``.
Invoked by tools/ue_python/ue_env.py — never run this with a normal
Python interpreter (it imports ``unreal``).

Responsibility (docs/phase-0.5-tasks.md, TASK-05-1):
  Build the whole feasibility-spike scene from code only — level, a
  straight + one corner of road, 24 vehicles (6 near-camera at LOD0), a
  dynamic sun, a guardrail, and one broadcast camera — with ZERO editor
  GUI work (ADR-0004, constraint 2). Anything the Python Editor API
  cannot reach is recorded per step in the summary; that list IS the M7
  verdict.

STATUS: all steps implemented — new_level (idempotent), lighting,
road_geometry (plane-segment strip from the sim-track centreline slice),
guardrail (cube-segment barrier down both edges), vehicles_x24 (24-car
grid built from the Interchange-imported GLB parts), broadcast_camera
(300 mm CineCamera), player_start (pawn spawn at the broadcast rig for
-game render passes), materials (shared master material + livery-param
instances from the vehicle spec, plus fixed-parameter asphalt/guardrail
instances replacing the engine's default placeholder material), save_level.
vehicles_x24 needs tools/ue_python/import_vehicle.py to have run first.

The summary contract (see ue_env.REQUIRED_SUMMARY_KEYS): this script
writes JSON to the UE_SPIKE_SUMMARY path on EVERY exit path, success or
failure, before returning a non-zero code on failure. Per-step outcomes
go in details.steps[] so a partial success is still legible.
"""
from __future__ import annotations
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md

import bisect
import json
import math
import os
import sys
import traceback
from datetime import datetime, timezone

sys.path.insert(0, os.path.dirname(__file__))
from import_vehicle import GRID_MODELS
from build_livery import build_livery_material

LEVEL_PACKAGE = "/Game/Spike/Maps/L_Spike"

# tools/ue_python/build_scene.py -> repo root is two levels up.
REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
TRACK_JSON = os.path.join(REPO_ROOT, "assets", "tracks", "aoyama_ring.track.json")

# The feasibility-spike scene is a straight + one corner (not the whole
# ring). Take this many arc-metres of the Aoyama Ring centreline from the
# start/finish line: the long S/F straight plus the first sweeper (T1).
SPIKE_ROAD_LENGTH_M = 600.0
ROAD_SAMPLE_STEP_M = 8.0
M_TO_CM = 100.0

# The real sim-race starting grid sits BEHIND the start/finish line (a
# GridSpec with 12 rows at ROW_SPACING_FACTOR=2.0 * car_length ~= 9.4 m
# reaches back to roughly s = GRID_START_M - 12*9.4 =~ -93 m; measured
# 24-car cluster centroid at seed=1 was s ~= -40.4 m -- see HANDOFF.md's
# "bake_sim_ffi.py 路面欠落" entry, 2026-09-23). The road/guardrail
# surface must cover that range too, or a sim-ffi-baked scene places
# cars off the modelled pavement. Only _step_road_geometry/_step_guardrail
# use this; vehicle-grid/camera/player-start arc_m constants are unaffected
# (see _load_spike_centerline's pre_line_m docstring).
SPIKE_ROAD_PRE_LINE_M = 130.0


def _summary_path() -> str:
    env = os.environ.get("UE_SPIKE_SUMMARY")
    if env:
        return env
    for i, tok in enumerate(sys.argv):
        if tok == "--summary" and i + 1 < len(sys.argv):
            return sys.argv[i + 1]
        if tok.startswith("--summary="):
            return tok.split("=", 1)[1]
    return os.path.join(os.getcwd(), "build_scene.summary.json")


def _write_summary(path: str, payload: dict) -> None:
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)


class StepLog:
    """Records each scene step's outcome for the M7 verdict."""

    def __init__(self) -> None:
        self.steps: list[dict] = []

    def run(self, name: str, fn) -> object:
        entry: dict = {"step": name, "ok": False}
        self.steps.append(entry)
        try:
            result = fn()
            entry["ok"] = True
            if isinstance(result, dict):
                entry.update(result)
            return result
        except Exception as exc:  # noqa: BLE001 — one failing step must not abort the rest
            entry["error"] = f"{type(exc).__name__}: {exc}"
            entry["traceback"] = traceback.format_exc()
            return None

    @property
    def all_ok(self) -> bool:
        return all(s["ok"] for s in self.steps)


# --- scene steps ---------------------------------------------------------


def _step_new_level(unreal) -> dict:
    """Ensure an empty level exists at LEVEL_PACKAGE (idempotent).

    ``LevelEditorSubsystem.new_level`` returns False if the package
    already exists, and headless ``EditorAssetLibrary.delete_asset``
    silently no-ops on a ``.umap``, so a re-run over a previous spike's
    ``L_Spike.umap`` (the file is .gitignored and fully regenerable)
    cannot go through ``new_level`` again. Instead: if it already exists,
    load it and destroy every actor so downstream steps populate a clean
    slate; only call ``new_level`` on a genuinely fresh path.
    """
    les = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)

    # A fresh headless process has not scanned /Game/Spike into the Asset
    # Registry yet, so does_asset_exist() would wrongly say False. Force a
    # synchronous scan of the parent path first.
    pkg_dir = LEVEL_PACKAGE.rsplit("/", 1)[0]
    registry = unreal.AssetRegistryHelpers.get_asset_registry()
    registry.scan_paths_synchronous([pkg_dir], force_rescan=True)

    existed = unreal.EditorAssetLibrary.does_asset_exist(LEVEL_PACKAGE)
    if existed:
        if not les.load_level(LEVEL_PACKAGE):
            raise RuntimeError(f"load_level({LEVEL_PACKAGE}) returned False")
        eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
        removed = 0
        for actor in eas.get_all_level_actors():
            # World settings / default brush refuse destruction — harmless.
            if eas.destroy_actor(actor):
                removed += 1
        return {"level": LEVEL_PACKAGE, "reused_existing": True,
                "actors_cleared": removed}

    created = les.new_level(LEVEL_PACKAGE)
    if not created:
        raise RuntimeError(f"new_level({LEVEL_PACKAGE}) returned False")
    return {"level": LEVEL_PACKAGE, "reused_existing": False}


def _spawn(unreal, actor_class, location=(0.0, 0.0, 0.0), rotation=(0.0, 0.0, 0.0)):
    eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    loc = unreal.Vector(*location)
    rot = unreal.Rotator(*rotation)
    actor = eas.spawn_actor_from_class(actor_class, loc, rot)
    if actor is None:
        raise RuntimeError(f"spawn_actor_from_class({actor_class}) returned None")
    return actor


def _force_movable(unreal, actor) -> None:
    """Dynamic lighting: the sun must be Movable (broadcast time-of-day)."""
    root = actor.get_editor_property("root_component")
    if root is not None:
        root.set_editor_property("mobility", unreal.ComponentMobility.MOVABLE)


def _step_lighting(unreal) -> dict:
    spawned = []

    # Keep editor scene generation aligned with the adopted sky/road session.
    from aoyama_environment import SUN_ROTATION, tune_sun, tune_cloud, tune_atmosphere
    sun = _spawn(unreal, unreal.DirectionalLight, rotation=SUN_ROTATION)
    _force_movable(unreal, sun)
    sun.set_actor_label("Aoyama Sun - Clear Autumn Day")
    light = sun.get_editor_property("light_component")
    for field, value in (("atmosphere_sun_light", True), ("atmosphere_sun_light_index", 0),
                         ("light_source_angle", .545), ("light_source_soft_angle", 0.0),
                         ("use_temperature", True),
                         ("cast_shadows", True)):
        light.set_editor_property(field, value)
    tune_sun(unreal, sun)
    spawned.append("DirectionalLight")

    for cls_name in ("SkyAtmosphere", "SkyLight", "ExponentialHeightFog", "VolumetricCloud"):
        cls = getattr(unreal, cls_name, None)
        if cls is None:
            raise RuntimeError(f"unreal.{cls_name} not found in this build")
        actor = _spawn(unreal, cls)
        if cls_name == "SkyLight":
            _force_movable(unreal, actor)
            # A SkyLight defaults to a stale/placeholder captured cubemap
            # until it recaptures the scene it is actually in. Without
            # real_time_capture it never sees THIS SkyAtmosphere, so its
            # ambient term is an unrelated, overbright default — that flat
            # ambient was swamping material contrast (road vs guardrail
            # both crushed to the same pastel white) independent of the
            # PostProcessVolume exposure clamp above, which only affects
            # the final tonemap gain, not this ambient input to it.
            sky_light_comp = actor.get_editor_property("light_component")
            sky_light_comp.set_editor_property("real_time_capture", True)
            sky_light_comp.set_editor_property("intensity", .84)
            actor.set_actor_label("Aoyama Sky - Captured Atmosphere")
        elif cls_name == "SkyAtmosphere":
            tune_atmosphere(unreal, actor)
        elif cls_name == "VolumetricCloud":
            tune_cloud(unreal, actor)
        spawned.append(cls_name)

    # Without a PostProcessVolume, UE's default auto-exposure (histogram
    # eye-adaptation) crushes a bright SkyAtmosphere scene towards white,
    # making distinct material BaseColor values (e.g. dark asphalt vs a
    # light guardrail) render as visually indistinguishable pastel tones —
    # this was the actual cause of the "washed out" placeholder look, not
    # the material parameters themselves. Pin the histogram method's
    # min/max brightness together so it always resolves to one fixed
    # exposure (switching to AEM_MANUAL instead went near-black, since that
    # mode derives EV100 from the CineCamera's aperture/shutter/ISO, which
    # are not tuned for this scene).
    pp = _spawn(unreal, unreal.PostProcessVolume)
    pp.set_editor_property("unbound", True)
    settings = pp.get_editor_property("settings")
    settings.set_editor_property("bOverride_AutoExposureMinBrightness", True)
    settings.set_editor_property("auto_exposure_min_brightness", 1.0)
    settings.set_editor_property("bOverride_AutoExposureMaxBrightness", True)
    settings.set_editor_property("auto_exposure_max_brightness", 1.0)
    pp.set_editor_property("settings", settings)
    spawned.append("PostProcessVolume")

    return {"spawned": spawned}


def _load_spike_centerline(pre_line_m: float = 0.0) -> list[dict]:
    """Return the straight + first-corner slice of the Aoyama Ring
    centreline, resampled at ROAD_SAMPLE_STEP_M.

    Each element: {"x","z" (metres, sim-math world), "wl","wr" (half
    widths to the left / right edge, metres)}. sim-math y is the up axis
    and is 0 along this stretch, so it is dropped here.

    ``pre_line_m`` extends the sampled range backward (negative arc
    length, wrapping around the closed lap via modulo) before the
    nominal s=0 start/finish line, in addition to the forward
    SPIKE_ROAD_LENGTH_M span. Only the road/guardrail surface generators
    pass a nonzero value here -- the real sim-race grid sits ~40 m
    *behind* the line (see HANDOFF.md's "bake_sim_ffi.py 路面欠落" entry,
    2026-09-23), outside the plain s in [0, 600] slice. Every other
    caller (vehicle grid, broadcast camera, player start) keeps the
    default 0.0 so ``samples[0]`` still means ``s=0`` for their
    ``arc_m``-indexed lookups via ``_slice_pose_at``.
    """
    with open(TRACK_JSON, "r", encoding="utf-8") as fh:
        track = json.load(fh)["track"]
    cl = track["centerline"]
    sections = track["sections"]

    # Cumulative arc length along the raw control points (closed lap).
    pts = [(p["x"], p["z"]) for p in cl]
    cum = [0.0]
    for i in range(1, len(pts)):
        cum.append(cum[-1] + math.dist(pts[i - 1], pts[i]))
    total = cum[-1]
    if pre_line_m + SPIKE_ROAD_LENGTH_M >= total:
        raise ValueError(
            f"pre_line_m ({pre_line_m}) + SPIKE_ROAD_LENGTH_M "
            f"({SPIKE_ROAD_LENGTH_M}) must stay under the full lap length "
            f"({total:.1f} m) to avoid the slice overlapping itself"
        )

    def _lerp(a, b, f):
        return a + (b - a) * f

    def _sample_at(s_wrapped: float) -> dict:
        s_wrapped = s_wrapped % total
        j = bisect.bisect_right(cum, s_wrapped) - 1
        j = max(0, min(j, len(cum) - 2))
        span = cum[j + 1] - cum[j]
        f = 0.0 if span <= 1e-9 else (s_wrapped - cum[j]) / span
        x = _lerp(pts[j][0], pts[j + 1][0], f)
        z = _lerp(pts[j][1], pts[j + 1][1], f)
        wl = _lerp(sections[j]["width_left"], sections[j + 1]["width_left"], f)
        wr = _lerp(sections[j]["width_right"], sections[j + 1]["width_right"], f)
        return {"x": x, "z": z, "wl": wl, "wr": wr}

    out: list[dict] = []
    s = -pre_line_m
    while s <= SPIKE_ROAD_LENGTH_M:
        out.append(_sample_at(s))
        s += ROAD_SAMPLE_STEP_M
    return out


def _sim_to_ue(x_m: float, z_m: float, y_m: float = 0.0):
    """sim-math world (X fwd, Y up, Z right; metres) -> UE (X, Y, Z up; cm).

    The spike road is flat (y = 0), so this is a planar remap plus the
    metre->centimetre scale; front-face winding is handled explicitly in
    the mesh builder, so the left-handed/right-handed flip does not
    matter here.
    """
    import unreal

    return unreal.Vector(x_m * M_TO_CM, z_m * M_TO_CM, y_m * M_TO_CM)


ENGINE_PLANE = "/Engine/BasicShapes/Plane"  # 1 m x 1 m, +Z up, centred


def _step_road_geometry(unreal) -> dict:
    """Procedural road surface built from the sim-track centreline (M7 +
    Code-First constraint 4: the track is generated from sim-track data,
    never hand-modelled).

    Runtime component creation is not exposed on a plain Actor in UE 5.8
    Python, so the road is a strip of flat ``/Engine/BasicShapes/Plane``
    StaticMeshActors — one per centreline segment, each positioned at the
    segment midpoint, yawed to the segment tangent, and scaled to
    (segment length x local road width). No plugin, no editor GUI.
    Kerbs / runoff / banking are later increments. Extends back to
    ``s = -SPIKE_ROAD_PRE_LINE_M`` so the real sim-race grid (which
    starts behind the line) still sits on modelled pavement.
    """
    samples = _load_spike_centerline(pre_line_m=SPIKE_ROAD_PRE_LINE_M)
    if len(samples) < 2:
        raise RuntimeError(f"centreline slice too short: {len(samples)} samples")

    plane = unreal.EditorAssetLibrary.load_asset(ENGINE_PLANE)
    if plane is None:
        raise RuntimeError(f"could not load {ENGINE_PLANE}")

    eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    segments = 0
    for i in range(len(samples) - 1):
        a, b = samples[i], samples[i + 1]
        mid_x, mid_z = (a["x"] + b["x"]) * 0.5, (a["z"] + b["z"]) * 0.5
        dx, dz = b["x"] - a["x"], b["z"] - a["z"]
        seg_len = math.hypot(dx, dz)
        if seg_len < 1e-6:
            continue
        width = (a["wl"] + a["wr"] + b["wl"] + b["wr"]) * 0.5
        # sim XZ -> UE XY; yaw measured in the UE ground plane.
        yaw_deg = math.degrees(math.atan2(dz, dx))
        loc = _sim_to_ue(mid_x, mid_z, 0.0)
        actor = eas.spawn_actor_from_class(
            unreal.StaticMeshActor, loc, unreal.Rotator(roll=0.0, pitch=0.0, yaw=yaw_deg)
        )
        if actor is None:
            raise RuntimeError("spawn_actor_from_class(StaticMeshActor) returned None")
        actor.set_actor_label(f"SpikeRoad_{i:03d}")
        smc = actor.static_mesh_component
        smc.set_static_mesh(plane)
        smc.set_mobility(unreal.ComponentMobility.STATIC)
        # Plane is 1 m; overlap segments slightly along X so seams do not gap.
        actor.set_actor_scale3d(unreal.Vector((seg_len + 0.05), width, 1.0))
        segments += 1

    return {
        "actors": f"SpikeRoad_000..{segments - 1:03d}",
        "segments": segments,
        "samples": len(samples),
        "length_m": SPIKE_ROAD_LENGTH_M,
        "pre_line_m": SPIKE_ROAD_PRE_LINE_M,
        "sample_step_m": ROAD_SAMPLE_STEP_M,
        "source": os.path.relpath(TRACK_JSON, REPO_ROOT).replace("\\", "/"),
    }


ENGINE_CUBE = "/Engine/BasicShapes/Cube"  # 1 m cube, centred

GUARDRAIL_HEIGHT_M = 1.0
GUARDRAIL_THICKNESS_M = 0.12
GUARDRAIL_EDGE_MARGIN_M = 0.6  # gap from the white line out to the barrier


def _step_guardrail(unreal) -> dict:
    """A barrier down both edges of the spike road, from the same
    centreline slice: thin upright ``/Engine/BasicShapes/Cube`` segments
    offset one margin outside the local road width. Extended back by
    ``SPIKE_ROAD_PRE_LINE_M`` to match ``_step_road_geometry``.
    """
    samples = _load_spike_centerline(pre_line_m=SPIKE_ROAD_PRE_LINE_M)
    if len(samples) < 2:
        raise RuntimeError(f"centreline slice too short: {len(samples)} samples")

    cube = unreal.EditorAssetLibrary.load_asset(ENGINE_CUBE)
    if cube is None:
        raise RuntimeError(f"could not load {ENGINE_CUBE}")

    eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    made = 0
    for side, sign, key in (("L", +1.0, "wl"), ("R", -1.0, "wr")):
        for i in range(len(samples) - 1):
            a, b = samples[i], samples[i + 1]
            dx, dz = b["x"] - a["x"], b["z"] - a["z"]
            seg_len = math.hypot(dx, dz)
            if seg_len < 1e-6:
                continue
            tx, tz = dx / seg_len, dz / seg_len
            lx, lz = -tz, tx  # left-hand perpendicular in sim XZ
            off = 0.5 * (a[key] + b[key]) + GUARDRAIL_EDGE_MARGIN_M
            mid_x = 0.5 * (a["x"] + b["x"]) + sign * lx * off
            mid_z = 0.5 * (a["z"] + b["z"]) + sign * lz * off
            yaw_deg = math.degrees(math.atan2(dz, dx))
            loc = _sim_to_ue(mid_x, mid_z, GUARDRAIL_HEIGHT_M * 0.5)
            actor = eas.spawn_actor_from_class(
                unreal.StaticMeshActor, loc,
                unreal.Rotator(roll=0.0, pitch=0.0, yaw=yaw_deg),
            )
            if actor is None:
                raise RuntimeError("spawn StaticMeshActor (guardrail) returned None")
            actor.set_actor_label(f"SpikeRail_{side}_{i:03d}")
            smc = actor.static_mesh_component
            smc.set_static_mesh(cube)
            smc.set_mobility(unreal.ComponentMobility.STATIC)
            actor.set_actor_scale3d(unreal.Vector(
                seg_len + 0.05, GUARDRAIL_THICKNESS_M, GUARDRAIL_HEIGHT_M
            ))
            made += 1

    return {
        "segments": made,
        "height_m": GUARDRAIL_HEIGHT_M,
        "edge_margin_m": GUARDRAIL_EDGE_MARGIN_M,
    }


VEHICLES_ASSET_DIR = "/Game/Spike/Vehicles"
GRID_ROWS = 12
GRID_COLS = 2                 # 24 cars
GRID_ROW_SPACING_M = 9.0
GRID_COL_OFFSET_M = 1.8       # +/- from centreline
GRID_START_M = 20.0           # arc distance from the slice start
VEHICLE_YAW_OFFSET_DEG = 0.0  # correct once a screenshot shows mesh-forward


def _slice_pose_at(samples: list[dict], arc_m: float):
    """(x, z, yaw_deg) on the centreline slice at arc distance ``arc_m``."""
    f = arc_m / ROAD_SAMPLE_STEP_M
    k = max(0, min(int(f), len(samples) - 2))
    t = f - k
    a, b = samples[k], samples[k + 1]
    x = a["x"] + (b["x"] - a["x"]) * t
    z = a["z"] + (b["z"] - a["z"]) * t
    yaw = math.degrees(math.atan2(b["z"] - a["z"], b["x"] - a["x"]))
    # left-hand perpendicular unit vector in sim XZ
    dx, dz = b["x"] - a["x"], b["z"] - a["z"]
    n = math.hypot(dx, dz) or 1.0
    return x, z, yaw, (-dz / n, dx / n)


# M6 broadcast camera geometry, shared by _step_broadcast_camera and
# _step_player_start so both track the same rig. The first pass (height
# 7.5 m, 130 m back down the straight) put the view ray within ~3 deg of
# the road plane, so Schlick/Fresnel reflectance off the road material
# (Roughness 0.92, but still a dielectric) rose toward 1.0 regardless of
# BaseColor -- the surface mirrored the sky instead of showing its own
# colour. Raising the rig and pulling the shot in drops the angle between
# the view ray and the road's surface normal from ~87 deg to ~64 deg,
# where reflectance falls back under 0.1 (see HANDOFF.md's grazing-angle
# root-cause entry for the derivation).
CAMERA_LOOK_AT_ARC_M = 60.0          # cars are on the grid from ~20 m
CAMERA_ALONG_TRACK_OFFSET_M = 80.0  # back down the straight from the aim point
CAMERA_LATERAL_OFFSET_M = 18.0      # outside the racing line
CAMERA_HEIGHT_M = 40.0              # rig height (was 7.5 m)
CAMERA_AIM_HEIGHT_M = 0.8


def _broadcast_camera_pose(unreal, samples: list[dict]):
    """Location/rotation for the M6 broadcast camera."""
    cam_arc = CAMERA_LOOK_AT_ARC_M + CAMERA_ALONG_TRACK_OFFSET_M
    tx, tz, _, (nlx, nlz) = _slice_pose_at(samples, cam_arc)
    # outside = camera-right of travel = -left normal
    cam_x = tx - nlx * CAMERA_LATERAL_OFFSET_M
    cam_z = tz - nlz * CAMERA_LATERAL_OFFSET_M
    cam_loc = _sim_to_ue(cam_x, cam_z, CAMERA_HEIGHT_M)

    ax, az, _, _ = _slice_pose_at(samples, CAMERA_LOOK_AT_ARC_M)
    aim = _sim_to_ue(ax, az, CAMERA_AIM_HEIGHT_M)
    cam_rot = unreal.MathLibrary.find_look_at_rotation(cam_loc, aim)
    return cam_loc, cam_rot


def _step_vehicles_x24(unreal) -> dict:
    """Spawn a 24-car grid on the start/finish straight.

    The vehicle GLB comes in from Interchange as one StaticMesh per
    Blender object (body, 4x wheel/tyre/disc/caliper, wings, ...). Each
    part mesh keeps its position baked in, so spawning every part at the
    same grid transform reassembles the whole car. Six cars closest to
    the broadcast camera are tagged LOD0 for the M3/M4 pass (LOD chain
    authoring itself is a later increment).

    Requires tools/ue_python/import_vehicle.py to have run.
    """
    registry = unreal.AssetRegistryHelpers.get_asset_registry()
    registry.scan_paths_synchronous([VEHICLES_ASSET_DIR], force_rescan=True)
    legacy_parts: list[tuple[str, object]] = []
    grid_parts: dict[str, list[tuple[str, object]]] = {model: [] for model in GRID_MODELS}
    for path in unreal.EditorAssetLibrary.list_assets(VEHICLES_ASSET_DIR, recursive=True):
        obj = unreal.EditorAssetLibrary.load_asset(path)
        if isinstance(obj, unreal.StaticMesh):
            folder = path[len(VEHICLES_ASSET_DIR) + 1:].split("/", 1)[0]
            grid_parts.get(folder, legacy_parts).append((path, obj))
    if any(grid_parts.values()):
        missing = [model for model, model_parts in grid_parts.items() if not model_parts]
        if missing:
            raise RuntimeError(f"missing grid models: {', '.join(missing)}; re-run import_vehicle.py --grid")
        models = grid_parts
    else:
        models = {"legacy": legacy_parts}
    if not any(models.values()):
        raise RuntimeError(
            f"no StaticMesh under {VEHICLES_ASSET_DIR}; run "
            "tools/ue_python/import_vehicle.py first"
        )

    # Diagnostic: local-space bounds of each part for the first car, so a
    # single run tells us whether the parts share a car-space origin
    # (reassemble) or are each centred on their own origin (need merge).
    part_bounds = []
    for name, mesh in next(iter(models.values())):
        b = mesh.get_bounds()
        o, e = b.origin, b.box_extent
        part_bounds.append({
            "part": name.rsplit("/", 1)[-1].split(".")[0],
            "origin_cm": [round(o.x, 1), round(o.y, 1), round(o.z, 1)],
            "extent_cm": [round(e.x, 1), round(e.y, 1), round(e.z, 1)],
        })

    samples = _load_spike_centerline()
    eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    cars = 0
    actors_spawned = 0
    cars_by_model = dict.fromkeys(models, 0)
    model_names = tuple(models)
    lod0: list[str] = []
    for row in range(GRID_ROWS):
        arc = GRID_START_M + row * GRID_ROW_SPACING_M
        x, z, yaw, (nlx, nlz) = _slice_pose_at(samples, arc)
        for col in range(GRID_COLS):
            side = col * 2 - 1  # -1, +1
            cx = x + nlx * GRID_COL_OFFSET_M * side
            cz = z + nlz * GRID_COL_OFFSET_M * side
            loc = _sim_to_ue(cx, cz, 0.0)
            rot = unreal.Rotator(roll=0.0, pitch=0.0,
                                 yaw=yaw + VEHICLE_YAW_OFFSET_DEG)
            idx = row * GRID_COLS + col
            is_lod0 = idx < 6
            # Pair each shape with a different neighbour on successive rows.
            model = model_names[idx % len(model_names)]
            for name, mesh in models[model]:
                actor = eas.spawn_actor_from_class(unreal.StaticMeshActor, loc, rot)
                if actor is None:
                    raise RuntimeError("spawn StaticMeshActor (vehicle) returned None")
                part = name.rsplit("/", 1)[-1].split(".")[0]
                actor.set_actor_label(f"SpikeCar_{idx:02d}_{part}")
                actor.static_mesh_component.set_static_mesh(mesh)
                actor.static_mesh_component.set_mobility(
                    unreal.ComponentMobility.MOVABLE
                )
                # SimCar_<i> identifies which sim-ffi vehicle index this part
                # belongs to, independent of the part name (ADR-0007 §3) —
                # tools/ue_python/bake_sim_ffi.py groups actors by this tag to
                # move a whole car (all its part actors) together.
                tags = [unreal.Name(f"SimCar_{idx:02d}")]
                if is_lod0:
                    tags.append(unreal.Name("LOD0"))
                actor.tags = tags
                actors_spawned += 1
            if is_lod0:
                lod0.append(f"SpikeCar_{idx:02d}")
            cars += 1
            cars_by_model[model] += 1

    parts_per_model = {model: len(parts) for model, parts in models.items()}
    return {
        "cars": cars,
        "parts_per_car": next(iter(parts_per_model.values())),
        "parts_per_model": parts_per_model,
        "cars_by_model": cars_by_model,
        "actors_spawned": actors_spawned,
        "grid": f"{GRID_ROWS}x{GRID_COLS}",
        "lod0_cars": lod0,
        "part_bounds": part_bounds,
    }


def _step_broadcast_camera(unreal) -> dict:
    """One broadcast camera with a long-lens 'compression' look (M6).

    docs/phase-0.5-tasks.md asks for a 300 mm-equivalent focal length so
    the shot has the flattened, telephoto feel of a real race broadcast.
    We model that literally: a full-frame 16:9 filmback (36.0 x 20.25 mm)
    with a 300 mm focal length -> ~6.9deg horizontal FOV.

    Pose is derived from the road slice: on a rig ~18 m outside the
    racing line and 40 m up, 80 m back down the straight from the grid,
    looking back at the pack (the classic long-lens broadcast angle,
    with the rig height/distance chosen to avoid a grazing-angle view of
    the road -- see ``_broadcast_camera_pose``).
    ``auto_activate_for_player`` makes it the view in a ``-game`` render.
    """
    samples = _load_spike_centerline()
    cam_loc_ue, cam_rot = _broadcast_camera_pose(unreal, samples)

    cam = _spawn(unreal, unreal.CineCameraActor)
    cam.set_actor_location_and_rotation(cam_loc_ue, cam_rot, False, False)

    # In a -game launch (the render pass) there is no pawn, so make this
    # camera auto-possess Player 0's view.
    for enum_name in ("PLAYER0", "PLAYER_0"):
        member = getattr(unreal.AutoReceiveInput, enum_name, None)
        if member is not None:
            cam.set_editor_property("auto_activate_for_player", member)
            break

    comp = cam.get_cine_camera_component()
    if comp is None:
        raise RuntimeError("CineCameraActor.get_cine_camera_component() is None")

    filmback = unreal.CameraFilmbackSettings()
    filmback.set_editor_property("sensor_width", 36.0)
    filmback.set_editor_property("sensor_height", 20.25)
    comp.set_editor_property("filmback", filmback)
    comp.set_editor_property("current_focal_length", 300.0)
    comp.set_editor_property("current_aperture", 8.0)

    # Sharp everywhere for an evaluation frame: turn the cinematic
    # depth-of-field off (f/8 + no DoF override).
    focus = comp.get_editor_property("focus_settings")
    for member in ("DISABLE", "DO_NOT_OVERRIDE", "NONE"):
        m = getattr(unreal.CameraFocusMethod, member, None)
        if m is not None:
            focus.set_editor_property("focus_method", m)
            break
    comp.set_editor_property("focus_settings", focus)

    eff_fov = None
    try:
        eff_fov = float(comp.get_editor_property("field_of_view"))
    except Exception:  # noqa: BLE001 — read-back is best-effort telemetry
        pass

    return {
        "actor": "CineCameraActor",
        "location_cm": [round(cam_loc_ue.x, 1), round(cam_loc_ue.y, 1),
                        round(cam_loc_ue.z, 1)],
        "rotation_pyr_deg": [round(cam_rot.pitch, 2), round(cam_rot.yaw, 2),
                             round(cam_rot.roll, 2)],
        "aim_arc_m": CAMERA_LOOK_AT_ARC_M,
        "focal_length_mm": 300.0,
        "sensor_mm": [36.0, 20.25],
        "effective_h_fov_deg": eff_fov,
    }


VEHICLE_SPEC_JSON = os.path.join(
    REPO_ROOT, "assets", "vehicles", "gt_proto_a.spec.json"
)
MATERIALS_DIR = "/Game/Spike/Materials"
MASTER_MATERIAL = f"{MATERIALS_DIR}/M_VehicleMaster"

# role -> (metallic, roughness). Base colour is filled from the spec
# livery (M_Body / M_Caliper) or a fixed value (everything else).
_ROLE_PBR = {
    "M_Body": (0.10, 0.35),
    "M_Carbon": (0.0, 0.40),
    "M_Glass": (0.0, 0.05),
    "M_Tyre": (0.0, 0.90),
    "M_WheelRim": (1.0, 0.25),
    "M_BrakeDisc": (1.0, 0.40),
    "M_Caliper": (0.30, 0.30),
}
_ROLE_FIXED_COLOR = {
    "M_Carbon": (0.02, 0.02, 0.02),
    "M_Glass": (0.02, 0.02, 0.03),
    "M_Tyre": (0.015, 0.015, 0.015),
    "M_WheelRim": (0.50, 0.50, 0.55),
    "M_BrakeDisc": (0.35, 0.35, 0.38),
}

# Environment (track surface / barrier) materials. Same master material as
# the vehicle roles above (BaseColor/Metallic/Roughness) — no new shader,
# just different parameter values, replacing the engine's default grey/blue
# BasicShapeMaterial placeholder on the SpikeRoad_*/SpikeRail_* actors.
_ENV_ROLE_PBR = {
    "Road": (0.0, 0.92),       # worn asphalt: fully dielectric, near-diffuse
    "Guardrail": (0.75, 0.35),  # painted/galvanised steel barrier
}
_ENV_ROLE_COLOR = {
    "Road": (0.035, 0.035, 0.038),
    "Guardrail": (0.55, 0.56, 0.58),
}
_ENV_ROLE_ACTOR_PREFIX = {
    "Road": "SpikeRoad_",
    "Guardrail": "SpikeRail_",
}


def _build_master_material(unreal):
    """One shared master material with BaseColor / Metallic / Roughness
    parameters, driven by MaterialInstanceConstants per role.
    """
    tools = unreal.AssetToolsHelpers.get_asset_tools()
    if unreal.EditorAssetLibrary.does_asset_exist(MASTER_MATERIAL):
        return unreal.EditorAssetLibrary.load_asset(MASTER_MATERIAL)

    master = tools.create_asset(
        "M_VehicleMaster", MATERIALS_DIR, unreal.Material,
        unreal.MaterialFactoryNew(),
    )
    mel = unreal.MaterialEditingLibrary
    col = mel.create_material_expression(
        master, unreal.MaterialExpressionVectorParameter, -350, -100
    )
    col.set_editor_property("parameter_name", "BaseColor")
    col.set_editor_property("default_value", unreal.LinearColor(0.5, 0.5, 0.5, 1.0))
    met = mel.create_material_expression(
        master, unreal.MaterialExpressionScalarParameter, -350, 100
    )
    met.set_editor_property("parameter_name", "Metallic")
    rough = mel.create_material_expression(
        master, unreal.MaterialExpressionScalarParameter, -350, 250
    )
    rough.set_editor_property("parameter_name", "Roughness")
    rough.set_editor_property("default_value", 0.5)
    mel.connect_material_property(col, "", unreal.MaterialProperty.MP_BASE_COLOR)
    mel.connect_material_property(met, "", unreal.MaterialProperty.MP_METALLIC)
    mel.connect_material_property(rough, "", unreal.MaterialProperty.MP_ROUGHNESS)
    mel.recompile_material(master)
    unreal.EditorAssetLibrary.save_asset(MASTER_MATERIAL)
    return master


def _step_materials(unreal) -> dict:
    """Shared master material + per-role MaterialInstanceConstants whose
    livery colours come from assets/vehicles/gt_proto_a.spec.json, then
    assigned onto the imported vehicle part meshes by slot name (M9:
    spec -> Blender -> glTF -> UE -> material, zero GUI).
    """
    with open(VEHICLE_SPEC_JSON, "r", encoding="utf-8") as fh:
        livery = json.load(fh)["visual"]["livery"]
    base = livery["base_color"]
    accent = livery["accent_color"]
    role_color = dict(_ROLE_FIXED_COLOR)
    role_color["M_Body"] = tuple(base)
    role_color["M_Caliper"] = tuple(accent)

    master = _build_master_material(unreal)
    mel = unreal.MaterialEditingLibrary
    tools = unreal.AssetToolsHelpers.get_asset_tools()

    role_mic: dict = {}
    for role, (metallic, roughness) in _ROLE_PBR.items():
        mic_path = f"{MATERIALS_DIR}/MI_{role}"
        if unreal.EditorAssetLibrary.does_asset_exist(mic_path):
            unreal.EditorAssetLibrary.delete_asset(mic_path)
        mic = tools.create_asset(
            f"MI_{role}", MATERIALS_DIR, unreal.MaterialInstanceConstant,
            unreal.MaterialInstanceConstantFactoryNew(),
        )
        mel.set_material_instance_parent(mic, master)
        r, g, b = role_color[role]
        mel.set_material_instance_vector_parameter_value(
            mic, "BaseColor", unreal.LinearColor(r, g, b, 1.0)
        )
        mel.set_material_instance_scalar_parameter_value(mic, "Metallic", metallic)
        mel.set_material_instance_scalar_parameter_value(mic, "Roughness", roughness)
        unreal.EditorAssetLibrary.save_asset(mic_path)
        role_mic[role] = mic

    registry = unreal.AssetRegistryHelpers.get_asset_registry()
    registry.scan_paths_synchronous([VEHICLES_ASSET_DIR], force_rescan=True)
    assigned = 0
    unmatched: list[str] = []
    for path in unreal.EditorAssetLibrary.list_assets(VEHICLES_ASSET_DIR, recursive=True):
        mesh = unreal.EditorAssetLibrary.load_asset(path)
        if not isinstance(mesh, unreal.StaticMesh):
            continue
        folder = path[len(VEHICLES_ASSET_DIR) + 1:].split("/", 1)[0]
        for slot in mesh.get_editor_property("static_materials"):
            name = str(slot.get_editor_property("material_slot_name"))
            if folder in GRID_MODELS and name in (
                "M_Body", "M_GridAccent", "M_GridHeadlight", "M_GridTaillight",
            ):
                # The GLB carries its own paint and accent colours.
                continue
            mic = role_mic.get(name)
            if mic is None:
                unmatched.append(name)
                continue
            slot.set_editor_property("material_interface", mic)
            assigned += 1
        unreal.EditorAssetLibrary.save_asset(path)

    env_mic: dict = {}
    for env_role, (metallic, roughness) in _ENV_ROLE_PBR.items():
        mic_path = f"{MATERIALS_DIR}/MI_{env_role}"
        if unreal.EditorAssetLibrary.does_asset_exist(mic_path):
            unreal.EditorAssetLibrary.delete_asset(mic_path)
        mic = tools.create_asset(
            f"MI_{env_role}", MATERIALS_DIR, unreal.MaterialInstanceConstant,
            unreal.MaterialInstanceConstantFactoryNew(),
        )
        mel.set_material_instance_parent(mic, master)
        r, g, b = _ENV_ROLE_COLOR[env_role]
        mel.set_material_instance_vector_parameter_value(
            mic, "BaseColor", unreal.LinearColor(r, g, b, 1.0)
        )
        mel.set_material_instance_scalar_parameter_value(mic, "Metallic", metallic)
        mel.set_material_instance_scalar_parameter_value(mic, "Roughness", roughness)
        unreal.EditorAssetLibrary.save_asset(mic_path)
        env_mic[env_role] = mic

    eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    env_assigned = {role: 0 for role in _ENV_ROLE_PBR}
    for actor in eas.get_all_level_actors():
        label = actor.get_actor_label()
        for env_role, prefix in _ENV_ROLE_ACTOR_PREFIX.items():
            if not label.startswith(prefix):
                continue
            smc = getattr(actor, "static_mesh_component", None)
            if smc is None:
                continue
            smc.set_material(0, env_mic[env_role])
            env_assigned[env_role] += 1

    return {
        "master": MASTER_MATERIAL,
        "instances": sorted(role_mic),
        "livery_base_color": base,
        "livery_accent_color": accent,
        "slots_assigned": assigned,
        "slots_unmatched": sorted(set(unmatched)),
        "env_instances": sorted(env_mic),
        "env_actors_assigned": env_assigned,
    }


def _step_player_start(unreal) -> dict:
    """One PlayerStart at the broadcast rig.

    A ``-game`` launch (the M3/M4 render pass) spawns the GlobalDefaultGameMode's
    pawn at a PlayerStart; with none in the level the pawn goes to world origin,
    which for this Aoyama slice is hundreds of metres off the scene, so the
    render loop runs but frames nothing recognisable. Placing it at the same
    pose as the broadcast camera keeps the fallback view sane even if the
    CineCameraActor's auto-activation ever fails. Pose derivation mirrors
    ``_step_broadcast_camera`` (steps are independent by design).
    """
    samples = _load_spike_centerline()
    start_loc, start_rot = _broadcast_camera_pose(unreal, samples)

    actor = _spawn(unreal, unreal.PlayerStart)
    actor.set_actor_location_and_rotation(start_loc, start_rot, False, False)
    actor.set_actor_label("SpikePlayerStart")

    return {
        "actor": "PlayerStart",
        "location_cm": [round(start_loc.x, 1), round(start_loc.y, 1),
                        round(start_loc.z, 1)],
        "rotation_pyr_deg": [round(start_rot.pitch, 2), round(start_rot.yaw, 2),
                             round(start_rot.roll, 2)],
    }


def _step_save_level(unreal) -> dict:
    les = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
    saved = les.save_current_level()
    if not saved:
        raise RuntimeError("save_current_level() returned False")
    return {"saved": LEVEL_PACKAGE}


def _step_stub(name: str):
    def _fn() -> dict:
        return {"pending": name}

    return _fn


def main() -> int:
    summary_path = _summary_path()
    started = datetime.now(timezone.utc).isoformat()
    details: dict = {}
    log = StepLog()
    ok = False
    ue_version = "unknown"

    try:
        import unreal  # only importable inside UnrealEditor-Cmd

        ue_version = unreal.SystemLibrary.get_engine_version()
        details["ue_version"] = ue_version
        details["project_dir"] = unreal.Paths.project_dir()

        log.run("new_level", lambda: _step_new_level(unreal))
        log.run("lighting", lambda: _step_lighting(unreal))
        # Not yet implemented — recorded as pending so the M7 gap list is explicit.
        log.run("road_geometry", lambda: _step_road_geometry(unreal))
        log.run("guardrail", lambda: _step_guardrail(unreal))
        log.run("vehicles_x24", lambda: _step_vehicles_x24(unreal))
        log.run("broadcast_camera", lambda: _step_broadcast_camera(unreal))
        log.run("player_start", lambda: _step_player_start(unreal))
        log.run("materials", lambda: _step_materials(unreal))
        log.run("race_number_material", lambda: build_livery_material(unreal))
        # Save last so every actor spawned above is persisted into the .umap.
        log.run("save_level", lambda: _step_save_level(unreal))

        details["steps"] = log.steps
        # "ok" for the pipeline = the implemented steps (new_level/lighting/save)
        # succeeded. Stubs report ok:true with a "pending" marker.
        implemented = [s for s in log.steps if "pending" not in s]
        ok = all(s["ok"] for s in implemented)
    except Exception as exc:  # noqa: BLE001
        details["fatal"] = f"{type(exc).__name__}: {exc}"
        details["fatal_traceback"] = traceback.format_exc()
        details["steps"] = log.steps
        ok = False

    pending = [s["step"] for s in log.steps if s.get("pending") or "pending" in s]
    failed = [s["step"] for s in log.steps if not s["ok"]]

    payload = {
        "ok": ok,
        "task": "build_scene",
        "ue_version": ue_version,
        "script": os.path.abspath(__file__),
        "started_utc": started,
        "finished_utc": datetime.now(timezone.utc).isoformat(),
        "details": details,
        "warnings": [f"pending (M7 gap list): {p}" for p in pending],
        "errors": [f"step failed: {f}" for f in failed],
    }
    _write_summary(summary_path, payload)
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
