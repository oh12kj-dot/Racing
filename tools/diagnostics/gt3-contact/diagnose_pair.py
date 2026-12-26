from pathlib import Path
exec(Path(__file__).with_name("beach_trace.py").read_text(encoding="utf-8").split('for i in range')[0])
ped=np.empty((24,2))
for tick in range(2000):
    check(d.sim_race_clock(h,c.byref(clock)))
    if clock.green!=2**64-1 and 26<=(sec:=(clock.tick-clock.green)/60)<=29.2:
        check(d.sim_race_car_status(h,cars,24,c.byref(n)))
        check(d.sim_race_body_poses(h,pose.ctypes.data_as(c.c_void_p),24,c.byref(n)))
        check(d.sim_race_pedals(h,ped.ctypes.data_as(c.c_void_p),24,c.byref(n)))
        if (tick%12==0 or 28.46<=sec<=28.72):
            row=[]
            for j in [11,13,8]:
                x,y,z,w=pose[j,3:]
                yaw=np.degrees(np.arctan2(2*(x*z-y*w),1-2*(y*y+z*z)))
                row+=list(cars[j].other[:3])+[yaw]+list(ped[j])
            print(round(sec,3),' '.join(f'{v:.2f}' for v in row))
    check(d.sim_race_step(h,1))
