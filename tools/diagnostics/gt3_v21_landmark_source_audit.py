"""Same-landmark ANSUR II torso/rig diagnosis, no shape edits.
Neutral source axial torso sections evaluated after rigid upright transform.
Anthropometric positions are cohort means + explicit acromion/bone mapping
uncertainty, not a person's measured surface or standing scan.
"""
from gt3_style1_4_grounded_package import *
import urllib.request,csv,io,hashlib
from scipy.spatial import ConvexHull
p=Path('target/driver-redesign-20261229')
old=json.loads((p/'stage2-ansur-178cm-proportions.json').read_text());raw=urllib.request.urlopen(old['source'],timeout=10).read();assert hashlib.sha256(raw).hexdigest()==old['raw_sha256']
sel=[x for x in csv.DictReader(io.StringIO(raw.decode('latin1'))) if 1760<=float(x['stature'])<=1800];assert len(sel)==913
names=['stature','acromialheight','chestheight','waistheightomphalion','cervicaleheight','suprasternaleheight','iliocristaleheight','trochanterionheight','buttockheight','crotchheight','axillaheight','tenthribheight','chestbreadth','chestdepth','chestcircumference','waistbreadth','waistdepth','waistcircumference','hipbreadth','hipbreadthsitting','buttockdepth','buttockcircumference','abdominalextensiondepthsitting','biacromialbreadth','bideltoidbreadth','bicristalbreadth','shouldercircumference','shoulderlength','waistbacklength','waistfrontlengthsitting','sittingheight','eyeheightsitting','interscyei','interscyeii','neckcircumferencebase']
vals={n:np.array([float(x[n])/10. for x in sel])for n in names}
def stat(q):return dict(mean=float(q.mean()),p05=float(np.percentile(q,5)),p95=float(np.percentile(q,95)))
st={n:stat(q)for n,q in vals.items()}
# Same-subject height differences, not independent percentile subtraction.
pairs=['chestheight','waistheightomphalion','cervicaleheight','suprasternaleheight','iliocristaleheight','trochanterionheight','buttockheight','crotchheight','axillaheight','tenthribheight']
offset={n:stat(vals[n]-vals['acromialheight'])for n in pairs}
axis=unit(r['neck']-r['pelvis']);length=np.linalg.norm(r['neck']-r['pelvis']);Y=np.array([0.,1.,0.]);X=np.cross(axis,Y)
shoulders=(r['upperarm_R']+r['upperarm_L'])/2.;shoulder_ax=float((shoulders-r['pelvis'])@axis);reference=dict(pelvis=r['pelvis'].tolist(),neck=r['neck'].tolist(),shoulder_center=shoulders.tolist(),hip_to_shoulder_axis_cm=shoulder_ax,hip_to_neck_axis_cm=length,shoulder_joint_breadth=float(np.linalg.norm(r['upperarm_R']-r['upperarm_L'])))
# Exact source torso levels from original Blender source. With a verticalized
# axial torso, local Y/X extents become breadth/depth. Source fold modulation
# preserved via V19 rings. V19 full torso source ring retained, V20 lower
# truncation is evaluated separately at corresponding sections.
TR=np.array([(-.155,.050,.042,0),(-.133,.101,.077,.008),(-.103,.133,.108,.010),(-.07,.157,.128,.015),(0,.174,.139,.025),(.12,.169,.128,.025),(.25,.153,.112,.028),(.34,.151,.112,.03),(.44,.158,.123,.02),(.56,.169,.133,.02),(.68,.178,.135,.016),(.80,.184,.123,.02),(.89,.190,.110,.02),(.96,.182,.101,.014),(1.015,.155,.088,.009),(1.065,.124,.077,.006),(1.105,.086,.063,0),(1.14,.060,.052,0)])
Z=np.load(p/'gt3-v19-neutral-garment-candidate.npz');V=Z['vertices'];rings=V[:18*48].reshape(18,48,3)
def contour(poly):
 coords=(poly-r['pelvis'])@np.column_stack([Y,X]);hull=ConvexHull(coords);return dict(breadth_cm=float(np.ptp(coords[:,0])),depth_cm=float(np.ptp(coords[:,1])),tape_hull_circumference_cm=float(hull.area),surface_perimeter_cm=float(np.linalg.norm(np.roll(coords,-1,axis=0)-coords,axis=1).sum()))
def at(t):
 if t<TR[0,0]or t>TR[-1,0]:return None
 i=min(len(TR)-2,max(0,np.searchsorted(TR[:,0],t)-1));u=(t-TR[i,0])/(TR[i+1,0]-TR[i,0]);return contour((1-u)*rings[i]+u*rings[i+1])
levels={}
# Source joint center approximates acromion height but not precise bony tip.
# ±2 cm explicitly brackets offset/measurement posture (not chosen for fit).
for n in pairs:
 q=offset[n]['mean'];t=(shoulder_ax+q)/length;levels[n]=dict(relative_shoulder_cm=q,source_t=t,source=at(t),landmark_bracket=[at((shoulder_ax+q+d)/length)for d in (-2.,2.)])
rows=[dict(t=float(t),**contour(q))for t,q in zip(TR[:,0],rings)]
out=dict(source=old['source'],raw_sha256=old['raw_sha256'],n=len(sel),methods='Army TR11/017 sec6.4.24–27 chest, sec6.4.87–90 waist, standing upright; chest breadth firmly compressed tissue at full inspiration, depth and circumference quiet respiration. Not identical to scanner or suit external surface.',stats_cm=st,paired_offsets_cm=offset,rig=reference,source_rows=rows,landmark_levels=levels,limitation='Acromion mapped to known shoulder joint center, +/-2cm bracket shown; source garment not naked tissue; no fit/readjustment yet. Hip sitting and shoulder outer require full mesh section separately.')
(p/'v21-anatomical-landmark-source-audit.json').write_text(json.dumps(out,indent=2));print('rig',reference)
for n in ('chestheight','waistheightomphalion','buttockheight','cervicaleheight','iliocristaleheight','trochanterionheight','axillaheight'):print(n,levels[n])
for n in ('chestbreadth','chestdepth','chestcircumference','waistbreadth','waistdepth','waistcircumference','hipbreadth','hipbreadthsitting','buttockdepth','buttockcircumference','biacromialbreadth','bideltoidbreadth','bicristalbreadth','interscyei','interscyeii','waistbacklength'):print(n,st[n])
