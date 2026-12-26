"""Find when and where the race makes each effect, straight from the simulation the app records.
usage: py events.py OUT.json [--dll target/release/sim_ffi.dll] [--seconds 240] [--scenes S1,S2,S3,S4]
The thresholds repeat the renderer's own (BrakeLockSmoke.cpp, RaceDust.cpp, RaceImpactFx.cpp, GT3Afterfire.h).
Read only: it steps the same library with the app's setup and never touches crates/**.
"""
import argparse
import ctypes as C
import json
import math
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "tools" / "ue_build"))
from app_race_check import SimCarStatus  # noqa: E402
from ref_digest import SimPose, SimRaceSetup  # noqa: E402

N, HZ = 24, 60
f, u = C.c_float, C.c_uint32


class Wheel(C.Structure):
    _fields_ = [("point", f * 3), ("normal", f * 3), ("load", f), ("slip", f), ("surface", u)]


class Surface(C.Structure):
    _fields_ = [("wheel", Wheel * 4), ("contact_n", f), ("contact_point", f * 3)]


class Slip(C.Structure):
    _fields_ = [("ratio", f * 4)]


class Pedals(C.Structure):
    _fields_ = [("brake", C.c_double), ("throttle", C.c_double)]


class Clock(C.Structure):
    _fields_ = [("sim_tick", C.c_uint64), ("green_tick", C.c_uint64), ("a", C.c_double), ("b", C.c_double)]


SCENES = {  # spec, mixed, arm, rain  (RaceSpectatorGameMode.cpp)
    "S1": ("gt_proto_a", 3, 1, 0), "S2": ("road_supra", 4, 0, 0), "S3": ("formula_x", 0, 1, 0), "S4": ("gt_proto_a", 3, 1, 1)}


def flat_angle(q, v):
    x, y, z, w = q                              # forward = +X rotated
    fx, fz = 1 - 2 * (y * y + z * z), 2 * (x * z - w * y)
    n = math.hypot(fx, fz) * math.hypot(v[0], v[1])
    return math.degrees(math.acos(max(-1, min(1, (fx * v[0] + fz * v[1]) / n)))) if n > 1e-9 else 0.0


def run(lib, name, seconds, seed, laps):
    spec, mixed, arm, rain = SCENES[name]
    A = REPO / "assets"
    st = SimRaceSetup(2, mixed, 1, 1, seed, arm, laps)
    race = C.c_void_p()
    a = ((A / "tracks/aoyama_ring.track.json").read_bytes(), (A / f"vehicles/{spec}.spec.json").read_bytes(), (A / "tracks/aoyama_ring.pit.json").read_bytes(), C.byref(st))
    rc = lib.sim_race_create_with_weather(*a, 1, C.byref(race)) if rain else lib.sim_race_create_with_setup(*a, C.byref(race))
    assert rc == 0, (name, rc, lib.sim_last_error())
    assert lib.sim_race_set_venue(race, (A / "tracks/aoyama_ring.venue.json").read_bytes()) == 0
    B, S, F, L, P, K, w = (SimPose * N)(), (SimCarStatus * N)(), (Surface * N)(), (Slip * N)(), (Pedals * N)(), Clock(), u()
    ev, hist, heat, peak = [], [], [0.0] * N, [0.0] * N
    rpm, fire = (C.c_double * N)(), [dict(load=0, lift=0, n=0, last=0) for _ in range(N)]
    for tick in range(1, int(seconds * HZ) + 1):
        assert lib.sim_race_step(race, 1) == 0
        lib.sim_race_clock(race, C.byref(K))
        for fn, buf in (("body_poses", B), ("car_status", S), ("pedals", P)):
            assert getattr(lib, "sim_race_" + fn)(race, buf, N, C.byref(w)) == 0
        hist.append([tuple(b.position) for b in B]); del hist[:-3]
        if K.sim_tick < K.green_tick or len(hist) < 3:
            continue
        lib.sim_race_surfaces(race, F, N, C.byref(w)); lib.sim_race_wheel_brake_slip(race, L, N, C.byref(w))

        lib.sim_race_engine_rpm(race, rpm, N, C.byref(w))

        def add(kind, c, level, **k):
            ev.append(dict(kind=kind, t=round(tick / HZ, 3), car=c + 1, level=round(float(level), 3), s=round(S[c].s, 1), lat=round(S[c].t, 2), v=round(S[c].speed_mps, 1), **k))
        for c in range(N):
            if S[c].run_state != 0 and S[c].run_state != RUNNING:
                continue
            v, ws = S[c].speed_mps, F[c].wheel
            brake, thr = P[c].brake, P[c].throttle
            heat[c] = heat[c] * math.exp(-1 / HZ / 2.5) + min(brake, 1) * abs(v) / HZ
            if tick % 30 == 0 and heat[c] > 25:
                add("brakeheat", c, heat[c])
            a = fire[c]                              # GT3Afterfire.h, State::Step
            if c % 8 in (0, 5) and v >= 24:
                if thr >= .74 and rpm[c] >= 5400:
                    a["load"] = min(6, a["load"] + 1)
                    if a["load"] == 6: a["lift"] = 18
                else:
                    a["load"] = 0
                    if a["lift"] and thr <= .11:
                        a["lift"] = 0
                        if rpm[c] >= 5000:
                            a["n"] += 1
                            if a["n"] % 3 == c // 5 % 3 and (not a["last"] or tick - a["last"] >= 480):
                                a["last"] = tick; add("afterfire", c, rpm[c])
                    elif a["lift"]: a["lift"] -= 1
            else:
                a["load"] = a["lift"] = 0
            p0, p1, p2 = hist[2][c], hist[1][c], hist[0][c]
            vel = ((p0[0] - p2[0]) * HZ / 2, (p0[2] - p2[2]) * HZ / 2)
            hard = [x.surface in (1, 2, 5) for x in ws]
            if tick % 3 == 0:
                for i in range(4):
                    r, load = -L[c].ratio[i], ws[i].load
                    if hard[i] and v > 13 and brake >= .32 and load >= 650 and r >= .23:
                        add("lock", c, min(1, (r - .21) / .47) * min(1, max(.24, load / 3500)) * min(1, max(.19, (v - 10) / 22)), wheel=i)
                    if hard[i] and load >= 650 and L[c].ratio[i] >= .12 and thr > .3 and v > 2:
                        add("wheelspin", c, L[c].ratio[i], wheel=i)
                ang = flat_angle(B[c].orientation, vel) if v > 5 else 0
                if v > 14 and ang > 10 and any(hard[i] and ws[i].slip >= .2 for i in (2, 3)):
                    add("slide", c, ang)
                for code, kind in ((3, "grass"), (4, "gravel")):
                    n = sum(x.surface == code and x.load > 300 for x in ws)
                    if n and v > 9:
                        add(kind, c, n)
            if v > 35 and any(x.surface == 2 and x.load / 5200 * 63 >= 53.5 for x in ws):
                add("kerb", c, max(x.load for x in ws if x.surface == 2))
            acc = (p0[1] - 2 * p1[1] + p2[1]) * 100 * HZ * HZ
            if v > 50 and acc > 1100:
                add("bottom", c, acc)
            if F[c].contact_n > 2400 and F[c].contact_n > peak[c]:
                peak[c] = F[c].contact_n; add("contact", c, F[c].contact_n)
    lib.sim_race_destroy(race)
    return ev


def groups(ev, gap=0.5):
    """Merge the samples of one car and kind into occurrences."""
    out, last = [], {}
    for e in ev:
        k = (e["kind"], e["car"])
        g = last.get(k)
        if g and e["t"] - g["t1"] <= gap:
            g["t1"] = e["t"]; g["n"] += 1
            if e["level"] > g["level"]:
                g.update(level=e["level"], peak_t=e["t"], s=e["s"], lat=e["lat"], v=e["v"])
        else:
            last[k] = dict(e, t0=e["t"], t1=e["t"], peak_t=e["t"], n=1); out.append(last[k])
    for g in out:
        g.pop("t", None)
    return out


RUNNING = 0
if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("out"); ap.add_argument("--dll", default=str(REPO / "target/release/sim_ffi.dll"))
    ap.add_argument("--seconds", type=float, default=240); ap.add_argument("--scenes", default="S1,S2,S3,S4")
    ap.add_argument("--seed", type=int, default=1812594824); ap.add_argument("--laps", type=int, default=5)
    o = ap.parse_args()
    hdr = (REPO / "crates/sim-ffi/include/sim_ffi.h").read_text("utf-8")
    import re
    RUNNING = int(re.search(r"#define SIM_RUN_RUNNING\s+(\d+)", hdr).group(1))
    lib = C.CDLL(o.dll)
    V, PP = C.c_void_p, C.POINTER
    lib.sim_race_create_with_setup.argtypes = [C.c_char_p] * 3 + [V, PP(V)]
    lib.sim_race_create_with_weather.argtypes = [C.c_char_p] * 3 + [V, u, PP(V)]
    lib.sim_race_set_venue.argtypes = [V, C.c_char_p]
    lib.sim_race_step.argtypes = [V, u]; lib.sim_race_destroy.argtypes = [V]; lib.sim_race_destroy.restype = None
    lib.sim_race_clock.argtypes = [V, V]; lib.sim_last_error.restype = C.c_char_p
    for n in ("body_poses", "car_status", "pedals", "surfaces", "wheel_brake_slip", "engine_rpm"):
        getattr(lib, "sim_race_" + n).argtypes = [V, V, u, PP(u)]
    res = {}
    for s in o.scenes.split(","):
        res[s] = groups(run(lib, s, o.seconds, o.seed, o.laps))
        by = {}
        for g in res[s]:
            by.setdefault(g["kind"], []).append(g)
        print("==", s)
        for k, v in sorted(by.items()):
            v.sort(key=lambda g: -g["level"] * min(g["n"], 20))
            print(f"  {k:10} {len(v):4}  " + " | ".join(f"car{g['car']} t{g['t0']:.1f}-{g['t1']:.1f} pk{g['peak_t']:.2f} s{g['s']:.0f} t{g['lat']:+.1f} v{g['v']:.0f} L{g['level']:g}" for g in v[:4]))
    Path(o.out).write_text(json.dumps(res), "utf-8")
