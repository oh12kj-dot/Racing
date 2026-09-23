"""tools/sim_ffi_smoke/smoke_test.py

HOST-SIDE script. Plain Python 3 (no `unreal` import, no UE process involved
at all). Proves the `sim-ffi` C ABI works in isolation, before any C++/UE5
work exists (DECISIONS.md ADR-0007 §4: "(b) ホスト側 Python の `ctypes`
スモークテスト... UE5 の C++ が一切無くても検証可能").

What it does:
  1. Loads the `sim_ffi` cdylib built by `cargo build --release -p sim-ffi`
     (default: target/release/sim_ffi.dll, override with --dll).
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
  7. Writes a JSON summary, following this project's existing host-tool
     convention (tools/ue_python/*.py + tools/ue_python/README.md's
     "success/failure regardless" summary contract): `ok: true/false` plus
     the measured values, so the result is machine-checkable and not just
     print-based.

Usage:
    python tools/sim_ffi_smoke/smoke_test.py
    python tools/sim_ffi_smoke/smoke_test.py --dll target/release/sim_ffi.dll \
        --car-count 24 --seed 1 --sim-ticks 300 --summary build/sim_ffi_smoke/smoke_test.summary.json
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
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]

# Aoyama Ring's length, from crates/sim-core/tests/grid_spawn.rs
# (`assert!((wv.track_length() - 4139.0).abs() < 2.0)`) — used only to detect
# a lap-crossing wraparound in `s` when checking monotonicity below. This is
# specific to the bundled track asset this smoke test always loads; it is not
# a general sim-ffi contract (the C ABI itself exposes no track-length getter,
# matching ADR-0007's minimal scope).
AOYAMA_RING_LENGTH_M = 4139.0

DEFAULT_DLL = REPO_ROOT / "target" / "release" / "sim_ffi.dll"
DEFAULT_TRACK = REPO_ROOT / "assets" / "tracks" / "aoyama_ring.track.json"
DEFAULT_SPEC = REPO_ROOT / "assets" / "vehicles" / "gt_proto_a.spec.json"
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


SIM_OK = 0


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

    return {"ok": len(errors) == 0, "errors": errors, "warnings": warnings, "measured": measured}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dll", type=Path, default=DEFAULT_DLL)
    parser.add_argument("--track", type=Path, default=DEFAULT_TRACK)
    parser.add_argument("--spec", type=Path, default=DEFAULT_SPEC)
    parser.add_argument("--car-count", type=int, default=24)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--sim-ticks", type=int, default=300, help="total sim ticks to run")
    parser.add_argument("--chunk", type=int, default=60, help="sim ticks per sim_world_step call")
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
