"""Create optional six-point Development diagnostic source patch in target only."""
from pathlib import Path
import json,numpy as np,difflib

def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229'
 out=p/'formula-six-point-native-design';out.mkdir(exist_ok=True)
 compact=json.loads((p/'formula-ax26-anti-sub-compact-proof.json').read_text());a=json.loads((p/'formula-ax26-anti-sub-conformal-anchor-proof.json').read_text())
 lines=['// Measured visual anti-sub pair only. No real restraint safety certification.']
 for name,ts in [('AntiSubWeb',[np.asarray(compact[k]['triangles'])for k in ('-1','1')]),('AntiSubMetal',[np.asarray(a[k][v])for k in ('-1','1')for v in ('tongue_triangles','bracket_triangles')])]:
  T=np.concatenate(ts);pts,ids=np.unique(np.rint(T.reshape(-1,3)*1000).astype(int),axis=0,return_inverse=True)
  assert len(pts)<65536;print(name,len(pts),'vertices',len(T),'triangles')
  lines+=['static const int32 '+name+'P[][3]={']+['    {%d,%d,%d},'%tuple(row)for row in pts]+['};','static const uint16 '+name+'I[]={']
  for i in range(0,len(ids),24):lines.append('    '+','.join(map(str,ids[i:i+24]))+',')
  lines+=['};']
 (out/'FormulaHumanTurnAntiSubData.inl').write_text('\n'.join(lines)+'\n',encoding='utf8')
 edits={
 'FormulaHumanTurnHarness.h':[
 ('#include "FormulaHumanTurnHarnessData.inl"','#include "FormulaHumanTurnHarnessData.inl"\n#include "FormulaHumanTurnAntiSubData.inl"'),
 ('inline void Fixed(SpectatorBody::FMesh& M,FColor Webbing,FColor Metal)','    // Keep the measured web indexed, preserving the actual source finish.\n    inline void AntiSubWeb(SpectatorBody::FMesh& M,FColor Color)\n    {\n        TArray<FVector> P,N;P.Reserve(UE_ARRAY_COUNT(AntiSubWebP));N.Init(FVector::ZeroVector,UE_ARRAY_COUNT(AntiSubWebP));\n        for(const auto& Q:AntiSubWebP)P.Add(.001*FVector(Q[0],Q[1],Q[2]));\n        for(int32 I=0;I+2<UE_ARRAY_COUNT(AntiSubWebI);I+=3)\n        {\n            const int32 A=AntiSubWebI[I],B=AntiSubWebI[I+1],C=AntiSubWebI[I+2];\n            const FVector D=FVector::CrossProduct(P[B]-P[A],P[C]-P[A]);\n            N[A]+=D;N[B]+=D;N[C]+=D;\n        }\n        const int32 Base=M.P.Num();\n        for(int32 I=0;I<P.Num();++I)M.Vertex(P[I],N[I].GetSafeNormal(),Color);\n        for(int32 I=0;I+2<UE_ARRAY_COUNT(AntiSubWebI);I+=3)\n            M.Tri(Base+AntiSubWebI[I],Base+AntiSubWebI[I+1],Base+AntiSubWebI[I+2]);\n    }\n    inline void Fixed(SpectatorBody::FMesh& M,FColor Webbing,FColor Metal,bool bSix=false)'),
 ('FormulaAdultGeometry::Support(M,TurnMetalP,TurnMetalI,Metal);','FormulaAdultGeometry::Support(M,TurnMetalP,TurnMetalI,Metal);\n        if(bSix){AntiSubWeb(M,Webbing);FormulaAdultGeometry::Support(M,AntiSubMetalP,AntiSubMetalI,Metal);}')],
 'FormulaAdultTurnClip.h':[('bool bVisualTurnPreview=false;','bool bVisualTurnPreview=false,bVisualSixPointPreview=false;')],
 'FormulaAx26Body.h':[('FormulaHumanTurnHarness::Fixed(Harness,Flash,Alloy);','FormulaHumanTurnHarness::Fixed(Harness,Flash,Alloy,Turn->bVisualSixPointPreview);')],
 'FormulaHumanV2.h':[('USkeletalMesh* Asset,bool bDynamicTurn=false);','USkeletalMesh* Asset,bool bDynamicTurn=false,bool bSixPoint=false);'),('bool IsTurn() const {return bTurn;}','bool IsTurn() const {return bTurn;}\n    bool IsSix() const {return bSix;}'),('bool bReported=false,bTurn=false;','bool bReported=false,bTurn=false,bSix=false;')],
 'FormulaHumanV2.cpp':[('USkeletalMesh* Asset,bool bDynamicTurn)','USkeletalMesh* Asset,bool bDynamicTurn,bool bSixPoint)'),('bTurn=bDynamicTurn;','bTurn=bDynamicTurn;bSix=bTurn&&bSixPoint;'),('visual_four_point_only=1"),Slot,Frame,uint32(Bin),Input,Degrees,Brake,Throttle,Body.Num(),Hard.OtherTriangles,Hard.Crossings,Rim.OtherTriangles,Rim.Crossings,Belts.OtherTriangles,Belts.Crossings,Error);','visual_restraint_points=%d"),Slot,Frame,uint32(Bin),Input,Degrees,Brake,Throttle,Body.Num(),Hard.OtherTriangles,Hard.Crossings,Rim.OtherTriangles,Rim.Crossings,Belts.OtherTriangles,Belts.Crossings,Error,bSix?6:4);')],
 'FormulaGrid.cpp':[
 ('PoseReport.EndsWith(TEXT("formula-driver-turn-qa")));','PoseReport.EndsWith(TEXT("formula-driver-turn-qa"))||PoseReport.EndsWith(TEXT("formula-driver-six-turn-qa")));'),
 ('const bool bTurnDiagnostic=bHumanDiagnostic&&PoseReport.EndsWith(TEXT("formula-driver-turn-qa"));','const bool bSixDiagnostic=bHumanDiagnostic&&PoseReport.EndsWith(TEXT("formula-driver-six-turn-qa"));\n    const bool bTurnDiagnostic=bSixDiagnostic||(bHumanDiagnostic&&PoseReport.EndsWith(TEXT("formula-driver-turn-qa")));'),
 ('Car.Human.Bind(Car.Tub.Get(),HumanAsset,bTurnDiagnostic);','Car.Human.Bind(Car.Tub.Get(),HumanAsset,bTurnDiagnostic,bSixDiagnostic);'),
 ('Turn.bVisualTurnPreview=bTurnDiagnostic;','Turn.bVisualTurnPreview=bTurnDiagnostic;Turn.bVisualSixPointPreview=bSixDiagnostic;'),
 ('visual_four_point_only=1"),J,\n                        Sect?Sect->ProcIndexBuffer.Num()/3:0,Belts.I.Num()/3);','visual_restraint_points=%d"),J,\n                        Sect?Sect->ProcIndexBuffer.Num()/3:0,Belts.I.Num()/3,bSixDiagnostic?6:4);'),
 ('Turn.bVisualTurnPreview=Cars[Index].Human.IsTurn();','Turn.bVisualTurnPreview=Cars[Index].Human.IsTurn();Turn.bVisualSixPointPreview=Cars[Index].Human.IsSix();')]
 }
 patch=[]
 for name,subs in edits.items():
  f=root/'ue/Source/RaceSpectator'/name;s=f.read_bytes().decode('utf-8');t=s;newline='\r\n' if '\r\n' in s else '\n'
  for a,b in subs:
   a=a.replace('\n',newline);b=b.replace('\n',newline);assert t.count(a)==1,(name,a,t.count(a));t=t.replace(a,b)
  rel='ue/Source/RaceSpectator/'+name
  patch.extend(difflib.unified_diff(s.splitlines(keepends=True),t.splitlines(keepends=True),fromfile='a/'+rel,tofile='b/'+rel))
 (out/'six-point-source-proposal.patch').write_bytes(''.join(patch).encode('utf8'))
 print('target',out)
if __name__=='__main__':main()
