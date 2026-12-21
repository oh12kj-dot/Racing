from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
def rep(a,b):
 global s
 assert s.count(a)==1,(a,s.count(a))
 s=s.replace(a,b)
rep("    constexpr double Gt3ParkedWorkEnd=9.06, SettleTime=.18;","""    constexpr double Gt3ParkedWorkEnd=9.06, FormulaWorkEnd=2.95, SettleTime=.18;
    constexpr double Gt3WithdrawStart=9.02;
    // The same timeline controls footsteps both before and after solver release.
    double RetreatRoute(double WorkAge,bool bFormula)
    {
        const double Begin=bFormula ? FormulaWorkEnd : Gt3WithdrawStart;
        const double Duration=bFormula ? 4.8 : 5.25;
        return 1.-FMath::Clamp((WorkAge-Begin)/Duration,0.,1.);
    }""")
rep("    // Retreat begins after the car is released, not on the fast-lane limit.","    // Staff clear as their work ends, independently of the actual release.")
rep("        else if(Type>=6)","""        else if(Type>=10)
        {
            if(Type==10) // release-lamp fixture; X is the upstream viewing axis
                Shape.Box({-4.,-15.,-18.},{4.,15.,18.});
            else if(Type==11 || Type==12)
                Shape.Ring(3.9,5.5,8.5,0.,24);
            else if(Type==13 || Type==14) // two faces of the controller's paddle
            {
                Shape.Ring(-1.,1.,12.5,0.,24);
                Metal.Box({-.7,-1.6,-32.},{.7,1.6,-11.});
            }
            else // straight stop mark and bright approach tabs
            {
                Shape.Box({-5.,-82.,-.3},{5.,82.,.3});
                Shape.Box({-27.,-82.,-.3},{5.,-73.,.3});
                Shape.Box({-27.,73.,-.3},{5.,82.,.3});
            }
        }
        else if(Type>=6)""")
rep("        if(!Shape.V.IsEmpty()) Shape.Add(P,Master,0,Type==2?FLinearColor(.20f,.10f,.025f):","""        const FLinearColor Signal=(Type==11 || Type==13) ? FLinearColor(1.f,.025f,.012f)
            : (Type==12 || Type==14) ? FLinearColor(.016f,.93f,.11f)
            : Type==15 ? FLinearColor(.86f,.83f,.72f) : FLinearColor(.018f,.021f,.022f);
        if(!Shape.V.IsEmpty()) Shape.Add(P,Master,0,Type>=10 ? Signal : Type==2?FLinearColor(.20f,.10f,.025f):""")
rep("""            else if(AgeByCar[Car]>(bSingleSeater ? 2.95 : Gt3ParkedWorkEnd)) ReadyByCar[Car]=2;""","""            else if(Elapsed>=(bSingleSeater ? FormulaWorkEnd : Gt3WithdrawStart)) ReadyByCar[Car]=2;
            if(ReadyByCar[Car]==2) StageByCar[Car]=RetreatRoute(Elapsed,bSingleSeater);""")
rep("""                StageByCar[Car]=1.-MixStep(.20,CrewReturn,Since);""","""                AgeByCar[Car]=(Time-W.Start)/SimFrameHz;
                StageByCar[Car]=RetreatRoute(AgeByCar[Car],bSingleSeater);
                SinceReleaseByCar[Car]=Since;""")
rep("    double AgeByCar[Cars]={}, StageByCar[Cars]={};","""    double AgeByCar[Cars]={}, StageByCar[Cars]={}, SinceReleaseByCar[Cars]={};
    for(double& Since:SinceReleaseByCar) Since=-1.;""")
rep("""                for (int32 J=0;J<16;++J)
                    Crew.Prop[J]=J<8 ? FFormulaGrid::CreatePitWheel(Actor,J<4)
                                    : BuildProp(Actor,Mat,J<12 ? 4 : J<14 ? 9 : 3);""","""                for (int32 J=0;J<16;++J)
                    Crew.Prop[J]=J<8 ? FFormulaGrid::CreatePitWheel(Actor,J<4)
                                    : BuildProp(Actor,Mat,J<12 ? 4 : J<14 ? 9 : 3);
                for(int32 K=16;K<19;++K) Crew.Prop[K]=BuildProp(Actor,Mat,K-6);""")
rep("""                for(int32 Role=0;Role<3;++Role) Crew.Rig[Role].Build(Actor,Actor->GetRootComponent(),Mat,Bay%6,Role);""","""                for(int32 Role=0;Role<4;++Role) Crew.Rig[Role].Build(Actor,Actor->GetRootComponent(),Mat,Bay%6,
                    Role==3 ? 2 : Role);
                for(int32 K=13;K<16;++K) Crew.Prop[K]=BuildProp(Actor,Mat,K);""")
rep("""        if (bSingleSeater)
        {
            FormulaService""","""        const bool bReleased=T.pit_phase==SIM_PIT_RELEASED;
        const double Since=SinceReleaseByCar[Car];
        const bool bSignalGreen=bReleased && (Since<0. || Since<.90);
        const auto Place=[&](int32 Id,const FVector& At,const FVector& Dir)
        {
            if(auto* P=Crew.Prop[Id].Get())
            {
                P->SetWorldLocationAndRotation(At,Dir.Rotation());
                P->SetVisibility(true);
            }
        };
        if (bSingleSeater)
        {
            // Overhead housing faces the driver. Only a recorded release may show green.
            const FVector Gantry=Geometry->ToUe(BoxS+3.20,BoxT,2.09);
            Place(16,Gantry,-Along);
            if(Since<0. || bSignalGreen)
                Place(bSignalGreen?18:17,Gantry+FVector(0,0,bSignalGreen?-8.:8.),-Along);
            MarkCue(bSignalGreen,Since,Ready,Staging,T.pit_phase);
            FormulaService""")
rep("        const auto Lat=[&]", """        // The controller is the one person who stays by the safe garage-side
        // edge while crew and tools move away. Never walk across the car's nose.
        auto& Controller=Crew.Rig[3];
        Controller.SetVisible(false);
        const double GuideT=FMath::Min(BoxT+3.25,Garage-1.40);
        if(GuideT>BoxT+2.65)
        {
            const FVector Foot=Geometry->ToUe(BoxS+3.40,GuideT);
            const FVector Driver=CentreForCar(*Geometry,T,B.Status[Car],Alpha);
            FPose P=Walk(Foot,Driver-Foot,0.,0.);
            const FVector Side=FVector::CrossProduct(FVector::UpVector,P.Forward);
            const double Gesture=bSignalGreen ? FMath::Sin(UE_PI*FMath::Clamp((Since<0.?0.:Since)/.9,0.,1.)) : 0.;
            P.Hand[1]=P.Shoulder[1]+P.Forward*(bSignalGreen ? 17.+26.*Gesture : 35.)+FVector(0,0,bSignalGreen ? -19.+14.*Gesture : -18.);
            P.Elbow[1]=Bend(P.Shoulder[1],P.Hand[1],Side-P.Forward*.5,27.,27.);
            P.HeadForward=(Driver+FVector(0.,0.,82.)-P.Head).GetSafeNormal();
            const double GuideRoute=Since>=0. ? 1.-MixStep(.90,5.95,Since) : Ready==1 ? Staging : 1.;
            P=GaragePose(P,BoxS,GuideRoute,3,Since>=0.);
            if(MainRoadClear(P,BoxS))
            {
                Controller.Pose(P); Controller.SetVisible(true); RememberProbe(Car,3,P);
                const FVector Paddle= P.Hand[1]+FVector(0.,0.,27.);
                const FVector Face=Flat(Driver-Paddle);
                if(Since<0. || bSignalGreen) Place(bSignalGreen?14:13,Paddle,Face);
                ++ControllerSamples;
            }
            Place(15,Geometry->ToUe(BoxS+2.42,BoxT,.014),Along);
        }
        MarkCue(bSignalGreen,Since,Ready,Staging,T.pit_phase);
        const auto Lat=[&]""")
rep("""    const double Attend=bWorking ? MixStep(0.,.39,Age)*(1.-MixStep(2.27,2.87,Age)) : 0.;""","""    // The shaft remains connected while the front operator swivels aside;
    // contact is dropped at the end of the tyre work, not at the green light.
    const double Attend=bWorking ? MixStep(0.,.39,Age)*(1.-MixStep(2.20,2.87,Age)) : 0.;""")
rep("""        const FVector Pivot=Pad+Axis*37.+Up*7.;
        const FVector Grip=Pivot+Axis*(43.+9.*Lift)+Up*(72.-31.*Lift);
        const FVector Feet=Pad+Axis*112.-Up;""","""        const double Swivel=J==0 && bWorking ?
            MixStep(.80,1.65,Age)*(1.-MixStep(2.20,2.87,Age)) : 0.;
        const FVector Handle=(Axis*(1.-.79*Swivel)+Left*(.98*Swivel)).GetSafeNormal();
        const FVector Pivot=Pad+Handle*37.+Up*7.;
        const FVector Grip=Pivot+Handle*(43.+9.*Lift)+Up*(72.-31.*Lift);
        const FVector Feet=Pad+Handle*112.-Up;""")
rep("SetProp(12+J,Pad,Axis,FVector(1.,1.,1.+Lift*.5));","SetProp(12+J,Pad,Handle,FVector(1.,1.,1.+Lift*.5));")
p.write_text(s,encoding="utf8")
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.h")
s=p.read_text(encoding="utf8").replace("Prop[16]","Prop[19]").replace("    int32 ReadyNow=","""    void MarkCue(bool bGreen,double Since,int32 Ready,double Staging,uint32 PitPhase)
    {
        if(bGreen) ++GreenCueSamples;
        else if(Since<0.) ++RedCueSamples;
        if(bGreen && PitPhase!=SIM_PIT_RELEASED) ++PrematureGreen;
        if(Ready==2 && Since<0. && Staging<1.) ++HeldWithdrawalSamples;
    }
    int32 GreenCueSamples=0,RedCueSamples=0,PrematureGreen=0,HeldWithdrawalSamples=0,ControllerSamples=0;
    int32 ReadyNow=""").replace("        if(bGreen && PitPhase!=SIM_PIT_RELEASED) ++PrematureGreen;","        if(bGreen && PitPhase!=3u) ++PrematureGreen;")
p.write_text(s,encoding="utf8")
