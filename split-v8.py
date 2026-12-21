from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
def r(a,b):
 global s
 assert s.count(a)==1,(a,s.count(a))
 s=s.replace(a,b)
a=s.index("    const double RearSeparation=46.*")
b=s.index("    const auto SetProp=",a)
s=s[:a]+"""    const double Separation=MixStep(1.91,2.40,Age)*(1.-MixStep(2.48,3.20,Age));
    const auto PreparedOffset=[&](int32 Role)
    {
        if((Role!=2 && Role!=6) || (!bWorking && Ready!=2)) return FVector::ZeroVector;
        const FVector Nominal=Role==6 && bWorking ? (Geometry->ToUe(BoxS,BoxT)-Centre)*
            MixStep(2.12,RearOldDone,Age) : FVector::ZeroVector;
        // Two short steps in opposite directions create a handoff lane
        // without putting the rear handler across the sculpted sidepod.
        return Nominal+Fwd*((Role==2 ? 14. : -20.)*Separation);
    };
""" +s[b:]
s=s.replace("Pos+=FixRearMark(Role);","Pos+=PreparedOffset(Role);")
r("""        P=RacePitHull::Translate(P,FixRearMark(J));
        const double WorkerRoute=RoleRoute(J);""","""        P=RacePitHull::Translate(P,PreparedOffset(J));
        const auto TuckArms=[&](double Amount)
        {
            if(Amount<=.001) return;
            const FVector Facing=P.Forward;
            const FVector Across=FVector::CrossProduct(Up,Facing);
            for(int32 H=0;H<2;++H)
            {
                const double Side=H ? 1. : -1.;
                const FVector Palm=P.Shoulder[H]+Across*(1.5*Side)+Facing*9.-Up*43.;
                P.Hand[H]=FMath::Lerp(P.Hand[H],Palm,Amount);
                P.Elbow[H]=Bend(P.Shoulder[H],P.Hand[H],Across*(Side*.16)-Facing*.65,27.,27.);
            }
        };
        const double WorkerRoute=RoleRoute(J);""")
a=s.index("            if(Tuck>.001)",s.index("const auto TuckArms"))
b=s.index("            const double Gap=DepartureHull.PoseGap(P);",a)
s=s[:a]+"""            TuckArms(Tuck);
"""+s[b:]
r("""        if(J==6 && bWorking && !bLeaving && RearSeparation>.01)
        {
            const auto RaisedHull=""","""        if((J==2 || J==6) && bWorking && !bLeaving && Separation>.001)
        {
            TuckArms(.70*Separation);
            const auto RaisedHull=""")
r("""                ((EarlyRearOld(6) || (bWorking && RearSeparation>.01)) &&
                    (J==6 || StagedRole[K]==6));""","""                (EarlyRearOld(6) && (J==6 || StagedRole[K]==6)) ||
                (bWorking && Separation>.001 &&
                    (J==2 || J==6 || StagedRole[K]==2 || StagedRole[K]==6));""")
p.write_text(s,encoding="utf8")
