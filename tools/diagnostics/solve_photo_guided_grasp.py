"""Photo-guided visual grasp: measured real wheel grip references, not pad
contact everywhere. Use visible 2D landmarks and actual wheel cross-sections.
No adult scaling; hidden contacts are recorded, visual checks take priority."""
from pathlib import Path
s=Path(__file__).with_name('solve_whole_grasp_rebase.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('opt=least_squares(fun,xinit')])
ref=t/'real-grip-reference'
reference=json.loads((ref/'source.json').read_text())
# Approximate visual landmarks from the full official Bavarian photo,
# resized to 1050x577 for manual observation. Left grip: upper 84, lower
# 360px. Thumb MCP at (220,202), tip about (303,126). Three visible
# curled pads in the lower opening around (301,230/260/292).
photo={'upper_y':84,'lower_y':360,'thumb_mcp':[220,202],'thumb_tip':[303,126],
       'finger_pad_y':[230,260,292],'note':'Manual image landmarks, approximate, not 3D motion capture. Different but analogous Formula-style controls. FIA image independently shows thumb resting on inner controls and palm on lateral grip.'}
zmin,zmax=float(rubber[:,:,2].min()),float(rubber[:,:,2].max())
def section(z):
    pts=[]
    for tri in rubber:
        for a,b in zip(tri,np.roll(tri,1,axis=0)):
            if (a[2]-z)*(b[2]-z)<0:pts.append(a+(b-a)*(z-a[2])/(b[2]-a[2]))
    return np.asarray(pts)
def zphoto(y):return zmax-(y-photo['upper_y'])/(photo['lower_y']-photo['upper_y'])*(zmax-zmin)
# Scale the photo's *vertical* distribution to this model's existing rim.
# Do not assume the other controls or gap geometry is identical.
z_targets={'middle':zphoto(230),'ring':zphoto(260),'little':zphoto(292),'index':zphoto(194)}
tips=[]
for lab in ordered:
    if lab=='thumb':
        z=zphoto(126);psec=section(z)
        # Forward/inner thumb close to the actual control area, not forced
        # into the old outer rubber-pad point.
        tips.append([-2.15,float(psec[:,1].max())-.15,z])
    else:
        z=z_targets[lab];psec=section(z)
        # Photo shows curled tips exposed on the inward side of the grip.
        # Retain a small clearance on the rear/inner side; no equality-to-
        # rubber requirement for fingertips positioned for paddle operation.
        tips.append([1.8,float(psec[:,1].max())-.25,z])
tips=np.array(tips)
print('photo-derived approximate tips',tips.tolist(),flush=True)
# Reference hand silhouette is closely wrapped around the outside grip.
# Aim MCP centers toward that side, around one finger radius outside rim.
def joint_centers(Rm,Tm,name):
    ids1=chain[name][0]
    return np.array([Rm[i]@r[i]+Tm[i] for i in ids1])
root_targets={}
for lab in ordered[:-1]:
    j0=joint_centers(*matrices(xinit),lab)[0]
    sec=section(float(np.clip(j0[2],zmin+.3,zmax-.3)))
    root_targets[lab]=float(sec[:,1].min()-1.0)
# Preserve the proximal hand dimensions, use the forearm-side palm
# and front projection to guide the natural closing posture.
prior2=json.loads((t/'whole-grasp-exact-rebase.json').read_text());xprior=np.array(prior2['candidate_x'])
# Start from the previously safe pose, with a reference-based inboard
# wrist shift. The photo-derived palm landmark is the new objective.
xstart=xinit.copy();xstart[1]=1.3
target_angle=np.arctan2(photo['thumb_mcp'][1]-photo['thumb_tip'][1],photo['thumb_tip'][0]-photo['thumb_mcp'][0])
def objective(x):
    Rm,Tm=matrices(x);Y=skin(Rm,Tm)
    norm=np.array([unit(np.cross(Y[g[:,1]]-Y[g[:,0]],Y[g[:,2]]-Y[g[:,0]]).sum(0))for g in pf])
    wd=wheelS.distance(pts(Y),k=10)
    roots=np.array([joint_centers(Rm,Tm,k)[0,1]-root_targets[k]for k in ordered[:-1]])
    thumbj=joint_centers(Rm,Tm,'thumb')[1]
    thumbdir=Y[padids['thumb']]-thumbj;angle=np.arctan2(thumbdir[2],thumbdir[1])
    # Real reference shows a diagonal inward thumb, fingers stacked and
    # folded around the handle, not every fingertip flattened on rubber.
    return np.r_[(Y[pids]-tips).ravel()*4,roots*2.5,(angle-target_angle)*2.5,
        np.maximum(floor-wd,0)*5.,x[:3]*.18,x[3:6]*.025,(x[6:]-xinit[6:])*.012]
def jac1(y):
 cols=[]
 for k in range(len(y)):
    a=y.copy();b=y.copy();d=.015 if k<3 else .2
    a[k]=min(hi[k],y[k]+d);b[k]=max(lo[k],y[k]-d)
    cols.append((objective(a)-objective(b))/(a[k]-b[k]))
 return np.column_stack(cols)
opt=least_squares(objective,xstart,jac=jac1,bounds=(lo,hi),x_scale=np.r_[[1.]*3,[15.]*(len(xstart)-3)],max_nfev=22,ftol=7e-4,xtol=7e-4)
# Keep the original pose and two visual checkpoints. Report all hard
# contacts, avoid marking a diagnostic visual candidate as production.
candidates=[]
for frac in (.65,1.):
    x=xinit+(opt.x-xinit)*frac;Y=pose0(x);m=exact(Y);j0=joint_centers(*matrices(x),'thumb')[1];u=Y[padids['thumb']]-j0
    row=dict(fraction=frac,angles=x.tolist(),exact=m,thumb_projected_angle_deg=float(np.degrees(np.arctan2(u[2],u[1]))),tip_error_cm=np.linalg.norm(Y[pids]-tips,axis=1).tolist())
    candidates.append(row);np.savez_compressed(ref/('photo-guided-'+str(frac)+'.npz'),vertices=Y,previous_vertices=base,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
    print('candidate',frac,'wheel',m['wheel_pairs'],'self',m['self_pairs'],'angle',row['thumb_projected_angle_deg'],flush=True)
out={'reference':reference,'manual_photo_landmarks':photo,'tip_targets_cm':tips.tolist(),'root_targets_y_cm':root_targets,'candidate_results':candidates,'seconds':round(time.monotonic()-start,2),'scope':'Photo-guided static visual review. Original references from FIA and BavarianSimTec; approximate projected landmarks only. No dimensions changed and no production claims.'}
(ref/'photo-guided-grasp.json').write_text(json.dumps(out,indent=2),encoding='utf8')
print('elapsed',out['seconds'],flush=True)
