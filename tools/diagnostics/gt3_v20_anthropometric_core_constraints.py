"""Anthropometric cross-sectional constraints for a fictional 178cm driver.
The measured circumferences aren't literal radial profiles or tissue thickness.
Do not infer a permissible compression magnitude from cohort variability."""
import urllib.request,csv,io,hashlib,json
from pathlib import Path
import numpy as np
p=Path('target/driver-redesign-20261229')
old=json.loads((p/'stage2-ansur-178cm-proportions.json').read_text());url=old['source']
raw=urllib.request.urlopen(url,timeout=12).read()
sha=hashlib.sha256(raw).hexdigest();assert sha==old['raw_sha256'],sha
all0=list(csv.DictReader(io.StringIO(raw.decode('latin1'))))
sel=[x for x in all0 if 1760<=float(x['stature'])<=1800]
assert len(sel)==913
fields=['bicepscircumferenceflexed','forearmcircumferenceflexed','thighcircumference','calfcircumference','buttockcircumference','waistcircumference','chestcircumference','abdominaldepth','bideltoidbreadth','hipbreadth','hipbreadthsitting']
out={}
for k in fields:
 if k not in sel[0]:continue
 x=np.asarray([float(r[k])/10 for r in sel]);out[k]=dict(mean=float(x.mean()),p05=float(np.percentile(x,5)),p95=float(np.percentile(x,95)))
# Ramanujan ellipse circumference approximation for actual source maxima.
def circ(a,b):return float(np.pi*(3*(a+b)-np.sqrt((3*a+b)*(a+3*b))))
suit=dict(upperarm_source_cm=circ(5.5,6.1),forearm_source_cm=circ(4.6,4.7),thigh_source_cm=circ(9.9,10.5),calf_source_cm=circ(6.3,6.5),torso_mid_source_cm=circ(16.9,13.3))
result=dict(source=url,official='https://ph.health.mil/topics/workplacehealth/ergo/Pages/Anthropometric-Database.aspx',sha256=sha,subset=len(sel),cm=out,source_suit_ellipse=suit,limitation='Circumferences and external breadth are measured cohort distributions, not the exact local tissue profile of this fictitious seated driver. Cannot derive signed core contact or allowable compression. Model dimensions unchanged.')
(p/'v20-ansur-core-suit-constraints.json').write_text(json.dumps(result,indent=2));print(result)
