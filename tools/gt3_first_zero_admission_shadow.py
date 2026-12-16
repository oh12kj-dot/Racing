"""Same-snapshot native dry Paired first zero admission; no actuator changes."""
from pathlib import Path
import argparse, ast, csv, math
import numpy as np

def native_rows(path):
    for line in Path(path).read_text(encoding='utf8').splitlines():
        if not line.startswith('zero_admit,'):continue
        h,*cols=line.split(',',15)
        names=cols[:14]
        r,p=cols[14].split(']],[')
        # tick,id, s,t,v,age,reaction, half_l,half_w, zero-length,
        # hold-distance,return-length,stock-clear,fresh complete.
        yield np.asarray([float(a) for a in names]),np.asarray(ast.literal_eval(r+']]')),np.asarray(ast.literal_eval('['+p)).reshape((-1,8))

def painted_abreast_horizon(r, half_width_sum, lat_margin=1.0, lateral_accel_allowance=2.0):
    """Permissive upper bound, not a permission to hold until this time."""
    width=float(np.max(r[:,2]-r[:,1]))
    lateral_budget=max(0.,width-2.*half_width_sum-lat_margin)
    return math.sqrt(2.*lateral_budget/lateral_accel_allowance)

def sweep(vals,r,p,h,idx):
    _,_,_,own_y,v,age,reaction,hl,hw,*_=vals
    times=np.linspace(0,h,max(2,math.ceil(60*h)+1))
    own_age=math.ceil(reaction*60.)/60.
    time=age+times
    ego_time=own_age+times
    ds=v*ego_time
    box_age=np.maximum(time,ego_time)
    if ds[-1]>r[-1,0]:return None
    y,yaw,k=[np.interp(ds,r[:,0],r[:,i]) for i in range(6+idx*3,9+idx*3)]
    lo,hi,vprofile,lat=[np.interp(ds,r[:,0],r[:,i]) for i in range(1,5)]
    y+=own_y-r[0,6]
    el=hl*abs(np.cos(yaw))+hw*abs(np.sin(yaw))
    ew=hw*abs(np.cos(yaw))+hl*abs(np.sin(yaw))
    paint=np.min(np.minimum(y-lo-ew,hi-y-ew))
    grip=np.min(.95*lat-v*v*abs(k))
    pace=np.min(vprofile-v)
    if len(p)==0:return paint,grip,pace,99.,99.,0,0.
    L=p[:,5]*abs(np.cos(p[:,7]))+p[:,6]*abs(np.sin(p[:,7]))
    W=p[:,6]*abs(np.cos(p[:,7]))+p[:,5]*abs(np.sin(p[:,7]))
    longitudinal=p[:,1:2]+p[:,3:4]*time-ds
    lateral=p[:,2:3]+p[:,4:5]*time-y
    lon=abs(longitudinal)-L[:,None]-el-box_age**2
    lat=abs(lateral)-W[:,None]-ew-box_age**2
    both=np.maximum(lon,lat)
    protected=np.maximum(lon-10.,lat-1.)
    # Qualified pair-abreast duration (neither physically overlaps nor is
    # merely following). No gained rank is inferred from fixed speed.
    abreast=np.any((abs(longitudinal)<L[:,None]+el)&(lat>0.)&(abs(lateral)<6.),axis=0)
    a,b=np.unravel_index(np.argmin(protected),protected.shape)
    return (float(paint),float(grip),float(pace),float(np.min(both)),float(protected[a,b]),
            int(p[a,0]),float(np.trapezoid(abreast.astype(float),times)))

def run(path,csv_path):
    def num(x):
        try:return float(x)
        except ValueError:return float('nan')
    parents={}
    with Path(csv_path).open(encoding='utf8') as fd:
        for row in csv.DictReader(fd):
            tick=int(row['tick'])+120
            car=int(row['car'])
            parents[tick,car]=(float(row['v']),num(row['safe']),float(row['br']),row['restriction'])
    seen=set()
    for vals,route,peers in native_rows(path):
        tick,car=(int(q) for q in vals[:2]); clear,fresh=map(bool,vals[-2:])
        if not clear or not fresh or car in seen:continue
        seen.add(car)
        prefix=vals[5]+vals[6]
        terminal=(vals[10]+vals[11])/vals[4]-math.ceil(vals[6]*60.)/60.
        outcomes=[sweep(vals,route,peers,prefix,i) for i in (0,1,2)]
        finish=[sweep(vals,route,peers,terminal,i) for i in (0,2)]
        row=parents.get((tick,car),())
        opt=sweep(vals,route,peers,max(prefix,1.),1)
        yield [tick,car,round(float(vals[2]),3),row,outcomes,finish,opt]

if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('trace');p.add_argument('native')
    a=p.parse_args()
    for result in run(a.trace,a.native):
        print(result)
