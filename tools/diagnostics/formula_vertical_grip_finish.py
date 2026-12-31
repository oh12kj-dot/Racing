"""Measured closest-surface finish for Formula upright grip little finger.
No other joint or palm moves; exact fixed-length FK and whole grip checks.
"""
from formula_vertical_grip_transfer import *
def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);w0=np.array([25.5,0,8])+np.array([34,0,56.8]);Q=rot_y(-9.);_,parts=load_export(p/'runtime-formula-fit-export-null/formula-fit-export.00.bin');S=Solver(m,(parts[7]-w0)@Q);old=json.loads((p/'formula-v17-vertical-grip-transfer.json').read_text());hands={};details={};start=time.monotonic()
 for side,h in old['hands'].items():
  pose=unpack(h);x,meta=make_digit_contact(S,pose,side,'little',start+20);r=S.stats(x,side);hands[side]=r;details[side]=meta;print(side,S.score(r),meta,flush=True)
 ok=all(S.score(h)==(0,0,0) for h in hands.values());out=dict(family='FormulaAX26',geometric_pass=ok,hands=hands,details=details,source='formula-v17-vertical-grip-transfer.json',seconds=time.monotonic()-start,limitations='Static exact full authored control wheel and hand skin only; wrist pose unchanged from source approximate arm proof; no runtime/cabin/seat evidence.')
 with (p/'formula-v17-vertical-grip-final.json').open('x',encoding='utf8') as f:json.dump(out,f,indent=2)
 print('FINAL',ok,out['seconds'])
if __name__=='__main__':main()