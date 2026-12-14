"""Replay read-only telemetry from an installed nine-family ROAD DLL."""
import ctypes as C
import json
import sys
from pathlib import Path

from paired_binary_probe import Setup, Status, Pedals

root, seed, example_log, selected_car = Path(sys.argv[1]), int(sys.argv[2]), Path(sys.argv[3]), int(sys.argv[4])
records = {}
for row in example_log.read_text(encoding="utf-8-sig").splitlines():
    if not row.startswith("EGO "):
        continue
    fields = dict(x.split("=", 1) for x in row.split() if "=" in x)
    if int(fields["id"]) == selected_car:
        records[int(fields["tick"])] = (
            int(fields["n"]), tuple(float(fields[key]) for key in ("s", "t", "speed"))
        )
assert records, "no matching native slow samples for this driver"

dll = (root / "Binaries/Win64/sim_ffi.dll").resolve()
lib = C.CDLL(str(dll))
V, S, U, P = C.c_void_p, C.c_char_p, C.c_uint32, C.POINTER
api = {
    "sim_race_create_with_weather": (S, S, S, P(Setup), U, P(V)),
    "sim_race_step": (V, U),
    "sim_race_set_venue": (V, S),
    "sim_race_car_status": (V, P(Status), U, P(U)),
    "sim_race_pedals": (V, P(Pedals), U, P(U)),
    "sim_race_destroy": (V,),
}
for name, argtypes in api.items():
    function = getattr(lib, name)
    function.argtypes = argtypes
    function.restype = None if name.endswith("destroy") else C.c_int32

def asset(path):
    return (root / "SimAssets" / path).read_bytes()

race, setup = V(), Setup(2, 4, 1, 1, seed, 0, 5)
assert lib.sim_race_create_with_weather(
    asset("tracks/aoyama_ring.track.json"), asset("vehicles/road_supra.spec.json"),
    asset("tracks/aoyama_ring.pit.json"), C.byref(setup), 0, C.byref(race)
) == 0
assert lib.sim_race_set_venue(race, asset("tracks/aoyama_ring.venue.json")) == 0
status, pedals, written = (Status * 24)(), (Pedals * 24)(), U()
state_tick = 0
error = 0.0
try:
    for tick, (run, (s, t, v)) in sorted(records.items()):
        assert lib.sim_race_step(race, tick - state_tick) == 0
        state_tick = tick
        assert lib.sim_race_car_status(race, status, 24, C.byref(written)) == 0 and written.value == 24
        assert lib.sim_race_pedals(race, pedals, 24, C.byref(written)) == 0 and written.value == 24
        c = next(c for c in status if c.car + 1 == selected_car)
        error = max(error, abs(c.s - s), abs(c.t - t), abs(c.v - v))
        print(json.dumps(dict(tick=tick, id=selected_car, run=run, s=c.s, t=c.t,
                              kmh=c.v * 3.6, brake=pedals[c.car].brake,
                              throttle=pedals[c.car].throttle)), flush=True)
finally:
    lib.sim_race_destroy(race)
print(f"MAXLOGROUNDING {error:.9g}")
assert error < 1e-5, "installed binary telemetry does not match source-level diagnostic"
