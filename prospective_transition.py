"""Causal gentle-gap terminal witness and separate realized-race oracle."""
from wave_calibrate import *
from wave_calibration_clock import corrected,packets
from public_roster_preview import profiles
from wave_world_bodies import LENGTH,FRAMES,STATIONS
from bisect import bisect_right
from itertools import product
D=.05
H=3.5
def station_ref(s,profile,s_origin,i):
    p=max(0.,min(len(profile)-1.,wrapd(s-s_origin)/10.))
    k=min(len(profile)-2,int(p));q=p-k
    return (1-q)*profile[k][i]+q*profile[k+1][i]

def lane_term(z,td,tm,profile,origin,branch,at=None):
    s,t,v,yaw,dec=z
    if branch=='held':return t,yaw*.86**(tm/D)
    if branch=='moving':
        off=max(-1.4,min(1.4,td))*min(tm,.6)
        return t+off,yaw*.86**(tm/D)
    prev=station_ref(s,profile,origin,1)
    target=s+v*tm if at is None else at
    now=station_ref(target,profile,origin,1)
    return t+now-prev, station_ref(target,profile,origin,2)

def sim(cars,td,ego,target,profile,gentle,branches):
    lead,ego0=cars[target],cars[ego]
    start=ego0[0]; t0=ego0[1]
    own_speed=ego0[2]; own_pos=start
    body0=world(start,t0,ego0[3],ego)
    min_gap={i:1e3 for i in cars if i!=ego}
    baseoff=t0-profile[0][1]
    edge=1e3; front_exit=None
    terminal=None
    settle=0.8
    for n in range(int(H/D)+1):
       time=n*D
       t=station_ref(own_pos,profile,start,1)+baseoff
       yaw=station_ref(own_pos,profile,start,2)
       body=world(own_pos,t,yaw,ego)
       frame=FRAMES[max(0,bisect_right(STATIONS,own_pos%LENGTH)-1)]
       road=min(frame[10]-t,frame[11]+t)-body[4]-abs(math.sin(yaw))*body[3]
       edge=min(edge,road)
       terminal=None
       for i,z in cars.items():
          if i==ego:continue
          si,ti,vi,yi,ai=z
          accel=(-2.6 if i==target else 0.) if branches[1]=='brake' else 0.
          lead_pos=si+vi*time+.5*accel*time*time
          lane=lane_term(z,td.get(i,0.),time,profile,start,branches[0],lead_pos)
          if abs(wrapd(lead_pos-own_pos))>75:continue
          b=world(lead_pos,lane[0],lane[1],i)
          long,lat,sep=body_gap(body,b)
          min_gap[i]=min(min_gap[i],sep)
          if i==target:
              other_v=max(0.,vi+accel*time)
              diff=wrapd(lead_pos-own_pos)
              if diff>0. and lat<.15:
                  # A closing terminal state must retain a real braking branch;
                  # a few metres of current gap is not terminal feasibility.
                  need=max(0.,.32*own_speed+(own_speed*own_speed-other_v*other_v)/32.)
                  r=long-need
              else:r=float('inf')
              terminal=(diff,long,lat,other_v-own_speed,r)
       initial=ego0[2]
       public_cap=station_ref(own_pos,profile,start,0)
       # Short no-forcing pace change. Hold instead of hard braking if the
       # intervention is only longitudinal and the range is still large.
       mult=min(1.,time/.35)*min(1.,max(0.,H-time)/settle)
       immediate=min(public_cap,initial+1.0*time)
       desired=immediate-gentle*mult
       rate=max(-2.8,min(1.8,(desired-own_speed)/.50))
       own_pos+=own_speed*D+.5*rate*D*D
       own_speed=max(0.,own_speed+rate*D)
    return edge,min_gap,terminal,own_pos-start

def scoreboard(a,p,k,ego,lead,profile,delta):
    return [sim(a,p,ego,lead,profile,delta,branch) for branch in product(('held','moving','public'),('roll','brake'))]

def oracle(obs,k,ego,lead,slow):
    # Hold the other car realization fixed only to falsify feasibility.
    # This cannot establish a safe actionable flag or claim closed-loop effect.
    rows=[obs.get(k+n*3) for n in range(int(H/D)+1)]
    if any(q is None for q in rows):return None
    own=[q[ego] for q in rows]; ss=[q[0] for q in own]
    dist_lost=0.; worst_front=1e3; worst_rear=1e3; terminal=None
    for n,(scene,state) in enumerate(zip(rows,own)):
        time=n*D
        mult=min(1.,time/.35)*min(1.,max(0.,H-time)/.8)
        dist_lost+=D*slow*mult
        s=state[0]-dist_lost
        q=max(0,bisect_right(ss,s)-1)
        a,b=own[q],own[min(q+1,len(own)-1)]
        m=(s-a[0])/(b[0]-a[0]) if b[0]>a[0] else 0.
        m=min(1.,max(0.,m))
        b0=world(s,a[1]+m*(b[1]-a[1]),a[3]+m*(b[3]-a[3]),ego)
        for i,get in scene.items():
            if i==ego or abs(wrapd(get[0]-s))>40.:continue
            b1=world(get[0],get[1],get[3],i)
            g,t,d=body_gap(b0,b1)
            if i==lead:
                worst_front=min(worst_front,d)
                terminal=(g,t)
            if wrapd(get[0]-s)<0:
                worst_rear=min(worst_rear,d)
    return round(worst_front,2),round(worst_rear,2),terminal

if __name__=='__main__':
   path='pack-packets.txt';obs,delay=load(path); pkt=packets(path)
   public,_=profiles(path)
   for t in (630.,633.,634.,643.,644.,644.5,645.,645.5,646.,646.5,647.):
      k=round((t+2)*60); o=corrected(obs,delay,pkt,k,18)
      if not o or 9 not in o[0]:continue
      a,p=o
      e=obs[k][18]
      target=obs[k][9]
      print(t,'current true pair',np.round(body_gap(world(e[0],e[1],e[3],18),world(target[0],target[1],target[3],9)),2))
      for d in (0.,1.,2.):
          req=scoreboard(a,p,k,18,9,public[k,18],d)
          f=min(q[0] for q in req)
          g=min(q[1].get(9,1e3) for q in req)
          nearest=min((v,i) for row in req for i,v in row[1].items())
          ends=[(round(x[2][1],2),round(x[2][2],2),round(x[2][3],2),round(x[2][4],2)) for x in req if x[2]]
          print(d, 'min road/front/any',round(f,2),round(g,2),nearest,'terminal samples',ends, 'holdout oracle',oracle(obs,k,18,9,d))
