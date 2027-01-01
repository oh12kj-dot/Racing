"""Export the approved actual-source visual grip for subsequent arm/UE binding.
No independent avatar, body/hand dimensions or control geometry changes."""
from pathlib import Path
s=Path(__file__).with_name('solve_whole_grasp_rebase.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('opt=least_squares(fun,xinit')])
import hashlib
ref=t/'real-grip-reference';report=json.loads((ref/'little-photo-final-adjustment.json').read_text())
x=np.array(report['candidate_x']);Rm,Tm=matrices(x);Y=skin(Rm,Tm)
saved=np.load(ref/'little-photo-final-adjustment.npz')['vertices'];err=float(np.max(np.linalg.norm(Y-saved,axis=1)));assert err<1e-4
ids=[wrist]+[i for lab in ordered for i in chain[lab][0]]
out={'source_model':'official Blender CC0 single adult, unchanged anatomical source',
 'scope':'Accepted visual grip pose to transfer to F1 arm/rim motion. Static wheel-local 16 joint transforms, not yet native motion or release.',
 'mesh_reconstruction_max_error_cm':err,'bone_names':[str(names[i])for i in ids],
 'right':{str(names[i]):{'rotation_from_reference':Rm[i].tolist(),'position_cm':(Rm[i]@r[i]+Tm[i]).tolist()}for i in ids},
 'rest_positions_cm':{str(names[i]):r[i].tolist()for i in ids},
 'source_pose_sha256':hashlib.sha256((ref/'little-photo-final-adjustment.npz').read_bytes()).hexdigest(),
 'source_params_deg':x.tolist(),'visual_acceptance':'KJ accepted prior Photo partial front and fallback rear; final minor little-finger adjustment preserved other vertices.',
 'native_motion_passed':False,'product_release':False}
(ref/'approved-visual-grip-wheel-local.json').write_text(json.dumps(out,indent=2),encoding='utf8')
print('Exported neutral-reference wheel local bones',len(ids),'reconstruction error cm',err)
