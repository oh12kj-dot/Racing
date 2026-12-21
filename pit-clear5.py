from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
def r(a,b):
 global s
 assert s.count(a)==1,(a,s.count(a))
 s=s.replace(a,b)
r("    const double DetourX=Role<4 ? 4.15 : -4.05;","""    const double DetourX=Role<4 ? 4.88 : -4.56;""")
r("""    return Blend(Moving,Mark,MixStep(.88,1.,Route));""","""    const double PoseMix=MixStep(.88,1.,Route);
    FPose P=Blend(Moving,Mark,PoseMix);
    // Blend joint orientation, not the travelled anchor: blending the two
    // world positions cuts a diagonal across the corner of the planned path.
    if(bSingleSeater) P=RacePitHull::Translate(P,(Base-Feet)*PoseMix);
    return P;""")
r("""    FVector Staged[10];
    int32 Shown=0;""","""    FVector Staged[10];
    FVector CarryCorrection[10]={};
    int32 Shown=0;""")
r("""        if(!MainRoadClear(P,BoxS)) return;
        if(Ready==2 && Route<1. && Route>0.)
            RecordWithdraw(DepartureHull.PoseGap(P));
        const double Margin""","""        if(Ready==2 && Route<1. && Route>0.)
        {
            // The detour is authored in the box frame, but the nose and
            // wings follow the recording and can rotate while pulling away.
            // Protect the entire posed skeleton in that actual chassis frame.
            const FVector Before=P.Pelvis;
            bool bMoved=false;
            GuardCrew(P,DepartureHull,Fwd,Left,[&](const FPose& Q)
            {
                if(FMath::Min3(LaneClear(Q.Pelvis)-17.,LaneClear(Q.Foot[0])-9.,LaneClear(Q.Foot[1])-9.)<0.)
                    return false;
                for(int32 K=0;K<Shown;++K)
                    if(FVector::DistSquared2D(Q.Pelvis,Staged[K])<FMath::Square(42.)) return false;
                return FMath::Abs((Q.Pelvis-Centre).Dot(Fwd))<550.;
            },bMoved);
            CarryCorrection[J]=P.Pelvis-Before;
            RecordWithdraw(DepartureHull.PoseGap(P));
        }
        if(!MainRoadClear(P,BoxS)) return;
        const double Margin""")
r("""    ActiveNow+=Shown;
    LastVisible[Car]=Shown;""","""    if(Ready==2 && Route<1. && Route>0.)
        for(int32 J=0;J<16;++J)
            if(auto* Tool=Crew.Prop[J].Get();Tool && Tool->IsVisible())
            {
                const int32 Role=J<8 ? J : J<12 ? 2*(J-8) : 8+(J&1);
                Tool->SetWorldLocation(Tool->GetComponentLocation()+CarryCorrection[Role]);
            }
    ActiveNow+=Shown;
    LastVisible[Car]=Shown;""")
p.write_text(s,encoding="utf8")
