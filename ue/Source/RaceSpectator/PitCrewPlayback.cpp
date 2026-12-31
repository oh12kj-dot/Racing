#include "PitCrewPlayback.h"
#include "PitCrewStage.h"
#include "SimAppOptions.h"

using namespace PitCrewStage;

FPose FPitCrewPlayback::GaragePose(const FPose& Mark,double BoxS,double Progress,int32 Role,
    bool bLeaving) const
{
    if(Progress>=1.) return Mark;
    const FVector Box=Geometry->ToUe(BoxS,BoxT);
    const FVector Fwd=Flat(Geometry->ToUe(BoxS+1.,BoxT)-Box);
    const FVector Feet=FVector(Mark.Pelvis.X,Mark.Pelvis.Y,
        (Mark.Foot[0].Z+Mark.Foot[1].Z)*.5-9.);
    const double X=(Feet-Box).Dot(Fwd)*.01;
    const FVector Out=Flat(Geometry->ToUe(BoxS,BoxT+1.)-Box);
    const double Y=BoxT+(Feet-Box).Dot(Out)*.01;
    // Walk back through the corresponding open shutter, not through the
    // painted working lane between the tire marks. Stagger crossings near the
    // shutter so role rows stay apart. Origins are inside the garage,
    // clear of the back wall, not on the running surface.
    // Formula has two handlers at each corner. Their parking marks
    // often have the same longitudinal s, so clamping all of them to the
    // same door coordinate lets paired bodies overlap inside the garage.
    // Fan rear-to-front through separate standing lanes in the wide shutter.
    const int32 Rank[10]={6,8,5,7,4,2,3,1,9,0};
    const double OrderedX=.79*(Rank[FMath::Clamp(Role,0,9)]-4.5);
    const double ShutterX=bSingleSeater ? OrderedX : FMath::Clamp(X,-3.8,3.8);
    const double HomeX=bSingleSeater ? OrderedX :
        FMath::Clamp(ShutterX+(Role%2 ? .30:-.30),-4.05,4.05);
    const FVector Home=Geometry->ToUe(BoxS+HomeX,Garage+7.65);
    const FVector Door=Geometry->ToUe(BoxS+ShutterX,Garage+.64+.11*(Role%3));
    const double Route=Progress;
    // Lane-side AX handlers must skirt the nose/tail before crossing to
    // the garage side. Use the already qualified tyre marks, then go around
    // the car at the corresponding end without entering the fast lane.
    const bool bAround=bSingleSeater && (Role==2 || Role==3 || Role==6 || Role==7);
    const double DetourX=bLeaving ? (Role<4 ? (Role&1 ? 5.32 : 4.54) : (Role&1 ? -5.21 : -4.43))
        : Role<4 ? 4.88 : -4.56;
    const FVector Turn=Geometry->ToUe(BoxS+DetourX,
        BoxT+(bLeaving && bAround ? (Role&1 ? 3.60 : 2.87) : 2.70));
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
    // The path parameter counts DOWN on withdrawal. Turn the phase too,
    // so that a planted boot does not slide twice as fast as its wearer.
    const double Jog=.85;
    FPose Moving=Walk(Base,Heading,(bLeaving ? TotalRun-Cadence : Cadence)/Jog,
        Jog*MixStep(0.,.11,Route));
    if(bLeaving)
        // Withdraw backwards at the working line before turning for the
        // garage doorway. Holding the original intent avoids a snap at 1.
        Moving.Forward=Flat(FMath::Lerp(Heading,Mark.Forward,MixStep(.65,.94,Route)));
    const double PoseMix=MixStep(.88,1.,Route);
    FPose P=Blend(Moving,Mark,PoseMix);
    // Blend joint orientation, not the travelled anchor: blending the two
    // world positions cuts a diagonal across the corner of the planned path.
    if(bSingleSeater) P=RacePitHull::Translate(P,(Base-Feet)*PoseMix);
    return P;
}

bool FPitCrewPlayback::MainRoadClear(const FPose& P,double HintS)
{
    const auto Gap=[&](const FVector& World,double Radius)
    {
        double S=HintS;
        // Local longitudinal solve, independent of S wrapping at the finish.
        for(int32 I=0;I<2;++I)
        {
            const FVector C=Geometry->ToUe(S,0.);
            const FVector Tangent=Flat(Geometry->ToUe(S+1.,0.)-Geometry->ToUe(S-1.,0.));
            S+=FMath::Clamp((World-C).Dot(Tangent)*.01,-12.,12.);
        }
        const FVector C=Geometry->ToUe(S,0.);
        const FVector Out=Flat(Geometry->ToUe(S,1.)-C);
        return (World-C).Dot(Out)-100.*Geometry->At(S).WidthLeft-Radius;
    };
    double Worst=FMath::Min3(Gap(P.Pelvis,26.),Gap(P.Chest,27.),Gap(P.Head,16.));
    for(int32 Side=0;Side<2;++Side)
        Worst=FMath::Min3(Worst,Gap(P.Foot[Side],18.),Gap(P.Knee[Side],12.));
    for(int32 Side=0;Side<2;++Side)
        Worst=FMath::Min3(Worst,Gap(P.Hand[Side],12.),Gap(P.Elbow[Side],12.));
    MinMainRoadGap=FMath::Min(MinMainRoadGap,Worst);
    if(Worst<0.) ++MainRoadRejected;
    return Worst>=0.;
}

void FPitCrewPlayback::RememberProbe(int32 Car,int32 Role,const FPose& P)
{
    if(Car!=ProbeCar || Role<0 || Role>=10) return;
    auto& Report=ProbeWorkers[Role];
    Report={P.Pelvis,P.Foot[0],P.Foot[1],true};
    for(int32 I=0;I<2;++I)
    {
        Report.BoneCm[I][0]=FVector::Dist(P.Hip[I],P.Knee[I]);
        Report.BoneCm[I][1]=FVector::Dist(P.Knee[I],P.Foot[I]);
        Report.BoneCm[I][2]=FVector::Dist(P.Shoulder[I],P.Elbow[I]);
        Report.BoneCm[I][3]=FVector::Dist(P.Elbow[I],P.Hand[I]);
        Report.Toe[I]=P.ToeLift[I];
        const FVector Boot=Flat(P.Forward).RotateAngleAxis(I?6.:-6.,FVector::UpVector);
        const FVector Axis=(P.Foot[I]-P.Hip[I]).GetSafeNormal();
        const FVector Pole=P.Knee[I]-P.Hip[I];
        const FVector Actual=(Pole-Axis*Pole.Dot(Axis)).GetSafeNormal();
        const FVector Expected=(Boot-Axis*Boot.Dot(Axis)).GetSafeNormal();
        Report.KneeBootDot[I]=Actual.Dot(Expected);
        Report.KneeForwardCm[I]=Pole.Dot(Boot);
    }
}

void FPitCrewPlayback::SetRoadLift(int32 Bay,FVector Origin,FVector Forward,FVector Left,double Deploy,double Lift)
{
    auto& Fixture=RoadLifts[Bay];
    const auto& Road=RoadDimensions[RaceLineup::CarOfBox(Bay)];
    // Rails stay at least 12cm inside the narrowest inner tyre edge.
    // Only the raised deck extends towards the sill after parking.
    const double Inside=FMath::Min(Road.Track[0]*.5-Road.HalfWidth[0],Road.Track[1]*.5-Road.HalfWidth[1])-12.;
    const double Pad=Road.Width*.5-13.;
    const double LengthScale=(Road.Wheelbase*.5-43.)/45.;
    for(int32 Side=0;Side<2;++Side)
    {
        const FVector Out=Left*(Side==0 ? 1. : -1.);
        if(auto* Part=Fixture.Rails[Side].Get())
            Part->SetWorldTransform(FTransform(Out.Rotation(),Origin+Out*Inside,FVector(1.,LengthScale,1.)));
        if(auto* Part=Fixture.Decks[Side].Get())
        {
            const double Raised=FMath::Lerp(4.,FMath::Min(Road.Ride[0],Road.Ride[1])+BodyTravelCm*Lift,Deploy);
            Part->SetWorldTransform(FTransform(Out.Rotation(),Origin+Out*FMath::Lerp(Inside,Pad,Deploy),
                FVector(1.+FMath::Max(0.,Pad-Inside)*Deploy/14.,LengthScale,Raised/12.)));
        }
    }
    Fixture.bActive=Deploy>0. || Lift>0.;
}

void FPitCrewPlayback::Apply(const FSimRecording& Recording,int64 Frame,int64 Next,double Alpha)
{
    if(Partner) Partner->Apply(Recording,Frame,Next,Alpha);
    auto* Actor=Owner.Get(); if(!Actor) return;
    Scan(Recording,Frame+FMath::CeilToInt64(CrewLead*SimFrameHz));
    const FSimFrame& A=Recording.Get(Frame);
    const FSimFrame& B=Recording.Get(Next);
    if(Slot.Num()!=Cars) Slot.SetNum(Cars);
    int32 CrewsOut=0;
    bool Used[Cars]={}, ActiveRoadLift[Cars]={}, bMayBuild=true;
    int32 BayOwner[Cars];
    for(int32& Id:BayOwner) Id=INDEX_NONE;
    ActiveNow=ReadyNow=ApproachNow=ReleaseNow=0; LastAge=-1.; PoseHash=0;
    for(auto& W:ProbeWorkers) W.bShown=false;
    SelectedGearCue=0; SelectedCuePhase=INDEX_NONE; SelectedCrewRoute=1.; SelectedController=false;
    SelectedProbeTick=Frame+Alpha; SelectedBox=INDEX_NONE;
    // What a crew that keeps its pose for this frame goes on saying about its car.
    struct FSaid { bool bCamera,bWide; uint8 Off; double Lift; int32 Shown; } Said[Cars];
    for(int32 Car=0;Car<Cars;++Car) Said[Car]={bCamera[Car],bWideCamera[Car],WheelOffByCar[Car],BodyLift[Car],LastVisible[Car]};
    for(int32 Car=0;Car<Cars;++Car) { bCamera[Car]=bWideCamera[Car]=false; LastVisible[Car]=0; WheelOffByCar[Car]=0; BodyLift[Car]=0.; Gt3LegGap[Car]=1000.; Gt3WheelRoom[Car]=0.; }
    // Evaluate all bays before reclaiming slots. A seek must not need a
    // second distinct frame to display the same ready crew.
    int32 BayByCar[Cars], ReadyByCar[Cars]={};
    double AgeByCar[Cars]={}, StageByCar[Cars]={}, SinceReleaseByCar[Cars]={};
    for(double& Since:SinceReleaseByCar) Since=-1.;
    for(int32& Bay:BayByCar) Bay=INDEX_NONE;
    for(int32 Car=0;Car<FMath::Min(int32(A.CarCount),Cars);++Car)
    {
        const auto& T=A.Status[Car];
        if(!Serves(Car) || T.run_state!=SIM_RUN_RUNNING || !FMath::IsFinite(T.s) || !FMath::IsFinite(T.t)) continue;
        const int32 Actual=ParkedBay(A,Car);
        StageByCar[Car]=1.;
        const auto& Timeline=Stops[Car];
        if(Actual!=INDEX_NONE)
        {
            const auto* W=Timeline.FindByPredicate([&](const FStop& S){return S.Start<=Frame && Frame<S.End;});
            if(!W) continue;
            const double Elapsed=(Frame+Alpha-W->Start)/SimFrameHz;
            BayByCar[Car]=Actual;
            AgeByCar[Car]=Elapsed;
            if(ParkedBay(B,Car)!=Actual) { ++MovingRejected; ReadyByCar[Car]=2; }
            else if(!bSingleSeater && Elapsed<SettleTime) ReadyByCar[Car]=1;
            else if(Elapsed>=(bSingleSeater ? FormulaWorkEnd : Gt3WithdrawStart)) ReadyByCar[Car]=2;
            if(ReadyByCar[Car]==2) StageByCar[Car]=RetreatRoute(Elapsed,bSingleSeater);
            continue;
        }
        // Use actual registered bay and both edges of the recorded stop
        // instead of showing/hiding instantly at phase or distance gates.
        // A queued/stationary glitch shorter than settling cannot claim a bay.
        const double Time=Frame+Alpha;
        for(const auto& W:Timeline)
        {
            if(W.Bay<0 || W.Bay>=BoxCount) continue;
            if(W.End!=MAX_int64 && W.End-W.Start<=FMath::CeilToInt64(SettleTime*SimFrameHz)) continue;
            const double Until=(W.Start-Time)/SimFrameHz;
            const double Since=W.End==MAX_int64 ? -1. : (Time-W.End)/SimFrameHz;
            if(Until>0. && Until<CrewLead)
            {
                BayByCar[Car]=W.Bay; ReadyByCar[Car]=1;
                StageByCar[Car]=1.-MixStep(CrewReadyTime,CrewLead,Until);
                break;
            }
            if(Since>=0. && Since<CrewReturn)
            {
                BayByCar[Car]=W.Bay; ReadyByCar[Car]=2;
                AgeByCar[Car]=(Time-W.Start)/SimFrameHz;
                StageByCar[Car]=RetreatRoute(AgeByCar[Car],bSingleSeater);
                SinceReleaseByCar[Car]=Since;
                break;
            }
        }
    }
    if(bSingleSeater)
    {
        // Resolve a signal from the recorded bay occupant before allocating
        // any animated crew slots. A working car wins over an arriving car.
        int32 SignalCar[Cars];
        for(auto& Car:SignalCar) Car=INDEX_NONE;
        for(int32 Pass=0;Pass<2;++Pass)
        for(int32 Car=0;Car<FMath::Min(int32(A.CarCount),Cars);++Car)
        {
            const int32 Bay=BayByCar[Car];
            if(Bay!=INDEX_NONE && (ReadyByCar[Car]!=0)==(Pass!=0) && SignalCar[Bay]==INDEX_NONE)
                SignalCar[Bay]=Car;
        }
        for(int32 Bay=0;Bay<BoxCount;++Bay)
        {
            const int32 Car=SignalCar[Bay];
            uint8 Cue=0;
            if(Car!=INDEX_NONE)
            {
                const double Since=SinceReleaseByCar[Car];
                const bool bReleased=A.Status[Car].pit_phase==SIM_PIT_RELEASED;
                Cue=bReleased && Since<.90 ? 2 : Since<0. ? 1 : 0;
            }
            FormulaSignals[Bay].SetCue(Cue);
        }
    }
    for(auto& Existing:Slot)
    {
        if(Existing.Car==INDEX_NONE) continue;
        if(BayByCar[Existing.Car]==INDEX_NONE)
        {
            for(auto& Rig:Existing.Rig) Rig.SetVisible(false);
            for(auto& Prop:Existing.Prop) if(Prop.IsValid()) Prop->SetVisibility(false);
            Existing.Car=INDEX_NONE;
        }
    }
    // Service wins any duplicate bay claim; then readiness (normal App
    // plans have distinct assigned bays).
    for(int32 Pass=0;Pass<2;++Pass)
    for(int32 Car=0;Car<FMath::Min(int32(A.CarCount),Cars);++Car)
    {
        const int32 Bay=BayByCar[Car], Ready=ReadyByCar[Car];
        const bool bReady=Ready!=0;
        const double Age=AgeByCar[Car];
        const double Staging=StageByCar[Car];
        if(Bay==INDEX_NONE || bReady!=(Pass!=0) || BayOwner[Bay]!=INDEX_NONE) continue;
        int32 I=INDEX_NONE;
        for(int32 K=0;K<Slot.Num();++K) if(Slot[K].Car==Car && !Used[K]) { I=K;break; }
        if(I==INDEX_NONE)
        {
            for(int32 K=0;K<Slot.Num();++K) if(!Used[K] && Slot[K].Car==INDEX_NONE) { I=K;break; }
        }
        if(I==INDEX_NONE) { ++WithoutCrew; continue; }
        auto& Crew=Slot[I];
        Used[I]=true; BayOwner[Bay]=Car;
        PeakCrews=FMath::Max(PeakCrews,++CrewsOut);
        if(!Crew.bBuilt)
        {
            // Ahead of the car the people are still in the garage: make one person for a frame. At a seek, all at once.
            const bool bWhole=Ready!=1 || Staging>.25;
            if(bWhole || bMayBuild) BuildCrew(Crew,Bay,bWhole);
            bMayBuild=false;
        }
        if(Crew.Car!=Car)
        {
            Crew.Car=Car;
            Crew.PosedAt=-1;
            for(auto& Rig:Crew.Rig) Rig.SetTeam(Bay%6);
        }
        // Up to 15 crews of 10 are out at once. One that is far off or out of the picture moves in every fourth
        // recorded frame only, never more than 8 behind; the others would cost more than the rest of the field.
        const int64 Behind=Crew.PosedAt<0 ? -1 : Frame-Crew.PosedAt;
        if(Crew.bBuilt && Car!=ProbeCar && Behind>=0 && Behind<8 && (Frame+Car)%4!=0 && !InPicture(BoxFirst+Bay*BoxSpacing))
        {
            bCamera[Car]=Said[Car].bCamera; bWideCamera[Car]=Said[Car].bWide;
            WheelOffByCar[Car]=Said[Car].Off; BodyLift[Car]=Said[Car].Lift; LastVisible[Car]=Said[Car].Shown;
            ActiveNow+=LastVisible[Car];
            if(bRoadSport) ActiveRoadLift[Bay]=RoadLifts[Bay].bActive;
            continue;
        }
        Crew.PosedAt=Frame;
        // The GT3 prop mask is built from this recorded frame; do not hide
        // then re-show an unchanged tool, since each transition dirties its
        // render state. Formula owns its separate reconciliation.
        uint32 VisibleGt3Props=0;
        const auto& T=A.Status[Car];
        const double BoxS=BoxFirst+Bay*BoxSpacing;
        // Fixed high pit-wall view across the lane. Keep the whole working
        // line in depth, instead of hiding the crew under the HUD/garage shadow.
        const auto FrameWide=[&]()
        {
            Eye[Car]=Geometry->ToUe(BoxS+3.15,BoxT-9.90,5.60);
            Target[Car]=Geometry->ToUe(BoxS-1.36,BoxT+1.25,1.12);
            bWideCamera[Car]=true;
        };
        const double S=bReady?BoxS:T.s;
        const double Lateral=bReady?BoxT:T.t;
        const FVector Center=Geometry->ToUe(S,Lateral);
        const FVector Along=Flat(Geometry->ToUe(S+1.,Lateral)-Geometry->ToUe(S-1.,Lateral));
        const FVector Left=Flat(Geometry->ToUe(S,Lateral+1.)-Center);
        const auto Ground=[&](double X,double Y)
        {
            return Geometry->ToUe(S+X*.01,Lateral+Y*.01);
        };
        // Secondary parked or moving vehicles may cross this bay. Keep work
        // disabled if anyone other than the serviced car occupies its apron.
        bool bOccupied=false;
        for(int32 Other=0;Other<FMath::Min(int32(A.CarCount),Cars);++Other)
        {
            if(Other==Car || A.Status[Other].run_state==SIM_RUN_WITHDRAWN) continue;
            const auto& O=A.Status[Other];
            if(O.t>LaneOuter-.12 && FMath::Abs(Geometry->Delta(S,O.s))<6.9)
            { bOccupied=true;break; }
        }
        const bool bReleased=T.pit_phase==SIM_PIT_RELEASED;
        const double Since=SinceReleaseByCar[Car];
        const bool bSignalGreen=bReleased && (Since<0. || Since<.90);
        if(Car==ProbeCar)
        {
            SelectedGearCue=bSignalGreen ? 2 : Since<0. ? 1 : 0;
            SelectedCuePhase=int32(T.pit_phase);
            SelectedBox=Bay;
            SelectedCrewRoute=Staging;
        }
        const auto Place=[&](int32 Id,const FVector& At,const FVector& Dir)
        {
            if(auto* P=Crew.Prop[Id].Get())
            {
                P->SetWorldLocationAndRotation(At,Dir.Rotation());
                VisibleGt3Props|=1u<<Id;
            }
        };
        if (bSingleSeater)
        {
            MarkCue(bSignalGreen,Since,Ready,Staging,bReleased);
            FormulaService(Crew,Car,Bay,Ready,Age,bOccupied,A,B,Alpha,Staging);
            continue;
        }
        // The controller is the one person who stays by the safe garage-side
        // edge while crew and tools move away. Never walk across the car's nose.
        auto& Controller=Crew.Rig[3];
        bool bControllerVisible=false;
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
                Controller.Pose(P); bControllerVisible=true; RememberProbe(Car,3,P);
                const FVector Paddle= P.Hand[1]+FVector(0.,0.,27.);
                const FVector Face=Flat(Driver-Paddle);
                if(Since<0. || bSignalGreen) Place(bSignalGreen?14:13,Paddle,Face);
                ++ControllerSamples;
                if(Car==ProbeCar) SelectedController=true;
            }
            Place(15,Geometry->ToUe(BoxS+2.42,BoxT,.014),Along);
        }
        MarkCue(bSignalGreen,Since,Ready,Staging,bReleased);
        const auto Lat=[&](const FVector& V){return Lateral+.01*FVector::DotProduct(V-Center,Left);};
        // Occupancy blocks manual wheel work below; it must not collapse an
        // already raised lift under the parked car when adjacent traffic moves.
        const auto Support=RoadPitTimeline::Evaluate(Age,!bReady,RaceLineup::CarOfBox(Bay)==Car);
        const double Rise=bRoadSport ? Support.Lift : !bOccupied && !bReady
            ? MixStep(LiftBegin,LiftTop,Age)*(1.-MixStep(DropBegin,DropDone,Age)) : 0.;
        BodyLift[Car]=BodyTravelCm*Rise;
        const auto Hub=[&](int32 Index){
            return FMath::Lerp(SimCoords::ToUeLocation(A.Wheel[Car*4+Index].position),
                SimCoords::ToUeLocation(B.Wheel[Car*4+Index].position),Alpha)+FVector(0,0,5.*Rise);
        };
        const int32 FrontGarage=FVector::DotProduct(Hub(1)-Hub(0),Left)>0. ? 1 : 0;
        const int32 RearGarage=FVector::DotProduct(Hub(3)-Hub(2),Left)>0. ? 3 : 2;
        if(!bRoadSport && Rise>.012)
        {
            for(int32 Leg=0;Leg<3;++Leg)
            {
                if(auto* Foot=Crew.Prop[6+Leg].Get())
                {
                    const FVector Pad=Ground(Leg<2?129.:-134.,Leg==0?59.:Leg==1?-59.:0.);
                    Foot->SetWorldTransform(FTransform(FRotator(90.,0.,0.),Pad,
                        FVector((10.+BodyLift[Car])/15.,1.,1.)));
                    VisibleGt3Props|=1u<<(6+Leg);
                }
            }
        }
        FVector Staged[3];
        int32 N=0, Waiting=0;

        // A tyre may extend slightly past the paint, never past the clear
        // edge strip. Leave the crew on the apron. Check both recorded
        // frames for other cars before borrowing this strip.
        TArray<RacePitHull::FHull,TInlineAllocator<4>> Adjacent;
        bool bClearEdge=!bOccupied;
        for(int32 Other=0;Other<FMath::Min(int32(A.CarCount),Cars);++Other)
        {
            if(Other==Car) continue;
            const auto Near=[&](const SimCarStatus& O)
            {
                return O.run_state!=SIM_RUN_WITHDRAWN && O.t>LaneOuter-1.83 &&
                    FMath::Abs(Geometry->Delta(S,O.s))<7.5;
            };
            if(!Near(A.Status[Other]) && !Near(B.Status[Other])) continue;
            bClearEdge=false;
            // The second car can be pointing 18 degrees into its own
            // box. A 7.5 m rectangular proximity test alone used to move
            // the mechanic by metres even when no part of that car came
            // close. Preserve both recorded frames for the narrow phase.
            const auto AddShell=[&](const FSimFrame& Sample)
            {
                const auto& V=Sample.Status[Other];
                if(V.run_state!=SIM_RUN_WITHDRAWN)
                    Adjacent.Add(ChassisHull(Sample,Sample,Other,0.,Geometry->ToUe(V.s,V.t),Left,0.,false,
                        bRoadSport && Serves(Other) ? &RoadDimensions[Other] : nullptr));
            };
            AddShell(A);
            AddShell(B);
        }
        // Keep the existing outer bound on the apron shoulder. Below we
        // check the moving shell against the full pose, not just the feet.
        // Wheel staging still obeys the conservative paint-line check.
        const double CrewEdge=LaneOuter-.37;
        const double LaneX=FMath::Max(-150.,(CrewEdge-Lateral)*100.+21.);
        const auto Hull=ChassisHull(A,B,Car,Alpha,CentreForCar(*Geometry,T,B.Status[Car],Alpha),
            Left,BodyLift[Car],false,bRoadSport ? &RoadDimensions[Car] : nullptr);
        // Stand off the garage-side fender. Reach the flank from outside;
        // do not make the air-jack operator reach over/into the bonnet.
        const FRoadPitDimensions* Road=bRoadSport ? &RoadDimensions[Car] : nullptr;
        const auto TyreRadius=[&](int32 K){return Road ? Road->Radius[K/2] : 36.;};
        const auto HalfWidth=[&](int32 K){return Road ? Road->HalfWidth[K/2] : 15.8;};
        const auto TreadAxis=[&](int32 K){
            return Road ? FQuat::Slerp(SimCoords::ToUeRotation(A.Wheel[Car*4+K].orientation),
                SimCoords::ToUeRotation(B.Wheel[Car*4+K].orientation),Alpha).GetRightVector() : Left;
        };
        FVector RoadJackAnchor=Center, RoadJackGrip=Center;
        if(Road)
        {
            if(Support.Deploy>0. || Support.Lift>0.)
            {
                // Rails remain in the bay and are visible long before the car arrives.
                // The operator extends both padded lifting beams only when parked.
                FVector Origin=Hull.Origin; Origin.Z=Center.Z;
                const FVector Nominal=Geometry->ToUe(BoxS,BoxT)-Along*((Road->FrontFraction-.5)*Road->Wheelbase);
                Origin=FMath::Lerp(Nominal,Origin,Support.Deploy);
                SetRoadLift(Bay,Origin,Flat(FMath::Lerp(Along,Flat(Hull.Fwd),Support.Deploy)),
                    Flat(FMath::Lerp(Left,Flat(Hull.Side),Support.Deploy)),Support.Deploy,Support.Lift);
                ActiveRoadLift[Bay]=true;
            }
            RoadJackAnchor=Hull.Origin+Flat(Hull.Side)*(Road->Width*.5+24.);
            RoadJackAnchor.Z=Center.Z;
            RoadJackGrip=RoadJackAnchor+Flat(Hull.Side)*38.+FVector(0,0,89.);
        }
        const FVector Coupler=Road ? RoadJackGrip : Ground(226.,101.)+FVector(0,0,58.+BodyLift[Car]);

        for(int32 Role=0;Role<3;++Role)
        {
            auto& Rig=Crew.Rig[Role];
            if(bOccupied && !bReady) { Rig.SetVisible(false);++Blocked;continue; }
            const bool bJack=Role==2, bLane=Role==1;
            const double Side=bLane?-1.:1.;
            const double GateX=bJack?269.:bLane?((Ready==2 || Age>=9.02)?-386.:345.):-113.;
            const FVector Gate=Geometry->ToUe(BoxS+GateX*.01,FMath::Min(BoxT+3.07,Garage-1.50));
            if(bReady || Age>=9.02)
            {
                // Keep all feet and equipment behind the working line,
                // regardless of how the arriving car steers into its box.
                const double GateT=FMath::Min(BoxT+3.07,Garage-1.50);
                const double GuardT=FMath::Max(BoxT+2.45,LaneOuter+1.90);
                if(GateT-.43<GuardT) { Rig.SetVisible(false); ++Blocked; continue; }
                const double GateS=BoxS+GateX*.01;
                double Stand=1.;
                for(int32 Other=0;Other<FMath::Min(int32(A.CarCount),Cars);++Other)
                {
                    const auto& O=A.Status[Other];
                    const auto& Q=B.Status[Other];
                    if(O.run_state==SIM_RUN_WITHDRAWN) continue;
                    if(!FMath::IsFinite(O.s) || !FMath::IsFinite(Q.s) ||
                        !FMath::IsFinite(O.t) || !FMath::IsFinite(Q.t)) continue;
                    const double DS=Geometry->Delta(GateS,O.s)+Alpha*Geometry->Delta(O.s,Q.s);
                    const double DT=FMath::Lerp(O.t,Q.t,Alpha)-GateT;
                    const double Threat=(1.-MixStep(2.20,5.70,FMath::Abs(DS)))*
                        (1.-MixStep(.58,2.55,FMath::Abs(DT)));
                    Stand=FMath::Min(Stand,1.-.24*Threat);
                }
                const double Route=FMath::Min(Staging,Stand);
                // Feet stay planted across the working line. Track the arriving
                // driver with the helmet and transfer weight once, progressively
                // lowering the torso and presenting the tool, never stepping out.
                const auto& NextStatus=B.Status[Car];
                const double CarS=T.s+Alpha*Geometry->Delta(T.s,NextStatus.s);
                const FVector Watching=Geometry->ToUe(CarS,FMath::Lerp(T.t,NextStatus.t,Alpha),1.05);
                const double Brace=Ready==1 ? RaceCrewMotion::ReadyWeight(Geometry->Delta(CarS,BoxS),Role) : 0.;
                const FVector Facing=Flat(-Along*.45-Left);
                auto P=ApronStance(Gate,Facing,Watching,Brace,Role,Frame+Alpha);
                bool Moved=false;
                const double Shell=GuardCrew(P,Hull,Along,Left,[&](const FPose& Q)
                    {return FMath::Min(Lat(Q.Foot[0]),Lat(Q.Foot[1]))>GuardT+.11 && Lat(Q.Pelvis)<Garage-.25;},Moved);
                RecordChassis(Shell,Moved,Car,Role,Age);
                P=GaragePose(P,BoxS,Route,Role,Ready==2);
                if(!MainRoadClear(P,BoxS)) { Rig.SetVisible(false); continue; }
                if(Ready==2 && Route<1. && Route>0.)
                    RecordWithdraw(Hull.PoseGap(P),P,Geometry->ToUe(BoxS,BoxT),Along,Car,Role,Age);
                if(Route<1.) ++GarageMotionSamples;
                const int32 ToolId=bJack?2:4+Role;
                if(auto* Held=Crew.Prop[ToolId].Get())
                {
                    Held->SetWorldLocationAndRotation(P.Hand[1]+P.HandForward[1]*4.,P.HandForward[1].Rotation());
                    VisibleGt3Props|=1u<<ToolId;
                }
                Rig.Pose(P); Rig.SetVisible(true);
                RememberProbe(Car,Role,P);
                ++Waiting; ++ActiveNow; ++LastVisible[Car]; ++ReadyNow;
                const double LineMargin=(GateT-.43-GuardT)*100.;
                MinReadyMargin=FMath::Min(MinReadyMargin,LineMargin);
                if(Ready==1 && T.pit_phase==SIM_PIT_IN_LANE) { ++ApproachNow; ++ApproachSamples; }
                if(Ready==2 || !bReady) { ++ReleaseNow; ++ReleaseSamples; }
                for(const FVector& V:{P.Foot[0],P.Foot[1],P.Head,P.Hand[1]})
                    for(int32 Axis=0;Axis<3;++Axis)
                        PoseHash=HashCombineFast(PoseHash,GetTypeHash(FMath::RoundToInt(V[Axis]*10.)));
                continue;
            }
            const int32 Front=bLane ? 1-FrontGarage : FrontGarage;
            const int32 Rear=bLane ? 5-RearGarage : RearGarage;
            const bool bRear=Age>=4.16;
            const int32 Corner=bRear ? Rear : Front;
            constexpr double RearDelay=3.16;
            const double Job=Age-(bRear ? RearDelay : 0.);
            const bool bTravelRear=Age>3.38 && Age<4.38;
            // Move between the two tyres, not across one of them. The
            // operator has a boot-width reserve on each side of the stance.
            const double RunningY=bLane ? LaneX : 153.;
            constexpr double Split=66.;
            const auto Transfer=[](double Clock){return MixStep(2.44,3.085,Clock);};
            const FVector Out=Side*Flat(Hull.Side);
            const FVector Forward=Flat(Hull.Fwd);
            const auto WheelStand=[&](int32 W,double Delta)
            {
                const FVector Pin=Hub(W);
                FVector Floor=Pin+Forward*Delta+Out*((bLane?147.:149.)-(Pin-Hull.Origin).Dot(Out));
                if(bLane) Floor+=Left*FMath::Max(0.,100.*(CrewEdge-Lat(Floor))+21.);
                Floor.Z=Center.Z;
                return Floor;
            };
            const auto FeetAt=[&](double Now)
            {
                if(bJack)
                {
                    FVector Jack=Road ? RoadJackAnchor+Flat(Hull.Side)*50. : Ground(288.,134.);
                    if(Road) Jack.Z=Center.Z;
                    return Now<1.45 ? Segment(Gate,Jack,.18,1.45,Now) :
                        Segment(Jack,Gate,7.86,8.99,Now);
                }
                const bool Reared=Now>=4.16;
                const double Clock=Now-(Reared ? RearDelay : 0.);
                const double Shift=Split*(1.-2.*Transfer(Clock));
                const FVector FrontWork=WheelStand(Front,Split);
                const FVector FrontDone=WheelStand(Front,-Split);
                const FVector RearWork=WheelStand(Rear,Split);
                const FVector RearDone=WheelStand(Rear,-Split);
                if(Now<2.05)
                {
                    if(!bLane) return Segment(Gate,FrontWork,.18,1.78,Now);
                    const FVector Bend=Ground(347.,RunningY);
                    return Now<1.29 ? Segment(Gate,Bend,.18,1.29,Now) :
                        Segment(Bend,FrontWork,1.29,1.91,Now);
                }
                if(Now>=3.38 && Now<4.39) return Segment(FrontDone,RearWork,3.38,4.39,Now);
                if(Now>=6.54)
                {
                    if(!bLane) return Segment(RearDone,Gate,6.54,8.87,Now);
                    const FVector Bend=Ground(-386.,RunningY);
                    const FVector Stow=Geometry->ToUe(BoxS-3.86,FMath::Min(BoxT+3.07,Garage-1.50));
                    const double StepOut=MixStep(6.42,6.67,Now)*(1.-MixStep(6.71,7.,Now));
                    return Now<7.38 ? Segment(RearDone,Bend,6.54,7.38,Now)+Out*(1.05*StepOut) :
                        Segment(Bend,Stow,7.38,9.02,Now);
                }
                return WheelStand(Reared?Rear:Front,Shift);
            };
            const FVector At=FeetAt(Age), Travel=FeetAt(Age+.045)-FeetAt(Age-.045);
            const double Pace=MixStep(.8,16.,Travel.Size2D());
            const FVector WorkHub=Hub(Corner);
            const FVector AirAnchor=Ground(292.,264.)+FVector(0,0,3.);
            const double HoldLine=bJack ? MixStep(1.72,2.12,Age)*(1.-MixStep(6.72,7.25,Age)) : 0.;
            const FVector Tool=bJack?Coupler:WorkHub+Out*32.;
            // Integrate the piecewise-linear route, not distance to the
            // start, which decreases on the way back and inverts the gait.
            double Distance=0.;
            FVector LastMark=Gate;
            for(double Time:{1.29,1.45,1.78,2.05,2.44,3.085,3.38,4.39,5.60,6.245,6.54,7.38,7.86})
            {
                if(Age<=Time) break;
                const FVector Mark=FeetAt(Time);
                Distance+=FVector::Dist2D(LastMark,Mark);
                LastMark=Mark;
            }
            Distance+=FVector::Dist2D(LastMark,At);
            const FVector CrossAim=bJack ? Flat(Tool-At) : -Out;
            const double StepAcross=MixStep(3.24,3.64,Age)*(1.-MixStep(4.20,4.60,Age));
            const FVector Aim=Flat(FMath::Lerp(FMath::Lerp(CrossAim,Flat(Travel),Pace*.44),
                -Along*.996-Out*.08,StepAcross));
            const double Squat=bJack ?
                FMath::Max(.74*HoldLine,
                    FMath::Max(MixStep(1.05,1.49,Age)*(1.-MixStep(1.76,2.29,Age)),
                               MixStep(6.76,7.02,Age)*(1.-MixStep(7.29,7.57,Age)))) :
                MixStep(bRear?4.13:1.38,bRear?4.62:1.90,Age)*
                    (1.-MixStep(bRear?6.495:3.34,bRear?6.96:3.81,Age));
            const double Press=bJack ? 0. : RaceCrewMotion::GunPulse(Job,false);
            const FVector Up=FVector::UpVector;
            const double Change=Transfer(Job);
            const double ReachSide=1.-2.*Change;
            const FVector WorkDir=Flat(-Forward*ReachSide-.54*Out);
            auto Working=Service(At,bJack?Tool:At+WorkDir*50.,Press,bJack);
            if(!bJack)
            {
                const double Pull=4.*Change*(1.-Change);
                const FVector Crouch=Up*(-11.+18.*Pull);
                const double Window=MixStep(2.7,3.13,Job)*(1.-MixStep(3.42,3.94,Job));
                const FVector Lean=Crouch+WorkDir*(2.4-4.*Pull)+Out*(5.+12.*Pull+10.5*Window);
                Working.Pelvis+=Crouch;
                Working.Chest+=Lean; Working.Head+=Lean+Out*(3.+1.*Pull);
                for(int32 H=0;H<2;++H)
                {
                    const double D=H ? 1. : -1.;
                    Working.Shoulder[H]+=Lean;
                    const double NearSide=120.-(Working.Shoulder[H]-Hull.Origin).Dot(Out);
                    Working.Shoulder[H]+=Out*FMath::Max(0.,NearSide);
                    Working.Hip[H]=Working.Pelvis+Along*Side*9.*D;
                    Working.Foot[H]=At+Along*Side*D*12.+Out*(D*4.)+Up*9.;
                    Working.Knee[H]=Bend(Working.Hip[H],Working.Foot[H],Out*.22+Forward*D*Side,43.,43.);
                }
            }
            auto P=Blend(Walk(At,Aim,Distance,Pace),Working,Squat);
            // Keep the incoming brace when the car stops and the folded
            // stance as work ends. Release and work use the same door mark.
            const double Start=1.-MixStep(SettleTime,SettleTime+.24,Age);
            const double ExitBlend=MixStep(8.68,Gt3WithdrawStart,Age);
            if(Start>0. || ExitBlend>0.)
            {
                const FVector Facing=Flat(-Along*.45-Left);
                const FVector Watching=Center+FVector::UpVector*105.;
                const auto Mark=ApronStance(At,Facing,Watching,Start>0.?1.:0.,Role,Frame+Alpha);
                P=Blend(P,Mark,FMath::Max(Start,ExitBlend));
            }
            const double AxialWant=Road ? 2.*HalfWidth(Corner)+2.25 : 33.85;
            const double TyreStrip=LaneOuter-(bClearEdge ? .60 : 0.);
            const double AxialSpace=bLane ? (Lat(WorkHub)-TyreStrip)*100.-(Road?HalfWidth(Corner)+.9:16.7) : 50.;
            const double Axial=FMath::Min(AxialWant,AxialSpace);
            const bool bCanSwap=Axial>=(Road?2.*HalfWidth(Corner)+.4:32.) && !bJack && (!Road || Support.CanRemove());
            const double T0=bRear?2.05:2.14;
            const double From=T0+.035;
            const double OffEnd=3.12;
            const double OnEnd=3.24;
            const double Pull=MixStep(From,From+.35,Job);
            const double SetAside=Change;
            const double NewLead=1.-Change;
            const double Seat=MixStep(OffEnd,OnEnd,Job);
            const double RestZ=Center.Z+(Road?TyreRadius(Corner):bRear?35.5:34.5);
            const auto KeepGrounded=[&](FVector V,double A){V.Z=FMath::Lerp(WorkHub.Z,RestZ,A);return V;};
            const FVector Off=KeepGrounded(WorkHub+Out*Axial*Pull-Forward*(2.*Split*SetAside),SetAside);
            const FVector On=KeepGrounded(WorkHub+Out*Axial*(1.-Seat)+Forward*(2.*Split*NewLead),NewLead);
            const bool bOff=bCanSwap && Job>=From && Job<OnEnd;
            const int32 GunHand=bJack || bLane==(Change>.5) ? 1 : 0;
            const bool bGun=!bJack && !bOff && !bTravelRear && (Job>=1.72 && Job<3.35);
            const double HandOver=MixStep(2.535,2.919,Job);
            const FVector Handling=FMath::Lerp(Off,On,HandOver);
            if(!bJack)
            {
                // Keep the gun in the working hand through the nut impulse.
                // The other hand braces the tyre. Handover follows a short
                // arc above the tread, leading the upper body through the turn.
                const double Holding=MixStep(From,From+.265,Job)*(1.-MixStep(2.99,3.24,Job));
                const double Reach=MixStep(1.45,1.86,Job)*(1.-MixStep(3.35,3.64,Job));
                const FVector R=FVector::CrossProduct(Up,P.Forward);
                FVector End=WorkHub+Out*(Road?HalfWidth(Corner)+.1:15.9);
                if(Road)
                {
                    // Visit the road wheel bolt circle instead of aiming every
                    // impact at the GT3 centre-lock. Timing follows this service replay.
                    const double Phase=Job<From ? (Job-1.72)/(From-1.72) : (Job-OnEnd)/(.18);
                    const int32 Bolt=FMath::Clamp(FMath::FloorToInt(Phase*5.),0,4);
                    const double Angle=double((Bolt*2)%5)*2.*UE_PI/5.;
                    End+=4.15*(Forward*FMath::Sin(Angle)+Up*FMath::Cos(Angle));
                }
                const FVector Axis=-Out;
                const FVector GunGrip=End-Axis*(23.4+.30*(1.-Press));
                for(int32 H=0;H<2;++H)
                {
                    const double D=H?1.:-1.;
                    const FVector Brace=WorkHub+(Forward*ReachSide*.66+Up*.76)*44.5+Out*34.;
                    const FVector OldHand=Off+(Forward*.75+Up*.66)*44.+Out*(D*3.5+6.);
                    const FVector NewHand=On+(-Forward*.75+Up*.66)*44.+Out*(D*3.5+6.);
                    const double Arc=4.*HandOver*(1.-HandOver);
                    const FVector Regrip=FMath::Lerp(OldHand,NewHand,HandOver)+Up*(12.*Arc)+Out*(9.*Arc);
                    const FVector Rest=P.Shoulder[H]+P.Forward*6.+R*D*4.+Out*7.-Up*46.;
                    FVector Want=FMath::Lerp(Rest,FMath::Lerp(H==GunHand ? GunGrip : Brace,Regrip,Holding),Reach);
                    const double Wide=MixStep(1.23,1.72,Age)*(1.-MixStep(6.58,7.,Age));
                    const double Outside=FMath::Lerp(125.,119.8,H==GunHand?Reach:0.);
                    Want+=Out*(Wide*FMath::Max(0.,Outside-(Want-Hull.Origin).Dot(Out)));
                    // A small protraction at the shoulder closes the socket
                    // without scaling either forearm or the tool in motion.
                    const FVector Arm=Want-P.Shoulder[H];
                    const double Advance=FMath::Clamp(Arm.Size()-53.76,0.,6.8);
                    P.Shoulder[H]+=Arm.GetSafeNormal()*(Advance*Reach);
                    P.Hand[H]=P.Shoulder[H]+(Want-P.Shoulder[H]).GetClampedToMaxSize(53.8);
                    P.Elbow[H]=Bend(P.Shoulder[H],P.Hand[H],-P.Forward*.82+Out*1.52+R*D*.36-Up*.46,27.,27.);
                    const FVector Tip=FMath::Lerp(H==GunHand ? End : WorkHub,Handling,Holding);
                    P.HandForward[H]=FMath::Lerp(P.Hand[H]-P.Elbow[H],Tip-P.Hand[H],Reach).GetSafeNormal();
                }
            }
            if(bJack && Road)
            {
                const double Reach=MixStep(1.18,1.48,Age)*(1.-MixStep(7.53,7.91,Age));
                for(int32 H=0;H<2;++H)
                {
                    const FVector Across=Flat(Hull.Fwd)*(H?5.:-5.);
                    const FVector Relax=P.Shoulder[H]+P.Forward*10.-Up*42.;
                    const FVector Wanted=FMath::Lerp(Relax,RoadJackGrip+Across,Reach);
                    P.Hand[H]=P.Shoulder[H]+(Wanted-P.Shoulder[H]).GetClampedToMaxSize(53.);
                    P.Elbow[H]=Bend(P.Shoulder[H],P.Hand[H],Out+Across*.08-Up*.55,27.,27.);
                    P.HandForward[H]=(RoadJackAnchor-P.Hand[H]).GetSafeNormal();
                }
            }
            else if(bJack)
            {
                // Air lance connects once, supports both jobs and is pulled
                // clear before the operator checks both mechanics and waves.
                const FVector R=FVector::CrossProduct(FVector::UpVector,P.Forward);
                // Keep tension off the coupling, holding its upper span
                // while the nozzle stays fixed. Glance across both front
                // mechanics, then check down the sides before release.
                const FVector Grip=FMath::Lerp(AirAnchor,Coupler,.81);
                const double Connect=MixStep(1.24,1.63,Age)*(1.-MixStep(7.25,7.79,Age));
                const FVector Guide=P.Shoulder[0]+R*4.+Out*8.-Up*39.;
                P.Hand[0]=P.Shoulder[0]+(FMath::Lerp(Guide,Grip,Connect)-P.Shoulder[0]).GetClampedToMaxSize(53.);
                P.Elbow[0]=Bend(P.Shoulder[0],P.Hand[0],Out+Along*.75-Up*.53,27.,27.);
                P.HandForward[0]=HoldLine>.1 ? (AirAnchor-Coupler).GetSafeNormal() : P.Forward;
                const double Wave=MixStep(7.48,7.68,Age)*(1.-MixStep(8.10,8.29,Age));
                const FVector Direction=Flat(Along*.28+Out*1.);
                const FVector LanceSeat=Coupler+Direction*26.;
                const FVector Low=FMath::Lerp(P.Shoulder[1]+P.Forward*8.+Out*7.-Up*45.,LanceSeat,Connect);
                const FVector Raise=P.Shoulder[1]+R*9.+P.Forward*34.+Up*29.;
                P.Hand[1]=P.Shoulder[1]+(FMath::Lerp(Low,Raise,Wave)-P.Shoulder[1]).GetClampedToMaxSize(53.);
                P.HandForward[1]=FMath::Lerp(-Direction,P.Forward,Wave);
                P.Elbow[1]=Bend(P.Shoulder[1],P.Hand[1],R*.58+Out*.79+Along*.76-Up*.57,27.,27.);
            }
            P.HeadForward=FMath::Lerp(P.Forward,(Tool-P.Head).GetSafeNormal(),Squat*.72);
            if(HoldLine>0.)
            {
                const FVector R=FVector::CrossProduct(FVector::UpVector,P.Forward);
                const double Watch=MixStep(2.22,2.68,Age)-2.*MixStep(3.51,4.15,Age)+1.63*MixStep(5.44,5.95,Age);
                P.HeadForward=(P.Forward+R*(Watch*.31*HoldLine)-FVector::UpVector*.28).GetSafeNormal();
            }
            const auto Margin=[&](const FVector& V,double R){return 100.*(Lat(V)-CrewEdge)-R;};
            // At the line, shorten the lateral part of the step instead of
            // briefly dropping the worker between the front and rear jobs.
            for(int32 Leg=0;Leg<2;++Leg)
            {
                const double Under=FMath::Max(0.,.7-Margin(P.Foot[Leg],13.));
                P.Foot[Leg]+=Left*Under;
                P.Knee[Leg]+=Left*(Under*.45);
            }
            // Aim a planted knee between the walk pole and the open
            // crouch pole. The old linearly interpolated solver would flip
            // through the thigh when the two bends crossed.
            if(!bJack)
            {
                const double FacingAngle=FMath::Atan2(Aim.Dot(Forward)*Side,-Aim.Dot(Out));
                for(int32 Leg=0;Leg<2;++Leg)
                {
                    const double D=Leg?1.:-1.;
                    const double Turn=FMath::Lerp(FacingAngle,1.76*D,Squat);
                    const FVector Pole=-Out*FMath::Cos(Turn)+Forward*(Side*FMath::Sin(Turn));
                    const FVector Delta=P.Foot[Leg]-P.Hip[Leg];
                    if(Delta.SizeSquared()>85.88*85.88)
                        P.Foot[Leg]=P.Hip[Leg]+Delta.GetSafeNormal()*85.88;
                    P.Knee[Leg]=Bend(P.Hip[Leg],P.Foot[Leg],Pole,43.,43.);
                }
            }
            // Keep boot/knee volumes out of all four actual wheel envelopes.
            // A tangent plane at the outer sidewall is conservative. We
            // correct the affected joint toward the safe apron, not hide the actor.
            for(int32 Leg=0;Leg<2;++Leg) for(int32 K=0;K<4;++K)
            {
                const FVector W=Hub(K);
                const double Direction=K==FrontGarage || K==RearGarage ? 1. : -1.;
                const auto Clear=[&](FVector& Joint,double Radius)
                {
                    const FVector Offset=Joint-W;
                    const double Radial=FMath::Sqrt(FMath::Square(FVector::DotProduct(Offset,Along))+FMath::Square(Offset.Z));
                    const double AxleDist=Direction*FVector::DotProduct(Offset,Left);
                    // Correct only nearby joints, never pull a joint from
                    // the opposite side of the car through the chassis.
                    if(Radial>(Road?Road->Radius[K/2]:36.)+Radius || AxleDist<-(Road?HalfWidth(K)+1.2:17.) || AxleDist>HalfWidth(K)+Radius) return;
                    const double Want=HalfWidth(K)+Radius+.7;
                    const FVector Nudge=Left*Direction*(Want-AxleDist);
                    if(Margin(Joint+Nudge,Radius)>=0.) Joint+=Nudge;
                    else Joint+=Along*(FVector::DotProduct(Offset,Along)>=0.?1.:-1.)*
                        FMath::Max(0.,(Road?Road->Radius[K/2]:36.)+Radius+.7-FMath::Abs(FVector::DotProduct(Offset,Along)));
                };
                Clear(P.Knee[Leg],9.);
                Clear(P.Foot[Leg],12.);
            }
            if(!bJack && bOff)
            {
                // Roll the spare through the path between the pad and hub.
                // Offset a knee or boot longitudinally away from the rim,
                // with the same stand-off as the stationary-tyre test.
                for(const FVector* V:{&Off,&On}) for(int32 Leg=0;Leg<2;++Leg)
                    for(FVector* Joint:{&P.Foot[Leg],&P.Knee[Leg]})
                    {
                        const FVector D=*Joint-*V;
                        const double ZDiff=D.Z, XDiff=FVector::DotProduct(D,Along);
                        const double Radius=Joint==&P.Foot[Leg]?12.:9.;
                        const double Tread=Road?Road->Radius[Corner/2]:36.;
                        if(FMath::Abs(FVector::DotProduct(D,Left))>=HalfWidth(Corner)+Radius || FMath::Abs(ZDiff)>=Tread+Radius) continue;
                        const double Need=FMath::Sqrt(FMath::Max(0.,FMath::Square(Tread+Radius)-ZDiff*ZDiff));
                        if(FMath::Abs(XDiff)<Need)
                            *Joint+=Along*(XDiff<0. ? -1. : 1.)*(Need+.4-FMath::Abs(XDiff));
                    }
            }
            // A shift away from a carried wheel can push a joint back into
            // the hub envelope (or the spare). Solve their union along the
            // working line after the initial pose, without edging the crew
            // into live traffic. Both candidate shifts are monotonic.
            const auto ClearCombinedTread=[&](FVector& Joint,double JointRadius)
            {
                TArray<FVector2D,TInlineAllocator<6>> Forbidden;
                const auto Add=[&](const FVector& Wheel,int32 K)
                {
                    const FVector Delta=Joint-Wheel;
                    const double Width=HalfWidth(K)+JointRadius+.65;
                    const double Radius=(Road?Road->Radius[K/2]:36.)+JointRadius+.65;
                    if(FMath::Abs(Delta.Dot(Left))>=Width || FMath::Abs(Delta.Z)>=Radius) return;
                    const double Half=FMath::Sqrt(FMath::Square(Radius)-FMath::Square(Delta.Z));
                    const double CenterShift=-Delta.Dot(Along);
                    Forbidden.Add(FVector2D(CenterShift-Half,CenterShift+Half));
                };
                for(int32 K=0;K<4;++K) Add(Hub(K),K);
                if(bOff) { Add(Off,Corner); Add(On,Corner); }
                double Back=0., Forward=0.;
                for(int32 Pass=0;Pass<Forbidden.Num();++Pass)
                {
                    for(const FVector2D& Band:Forbidden)
                    {
                        if(Back>Band.X && Back<Band.Y) Back=Band.X-.02;
                        if(Forward>Band.X && Forward<Band.Y) Forward=Band.Y+.02;
                    }
                }
                Joint+=Along*(FMath::Abs(Back)<FMath::Abs(Forward) ? Back : Forward);
            };
            for(int32 Leg=0;Leg<2;++Leg)
            {
                ClearCombinedTread(P.Knee[Leg],9.);
                ClearCombinedTread(P.Foot[Leg],12.);
            }
            const auto TrafficGap=[&](const FPose& Q)
            {
                double Space=1000.;
                if(bLane)
                    for(const auto& OtherHull:Adjacent)
                        Space=FMath::Min(Space,OtherHull.PoseGap(Q));
                return Space;
            };
            constexpr double TrafficBuffer=6.;
            if(!bClearEdge && bLane)
            {
                // Load the inboard foot by the missing clearance only;
                // never snap to a different side of the parked car.
                const double Need=FMath::Clamp(TrafficBuffer-TrafficGap(P),0.,37.);
                if(Need>0.) P=RacePitHull::Translate(P,Left*Need);
            }
            bool Moved=false;
            const double Shell=GuardCrew(P,Hull,Along,Left,[&](const FPose& Q)
            {
                if(TrafficGap(Q)<TrafficBuffer) return false;
                if(FMath::Min3(Margin(Q.Pelvis,19.),Margin(Q.Foot[0],13.),Margin(Q.Foot[1],13.))<0. ||
                    Lat(Q.Pelvis)>Garage-.21) return false;
                for(int32 K=0;K<4;++K)
                {
                    const FWheelEnvelope W={Hub(K),TreadAxis(K),TyreRadius(K),HalfWidth(K)};
                    for(int32 J=0;J<2;++J)
                        if(W.Clearance(Q.Knee[J])<9.3 || W.Clearance(Q.Foot[J])<12.3) return false;
                }
                if(bOff) for(const FVector* V:{&Off,&On})
                {
                    const FWheelEnvelope W={*V,Left,TyreRadius(Corner),HalfWidth(Corner)};
                    for(int32 J=0;J<2;++J)
                        if(W.Clearance(Q.Knee[J])<9.3 || W.Clearance(Q.Foot[J])<12.3) return false;
                }
                for(int32 K=0;K<N;++K)
                    if(FVector::DistSquared2D(Q.Pelvis,Staged[K])<FMath::Square(47.)) return false;
                return true;
            },Moved);
            RecordChassis(Shell,Moved,Car,Role,Age);
            const double Gap=FMath::Min3(Margin(P.Pelvis,19.),Margin(P.Foot[0],13.),Margin(P.Foot[1],13.));
            const auto TyreGap=[&](const FVector& Point,const FVector& W,double Half,double R,double Joint,FVector Axis)
            {
                return FWheelEnvelope{W,Axis,R,Half}.Clearance(Point)-Joint;
            };
            double LegGap=1000.;
            for(int32 Leg=0;Leg<2;++Leg)
            {
                for(int32 K=0;K<4;++K)
                {
                    // The same bound covers all five GT3 tyre packs.
                    LegGap=FMath::Min3(LegGap,TyreGap(P.Foot[Leg],Hub(K),HalfWidth(K),TyreRadius(K),12.,TreadAxis(K)),TyreGap(P.Knee[Leg],Hub(K),HalfWidth(K),TyreRadius(K),9.,TreadAxis(K)));
                }
                if(bOff) for(const FVector* V:{&Off,&On})
                    LegGap=FMath::Min3(LegGap,TyreGap(P.Foot[Leg],*V,HalfWidth(Corner),TyreRadius(Corner),12.,Left),TyreGap(P.Knee[Leg],*V,HalfWidth(Corner),TyreRadius(Corner),9.,Left));
            }
            Gt3WheelRoom[Car]=bLane ? AxialSpace : Gt3WheelRoom[Car];
            bool bFits=Gap>=0. && Lat(P.Pelvis)<Garage-.21 && TrafficGap(P)>=0.
                && (!Road || (Shell>=-.001 && LegGap>=-.001));
            for(int32 K=0;K<N;++K)
            {
                const double D=FVector::Dist2D(Staged[K],P.Pelvis);
                MinWorkerGap=FMath::Min(MinWorkerGap,D);
                if(D<36.) {bFits=false;break;}
            }
            if(!bFits || !MainRoadClear(P,BoxS)) { Rig.SetVisible(false); ++Blocked; continue; }
            LowestLaneGap=FMath::Min(LowestLaneGap,Gap);
            Gt3LegGap[Car]=FMath::Min(Gt3LegGap[Car],LegGap);
            Staged[N++]=P.Pelvis;
            Rig.Pose(P); Rig.SetVisible(true);
            RememberProbe(Car,Role,P);
            const auto Prop=[&](int32 K,const FVector& Point,const FRotator& Q,const FVector& Scale)
            {
                if(auto* Part=Crew.Prop[K].Get())
                {
                    Part->SetWorldTransform(FTransform(Q,Point,Scale));
                    VisibleGt3Props|=1u<<K;
                }
            };
            if(bJack && Road)
            {
                // One linked lift, operated with the handheld switch. Keep
                // the switch in the hand also while the operator withdraws.
                Prop(2,P.Hand[1]+P.HandForward[1]*4.,P.HandForward[1].Rotation(),FVector::OneVector);
                if(Support.Lift>0.) ++JackSamples;
            }
            else if(bJack)
            {
                const double Connect=MixStep(1.28,LiftBegin,Age)*(1.-MixStep(DropDone,7.84,Age));
                const FVector Nozzle=FMath::Lerp(P.Hand[1]+P.Forward*4.,Coupler,Connect);
                const FVector Delta=Nozzle-AirAnchor;
                Prop(2,Nozzle,(-Along).Rotation(),FVector::OneVector);
                Prop(3,AirAnchor,Delta.Rotation(),FVector(Delta.Size()/81.,1.,1.));
                ++JackSamples;
            }
            if(!bJack && !bOff)
            {
                const FVector AimGun=P.HandForward[GunHand].IsNearlyZero() ?
                    (P.Hand[GunHand]-P.Elbow[GunHand]).GetSafeNormal() : P.HandForward[GunHand].GetSafeNormal();
                Prop(4+Role,P.Hand[GunHand]+AimGun*(bGun?0.:4.),AimGun.Rotation(),FVector(23.4/17.1,1.,1.));
            }
            if(bCanSwap)
            {
                const double TyreR=Road?TyreRadius(Corner):(bRear?35.5:34.5);
                const double TyreW=Road?2.*HalfWidth(Corner):(bRear?31.:30.);
                const FVector Scale=Road ? FVector::OneVector : FVector(TyreW/26.,TyreR/33.9,TyreR/33.9);
                if(Road && Job>=T0-.05 && Job<3.35)
                    for(int32 K:{9+Role,11+Role})
                    {
                        const uint32 Key=uint32(1+2*Car+Corner/2);
                        if(Crew.RoadWheelKey[K-9]!=Key)
                            if(auto* Part=Crew.Prop[K].Get())
                            {
                                ConfigureRoadWheel(Part,*Road,Corner/2);
                                Crew.RoadWheelKey[K-9]=Key;
                            }
                    }
                const auto WheelRot=[&](double Carry,double Angle)
                {
                    if(!Road) return Out.Rotation()+FRotator(0,0,Angle);
                    FVector Ax=TreadAxis(Corner);
                    if(Ax.Dot(Out)<0.) Ax=-Ax;
                    Ax=FMath::Lerp(Ax,Out,Carry).GetSafeNormal();
                    return (FQuat(Ax,FMath::DegreesToRadians(Angle))*FQuat::FindBetweenNormals(FVector::ForwardVector,Ax)).Rotator();
                };
                if(Job>=From && Job<3.35)
                    Prop(9+Role,Off,WheelRot(Pull,195.*SetAside),Scale);
                if(Job>=T0-.05 && Job<OnEnd)
                    Prop(11+Role,On,WheelRot(1.-Seat,125.*(1.-NewLead)),Scale);
                if(bOff)
                {
                    WheelOffByCar[Car]|=1u<<Corner;
                    ++TireSamples;
                }
            }
            else if(bLane && Job>=From && Job<OnEnd) ++NoLaneRoom;
            ++ActiveNow; ++LastVisible[Car];
            for(const FVector& V:{P.Foot[0],P.Foot[1],P.Chest,P.Hand[0],P.Hand[1]})
                for(int32 K=0;K<3;++K) PoseHash=HashCombineFast(PoseHash,GetTypeHash(FMath::RoundToInt(V[K]*10.)));
        }
        // Reconcile before either camera branch (or early-out), including
        // hidden, blocked and released shots and arbitrary replay seeks.
        for(int32 J=0;J<16;++J)
            if(auto* P=Crew.Prop[J].Get();P)
            {
                const bool bVisible=(VisibleGt3Props&(1u<<J))!=0;
                if(P->IsVisible()!=bVisible) P->SetVisibility(bVisible);
            }
        Controller.SetVisible(bControllerVisible);
        if(!N && !Waiting) continue;
        PeakCrew=FMath::Max(PeakCrew,ActiveNow);
        if(bReady || Age>=8.78)
        {
            FrameWide();
            bCamera[Car]=Staging>.75 && FMath::Abs(Geometry->Delta(BoxS,T.s))<12.;
            if(bReady) continue;
        }
        else
        {
            // A high service cut sees both sides, rather than hiding the
            // lane mechanic through the car from the old garage angle.
            Eye[Car]=Geometry->ToUe(S+(Age<3.6?5.62:-5.62),Lateral-4.30,5.45);
            Target[Car]=Geometry->ToUe(S+(Age<3.6?.72:-.78),Lateral,.69);
            bWideCamera[Car]=true;
            bCamera[Car]=true;
        }
        const int32 Phase=Age<1.97?0:Age<3.38?1:Age<4.43?2:Age<7.01?3:4;
        StageMask|=1u<<Phase;
        CarsSeen|=1u<<Car;
        ++Samples;
        LastAge=Age;
        if(FirstShown==INDEX_NONE) { FirstShown=Frame; FirstCar=Car; FirstBay=Bay; }
    }
    if(bRoadSport)
        for(int32 Bay=0;Bay<BoxCount;++Bay)
            if(!ActiveRoadLift[Bay] && RoadLifts[Bay].bActive)
            {
                const double S=BoxFirst+Bay*BoxSpacing;
                const FVector Center=Geometry->ToUe(S,BoxT);
                const FVector Forward=Flat(Geometry->ToUe(S+1.,BoxT)-Geometry->ToUe(S-1.,BoxT)), Left=Flat(Geometry->ToUe(S,BoxT+1.)-Center);
                const auto& Road=RoadDimensions[RaceLineup::CarOfBox(Bay)];
                SetRoadLift(Bay,Center-Forward*((Road.FrontFraction-.5)*Road.Wheelbase),Forward,Left,0.,0.);
            }
    for(int32 I=0;I<Slot.Num();++I)
    {
        if(Used[I]) continue;
        if(Slot[I].Car!=INDEX_NONE)
        {
            for(auto& Rig:Slot[I].Rig) Rig.SetVisible(false);
            for(auto& Prop:Slot[I].Prop) if(Prop.IsValid()) Prop->SetVisibility(false);
        }
        Slot[I].Car=INDEX_NONE;
    }
}

