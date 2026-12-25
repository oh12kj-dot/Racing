"""tools/ue_build/app_race_check.py — APP1 M2: does the app's race run to the finish?

Runs sim_race_create_with_setup through the same sim_ffi.dll the UE app loads, and steps it
until every car still running has completed the race distance after
the leader finished (or --max-minutes of race time). Every tick it checks body and wheel poses
for NaN/Inf. A Rust panic would surface as SIM_ERR_PANIC or as the process dying (release
cdylib), either of which fails the run.

Setup: without --formula/--road/--rain it is the M2-era race, preset 1 (pb2_current) with
--mixed (default 1), following-gap fix on unless --follow-gap 0, --laps laps. That is not
the product setup. --formula, --road and --rain switch to preset 2 (SIM_PRESET_APP). The UE
game mode's GT3 race is preset 2 with mixed 2, or 3 with the expanded grid
(RaceSpectatorGameMode.cpp); this tool has no flag for that dry race (--rain --mixed 2/3
is the same field in light rain).

Prints one JSON line: seed, finish tick of the leader, tick when the last running car took
the flag, passes (sim_race_passes), pit stops, DNFs, classification, nan count, ok.

Usage: python -I tools/ue_build/app_race_check.py --seed 1812594828 [--laps 5] [--follow-gap 1]
"""
from __future__ import annotations

import argparse
import ctypes
import json
import math
import sys
from ctypes import POINTER, Structure, byref, c_char_p, c_double, c_int32, c_uint32, c_uint64, c_void_p
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
from ref_digest import SimPassEvent, SimPose, SimRaceSetup  # noqa: E402


class SimCarStatus(Structure):
    _fields_ = [
        ("car", c_uint32), ("position", c_uint32), ("laps", c_uint32), ("pit_phase", c_uint32),
        ("stops", c_uint32), ("compound_id", c_uint32), ("stint_laps", c_uint32), ("pace_mode", c_uint32),
        ("run_state", c_uint32), ("dnf_reason", c_uint32),
        ("s", c_double), ("t", c_double), ("speed_mps", c_double), ("fuel_kg", c_double),
        ("tyre_temp_c", c_double * 2), ("gap_to_leader_s", c_double), ("interval_s", c_double),
        ("last_lap_s", c_double),
    ]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--dll", type=Path, default=REPO / "target" / "release" / "sim_ffi.dll")
    ap.add_argument("--seed", type=int, required=True)
    ap.add_argument("--laps", type=int, default=5)
    ap.add_argument("--follow-gap", type=int, default=1)
    ap.add_argument("--mixed", type=int, default=1)
    ap.add_argument("--max-minutes", type=float, default=30.0)
    ap.add_argument("--formula", action="store_true", help="check the single-make AX-26 5/8 lap race through the full app finish rule")
    ap.add_argument("--road", action="store_true", help="check the 5/8-lap Road Sport desktop field")
    ap.add_argument("--rain", action="store_true", help="use the native light-rain API")
    a = ap.parse_args()
    desktop = a.formula or a.road or a.rain
    if a.road and (a.formula or a.laps not in (5, 8) or a.follow_gap != 1):
        ap.error("Road Sport supports 5 or 8 laps, follow-gap on")
    if a.rain and not (a.formula or a.road or a.mixed in (2, 3)):
        ap.error("use --formula, --road or --mixed 2/3 for rain")
    if a.formula and (a.laps not in (5, 8) or a.follow_gap != 1):
        ap.error("the Formula field supports 5 or 8 laps, follow-gap on")

    lib = ctypes.CDLL(str(a.dll))
    lib.sim_race_create_with_setup.argtypes = [c_char_p, c_char_p, c_char_p, POINTER(SimRaceSetup), POINTER(c_void_p)]
    lib.sim_race_create_with_setup.restype = c_int32
    if a.rain:
        lib.sim_race_create_with_weather.argtypes = [c_char_p, c_char_p, c_char_p, POINTER(SimRaceSetup), c_uint32, POINTER(c_void_p)]
        lib.sim_race_create_with_weather.restype = c_int32
    lib.sim_race_step.argtypes = [c_void_p, c_uint32]
    lib.sim_race_step.restype = c_int32
    for name, t in (("sim_race_body_poses", SimPose), ("sim_race_wheel_poses", SimPose),
                    ("sim_race_car_status", SimCarStatus), ("sim_race_passes", SimPassEvent)):
        fn = getattr(lib, name)
        fn.argtypes = [c_void_p, POINTER(t), c_uint32, POINTER(c_uint32)]
        fn.restype = c_int32
    lib.sim_race_classification.argtypes = [c_void_p, POINTER(c_uint32), c_uint32, POINTER(c_uint32)]
    lib.sim_race_destroy.argtypes = [c_void_p]
    lib.sim_ffi_abi_version.restype = c_uint32
    lib.sim_last_error.restype = c_char_p

    assets = REPO / "assets"
    spec = "vehicles/formula_x.spec.json" if a.formula else "vehicles/road_supra.spec.json" if a.road else "vehicles/gt_proto_a.spec.json"
    st = SimRaceSetup(2 if desktop else 1, 0 if a.formula else 4 if a.road else a.mixed, a.follow_gap, a.follow_gap, a.seed, 0 if a.road else 1, a.laps)
    race = c_void_p()
    inputs = ((assets / "tracks/aoyama_ring.track.json").read_bytes(),
              (assets / spec).read_bytes(),
              (assets / "tracks/aoyama_ring.pit.json").read_bytes(),
              byref(st))
    rc = (lib.sim_race_create_with_weather(*inputs, 1, byref(race)) if a.rain
          else lib.sim_race_create_with_setup(*inputs, byref(race)))
    if rc != 0:
        print(json.dumps({"seed": a.seed, "ok": False, "error": f"create rc={rc} {lib.sim_last_error()!r}"}))
        return 1

    n = 24
    bodies, wheels = (SimPose * n)(), (SimPose * (4 * n))()
    status = (SimCarStatus * n)()
    w = c_uint32()
    nan = 0
    if desktop:
        lib.sim_race_set_venue.argtypes = [c_void_p, c_char_p]
        lib.sim_race_gears.argtypes = [c_void_p, POINTER(c_int32), c_uint32, POINTER(c_uint32)]
        if lib.sim_race_set_venue(race, (assets / "tracks/aoyama_ring.venue.json").read_bytes()):
            lib.sim_race_destroy(race)
            print(json.dumps({"seed": a.seed, "ok": False, "error": "venue setup failed"}))
            return 1
    gears = (c_int32 * n)()
    # Simulation phases (sim_ffi.h): called, in lane, stationary, released, racing.
    pit_events = [[] for _ in range(n)]
    previous = [0] * n
    previous_stint = [0] * n
    fresh_sets = set()
    max_gear = 0
    max_speed = 0.0
    best_lap = math.inf
    at_flag = {}
    leader_finish = None
    legal_winners = set()
    last_flag = None
    max_ticks = int(a.max_minutes * 60 * 60)
    tick = 0
    error = None
    expected_compound = 3 if a.road else 2 if a.rain else 1
    try:
        if desktop:
            rc = lib.sim_race_car_status(race, status, n, byref(w))
            if rc or w.value != n or any(c.compound_id != expected_compound for c in status):
                error = "wrong grid compound or population"
        while error is None and tick < max_ticks:
            rc = lib.sim_race_step(race, 1)
            if rc != 0:
                error = f"step rc={rc} {lib.sim_last_error()!r}"
                break
            tick += 1
            lib.sim_race_body_poses(race, bodies, n, byref(w))
            lib.sim_race_wheel_poses(race, wheels, 4 * n, byref(w))
            for p in list(bodies) + list(wheels):
                for v in list(p.position) + list(p.orientation):
                    if not math.isfinite(v):
                        nan += 1
            rc = lib.sim_race_car_status(race, status, n, byref(w))
            if desktop and (rc or w.value != n or any(c.compound_id != expected_compound for c in status)):
                error = f"wrong compound or population at tick {tick}"
                break
            if a.road and a.laps == 5 and any(c.stops or c.pit_phase for c in status):
                error = f"Road Sport pit activity at tick {tick}"
                break
            if desktop:
                if w.value != n or set(c.car for c in status) != set(range(n)):
                    error = "missing car(s)"
                    break
                if a.formula and (lib.sim_race_gears(race, gears, n, byref(w)) or w.value != n):
                    error = "missing gear telemetry"
                    break
                max_gear = max(max_gear, max(gears))
                for c in status:
                    if c.pit_phase in (3, 4) and previous_stint[c.car] > 0 and c.stint_laps == 0:
                        fresh_sets.add(c.car)
                    previous_stint[c.car] = c.stint_laps
                    if c.pit_phase != previous[c.car]:
                        pit_events[c.car].append((c.pit_phase, c.laps, tick, c.stops, round(c.speed_mps, 3)))
                        previous[c.car] = c.pit_phase
                    max_speed = max(max_speed, c.speed_mps)
                    if c.last_lap_s > 0:
                        best_lap = min(best_lap, c.last_lap_s)
                # Match FFieldFinish: first grid crossing is not the first completed lap.
                if leader_finish is None and any(c.laps > a.laps for c in status):
                    if a.road and a.laps == 8:
                        # Confirm the desktop flag agrees with native checker eligibility.
                        legal_winners = {
                            c.car for c in status if c.run_state == 0 and c.laps == 9 and c.stops == 1
                            and any(phase == 2 and 3 <= lap <= 5 for phase, lap, *_ in pit_events[c.car])
                        }
                        if not legal_winners:
                            error = "desktop chequered without a legal eight-lap finisher"
                            break
                    leader_finish = tick
                    at_flag = {c.car: c.laps for c in status if c.laps <= a.laps}
                if leader_finish is not None:
                    for c in status:
                        if c.car in at_flag and (c.run_state or c.laps > at_flag[c.car]):
                            del at_flag[c.car]
                    if not at_flag:
                        last_flag = tick
                        break
                continue
            running = [c for c in status if c.run_state == 0]
            if leader_finish is None and any(c.laps >= a.laps for c in status):
                leader_finish = tick
            if leader_finish is not None and all(c.laps >= a.laps for c in running):
                last_flag = tick
                break
        passes = (SimPassEvent * 4096)()
        lib.sim_race_passes(race, passes, 4096, byref(w))
        n_passes = w.value
        order = (c_uint32 * n)()
        lib.sim_race_classification(race, order, n, byref(w))
        out = {
            "seed": a.seed,
            "laps": a.laps,
            "follow_gap": a.follow_gap,
            "abi": lib.sim_ffi_abi_version(),
            "leader_finish_tick": leader_finish,
            "all_flagged_tick": last_flag,
            "passes": n_passes,
            "pit_stops": sum(c.stops for c in status),
            "dnf": [c.car for c in status if c.run_state != 0],
            "classification_top10": list(order)[:10],
            "nan": nan,
            "error": error,
        }
        out["ok"] = error is None and nan == 0 and leader_finish is not None and last_flag is not None
        if desktop:
            out.update(road=a.road, rain=a.rain, expected_compound=expected_compound)
            out["ok"] &= not out["dnf"]
        if a.formula:
            out.update(formula=True, max_gear=max_gear, vmax_kmh=max_speed * 3.6, best_lap=best_lap if math.isfinite(best_lap) else None,
                       min_crossings=min(c.laps for c in status), waiting=sorted(at_flag))
            out["ok"] &= not out["dnf"] and math.isfinite(best_lap) and (6 <= max_gear <= 8 if a.rain else max_gear == 8)
        if a.formula or a.road:
            out["pit_events"] = pit_events
            if a.road and a.laps == 8:
                out["road_tyre_sets_replaced"] = len(fresh_sets)
                out["ok"] &= len(fresh_sets) == n and order[0] in legal_winners
                out["leader_at_legal_flag"] = sorted(legal_winners)
                out["min_remaining_fuel_kg"] = round(min(c.fuel_kg for c in status), 3)
                out["ok"] &= out["min_remaining_fuel_kg"] > 0 and last_flag is not None and last_flag <= 1380 * 60
            for c in status:
                events = pit_events[c.car]
                if a.laps == 5:
                    out["ok"] &= not events and c.stops == 0
                else:
                    out["ok"] &= (c.stops == 1 and [e[0] for e in events] == [1, 2, 3, 4, 0]
                                  and 3 <= events[1][1] <= 5 and abs(events[2][4]) < 0.5
                                  and events[3][2] - events[2][2] >= (3 if a.formula else 9.5) * 60)
    finally:
        lib.sim_race_destroy(race)
    print(json.dumps(out))
    return 0 if out["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
