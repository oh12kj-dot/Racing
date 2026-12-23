from pathlib import Path
exec(Path(__file__).with_name("compare-candidate.py").read_text(encoding="utf-8").split('seconds = int(sys.argv')[0])
h = c.c_void_p()
check(d.sim_race_create_with_setup(*data[:3], c.byref(Setup(2,2,1,1,42,1,5)), c.byref(h)))
check(d.sim_race_set_venue(h,c.c_char_p(data[3])))
clock=Clock(); cars=(Status*24)(); n=c.c_uint32(); pose=np.empty((24,7)); ped=np.empty((24,2))
for tick in range(2641):
    check(d.sim_race_clock(h,c.byref(clock)))
    if clock.green != 2**64-1 and (28.25 <= (sec:=(clock.tick-clock.green)/60) <= 28.8 or 40.65 <= sec <= 41.05):
        check(d.sim_race_car_status(h,cars,24,c.byref(n)))
        check(d.sim_race_body_poses(h,pose.ctypes.data_as(c.c_void_p),24,c.byref(n)))
        check(d.sim_race_pedals(h,ped.ctypes.data_as(c.c_void_p),24,c.byref(n)))
        a,b=11,13
        x,y,z,w=pose[[a,b],3:].T
        f=np.stack([1-2*(y*y+z*z),2*(x*z-y*w)],axis=1)
        f/=np.linalg.norm(f,axis=1)[:,None]
        o=np.stack([f,np.stack([-f[:,1],f[:,0]],axis=1)],axis=1)
        t=o.reshape(4,2)
        dx=pose[b,[0,2]]-pose[a,[0,2]]
        depth=np.min(np.abs(t@o[0].T)@extent[a]+np.abs(t@o[1].T)@extent[b]-np.abs(t@dx))
        vals=[sec, depth, cars[b].other[2]-cars[a].other[2], *cars[a].other[:3], *cars[b].other[:3], *ped[a], *ped[b], *dx]
        print(','.join(f'{q:.5f}' for q in vals))
    check(d.sim_race_step(h,1))
d.sim_race_destroy(h)
