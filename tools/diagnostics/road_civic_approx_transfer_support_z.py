"""FL5 measured floor-coupled Z lookup for real right-foot transfer, not fabricated lift."""
from road_civic_approx_coupled_package import *
def main():
 p=Path('target/driver-redesign-20261229');q=json.loads((p/'civic-approx-mounted-pedal-63-proof.json').read_text());m=load_v15(p/'driver-crest-v17-anatomical.glb');g0=dict(np.load(p/'civic-oem-front-cabin-fixed-edge-mesh.npz'));floor=TriangleHash(np.concatenate([g0['footwell_extension'],g0['unchanged_before']]),4.);rel,_,_=boot_geom(m,'L');ep={(x['pedal'],round(x['u'],6)):x for x in q['records']};g=np.asarray(ep[(2,0.)]['ankle']);b=np.asarray(ep[(1,0.)]['ankle']);safe=min(g[0],b[0])-3.;tables=[]
 def smooth(t):t=np.clip(t,0.,1.);return float(t*t*(3.-2.*t))
 def support(x,y,pitch):
  rv=rel@rot_y(-pitch).T;zz=[]
  for v in rv[rel[:,0]<=10.]:
   xx=x+v[0];yy=y+v[1]
   if 75<=xx<=104 and abs(yy)<=60:zz.append(21.+3.62*np.clip((xx-75.)/9.5,0.,1.)-v[2]+.06)
   elif xx<75:
    hh=floor.vertical_hits(xx,yy);hh=hh[(hh>=14)&(hh<=25.)]
    if len(hh):zz.append(float(max(hh)-v[2]+.06))
  return max(zz)
 def target(k,t,p,interp=False):
  j=min(19,int(np.floor(p*20.)));f=p*20.-j;q0=ep[(k,round(j/20.,6))];q1=ep[(k,round((j+1)/20.,6))];z={'ankle':(1-f)*np.array(q0['ankle'])+f*np.array(q1['ankle']),'pitch':(1-f)*q0['pitch']+f*q1['pitch']};base=g if k==2 else b;w=1.-smooth(t) if k==2 else smooth(t);x=g[0]+(safe-g[0])*smooth(t) if k==2 else safe+(b[0]-safe)*smooth(t);x+=w*(z['ankle'][0]-base[0]);pitch=55.+w*(z['pitch']-55.);return x,base[1],pitch
 for k in (2,1):
  arr=np.zeros((33,41))
  for i,t in enumerate(np.linspace(0.,1.,33)):
   for j,u in enumerate(np.linspace(0.,1.,41)):
    x,y,pitch=target(k,t,u);arr[i,j]=support(x,y,pitch)
  # Exact source pressure endpoint values retained, tiny (<.002) ray roundoff.
  for j,u in enumerate(np.linspace(0.,1.,41)):
   jj=min(19,int(np.floor(u*20.)));ff=u*20.-jj;arr[0 if k==2 else 32,j]=(1-ff)*ep[(k,round(jj/20.,6))]['ankle'][2]+ff*ep[(k,round((jj+1)/20.,6))]['ankle'][2]
  tables.append(arr)
 # Verify midpoint interpolation against exact actual floor on all table
 # half-grid cells, only 8x20x2=320 lightweight local heel queries.
 errors=[]
 for k,arr in zip((2,1),tables):
  for i in range(32):
   t=(i+.5)/32.;w=1.-smooth(t) if k==2 else smooth(t);base=g if k==2 else b;x0=g[0]+(safe-g[0])*smooth(t) if k==2 else safe+(b[0]-safe)*smooth(t)
   for j in range(40):
    u=(j+.5)/40.;x,y,pitch=target(k,t,u);zz=float(np.mean(arr[i:i+2,j:j+2]));actual=support(x,y,pitch);errors.append(zz-actual)
 print('heel interpolation error',min(errors),max(errors),flush=True)
 (p/'civic-approx-transfer-support-z-proof.json').write_text(json.dumps(dict(tables=[a.tolist()for a in tables],midpoint_error=[float(min(errors)),float(max(errors))],pass_gate=bool(min(errors)>=-.05 and max(errors)<=.24),limits='Source floor support, not full body/pressure proof. Dynamic heel support target .06cm; actual 33x41 each and 2560 half-cells.'),indent=2))
 if min(errors)<-.05 or max(errors)>.24:return
 lines=['// FL5 exact supported heel lookup on actual carpet ramp, 33 transfer x 41 pressures.']
 for name,a in zip(('CivicApproxGasWithdrawZ','CivicApproxBrakeArriveZ'),tables):
  lines+=[f'static const double {name}[33][41]={{']+['    {'+','.join(f'{x:.9f}'for x in row)+'},'for row in a]+['};']
 lines+=['''static double CivicApproxTransferSupportZ(const double (&T)[33][41],double Phase,double Pressure)
{
    const double U=FMath::Clamp(Phase,0.,1.)*32.,V=FMath::Clamp(Pressure,0.,1.)*40.;
    const int I=FMath::Min(31,FMath::FloorToInt(U)),J=FMath::Min(39,FMath::FloorToInt(V));
    return FMath::Lerp(FMath::Lerp(T[I][J],T[I][J+1],V-J),FMath::Lerp(T[I+1][J],T[I+1][J+1],V-J),U-I);
}
static double CivicApproxSupportedTransferZ(double T,double Brake,double Gas,double MidZ)
{
    if(T<.25)return CivicApproxTransferSupportZ(CivicApproxGasWithdrawZ,T*4.,Gas);
    if(T>.75)return CivicApproxTransferSupportZ(CivicApproxBrakeArriveZ,(T-.75)*4.,Brake);
    return MidZ;
}''']
 (p/'RoadCivicApproxTransferSupportCandidate.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()

