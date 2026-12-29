#pragma once

#include "CoreMinimal.h"
#include "PitCrewMesh.h"
#include "RoadPitDimensions.h"

class AActor;
class UWorld;
class UProceduralMeshComponent;
class FSimRecording;
struct FSimFrame;
struct FTrackGeometry;

class FPitCrewPlayback
{
public:
    bool Build(UWorld* World,const FTrackGeometry& Track,const FString& PitJson,bool bFormula,bool bFormulaPitStops,bool bRoad=false,const FString& AssetsRoot=FString());
    /** Before Build: crews for these cars only, and the people who stand about only with the first of two. The cars of
     *  every other class have their own crews in Partner (and its Partner), which this one draws and asks along with its own. */
    void ServeOnly(uint32 Slots,bool bWithPeople) { Served=Slots; bPeople=bWithPeople; }
    TUniquePtr<FPitCrewPlayback> Partner;
    void Apply(const FSimRecording& Recording,int64 Frame,int64 Next,double Alpha);
    bool FindService(const FSimRecording& Recording,int32 Ordinal,int64& At,int32& Car);
    bool Camera(int32 Car,FVector& Eye,FVector& Target,bool bProbe=false) const;
    bool WheelOff(int32 Car,int32 Corner) const
    {
        if(Partner && !Serves(Car)) return Partner->WheelOff(Car,Corner);
        return Car>=0 && Car<Cars && Corner>=0 && Corner<4 && (WheelOffByCar[Car]&(1u<<Corner))!=0;
    }
    double BodyLiftCm(int32 Car) const { return Partner && !Serves(Car) ? Partner->BodyLiftCm(Car) : Car>=0 && Car<Cars ? BodyLift[Car] : 0.; }
    double HubLiftCm(int32 Car) const { return BodyLiftCm(Car)*(5./9.); }
    void WriteReport(const FString& Path) const;
    void Stop();
private:
    struct FStop { int64 Start=0, End=MAX_int64; int32 Bay=INDEX_NONE; };
    struct FSlot
    {
        RacePitCrew::FRig Rig[10];
        TWeakObjectPtr<UProceduralMeshComponent> Prop[16];
        int32 Car=INDEX_NONE;
        uint32 RoadWheelKey[4]={};
        int32 BuiltPeople=0;
        bool bBuilt=false;
        int64 PosedAt=-1; // recorded frame of the last pose; -1: none for this car yet
    };
    bool bSingleSeater=false, bFixedProbe=false, bRoadSport=false, bPeople=true;
    uint32 Served=MAX_uint32; // cars by bit; for the car of a box see RaceLineup::CarOfBox
    bool Serves(int32 Car) const { return Car>=0 && Car<Cars && (Served>>Car&1u)!=0; }
    struct FProbeWorker
    {
        FVector Pelvis,LeftFoot,RightFoot;
        bool bShown=false;
        double BoneCm[2][4]={};
        double Toe[2]={}, KneeBootDot[2]={}, KneeForwardCm[2]={};
    };
    FProbeWorker ProbeWorkers[10];
    void RememberProbe(int32 Car,int32 Role,const RacePitCrew::FPose& P);
    void FormulaService(FSlot& Crew,int32 Car,int32 Bay,int32 Ready,double Age,bool bOccupied,
        const FSimFrame& A,const FSimFrame& B,double Alpha,double Staging);
    static constexpr int32 Cars=24;
    TArray<FStop> Stops[Cars];
    // Per-entry visual data is allocated for Road8 only. Keeping these arrays inline
    // would push the owning reflected GameMode's AppCam past UE's 16-bit offset.
    TArray<FRoadPitDimensions> RoadDimensions;
    struct FRoadBayLift
    {
        TWeakObjectPtr<UProceduralMeshComponent> Rails[2],Decks[2];
        bool bActive=false;
    };
    TArray<FRoadBayLift> RoadLifts;
    void SetRoadLift(int32 Bay,FVector Origin,FVector Forward,FVector Left,double Deploy,double Lift);
    // One place per car: from the lead to the walk home up to 15 crews of an 8-lap race are out at once, and a
    // smaller pool left cars to stop without one. A place gets its people and tools when a car first needs it.
    // On the heap for the same reason as RoadDimensions.
    TArray<FSlot> Slot;
    /** Makes the next person of a crew, or its tools after the last one; all that is missing with bWhole. */
    void BuildCrew(FSlot& Crew,int32 Bay,bool bWhole);
    /** Whether the crew of a box is large enough in the picture to be posed for every frame. */
    bool InPicture(double BoxS) const;
    // Fixed Formula pit-box furniture is never owned by a reusable crew slot.
    struct FFormulaSignal
    {
        TWeakObjectPtr<UProceduralMeshComponent> Support, Housing, Red, Green;
        uint8 Cue=0; // 0: unlit, 1: hold, 2: release
        void SetCue(uint8 Value);
    };
    FFormulaSignal FormulaSignals[Cars];
    FVector Eye[Cars],Target[Cars],ProbeEye=FVector::ZeroVector,ProbeTarget=FVector::ZeroVector;
    int32 ProbeCar=INDEX_NONE;
    bool bCamera[Cars]={},bWideCamera[Cars]={};
    TWeakObjectPtr<AActor> Owner;
    const FTrackGeometry* Geometry=nullptr;
    int64 Scanned=-1;
    double BoxFirst=0.,BoxSpacing=0.,BoxT=0.,LaneOuter=0.,Garage=0.,BayHalf=0.;
    int32 BoxCount=0;
    int32 Samples=0,ObservedCars=0,ActiveNow=0,PeakCrew=0,PeakCrews=0,WithoutCrew=0,Blocked=0,NoLaneRoom=0,MovingRejected=0;
    uint32 CarsSeen=0, StageMask=0;
    int64 FirstShown=INDEX_NONE;
    int32 FirstCar=INDEX_NONE, FirstBay=INDEX_NONE;
    double LowestLaneGap=1000., MinWorkerGap=1000., LastAge=-1.;
    uint32 PoseHash=0;
    int32 LastVisible[Cars]={};
    double BodyLift[Cars]={};
    uint8 WheelOffByCar[Cars]={};
    double Gt3LegGap[Cars]={};
    double Gt3WheelRoom[Cars]={};
    int32 JackSamples=0,TireSamples=0;
    double WheelBodyGap=1000.;
    int32 WheelBodyClips=0;
    double ChassisGap=1000.;
    int32 ChassisClips=0, ChassisAdjusted=0;
    int32 WorstChassisCar=-1,WorstChassisRole=-1;
    double WorstChassisAge=-1.;
    void RecordChassis(double Gap,bool bMoved,int32 Car,int32 Role,double Age)
    {
        if(Gap<ChassisGap) { ChassisGap=Gap; WorstChassisCar=Car; WorstChassisRole=Role; WorstChassisAge=Age; }
        if(Gap<-.001) ++ChassisClips;
        if(bMoved) ++ChassisAdjusted;
    }
    void MarkCue(bool bGreen,double Since,int32 Ready,double Staging,bool bRecordedReleased)
    {
        if(bGreen) ++GreenCueSamples;
        else if(Since<0.) ++RedCueSamples;
        if(bGreen && !bRecordedReleased) ++PrematureGreen;
        if(Ready==2 && Since<0. && Staging<1.) ++HeldWithdrawalSamples;
    }
    void RecordWithdraw(double Gap,const RacePitCrew::FPose& P,const FVector& Box,const FVector& Along,int32 Car,int32 Role,double Age)
    {
        ++WithdrawSamples;
        if(Gap<MinWithdrawGap)
        {
            MinWithdrawGap=Gap; WorstWithdrawCar=Car; WorstWithdrawRole=Role; WorstWithdrawAge=Age;
        }
        if(Gap<-.001) ++WithdrawClips;
        double RadiusExtent=FMath::Abs((P.Pelvis-Box).Dot(Along))+24.;
        for(const auto& Joint:{P.Head,P.Chest,P.Hand[0],P.Hand[1],P.Elbow[0],P.Elbow[1],
            P.Foot[0],P.Foot[1],P.Knee[0],P.Knee[1]})
            RadiusExtent=FMath::Max(RadiusExtent,FMath::Abs((Joint-Box).Dot(Along))+18.);
        const double Margin=50.*BoxSpacing-RadiusExtent;
        MinWithdrawBayMargin=FMath::Min(MinWithdrawBayMargin,Margin);
        if(Margin<0.) ++WithdrawOutsideBay;
    }
    double MinWithdrawalWorkerGap=1000.,WorstSpacingAge=0.;
    int32 WorstSpacingCar=INDEX_NONE,WorstSpacingRoles[2]={INDEX_NONE,INDEX_NONE};
    int32 WorstWithdrawCar=INDEX_NONE,WorstWithdrawRole=INDEX_NONE;
    double WorstWithdrawAge=0.,WorstWithdrawPart[4]={1000.,1000.,1000.,1000.};
    double MinWithdrawGap=1000.,MinWithdrawBayMargin=1000.,SelectedProbeTick=0.;
    int32 WithdrawSamples=0,WithdrawClips=0,WithdrawOutsideBay=0,SelectedBox=INDEX_NONE;
    int32 SelectedGearCue=0,SelectedCuePhase=INDEX_NONE;
    double SelectedCrewRoute=1.;
    bool SelectedController=false;
    int32 GreenCueSamples=0,RedCueSamples=0,PrematureGreen=0,HeldWithdrawalSamples=0,ControllerSamples=0;
    int32 ReadyNow=0,ApproachNow=0,ReleaseNow=0,ApproachSamples=0,ReleaseSamples=0;
    double MinReadyMargin=1000.;
    // Stage progress is reconstructed from the recording, including seeks.
    RacePitCrew::FPose GaragePose(const RacePitCrew::FPose& Mark,double BoxS,
        double Progress,int32 Role,bool bLeaving) const;
    bool MainRoadClear(const RacePitCrew::FPose& P,double HintS);
    double MinMainRoadGap=1000.;
    int32 MainRoadRejected=0,GarageMotionSamples=0;
    void Scan(const FSimRecording& Recording,int64 Through);
    int32 ParkedBay(const FSimFrame& Frame,int32 Car) const;
};
