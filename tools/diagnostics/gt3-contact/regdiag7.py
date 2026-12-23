from pathlib import Path
exec(Path(__file__).with_name("regdiag.py").read_text(encoding="utf-8").split('events=')[0])
pose=np.empty((24,7)); old=None
while True:
 check(d.sim_race_clock(h,c.byref(clock)))
 k=clock.tick-clock.green
 if k>=10080 and k%15==0:
  check(d.sim_race_body_poses(h,pose.ctypes.data_as(c.c_void_p),24,c.byref(n)));check(d.sim_race_car_status(h,cars,24,c.byref(n)));check(d.sim_race_pedals(h,ped.ctypes.data_as(c.c_void_p),24,c.byref(n)))
  p=pose[7,[0,2]].copy();x,y,z,w=pose[7,3:];f=np.array([1-2*(y*y+z*z),2*(x*z-y*w)])
  if old is not None:
   vel=(p-old)*4; angle=np.degrees(np.arccos(np.clip(vel@f/(np.linalg.norm(vel)*np.linalg.norm(f)),-1,1)))
   print('%6.2f %8.2f %6.2f %6.2f %6.2f %6.2f %4.2f %4.2f'%(k/60,*cars[7].other[:3],np.linalg.norm(vel),angle,*ped[7]),flush=True)
  old=p
 if k>=11530:break
 check(d.sim_race_step(h,1))
