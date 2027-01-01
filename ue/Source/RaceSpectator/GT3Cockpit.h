#pragma once

#include "CoreMinimal.h"
#include "HumanDriverV2.h"
#include "CC0DriverReplayDiagnostic.h"

class UProceduralMeshComponent;
class UStaticMeshComponent;
class UMaterialInstanceDynamic;
class UWorld;
class FSimRecording;
struct FTrackGeometry;
struct FSimFrame;

class FGT3Cockpit
{
public:
    void Bind(UWorld* World,const TArray<TArray<TWeakObjectPtr<AActor>>>& Actors,const FTrackGeometry& Geometry,bool bDriverFigureV2=false);
    void Apply(int32 Car,const FSimRecording& Recording,int64 Frame,int64 Next,double Alpha);
    FVector MirrorAnchor(int32 Car) const;
    bool View(int32 Car,FVector& Eye,FVector& Target) const;
    bool FeetView(int32 Car,FVector& Eye,FVector& Target) const;
    bool FigureInspectView(int32 Car,FVector& Eye,FVector& Target) const;
    bool InstrumentView(int32 Car,FVector& Eye,FVector& Target) const;
    bool ShiftView(int32 Car,FVector& Eye,FVector& Target) const;
    int32 BodyStyle(int32 Car) const { return Seats.IsValidIndex(Car) ? Seats[Car].Style : INDEX_NONE; }
    void SetTachLimit(int32 Car,double Rpm) { if(Seats.IsValidIndex(Car)) Seats[Car].TachLimit=Rpm; }
    FVector PassengerMotion(const FSimRecording& R,double Seconds,int32 Car,FRotator& Angle) const;
    void WriteReport(const FString& Path) const;
    void UpdateOfficialDriverLODCamera(const FVector& Eye,int32 Cabin,bool bCloseUp);
    #if !UE_BUILD_SHIPPING
    void SetHumanMotionBaseline(bool bBaseline);
    void RememberHumanQACamera(int32 Car,const FVector& Eye,const FQuat& Rotation,double TanHalfH,double TanHalfV,double NearCm);
    #endif
private:
    struct FBindContext;
    struct FSeat
    {
        FVector Wheel=FVector::ZeroVector, Hip=FVector::ZeroVector, Instrument=FVector::ZeroVector;
        TWeakObjectPtr<UProceduralMeshComponent> Static, Rim, Torso, Head;
        FHumanDriverV2 Human;
        int32 HumanPoseFailures=0,HumanShiftSide=INDEX_NONE;
        double HumanShiftPull=0.;
        FCC0DriverReplayDiagnostic CC0Replay;
        #if !UE_BUILD_SHIPPING
        bool bCalibratedPair=false,bCalibratedFlare=false;
        int32 QACameraFrame=INDEX_NONE;double QACameraAlpha=-1.;
        TArray<FString> QAMotionRows;
        FVector QAEye=FVector::ZeroVector;FQuat QARotation=FQuat::Identity;
        double QATanH=0.,QATanV=0.,QANear=0.;
        #endif
        TWeakObjectPtr<UStaticMeshComponent> Cage,Canopy,Seat;
        FVector StayEnd=FVector::ZeroVector;
        double CameraX=1.;
        TWeakObjectPtr<UMaterialInstanceDynamic> Dash;
        FIntVector4 Displayed=FIntVector4(-1,-1,-1,-1);
        TWeakObjectPtr<UProceduralMeshComponent> Upper[2], Lower[2], Glove[2];
        TWeakObjectPtr<UProceduralMeshComponent> Calf[2],Boot[2],Pedal[2];
        TWeakObjectPtr<UProceduralMeshComponent> Paddles[2],Fingers[2];
        FVector PedalPivot[2]={FVector::ZeroVector,FVector::ZeroVector};
        int32 Style=INDEX_NONE, LastGear=-99, PeakRpm=0, PeakLamps=0;
        int32 LastFrame=INDEX_NONE;
        double LastAlpha=-1, TachLimit=8000.;
        double Sign=-1;
        double HeadLimit=100., SeatDrop=0., HeadFitGap=0., OriginalHeadFitGap=0., DisplayDrop=0.;
        int32 HeadFitSamples=0;
    };
    const FTrackGeometry* Track=nullptr;
    double DriverGaze(const FSimRecording&,int64,int32,double,bool&,bool bHumanMotion=false) const;
    #if !UE_BUILD_SHIPPING
    bool bQAMotionBaseline=false;
    #endif
    double MaxDriverYaw=0.;
    int32 DriverMirrorSamples=0;
    TArray<FSeat> Seats;
    int32 Bound=0, PoseUpdates=0, DashBound=0, DashUpdates=0;
    uint32 GearMask=0;
    int32 GearUpdates=0, GearDiscs=0;
    int32 PeakSpeed=0, PeakRpm=0, PeakGas=0, PeakBrake=0;
    int32 RearBound[5]={};
    int32 StayFeet=0;
    int32 TrimBound=0,ShiftSamples[2]={};
    double MaxPaddle[2]={};
    double MaxPedal[2]={0.,0.};
    double MinConsoleGap=1000., MinBootPedalGap=1000., MinShoeHeelGap=1000., MinRimDashGap=1000.;
    double MinConsoleDashGap=1000., MinInstrumentSightGap=1000.;
    double MaxSteering=0, MaxHeadFore=0, MaxHeadSide=0, MaxGripError=0;
};
