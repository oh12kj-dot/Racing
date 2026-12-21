from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
def r(a,b):
 global s
 assert s.count(a)==1,(a,s.count(a))
 s=s.replace(a,b)
r("MarkCue(bSignalGreen,Since,Ready,Staging,T.pit_phase);","MarkCue(bSignalGreen,Since,Ready,Staging,bReleased);") if s.count("MarkCue(bSignalGreen,Since,Ready,Staging,T.pit_phase);")==1 else None
s=s.replace("MarkCue(bSignalGreen,Since,Ready,Staging,T.pit_phase);","MarkCue(bSignalGreen,Since,Ready,Staging,bReleased);")
r("""    const double X=(Feet-Box).Dot(Fwd)*.01;""","""    const double X=(Feet-Box).Dot(Fwd)*.01;
    const FVector Out=Flat(Geometry->ToUe(BoxS,BoxT+1.)-Box);
    const double Y=BoxT+(Feet-Box).Dot(Out)*.01;""")
a=s.index("    const double InsideRun=(Door-Home).Size();")
b=s.index("    FPose Moving=Walk(",a)
s=s[:a]+"""    // Lane-side AX handlers must skirt the nose/tail before crossing to
    // the garage side. Use the already qualified tyre marks, then go around
    // the car at the corresponding end without entering the fast lane.
    const bool bAround=bSingleSeater && (Role==2 || Role==3 || Role==6 || Role==7);
    const double DetourX=Role<4 ? 4.15 : -4.05;
    const FVector Turn=Geometry->ToUe(BoxS+DetourX,BoxT+2.70);
    const FVector End=Geometry->ToUe(BoxS+DetourX,Y);
    FVector RouteNode[5]={Home,Door,bAround?Turn:Feet,bAround?End:Feet,Feet};
    double TotalRun=0.;
    for(int32 K=0;K<4;++K) TotalRun+=(RouteNode[K+1]-RouteNode[K]).Size();
    const double Cadence=Route*TotalRun;
    double Remain=Cadence;
    FVector Base=Feet, After=Feet-Door;
    for(int32 K=0;K<4;++K)
    {
        const FVector D=RouteNode[K+1]-RouteNode[K];
        const double Length=D.Size();
        if(Length<.001) continue;
        if(Remain<=Length+.001)
        {
            Base=FMath::Lerp(RouteNode[K],RouteNode[K+1],FMath::Clamp(Remain/Length,0.,1.));
            After=D;
            if(K+2<5 && Remain>Length-50.)
            {
                const FVector Next=RouteNode[K+2]-RouteNode[K+1];
                if(!Next.IsNearlyZero())
                    After=FMath::Lerp(D.GetSafeNormal(),Next.GetSafeNormal(),MixStep(Length-50.,Length,Remain));
            }
            break;
        }
        Remain-=Length;
    }
    const FVector Heading=(bLeaving?-1.:1.)*After;
""" +s[b:]
r("""        if(Route<1.) ++GarageMotionSamples;
                const int32 ToolId""","""        if(Route<1.) ++GarageMotionSamples;
                const int32 ToolId""") if False else None
r('''    for(int32 I=0;I<10;++I)
    {
        const auto& W=ProbeWorkers[I];''','''    Report+=FString::Printf(TEXT("crew_red_samples=%d\\ncrew_green_samples=%d\\ncrew_premature_green=%d\\nheld_withdrawal_samples=%d\\ngt3_controller_samples=%d\\n"),
        RedCueSamples,GreenCueSamples,PrematureGreen,HeldWithdrawalSamples,ControllerSamples);
    for(int32 I=0;I<10;++I)
    {
        const auto& W=ProbeWorkers[I];''')
p.write_text(s,encoding="utf8")
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.h")
s=p.read_text(encoding="utf8").replace("uint32 PitPhase)","bool bRecordedReleased)").replace("PitPhase!=3u","!bRecordedReleased")
p.write_text(s,encoding="utf8")
