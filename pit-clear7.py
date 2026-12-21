from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
def r(a,b):
 global s
 assert s.count(a)==1,(a,s.count(a))
 s=s.replace(a,b)
r("    const double DetourX=Role<4 ? 4.88 : -4.56;","""    const double DetourX=bLeaving ? (Role<4 ? (Role&1 ? 5.32 : 4.54) : (Role&1 ? -5.21 : -4.43))
        : Role<4 ? 4.88 : -4.56;""")
r("    const FVector Turn=Geometry->ToUe(BoxS+DetourX,BoxT+2.70);","""    const FVector Turn=Geometry->ToUe(BoxS+DetourX,
        BoxT+(bLeaving && bAround ? (Role&1 ? 3.60 : 2.87) : 2.70));""")
r("    const double LaneRoom=100.*(T-LaneOuter)+(bClearEdge?31.:0.);","    const double LaneRoom=100.*(T-LaneOuter)+(bClearEdge && Ready!=2 ? 31.:0.);")
r("""                const double Unspread=1.-MixStep(.90,1.,Route);
                // Close the fan smoothly when the apron opens up. Resolve
                // crowded sash transitions without cutting a worker's visibility.
                for(int32 Pass=0;Pass<2;++Pass)""","""                const double Unspread=Ready==1 ? 1.-MixStep(.90,1.,Route) : 0.;
                // The garage entrance can fan out arriving crews. During
                // withdrawal each runner gets a fixed route; a passing
                // teammate must never repel an actor back along this track.
                for(int32 Pass=0;Pass<2 && Unspread>.001;++Pass)""")
a=s.index("            // The detour is authored in the box frame, but the nose")
b=s.index("            RecordWithdraw(DepartureHull.PoseGap(P),P,Centre,Fwd);",a)
s=s[:a]+"""            // The anchored route keeps the worker outside the nominal car.
            // A small continuous allowance handles yaw of the departing wing;
            // avoid the discrete pose search/repulsion used during active work.
            const double Gap=DepartureHull.PoseGap(P);
            const double Need=FMath::Clamp(1.30-Gap,0.,20.);
            const FVector Local=DepartureHull.Local(P.Pelvis);
            const double Lean=FMath::Clamp(Local.Y/48.,-1.,1.);
            const double LaneMargin=FMath::Min3(LaneClear(P.Pelvis)-17.,
                LaneClear(P.Foot[0])-9.,LaneClear(P.Foot[1])-9.);
            const double Across=Need*Lean;
            const double ClearAcross=FMath::Max(Across,-FMath::Max(0.,LaneMargin));
            const double AlongEnd=(J<4 || J==8) ? 1. : -1.;
            const FVector Shift=Left*ClearAcross+Fwd*(AlongEnd*.64*(Need-FMath::Abs(ClearAcross)));
            P=RacePitHull::Translate(P,Shift);
            CarryCorrection[J]=Shift;
            for(int32 K=0;K<Shown;++K)
                MinWithdrawalWorkerGap=FMath::Min(MinWithdrawalWorkerGap,
                    FVector::Dist2D(P.Pelvis,Staged[K]));
""" +s[b:]
r("""    const auto Hull=ChassisHull(A,B,Car,Alpha,CentreForCar(*Geometry,Status,B.Status[Car],Alpha),
        Left,BodyLift[Car],true);""","""    const auto Hull=Ready==2 ? RacePitHull::FHull{Origin,Fwd,Left,Up,true,1.} :
        ChassisHull(A,B,Car,Alpha,CentreForCar(*Geometry,Status,B.Status[Car],Alpha),
            Left,BodyLift[Car],true);""")
r("""        for(int32 I=0;I<Shown;++I)
            if(FVector::DistSquared2D(P.Pelvis,Staged[I])<FMath::Square(Margin)) return false;""","""        if(Ready!=2)
            for(int32 I=0;I<Shown;++I)
                if(FVector::DistSquared2D(P.Pelvis,Staged[I])<FMath::Square(Margin)) return false;""")
r("""        bool bNear=false;
        for(int32 I=0;I<Shown;++I)""","""        if(Ready==2) return;
        bool bNear=false;
        for(int32 I=0;I<Shown;++I)""")
a='    Report+=FString::Printf(TEXT("selected_cue='
r(a,'    Report+=FString::Printf(TEXT("withdrawal_min_worker_spacing_cm=%.3f'+chr(92)+'n"),MinWithdrawalWorkerGap);'+chr(10)+a)
p.write_text(s,encoding="utf8")
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.h")
s=p.read_text(encoding="utf8").replace("    double MinWithdrawGap=","    double MinWithdrawalWorkerGap=1000.;"+chr(10)+"    double MinWithdrawGap=")
p.write_text(s,encoding="utf8")
