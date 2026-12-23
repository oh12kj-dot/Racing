"""tools/ue_build/ref_digest.py — APP1 determinism reference.

Calls the same sim_ffi.dll through ctypes with the same setup as the UE game mode
(ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp: Aoyama Ring track + pit, GT Proto A
spec, seed 1, arm SIM_ARM_ALL) and prints the FNV-1a 64 of the body-pose array bytes
after the given number of sim ticks (60 Hz). The UE log line `SIMAPP digest=` must match.

--mode final (G0): hash of the body poses after the last tick.
--mode frames (M1): hash of the body poses of every frame 0..ticks in order (frame 0 is the
state right after creation), the same bytes the UE recording hashes (`SIMAPP digest=`).

--setup create (G0/M1): sim_race_create(seed, arm). --setup app (M2): sim_race_create_with_setup
with the M2-era app race (preset 1 = pb2_current, mixed 1, following-gap fix on, 5 laps;
override with --preset/--mixed/--follow-gap/--laps). These defaults are NOT the current
product setup: the UE game mode now uses SIM_PRESET_APP (2) and mixed 2, or 3 with the
expanded grid (RaceSpectatorGameMode.cpp). For a digest of the product race pass
--preset 2 --mixed 2 (or --mixed 3). The defaults stay as they are because the digests
recorded in docs/app1-results.md were taken with them. With --passes the completed passes
(sim_race_passes) are printed as `REF pass tick= car= opp=`.

Usage: python -I tools/ue_build/ref_digest.py [--ticks 1200] [--mode final|frames] [--setup create|app] [--seed 1] [--arm 1] [--dll ...]
"""
from __future__ import annotations

import argparse
import ctypes
import math
import sys
from ctypes import POINTER, Structure, byref, c_char_p, c_double, c_int32, c_uint32, c_uint64, c_void_p
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]


class SimPose(Structure):
    _fields_ = [("position", c_double * 3), ("orientation", c_double * 4)]


class SimRaceClock(Structure):
    _fields_ = [
        ("sim_tick", c_uint64),
        ("green_tick", c_uint64),
        ("pit_window_open_s", c_double),
        ("pit_window_close_s", c_double),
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


class SimPassEvent(Structure):
    _fields_ = [("tick", c_uint64), ("car", c_uint32), ("opponent", c_int32)]


def fnv1a64(data: bytes) -> int:
    h = 0xCBF29CE484222325
    for b in data:
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--dll", type=Path, default=REPO / "target" / "release" / "sim_ffi.dll")
    ap.add_argument("--ticks", type=int, default=1200)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--arm", type=int, default=1)
    ap.add_argument("--mode", choices=["final", "frames"], default="final")
    ap.add_argument("--setup", choices=["create", "app"], default="create")
    # M2-era defaults (see the module docstring); the product uses --preset 2 --mixed 2/3.
    ap.add_argument("--preset", type=int, default=1)
    ap.add_argument("--mixed", type=int, default=1)
    ap.add_argument("--follow-gap", type=int, default=1)
    ap.add_argument("--laps", type=int, default=5)
    ap.add_argument("--passes", action="store_true")
    ap.add_argument("--chunk", type=int, default=7, help="ticks per sim_race_step call (result must not depend on it)")
    a = ap.parse_args()

    lib = ctypes.CDLL(str(a.dll))
    lib.sim_race_create.argtypes = [c_char_p, c_char_p, c_char_p, c_uint64, c_uint32, POINTER(c_void_p)]
    lib.sim_race_create.restype = c_int32
    lib.sim_race_create_with_setup.argtypes = [c_char_p, c_char_p, c_char_p, POINTER(SimRaceSetup), POINTER(c_void_p)]
    lib.sim_race_create_with_setup.restype = c_int32
    lib.sim_race_passes.argtypes = [c_void_p, POINTER(SimPassEvent), c_uint32, POINTER(c_uint32)]
    lib.sim_race_passes.restype = c_int32
    lib.sim_race_step.argtypes = [c_void_p, c_uint32]
    lib.sim_race_step.restype = c_int32
    lib.sim_race_vehicle_count.argtypes = [c_void_p]
    lib.sim_race_vehicle_count.restype = c_uint32
    lib.sim_race_clock.argtypes = [c_void_p, POINTER(SimRaceClock)]
    lib.sim_race_clock.restype = c_int32
    lib.sim_race_body_poses.argtypes = [c_void_p, POINTER(SimPose), c_uint32, POINTER(c_uint32)]
    lib.sim_race_body_poses.restype = c_int32
    lib.sim_race_destroy.argtypes = [c_void_p]
    lib.sim_race_destroy.restype = None
    lib.sim_last_error.restype = c_char_p
    lib.sim_ffi_abi_version.restype = c_uint32

    assets = REPO / "assets"
    track = (assets / "tracks" / "aoyama_ring.track.json").read_bytes()
    spec = (assets / "vehicles" / "gt_proto_a.spec.json").read_bytes()
    pit = (assets / "tracks" / "aoyama_ring.pit.json").read_bytes()

    race = c_void_p()
    if a.setup == "app":
        st = SimRaceSetup(a.preset, a.mixed, a.follow_gap, a.follow_gap, a.seed, a.arm, a.laps)
        rc = lib.sim_race_create_with_setup(track, spec, pit, byref(st), byref(race))
    else:
        rc = lib.sim_race_create(track, spec, pit, a.seed, a.arm, byref(race))
    if rc != 0:
        print(f"create ({a.setup}) rc={rc} err={lib.sim_last_error()!r}")
        return 1
    cars = lib.sim_race_vehicle_count(race)
    poses = (SimPose * cars)()
    written = c_uint32()

    def read_poses() -> None:
        rc = lib.sim_race_body_poses(race, poses, cars, byref(written))
        if rc != 0 or written.value != cars:
            raise RuntimeError(f"sim_race_body_poses rc={rc} written={written.value}")

    h = 0xCBF29CE484222325
    nan = 0

    def absorb() -> None:
        nonlocal h, nan
        read_poses()
        raw = bytes(poses)
        for b in raw:
            h ^= b
            h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
        nan += sum(0 if math.isfinite(v) else 1 for p in poses for v in list(p.position) + list(p.orientation))

    try:
        chunk = 1 if a.mode == "frames" else a.chunk
        if a.mode == "frames":
            absorb()
        done = 0
        while done < a.ticks:
            n = min(chunk, a.ticks - done)
            rc = lib.sim_race_step(race, n)
            if rc != 0:
                print(f"sim_race_step rc={rc} err={lib.sim_last_error()!r}")
                return 1
            done += n
            if a.mode == "frames":
                absorb()
        if a.mode == "final":
            absorb()
        clock = SimRaceClock()
        lib.sim_race_clock(race, byref(clock))
        print(f"REF abi={lib.sim_ffi_abi_version()}")
        print(f"REF cars={cars}")
        print(f"REF sim_tick={clock.sim_tick}")
        print(f"REF nan={nan}")
        if a.mode == "frames":
            print(f"REF frames_hashed={a.ticks + 1}")
        if a.passes:
            cap = 4096
            buf = (SimPassEvent * cap)()
            got = c_uint32()
            lib.sim_race_passes(race, buf, cap, byref(got))
            for i in range(got.value):
                print(f"REF pass tick={buf[i].tick} car={buf[i].car} opp={buf[i].opponent}")
            print(f"REF passes={got.value}")
        print(f"REF digest=0x{h:016x}")
    finally:
        lib.sim_race_destroy(race)
    return 0


if __name__ == "__main__":
    sys.exit(main())
