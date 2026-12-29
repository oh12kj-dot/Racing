// What the pit crews are made of, which car they serve, and their report.
#include "PitCrewPlayback.h"
#include "PitCrewStage.h"
#include "SimAppOptions.h"
#include "Camera/PlayerCameraManager.h"
#include "GameFramework/PlayerController.h"

using namespace PitCrewStage;

void FPitCrewPlayback::FFormulaSignal::SetCue(uint8 Value)
{
    if(Cue==Value) return;
    Cue=Value;
    if(auto* Lamp=Red.Get()) Lamp->SetVisibility(Cue==1);
    if(auto* Lamp=Green.Get()) Lamp->SetVisibility(Cue==2);
}

bool FPitCrewPlayback::Build(UWorld* World,const FTrackGeometry& Track,const FString& PitJson,bool bFormula,bool bFormulaPitStops,bool bRoad,const FString& AssetsRoot)
{
    bRoadSport=bRoad;
    RoadDimensions.Reset();
    RoadLifts.Reset();
    if(bRoadSport)
    {
        RoadDimensions.SetNum(Cars);
        RoadLifts.SetNum(Cars);
        FRoadPitDimensions Family[RoadSportRoster::FamilyCount];
        for(int32 Id=0;Id<RoadSportRoster::FamilyCount;++Id)
        {
            const FString File=FPaths::Combine(AssetsRoot,TEXT("vehicles"),
                FString(RoadSportRoster::SpecNames[Id])+TEXT(".spec.json"));
            if(!ReadRoadPitDimensions(File,Family[Id])) return false;
        }
        for(int32 C=0;C<Cars;++C)
        {
            // A box without a car keeps its lift: any family's measures will do.
            const int32 Id=C<RaceLineup::Num() && Serves(C) ? RoadSportRoster::FamilyBySlot(C) : 0;
            if(!RoadSportRoster::IsFamily(Id)) return false;
            RoadDimensions[C]=Family[Id];
        }
    }
    bSingleSeater=bFormula && bFormulaPitStops;
    bFixedProbe=FSimAppOptions::Get().bFixedPitProbe;
    if(!World || FSimAppOptions::Get().bNoPitCrew) return false;
    TSharedPtr<FJsonObject> Json;
    if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(PitJson),Json) || !Json) return false;
    double Count=0.,Lane=0.,Half=0.;
    if(!Json->TryGetNumberField(TEXT("box_first_s"),BoxFirst) ||
       !Json->TryGetNumberField(TEXT("box_spacing_m"),BoxSpacing) ||
       !Json->TryGetNumberField(TEXT("box_count"),Count) ||
       !Json->TryGetNumberField(TEXT("box_t"),BoxT) ||
       !Json->TryGetNumberField(TEXT("lane_t"),Lane) ||
       !Json->TryGetNumberField(TEXT("lane_half_width"),Half) ||
       !Json->TryGetNumberField(TEXT("bay_half_width"),BayHalf) ||
       !Json->TryGetNumberField(TEXT("garage_front_t"),Garage)) return false;
    const double Values[]={BoxFirst,BoxSpacing,Count,BoxT,Lane,Half,BayHalf,Garage};
    for(double A:Values) if(!FMath::IsFinite(A)) return false;
    if(BoxSpacing<8. || Half<1. || BayHalf<1. || Count<1. || Count>Cars || Garage<BoxT+3. ||
       BoxT<Lane+Half+.8) return false;
    LaneOuter=Lane+Half;
    BoxCount=int32(Count);
    Geometry=&Track;
    FActorSpawnParameters Params;
    if(bPeople) Params.Name=TEXT("AoyamaAnimatedPitCrew");
    Owner=World->SpawnActor<AActor>(AActor::StaticClass(),FTransform::Identity,Params);
    if(auto* Actor=Owner.Get())
    {
        auto* Parent=NewObject<USceneComponent>(Actor,TEXT("PitCrewRoot"));
        Actor->SetRootComponent(Parent);
        Parent->RegisterComponent();
        if(auto* Mat=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster")))
        {
            if(bFormula)
            {
                for(int32 Bay=0;Bay<BoxCount;++Bay)
                {
                    if(!Serves(RaceLineup::CarOfBox(Bay))) continue;
                    auto& Signal=FormulaSignals[Bay];
                    const double S=BoxFirst+Bay*BoxSpacing+3.20;
                    const FVector Centre=Track.ToUe(S,BoxT);
                    const FVector Along=Flat(Track.ToUe(S+1.,BoxT)-Track.ToUe(S-1.,BoxT));
                    const FVector Left=Flat(Track.ToUe(S,BoxT+1.)-Centre);
                    const FVector Head=Track.ToUe(S,BoxT,2.09);
                    const auto Fixture=[&](int32 Type,const FVector& At,const FVector& Dir,bool bVisible)
                    {
                        auto* Piece=BuildProp(Actor,Mat,Type);
                        Piece->SetWorldLocationAndRotation(At,Dir.Rotation());
                        Piece->SetVisibility(bVisible);
                        return Piece;
                    };
                    Signal.Support=Fixture(16,Track.ToUe(S,BoxT+3.12),-Left,true);
                    Signal.Housing=Fixture(10,Head,-Along,true);
                    Signal.Red=Fixture(11,Head+FVector(0,0,8.),-Along,false);
                    Signal.Green=Fixture(12,Head-FVector(0,0,8.),-Along,false);
                }
            }
            if(bRoadSport)
                for(int32 Bay=0;Bay<BoxCount;++Bay)
                {
                    if(!Serves(RaceLineup::CarOfBox(Bay))) continue;
                    for(int32 Side=0;Side<2;++Side)
                    {
                        RoadLifts[Bay].Rails[Side]=BuildProp(Actor,Mat,18);
                        RoadLifts[Bay].Decks[Side]=BuildProp(Actor,Mat,19);
                        RoadLifts[Bay].Rails[Side]->SetVisibility(true);
                        RoadLifts[Bay].Decks[Side]->SetVisibility(true);
                    }
                    const double S=BoxFirst+Bay*BoxSpacing;
                    const FVector Fwd=Flat(Track.ToUe(S+1.,BoxT)-Track.ToUe(S-1.,BoxT));
                    const FVector Center=Track.ToUe(S,BoxT);
                    const FVector Left=Flat(Track.ToUe(S,BoxT+1.)-Center);
                    const auto& Road=RoadDimensions[RaceLineup::CarOfBox(Bay)];
                    const FVector Origin=Center-Fwd*((Road.FrontFraction-.5)*Road.Wheelbase);
                    SetRoadLift(Bay,Origin,Fwd,Left,0.,0.);
                }
            if(!bPeople) return true;
            const auto Person=[&](double S,double T,double Offset,int32 Team,double Phase)
            {
                const FVector C=Track.ToUe(S,T,0.);
                const FVector Tangent=(Track.ToUe(S+1.,T)-Track.ToUe(S-1.,T)).GetSafeNormal2D();
                const FVector Face=(Track.ToUe(S,T+(T>0.?-2.:2.))-C).GetSafeNormal2D();
                RacePitCrew::FRig Rig;
                Rig.Build(Actor,Parent,Mat,Team,0);
                FPose Idle=Walk(C+Tangent*Offset,Face,0.,0.);
                const FVector R=FVector::CrossProduct(FVector::UpVector,Face);
                Idle.Hand[0]+=Face*Phase+FVector(0,0,Phase*.76);
                Idle.Elbow[0]=Bend(Idle.Shoulder[0],Idle.Hand[0],-Face-R*.45,27.,27.);
                Rig.Pose(Idle);
                Rig.SetVisible(true);
            };
            for(int32 Bay:{1,7,13,19})
            {
                const double S=FMath::Fmod(BoxFirst+BoxSpacing*Bay,Track.Length);
                Person(S,FMath::Max(Garage-.86,Track.At(S).WidthLeft+3.20),0.,Bay%5+1,29.);
            }
            for(double S:{3190.,3450.})
                if(S<Track.Length-120.) Person(S,-(Track.At(S).WidthRight+16.70),95.,6,16.);
        }
        return true;
    }
    return false;
}

void FPitCrewPlayback::BuildCrew(FSlot& Crew,int32 Bay,bool bWhole)
{
    auto* Actor=Owner.Get();
    auto* Mat=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster"));
    if(!Actor || !Mat) return;
    // Formula: two handlers per corner, two jack operators. The GT3 three-person choreography is never time-compressed.
    const int32 People=bSingleSeater ? 10 : 4;
    while(Crew.BuiltPeople<People)
    {
        const int32 R=Crew.BuiltPeople++;
        Crew.Rig[R].Build(Actor,Actor->GetRootComponent(),Mat,Bay%6,bSingleSeater ? (R>=8 ? 2 : R%2) : R==3 ? 2 : R);
        if(!bWhole) return;
    }
    if(bSingleSeater)
        for(int32 J=0;J<16;++J)
            Crew.Prop[J]=J<8 ? FFormulaGrid::CreatePitWheel(Actor,J<4) : BuildProp(Actor,Mat,J<12 ? 4 : J<14 ? 9 : 17);
    else
    {
        for(int32 K=13;K<16;++K) Crew.Prop[K]=BuildProp(Actor,Mat,K);
        for(int32 Type=2;Type<13;++Type)
            if(!bRoadSport || (Type!=3 && (Type<6 || Type>8)))
                Crew.Prop[Type]=BuildProp(Actor,Mat,bRoadSport && Type==2 ? 20 : Type<9 ? Type : Type<11 ? 0 : 1);
    }
    Crew.bBuilt=true;
}

bool FPitCrewPlayback::InPicture(double BoxS) const
{
    const auto* Actor=Owner.Get();
    const auto* Player=Actor ? Actor->GetWorld()->GetFirstPlayerController() : nullptr;
    const auto* View=Player ? Player->PlayerCameraManager.Get() : nullptr;
    if(!View) return true;
    const FVector To=Geometry->ToUe(BoxS,BoxT)-View->GetCameraLocation();
    const double Distance=To.Size();
    if(Distance<1500.) return true;
    // 8 m to each side for the people around the car, and 6 degrees for the camera's turn until the next pose.
    const double Half=FMath::DegreesToRadians(.5*View->GetFOVAngle());
    const double Off=FMath::Acos(FMath::Clamp(To.Dot(View->GetCameraRotation().Vector())/Distance,-1.,1.));
    // Beyond 45 m (at 90 degrees; a long lens reaches further) a person is under 2% of the picture's width.
    return Off<Half*1.15+FMath::Atan(800./Distance)+FMath::DegreesToRadians(6.) && Distance*FMath::Tan(Half)<4500.;
}

int32 FPitCrewPlayback::ParkedBay(const FSimFrame& Frame,int32 Car) const
{
    if(!Geometry || Car<0 || Car>=int32(Frame.CarCount) || Car>=Cars) return INDEX_NONE;
    const SimCarStatus& S=Frame.Status[Car];
    if(S.run_state!=SIM_RUN_RUNNING || S.pit_phase!=SIM_PIT_STATIONARY ||
       !FMath::IsFinite(S.speed_mps) || FMath::Abs(S.speed_mps)>.24 ||
       !FMath::IsFinite(S.s) || !FMath::IsFinite(S.t) ||
       FMath::Abs(S.t-BoxT)>FMath::Min(BayHalf,.86) || S.t<LaneOuter+1.10) return INDEX_NONE;
    const double Along=Geometry->Delta(BoxFirst,S.s);
    const double Box=Along/BoxSpacing;
    const int32 Bay=FMath::RoundToInt(Box);
    return Bay>=0 && Bay<BoxCount && FMath::Abs(Along-Bay*BoxSpacing)<3.5 ? Bay : INDEX_NONE;
}

void FPitCrewPlayback::Scan(const FSimRecording& Recording,int64 Through)
{
    const int64 Last=FMath::Min(Through,Recording.NumPublished()-1);
    for(;Scanned<Last;)
    {
        const auto& F=Recording.Get(++Scanned);
        for(int32 Car=0;Car<FMath::Min(int32(F.CarCount),Cars);++Car)
        {
            if(!Serves(Car)) continue;
            const int32 Bay=ParkedBay(F,Car);
            auto& V=Stops[Car];
            if(V.Num() && V.Last().End==MAX_int64)
            {
                if(Bay==V.Last().Bay) continue;
                V.Last().End=Scanned;
            }
            if(Bay!=INDEX_NONE) V.Add({Scanned,MAX_int64,Bay});
        }
    }
}

bool FPitCrewPlayback::FindService(const FSimRecording& Recording,int32 Ordinal,int64& At,int32& Car)
{
    if(!Owner.IsValid()) return false;
    const int64 Last=Recording.NumPublished()-1;
    Scan(Recording,Last);
    struct FCandidate { int64 Start; int32 Driver; int32 Bay; };
    TArray<FCandidate> List;
    for(int32 C=0;C<Cars;++C)
        for(const FStop& W:Stops[C])
            if(FMath::Min(W.End,Last+1)-W.Start>=FMath::CeilToInt64((bSingleSeater ? 2.75 : Gt3ParkedWorkEnd)*SimFrameHz))
                List.Add({W.Start,C,W.Bay});
    List.Sort([](const FCandidate& A,const FCandidate& B){return A.Start<B.Start;});
    bool Used[Cars]={};
    for(const auto& K:List)
    {
        if(Used[K.Bay]) continue;
        Used[K.Bay]=true;
        if(Ordinal-->0) continue;
        At=K.Start; Car=K.Driver; ProbeCar=Car;
        const auto& P=Recording.Get(At).Status[Car];
        ProbeEye=Geometry->ToUe(P.s-5.5,P.t+4.4,3.65);
        ProbeTarget=Geometry->ToUe(P.s+.20,P.t+.70,.87);
        if(bFixedProbe)
        {
            const double BoxS=BoxFirst+K.Bay*BoxSpacing;
            ProbeEye=Geometry->ToUe(BoxS+7.6,BoxT-10.80,7.1);
            ProbeTarget=Geometry->ToUe(BoxS-.32,BoxT+3.05,1.05);
        }
        return true;
    }
    // The stops of the other class count on after these.
    if(!Partner || !Partner->FindService(Recording,Ordinal,At,Car)) return false;
    ProbeCar=INDEX_NONE;
    return true;
}

bool FPitCrewPlayback::Camera(int32 Car,FVector& At,FVector& Look,bool bProbe) const
{
    if(Partner && (bProbe ? ProbeCar==INDEX_NONE : !Serves(Car))) return Partner->Camera(Car,At,Look,bProbe);
    if(bProbe && ProbeCar!=INDEX_NONE)
    {
        if(!bFixedProbe && bWideCamera[ProbeCar])
        {
            At=Eye[ProbeCar]; Look=Target[ProbeCar];
        }
        else
        {
            At=ProbeEye; Look=ProbeTarget;
        }
        return true;
    }
    if(Car<0 || Car>=Cars || !bCamera[Car]) return false;
    At=Eye[Car]; Look=Target[Car];
    return true;
}

void FPitCrewPlayback::WriteReport(const FString& Path) const
{
    int32 StopsFound=0, ServiceCars=0;
    for(int32 I=0;I<Cars;++I)
    {
        if(CarsSeen&(1u<<I)) ++ServiceCars;
        for(const auto& W:Stops[I]) if(FMath::Min(W.End,Scanned+1)-W.Start>SettleTime*SimFrameHz) ++StopsFound;
    }
    const int32 Pick=ProbeCar>=0 && ProbeCar<Cars ? ProbeCar : 0;
    FString Report=FString::Printf(TEXT(
        "observed_stops=%d\nservice_cars=%d\nsamples=%d\npeak_crew=%d\nactive_crew=%d\n"
        "selected_wide_camera=%d\nstage_mask=%u\nfirst_shown_frame=%lld\nfirst_car=%d\nfirst_bay=%d\n"
        "min_lane_margin_cm=%.3f\nmin_worker_separation_cm=%.3f\n"
        "lane_side_no_room=%d\nblocked_poses=%d\nmoving_rejected=%d\nlast_service_age=%.4f\npose_hash=%u\n"
        "ready_workers=%d\napproach_workers=%d\nrelease_workers=%d\n"
        "approach_samples=%d\nrelease_samples=%d\nmin_ready_margin_cm=%.3f\n"
        "jack_samples=%d\ntire_samples=%d\nselected_body_lift_cm=%.3f\nselected_hub_lift_cm=%.3f\nselected_workers=%d\nselected_off_mask=%u\ngt3_selected_leg_gap_cm=%.3f\ngt3_selected_axial_room_cm=%.3f\nmin_wheel_body_clearance_cm=%.3f\nwheel_body_clip_samples=%d\n"
        "min_chassis_clearance_cm=%.3f\nchassis_clip_samples=%d\nchassis_adjusted_samples=%d\n"
        "worst_chassis_car=%d\nworst_chassis_role=%d\nworst_chassis_age=%.3f\n"
        "min_main_track_worker_clearance_cm=%.3f\nmain_track_rejected_workers=%d\ngarage_walk_poses=%d\n"),
        StopsFound,ServiceCars,Samples,PeakCrew,ActiveNow,
        int32(ProbeCar>=0 && ProbeCar<Cars && bWideCamera[ProbeCar]),StageMask,FirstShown,FirstCar+1,FirstBay+1,
        LowestLaneGap,MinWorkerGap,NoLaneRoom,Blocked,MovingRejected,LastAge,PoseHash,ReadyNow,ApproachNow,ReleaseNow,ApproachSamples,ReleaseSamples,MinReadyMargin,JackSamples,TireSamples,BodyLiftCm(ProbeCar),HubLiftCm(ProbeCar),
        ProbeCar>=0 && ProbeCar<Cars ? LastVisible[ProbeCar] : 0,
        ProbeCar>=0 && ProbeCar<Cars ? uint32(WheelOffByCar[ProbeCar]) : 0u,Gt3LegGap[Pick],Gt3WheelRoom[Pick],WheelBodyGap,WheelBodyClips,ChassisGap,ChassisClips,ChassisAdjusted,WorstChassisCar+1,WorstChassisRole,WorstChassisAge,
        MinMainRoadGap,MainRoadRejected,GarageMotionSamples);
    Report+=FString::Printf(TEXT("peak_crews_at_once=%d\ncar_frames_without_crew=%d\n"),PeakCrews,WithoutCrew);
    Report+=FString::Printf(TEXT("withdrawal_pose_samples=%d\nmin_withdrawal_body_clearance_cm=%.3f\nwithdrawal_body_clips=%d\n"),
        WithdrawSamples,MinWithdrawGap,WithdrawClips);
    Report+=FString::Printf(TEXT("selected_probe_tick=%.6f\nselected_box=%d\nwithdrawal_min_bay_margin_cm=%.3f\nwithdrawal_outside_bay=%d\n"),
        SelectedProbeTick,SelectedBox,MinWithdrawBayMargin,WithdrawOutsideBay);
    Report+=FString::Printf(TEXT("withdrawal_worst_parts_foot_leg_trunk_arm_cm=%.3f,%.3f,%.3f,%.3f\n"),
        WorstWithdrawPart[0],WorstWithdrawPart[1],WorstWithdrawPart[2],WorstWithdrawPart[3]);
    Report+=FString::Printf(TEXT("withdrawal_worst_car=%d\nwithdrawal_worst_role=%d\nwithdrawal_worst_age=%.6f\n"),
        WorstWithdrawCar,WorstWithdrawRole,WorstWithdrawAge);
    Report+=FString::Printf(TEXT("withdrawal_worst_spacing_car=%d\nwithdrawal_worst_spacing_roles=%d,%d\nwithdrawal_worst_spacing_age=%.6f\n"),
        WorstSpacingCar,WorstSpacingRoles[0],WorstSpacingRoles[1],WorstSpacingAge);
    Report+=FString::Printf(TEXT("withdrawal_min_worker_spacing_cm=%.3f\n"),MinWithdrawalWorkerGap);
    Report+=FString::Printf(TEXT("selected_cue=%d\nselected_pit_phase=%d\nselected_crew_route=%.6f\nselected_controller=%d\n"),
        SelectedGearCue,SelectedCuePhase,SelectedCrewRoute,int32(SelectedController));
    Report+=FString::Printf(TEXT("crew_red_samples=%d\ncrew_green_samples=%d\ncrew_premature_green=%d\nheld_withdrawal_samples=%d\ngt3_controller_samples=%d\n"),
        RedCueSamples,GreenCueSamples,PrematureGreen,HeldWithdrawalSamples,ControllerSamples);
    int32 Fixtures=0,SignalRed=0,SignalGreen=0;
    for(int32 Bay=0;Bay<BoxCount;++Bay)
    {
        const auto& Signal=FormulaSignals[Bay];
        const auto* Head=Signal.Housing.Get();
        const auto* Post=Signal.Support.Get();
        if(Head && Head->IsVisible() && Post && Post->IsVisible()) ++Fixtures;
        if(const auto* Lamp=Signal.Red.Get(); Lamp && Lamp->IsVisible()) ++SignalRed;
        if(const auto* Lamp=Signal.Green.Get(); Lamp && Lamp->IsVisible()) ++SignalGreen;
    }
    Report+=FString::Printf(TEXT("formula_pit_fixtures=%d\nformula_pit_red=%d\nformula_pit_green=%d\n"),Fixtures,SignalRed,SignalGreen);
    for(int32 I=0;I<10;++I)
    {
        const auto& W=ProbeWorkers[I];
        if(!W.bShown) continue;
        Report+=FString::Printf(TEXT("worker_%d_xyz=%.3f,%.3f,%.3f;%.3f,%.3f,%.3f;%.3f,%.3f,%.3f\n"),
            I,W.Pelvis.X,W.Pelvis.Y,W.Pelvis.Z,W.LeftFoot.X,W.LeftFoot.Y,W.LeftFoot.Z,
            W.RightFoot.X,W.RightFoot.Y,W.RightFoot.Z);
        for(int32 J=0;J<2;++J)
            Report+=FString::Printf(TEXT("worker_%d_bones_%d=%.3f,%.3f,%.3f,%.3f,%.3f\n"),
                I,J,W.BoneCm[J][0],W.BoneCm[J][1],W.BoneCm[J][2],W.BoneCm[J][3],W.Toe[J]);
        for(int32 J=0;J<2;++J)
            Report+=FString::Printf(TEXT("worker_%d_knee_%d=%.4f,%.3f\n"),
                I,J,W.KneeBootDot[J],W.KneeForwardCm[J]);
    }
    FFileHelper::SaveStringToFile(Report,*Path);
}

void FPitCrewPlayback::Stop()
{
    if(Partner) Partner->Stop();
    Partner.Reset();
    if(auto* A=Owner.Get()) A->Destroy();
    Owner.Reset();
    for(auto& Signal:FormulaSignals) Signal=FFormulaSignal{};
    // The crews' parts went with Owner: forget them, so a later Build/Apply makes new ones.
    Slot.Reset();
}
