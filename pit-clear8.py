from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
def r(a,b):
 global s
 assert s.count(a)==1,(a,s.count(a))
 s=s.replace(a,b)
r("RecordWithdraw(Hull.PoseGap(P),P,Geometry->ToUe(BoxS,BoxT),Along);","RecordWithdraw(Hull.PoseGap(P),P,Geometry->ToUe(BoxS,BoxT),Along,Car,Role,Age);")
r("""            const double Gap=DepartureHull.PoseGap(P);
            const double Need=FMath::Clamp(1.30-Gap,0.,20.);""","""            const FVector Before=P.Pelvis;
            const double Travel=1.-Route;
            // Narrow the arm swing until the wing has passed. The worker
            // turns with their tool rather than swinging it across the car.
            const double Tuck=MixStep(0.,.025,Travel)*(1.-MixStep(.12,.26,Travel));
            if(Tuck>.001)
            {
                const FVector Facing=P.Forward;
                const FVector Across=FVector::CrossProduct(Up,Facing);
                for(int32 H=0;H<2;++H)
                {
                    const double Side=H ? 1. : -1.;
                    const FVector Palm=P.Shoulder[H]+Across*(1.5*Side)+Facing*9.-Up*43.;
                    P.Hand[H]=FMath::Lerp(P.Hand[H],Palm,Tuck);
                    P.Elbow[H]=Bend(P.Shoulder[H],P.Hand[H],Across*(Side*.16)-Facing*.65,27.,27.);
                }
            }
            const double Gap=DepartureHull.PoseGap(P);
            const double Need=FMath::Clamp(1.65-Gap,0.,37.);""")
r("""            const FVector Shift=Left*ClearAcross+Fwd*(AlongEnd*.64*(Need-FMath::Abs(ClearAcross)));
            P=RacePitHull::Translate(P,Shift);
            CarryCorrection[J]=Shift;""","""            const FVector Shift=Left*ClearAcross+Fwd*(AlongEnd*(Need-FMath::Abs(ClearAcross)));
            P=RacePitHull::Translate(P,Shift);
            if(DepartureHull.PoseGap(P)<.25)
            {
                // Plan narrowly in the same channel. No projection across its
                // partner, and any infeasible pose is rejected by the audit.
                bool bAdjusted=false;
                GuardCrew(P,DepartureHull,Fwd,Left,[&](const FPose& Q)
                {
                    if(FVector::DistSquared2D(Q.Pelvis,Before)>FMath::Square(45.)) return false;
                    if(FMath::Min3(LaneClear(Q.Pelvis)-17.,LaneClear(Q.Foot[0])-9.,LaneClear(Q.Foot[1])-9.)<0.)
                        return false;
                    for(int32 K=0;K<Shown;++K)
                        if(FVector::DistSquared2D(Q.Pelvis,Staged[K])<FMath::Square(42.)) return false;
                    return true;
                },bAdjusted);
            }
            CarryCorrection[J]=P.Pelvis-Before;""")
r("RecordWithdraw(DepartureHull.PoseGap(P),P,Centre,Fwd);","RecordWithdraw(DepartureHull.PoseGap(P),P,Centre,Fwd,Car,J,Age);")
a='    Report+=FString::Printf(TEXT("withdrawal_min_worker_spacing_cm='
r(a,'    Report+=FString::Printf(TEXT("withdrawal_worst_car=%d'+chr(92)+'nwithdrawal_worst_role=%d'+chr(92)+'nwithdrawal_worst_age=%.6f'+chr(92)+'n"),'+chr(10)+'        WorstWithdrawCar,WorstWithdrawRole,WorstWithdrawAge);'+chr(10)+a)
p.write_text(s,encoding="utf8")
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.h")
s=p.read_text(encoding="utf8")
s=s.replace("const FVector& Box,const FVector& Along)","const FVector& Box,const FVector& Along,int32 Car,int32 Role,double Age)")
s=s.replace("        MinWithdrawGap=FMath::Min(MinWithdrawGap,Gap);", """        if(Gap<MinWithdrawGap)
        {
            MinWithdrawGap=Gap; WorstWithdrawCar=Car; WorstWithdrawRole=Role; WorstWithdrawAge=Age;
        }""")
s=s.replace("    double MinWithdrawalWorkerGap=1000.;","""    double MinWithdrawalWorkerGap=1000.;
    int32 WorstWithdrawCar=INDEX_NONE,WorstWithdrawRole=INDEX_NONE;
    double WorstWithdrawAge=0.;""")
p.write_text(s,encoding="utf8")
