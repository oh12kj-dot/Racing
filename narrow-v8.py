from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
a="""        if(bLeaving && WorkerRoute<1. && WorkerRoute>0.)
        {
            // The anchored route"""
b="""        if(J==6 && (bWorking || Ready==2))
        {
            // The lane-side rear worker's inner boot would otherwise pass
            // underneath the floor. Turn that boot onto a narrow, staggered
            // rail while leaving the pelvis/outer boot inside the apron.
            const double Rail=MixStep(1.90,2.25,Age)*(1.-MixStep(2.82,3.30,Age));
            if(Rail>.001)
            {
                const double Stripe=100.*(T-LaneOuter)+(P.Foot[1]-Centre).Dot(Left);
                const double Step=FMath::Clamp(26.*Rail,0.,FMath::Max(0.,Stripe-12.));
                P.Foot[1]-=Left*Step;
                const double HeelWindow=MixStep(2.12,2.35,Age)*(1.-MixStep(2.48,2.76,Age));
                const double Heel=FMath::Clamp(27.-(P.Foot[1]-P.Foot[0]).Dot(Fwd),0.,12.)*HeelWindow;
                P.Foot[1]+=Fwd*(2.*Heel/3.);
                P.Foot[0]-=Fwd*(Heel/3.);
                for (int32 Leg=0;Leg<2;++Leg)
                {
                    const FVector KneeDir=P.Knee[Leg]-P.Hip[Leg];
                    P.Knee[Leg]=Bend(P.Hip[Leg],P.Foot[Leg],KneeDir,43.,43.);
                }
            }
        }
        if(bLeaving && WorkerRoute<1. && WorkerRoute>0.)
        {
            // The anchored route"""
assert s.count(a)==1
s=s.replace(a,b)
p.write_text(s,encoding="utf8")
