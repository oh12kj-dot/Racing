"""tools/sim_ffi_smoke/smoke_test.py

HOST-SIDE script. Plain Python 3 (no `unreal` import, no UE process involved
at all). Proves the `sim-ffi` C ABI works in isolation, before any C++/UE5
work exists (DECISIONS.md ADR-0007 §4: "(b) ホスト側 Python の `ctypes`
スモークテスト... UE5 の C++ が一切無くても検証可能").

What it does:
  1. Loads the `sim_ffi` cdylib built by `cargo build --release -p sim-ffi`
     (default: target/release/sim_ffi.dll on Windows, libsim_ffi.so on Linux,
     libsim_ffi.dylib on macOS; override with --dll).
  2. Declares ctypes structs/signatures matching crates/sim-ffi/include/sim_ffi.h
     (the committed, cbindgen-generated header is the source of truth for the
     shapes below; keep this file in sync with it by hand, the same way any
     C/C++ caller would).
  3. Calls sim_world_create() with the bundled Aoyama Ring track + GT Proto A
     vehicle spec, building a `--car-count` grid (default 24) from `--seed`.
  4. Steps the world in increments, reading back body poses + telemetry after
     each increment.
  5. Asserts: no NaN/Inf anywhere, poses actually change between reads (cars
     are moving, not frozen), and car 0's track-local `s` advances in a sane
     way over the whole run (accounting for a possible lap wraparound).
  6. Destroys the world (and confirms a second create/destroy cycle doesn't
     crash the process).
  6b. Round-trips the `sim_race_*` session API that the UE app actually uses,
     through the same shared library: checks `sim_ffi_abi_version()` against
     the header's SIM_FFI_ABI_VERSION, builds the app's GT3 race with
     `sim_race_create_with_setup` (SIM_PRESET_APP, mixed 3, 5 laps, all arms)
     plus `sim_race_set_venue`, steps it, and reads `sim_race_clock`,
     `sim_race_car_status`, `sim_race_classification` and
     `sim_race_body_poses` back before `sim_race_destroy`. This exercises the
     exported symbol names and the C calling convention of those entry points,
     which `cargo test -p sim-ffi` (an rlib test) does not.
  7. Writes a JSON summary, following this project's existing host-tool
     convention (tools/ue_python/*.py + tools/ue_python/README.md's
     "success/failure regardless" summary contract): `ok: true/false` plus
     the measured values, so the result is machine-checkable and not just
     print-based.

Usage:
    python tools/sim_ffi_smoke/smoke_test.py
    python tools/sim_ffi_smoke/smoke_test.py --dll target/release/sim_ffi.dll \
        --car-count 24 --seed 1 --sim-ticks 300 --summary build/sim_ffi_smoke/smoke_test.summary.json
    python3 tools/sim_ffi_smoke/smoke_test.py --dll target/release/libsim_ffi.so   # Linux
"""
from __future__ import annotations

import argparse
import ctypes
import json
import math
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
import platform
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]

# Aoyama Ring's length, from the sim-wasm test `t_ev_a1_worldview_builds_and_spawns`
# in crates/sim-wasm/src/lib.rs
# (`assert!((wv.track_length() - 4139.0).abs() < 2.0)`) — used only to detect
# a lap-crossing wraparound in `s` when checking monotonicity below. This is
# specific to the bundled track asset this smoke test always loads; it is not
# a general sim-ffi contract (the C ABI itself exposes no track-length getter,
# matching ADR-0007's minimal scope).
AOYAMA_RING_LENGTH_M = 4139.0

_DLL_NAME = {"Windows": "sim_ffi.dll", "Darwin": "libsim_ffi.dylib"}.get(
    platform.system(), "libsim_ffi.so"
)
DEFAULT_DLL = REPO_ROOT / "target" / "release" / _DLL_NAME
DEFAULT_TRACK = REPO_ROOT / "assets" / "tracks" / "aoyama_ring.track.json"
DEFAULT_SPEC = REPO_ROOT / "assets" / "vehicles" / "gt_proto_a.spec.json"
DEFAULT_PIT = REPO_ROOT / "assets" / "tracks" / "aoyama_ring.pit.json"
DEFAULT_VENUE = REPO_ROOT / "assets" / "tracks" / "aoyama_ring.venue.json"
DEFAULT_SUMMARY = REPO_ROOT / "build" / "sim_ffi_smoke" / "smoke_test.summary.json"


# --- ctypes shapes, matching crates/sim-ffi/include/sim_ffi.h --------------


class SimPose(Structure):
    _fields_ = [
        ("position", c_double * 3),
        ("orientation", c_double * 4),
    ]


class SimCarTelemetry(Structure):
    _fields_ = [
        ("car_index", c_uint32),
        ("laps", c_uint32),
        ("s", c_double),
        ("t", c_double),
        ("speed_mps", c_double),
        ("rpm", c_double),
        ("gear", c_int32),
    ]


class SimRaceSetup(Structure):
    _fields_ = [
        ("preset", c_uint32),
        ("mixed", c_uint32),
        ("follow_gap_dr", c_uint32),
        ("follow_gap_geom", c_uint32),
        ("seed", c_uint64),
        ("arm", c_uint32),
        ("total_laps", c_uint32),
    ]


class SimRaceClock(Structure):
    _fields_ = [
        ("sim_tick", c_uint64),
        ("green_tick", c_uint64),
        ("pit_window_open_s", c_double),
        ("pit_window_close_s", c_double),
    ]


class SimCarStatus(Structure):
    _fields_ = [
        ("car", c_uint32),
        ("position", c_uint32),
        ("laps", c_uint32),
        ("pit_phase", c_uint32),
        ("stops", c_uint32),
        ("compound_id", c_uint32),
        ("stint_laps", c_uint32),
        ("pace_mode", c_uint32),
        ("run_state", c_uint32),
        ("dnf_reason", c_uint32),
        ("s", c_double),
        ("t", c_double),
        ("speed_mps", c_double),
        ("fuel_kg", c_double),
        ("tyre_temp_c", c_double * 2),
        ("gap_to_leader_s", c_double),
        ("interval_s", c_double),
        ("last_lap_s", c_double),
    ]


SIM_OK = 0
SIM_ERR_NULL_HANDLE = -6
# From crates/sim-ffi/include/sim_ffi.h.
SIM_FFI_ABI_VERSION = 4
SIM_PRESET_APP = 2
SIM_ARM_ALL = 1
# The UE app's GT3 field on the expanded grid (RaceSpectatorGameMode.cpp: Mixed = 3).
APP_GT3_EXPANDED = 3
RACE_CARS = 24
U64_MAX = (1 << 64) - 1


def load_lib(dll_path: Path) -> ctypes.CDLL:
    lib = ctypes.CDLL(str(dll_path))

    lib.sim_world_create.argtypes = [
        c_char_p,
        c_char_p,
        c_uint32,
        c_uint64,
        POINTER(c_void_p),
    ]
    lib.sim_world_create.restype = c_int32

    lib.sim_world_step.argtypes = [c_void_p, c_uint32]
    lib.sim_world_step.restype = c_int32

    lib.sim_world_vehicle_count.argtypes = [c_void_p]
    lib.sim_world_vehicle_count.restype = c_uint32

    lib.sim_world_body_poses.argtypes = [
        c_void_p,
        POINTER(SimPose),
        c_uint32,
        POINTER(c_uint32),
    ]
    lib.sim_world_body_poses.restype = c_int32

    lib.sim_world_wheel_poses.argtypes = [
        c_void_p,
        POINTER(SimPose),
        c_uint32,
        POINTER(c_uint32),
    ]
    lib.sim_world_wheel_poses.restype = c_int32

    lib.sim_world_telemetry.argtypes = [
        c_void_p,
        POINTER(SimCarTelemetry),
        c_uint32,
        POINTER(c_uint32),
    ]
    lib.sim_world_telemetry.restype = c_int32

    lib.sim_world_destroy.argtypes = [c_void_p]
    lib.sim_world_destroy.restype = None

    lib.sim_last_error.argtypes = []
    lib.sim_last_error.restype = c_char_p

    # --- sim_race_* (the session API the UE app uses) ----------------------
    lib.sim_ffi_abi_version.argtypes = []
    lib.sim_ffi_abi_version.restype = c_uint32

    lib.sim_race_create_with_setup.argtypes = [
        c_char_p,
        c_char_p,
        c_char_p,
        POINTER(SimRaceSetup),
        POINTER(c_void_p),
    ]
    lib.sim_race_create_with_setup.restype = c_int32

    lib.sim_race_set_venue.argtypes = [c_void_p, c_char_p]
    lib.sim_race_set_venue.restype = c_int32

    lib.sim_race_step.argtypes = [c_void_p, c_uint32]
    lib.sim_race_step.restype = c_int32

    lib.sim_race_vehicle_count.argtypes = [c_void_p]
    lib.sim_race_vehicle_count.restype = c_uint32

    lib.sim_race_clock.argtypes = [c_void_p, POINTER(SimRaceClock)]
    lib.sim_race_clock.restype = c_int32

    lib.sim_race_car_status.argtypes = [
        c_void_p,
        POINTER(SimCarStatus),
        c_uint32,
        POINTER(c_uint32),
    ]
    lib.sim_race_car_status.restype = c_int32

    lib.sim_race_classification.argtypes = [
        c_void_p,
        POINTER(c_uint32),
        c_uint32,
        POINTER(c_uint32),
    ]
    lib.sim_race_classification.restype = c_int32

    lib.sim_race_body_poses.argtypes = [
        c_void_p,
        POINTER(SimPose),
        c_uint32,
        POINTER(c_uint32),
    ]
    lib.sim_race_body_poses.restype = c_int32

    lib.sim_race_destroy.argtypes = [c_void_p]
    lib.sim_race_destroy.restype = None

    return lib


def last_error(lib: ctypes.CDLL) -> str:
    raw = lib.sim_last_error()
    return raw.decode("utf-8", errors="replace") if raw else ""


def pose_list(buf: "ctypes.Array[SimPose]", n: int) -> list[dict[str, list[float]]]:
    return [
        {"position": list(buf[i].position), "orientation": list(buf[i].orientation)}
        for i in range(n)
    ]


def all_finite(values: list[float]) -> bool:
    return all(math.isfinite(v) for v in values)


def run(args: argparse.Namespace) -> dict[str, Any]:
    errors: list[str] = []
    warnings: list[str] = []
    measured: dict[str, Any] = {}

    lib = load_lib(args.dll)
    track_json = args.track.read_text(encoding="utf-8")
    spec_json = args.spec.read_text(encoding="utf-8")
    track_c = track_json.encode("utf-8")
    spec_c = spec_json.encode("utf-8")

    world = c_void_p()
    rc = lib.sim_world_create(
        track_c, spec_c, args.car_count, args.seed, byref(world)
    )
    if rc != SIM_OK:
        errors.append(
            f"sim_world_create failed: rc={rc} last_error={last_error(lib)!r}"
        )
        return {"ok": False, "errors": errors, "warnings": warnings, "measured": measured}

    try:
        n = lib.sim_world_vehicle_count(world)
        measured["vehicle_count"] = int(n)
        if n != args.car_count:
            errors.append(f"vehicle_count={n} does not match requested car_count={args.car_count}")

        pose_buf_t = SimPose * n
        tele_buf_t = SimCarTelemetry * n

        def read_body_poses() -> list[dict[str, list[float]]]:
            buf = pose_buf_t()
            written = c_uint32()
            rc = lib.sim_world_body_poses(world, buf, n, byref(written))
            if rc != SIM_OK:
                errors.append(f"sim_world_body_poses failed: rc={rc} last_error={last_error(lib)!r}")
                return []
            if written.value != n:
                errors.append(f"sim_world_body_poses wrote {written.value}, expected {n}")
            return pose_list(buf, written.value)

        def read_telemetry() -> list[dict[str, float]]:
            buf = tele_buf_t()
            written = c_uint32()
            rc = lib.sim_world_telemetry(world, buf, n, byref(written))
            if rc != SIM_OK:
                errors.append(f"sim_world_telemetry failed: rc={rc} last_error={last_error(lib)!r}")
                return []
            if written.value != n:
                errors.append(f"sim_world_telemetry wrote {written.value}, expected {n}")
            out = []
            for i in range(written.value):
                c = buf[i]
                out.append(
                    {
                        "car_index": c.car_index,
                        "laps": c.laps,
                        "s": c.s,
                        "t": c.t,
                        "speed_mps": c.speed_mps,
                        "rpm": c.rpm,
                        "gear": c.gear,
                    }
                )
            return out

        # Wheel poses: sanity-checked once (shape + finiteness), not tracked across ticks.
        wheel_buf_t = SimPose * (n * 4)
        wheel_buf = wheel_buf_t()
        wheel_written = c_uint32()
        rc = lib.sim_world_wheel_poses(world, wheel_buf, n * 4, byref(wheel_written))
        if rc != SIM_OK:
            errors.append(f"sim_world_wheel_poses failed: rc={rc} last_error={last_error(lib)!r}")
        elif wheel_written.value != n * 4:
            errors.append(f"sim_world_wheel_poses wrote {wheel_written.value}, expected {n * 4}")
        else:
            wheel_flat: list[float] = []
            for i in range(wheel_written.value):
                wheel_flat.extend(wheel_buf[i].position)
                wheel_flat.extend(wheel_buf[i].orientation)
            if not all_finite(wheel_flat):
                errors.append("wheel_poses contains NaN/Inf")
            measured["wheel_poses_checked"] = wheel_written.value

        samples_poses: list[list[dict[str, list[float]]]] = []
        samples_tele: list[list[dict[str, float]]] = []

        samples_poses.append(read_body_poses())
        samples_tele.append(read_telemetry())

        increments = max(1, args.sim_ticks // args.chunk)
        for _ in range(increments):
            rc = lib.sim_world_step(world, args.chunk)
            if rc != SIM_OK:
                errors.append(f"sim_world_step failed: rc={rc} last_error={last_error(lib)!r}")
                break
            samples_poses.append(read_body_poses())
            samples_tele.append(read_telemetry())

        measured["sim_ticks_run"] = increments * args.chunk

        # --- NaN / Inf check across every sample ---------------------------
        flat: list[float] = []
        for sample in samples_poses:
            for p in sample:
                flat.extend(p["position"])
                flat.extend(p["orientation"])
        for sample in samples_tele:
            for t in sample:
                flat.extend([t["s"], t["t"], t["speed_mps"], t["rpm"]])
        if not flat:
            errors.append("no pose/telemetry samples collected")
        elif not all_finite(flat):
            errors.append("body_poses/telemetry contain NaN/Inf")
        measured["nan_or_inf_found"] = not all_finite(flat) if flat else None

        # --- Movement check: at least one car's position changes over the run ---
        moved = False
        if len(samples_poses) >= 2:
            first, last = samples_poses[0], samples_poses[-1]
            for a, b in zip(first, last):
                dx = a["position"][0] - b["position"][0]
                dz = a["position"][2] - b["position"][2]
                if math.hypot(dx, dz) > 1.0:
                    moved = True
                    break
        measured["cars_moved"] = moved
        if not moved:
            errors.append("no car moved more than 1m over the whole run (frozen world?)")

        # --- s monotonicity for car 0, accounting for lap wraparound -----------
        s_values = [sample[0]["s"] for sample in samples_tele if sample]
        unwrapped = [s_values[0]] if s_values else []
        regressions = 0
        for prev, cur in zip(s_values, s_values[1:]):
            delta = cur - prev
            if delta < -AOYAMA_RING_LENGTH_M / 2:
                # Lap crossing: s wrapped from near track length back to ~0.
                delta += AOYAMA_RING_LENGTH_M
            elif delta < 0:
                regressions += 1
            unwrapped.append(unwrapped[-1] + delta)
        measured["car0_s_start"] = s_values[0] if s_values else None
        measured["car0_s_end"] = s_values[-1] if s_values else None
        measured["car0_unwrapped_progress_m"] = (
            unwrapped[-1] - unwrapped[0] if len(unwrapped) >= 2 else None
        )
        measured["car0_s_regression_samples"] = regressions
        if len(unwrapped) >= 2 and unwrapped[-1] - unwrapped[0] <= 0.0:
            errors.append("car 0's track-local s did not advance net-forward over the run")
        if regressions > 1:
            warnings.append(
                f"car 0's s regressed (non-wrap) in {regressions} sample(s) "
                "— acceptable in small amounts (AI correction) but worth noting"
            )

        measured["final_telemetry_car0"] = samples_tele[-1][0] if samples_tele[-1] else None

    finally:
        lib.sim_world_destroy(world)

    # --- Destroy-then-recreate sanity: no crash on a second lifecycle ---------
    world2 = c_void_p()
    rc = lib.sim_world_create(track_c, spec_c, min(4, args.car_count), args.seed, byref(world2))
    if rc != SIM_OK:
        errors.append(f"second sim_world_create failed: rc={rc} last_error={last_error(lib)!r}")
    else:
        lib.sim_world_step(world2, 10)
        lib.sim_world_destroy(world2)
    lib.sim_world_destroy(c_void_p())  # null destroy must be a no-op, not a crash
    measured["second_lifecycle_ok"] = rc == SIM_OK

    race_result = run_race(args, lib)
    errors.extend(race_result["errors"])
    measured.update(race_result["measured"])

    return {"ok": len(errors) == 0, "errors": errors, "warnings": warnings, "measured": measured}


def run_race(args: argparse.Namespace, lib: ctypes.CDLL) -> dict[str, Any]:
    """One `sim_race_*` round trip with the UE app's GT3 setup (see the module docstring)."""
    errors: list[str] = []
    measured: dict[str, Any] = {}

    abi = int(lib.sim_ffi_abi_version())
    measured["abi_version"] = abi
    if abi != SIM_FFI_ABI_VERSION:
        errors.append(
            f"sim_ffi_abi_version()={abi} does not match the header's SIM_FFI_ABI_VERSION="
            f"{SIM_FFI_ABI_VERSION} (stale library?)"
        )

    # The null-handle path must report through the status and sim_last_error.
    rc = lib.sim_race_step(None, 1)
    if rc != SIM_ERR_NULL_HANDLE or not last_error(lib):
        errors.append(f"sim_race_step(NULL) returned rc={rc} last_error={last_error(lib)!r}")

    setup = SimRaceSetup(
        preset=SIM_PRESET_APP,
        mixed=APP_GT3_EXPANDED,
        follow_gap_dr=1,
        follow_gap_geom=1,
        seed=args.seed,
        arm=SIM_ARM_ALL,
        total_laps=5,
    )
    track_c = args.track.read_text(encoding="utf-8").encode("utf-8")
    spec_c = args.spec.read_text(encoding="utf-8").encode("utf-8")
    pit_c = args.pit.read_text(encoding="utf-8").encode("utf-8")
    venue_c = args.venue.read_text(encoding="utf-8").encode("utf-8")

    race = c_void_p()
    rc = lib.sim_race_create_with_setup(track_c, spec_c, pit_c, byref(setup), byref(race))
    if rc != SIM_OK or not race.value:
        errors.append(f"sim_race_create_with_setup failed: rc={rc} last_error={last_error(lib)!r}")
        return {"errors": errors, "measured": measured}

    try:
        rc = lib.sim_race_set_venue(race, venue_c)
        if rc != SIM_OK:
            errors.append(f"sim_race_set_venue failed: rc={rc} last_error={last_error(lib)!r}")

        n = int(lib.sim_race_vehicle_count(race))
        measured["race_vehicle_count"] = n
        if n != RACE_CARS:
            errors.append(f"sim_race_vehicle_count={n}, expected {RACE_CARS}")
            return {"errors": errors, "measured": measured}

        def body_positions() -> list[list[float]]:
            buf = (SimPose * n)()
            written = c_uint32()
            rc = lib.sim_race_body_poses(race, buf, n, byref(written))
            if rc != SIM_OK or written.value != n:
                errors.append(
                    f"sim_race_body_poses rc={rc} wrote {written.value}, expected {n} "
                    f"(last_error={last_error(lib)!r})"
                )
                return []
            flat = [x for i in range(n) for x in list(buf[i].position) + list(buf[i].orientation)]
            if not all_finite(flat):
                errors.append("sim_race_body_poses contains NaN/Inf")
            return [list(buf[i].position) for i in range(n)]

        start = body_positions()
        ticks = 0
        clock = SimRaceClock(green_tick=U64_MAX)
        increments = max(1, args.race_ticks // args.chunk)
        for _ in range(increments):
            rc = lib.sim_race_step(race, args.chunk)
            if rc != SIM_OK:
                errors.append(f"sim_race_step failed: rc={rc} last_error={last_error(lib)!r}")
                break
            ticks += args.chunk
            rc = lib.sim_race_clock(race, byref(clock))
            if rc != SIM_OK or clock.sim_tick != ticks:
                errors.append(f"sim_race_clock rc={rc} sim_tick={clock.sim_tick}, expected {ticks}")
                break
        measured["race_ticks_run"] = ticks
        measured["race_green_tick"] = None if clock.green_tick == U64_MAX else int(clock.green_tick)
        if clock.green_tick == U64_MAX:
            errors.append(f"no green flag within {ticks} ticks")

        status = (SimCarStatus * n)()
        written = c_uint32()
        rc = lib.sim_race_car_status(race, status, n, byref(written))
        if rc != SIM_OK or written.value != n:
            errors.append(f"sim_race_car_status rc={rc} wrote {written.value}, expected {n}")
        else:
            for i in range(n):
                c = status[i]
                if c.car != i or not all_finite([c.s, c.t, c.speed_mps]):
                    errors.append(f"sim_race_car_status row {i} is malformed (car={c.car})")
                    break

        order = (c_uint32 * n)()
        rc = lib.sim_race_classification(race, order, n, byref(written))
        if rc != SIM_OK or written.value != n:
            errors.append(f"sim_race_classification rc={rc} wrote {written.value}, expected {n}")
        elif sorted(order) != list(range(n)):
            errors.append("sim_race_classification is not a permutation of the cars")
        elif any(status[order[rank]].position != rank + 1 for rank in range(n)):
            errors.append("sim_race_classification disagrees with SimCarStatus.position")
        measured["race_leader_car"] = int(order[0]) if written.value else None

        end = body_positions()
        moved = any(
            math.hypot(a[0] - b[0], a[2] - b[2]) > 1.0 for a, b in zip(start, end)
        )
        measured["race_cars_moved"] = moved
        if not moved:
            errors.append("no race car moved more than 1m (frozen session?)")
    finally:
        lib.sim_race_destroy(race)
    lib.sim_race_destroy(None)  # null destroy must be a no-op, not a crash

    return {"errors": errors, "measured": measured}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dll", type=Path, default=DEFAULT_DLL)
    parser.add_argument("--track", type=Path, default=DEFAULT_TRACK)
    parser.add_argument("--spec", type=Path, default=DEFAULT_SPEC)
    parser.add_argument("--pit", type=Path, default=DEFAULT_PIT)
    parser.add_argument("--venue", type=Path, default=DEFAULT_VENUE)
    parser.add_argument("--car-count", type=int, default=24)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--sim-ticks", type=int, default=300, help="total sim ticks to run")
    parser.add_argument("--chunk", type=int, default=60, help="sim ticks per step call")
    parser.add_argument(
        "--race-ticks", type=int, default=600, help="sim ticks for the sim_race_* round trip"
    )
    parser.add_argument("--summary", type=Path, default=DEFAULT_SUMMARY)
    args = parser.parse_args()

    result: dict[str, Any]
    if not args.dll.exists():
        result = {
            "ok": False,
            "errors": [
                f"cdylib not found at {args.dll}. Build it first: "
                "cargo build --release -p sim-ffi"
            ],
            "warnings": [],
            "measured": {},
        }
    else:
        try:
            result = run(args)
        except Exception:  # noqa: BLE001 — smoke test must report, never crash silently
            result = {
                "ok": False,
                "errors": [f"unhandled exception: {traceback.format_exc()}"],
                "warnings": [],
                "measured": {},
            }

    result.setdefault("task", "sim_ffi_smoke_test")
    result.setdefault("dll", str(args.dll))
    result.setdefault("car_count", args.car_count)
    result.setdefault("seed", args.seed)

    args.summary.parent.mkdir(parents=True, exist_ok=True)
    args.summary.write_text(json.dumps(result, indent=2, default=str), encoding="utf-8")

    print(json.dumps(result, indent=2, default=str))
    return 0 if result["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
