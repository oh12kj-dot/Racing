from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
def r(a,b):
 global s
 assert s.count(a)==1,(a,s.count(a))
 s=s.replace(a,b)
r("""        return EarlyRearOld(Role) ?
            1.-FMath::Clamp((Age-RearOldDone)/WalkHomeSeconds,0.,1.) : Staging;""","""        if(!EarlyRearOld(Role)) return Staging;
        // Clear the rear wing early, then merge back into the original
        // spacing before the shared garage aisle. This monotone ease
        // reduces walking speed without a stop, snap or backward motion.
        const double Lead=(FormulaWorkEnd-RearOldDone)*(1.-MixStep(3.28,4.37,Age));
        return 1.-FMath::Clamp((Age-FormulaWorkEnd+Lead)/WalkHomeSeconds,0.,1.);""")
r("""    FVector Staged[10];
    FVector CarryCorrection[10];""","""    FVector Staged[10];
    int32 StagedRole[10];
    FVector CarryCorrection[10];""")
r("""            for(int32 K=0;K<Shown;++K)
                MinWithdrawalWorkerGap=FMath::Min(MinWithdrawalWorkerGap,
                    FVector::Dist2D(P.Pelvis,Staged[K]));
            RecordWithdraw""","""            RecordWithdraw""")
r("""        for(int32 K=0;K<Shown;++K) MinWorkerGap=FMath::Min(MinWorkerGap,FVector::Dist2D(Staged[K],P.Pelvis));
        Staged[Shown++]=P.Pelvis;""","""        for(int32 K=0;K<Shown;++K)
        {
            const double PairGap=FVector::Dist2D(Staged[K],P.Pelvis);
            MinWorkerGap=FMath::Min(MinWorkerGap,PairGap);
            const bool bPairLeaving=Ready==2 ||
                (EarlyRearOld(6) && (J==6 || StagedRole[K]==6));
            if(bPairLeaving && PairGap<MinWithdrawalWorkerGap)
            {
                MinWithdrawalWorkerGap=PairGap; WorstSpacingCar=Car;
                WorstSpacingRoles[0]=StagedRole[K]; WorstSpacingRoles[1]=J; WorstSpacingAge=Age;
            }
        }
        StagedRole[Shown]=J;
        Staged[Shown++]=P.Pelvis;""")
a='    Report+=FString::Printf(TEXT("withdrawal_min_worker_spacing_cm='
r(a,'    Report+=FString::Printf(TEXT("withdrawal_worst_spacing_car=%d'+chr(92)+'nwithdrawal_worst_spacing_roles=%d,%d'+chr(92)+'nwithdrawal_worst_spacing_age=%.6f'+chr(92)+'n"),'+chr(10)+'        WorstSpacingCar,WorstSpacingRoles[0],WorstSpacingRoles[1],WorstSpacingAge);'+chr(10)+a)
p.write_text(s,encoding="utf8")
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.h")
s=p.read_text(encoding="utf8").replace("    double MinWithdrawalWorkerGap=1000.;","""    double MinWithdrawalWorkerGap=1000.,WorstSpacingAge=0.;
    int32 WorstSpacingCar=INDEX_NONE,WorstSpacingRoles[2]={INDEX_NONE,INDEX_NONE};""")
p.write_text(s,encoding="utf8")
