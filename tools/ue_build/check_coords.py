"""tools/ue_build/check_coords.py — APP1 M1 coordinate-conversion check.

Reads the `SIMAPP coord` lines that the UE game mode logs (car 0 at a few frames: the sim pose
and the converted UE location / forward / right / up vectors) and checks them against the
Python conversions:

* location: tools/ue_python/build_scene.py `_sim_to_ue(x, z, y)` = (x, z, y) * 100 cm (exact);
* axes: independent of the C++ quaternion formula — sim quaternion -> rotation matrix, car-local
  +X forward / +Z right / +Y up rotated into sim world, then the same (x, z, y) axis map;
* heading (reported, not a gate): tools/ue_python/bake_sim_ffi.py's yaw = atan2(dz, dx) of a
  position delta. bake uses a forward chord over 3 ticks, which leads the body in a corner, so
  this script uses the central difference over +-1 tick (the travel direction at the frame).
  The body yaw differs from the travel direction by the slip angle, which is physics, not a
  conversion error; the conversion itself is gated by the exact location and axes checks.

Usage: python -I tools/ue_build/check_coords.py target/app1/m1_run.log
"""
from __future__ import annotations

import ctypes
import math
import re
import sys
from ctypes import POINTER, Structure, byref, c_char_p, c_double, c_int32, c_uint32, c_uint64, c_void_p
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
LINE = re.compile(r"SIMAPP coord frame=(\d+) sim_pos=(\S+) sim_quat=(\S+) ue_loc=(\S+) ue_fwd=(\S+) ue_right=(\S+) ue_up=(\S+)")


class SimPose(Structure):
    _fields_ = [("position", c_double * 3), ("orientation", c_double * 4)]


def vec(s: str) -> list[float]:
    return [float(v) for v in s.split(",")]


def rotate(q: list[float], v: list[float]) -> list[float]:
    x, y, z, w = q
    m = [
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ]
    return [sum(m[r][c] * v[c] for c in range(3)) for r in range(3)]


def axis_map(v: list[float]) -> list[float]:
    return [v[0], v[2], v[1]]


def heading_yaw_deg(frames: list[int]) -> dict[int, float]:
    lib = ctypes.CDLL(str(REPO / "target" / "release" / "sim_ffi.dll"))
    lib.sim_race_create.argtypes = [c_char_p, c_char_p, c_char_p, c_uint64, c_uint32, POINTER(c_void_p)]
    lib.sim_race_create.restype = c_int32
    lib.sim_race_step.argtypes = [c_void_p, c_uint32]
    lib.sim_race_body_poses.argtypes = [c_void_p, POINTER(SimPose), c_uint32, POINTER(c_uint32)]
    lib.sim_race_destroy.argtypes = [c_void_p]
    a = REPO / "assets"
    race = c_void_p()
    rc = lib.sim_race_create((a / "tracks/aoyama_ring.track.json").read_bytes(),
                             (a / "vehicles/gt_proto_a.spec.json").read_bytes(),
                             (a / "tracks/aoyama_ring.pit.json").read_bytes(), 1, 1, byref(race))
    assert rc == 0, rc
    poses = (SimPose * 24)()
    n = c_uint32()
    out: dict[int, float] = {}
    tick = 0
    try:
        for f in sorted(frames):
            lib.sim_race_step(race, f - 1 - tick)
            lib.sim_race_body_poses(race, poses, 24, byref(n))
            x0, z0 = poses[0].position[0], poses[0].position[2]
            lib.sim_race_step(race, 2)
            lib.sim_race_body_poses(race, poses, 24, byref(n))
            tick = f + 1
            dx, dz = poses[0].position[0] - x0, poses[0].position[2] - z0
            out[f] = math.degrees(math.atan2(dz, dx)) if math.hypot(dx, dz) > 1e-3 else float("nan")
    finally:
        lib.sim_race_destroy(race)
    return out


def main() -> int:
    log = Path(sys.argv[1] if len(sys.argv) > 1 else REPO / "target/app1/m1_run.log")
    rows = [LINE.search(l) for l in log.read_text(encoding="utf-8", errors="replace").splitlines()]
    rows = [r for r in rows if r]
    if not rows:
        print("no SIMAPP coord lines")
        return 1
    headings = heading_yaw_deg([int(r.group(1)) for r in rows])
    ok = True
    for r in rows:
        f = int(r.group(1))
        p, q = vec(r.group(2)), vec(r.group(3))
        loc, fwd, right, up = (vec(r.group(i)) for i in range(4, 8))
        want_loc = [p[0] * 100, p[2] * 100, p[1] * 100]
        n = math.sqrt(sum(c * c for c in q))
        qn = [c / n for c in q]
        want = {
            "fwd": axis_map(rotate(qn, [1, 0, 0])),
            "right": axis_map(rotate(qn, [0, 0, 1])),
            "up": axis_map(rotate(qn, [0, 1, 0])),
        }
        got = {"fwd": fwd, "right": right, "up": up}
        loc_err = max(abs(a - b) for a, b in zip(loc, want_loc))
        ax_err = max(abs(a - b) for k in want for a, b in zip(got[k], want[k]))
        body_yaw = math.degrees(math.atan2(fwd[1], fwd[0]))
        hy = headings.get(f, float("nan"))
        dyaw = (body_yaw - hy + 180) % 360 - 180 if not math.isnan(hy) else float("nan")
        row_ok = loc_err < 1e-3 and ax_err < 1e-6
        ok &= row_ok
        print(f"frame={f} loc_err_cm={loc_err:.2e} axes_err={ax_err:.2e} body_yaw={body_yaw:.3f} "
              f"travel_yaw={hy:.3f} slip_deg={dyaw:.3f} {'OK' if row_ok else 'FAIL'}")
    print("coords", "PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
