from wave_calibrate import *
from public_roster_preview import profiles,assess
from roster_perceived_preview import read as public_read

train_csv='wave-cluster-on.txt'
public_csv='wave-public-roster.txt'
truth_train,tv=load(train_csv)
ctx,forecast=load(public_csv)
w=train(truth_train,tv)
P,stock=profiles(public_csv)
v=public_read(public_csv)
print('Causal t654.5-656.2, all forecasts start from exact delayed roster; compare 3s same-pair axle-world/tangent bumper')
ae={j:[[],[]] for j in (9,13)}
counts={'cal':{},'old':{}}
for t in [654.5,654.7,654.9,655.1,655.3,655.5,655.7,655.9,656.1]:
 k=round((t+2)*60)
 f,td=initial(ctx,forecast,k,18)
 c=[predict(f,td,18,w,d,lag) for d in (0,1) for lag in (1,3)]
 q=assess(18,v[k][18],P[k,18],actions=(0.,))[0.]
 gt=truth(truth_train,k,18,[9,13])
 for peer in (9,13):
    ep=(18,9) if peer==9 else (13,18)
    actual=gt[peer][1]
    cs=[i.get(peer,[math.inf]*3)[1] for i in c]
    qs=[i['bumper'].get(ep,math.inf) for i in q]
    if math.isfinite(actual) and all(map(math.isfinite,cs+qs)):
      ae[peer][0].append(abs(float(np.median(qs))-actual))
      ae[peer][1].append(abs(float(np.median(cs))-actual))
    projected=[i.get(peer,[math.inf]*3)[2]<math.inf for i in c]
    if any(projected):counts['cal'].setdefault((peer,'some'),t)
    if all(projected):counts['cal'].setdefault((peer,'all'),t)
    if any(b<1. for b in qs):counts['old'].setdefault(peer,t)
print('Median forecast mean absolute bumper errors (prior uncalibrated, calibrated)',{p:[(len(a),round(float(np.mean(a)),2) if a else None) for a in r] for p,r in ae.items()})
print('First warnings in tested samples',counts)
