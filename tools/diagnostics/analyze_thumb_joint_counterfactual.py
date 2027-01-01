"""Isolate the retained corrected Hand Posing thumb failure by removing one
local rotation at a time, keeping source mesh, wrist, all four other digits,
and wheel unchanged. Diagnostic counterfactuals, not release candidates."""
from pathlib import Path
import sys,time
# Load the exact established reconstruction and metrics, without rerunning
# or overwriting its previous report.
sys.argv=[sys.argv[0],'hand-posing-axis-corrected']
source=Path(__file__).with_name('analyze_retained_hand_posing_failure.py').read_text(encoding='utf-8')
exec(source[:source.index('H0=measure(X0)')])
thumb=[names.index(f'thumb_{k}_R') for k in (1,2,3)]
controls=[mapping[i][0] for i in thumb]
def rest(n):return np.array(B[n]['rest'])
def posed(n):return np.array(B[n]['pose'])
loc0=[np.linalg.inv(rest(B[n]['parent']))@rest(n) for n in controls]
loc1=[np.linalg.inv(posed(B[n]['parent']))@posed(n) for n in controls]
def reconstruct(reset):
    rr=rot.copy();tt=trans.copy();parent=posed(B[controls[0]]['parent'])
    for i,n,neutral,saved in zip(thumb,controls,loc0,loc1):
        local=neutral if n in reset else saved
        parent=parent@local
        m=parent@np.linalg.inv(rest(n))
        rr[i]=C@m[:3,:3]@C;tt[i]=C@m[:3,3]*100
    return np.einsum('nk,nki->ni',weights,np.einsum('nkij,nj->nki',rr[j],v)+tt[j])
baseline=reconstruct(set())
assert np.max(np.linalg.norm(baseline-X,axis=1))<.0001
cases={'saved':set(),'CMC_rest':{controls[0]},'MCP_rest':{controls[1]},'IP_rest':{controls[2]},'CMC_only':set(controls[1:]),'all_thumb_rest':set(controls)}
out={}
for label, reset in cases.items():
    Y=reconstruct(reset)
    m=measure(Y); ix=np.flatnonzero(np.char.startswith(dom,'thumb_'))
    m['thumb_min_rubber_gap_cm']=gap_of(Y,ix)
    m['changed_non_thumb_weightless_vertices_max_cm']=float(np.max(np.linalg.norm(Y[(weights*np.isin(j,thumb)).sum(1)<1e-9]-X[(weights*np.isin(j,thumb)).sum(1)<1e-9],axis=1)))
    out[label]=m
    print(label, m['self_pairs'],m['self_pairs_by_digit'],m['wheel_pairs'],round(m['thumb_min_rubber_gap_cm'],4),flush=True)
report={'scope':'One controlled intervention per local joint. All other retained poses and source geometry unchanged. This does not establish a valid grasp.','results':out,'seconds':round(time.monotonic()-start,3)}
(t/'thumb-joint-counterfactual.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
