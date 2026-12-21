from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
def r(a,b):
 global s
 assert s.count(a)==1,(a,s.count(a))
 s=s.replace(a,b)
r("""    const auto FixRearMark=[&](int32 Role)
    {
        return Role==6 && bWorking ? (Geometry->ToUe(BoxS,BoxT)-Centre)*
            MixStep(2.12,RearOldDone,Age) : FVector::ZeroVector;
    };""","""    const double RearSeparation=46.*MixStep(1.91,2.40,Age)*(1.-MixStep(2.48,3.20,Age));
    const auto FixRearMark=[&](int32 Role)
    {
        if(Role!=6 || (!bWorking && Ready!=2)) return FVector::ZeroVector;
        const FVector Nominal=bWorking ? (Geometry->ToUe(BoxS,BoxT)-Centre)*
            MixStep(2.12,RearOldDone,Age) : FVector::ZeroVector;
        // The old front/rear handlers both occupy the same narrow side
        // after the rim runs out. Give the rear handler its own half-step
        // before departure; let the path absorb that lead as it turns aft.
        return Nominal-Fwd*RearSeparation;
    };""")
r("""        if(!MainRoadClear(P,BoxS)) return;
        const double Margin=FMath::Min3(LaneClear(P.Pelvis)-17.""","""        if(J==6 && bWorking && !bLeaving && RearSeparation>.01)
        {
            const auto RaisedHull=ChassisHull(A,B,Car,Alpha,CentreForCar(*Geometry,Status,B.Status[Car],Alpha),
                Left,BodyLift[Car],true);
            RecordWithdraw(RaisedHull.PoseGap(P),P,Geometry->ToUe(BoxS,BoxT),Fwd,Car,J,Age);
        }
        if(!MainRoadClear(P,BoxS)) return;
        const double Margin=FMath::Min3(LaneClear(P.Pelvis)-17.""")
r("""                (EarlyRearOld(6) && (J==6 || StagedRole[K]==6));""","""                ((EarlyRearOld(6) || (bWorking && RearSeparation>.01)) &&
                    (J==6 || StagedRole[K]==6));""")
p.write_text(s,encoding="utf8")
