#include "PitCrewPlayback.h"
#include "PitCrewStage.h"
#include "SimAppOptions.h"

using namespace PitCrewStage;

// AX-26: one team per occupied bay, evaluated from recording time rather
// than delta time. Seeking back during a change reattaches the old wheels.
void FPitCrewPlayback::FormulaService(FSlot& Crew,int32 Car,int32 Bay,int32 Ready,double Age,
    bool bOccupied,const FSimFrame& A,const FSimFrame& B,double Alpha,double Staging)
{
    const auto& Status=A.Status[Car];
    const bool bWorking=Ready==0 && !bOccupied;
    if(bOccupied && Ready==0)
    {
        ++Blocked;
        for(auto& Rig:Crew.Rig) Rig.SetVisible(false);
        for(auto& Prop:Crew.Prop) if(Prop.IsValid()) Prop->SetVisibility(false);
        return;
    }
    // Only changed visibility should invalidate render state. A full F1 crew
    // has 160 articulated components before tools; hide/show of already
    // visible parts every frame forces unnecessary scene-proxy recreation.
    uint32 VisibleRigs=0, VisibleProps=0;
    const double BoxS=BoxFirst+Bay*BoxSpacing;
    // The parked axle is not necessarily on the painted stopping mark.
    // Step back to the fixed departure marks while still inside the bay,
    // once the last socket is off. Do not snap the crew on the release tick.
    const double Handoff=bWorking ? MixStep(2.39,2.90,Age) : Ready==2 ? 1. : 0.;
    const double MarkDelta=Geometry->Delta(BoxS,Status.s);
    // When the tyres are nearly stopped, settle onto the actual parked
    // coordinate, including the final few cm of lateral offset.
    const double NearMark=Ready==1 ? 1.-MixStep(.26,1.62,FMath::Abs(MarkDelta)) : 0.;
    const double S=BoxS+(bWorking ? MarkDelta*(1.-Handoff) : NearMark*FMath::Clamp(MarkDelta,-.26,.26));
    const double T=FMath::Lerp(BoxT,double(Status.t),bWorking ? 1.-Handoff : NearMark);
    const FVector Up=FVector::UpVector;
    const FVector Centre=Geometry->ToUe(S,T);
    const FVector Fwd=Flat(Geometry->ToUe(S+1.,T)-Centre);
    const FVector Left=Flat(Geometry->ToUe(S,T+1.)-Centre);
    const FVector Origin=Centre+13.6*Fwd; // CG to axle midpoint
    bool bClearEdge=true;
    for(int32 O=0;O<FMath::Min(int32(A.CarCount),Cars) && bClearEdge;++O)
    {
        if(O==Car) continue;
        const auto Near=[&](const SimCarStatus& N)
        {
            return N.run_state!=SIM_RUN_WITHDRAWN && N.t>LaneOuter-1.82 &&
                FMath::Abs(Geometry->Delta(S,N.s))<8.5;
        };
        bClearEdge=!Near(A.Status[O]) && !Near(B.Status[O]);
    }
    const double LaneRoom=100.*(T-LaneOuter)+(bClearEdge ? 31.*(1.-Handoff):0.);
    const auto LaneClear=[&](FVector Pos){return LaneRoom+(Pos-Centre).Dot(Left);};
    // The lane-side rear old tyre is already away when the final gun
    // checks finish. That handler doesn't wait at the axle for the green:
    // start clearing while the car is still stationary and keep the
    // withdrawal clock continuous across the actual release frame.
    constexpr double RearOldDone=2.43, WalkHomeSeconds=4.80;
    const auto EarlyRearOld=[&](int32 Role)
    {
        return Role==6 && (bWorking || Ready==2) && Age>=RearOldDone;
    };
    const auto RoleRoute=[&](int32 Role)
    {
        if(!EarlyRearOld(Role)) return Staging;
        // Clear the rear wing early, then merge back into the original
        // spacing before the shared garage aisle. This monotone ease
        // reduces walking speed without a stop, snap or backward motion.
        const double Lead=(FormulaWorkEnd-RearOldDone)*(1.-MixStep(3.28,4.37,Age));
        return 1.-FMath::Clamp((Age-FormulaWorkEnd+Lead)/WalkHomeSeconds,0.,1.);
    };
    // Settle the departing handler onto the nominal bay path before
    // beginning the walk; switching the car phase cannot move that anchor.
    const double Separation=MixStep(1.91,2.40,Age)*(1.-MixStep(2.48,3.20,Age));
    const auto PreparedOffset=[&](int32 Role)
    {
        if((Role!=2 && Role!=6) || (!bWorking && Ready!=2)) return FVector::ZeroVector;
        const FVector Nominal=Role==6 && bWorking ? (Geometry->ToUe(BoxS,BoxT)-Centre)*
            MixStep(2.12,RearOldDone,Age) : FVector::ZeroVector;
        // Two short steps in opposite directions create a handoff lane
        // without putting the rear handler across the sculpted sidepod.
        return Nominal+Fwd*((Role==2 ? 14. : -20.)*Separation);
    };
    const auto SetProp=[&](int32 J,FVector Pos,FVector Dir,FVector Scale=FVector::OneVector,double Roll=0.)
    {
        if(auto* P=Crew.Prop[J].Get())
        {
            const int32 Role=J<8 ? J : J<12 ? 2*(J-8) : 8+(J&1);
            Pos+=PreparedOffset(Role);
            const double PropRoute=RoleRoute(Role);
            if((!bWorking || EarlyRearOld(Role)) && PropRoute<1.)
            {
                const FVector Ground(Pos.X,Pos.Y,Centre.Z);
                const FPose Mark=Walk(Ground,Dir,0.,0.);
                const FPose Carried=GaragePose(Mark,BoxS,PropRoute,Role,Ready==2 || EarlyRearOld(Role));
                Pos+=Carried.Pelvis-Mark.Pelvis;
            }
            const FQuat Facing=J<8 ? FQuat(Dir,Roll)*FRotationMatrix::MakeFromYZ(Dir,Up).ToQuat()
                                     : FRotationMatrix::MakeFromX(Dir).ToQuat();
            P->SetWorldTransform(FTransform(Facing,Pos,Scale));
            VisibleProps|=1u<<J;
        }
    };
    // Safe extra space on the garage side is always available during
    // staging. The occupancy interlock above still forbids work at this bay.
    const double Route=Staging;
    const auto DepartureHull=ChassisHull(A,B,Car,Alpha,
        CentreForCar(*Geometry,Status,B.Status[Car],Alpha),Left,0.,true);
    FVector Staged[10];
    int32 StagedRole[10];
    FVector CarryCorrection[10];
    for(FVector& Offset:CarryCorrection) Offset=FVector::ZeroVector;
    int32 Shown=0;
    const auto AuditFormulaWithdraw=[&](const RacePitHull::FHull& H,const FPose& P,int32 Role)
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
    {
        P=RacePitHull::Translate(P,PreparedOffset(J));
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
        const double WorkerRoute=RoleRoute(J);
        const bool bLeaving=Ready==2 || EarlyRearOld(J);
        if(!bWorking || bLeaving)
        {
            P=GaragePose(P,BoxS,WorkerRoute,J,bLeaving);
            if(WorkerRoute<1.)
            {
                ++GarageMotionSamples;
                const double Unspread=Ready==1 ? 1.-MixStep(.90,1.,Route) : 0.;
                // The garage entrance can fan out arriving crews. During
                // withdrawal each runner gets a fixed route; a passing
                // teammate must never repel an actor back along this track.
                for(int32 Pass=0;Pass<2 && Unspread>.001;++Pass)
                    for(int32 Other=0;Other<Shown;++Other)
                    {
                        FVector Gap=P.Pelvis-Staged[Other]; Gap.Z=0.;
                        const double Dist=Gap.Size();
                        if(Dist<46. && Unspread>.001)
                        {
                            if(Dist<.001) Gap=Fwd;
                            auto Q=RacePitHull::Translate(P,Gap.GetSafeNormal()*((46.-Dist)*Unspread));
                            const double Along=(Q.Pelvis-Centre).Dot(Fwd);
                            const double Far=(Q.Pelvis-Centre).Dot(Left);
                            if((Far<(Garage-BoxT-.25)*100. || FMath::Abs(Along)<410.) &&
                                LaneClear(Q.Pelvis)>28.)
                                P=Q;
                        }
                    }
            }
        }
        if(J==6 && (bWorking || Ready==2))
        {
            // The lane-side rear worker's inner boot would otherwise pass
            // underneath the floor. Turn that boot onto a narrow, staggered
            // rail while leaving the pelvis/outer boot inside the apron.
            const double Rail=MixStep(1.90,2.25,Age)*(1.-MixStep(2.82,3.30,Age));
            if(Rail>.001)
            {
                const double Stripe=100.*(T-LaneOuter)+(P.Foot[1]-Centre).Dot(Left);
                const double Step=FMath::Clamp(26.*Rail,0.,FMath::Max(0.,Stripe-12.));
                P.Foot[1]-=Left*Step;
                const double HeelWindow=MixStep(2.12,2.35,Age)*(1.-MixStep(2.48,2.76,Age));
                const double Heel=FMath::Clamp(27.-(P.Foot[1]-P.Foot[0]).Dot(Fwd),0.,12.)*HeelWindow;
                P.Foot[1]+=Fwd*(2.*Heel/3.);
                P.Foot[0]-=Fwd*(Heel/3.);
                // Settle body weight into the longer stride. Moving only
                // the ankle here would lengthen the shin or slide a boot.
                double Settle=0.;
                for(int32 Leg=0;Leg<2;++Leg)
                {
                    const FVector D=P.Hip[Leg]-P.Foot[Leg];
                    const double Height=FMath::Sqrt(FMath::Max(0.,FMath::Square(85.8)-D.X*D.X-D.Y*D.Y));
                    Settle=FMath::Max(Settle,D.Z-Height);
                }
                P.Pelvis.Z-=Settle; P.Chest.Z-=Settle; P.Head.Z-=Settle;
                for (int32 Leg=0;Leg<2;++Leg)
                {
                    P.Hip[Leg].Z-=Settle;
                    P.Shoulder[Leg].Z-=Settle; P.Elbow[Leg].Z-=Settle; P.Hand[Leg].Z-=Settle;
                    // A worker turns along the apron before backing past
                    // the sill. Preserve the planted boot, but don't retain
                    // the service kneel that projects a knee toward the car.
                    const double Turn=MixStep(2.04,2.26,Age)*(1.-MixStep(2.45,2.70,Age));
                    const FVector Old=(P.Knee[Leg]-P.Hip[Leg]).GetSafeNormal();
                    const FVector RailKnee=(-Fwd-.45*Left).GetSafeNormal();
                    const FVector KneeDir=FMath::Lerp(Old,RailKnee,Turn);
                    P.Knee[Leg]=Bend(P.Hip[Leg],P.Foot[Leg],KneeDir,43.,43.);
                }
            }
        }
        if(bLeaving && WorkerRoute<1. && WorkerRoute>0.)
        {
            // The anchored route keeps the worker outside the nominal car.
            // A small continuous allowance handles yaw of the departing wing;
            // avoid the discrete pose search/repulsion used during active work.
            const FVector Before=P.Pelvis;
            const double Travel=1.-WorkerRoute;
            // Narrow the arm swing until the wing has passed. The worker
            // turns with their tool rather than swinging it across the car.
            const double Tuck=MixStep(0.,.025,Travel)*(1.-MixStep(.12,.26,Travel));
            TuckArms(Tuck);
            const double Gap=DepartureHull.PoseGap(P);
            const double Need=FMath::Clamp(1.65-Gap,0.,37.);
            const FVector Local=DepartureHull.Local(P.Pelvis);
            const double Lean=FMath::Clamp(Local.Y/48.,-1.,1.);
            const double LaneMargin=FMath::Min3(LaneClear(P.Pelvis)-17.,
                LaneClear(P.Foot[0])-9.,LaneClear(P.Foot[1])-9.);
            const double Across=Need*Lean;
            const double ClearAcross=FMath::Max(Across,-FMath::Max(0.,LaneMargin));
            const double AlongEnd=(J<4 || J==8) ? 1. : -1.;
            const FVector Shift=Left*ClearAcross+Fwd*(AlongEnd*(Need-FMath::Abs(ClearAcross)));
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
            CarryCorrection[J]=P.Pelvis-Before;
            AuditFormulaWithdraw(DepartureHull,P,J);
        }
        if((J==2 || J==6) && bWorking && !bLeaving && Separation>.001)
        {
            TuckArms(.70*Separation);
            const auto RaisedHull=ChassisHull(A,B,Car,Alpha,CentreForCar(*Geometry,Status,B.Status[Car],Alpha),
                Left,BodyLift[Car],true);
            AuditFormulaWithdraw(RaisedHull,P,J);
        }
        if(!MainRoadClear(P,BoxS)) return;
        const double Margin=FMath::Min3(LaneClear(P.Pelvis)-17.,LaneClear(P.Foot[0])-9.,LaneClear(P.Foot[1])-9.);
        if (Margin<0.) { ++NoLaneRoom; return; }
        for(int32 K=0;K<Shown;++K)
        {
            const double PairGap=FVector::Dist2D(Staged[K],P.Pelvis);
            MinWorkerGap=FMath::Min(MinWorkerGap,PairGap);
            const bool bPairLeaving=Ready==2 ||
                (EarlyRearOld(6) && (J==6 || StagedRole[K]==6)) ||
                (bWorking && Separation>.001 &&
                    (J==2 || J==6 || StagedRole[K]==2 || StagedRole[K]==6));
            if(bPairLeaving && PairGap<MinWithdrawalWorkerGap)
            {
                MinWithdrawalWorkerGap=PairGap; WorstSpacingCar=Car;
                WorstSpacingRoles[0]=StagedRole[K]; WorstSpacingRoles[1]=J; WorstSpacingAge=Age;
            }
        }
        StagedRole[Shown]=J;
        Staged[Shown++]=P.Pelvis;
        LowestLaneGap=FMath::Min(LowestLaneGap,Margin);
        if (!bWorking)
        {
            ++ReadyNow;
            MinReadyMargin=FMath::Min(MinReadyMargin,Margin);
            if (Ready==1) { ++ApproachNow; ++ApproachSamples; }
            if (Ready==2) { ++ReleaseNow; ++ReleaseSamples; }
        }
        auto& Rig=Crew.Rig[J];
        Rig.Pose(P);
        VisibleRigs|=1u<<J;
        RememberProbe(Car,J,P);
        for (int32 K=0;K<3;++K)
            PoseHash=HashCombineFast(PoseHash,GetTypeHash(FMath::RoundToInt(P.Hand[1][K]*10.)));
    };
    const double Lift=bWorking ? MixStep(.12,.45,Age)*(1.-MixStep(2.15,2.45,Age)) : 0.;
    BodyLift[Car]=BodyTravelCm*Lift;
    const double HubLift=HubLiftCm(Car);
    const auto Hull=Ready==2 ? RacePitHull::FHull{Origin,Fwd,Left,Up,true,1.} :
        ChassisHull(A,B,Car,Alpha,CentreForCar(*Geometry,Status,B.Status[Car],Alpha),
            Left,BodyLift[Car],true);
    const double Approach=Ready==1 ? 1.-MixStep(1.,18.,Geometry->Delta(Status.s,BoxS)) : 0.;
    // The shaft remains connected while the front operator swivels aside;
    // contact is dropped at the end of the tyre work, not at the green light.
    const double ApproachNose=Ready==1 ? Approach : bWorking ? 1. : 0.;
    struct FCornerService
    {
        FVector Hub, Mark, Out, Axis, Tyre[2];
        double Width, Radius;
        bool bOff, bShow[2];
    };
    FCornerService Corners[4];
    TArray<FWheelEnvelope,TInlineAllocator<12>> Obstacles;
    const double Leave=MixStep(.45,.82,Age);
    const double OldSweep=MixStep(.76,1.25,Age);
    const double NewSweep=1.-MixStep(1.12,1.62,Age);
    const double Arrive=1.-MixStep(1.57,1.93,Age);
    for (int32 Corner=0;Corner<4;++Corner)
    {
        const bool bFront=Corner<2;
        const int32 Index=Car*4+Corner;
        const bool bLane=(Corner&1)!=0;
        auto& W=Corners[Corner];
        W.Out=bLane ? -Left : Left;
        W.Axis=bFront ? Fwd : -Fwd;
        W.Width=bFront ? 28. : 37.5;
        W.Radius=bFront ? 35.25 : 35.5;
        const double Track=bFront ? 81. : 76.25;
        W.Mark=Origin+W.Axis*170.;
        const FVector AtMark=W.Mark+W.Out*Track+Up*W.Radius;
        const FVector Physical=FMath::Lerp(SimCoords::ToUeLocation(A.Wheel[Index].position),
            SimCoords::ToUeLocation(B.Wheel[Index].position),Alpha)+Up*HubLift;
        W.Hub=bWorking ? Physical : FMath::Lerp(AtMark,Physical,NearMark);
        W.bOff=bWorking && Age>=.45 && Age<1.93;
        if (W.bOff) { WheelOffByCar[Car]|=uint8(1u<<Corner); ++TireSamples; }
        else Obstacles.Add({W.Hub,W.Out,W.Radius,.5*W.Width});
        // Clear the axle before rolling along the car. The old wheel and its
        // replacement occupy opposite ends of this short corridor. Keep the
        // new tyre clear of the live lane, even at the wider rear corners.
        const double PullOut=bLane ? FMath::Clamp(LaneClear(W.Hub)-.5*W.Width-3.,26.,W.Width+5.) : W.Width+12.;
        for(int32 Role=0;Role<2;++Role)
        {
            const bool bNew=Role!=0;
            const double D=bNew ? 1. : -1.;
            const double Sweep=bNew ? NewSweep : OldSweep;
            const double Pull=bNew ? Arrive : Leave;
            const double StagingOffset=bLane ? FMath::Min(110.,LaneRoom-.5*W.Width-5.) : 149.;
            const FVector Parked=W.Mark+W.Axis*(D*77.)+W.Out*StagingOffset+Up*W.Radius;
            W.Tyre[Role]=bWorking ? FMath::Lerp(W.Hub+W.Out*(PullOut*Pull),Parked,Sweep) : Parked;
            // Once fitted, the spare is no longer rendered as a separate
            // prop. Its positional channel now leads the incoming operator
            // back to the end of the work strip, before starting the walk.
            if(bWorking && bNew && Age>2.38)
                W.Tyre[Role]=FMath::Lerp(W.Hub,Parked,MixStep(2.38,2.90,Age));
            // Only a genuinely staged spare (or the removed wheel) is
            // rendered outside a working phase. Both sides stage behind paint.
            W.bShow[Role]=bWorking ? (bNew ? Age<1.93 : Age>=.45) : bNew!=(Ready==2);
            if(W.bShow[Role])
            {
                const double Roll=(W.Tyre[Role]-Parked).Dot(FVector::CrossProduct(W.Out,Up))/W.Radius;
                SetProp(2*Corner+Role,W.Tyre[Role],W.Out,FVector::OneVector,Roll);
                Obstacles.Add({W.Tyre[Role],W.Out,W.Radius,.5*W.Width});
            }
        }
    }

    const auto BodyGap=[&](const FPose& P)
    {
        double Gap=1000.;
        for(const auto& O:Obstacles)
        {
            if(FVector::DistSquared2D(P.Pelvis,O.Center)>FMath::Square(160.)) continue;
            Gap=FMath::Min(Gap,O.BodyClearance(P));
        }
        return Gap;
    };
    const auto RoomFor=[&](const FPose& P,double Margin)
    {
        if(FMath::Min3(LaneClear(P.Pelvis)-17.,LaneClear(P.Foot[0])-9.,LaneClear(P.Foot[1])-9.)<0.) return false;
        if(Ready!=2)
            for(int32 I=0;I<Shown;++I)
                if(FVector::DistSquared2D(P.Pelvis,Staged[I])<FMath::Square(Margin)) return false;
        return BodyGap(P)>=.35;
    };
    const auto SettleCrowd=[&](FPose& P)
    {
        if(Ready==2) return;
        bool bNear=false;
        for(int32 I=0;I<Shown;++I) bNear|=FVector::DistSquared2D(P.Pelvis,Staged[I])<FMath::Square(38.);
        if(!bNear) return;
        const FPose Old=P;
        const FVector Local=Hull.Local(P.Pelvis);
        const FVector Across=Left*(Local.Y<0.?-1.:1.);
        const FVector End=Fwd*(Local.X<0.?-1.:1.);
        for(double Dist:{4.,8.,13.,20.,28.,39.,50.,65.,83.,109.,147.,190.})
            for(FVector Way:{End,Across,(End+Across).GetSafeNormal(),-End,(Across-End).GetSafeNormal()})
            {
                const FPose Q=RacePitHull::Translate(Old,Dist*Way);
                if(RoomFor(Q,38.) && Hull.PoseGap(Q)>=.26) { P=Q; return; }
            }
    };
    for (int32 Corner=0;Corner<4;++Corner)
    {
        const bool bLane=(Corner&1)!=0;
        const auto& W=Corners[Corner];
        for(int32 Role=0;Role<2;++Role)
        {
            const bool bNew=Role!=0;
            const FVector Away=W.Axis*(bNew ? 1. : -1.);
            const bool bGun=bWorking && !W.bOff && Age<2.38 && bNew==(Age>=1.93);
            const FVector Tyre=W.Tyre[Role];
            const FVector GunTip=W.Hub+W.Out*(.5*W.Width+.5);
            // Follow the old wheel away, and let the replacement mechanic
            // settle from guiding the tyre to holding the wheel gun. Keep
            // both spine and feet travelling continuously across the hand-off.
            const double Tool=bNew ? (bWorking ? MixStep(1.72,2.11,Age)*(1.-MixStep(2.38,2.91,Age)) : 0.) :
                (bWorking ? 1.-MixStep(.30,.65,Age) : Ready==2 ? 0. : 1.);
            const FVector Focus=FMath::Lerp(Tyre+Up*W.Radius,GunTip,Tool);
            const FVector Anchor=bNew && Age>2.38 ? Tyre : FMath::Lerp(Tyre,W.Hub,Tool);
            // Stand past the tread circle instead of astride it. Kneel in
            // the wheel's plane (toe/heel clear of the sidewall), and put the
            // wrists on the near upper tread; only gloves may touch rubber.
            // Outside the endplate/diffuser: treat the marked departure
            // stance separately from the crouch used for lifting the tyre.
            const int GunHand=FVector::CrossProduct(Up,-Away).Dot(W.Out)>0. ? 1 : 0;
            const auto TakePose=[&](double Retreat)
            {
                const double Brace=.35+(bNew?.305:.635)*(bWorking?1.:Approach);
                const double Work=bNew?MixStep(.13,.69,Age):MixStep(0.,.26,Age);
                const double Set=bWorking ? FMath::Lerp(Brace,1.,Work)*
                    (1.-MixStep(bNew?2.39:1.92,2.90,Age)) : Ready==1 ? Brace : 0.;
                const double Press=bGun ? RaceCrewMotion::GunPulse(Age,true) : 0.;
                const double LiftOff=Ready==2 ? 1. : bWorking ? MixStep(bNew?2.39:2.00,bNew?2.90:2.40,Age) : 0.;
                const double Stage=bLane ? FMath::Min(15.,LaneClear(Anchor)-26.) : 16.;
                const double Across=(Anchor-Centre).Dot(W.Out);
                const double Pad=FMath::Max(21.,(bNew && Corner<2 ? 157. : 141.)-Across);
                const double Depth=bLane ? FMath::Min(Pad,LaneClear(Anchor)-25.) : Pad;
                const double Outward=FMath::Lerp(Depth,Stage,LiftOff);
                const double Operate=bNew ? (bWorking ? MixStep(1.69,1.94,Age)*(1.-MixStep(2.37,2.57,Age)) : 0.) :
                    bWorking ? 1.-MixStep(.365,.57,Age) : Ready==1 ? 1. : 0.;
                const double OffsetAtNut=FMath::Clamp(64.-(Depth-48.)*.27,60.,65.);
                const double ForeAft=FMath::Lerp(FMath::Lerp(69.,OffsetAtNut,Operate),72.,LiftOff);
                FVector Feet=Anchor+Away*(ForeAft+Retreat)+W.Out*Outward;
                Feet.Z=Centre.Z;
                FPose P=Service(Feet,Focus,Press,false);
                // Reach the hub from a low split squat, not a drop onto
                // laterally folded knees. Raise the hips while keeping the
                // upper-body reach and both soles on the apron.
                const FVector Down=Up*(-3.5*Operate);
                const FVector HipRise=Up*(7.5+2.5*(1.-Operate));
                const FVector Lean=Down+P.Forward*FMath::Lerp(-4.,1.5,Operate);
                P.Pelvis+=Down+HipRise;
                P.Chest+=Lean;
                P.Head+=Lean;
                // Use the same body/boot frame for foot placement and knee
                // flexion. The wheel's axle stays a tool target, not a joint
                // axis: it can point almost backwards relative to the boot.
                const FVector R=FVector::CrossProduct(Up,P.Forward);
                for(int32 H=0;H<2;++H)
                {
                    const double Side=H ? 1. : -1.;
                    P.Hip[H]+=Down+HipRise;
                    P.Shoulder[H]+=Lean;
                    const double Lead=H==GunHand ? 1. : -1.;
                    P.Foot[H]=Feet+R*Side*(bLane?14.:16.)+
                        P.Forward*(Lead*(Lead>0.?16.:21.)-6.)+Up*9.;
                    P.Knee[H]=Bend(P.Hip[H],P.Foot[H],P.Forward+R*(Side*.105),43.,43.);
                }
                FPose Stance=Walk(Feet,Focus-Feet,0.,0.);
                for(int32 H=0;H<2;++H)
                {
                    Stance.Foot[H]+=W.Out*4.;
                    Stance.Knee[H]=Bend(Stance.Hip[H],Stance.Foot[H],Stance.Forward,43.,43.);
                }
                P=Blend(Stance,P,Set);
                for(int32 H=0;H<2;++H)
                {
                    const FVector Boot=P.Forward+R*((H?1.:-1.)*.105);
                    P.Knee[H]=Bend(P.Hip[H],P.Foot[H],Boot,43.,43.);
                }
                const double Hold=bNew ? (W.bShow[Role] ? 1.-MixStep(1.62,1.93,Age) : 0.) :
                    bWorking ? MixStep(.24,.43,Age)*(1.-MixStep(1.84,2.35,Age)) : 0.;
                const double AimTool=bNew ? (bWorking ? MixStep(1.69,1.93,Age)*(1.-MixStep(2.38,2.58,Age)) : 0.) :
                    Ready==1 ? .62+.38*Approach : bWorking ? 1.-MixStep(.41,.65,Age) : 0.;
                for(int32 H=0;H<2;++H)
                {
                    const double Side=H ? 1. : -1.;
                    // Opposed hands over the tread, or a bracing hand at
                    // the rim while the socket is operating. Land at the
                    // wrist, not inside the wheel.
                    const FVector Tread=(Away*.60+Up*.80).GetSafeNormal();
                    const double Palm=.31*W.Width;
                    const FVector Reach=Tyre+Tread*(W.Radius+10.3)+W.Out*((H==GunHand?1.:-1.)*Palm);
                    const FVector Axis=(-W.Out*.95-Away*.32).GetSafeNormal();
                    const FVector GunGrip=GunTip-Axis*(20.1+.68*(1.-Press));
                    const FVector BraceGrip=W.Hub+Tread*(W.Radius+9.7)+W.Out*(.5*W.Width);
                    const FVector Rest=P.Shoulder[H]+P.Forward*7.5+R*Side*4.8+W.Out*4.2-Up*44.;
                    const FVector Handling=FMath::Lerp(Rest,Reach,Hold);
                    // Draw the gun hand around the sidewall, never through it.
                    const double ClearRim=H==GunHand ? 4.*AimTool*(1.-AimTool) : 0.;
                    const FVector Want=FMath::Lerp(Handling,H==GunHand ? GunGrip : BraceGrip,AimTool)+
                        W.Out*(12.*ClearRim)+Up*(7.*ClearRim);
                    P.Hand[H]=P.Shoulder[H]+(Want-P.Shoulder[H]).GetClampedToMaxSize(53.75);
                    const FVector ArmBend=(R*Side*.51-P.Forward*1.22+W.Out*.37-Up*.37).GetSafeNormal();
                    P.Elbow[H]=Bend(P.Shoulder[H],P.Hand[H],ArmBend,27.,27.);
                    const FVector Glove=(P.Hand[H]-P.Elbow[H]).GetSafeNormal();
                    P.HandForward[H]=FMath::Lerp(FMath::Lerp(Glove,-Tread,Hold),
                        H==GunHand?(GunTip-P.Hand[H]).GetSafeNormal():-Tread,AimTool).GetSafeNormal();
                }
                if(Ready==1)
                {
                    const FVector Watch=CentreForCar(*Geometry,Status,B.Status[Car],Alpha)+Up*68.;
                    const FVector Look=Flat(Watch-P.Head);
                    P.HeadForward=(P.Forward*.55+Look*.45-Up*(bNew?.14:.045)).GetSafeNormal();
                }
                else P.HeadForward=FMath::Lerp(P.Forward,(Focus-P.Head).GetSafeNormal(),
                    .28+.72*Set).GetSafeNormal();
                return P;
            };
            FPose P=TakePose(0.);
            double Gap=BodyGap(P);
            // Rare extreme wheel positions (turn-in on the paint) get a
            // small retreat along the working line, not a hidden mechanic.
            for(double Step:{6.,12.,18.,24.})
            {
                if(Gap>=.5) break;
                auto Q=TakePose(Step);
                const double QGap=BodyGap(Q);
                if(QGap>Gap) { P=Q; Gap=QGap; }
            }
            bool Moved=false;
            GuardCrew(P,Hull,Fwd,Left,[&](const FPose& Q){return RoomFor(Q,35.);},Moved);
            SettleCrowd(P);
            RecordChassis(Hull.PoseGap(P),Moved,Car,2*Corner+Role,Age);
            Gap=BodyGap(P);
            WheelBodyGap=FMath::Min(WheelBodyGap,Gap);
            if(Gap<0.) ++WheelBodyClips;
            if(bGun || (Ready==1 && !bNew && Route>=1.))
            {
                const FVector Aim=P.HandForward[GunHand].IsNearlyZero() ?
                    (GunTip-P.Hand[GunHand]).GetSafeNormal() : P.HandForward[GunHand].GetSafeNormal();
                SetProp(8+Corner,P.Hand[GunHand]+Aim*3.,Aim);
            }
            Show(Corner*2+Role,P);
        }
    }
    // Separate nose and tail jacks; withdraw laterally before the car
    // can leave. No GT air-jack coupler above the open nose.
    for(int32 J=0;J<2;++J)
    {
        const FVector Axis=J ? -Fwd : Fwd;
        const double Tip=J ? 211. : 276.;
        // The front jack waits under the nose mark. The rear jack can
        // enter only after the tail has passed.
        const double Attend=(J ? (bWorking ? MixStep(0.,.46,Age) : 0.) : ApproachNose)*
            (1.-MixStep(2.20,2.87,Age));
        const double SideStep=1.-Attend;
        const FVector Pad=Origin+Axis*(Tip+SideStep*48.)+Left*(SideStep*165.)+Up*1.;
        const double Swivel=J==0 && bWorking ?
            MixStep(.80,1.65,Age)*(1.-MixStep(2.20,2.87,Age)) : 0.;
        const FVector Handle=(Axis*(1.-.21*Swivel)+Left*(.51*Swivel)).GetSafeNormal();
        const FVector Pivot=Pad+Handle*37.+Up*7.;
        const FVector Grip=Pivot+Handle*(43.+9.*Lift)+Up*(72.-31.*Lift);
        const FVector Feet=Pad+Handle*112.-Up;
        const double Brace=Ready==1 ? .23+.38*Approach : .61;
        const double Press=bWorking ? FMath::Lerp(Brace,1.,MixStep(.04,.32,Age))*
            (1.-MixStep(2.34,2.9,Age)) : Ready==1 ? Brace : 0.;
        auto P=Blend(Walk(Feet,Grip-Feet,0.,0.),Service(Feet,Grip,0.,true),Press);
        const FVector Across=FVector::CrossProduct(Up,Handle);
        const double Hold=bWorking ? 1.-MixStep(2.46,2.90,Age) : Ready==1 ? 1. : 0.;
        for(int32 H=0;H<2;++H)
        {
            const double Side=H?1.:-1.;
            const FVector Contact=Grip-Across*(Side*11.8);
            const FVector Reach=(Contact-P.Shoulder[H]).GetSafeNormal();
            const FVector GripTarget=FMath::Lerp(P.Hand[H],Contact-Reach*7.,Hold);
            P.Hand[H]=P.Shoulder[H]+(GripTarget-P.Shoulder[H]).GetClampedToMaxSize(53.8);
            P.Elbow[H]=Bend(P.Shoulder[H],P.Hand[H],Handle*.73-Across*Side-Up*.52,27.,27.);
            P.HandForward[H]=FMath::Lerp((P.Hand[H]-P.Elbow[H]).GetSafeNormal(),Reach,Hold);
        }
        P.HeadForward=bWorking ? (Pivot-P.Head).GetSafeNormal() : Flat(-Fwd-Left*.58);
        bool Moved=false;
        GuardCrew(P,Hull,Fwd,Left,[&](const FPose& Q){return RoomFor(Q,35.);},Moved);
        SettleCrowd(P);
        RecordChassis(Hull.PoseGap(P),Moved,Car,8+J,Age);
        const double Gap=BodyGap(P);
        WheelBodyGap=FMath::Min(WheelBodyGap,Gap);
        if(Gap<0.) ++WheelBodyClips;
        Show(8+J,P);
        SetProp(12+J,Pad,Handle,FVector(1.,1.,1.+Lift*.5));
        SetProp(14+J,Pivot,Grip-Pivot,FVector((Grip-Pivot).Size()/81.,2.2,2.2));
        if (Lift>0.) ++JackSamples;
    }
    if(Ready==2 || EarlyRearOld(6))
        for(int32 J=0;J<16;++J)
            if(auto* Tool=Crew.Prop[J].Get();Tool && (VisibleProps&(1u<<J)))
            {
                const int32 Role=J<8 ? J : J<12 ? 2*(J-8) : 8+(J&1);
                Tool->SetWorldLocation(Tool->GetComponentLocation()+CarryCorrection[Role]);
            }
    // Reconcile the final state for this exact recorded frame. This also
    // clears props after a seek and leaves no previous-frame dependencies.
    for(int32 J=0;J<16;++J)
        if(auto* Tool=Crew.Prop[J].Get()) Tool->SetVisibility((VisibleProps&(1u<<J))!=0);
    for(int32 J=0;J<10;++J)
        Crew.Rig[J].SetVisible((VisibleRigs&(1u<<J))!=0);
    ActiveNow+=Shown;
    LastVisible[Car]=Shown;
    PeakCrew=FMath::Max(PeakCrew,ActiveNow);
    if (bWorking)
    {
        ++Samples;
        LastAge=Age;
        StageMask|=1u<<(Age<.45 ? 0 : Age<1.19 ? 1 : Age<1.61 ? 2 : Age<2.45 ? 3 : 4);
        CarsSeen|=1u<<Car;
        if (FirstShown==INDEX_NONE) { FirstShown=int64(A.SimTick); FirstCar=Car; FirstBay=Bay; }
    }
    Eye[Car]=Geometry->ToUe(BoxS-5.4,BoxT+5.85,4.45);
    Target[Car]=Geometry->ToUe(BoxS+.3,BoxT+.26,.65);
    bCamera[Car]=bWorking || (Staging>.75 && FMath::Abs(Geometry->Delta(BoxS,Status.s))<12.);
    bWideCamera[Car]=true;
}
