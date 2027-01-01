"""One physical seat-track + regrasp feasibility solve per Road witness.
Measured source floor rails/mounts and retained actual wheel and pedal/heel
anchors. No upholstery acceptance or seat generation unless body passes.
OEM adjustment exists; exact travel unpublished; modest source-contained
fore/aft +/-3cm and recline +/-3deg, H height unchanged.
"""
from gt3_v20_regrasp_endpoint import *
class SeatProblem(Problem):
 def __init__(self,*args):
  self.soft_names=() # actual foam removed from geometry only; frame and mounts all hard
  self.extra_sample_ids=np.unique(I[np.isin(tag,['Rhip','Lhip','Rleg','Lleg'])])[::5]
  super().__init__(*args)
  self.x0=np.r_[self.x0,0.,0.]
 def parameter_scale(self):return np.r_[super().parameter_scale(),3.,3.]
 def parameter_bounds(self):return super().parameter_bounds()[:-1]+[(-3,3),(-3,3),(0,10)]
 def joint_limits(self,o):
  a=super().joint_limits(o)
  for s in 'RL':
   q=o['leg_'+s];a.extend([(q['knee']-20.)/10.,(160.-q['knee'])/10.,86.4999-q['reach'],q['reach']-.5001])
  return a
 def pose(self,x):
  dx,tilt=x[-2:];H=self.H+np.array([dx,0.,0.]);oldB,oldC=self.B,self.C;D=rot_y(tilt);self.B=D@oldB;self.C=H+D@(oldC-self.H)
  try:P,B,h,o=super().pose(x[:-2])
  finally:self.B,self.C=oldB,oldC
  P['pelvis']=(self.P['pelvis'][0],H)
  for s in 'RL':
   a,b,c=[n+'_'+s for n in ('thigh','shin','foot')];hp0=self.P[a][1];k0=self.P[b][1];f=self.P[c][1];hp=hp0+np.array([dx,0.,0.]);L1,L2=43.5,43.;span=f-hp;d=np.linalg.norm(span);dr=unit(span);old=unit(f-hp0);pole=unit(k0-hp0-old*np.dot(k0-hp0,old));pole=align(old,dr)@pole;dc=np.clip(d,abs(L1-L2)+1.e-5,L1+L2-1.e-5);proj=(L1**2-L2**2+dc**2)/(2*dc);rad=np.sqrt(max(L1**2-proj**2,0.));k=hp+dr*proj+pole*rad
   P[a]=(align(k0-hp0,k-hp)@self.P[a][0],hp);P[b]=(align(f-k0,f-k)@self.P[b][0],k);o['leg_'+s]=dict(knee=angle(hp-k,f-k),reach=d,lengths=[float(np.linalg.norm(k-hp)),float(np.linalg.norm(f-k))],hip=hp,knee_pos=k,ankle=f)
  return P,B,h,o
 def exact(self,x):
  q=super().exact(x);P=dec(q['pose']);v=deform_skin(m,P);dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];nt=m.triangles
  # Immutable glove/boot/head geometry retained; decorative old fused suit
  # excluded. Head static approximation is explicitly not native gaze.
  retain=np.isin(m.materials,[3,4,5,6,7])|((m.materials==2)&np.all(np.isin(dom[nt],['head','neck']),axis=1));t=v[nt[retain]]
  q['retained_hard']={k:len(h.intersection_pairs(t))for k,h in self.hash.items()}
  q['H_shift_cm']=float(x[-2]);q['seat_recline_delta_deg']=float(x[-1])
  return q
def controls(name,geo,meta):
 if name=='revuelto':
  z=np.load(p/'midengined-deep-pedal-package.npz');ops=json.loads((p/'midengined-deep-pedal-mounted-foot-screen.json').read_text())['ops'];geo['deadrest']=np.load(p/'midengined-mounted-recessed-terminal-footrest.npy')
  for k,pressure in ((1,meta['brake']),(2,meta['gas'])):
   o=ops[str(k)];P=np.asarray(o['pivot']);geo[f'pedal{k}']=(z[f'pedal{k}']-P)@rot_y(o['travel']*pressure).T+P;geo[f'mount{k}']=z[f'mount{k}']
 else:
  z=np.load(p/'road-cayman-mounted-pedal-brake-forward-meshes.npz');ops=json.loads((p/'road-cayman-mounted-pedal-brake-forward-proof.json').read_text())['layout']
  for k,pressure in ((0,0.),(1,meta['brake']),(2,meta['gas'])):
   o=ops[str(k)];P=np.asarray(o['pivot']);geo[f'pedal{k}']=(z[f'Pedal{k}']-P)@rot_y(o['travel']*pressure).T+P;geo[f'mount{k}']=z[f'Mount{k}']
 return geo
def run_seat(name,file):
 P,geo,meta=pose_source(name);Q,W,source=control_frame(name);local=(geo['wheel']-W)@Q;S=Solver(m,local);new=get_hand(file,'R');stats=S.stats(new,'R');peer=S.stats(local_pose(P,Q,W,'L'),'L');assert S.score(stats)==(0,0,0)and S.score(peer)==(0,0,0)
 N,seed=apply_grip(P,Q,W,S,new,'R')
 oldfoam=('Cmesh','Bmesh','Hmesh')if name=='revuelto'else('Cushion','Back','Head')
 g={k:v for k,v in geo.items()if k not in oldfoam};g=controls(name,g,meta)
 meta.update(station=str(file),old_foam_excluded=list(oldfoam),actual_control_source=str(source),seed=seed,seat_bounds={'H_dx_cm':[-3.,3.],'recline_delta_deg':[-3.,3.],'height_fixed':True},source_mount_x_range=[-23.35,4.35] if name=='revuelto'else[-34.8,-6.8],OEM='https://www.lamborghini.com/original/DAM/lamborghini/legal/emergency/2024/10_16_revuelto/REVUELTO%20EMERGENCY%20RESPONSE%20GUIDE_V7.pdf#page=30'if name=='revuelto'else'https://www.porsche.com/international/models/718/718-models/718-cayman-gts-4/',approximation='Actual OEM supports seat fore/aft/backrest adjustment, exact travel unpublished. +/-3cm/deg are bounded candidate dimensions within modeled support, not OEM travel.')
 q=SeatProblem(name+'-seat-regrasp',N,g,meta).solve();c=q['active_contact_refinement']['candidate'];q['status']='CANDIDATE requires new grounded seat and motion proof'if max(c['self_depth'][s]['max_depth_cm']for s in 'RL')<=.3 and not c['opposite_arm']and not c['leg_leg']and not any(c['hard'].values())and not any(c['retained_hard'].values())else 'REJECT';q['limitations']='New visual seat track/recline only; old foam removed for feasibility, not an accepted unsupported driver. Fixed real wheel and hand targets, exact fixed ankle/boot and retained geometry (head static), unchanged hard mounts; one local numerical solve, no global certificate; full shift/selector/cabin/source verification required if arms pass.'
 print('SEAT RESULT',name,q['status'],c['self_depth'],c['hard'],c['retained_hard'],c['H_shift_cm'],c['seat_recline_delta_deg'],flush=True)
 return q
def main():
 ap=argparse.ArgumentParser();ap.add_argument('--case',action='append',nargs=2,required=True);a=ap.parse_args()
 for name,f in a.case:
  try:q=run_seat(name,Path(f))
  except Exception as e:
   import traceback;traceback.print_exc();q=dict(status='REJECT input/geometry',reason=str(e))
  (p/f'v20-regrasp-{name}-seattrack-proof.json').write_text(json.dumps(q,indent=2))
if __name__=='__main__':main()
