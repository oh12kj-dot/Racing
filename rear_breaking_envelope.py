from wave_calibrate import *
from wave_calibration_clock import corrected,packets
from wave_world_bodies import STATIONS,FRAMES,LENGTH
from bisect import bisect_right
from itertools import product

def geometry(a,lanes, pa, v, elapsed, t, td, others, ahead):
    s=a[0]+pa
    base_vel=max(2.,v)
    ego=world(s,t,math.atan2(td,base_vel),13)
    fr=FRAMES[max(0,bisect_right(STATIONS,s%LENGTH)-1)]
    left,right=fr[10:12]
    lip=min(left-t,right+t)-(ego[4]+abs(td/base_vel)*ego[3])
    nearest=float('inf'); who=None
    for j,z in others.items():
        if j==13:continue
        if j==18:
            center=a[0]+ahead
        else:
            # At least delayed braking and physically stronger braking are
            # kept as separate alternatives, with no secret peer lane plan.
            center=z[0]+moving(z[2],lanes['peer_brake'],max(0.,elapsed-.15))+z[2]*min(elapsed,.15)
        if abs(wrapd(center-s))>16.:
            continue
        sideways=lanes['drift']*max(-1.5,min(1.5,z[5]))*min(elapsed,.6)
        before=world(center,z[1]+sideways,z[3],j)
        distance=body_gap(ego,before)[2]
        if distance<nearest:nearest=distance; who=j
    return lip,nearest,who

def moving(v,a,t):
    dec=min(t,v/a) if a>0 else t
    return v*dec-.5*a*dec*dec

def band_eval(ego, t, trials, variant):
    k=round((t+2)*60)
    init=corrected(native,view,meta,k,ego)
    if init is None: return None
    f,td=init
    old=native[k][ego]
    g=body_gap(world(*old[:2],old[3],ego),world(*f[18][:2],f[18][3],18))[0]
    estimates=[]
    others={j:(*z,td.get(j,0.)) for j,z in f.items()}
    for dec,lag,imp,pd,dr in trials:
       pos=0.; v=max(0.,old[2]); now=max(0.,f[18][2]); lead=0.
       physical=max(5.,old[5])
       along_lat_budget=variant['a_lateral']
       # Keep combined demand inside the simple instrumented brake envelope.
       ego_dec=physical*math.sqrt(max(0.,1.-(along_lat_budget/16.)**2))*variant.get('traction',1.)
       worst=1e8; leave=None; road=1e8; close=1e8; who=None
       for j in range(151):
          time=j*.02
          # Impulse is a possibility only if causal public/traffic forecast
          # cannot certify the middle car's front gap through the interval.
          if j==50: now=max(0.,now-imp)
          phase=max(0.,min(1.,(time-lag)/variant['duration']))
          switch=phase**3*(10.+phase*(-15.+6.*phase))*variant['move']
          # Crossing measured envelope needs both body width and yaw margin.
          d_lat=30.*phase**2*(1.-phase)**2*variant['move']/variant['duration']
          if j%5==0:
             # Note center separation from matched initial observation rather
             # than from a hypothetical bumper reference.
             clear,sep,id=geometry(old,dict(peer_brake=pd,drift=dr),pos,v,time,old[1]+switch,
                                   d_lat,others,wrapd(f[18][0]-old[0])+lead)
             road=min(road,clear)
             if sep<close:close=sep;who=id
          lane_clear=abs(switch)>2.45
          if lane_clear and leave is None:leave=time
          if not lane_clear:worst=min(worst,lead-pos+g)
          pos+=v*.02; lead+=now*.02
          if time>=lag:
             ramp=max(.02,variant.get('ramp',.02))
             begin=time-lag
             soft=variant.get('soft',0.)
             if soft and begin<variant.get('soft_span',.3):
                 demand=min(ego_dec,soft)*min(1.,(begin+.02)/ramp)
             elif soft:
                 slope=min(1.,(begin-variant['soft_span']+.02)/ramp)
                 demand=min(ego_dec,soft)+(ego_dec-min(ego_dec,soft))*slope
             else:
                 demand=ego_dec*min(1.,(begin+.02)/ramp)
             v=max(0.,v-demand*.02)
          now=max(0.,now-dec*.02)
       estimates.append((round(worst,2),leave,round(road,2),round(close,2),who,imp))
    return g,estimates
native,view=load('pack-packets.txt');meta=packets('pack-packets.txt')
trials=list(product((9.,13.,17.),(.10,.25,.30),(0.,4.),(0.,6.,15.),(0.,1.)))
if __name__=='__main__':
 for t in (655.8,656.,656.3,656.5,656.6,656.65,656.7,656.75,656.9,657.0,657.2,657.5):
   k=round((t+2)*60)
   if k not in native or 18 not in view[k,13]:continue
   b=round(view[k,13][18][4],2)
   def out(z):
      groups=[[x for x in z[1] if x[-1]==v] for v in (0,4)]
      return [(round(float(min(x[0] for x in f)),2),min(x[2] for x in f),float(min(x[3] for x in f)),sorted({x[4] for x in f if x[3]<0.})) for f in groups]
   specs=[
       dict(a_lateral=0.,move=0.,duration=2.),
       dict(a_lateral=0.,move=0.,duration=2.,ramp=.20),
       dict(a_lateral=0.,move=0.,duration=2.,ramp=.35,traction=.92),
       dict(a_lateral=0.,move=0.,duration=2.,soft=3.,soft_span=.3,ramp=.20),
       dict(a_lateral=4.1,move=2.7,duration=2.),
   ]
   print(t,'seen decel',b,[out(band_eval(13,t,trials,x))for x in specs])
