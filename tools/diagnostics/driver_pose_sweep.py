"""Source-space sweep for adult v2 limb reach with existing GT3 motion curves.
No UE or simulation; checks all extreme recorded display angles and pedal angles.
"""
import json, math, itertools, sys
from pathlib import Path
p=Path(sys.argv[1]);version=sys.argv[2] if len(sys.argv)>2 else 'v7';data=json.loads((p/f'driver-crest-{version}.json').read_text());fit=next(d for d in json.loads((p/'adult-fit-178.json').read_text()) if 'crest' in d['source']);W=[(a-b)/100 for a,b in zip(fit['legacy']['wheel'],data['pelvis_vehicle_cm'])]
def sub(a,b):return [x-y for x,y in zip(a,b)]
def add(a,b):return [x+y for x,y in zip(a,b)]
def mul(a,k):return [x*k for x in a]
def dot(a,b):return sum(x*y for x,y in zip(a,b))
def norm(a):return math.sqrt(dot(a,a))
def cross(a,b):return [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]
def rotate(a,axis,angle):
    axis=mul(axis,1/norm(axis));t=math.radians(angle);return add(add(mul(a,math.cos(t)),mul(cross(axis,a),math.sin(t))),mul(axis,dot(axis,a)*(1-math.cos(t))))
def angle(a,b,l1,l2):
    d=norm(sub(a,b));return math.degrees(math.acos(max(-1,min(1,(l1*l1+l2*l2-d*d)/(2*l1*l2)))))

def two_bone(a,b,l1,l2,pole):
    d=sub(b,a);span=norm(d);u=mul(d,1/span);D=max(abs(l1-l2)+.0015,min(l1+l2-.0015,span));root=sub(b,mul(u,D));center=.5*(D+(l1*l1-l2*l2)/D);bow=math.sqrt(max(0,l1*l1-center*center));bend=sub(pole,mul(u,dot(u,pole)));return root,add(add(root,mul(u,center)),mul(bend,bow/norm(bend))),b

def direction_angle(a,b):return math.degrees(math.acos(max(-1,min(1,dot(a,b)/(norm(a)*norm(b))))))

out={s:{"arm":[],"leg":[],"wrist":[]} for s in data['fitted']};scales={k:0 for k in (1.,.75,.5,.25,0.)};failed=0
reach_max=math.sqrt(.345**2+.28**2-2*.345*.28*math.cos(math.radians(150)))
for deg in range(-53,54):
  for fore,lateral,heave in itertools.product((-.026,0,.032),(-.034,0,.034),(-.0058,0,.0058)):
    targets={}
    for scale in (1.,.75,.5,.25,0.):
      targets={}
      shift=mul([fore*.30,lateral*.32,heave*.35],scale)
      for s,f in data['fitted'].items():
        wrist=add(W,rotate(sub(f['wrist'],W),(1,0,-.32),deg))
        shoulder=add(rotate(rotate(f['shoulder'],(1,0,0),-lateral*185*scale),(0,1,0),-fore*150*scale),shift)
        targets[s]=(shoulder,wrist,norm(sub(shoulder,wrist)))
      if all(v[2]<=reach_max for v in targets.values()):break
    if any(v[2]>reach_max for v in targets.values()):failed+=1
    scales[scale]+=1
    for s,(sh,wr,dist) in targets.items():
      out[s]['arm'].append((dist,angle(sh,wr,.345,.28),deg))
      sign=1 if s=='R' else -1;_,el,w=two_bone(sh,wr,.345,.28,(-.42,sign*.26,-1.));grip=add(W,rotate(sub(data['fitted'][s]['grip'],W),(1,0,-.32),deg));out[s]['wrist'].append(direction_angle(sub(w,el),sub(grip,w)))
for side,f in data['fitted'].items():
    sign=1 if side=='R' else -1;a,b,c,d=f['bone_lengths_m'];legs=[];arms=out[side]['arm'];wrists=out[side]['wrist']
    pivot=[.836, sign*.095,-.201]
    for deg in range(0,24 if side=='R' else 16):
      foot=add(pivot,rotate(sub(f['ankle'],pivot),(0,1,0),deg))
      for fore,lateral,heave in itertools.product((-.026,0,.032),(-.034,0,.034),(-.0058,0,.0058)):
        hip=add(rotate(rotate(f['hip'],(1,0,0),-lateral*185),(0,1,0),-fore*150),[fore*.30,lateral*.32,heave*.35]);reach=norm(sub(hip,foot));legs.append((reach,angle(hip,foot,c,d),deg))
    out[side]={'arm_samples':len(arms),'arm_reach_cm':[min(x[0] for x in arms)*100,max(x[0] for x in arms)*100], 'arm_internal_elbow_deg':[min(x[1] for x in arms),max(x[1] for x in arms)],'arm_over_reach':sum(x[0]>a+b for x in arms),'wrist_deg':[min(wrists),max(wrists)],'wrist_over_60':sum(x>60 for x in wrists),'leg_samples':len(legs),'leg_reach_cm':[min(x[0] for x in legs)*100,max(x[0] for x in legs)*100],'leg_internal_knee_deg':[min(x[1] for x in legs),max(x[1] for x in legs)],'leg_over_reach':sum(x[0]>c+d for x in legs)}
out['both_arms_constraint']={'samples':sum(scales.values()),'scale_counts':scales,'failed':failed,'note':'source-space sweep; Euler composition approximates engine slerp; actual runtime sweep pending'}
(p/f'pose-sweep-{version}.json').write_text(json.dumps(out,indent=2));print(json.dumps(out))
