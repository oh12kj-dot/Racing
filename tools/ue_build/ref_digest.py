"""tools/ue_build/ref_digest.py — APP1 determinism reference.

Calls the same sim_ffi.dll through ctypes with the same setup as the UE game mode
(ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp: Aoyama Ring track + pit, GT Proto A
spec, seed 1, arm SIM_ARM_ALL) and prints the FNV-1a 64 of the body-pose array bytes
after the given number of sim ticks (60 Hz). The UE log line `SIMAPP digest=` must match.

Usage: python -I tools/ue_build/ref_digest.py [--ticks 1200] [--seed 1] [--arm 1] [--dll ...]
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
    ap.add_argument("--chunk", type=int, default=7, help="ticks per sim_race_step call (result must not depend on it)")
    a = ap.parse_args()

    lib = ctypes.CDLL(str(a.dll))
    lib.sim_race_create.argtypes = [c_char_p, c_char_p, c_char_p, c_uint64, c_uint32, POINTER(c_void_p)]
    lib.sim_race_create.restype = c_int32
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
    rc = lib.sim_race_create(track, spec, pit, a.seed, a.arm, byref(race))
    if rc != 0:
        print(f"sim_race_create rc={rc} err={lib.sim_last_error()!r}")
        return 1
    try:
        done = 0
        while done < a.ticks:
            n = min(a.chunk, a.ticks - done)
            rc = lib.sim_race_step(race, n)
            if rc != 0:
                print(f"sim_race_step rc={rc} err={lib.sim_last_error()!r}")
                return 1
            done += n
        cars = lib.sim_race_vehicle_count(race)
        poses = (SimPose * cars)()
        written = c_uint32()
        rc = lib.sim_race_body_poses(race, poses, cars, byref(written))
        if rc != 0 or written.value != cars:
            print(f"sim_race_body_poses rc={rc} written={written.value}")
            return 1
        clock = SimRaceClock()
        lib.sim_race_clock(race, byref(clock))
        nan = sum(
            0 if math.isfinite(v) else 1
            for p in poses
            for v in list(p.position) + list(p.orientation)
        )
        print(f"REF abi={lib.sim_ffi_abi_version()}")
        print(f"REF cars={cars}")
        print(f"REF sim_tick={clock.sim_tick}")
        print(f"REF nan={nan}")
        print(f"REF digest=0x{fnv1a64(bytes(poses)):016x}")
    finally:
        lib.sim_race_destroy(race)
    return 0


if __name__ == "__main__":
    sys.exit(main())
