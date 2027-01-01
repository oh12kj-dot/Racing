from gt3_style1_4_grounded_package import *
d=json.loads((p/'gt3-style1-mounted-pedal-deeper-proof.json').read_text());o=dict(np.load(p/'gt3-style1-mounted-pedals-deeper.npz'));H=np.array(d['H']);T=np.array([2.,0.,0.]);q=d['layout']['0'];q['c']=(np.array(q['c'])+T).tolist();q['pv']=(np.array(q['pv'])+T).tolist()
for k in ('move','face','mount'):o['0_'+k]+=T
a,b,c=[x+'_R' for x in ('thigh','shin','foot')];h=H+r[a]
for z in d['records']['0']['rows']:
 A=np.array(z['ankle'])+T;K,ka=chain(h,A,np.array([.8,-.12,1.]),43.5,43.);P={a:(align(r[b]-r[a],K-h),h),b:(align(r[c]-r[b],A-K),K),c:(rot_y(-z['pitch']),A)};z.update(ankle=A.tolist(),knee=K.tolist(),knee_deg=ka,pose={n:{'rotation_from_reference':x.tolist(),'position_cm':y.tolist()}for n,(x,y) in P.items()})
d['additional_brake_fore_aft_cm']=2.;(p/'gt3-style1-mounted-pedal-final-brake-proof.json').write_text(json.dumps(d,indent=2));np.savez(p/'gt3-style1-mounted-pedals-final-brake.npz',**o)
