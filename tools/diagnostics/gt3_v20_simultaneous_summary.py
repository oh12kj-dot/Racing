"""Summarize the four recorded-pose simultaneous V20 diagnostic proofs.
No new solve or simulation. Fail closed on every measured residual."""
import json
from pathlib import Path
import numpy as np
p=Path('target/driver-redesign-20261229')
out=[]
for name in ('revuelto','cayman','ion','crest'):
 q=json.loads((p/f'v20-simultaneous-{name}-contact-proof.json').read_text());a=q['active_contact_refinement'];b=q['baseline'];c=a['candidate'];moves=[]
 for n,x in b['pose'].items():
  if not n.startswith(('hand','finger','thumb','thigh','shin','foot','pelvis')):continue
  y=c['pose'][n];moves.append(float(np.linalg.norm(np.asarray(x['position_cm'])-np.asarray(y['position_cm']))));moves.append(float(np.linalg.norm(np.asarray(x['rotation_from_reference'])-np.asarray(y['rotation_from_reference']))))
 max_move=max(moves)
 assert max_move==0
 rec=dict(name=name,recorded_roll=q['meta'].get('roll'),recorded_load=q['meta'].get('load'),baseline_depth_cm={s:b['self_depth'][s]['max_depth_cm']for s in 'RL'},candidate_depth_cm={s:c['self_depth'][s]['max_depth_cm']for s in 'RL'},baseline_hard=b['hard'],candidate_hard=c['hard'],arm_arm=c['opposite_arm'],leg_leg=c['leg_leg'],actual_fixed_hand_digit_lower_pose_delta=max_move,proxy_seconds=q['optimizer']['seconds'],active_seconds=a['optimizer']['seconds'],active_terms=a['terms'],seat_back_terms=a['seat_back_terms'],active_slack_cm=a['optimizer']['slack'],anatomical_bounds={s:{k:v for k,v in c['kinematics'][s].items()if k in ('elbow','wrist','clavicle_excursion','lengths')}for s in 'RL'},parameters=a['parameters'],result='REJECT' if max(c['self_depth'][s]['max_depth_cm']for s in 'RL')>.3 or any(c['hard'].values()) or c['leg_leg'] or c['opposite_arm'] else 'needs full independent proof')
 out.append(rec)
(p/'v20-simultaneous-four-representative-summary.json').write_text(json.dumps(out,indent=2))
print(json.dumps(out,indent=2))
