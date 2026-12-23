from pathlib import Path
exec(Path(__file__).with_name("compare.py").read_text(encoding="utf-8").split("seconds = int(sys.argv")[0])
h=c.c_void_p()
check(d.sim_race_create_with_setup(*data[:3],c.byref(Setup(2,2,1,int(sys.argv[1]),42,1,5)),c.byref(h)))
check(d.sim_race_set_venue(h,c.c_char_p(data[3])))
clock=Clock(); cars=(Status*24)(); n=c.c_uint32();pose=np.empty((24,7))
for i in range(18000):
    check(d.sim_race_clock(h,c.byref(clock)))
    if clock.green!=2**64-1:
        sec=(clock.tick-clock.green)/60
        check(d.sim_race_car_status(h,cars,24,c.byref(n)))
        a=cars[11];s,t,v=a.other[:3]
        check(d.sim_race_body_poses(h,pose.ctypes.data_as(c.c_void_p),24,c.byref(n)))
        ds=np.linalg.norm(pose[:,[0,2]]-pose[11,[0,2]],axis=1);ds[11]=1e9
        if i%6==0 or a.run: print(f"{sec:.3f},{clock.tick},{s:.2f},{t:.2f},{v:.2f},{ds.argmin()},{ds.min():.2f},{a.run},{a.dnf}")
        if a.run or sec>=120: break
    check(d.sim_race_step(h,1))
d.sim_race_destroy(h)
