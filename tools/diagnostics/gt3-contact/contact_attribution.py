import os, sys, csv
from pathlib import Path
folder = Path(__file__).parent
name = sys.argv[1]
os.environ["RACING_MEASURE_DLL"] = str((folder / name).resolve())
source = (folder / "compare-candidate.py").read_text(encoding="utf-8").split("def run(")[0]
exec(source)
h = c.c_void_p()
check(d.sim_race_create_with_setup(*data[:3], c.byref(Setup(2, 2, 1, 1, 20261211, 1, 5)), c.byref(h)))
records = []
try:
    check(d.sim_race_set_venue(h, c.c_char_p(data[3])))
    assert d.sim_race_vehicle_count(h) == 24
    clock = Clock()
    pose = np.empty((24, 7))
    pose_ptr = pose.ctypes.data_as(c.c_void_p)
    count = c.c_uint32()
    prev_delta = None
    while True:
        check(d.sim_race_clock(h, c.byref(clock)))
        if clock.green != 2**64 - 1:
            tick = clock.tick - clock.green
            check(d.sim_race_body_poses(h, pose_ptr, 24, c.byref(count)))
            assert count.value == 24 and np.isfinite(pose).all()
            x, y, z, w = pose[:, 3:].T
            fwd = np.stack([1 - 2 * (y*y + z*z), 2 * (x*z - y*w)], axis=1)
            fwd /= np.linalg.norm(fwd, axis=1)[:, None]
            side = np.stack([-fwd[:, 1], fwd[:, 0]], axis=1)
            axes = np.stack([fwd, side], axis=1)
            a, b = axes[first], axes[second]
            test = np.concatenate((a, b), axis=1)
            loc = pose[:, (0,2)]
            delta = loc[second] - loc[first]
            ra = (np.abs(test @ a.swapaxes(1,2)) * extent[first,None,:]).sum(axis=2)
            rb = (np.abs(test @ b.swapaxes(1,2)) * extent[second,None,:]).sum(axis=2)
            projections = (test * delta[:,None,:]).sum(axis=2)
            depths = ra + rb - np.abs(projections)
            axis_ids = depths.argmin(axis=1)
            depth = depths[np.arange(len(first)),axis_ids]
            for k in np.flatnonzero(depth > -0.15):
                axis = test[k,axis_ids[k]] * np.sign(projections[k,axis_ids[k]])
                closing = -60 * ((delta[k] - prev_delta[k]) @ axis) if prev_delta is not None else float("nan")
                records.append([tick, int(first[k]), int(second[k]), float(depth[k]), float(closing), *loc[first[k]], *loc[second[k]]])
            prev_delta = delta
            if tick >= 18000:
                break
        check(d.sim_race_step(h, 1))
    cars = (Status * 24)()
    check(d.sim_race_car_status(h, cars, 24, c.byref(count)))
    events = (Pass * 4096)()
    check(d.sim_race_passes(h, events, len(events), c.byref(count)))
    print([(car.car,car.run,car.dnf) for car in cars if car.run], count.value)
finally:
    d.sim_race_destroy(h)
with (folder / (Path(name).stem + "-attribution.csv")).open("w", newline="") as f:
    writer = csv.writer(f)
    writer.writerow(["tick", "first", "second", "depth", "normal_closing", "first_x", "first_z", "second_x", "second_z"])
    writer.writerows(records)
