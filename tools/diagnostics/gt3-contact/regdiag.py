from pathlib import Path
exec(Path(__file__).with_name("compare-candidate.py").read_text(encoding="utf-8").split('seconds = int(sys.argv')[0])
h=c.c_void_p();check(d.sim_race_create_with_setup(*data[:3],c.byref(Setup(2,2,1,1,20261211,1,5)),c.byref(h)));check(d.sim_race_set_venue(h,c.c_char_p(data[3])))
clock=Clock();cars=(Status*24)();ped=np.empty((24,2));n=c.c_uint32()
events=[(7,8,11525),(8,9,11595),(16,17,11903),(17,19,11993)]
while True:
 check(d.sim_race_clock(h,c.byref(clock)))
 tick=clock.tick-clock.green
 for a,b,e in events:
  if e-tick in (120,60,30,12,1):
   check(d.sim_race_car_status(h,cars,24,c.byref(n)));check(d.sim_race_pedals(h,ped.ctypes.data_as(c.c_void_p),24,c.byref(n)))
   print(a,b,round(tick/60,3),*[tuple(round(x,2) for x in [*cars[j].other[:3],*ped[j]]) for j in (a,b)])
 if tick>12000:break
 check(d.sim_race_step(h,1))
