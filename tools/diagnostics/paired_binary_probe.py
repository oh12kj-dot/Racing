"""Compare a deployed sim_ffi.dll with a variant dll at matched call cadence.

Unified from the former root-level dry-parity.py (mode=parity: assert the
combined trace stays bitwise equal) and field-damage.py (mode=damage: enable
contact consequence on the variant and report first damage / first dynamics
difference). Both dlls are stepped 12 ticks per iteration in lockstep.

Usage:
    python -I tools/diagnostics/paired_binary_probe.py <dist-root> \
        --variant <dll> --mode parity --seed 42 --laps 1 --end 1
    python -I tools/diagnostics/paired_binary_probe.py <dist-root> \
        --variant target/release/sim_ffi.dll --mode damage \
        --seed 42 --laps 5 --end 300 --weather 1 --enable-contact
"""

import argparse
import ctypes as C
import hashlib
import pathlib as P


class Setup(C.Structure):
    _fields_ = [(x, C.c_uint32) for x in ["preset", "mixed", "dr", "geom"]] + [
        ("seed", C.c_uint64), ("arm", C.c_uint32), ("laps", C.c_uint32)]


class Clock(C.Structure):
    _fields_ = [("tick", C.c_uint64), ("green", C.c_uint64),
                ("open", C.c_double), ("close", C.c_double)]


class Status(C.Structure):
    _fields_ = [(x, C.c_uint32) for x in
                "car position laps pit stops compound stint pace run dnf".split()] + \
               [(x, C.c_double) for x in
                "s t v fuel temp1 temp2 gap interval laptime".split()]


class Pose(C.Structure):
    _fields_ = [("p", C.c_double * 3), ("q", C.c_double * 4)]


class Pedals(C.Structure):
    _fields_ = [("brake", C.c_double), ("throttle", C.c_double)]


class Pass(C.Structure):
    _fields_ = [("tick", C.c_uint64), ("car", C.c_uint32), ("opponent", C.c_int32)]


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("root", type=P.Path, help="deployed package root (has SimAssets/ and Binaries/)")
    ap.add_argument("--variant", type=P.Path, required=True, help="variant sim_ffi.dll path")
    ap.add_argument("--mode", choices=["parity", "damage"], required=True)
    ap.add_argument("--seed", type=int, default=42)
    ap.add_argument("--laps", type=int, default=1)
    ap.add_argument("--end", type=int, default=1, help="loop end unit; iterations = end*5")
    ap.add_argument("--weather", type=int, default=0, help="damage mode weather preset")
    ap.add_argument("--enable-contact", action="store_true", help="damage mode: enable contact consequence on variant")
    args = ap.parse_args()

    root = args.root.resolve()
    seed, laps, end = args.seed, args.laps, args.end

    def read(p):
        return (root / "SimAssets" / p).read_bytes()

    def add(path, with_weather):
        lib = C.CDLL(str(path.resolve()))
        p = C.c_void_p()
        setup = Setup(2, 3, 1, 1, seed, 1, laps)
        if with_weather:
            rc = lib.sim_race_create_with_weather(
                read("tracks/aoyama_ring.track.json"),
                read("vehicles/gt_proto_a.spec.json"),
                read("tracks/aoyama_ring.pit.json"),
                C.byref(setup), args.weather, C.byref(p))
        else:
            rc = lib.sim_race_create_with_setup(
                read("tracks/aoyama_ring.track.json"),
                read("vehicles/gt_proto_a.spec.json"),
                read("tracks/aoyama_ring.pit.json"),
                C.byref(setup), C.byref(p))
        assert rc == 0, rc
        assert lib.sim_race_set_venue(p, read("tracks/aoyama_ring.venue.json")) == 0
        return lib, p

    def inspect(lib, p):
        cl = Clock(); status = (Status * 24)(); pose = (Pose * 24)()
        ped = (Pedals * 24)(); n = C.c_uint32(); passes = (Pass * 4096)()
        assert lib.sim_race_clock(p, C.byref(cl)) == 0
        assert lib.sim_race_car_status(p, status, 24, C.byref(n)) == 0 and n.value == 24
        assert lib.sim_race_body_poses(p, pose, 24, C.byref(n)) == 0 and n.value == 24
        assert lib.sim_race_pedals(p, ped, 24, C.byref(n)) == 0 and n.value == 24
        assert lib.sim_race_passes(p, passes, 4096, C.byref(n)) == 0
        return cl, status, bytes(cl) + bytes(status) + bytes(pose) + bytes(ped) + \
            b"".join(bytes(passes[i]) for i in range(n.value))

    with_weather = args.mode == "damage"
    stock = add(root / "Binaries/Win64/sim_ffi.dll", with_weather)
    variant = add(args.variant, with_weather)

    if args.mode == "parity":
        dig = hashlib.sha256()
        cl = st = None
        for i in range(end * 5):
            for lib, r in (stock, variant):
                assert lib.sim_race_step(r, 12) == 0
            cl, st, x = inspect(*stock)
            _, _, y = inspect(*variant)
            assert x == y, (seed, laps, i, cl.tick)
            dig.update(x)
        for lib, r in (stock, variant):
            lib.sim_race_destroy(r)
        print({"seed": seed, "laps_selected": laps, "pairs": i + 1,
               "per_car_ticks": 24 * (i + 1), "clock": cl.tick,
               "pits_so_far": sum(c.stops for c in st),
               "same_raw_combined_sha256": dig.hexdigest()})
        return

    # damage mode (former field-damage.py)
    if args.enable_contact:
        assert variant[0].sim_race_enable_contact_consequence(variant[1], 1) == 0
    dmg = (C.c_double * 24)(); wr = C.c_uint32()
    active_first = {}; first_diff = None; prior_equal = 0
    dig = hashlib.sha256()
    a = b = None
    for i in range(end * 5):
        for lib, r in (stock, variant):
            assert lib.sim_race_step(r, 12) == 0
        (cl, a, x), (_, b, y) = inspect(*stock), inspect(*variant)
        assert variant[0].sim_race_contact_power_loss(variant[1], dmg, 24, C.byref(wr)) == 0 and wr.value == 24
        t = cl.tick / 60
        for j, v in enumerate(dmg):
            if j + 1 not in active_first and v > 0:
                assert 0.06 <= v <= 0.12
                active_first[j + 1] = t
                print("new damage", t, j + 1, round(v, 5), "lap", b[j].laps,
                      "s", round(b[j].s, 1), "v", round(b[j].v, 2), flush=True)
        if x != y and first_diff is None:
            assert active_first and args.enable_contact, (t, args.weather, args.enable_contact)
            first_diff = t
            print("first dynamics difference", t, flush=True)
        if first_diff is None:
            prior_equal += 1; dig.update(x)
        if i % 300 == 299:
            f = lambda field: [sum(c.laps > laps and not c.dnf for c in field),
                               sum(c.dnf != 0 for c in field),
                               sum(c.stops for c in field),
                               sum(c.v < 10.0 and c.run == 0 and c.pit == 0 and c.laps <= laps for c in field)]
            print("t", t, "stock", f(a), "variant", f(b), "triggered", list(active_first), flush=True)
    for lib, r in (stock, variant):
        lib.sim_race_destroy(r)
    print("exact prefix samples", prior_equal, "sha", dig.hexdigest(),
          "first diff", first_diff, "triggered", active_first)
    print("terminal each car: stock,variant",
          [(j + 1, (x.laps, x.run, x.dnf, x.stops, round(x.s, 2), round(x.v, 2)),
            (y.laps, y.run, y.dnf, y.stops, round(y.s, 2), round(y.v, 2)))
           for j, (x, y) in enumerate(zip(a, b))], flush=True)


if __name__ == "__main__":
    main()
