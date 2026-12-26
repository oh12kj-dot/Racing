"""tools/ue_python/bake_sim_ffi.py

UE-SIDE script. Runs INSIDE UnrealEditor-Cmd via ``-run=pythonscript``
(``nullrhi=True`` is fine — this step only moves actors and saves the
level, it does not render).

ADR-0007 §4 alternate path for M8 (c)(d): this machine has no VS2022 C++
toolchain (DECISIONS.md ADR-0007 "人間承認ゲート" — checked 2026-09-23,
`cl.exe`/`msbuild.exe` not found), so the §3 C++ runtime module
(``ue/Source/RaceSpectatorRuntime/``) is deferred to Phase 8. This script
is the documented fallback: it loads the real ``sim-ffi`` C ABI via
``ctypes`` from INSIDE the editor's embedded Python (not a separate host
process, so it can reach the level's actors), steps a real 24-car
``sim-race`` world, and moves the ``build_scene.py``-spawned actors
(grouped by the ``SimCar_<i>`` tag) to the sampled poses. This is the
same proof as ``tools/sim_ffi_smoke/smoke_test.py`` (real sim_ffi C ABI,
no NaN, real movement) but landing on actual UE actors instead of just
asserting in Python.

Principle-4 / boundary note: this script reads three sim-ffi calls
(``sim_world_create/step/body_poses``) exactly like the smoke test and
writes ONLY to Unreal actor transforms (the renderer side). It never
touches ``crates/sim-core``/``sim-race``/``sim-vehicle`` and introduces
no randomness of its own — the positions it places are exactly what a
real, deterministic ``sim_world_step`` produced.

Heading is derived from a *position delta* between two close sim-tick
samples (``atan2``, the same convention ``build_scene.py``'s
``_slice_pose_at`` already uses for the road/grid), not from the sim
body-pose orientation quaternion — ADR-0007 §5 assigns the sim-quaternion
-> UE-Rotator conversion to the future C++ adapter; this Python spike
sidesteps it while still producing a correctly-facing car.

Usage (host side, via ue_env.run_ue_python):
    import ue_env
    r = ue_env.run_ue_python(
        "tools/ue_python/bake_sim_ffi.py",
        script_args=[{"sim_ticks": 90}],
        nullrhi=True,
    )

Requires: build_scene.py already run (L_Spike exists with SimCar_<i>
tagged actors) and ``cargo build --release -p sim-ffi`` already run
(target/release/sim_ffi.dll exists).

Summary contract: same as every other UE-side script here (see
ue_env.REQUIRED_SUMMARY_KEYS) — JSON written to UE_SPIKE_SUMMARY on
every exit path.
"""
from __future__ import annotations
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md

import ctypes
import json
import math
import os
import sys
import traceback
from ctypes import (
    c_char_p,
    c_double,
    c_int32,
    c_uint32,
    c_uint64,
    c_void_p,
    POINTER,
    Structure,
    byref,
)
from datetime import datetime, timezone

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.dirname(__file__))
import build_scene  # noqa: E402 — UE-side sibling module (reuses _sim_to_ue etc.)

LEVEL_PACKAGE = build_scene.LEVEL_PACKAGE
DLL_PATH = os.path.join(REPO_ROOT, "target", "release", "sim_ffi.dll")
TRACK_JSON = build_scene.TRACK_JSON
SPEC_JSON = os.path.join(REPO_ROOT, "assets", "vehicles", "gt_proto_a.spec.json")

DEFAULT_CAR_COUNT = 24
DEFAULT_SEED = 1
# ~1.5 s of sim time at 60 Hz: enough forward movement to be unmistakable in
# a screenshot, while staying well inside the 600 m spike road (SPIKE_ROAD_
# LENGTH_M in build_scene.py) so cars don't run off the modelled geometry.
DEFAULT_SIM_TICKS = 90
# A few extra ticks purely to get a second sample for the heading atan2 —
# not part of the placed position.
HEADING_DELTA_TICKS = 3

SIM_OK = 0


class SimPose(Structure):
    _fields_ = [
        ("position", c_double * 3),
        ("orientation", c_double * 4),
    ]


def _summary_path() -> str:
    env = os.environ.get("UE_SPIKE_SUMMARY")
    return env if env else os.path.join(os.getcwd(), "bake_sim_ffi.summary.json")


def _args() -> dict:
    raw = os.environ.get("UE_SPIKE_ARGS")
    if not raw:
        return {}
    try:
        parsed = json.loads(raw)
    except (ValueError, TypeError):
        return {}
    if isinstance(parsed, dict):
        return parsed
    if isinstance(parsed, list) and parsed and isinstance(parsed[0], dict):
        return parsed[0]
    return {}


def _write_summary(path: str, payload: dict) -> None:
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2, default=str)


def _load_lib(dll_path: str) -> ctypes.CDLL:
    lib = ctypes.CDLL(dll_path)

    lib.sim_world_create.argtypes = [
        c_char_p, c_char_p, c_uint32, c_uint64, POINTER(c_void_p),
    ]
    lib.sim_world_create.restype = c_int32

    lib.sim_world_step.argtypes = [c_void_p, c_uint32]
    lib.sim_world_step.restype = c_int32

    lib.sim_world_vehicle_count.argtypes = [c_void_p]
    lib.sim_world_vehicle_count.restype = c_uint32

    lib.sim_world_body_poses.argtypes = [
        c_void_p, POINTER(SimPose), c_uint32, POINTER(c_uint32),
    ]
    lib.sim_world_body_poses.restype = c_int32

    lib.sim_world_destroy.argtypes = [c_void_p]
    lib.sim_world_destroy.restype = None

    lib.sim_last_error.argtypes = []
    lib.sim_last_error.restype = c_char_p

    return lib


def _last_error(lib: ctypes.CDLL) -> str:
    raw = lib.sim_last_error()
    return raw.decode("utf-8", errors="replace") if raw else ""


def _read_poses(lib, world, n: int) -> list[tuple[float, float, float]]:
    buf = (SimPose * n)()
    written = c_uint32()
    rc = lib.sim_world_body_poses(world, buf, n, byref(written))
    if rc != SIM_OK:
        raise RuntimeError(
            f"sim_world_body_poses failed: rc={rc} last_error={_last_error(lib)!r}"
        )
    if written.value != n:
        raise RuntimeError(f"sim_world_body_poses wrote {written.value}, expected {n}")
    return [(buf[i].position[0], buf[i].position[1], buf[i].position[2]) for i in range(n)]


def _find_car_actors(unreal, car_count: int) -> dict:
    eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    tag_by_idx = {unreal.Name(f"SimCar_{i:02d}"): i for i in range(car_count)}
    groups: dict = {i: [] for i in range(car_count)}
    for actor in eas.get_all_level_actors():
        for tag in actor.tags:
            idx = tag_by_idx.get(tag)
            if idx is not None:
                groups[idx].append(actor)
                break
    return groups


def _bake(unreal) -> dict:
    args = _args()
    car_count = int(args.get("car_count", DEFAULT_CAR_COUNT))
    seed = int(args.get("seed", DEFAULT_SEED))
    sim_ticks = int(args.get("sim_ticks", DEFAULT_SIM_TICKS))

    if not os.path.isfile(DLL_PATH):
        raise RuntimeError(
            f"sim_ffi.dll not found at {DLL_PATH}; run "
            "'cargo build --release -p sim-ffi' first"
        )

    les = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
    if not les.load_level(LEVEL_PACKAGE):
        raise RuntimeError(
            f"load_level({LEVEL_PACKAGE}) returned False (run build_scene.py first)"
        )

    groups = _find_car_actors(unreal, car_count)
    missing = [i for i, actors in groups.items() if not actors]
    if missing:
        raise RuntimeError(
            f"no actors tagged SimCar_<i> for car index(es) {missing[:5]}"
            f"{'...' if len(missing) > 5 else ''} — re-run build_scene.py "
            "(needs the SimCar_<i> tagging step)"
        )

    lib = _load_lib(DLL_PATH)
    with open(TRACK_JSON, "r", encoding="utf-8") as fh:
        track_c = fh.read().encode("utf-8")
    with open(SPEC_JSON, "r", encoding="utf-8") as fh:
        spec_c = fh.read().encode("utf-8")

    world = c_void_p()
    rc = lib.sim_world_create(track_c, spec_c, car_count, seed, byref(world))
    if rc != SIM_OK:
        raise RuntimeError(f"sim_world_create failed: rc={rc} last_error={_last_error(lib)!r}")

    try:
        n = lib.sim_world_vehicle_count(world)
        if n != car_count:
            raise RuntimeError(f"vehicle_count={n} != requested car_count={car_count}")

        before = _read_poses(lib, world, n)

        rc = lib.sim_world_step(world, sim_ticks)
        if rc != SIM_OK:
            raise RuntimeError(f"sim_world_step failed: rc={rc} last_error={_last_error(lib)!r}")
        at_target = _read_poses(lib, world, n)

        rc = lib.sim_world_step(world, HEADING_DELTA_TICKS)
        if rc != SIM_OK:
            raise RuntimeError(
                f"sim_world_step (heading) failed: rc={rc} last_error={_last_error(lib)!r}"
            )
        after_target = _read_poses(lib, world, n)
    finally:
        lib.sim_world_destroy(world)

    flat = [v for pose in (before + at_target + after_target) for v in pose]
    if not all(math.isfinite(v) for v in flat):
        raise RuntimeError("sim-ffi body_poses contain NaN/Inf")

    moved_m: list[float] = []
    placed = 0
    for i in range(n):
        bx, by, bz = before[i]
        ax, ay, az = at_target[i]
        cx, cy, cz = after_target[i]
        moved_m.append(round(math.hypot(ax - bx, az - bz), 3))

        hdx, hdz = cx - ax, cz - az
        if math.hypot(hdx, hdz) < 1e-6:
            hdx, hdz = ax - bx, az - bz  # fallback: whole-step delta
        yaw_deg = math.degrees(math.atan2(hdz, hdx))

        loc = build_scene._sim_to_ue(ax, az, ay)
        rot = unreal.Rotator(
            roll=0.0, pitch=0.0, yaw=yaw_deg + build_scene.VEHICLE_YAW_OFFSET_DEG
        )
        for actor in groups[i]:
            actor.set_actor_location_and_rotation(loc, rot, sweep=False, teleport=True)
            placed += 1

    # build_scene.py's broadcast camera aims at a fixed placeholder arc
    # (look_at_arc=60 m along its own guessed grid) that does not line up
    # with sim-race's real grid start (measured ~24 m away, nearest arc
    # ~0-5 m — the two grids are independent arithmetic). Retarget the
    # camera's rotation (position/lens unchanged) at the real car cluster
    # so the baked pose is actually visible, exactly the same
    # find_look_at_rotation call build_scene.py's _step_broadcast_camera
    # already uses.
    eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    cam = next(
        (a for a in eas.get_all_level_actors() if isinstance(a, unreal.CineCameraActor)),
        None,
    )
    camera_retargeted = False
    cam_diag: dict = {}
    if cam is not None:
        cx_m = sum(p[0] for p in at_target) / n
        cz_m = sum(p[2] for p in at_target) / n
        cy_m = sum(p[1] for p in at_target) / n
        aim_ue = build_scene._sim_to_ue(cx_m, cz_m, cy_m + 0.8)
        cam_loc = cam.get_actor_location()
        new_rot = unreal.MathLibrary.find_look_at_rotation(cam_loc, aim_ue)
        cam.set_actor_location_and_rotation(cam_loc, new_rot, sweep=False, teleport=True)
        camera_retargeted = True
        cam_diag = {
            "cluster_centroid_m": [round(cx_m, 2), round(cy_m, 2), round(cz_m, 2)],
            "cam_loc_cm": [round(cam_loc.x, 1), round(cam_loc.y, 1), round(cam_loc.z, 1)],
            "aim_loc_cm": [round(aim_ue.x, 1), round(aim_ue.y, 1), round(aim_ue.z, 1)],
            "new_rotation_pyr_deg": [round(new_rot.pitch, 2), round(new_rot.yaw, 2),
                                      round(new_rot.roll, 2)],
        }

    if not les.save_current_level():
        raise RuntimeError("save_current_level() returned False")

    return {
        "camera_retargeted": camera_retargeted,
        "camera_diagnostics_m_cm": cam_diag,
        "car_count": n,
        "sim_ticks": sim_ticks,
        "seed": seed,
        "actors_moved": placed,
        "moved_m_per_car": moved_m,
        "moved_m_min": min(moved_m),
        "moved_m_max": max(moved_m),
        "moved_m_mean": round(sum(moved_m) / len(moved_m), 3),
        "level": LEVEL_PACKAGE,
        "dll": DLL_PATH,
    }


def main() -> int:
    summary_path = _summary_path()
    started = datetime.now(timezone.utc).isoformat()
    ue_version = "unknown"
    details: dict = {}
    ok = False
    errors: list = []
    warnings: list = []

    try:
        import unreal

        ue_version = unreal.SystemLibrary.get_engine_version()
        details["ue_version"] = ue_version
        details.update(_bake(unreal))
        ok = True
    except Exception as exc:  # noqa: BLE001 — must report, never crash silently
        details["fatal"] = f"{type(exc).__name__}: {exc}"
        details["fatal_traceback"] = traceback.format_exc()
        errors.append(details["fatal"])
        ok = False

    payload = {
        "ok": ok,
        "task": "bake_sim_ffi",
        "ue_version": ue_version,
        "script": os.path.abspath(__file__),
        "started_utc": started,
        "finished_utc": datetime.now(timezone.utc).isoformat(),
        "details": details,
        "warnings": warnings,
        "errors": errors,
    }
    _write_summary(summary_path, payload)
    print(json.dumps(payload, indent=2, default=str))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
