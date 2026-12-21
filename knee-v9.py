from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
def r(a,b):
 global s
 assert s.count(a)==1,(a,s.count(a))
 s=s.replace(a,b)
r("""                    const FVector KneeDir=P.Knee[Leg]-P.Hip[Leg];
                    P.Knee[Leg]=Bend(P.Hip[Leg],P.Foot[Leg],KneeDir,43.,43.);""","""                    // A worker turns along the apron before backing past
                    // the sill. Preserve the planted boot, but don't retain
                    // the service kneel that projects a knee toward the car.
                    const double Turn=MixStep(2.04,2.26,Age)*(1.-MixStep(2.45,2.70,Age));
                    const FVector Old=(P.Knee[Leg]-P.Hip[Leg]).GetSafeNormal();
                    const FVector RailKnee=(-Fwd-.45*Left).GetSafeNormal();
                    const FVector KneeDir=FMath::Lerp(Old,RailKnee,Turn);
                    P.Knee[Leg]=Bend(P.Hip[Leg],P.Foot[Leg],KneeDir,43.,43.);""")
r("""    const auto Show=[&](int32 J,FPose P)
    {""","""    const auto AuditFormulaWithdraw=[&](const RacePitHull::FHull& H,const FPose& P,int32 Role)
    {
        const double G=H.PoseGap(P);
        if(G<MinWithdrawGap)
        {
            // Split the exact pose audit into shoe / leg / trunk / arm at
            // the worst sample. No speculative safety clearance claim.
            const auto Bone=[&](FVector A0,FVector B0,double R)
            {
                double Gap=1000.;
                const int32 Count=FMath::Clamp(FMath::CeilToInt(FVector::Distance(A0,B0)/9.),2,12);
                for(int32 N=0;N<=Count;++N) Gap=FMath::Min(Gap,H.Gap(FMath::Lerp(A0,B0,double(N)/Count),R));
                return Gap;
            };
            WorstWithdrawPart[0]=WorstWithdrawPart[1]=WorstWithdrawPart[3]=1000.;
            WorstWithdrawPart[2]=FMath::Min(FMath::Min3(H.Gap(P.Pelvis,18.),H.Gap(P.Chest,21.),
                H.Gap(P.Head,14.)),Bone(P.Pelvis,P.Chest,17.5));
            for(int32 K=0;K<2;++K)
            {
                WorstWithdrawPart[0]=FMath::Min(WorstWithdrawPart[0],H.Gap(P.Foot[K]+P.Forward*6.,14.));
                WorstWithdrawPart[1]=FMath::Min3(WorstWithdrawPart[1],
                    Bone(P.Hip[K],P.Knee[K],10.5),Bone(P.Knee[K],P.Foot[K],8.));
                const FVector Aim=P.HandForward[K].IsNearlyZero() ?
                    (P.Hand[K]-P.Elbow[K]).GetSafeNormal() : P.HandForward[K].GetSafeNormal();
                const double Arm=FMath::Min3(Bone(P.Shoulder[K],P.Elbow[K],8.7),
                    Bone(P.Elbow[K],P.Hand[K],6.),H.Gap(P.Hand[K]+Aim*6.,6.6));
                WorstWithdrawPart[3]=FMath::Min(WorstWithdrawPart[3],Arm);
            }
        }
        RecordWithdraw(G,P,Geometry->ToUe(BoxS,BoxT),Fwd,Car,Role,Age);
    };
    const auto Show=[&](int32 J,FPose P)
    {""")
r("RecordWithdraw(DepartureHull.PoseGap(P),P,Centre,Fwd,Car,J,Age);","AuditFormulaWithdraw(DepartureHull,P,J);")
r("RecordWithdraw(RaisedHull.PoseGap(P),P,Geometry->ToUe(BoxS,BoxT),Fwd,Car,J,Age);","AuditFormulaWithdraw(RaisedHull,P,J);")
a='    Report+=FString::Printf(TEXT("withdrawal_worst_car='
r(a,'    Report+=FString::Printf(TEXT("withdrawal_worst_parts_foot_leg_trunk_arm_cm=%.3f,%.3f,%.3f,%.3f'+chr(92)+'n"),'+chr(10)+'        WorstWithdrawPart[0],WorstWithdrawPart[1],WorstWithdrawPart[2],WorstWithdrawPart[3]);'+chr(10)+a)
p.write_text(s,encoding="utf8")
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.h")
s=p.read_text(encoding="utf8").replace("    double WorstWithdrawAge=0.;","    double WorstWithdrawAge=0.,WorstWithdrawPart[4]={1000.,1000.,1000.,1000.};")
p.write_text(s,encoding="utf8")
