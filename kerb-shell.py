
from pathlib import Path
p=Path('ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp')
s=p.read_text(encoding='utf-8')
a='''\t\tconst FQuat Rot = FQuat::Slerp(TA.GetRotation(), TB.GetRotation(), Alpha);
\t\tCarTransforms[C] = FTransform(Rot, Loc, FVector(Model?Model->Wheelbase/2.75:1.,1.,1.));'''
b='''        const FQuat PhysicsRot = FQuat::Slerp(TA.GetRotation(), TB.GetRotation(), Alpha);
        // Small visible compression at loaded kerbs only. The solvers' four hub
        // poses remain exact; only the shell settles by at most ~3 mm at a sill.
        const auto KerbRoll=[C](const FSimFrame& F)
        {
            if (!F.bWheelAudio || F.Status[C].speed_mps < 5.) return 0.;
            double Side[2]={0.,0.};
            for (int32 W=0; W<4; ++W)
            {
                const uint16 Q=F.WheelAudio[C][W];
                if ((Q&7)==2) Side[W&1]=FMath::Max(Side[W&1],FMath::Clamp(((Q>>3)&63)/63.-.26,0.,.74));
            }
            return (Side[0]-Side[1])*.25;
        };
        const FQuat Rot=(PhysicsRot * FQuat(FVector::ForwardVector,
            FMath::DegreesToRadians(FMath::Lerp(KerbRoll(A),KerbRoll(B),Alpha)))).GetNormalized();
        CarTransforms[C] = FTransform(Rot, Loc, FVector(Model?Model->Wheelbase/2.75:1.,1.,1.));'''
assert a in s
p.write_text(s.replace(a,b,1),encoding='utf-8')

