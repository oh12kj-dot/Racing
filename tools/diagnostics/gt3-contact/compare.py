import ctypes as c
import os
from pathlib import Path
import json
import sys
import numpy as np

app = Path(os.environ.get("RACING_APP_DIR","dist/RaceSpectator-unified-dust-1213/RaceSpectator")).resolve()
assets = app / "SimAssets"
data = [(assets / name).read_bytes() for name in (
    "tracks/aoyama_ring.track.json", "vehicles/gt_proto_a.spec.json",
    "tracks/aoyama_ring.pit.json", "tracks/aoyama_ring.venue.json")]
d = c.CDLL(os.environ.get("RACING_MEASURE_DLL", str(app / "Binaries/Win64/sim_ffi.dll")))
d.sim_last_error.restype = c.c_char_p

class Setup(c.Structure):
    _fields_ = [(name, c.c_uint32) for name in (
        "preset", "mixed", "followgap", "geom")] + [
        ("seed", c.c_uint64), ("arm", c.c_uint32), ("laps", c.c_uint32)]

class Clock(c.Structure):
    _fields_ = [("tick", c.c_uint64), ("green", c.c_uint64),
                ("pit_open", c.c_double), ("pit_close", c.c_double)]

class Status(c.Structure):
    _fields_ = [(name, c.c_uint32) for name in (
        "car", "position", "laps", "pit", "stops", "compound", "stint",
        "pace", "run", "dnf")] + [("other", c.c_double * 9)]

class Pass(c.Structure):
    _fields_ = [("tick", c.c_uint64), ("car", c.c_uint32), ("opponent", c.c_int32)]

d.sim_race_create_with_setup.argtypes = [c.c_char_p] * 3 + [
    c.POINTER(Setup), c.POINTER(c.c_void_p)]
spec = [json.loads((assets / f"vehicles/gt3_{name}.spec.json").read_text(encoding="utf-8"))
        for name in ("crest", "flare", "ridge")]
extent = np.array([[q["dimensions"][key] / 2 for key in ("length", "width")]
                   for q in spec] * 8)
first, second = np.triu_indices(24, 1)

def check(status):
    if status:
        raise RuntimeError(d.sim_last_error())

def run(seed, geom, seconds, stride):
    h = c.c_void_p()
    check(d.sim_race_create_with_setup(*data[:3], c.byref(Setup(
        2, 2, 1, geom, seed, 1, 5)), c.byref(h)))
    try:
        check(d.sim_race_set_venue(h, c.c_char_p(data[3])))
        assert d.sim_race_vehicle_count(h) == 24
        clock = Clock()
        pose = np.empty((24, 7))
        pose_ptr = pose.ctypes.data_as(c.c_void_p)
        count = c.c_uint32()
        starts = np.zeros(276, dtype=int)
        threshold_starts = np.zeros(276, dtype=int)
        samples = np.zeros(276, dtype=int)
        prior = np.zeros(276, dtype=bool)
        prior_threshold = prior.copy()
        peak = 0
        peak_pair = ()
        peak_sec = 0
        while True:
            check(d.sim_race_clock(h, c.byref(clock)))
            if clock.green != 2**64 - 1:
                sec = (clock.tick - clock.green) / 60
                check(d.sim_race_body_poses(h, pose_ptr, 24, c.byref(count)))
                assert count.value == 24 and np.isfinite(pose).all()
                # Rotate local +X to world and retain its heading in world X-Z.
                x, y, z, w = pose[:, 3:].T
                fwd = np.stack([1 - 2 * (y*y + z*z), 2 * (x*z - y*w)], axis=1)
                fwd /= np.linalg.norm(fwd, axis=1)[:, None]
                side = np.stack([-fwd[:, 1], fwd[:, 0]], axis=1)
                axes = np.stack([fwd, side], axis=1)
                a, b = axes[first], axes[second]
                test = np.concatenate((a, b), axis=1)
                loc = pose[:, (0, 2)]
                delta = loc[second] - loc[first]
                ra = (np.abs(test @ a.swapaxes(1,2)) * extent[first,None,:]).sum(axis=2)
                rb = (np.abs(test @ b.swapaxes(1,2)) * extent[second,None,:]).sum(axis=2)
                # The four planar SAT axes give the smallest separating translation.
                depth = (ra + rb - np.abs((test * delta[:,None,:]).sum(axis=2))).min(axis=1)
                hit = depth > 0
                hit_threshold = depth > 0.05
                # Count positive transitions separately for every unordered car pair.
                starts += hit & ~prior
                threshold_starts += hit_threshold & ~prior_threshold
                samples += hit
                prior = hit
                prior_threshold = hit_threshold
                k = int(depth.argmax())
                if depth[k] > peak:
                    peak = float(depth[k])
                    peak_pair = (int(first[k]), int(second[k]))
                    peak_sec = sec
                if sec >= seconds:
                    break
            check(d.sim_race_step(h, stride))
        cars = (Status * 24)()
        check(d.sim_race_car_status(h, cars, 24, c.byref(count)))
        assert count.value == 24
        events = (Pass * 4096)()
        check(d.sim_race_passes(h, events, len(events), c.byref(count)))
        print(json.dumps(dict(seed=seed, geom=geom, green_tick=clock.green, end_s=sec,
                              starts=int(starts.sum()), starts_gt_5cm=int(threshold_starts.sum()),
                              pairs=int((starts>0).sum()), pair_seconds=float(samples.sum()*stride/60),
                              peak_m=round(peak, 4), peak_pair=peak_pair, peak_sec=peak_sec,
                              max_laps=max(car.laps for car in cars),
                              finished=sum(car.laps>=5 for car in cars),
                              non_running=sum(car.run!=0 for car in cars),
                              non_running_details=[dict(car=car.car, run=car.run, dnf=car.dnf,
                                                        laps=car.laps) for car in cars if car.run!=0],
                              passes=count.value)),
              flush=True)
    finally:
        d.sim_race_destroy(h)

seconds = int(sys.argv[1]) if len(sys.argv) > 1 else 120
stride = int(sys.argv[2]) if len(sys.argv) > 2 else 3
for seed in ([int(sys.argv[3])] if len(sys.argv) > 3 else (1812594824, 42, 20261211)):
    for geom in ([int(sys.argv[4])] if len(sys.argv) > 4 else (0, 1)):
        run(seed, geom, seconds, stride)
