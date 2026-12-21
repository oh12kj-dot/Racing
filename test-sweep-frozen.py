"""Frozen from align3-37 telemetry; sanity-check swept gate, not a dynamic safety test."""
def simultaneous(gap,vl,ve,d_lat,dlat_dt,lat_extent,horizon):
 for i in range(round(horizon*10)+1):
  dt=i/10
  alive=min(dt,max(0.,vl)/10.)
  gap_at=gap+vl*alive-5*alive**2-ve*dt
  if gap_at<=2.50 and abs(d_lat+dt*dlat_dt)<=lat_extent+.25+.30*dt:return dt
 return None
# #4 vs #2 at t193.30, rapidly clearing across track while 14.4m bumper ahead:
assert simultaneous(14.4,12.5,18.0,0.90,-4.0,3.8,1.0) is None
assert simultaneous(14.4,12.5,18.0,0.90,-4.0,3.8,1.5)==1.1
# #6 vs #2 t291.45 as dangerous broadside remains in ego's physical lane:
assert simultaneous(4.4,36.,37.4,0.17,-0.4,3.8,1.0)==.5
# Interior lane, genuine clear-side stationary hazard:
assert simultaneous(4.4,5.,17.,5.,0.,3.8,1.0) is None
print('PASS: outgoing runoff vs same-lane broadside vs separate lane')
