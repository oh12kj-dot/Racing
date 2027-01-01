"""One anatomically distributed flexion test after witness diagnosis.
The previous solve concentrated bending at PIP (109.55 degrees) while MCP
proxy stayed 16.51 degrees; actual ring/ring crease crossings remained under
both skinning methods. Bound PIP and DIP to the earlier measured grip bend
(75/30 degrees), keep original palm and require actual wheel/self gates.
This is a feasibility test, not an asserted medical limit."""
from pathlib import Path
s=Path(__file__).with_name('refine_ring_exact_collision_witnesses.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('opt=least_squares(fun,x0')])
# Exact measured source old grip PIP/DIP. In the retained new rig, PIP
# baseline geometric bend is 23.39 degrees and its baseline hinge axes
# are nearly coplanar, DIP 0. These limits redistribute flexion toward MCP.
hi[1]=75.-23.393483387450413
hi[2]=30.
xstart=np.array(prior['best_x_deg'])
assert np.all(xstart>=lo) and np.all(xstart<=hi)
opt=least_squares(fun,xstart,jac=jac,x_scale=np.full(5,30.),bounds=(lo,hi),max_nfev=40,ftol=3e-4,xtol=3e-4)
Y=pose(opt.x);m=exact(Y)
res={'scope':'Old measured PIP/DIP bend-constrained feasibility. Fixed wrist, same anatomy, exact full geometry. Not medical limit or accepted whole-hand pose.','old_concentrated_pitch_deg':109.54886427758079,'maximum_relative_pip_flex_deg':float(hi[1]),'maximum_relative_dip_flex_deg':float(hi[2]),'x_deg':opt.x.tolist(),'exact':m,'seconds':round(time.monotonic()-start,3),'nfev':opt.nfev,'ring_geometry_pass':bool(m['wheel_pairs']==0 and m['self_pairs']==0 and m['ring_pad']['rubber_gap_cm']<=.3 and (m['ring_pad']['pad_normal_toward_rubber_dot'] or 0)>0)}
(t/'ring-distributed-flexion-feasibility.json').write_text(json.dumps(res,indent=2),encoding='utf8')
np.savez_compressed(t/'ring-distributed-flexion-feasibility.npz',vertices=Y,initial_vertices=base,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
print(json.dumps(res),flush=True)
