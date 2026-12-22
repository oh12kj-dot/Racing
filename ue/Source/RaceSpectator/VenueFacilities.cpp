#include "VenueFacilities.h"
#include "TrackMesh.h"
#include "VenueScene.h"
#include "RaceSpectator.h"

#include "VenueGlyphs.h"
#include "VenueTracksideSites.h"
#include "VenueSpectatorBanks.h"
#include "VenueCrowdAnimation.h"
#include "VenuePaddockActivity.h"
#include "VenueFlagCloth.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "Misc/Crc.h"
#include "Dom/JsonObject.h"
#include "Engine/World.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialInterface.h"
#include "ProceduralMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "StaticMeshResources.h"
#include "Rendering/NaniteResources.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

namespace
{
    enum EFinish { Pad, Concrete, Steel, Glass, Trim, Shutter, SeatLight, SeatBlue, Stripe,
                   Orange, Blue, Cream, CrowdDark, CrowdLight, Skin, WhiteClad, RoofMetal, FrameLight, DeepGlass, Interior, ServiceRoad, Lit0, Lit1, Lit2, Lit3, Lit4, Finishes };
    const FLinearColor Colors[Finishes] = {
        {0.18f,0.19f,0.19f}, {0.44f,0.45f,0.43f}, {0.048f,0.061f,0.073f}, {0.075f,0.143f,0.19f},
        {0.014f,0.21f,0.25f}, {0.105f,0.13f,0.15f}, {0.28f,0.33f,0.35f}, {0.031f,0.071f,0.111f},
        {0.62f,0.62f,0.59f},
        {0.57f,0.115f,0.024f}, {0.016f,0.074f,0.235f}, {0.62f,0.53f,0.31f},
        {0.072f,0.077f,0.10f}, {0.37f,0.41f,0.42f}, {0.39f,0.24f,0.16f},
        {0.60f,0.59f,0.55f}, {0.27f,0.29f,0.31f}, {0.23f,0.24f,0.24f}, {0.035f,0.057f,0.071f}, {0.085f,0.079f,0.067f},
        {0.115f,0.108f,0.093f},
        {0.16f,0.008f,0.008f}, {0.16f,0.008f,0.008f},
        {0.16f,0.008f,0.008f}, {0.16f,0.008f,0.008f}, {0.16f,0.008f,0.008f},
    };

    struct FBatch
    {
        TArray<FVector> Vertices, Normals;
        TArray<int32> Indices;
        void Quad(const FVector& A, const FVector& B, const FVector& C, const FVector& D)
        {
            const FVector N = FVector::CrossProduct(B-A,C-A).GetSafeNormal();
            const int32 I=Vertices.Num();
            Vertices.Append({A,B,C,D});
            Normals.Append({N,N,N,N});
            Indices.Append({I,I+1,I+2,I,I+2,I+3,I,I+2,I+1,I,I+3,I+2});
        }
    };

    struct FFixture
    {
        FVector Origin, Along, Across;
        FVector Point(double X,double Y,double Z) const {
            return Origin + (Along*X + Across*Y + FVector(0,0,Z))*100.0;
        }
        void Box(FBatch& B, double X0,double X1,double Y0,double Y1,double Z0,double Z1) const
        {
            const FVector A=Point(X0,Y0,Z0), B0=Point(X1,Y0,Z0), C=Point(X1,Y1,Z0), D=Point(X0,Y1,Z0);
            const FVector E=Point(X0,Y0,Z1), F=Point(X1,Y0,Z1), G=Point(X1,Y1,Z1), H=Point(X0,Y1,Z1);
            auto Face=[&](const FVector& P,const FVector& Q,const FVector& R,const FVector& S) {
                if (FVector::CrossProduct(Along,Across).Z > 0) { B.Quad(P,Q,R,S); }
                else { B.Quad(P,S,R,Q); }
            };
            Face(E,F,G,H); Face(A,B0,F,E); Face(B0,C,G,F);
            Face(C,D,H,G); Face(D,A,E,H); Face(D,C,B0,A);
        }

        // Upright tapered prism with 4 or 6 sides, for people. RX/RY are half
        // extents along the fixture axes at the bottom (0) and top (1).
        void Taper(FBatch& B, double X, double Y, double Z0, double Z1, double RX0, double RY0,
            double RX1, double RY1, int32 Sides, bool bBottom=true, bool bTop=true) const
        {
            check(Sides==4 || Sides==6);
            FVector Low[6], High[6];
            const double Start=PI/Sides;
            const double Fit=1.0/FMath::Cos(Start); // flat faces reach the half extent
            for (int32 I=0; I<Sides; ++I)
            {
                const double Angle=Start+2.0*PI*I/Sides;
                const double C=FMath::Cos(Angle)*(Sides==4?Fit:1.0), S=FMath::Sin(Angle)*(Sides==4?Fit:1.0);
                Low[I]=Point(X+C*RX0,Y+S*RY0,Z0);
                High[I]=Point(X+C*RX1,Y+S*RY1,Z1);
            }
            auto Face=[&](const FVector& P,const FVector& Q,const FVector& R,const FVector& S) {
                if (FVector::CrossProduct(Along,Across).Z > 0) { B.Quad(P,Q,R,S); }
                else { B.Quad(P,S,R,Q); }
            };
            for (int32 I=0; I<Sides; ++I)
            {
                const int32 J=(I+1)%Sides;
                Face(Low[I],Low[J],High[J],High[I]);
            }
            if (bTop)
            {
                Face(High[0],High[1],High[2],High[3]);
                if (Sides==6) Face(High[0],High[3],High[4],High[5]);
            }
            if (bBottom)
            {
                Face(Low[3],Low[2],Low[1],Low[0]);
                if (Sides==6) Face(Low[5],Low[4],Low[3],Low[0]);
            }
        }
    };

    // One small closed prism per visible diagonal. Static opaque batches
    // avoid turning individual beams and louvers into separate draw calls.
    void Beam(FBatch& Out,const FVector& A,const FVector& B,double Radius)
    {
        const FVector X=(B-A).GetSafeNormal();
        const FVector Y=FVector::CrossProduct(X,FVector::UpVector).GetSafeNormal();
        const FVector Z=FVector::CrossProduct(X,Y);
        FVector V[8];
        for(int32 I=0;I<8;++I)
            V[I]=(I&4?B:A)+Y*Radius*(I&1?1.:-1.)+Z*Radius*(I&2?1.:-1.);
        constexpr int32 Faces[][4]={{0,1,3,2},{4,6,7,5},{0,4,5,1},{1,5,7,3},{3,7,6,2},{2,6,4,0}};
        for(const auto& F : Faces) Out.Quad(V[F[0]],V[F[1]],V[F[2]],V[F[3]]);
    }

    FFixture At(const FTrackGeometry& Track,double S,double T,double Up=0.0)
    {
        const FVector Centre=Track.ToUe(S,0.0);
        const FVector Along=(Track.ToUe(S+1,0.0)-Track.ToUe(S-1,0.0)).GetSafeNormal2D();
        const FVector Across=(Track.ToUe(S,1.0)-Centre).GetSafeNormal2D();
        return {Track.ToUe(S,T,Up),Along,Across};
    }

    // Compact bespoke pixel lettering, merged into the existing opaque geometry batches.
    constexpr uint8 Wordmark[][7] = {
        {14,17,17,31,17,17,17}, // A
        {14,17,17,17,17,17,14}, // O
        {17,17,10,4,4,4,4},    // Y
        {14,17,17,31,17,17,17}, // A
        {17,27,21,21,17,17,17},// M
        {14,17,17,31,17,17,17}, // A
        {0,0,0,0,0,0,0},
        {30,17,17,30,20,18,17}, // R
        {31,4,4,4,4,4,31},     // I
        {17,25,25,21,19,19,17},// N
        {14,17,16,23,17,17,14}, // G
    };
    void GantryBrand(const FFixture& Gate,FBatch* Batch)
    {
        Gate.Box(Batch[Steel],-0.63,0.63,-7.3,7.3,6.60,8.22);
        for (const double Approach : {-1.0,1.0})
        {
            const double Face=Approach*0.70;
            const double A=Face-0.08, B=Face+0.08;
            Gate.Box(Batch[Trim],A,B,-7.1,7.1,6.69,8.15);
            Gate.Box(Batch[Orange],A-0.01,B+0.01,-7.14,7.14,6.71,6.85);
            const double Ink=Approach*0.802;
            constexpr double Pixel=0.171, Width=(UE_ARRAY_COUNT(Wordmark)*6-1)*Pixel;
            for (int32 C=0; C<UE_ARRAY_COUNT(Wordmark); ++C)
                for (int32 R=0; R<7; ++R)
                    for (int32 I=0; I<5;)
                    {
                        if (!(Wordmark[C][R] & (16u>>I))) { ++I; continue; }
                        const double X0=(C*6+I)*Pixel-Width/2.0;
                        do { ++I; } while (I<5 && (Wordmark[C][R] & (16u>>I)));
                        const double X1=(C*6+I)*Pixel-Width/2.0;
                        const double Z=8.05-(R+1)*Pixel;
                        const double Y0=Approach*X0,Y1=Approach*X1;
                        Batch[Stripe].Quad(Gate.Point(Ink,Y0,Z),Gate.Point(Ink,Y1,Z),
                                            Gate.Point(Ink,Y1,Z+Pixel),Gate.Point(Ink,Y0,Z+Pixel));
                    }
        }
    }

    struct FVignette { double Station; double Lateral; int32 Accent; };
    constexpr FVignette Posts[] = {{1105.0,-35.0,Orange},{2565.0,-38.0,Trim},{3337.0,-34.0,Blue}};
    double Grade(const FVenueScene& Scene,const FFixture& F,double X,double Y)
    {
        const FVector P=F.Point(X,Y,0.0);
        return (Scene.Height(P.X,P.Y)-F.Origin.Z)/100.0;
    }

    bool BuildMarshalPosts(const FTrackGeometry& Track,FVenueScene& Scene,FBatch* Batch)
    {
        for (int32 Index=0; Index<UE_ARRAY_COUNT(Posts); ++Index)
        {
            const FVignette& Post=Posts[Index];
            FFixture F=At(Track,Post.Station,Post.Lateral);
            // Foundation samples include the service pad corners. Refuse a bad
            // site rather than adding a visibly floating building.
            const double Centre=Grade(Scene,F,0.0,0.0);
            double Min=Centre,Max=Centre;
            for (const double X : {-8.0,0.0,8.0})
                for (const double Y : {-6.0,-3.0,0.0})
                {
                    const double Z=Grade(Scene,F,X,Y);
                    Min=FMath::Min(Min,Z); Max=FMath::Max(Max,Z);
                }
            if (!FMath::IsFinite(Min) || Max-Min>3.0 || Min<-12.0 || Max>12.0) { return false; }
            F.Origin.Z+=100.0*(Max+0.04);
            F.Box(Batch[Pad],-8.0,8.0,-6.0,0.0,Min-Max-0.20,0.04);
            if (Index < 2 && FMath::Abs(Track.Length-4139.087)<1. && FMath::Abs(Track.StartFinishS)<.1)
            {
                // Visual-only access from the rear edge of each pad into the
                // maintenance clearing. Sample both edges so the road follows
                // the existing triangulated terrain without altering physics.
                constexpr int32 Steps=25;
                auto RoadPoint=[&](double X,int32 Step)
                {
                    const double T=double(Step)/Steps;
                    FVector P=F.Point(5.0+X,-6.0-25.0*T,0.0);
                    const double Terrain=Scene.Height(P.X,P.Y)+3.0;
                    const double PadTop=F.Origin.Z+4.0;
                    P.Z=FMath::Lerp(PadTop,Terrain,FMath::SmoothStep(0.0,1.0,FMath::Min(1.0,T*8.0)));
                    return P;
                };
                for (int32 Step=0; Step<Steps; ++Step)
                    Batch[ServiceRoad].Quad(RoadPoint(-1.75,Step),RoadPoint(1.75,Step),
                        RoadPoint(1.75,Step+1),RoadPoint(-1.75,Step+1));
                // Gate posts mark the entrance from the unpaved maintenance clearing.
                for (const double X : {-2.0,2.0})
                {
                    FFixture Gate=F;
                    Gate.Origin=F.Point(5.0+X,-31.0,0.0);
                    Gate.Origin.Z=Scene.Height(Gate.Origin.X,Gate.Origin.Y);
                    Gate.Box(Batch[Steel],-.075,.075,-.075,.075,0.,1.15);
                    Gate.Box(Batch[Cream],-.09,.09,-.09,.09,1.08,1.19);
                }
            }
            F.Box(Batch[Concrete],-2.55,2.55,-5.5,-0.72,0.04,2.68);
            F.Box(Batch[Post.Accent],-2.61,2.61,-5.55,-0.66,2.30,2.69);
            F.Box(Batch[Steel],-2.90,2.90,-5.76,-0.29,2.69,2.84);
            F.Box(Batch[Shutter],-2.04,-1.15,-0.73,-0.65,0.06,1.98);
            F.Box(Batch[Steel],-0.85,2.26,-0.744,-0.66,1.11,2.24);
            for (int32 Window=0; Window<3; ++Window)
            {
                const double X=-0.76+Window*1.02;
                F.Box(Batch[Glass],X,X+0.90,-0.768,-0.733,1.18,2.17);
            }
            F.Box(Batch[Cream],3.4,3.56,-1.60,-1.46,0.04,3.32);
            F.Box(Batch[Post.Accent],3.42,4.32,-1.59,-1.49,2.62,3.13);
            if (Index==0)
            {
                // High-speed sector: a bright, raised signal and timing mast.
                F.Box(Batch[Concrete],-6.87,-5.02,-4.68,-2.84,0.04,0.44);
                F.Box(Batch[Steel],-6.27,-5.62,-4.11,-3.46,0.42,5.29);
                F.Box(Batch[Orange],-6.78,-5.10,-4.42,-3.07,4.18,5.19);
                F.Box(Batch[Steel],-6.69,-5.18,-3.09,-2.96,4.28,5.06);
                for (const double X : {-6.39,-5.91,-5.43})
                    F.Box(Batch[Cream],X-0.13,X+0.13,-2.985,-2.938,4.53,4.82);
                Scene.AddSightBarrier(F.Point(-6.78,-2.94,5.19),F.Point(-5.10,-2.94,5.19));
            }
            else if (Index==1)
            {
                // Back straight: covered service bay with a thin teal roof.
                for (const double X : {-7.39,-3.46})
                    for (const double Y : {-5.41,-1.14})
                        F.Box(Batch[Steel],X-0.10,X+0.10,Y-0.10,Y+0.10,0.04,2.58);
                F.Box(Batch[Trim],-7.70,-3.17,-5.72,-0.87,2.54,2.78);
                F.Box(Batch[Steel],-7.76,-3.10,-5.80,-0.80,2.76,2.88);
                F.Box(Batch[Shutter],-7.27,-3.56,-5.40,-5.23,0.04,2.55);
                F.Box(Batch[Orange],-6.45,-4.70,-4.23,-3.64,0.04,0.64);
                Scene.AddSightBarrier(F.Point(-7.76,-0.80,2.88),F.Point(-3.10,-0.80,2.88));
                Scene.AddSightBarrier(F.Point(-7.76,-5.80,2.88),F.Point(-3.10,-5.80,2.88));
            }
            else
            {
                // Hairpin: blue observation deck and stepped access behind the hut.
                for (const double X : {-6.75,-3.70})
                    F.Box(Batch[Steel],X-0.11,X+0.11,-5.5,-3.38,0.04,1.88);
                F.Box(Batch[Steel],-7.08,-3.36,-5.59,-3.25,1.78,1.94);
                F.Box(Batch[Blue],-7.09,-3.35,-3.28,-3.16,1.94,2.36);
                F.Box(Batch[Steel],-7.10,-3.34,-3.28,-3.16,2.70,2.77);
                for (int32 Step=0; Step<8; ++Step)
                    F.Box(Batch[Pad],-6.98,-5.81,-1.28-Step*0.28,-1.0-Step*0.28,0.04,0.24+Step*0.24);
                Scene.AddSightBarrier(F.Point(-7.09,-3.16,2.36),F.Point(-3.35,-3.16,2.36));
            }
            for (const double X : {-7.15,-4.55,5.25,7.15})
            {
                F.Box(Batch[Steel],X-0.04,X+0.04,-0.25,-0.17,0.04,0.77);
                F.Box(Batch[Cream],X-0.11,X+0.11,-0.27,-0.14,0.69,0.77);
            }
            for (const double X : {-6.7,6.1})
                F.Box(Batch[Stripe],X-0.035,X+0.035,-4.9,-1.21,0.04,0.05);
            Scene.AddSightBarrier(F.Point(-2.90,-0.29,2.84),F.Point(2.90,-0.29,2.84));
            Scene.AddSightBarrier(F.Point(-2.90,-5.76,2.84),F.Point(2.90,-5.76,2.84));
        }
        return true;
    }

#include "VenueTracksideCrowd.inl"
#include "VenueBackgroundFill.inl"
#include "VenueLocalLandmarks.inl"
#include "VenueFlagPosts.inl"
#include "VenueSpectatorBanks.inl"
#include "VenueTracksideProps.inl"

    // Foundations which can accommodate the difference between the road grade
    // and visual terrain without changing the existing pit footprint.
    double Foundation(const FVenueScene& Scene,const FFixture& F,double X,double Y)
    {
        double Min=0.0;
        for (double A : {-X,X})
            for (double B : {0.0,Y})
            {
                const FVector P=F.Point(A,B,0.0);
                Min=FMath::Min(Min,(Scene.Height(P.X,P.Y)-F.Origin.Z)/100.0);
            }
        return FMath::Max(-5.0,Min-0.12);
    }
}

int32 FVenueFacilities::RedCount(uint64 Tick,uint64 GreenTick)
{
    if (GreenTick!=TNumericLimits<uint64>::Max() && Tick>=GreenTick) { return 0; }
    // Five evenly spaced lamps within the sim's two-second starting countdown.
    // Lights-out is exact, using the race clock rather than any vehicle motion.
    return 1+static_cast<int32>(FMath::Min<uint64>(4,Tick/24));
}

void FVenueFacilities::UpdateStartLights(uint64 Tick,uint64 GreenTick)
{
    if (LightMaterials.IsEmpty()) { return; }
    const int32 Count=RedCount(Tick,GreenTick);
    if (Count==LastRedCount) { return; }
    for (int32 I=0; I<LightMaterials.Num(); ++I)
        if (UMaterialInstanceDynamic* M=LightMaterials[I].Get())
        {
            M->SetVectorParameterValue(TEXT("BaseColor"),
                I<Count ? FLinearColor(1.0f,0.013f,0.009f) : FLinearColor(0.073f,0.009f,0.009f));
        }
    LastRedCount=Count;
}

bool FVenueFacilities::RunSelfTest()
{
    const uint64 Pending=TNumericLimits<uint64>::Max();
    return RedCount(0,Pending)==1 && RedCount(48,Pending)==3
        && RedCount(119,Pending)==5 && RedCount(120,120)==0 && RedCount(480,120)==0
        && RedCount(23,Pending)==1;
}

void FVenueFacilities::UpdateCrowd(double PictureSeconds,const FVenueCrowdStimulus& Stimulus)
{
    const double PoseSeconds=FVenueCrowdStimulus::PoseSeconds(PictureSeconds);
    if (UVenueCrowdAnimation* Crowd = CrowdAnimation.Get()) Crowd->ApplyPictureTime(PoseSeconds,Stimulus);
    // Trackside zones are posed only while on screen (and once after building): the pose is a pure function
    // of the picture time and the recording, so a zone that comes back into view is posed for that time.
    for (FTracksideCrowd& Zone : TracksideCrowds)
    {
        UVenueCrowdAnimation* Animation=Zone.Animation.Get();
        UVenueCrowdMesh* ZoneMesh=Zone.Mesh.Get();
        if (!Animation || !ZoneMesh) { continue; }
        if (Zone.bPosed && !ZoneMesh->WasRecentlyRendered(0.25f)) { continue; }
        Animation->ApplyPictureTime(PoseSeconds,Stimulus);
        Zone.bPosed=true;
    }
    UVenueCrowdMesh* Flags=FlagMesh.Get();
    if (Flags && FlagCloth.IsValid() && FMath::IsFinite(PictureSeconds)
        && (!bFlagsPosed || (Flags->WasRecentlyRendered(0.25f) && PictureSeconds!=LastFlagSeconds)))
    {
        TArray<TArray<FVector>> Positions, Normals;
        FlagCloth->Pose(PictureSeconds,Positions,Normals);
        auto Pose=MakeShared<FVenueCrowdPose,ESPMode::ThreadSafe>();
        for (int32 I=0; I<Positions.Num(); ++I) { Pose->Add({I,MoveTemp(Positions[I]),MoveTemp(Normals[I])}); }
        Flags->SetPose(MoveTemp(Pose));
        bFlagsPosed=true;
        LastFlagSeconds=PictureSeconds;
    }
    if (UVenuePaddockActivity* Paddock = PaddockActivity.Get()) Paddock->ApplyPictureTime(PictureSeconds);
}

bool FVenueFacilities::Build(UWorld* World,const FTrackGeometry& Track,FVenueScene& Scene,
    const FString& PitJson,bool bPolish)
{
    if (!World || !Scene.IsReady()) { return false; }
    UMaterialInterface* Master=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster"));
    UMaterialInterface* Structure=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/Aoyama/M_AoyamaStructure.M_AoyamaStructure"));
    TSharedPtr<FJsonObject> Pit;
    if (!Master || !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(PitJson),Pit) || !Pit.IsValid())
        { return false; }
    double First, Spacing, PitT, HalfBay, Boxes;
    if (!Pit->TryGetNumberField(TEXT("box_first_s"),First) ||
        !Pit->TryGetNumberField(TEXT("box_spacing_m"),Spacing) ||
        !Pit->TryGetNumberField(TEXT("box_t"),PitT) ||
        !Pit->TryGetNumberField(TEXT("bay_half_width"),HalfBay) ||
        !Pit->TryGetNumberField(TEXT("box_count"),Boxes) ||
        Boxes<1 || Boxes>48 || Spacing<9.0 || Spacing>35.0)
        { return false; }
    double Front=FMath::Max(PitT+HalfBay+5.0,28.0);
    double AuthoredFront=0.;
    if (Pit->TryGetNumberField(TEXT("garage_front_t"),AuthoredFront) &&
        FMath::IsFinite(AuthoredFront) && AuthoredFront>=PitT+HalfBay)
        Front=AuthoredFront;
    FBatch Batch[Finishes];
    FBatch CrowdBatch[Finishes];
    TArray<UVenueCrowdAnimation::FMotion> CrowdMotions[Finishes];
    TArray<UVenueCrowdAnimation::FPerson> CrowdPeople;
    auto AddSpectator=[&](const FFixture& F,double SX,double Y,double H,double SZ,
        uint32 Pattern,double HipHeight,bool bSeatedLegs)
    {
        const int32 Shirts[]={CrowdDark,CrowdLight,Orange,Cream,Blue,Trim};
        const int32 Shirt=Shirts[(Pattern>>16u)%UE_ARRAY_COUNT(Shirts)];
        const float Phase=static_cast<float>(Pattern%10000u)*0.0006283185f;
        const FVector Hip=F.Point(SX,Y-0.58,H+HipHeight);
        // Its own mixed bits, so reactions are unrelated to shirt and position.
        const uint32 Mood=(Pattern*2654435761u)^(Pattern>>13u);
        const FVector Neck=F.Point(SX,Y-0.55,H+SZ);
        const int32 Person=CrowdPeople.Add({Hip,F.Along,F.Across,
            static_cast<uint8>((Mood>>4u)%FVenueCrowdStimulus::Buckets),
            0.6f+0.4f*((Mood>>8u)&255u)/255.f, 0.35f+0.45f*((Mood>>16u)&255u)/255.f,
            !bSeatedLegs && (Mood>>24u)%100u<65u});
        int8 Part=0;
        auto PersonPart=[&](int32 Material, int8 Arm, const FVector& Shoulder, auto&& Build)
        {
            const int32 Start=CrowdBatch[Material].Vertices.Num();
            Build(CrowdBatch[Material]);
            const UVenueCrowdAnimation::FMotion Motion{Hip,Shoulder,F.Along,F.Across,Phase,Arm,Neck,Person,Part};
            for (int32 V=Start; V<CrowdBatch[Material].Vertices.Num(); ++V) CrowdMotions[Material].Add(Motion);
        };
        if (bSeatedLegs)
        {
            for (double Side : {-1.,1.})
            {
                const double LegX=SX+Side*.083;
                PersonPart(CrowdDark,0,Hip,[&](FBatch& B){
                    F.Box(B,LegX-.067,LegX+.067,Y-.62,Y-.18,H+.14,H+.255);
                    F.Box(B,LegX-.048,LegX+.048,Y-.25,Y-.15,H+.055,H+.17);
                    F.Box(B,LegX-.052,LegX+.052,Y-.25,Y-.055,H+.006,H+.063); });
            }
        }
        // Torso widens from waist to shoulders; head has a chin and a rounded crown.
        PersonPart(Shirt,0,Hip,[&](FBatch& B){
            F.Taper(B,SX,Y-0.58,H+HipHeight,H+SZ,0.13,0.12,0.19,0.11,6); });
        Part=1;
        PersonPart(Skin,0,Hip,[&](FBatch& B){
            F.Taper(B,SX,Y-0.55,H+SZ,H+SZ+0.09,0.055,0.055,0.11,0.11,6,true,false);
            F.Taper(B,SX,Y-0.55,H+SZ+0.09,H+SZ+0.21,0.11,0.11,0.06,0.06,6,false,true); });
        Part=0;
        for (int8 Side : {int8(-1),int8(1)})
        {
            const double AX=SX+Side*0.215;
            const FVector Shoulder=F.Point(AX,Y-0.58,H+SZ-0.07);
            PersonPart(Shirt,Side,Shoulder,[&](FBatch& B){
                F.Taper(B,AX,Y-0.585,H+SZ-0.28,H+SZ-0.04,0.038,0.06,0.058,0.085,4); });
            PersonPart(Skin,Side,Shoulder,[&](FBatch& B){
                F.Taper(B,AX,Y-0.585,H+SZ-0.35,H+SZ-0.27,0.025,0.04,0.038,0.055,4); });
        }
    };
    const double HalfW=FMath::Min(6.35,Spacing*0.45);
    for (int32 I=0; I<static_cast<int32>(Boxes); ++I)
    {
        const double S=First+I*Spacing;
        // The new perimeter runs behind the entire garage compound, not in front
        // of the shutters. Match the baked apron to the foot of each garage pad.
        const FFixture F=At(Track,S,Front,0.003);
        F.Box(Batch[Pad],-HalfW-0.26,HalfW+0.26,0.0,11.6,Foundation(Scene,F,HalfW,11.6),0.026);
        Batch[Pad].Quad(F.Point(-HalfW-.26,-1.1,.001),F.Point(HalfW+.26,-1.1,.001),
                        F.Point(HalfW+.26,.02,.026),F.Point(-HalfW-.26,.02,.026));
        if(!bPolish)
        {
            F.Box(Batch[Concrete],-HalfW,-4.3,0.0,11.0,.026,3.95);
            F.Box(Batch[Concrete],4.3,HalfW,0.0,11.0,.026,3.95);
            F.Box(Batch[Concrete],-4.3,4.3,10.60,11.0,.026,3.95);
            F.Box(Batch[Concrete],-4.3,4.3,0.0,11.0,3.14,3.95);
            F.Box(Batch[Steel],-HalfW-0.22,HalfW+0.22,-0.34,11.25,3.92,4.26);
            F.Box(Batch[Trim],-HalfW-0.19,HalfW+0.19,-0.31,0.02,3.27,3.86);
            F.Box(Batch[Shutter],-3.9,3.9,-0.071,0.02,2.83,3.16);
            F.Box(Batch[Glass],4.42,5.68,-0.075,0.02,1.08,2.84);
            F.Box(Batch[Steel],-5.58,-4.37,-0.073,0.017,0.10,2.46);
        }
        else
        {
            // Raceway pit building: structural bays below a glazed gallery,
            // a continuous white canopy and fully rolled-up race-day shutters.
            // Layout is Aoyama, not a copy of Suzuka.
            const double Gallery=Spacing*.492;
            const double Jamb=4.72;
            F.Box(Batch[WhiteClad],-HalfW,-Jamb,0.00,10.94,.08,3.88);
            F.Box(Batch[WhiteClad],Jamb,HalfW,0.00,10.94,.08,3.88);
            F.Box(Batch[Interior],-Jamb,Jamb,9.64,10.93,.08,3.42);
            F.Box(Batch[Concrete],-Jamb,Jamb,0.0,10.65,3.14,3.88);
            F.Box(Batch[RoofMetal],-Gallery,Gallery,-.79,10.99,3.85,4.09);
            F.Box(Batch[WhiteClad],-Gallery,Gallery,-.82,-.70,3.96,4.14);
            F.Box(Batch[Pad],-Jamb,Jamb,.02,9.65,.0261,.031);
            F.Box(Batch[Steel],-Jamb-.065,-Jamb+.037,-.16,.03,.11,3.12);
            F.Box(Batch[Steel],Jamb-.037,Jamb+.065,-.16,.03,.11,3.12);
            F.Box(Batch[FrameLight],-Jamb-.03,Jamb+.03,-.14,-.029,2.99,3.17);

            const double DoorBottom=2.77+0.028*(I%4);
            F.Box(Batch[Shutter],-Jamb+.055,Jamb-.055,.36,.44,DoorBottom,3.02);
            for (double H=DoorBottom+.07; H<3.0; H+=.105)
            {
                // Thin shadow edges on corrugations, entirely opaque.
                Batch[Steel].Quad(F.Point(-Jamb+.06,.354,H),F.Point(Jamb-.06,.354,H),
                                 F.Point(Jamb-.06,.354,H+.014),F.Point(-Jamb+.06,.354,H+.014));
            }
            const int32 TeamTrim=I/3%4==0 ? Trim : (I/3%4==1 ? Orange : (I/3%4==2 ? Blue : Cream));
            // Recessed number cassette and folded canopy returns. Keep the
            // opening, apron and the crew's route clear underneath.
            F.Box(Batch[TeamTrim],-HalfW+.17,HalfW-.17,-.30,-.16,3.21,3.82);
            F.Box(Batch[Steel],-.67,.67,-.328,-.29,3.29,3.84);
            F.Box(Batch[Stripe],-HalfW+.17,HalfW-.17,-.311,-.295,3.22,3.27);
            F.Box(Batch[TeamTrim],-Gallery+.12,Gallery-.12,-.83,-.8,3.97,4.10);
            for (double Side:{-1.,1.})
            {
                const double X=Side*(Jamb+.27);
                F.Box(Batch[TeamTrim],X-.15,X+.15,-.085,.01,.15,3.20);
                F.Box(Batch[RoofMetal],X-.21,X+.21,-.14,-.06,.045,.59);
                Beam(Batch[FrameLight],F.Point(X,-.73,4.1),F.Point(X,1.14,4.67),3.3);
                F.Box(Batch[Steel],X-.055,X+.055,-.18,-.07,.59,2.94);
                for (double Z:{.77,1.62,2.52})
                    F.Box(Batch[FrameLight],X-.081,X+.081,-.19,-.12,Z,Z+.055);
                for (double Y:{1.45,5.31,8.03})
                {
                    F.Box(Batch[FrameLight],X*.96-.042,X*.96+.042,Y,Y+.08,.12,3.1);
                    F.Box(Batch[TeamTrim],X*.95-.046,X*.95+.046,Y,Y+1.38,1.01,1.26);
                }
            }
            F.Box(Batch[WhiteClad],-Jamb+.10,Jamb-.10,9.54,9.63,.33,2.83);
            F.Box(Batch[TeamTrim],-Jamb+.10,Jamb-.10,9.49,9.55,1.94,2.52);
            // Ground-level stacks and upright cabinets inside the open bays;
            // a handful of low-poly silhouettes, not equipment simulators.
            {
                F.Box(Batch[FrameLight],-4.42,-3.00,2.42,3.13,.11,1.06);
                F.Box(Batch[TeamTrim],-4.43,-2.96,2.38,2.44,.33,.96);
                F.Box(Batch[Steel],2.95,4.4,3.82,4.85,.11,1.02);
                F.Box(Batch[Steel],2.95,4.4,5.00,6.03,.11,.84);
                F.Box(Batch[Steel],-3.5,3.5,3.66,3.78,2.97,3.10);
                F.Box(Batch[Stripe],-3.46,3.46,3.67,3.77,2.945,2.971);
                for (double X : {-3.75,3.75})
                    F.Box(Batch[Stripe],X-.055,X+.055,.68,2.2,.0315,.033);
                F.Box(Batch[FrameLight],-2.65,2.65,1.1,1.18,3.04,3.055);
                F.Box(Batch[FrameLight],-2.65,2.65,5.7,5.78,3.04,3.055);
            }

            // Upper commercial glazing: glazing is an opaque reflective
            // facade at broadcast distance, so it does not spawn interior
            // lighting passes or overlapping translucent volumes.
            F.Box(Batch[WhiteClad],-Gallery,Gallery,1.28,10.9,4.09,4.58);
            F.Box(Batch[DeepGlass],-Gallery,Gallery,1.24,10.81,4.57,6.58);
            // Variations come from the internal mullion bays rather than a
            // single dark opaque strip across the entire grandstand.
            for(int32 K=0;K<6;++K)
            {
                const double X=(K-3)*Gallery/3.05;
                if((I*7+K*3)%11!=0)
                    F.Box(Batch[Glass],X+.021,X+Gallery/3.05-.021,1.20,1.25,4.88,6.49);
                if((I*5+K)%4==0)
                    F.Box(Batch[Shutter],X+.026,X+Gallery/3.05-.026,1.18,1.20,6.05,6.48);
            }
            for (double H:{4.65,5.15})
                F.Box(Batch[RoofMetal],-Gallery,Gallery,.045,.085,H,H+.047);
            for(int32 K=-3;K<=3;++K)
                F.Box(Batch[FrameLight],K*Gallery/3.05-.024,K*Gallery/3.05+.024,.042,.092,4.10,5.16);
            F.Box(Batch[FrameLight],-Gallery,Gallery,1.13,1.20,4.79,4.89);
            for(int32 K=-3;K<=3;++K)
            {
                const double X=K*Gallery/3.05;
                const bool bWide=(K==-3 || K==3);
                const double W=bWide?.115:.042;
                F.Box(Batch[FrameLight],X-W,X+W,1.12,1.21,4.84,6.55);
            }
            F.Box(Batch[WhiteClad],-Gallery,Gallery,.46,11.11,6.52,6.80);
            F.Box(Batch[RoofMetal],-Gallery,Gallery,.35,11.20,6.81,6.90);
            F.Box(Batch[FrameLight],-Gallery,Gallery,.39,.50,6.41,6.55);
            F.Box(Batch[Stripe],-Gallery+.24,Gallery-.24,.37,.45,6.70,6.78);
            if(I%6==0)
            {
                F.Box(Batch[RoofMetal],-3.50,3.50,5.5,9.55,6.88,7.35);
                for(double Y:{6.0,7.2,8.4})
                    F.Box(Batch[DeepGlass],-3.1,3.1,Y,Y+.36,7.35,7.40);
            }
            // A pitched service apron between the back doors and team
            // offices, conformed to the same landscape height sampler.
            // The long compound no longer opens directly into featureless turf.
            for(int32 K=0;K<3;++K)
            {
                const double X0=-Spacing*.5+Spacing*K/3., X1=X0+Spacing/3.;
                for(int32 J=0;J<3;++J)
                {
                    const double Y0=11.0+J*4.25, Y1=Y0+4.25;
                    auto Surface=[&](double X,double Y)
                    {
                        FVector P=Track.ToUe(S+X,Front+Y,0.);
                        P.Z=Scene.Height(P.X,P.Y)+3.;
                        return P;
                    };
                    Batch[Pad].Quad(Surface(X0,Y0),Surface(X1,Y0),Surface(X1,Y1),Surface(X0,Y1));
                }
            }
            if (FMath::Abs(Track.Length-4139.087)<1. && FMath::Abs(Track.StartFinishS)<.1)
            {
                // Visual-only paddock yard behind the office row: textured
                // working pavement, painted bays, a few transporters and
                // equipment. Fully deterministic from the bay index.
                constexpr int32 NX=3, NY=5;
                const double Y0=24.6, Depth=17.5;
                auto Yard=[&](double X,double Y)
                {
                    FVector P=Track.ToUe(S+X,Front+Y,0.);
                    P.Z=Scene.Height(P.X,P.Y)+2.;
                    return P;
                };
                for(int32 K=0;K<NX;++K)
                    for(int32 J=0;J<NY;++J)
                    {
                        const double XA=-Spacing*.5+Spacing*K/NX, XB=XA+Spacing/NX;
                        const double YA=Y0+Depth*J/NY, YB=YA+Depth/NY;
                        Batch[ServiceRoad].Quad(Yard(XA,YA),Yard(XA,YB),Yard(XB,YB),Yard(XB,YA));
                    }
                // Painted bay lines on a slightly raised strip.
                for(int32 L=0;L<4;++L)
                {
                    const double X=-Spacing*.5+Spacing*(L+.5)/4.-.06;
                    for(int32 J=0;J<4;++J)
                    {
                        const double YA=Y0+1.0+J*3.9, YB=YA+3.4;
                        FVector A=Yard(X,YA),B=Yard(X,YB),C=Yard(X+.12,YB),D=Yard(X+.12,YA);
                        for(FVector* V:{&A,&B,&C,&D}) V->Z+=1.5;
                        Batch[Stripe].Quad(A,B,C,D);
                    }
                }
                if(I%4==0)
                {
                    // Transporter: trailer box with dark cab, parked along the yard.
                    const double Z=Foundation(Scene,F,3.3,Y0+13.0);
                    F.Box(Batch[ServiceRoad],-3.3,3.3,Y0+3.0,Y0+13.0,Z,0.04);
                    F.Box(Batch[WhiteClad],-2.6,2.6,Y0+4.2,Y0+13.0,.55,3.75);
                    F.Box(Batch[RoofMetal],-2.65,2.65,Y0+4.1,Y0+13.1,3.75,3.88);
                    F.Box(Batch[Stripe],-2.62,2.62,Y0+4.3,Y0+12.9,1.9,2.25);
                    F.Box(Batch[Steel],-2.2,2.2,Y0+13.1,Y0+13.2,.8,2.9);
                    F.Box(Batch[DeepGlass],-1.9,1.9,Y0+3.2,Y0+4.1,1.5,2.5);
                    F.Box(Batch[Steel],-2.2,2.2,Y0+3.2,Y0+4.1,.55,1.5);
                }
                else if(I%4==2)
                {
                    // Tyre racks and a toolbox cart rather than a vehicle.
                    for(int32 R=0;R<3;++R)
                    {
                        const double X=-2.6+R*2.6;
                        F.Box(Batch[Steel],X-.8,X+.8,Y0+4.0,Y0+5.2,.04,.12);
                        for(int32 T=0;T<4;++T)
                            F.Box(Batch[CrowdDark],X-.55,X+.55,Y0+4.2,Y0+5.0,.12+T*.32,.40+T*.32);
                    }
                    F.Box(Batch[Orange],-1.0,1.0,Y0+9.0,Y0+9.9,.04,1.0);
                }
            }
            if(I%4==1 || I%4==2)
            {
                const double Z=Foundation(Scene,F,5.40,24.0);
                F.Box(Batch[Pad],-5.40,5.40,18.45,24.28,Z,0.10);
                F.Box(Batch[WhiteClad],-5.17,5.17,19.40,24.20,.10,3.01);
                F.Box(Batch[RoofMetal],-5.37,5.37,19.28,24.40,2.99,3.13);
                for (double X : {-3.40,0.0,3.4})
                {
                    F.Box(Batch[FrameLight],X-.86,X+.86,19.27,19.41,1.10,2.46);
                    F.Box(Batch[DeepGlass],X-.78,X+.78,19.25,19.28,1.17,2.40);
                }
                F.Box(Batch[Trim],-5.29,5.29,19.29,19.42,2.78,2.92);
            }
            Scene.AddSightBarrier(F.Point(-Gallery,.37,6.90),F.Point(Gallery,.37,6.90));
            Scene.AddSightBarrier(F.Point(-Gallery,11.20,6.90),F.Point(Gallery,11.20,6.90));
        }
        VenueDigits(I+1,2,0.38,[&](double X0,double X1,double Z0,double Z1) {
            F.Box(Batch[Stripe],X0,X1,-0.352,-0.335,3.57+Z0,3.57+Z1);
        });
        Scene.AddSightBarrier(F.Point(-HalfW,-0.26,4.26),F.Point(HalfW,-0.26,4.26));
        Scene.AddSightBarrier(F.Point(-HalfW,11.2,4.26),F.Point(HalfW,11.2,4.26));
    }

    for (int32 Stand=0; Stand<2; ++Stand)
    {
        // The main-straight grandstands sit outside the right-hand wall.
        const FFixture F=At(Track,3937.0+83.0*Stand,-32.0,0.0);
        const double Base=Foundation(Scene,F,30.0,-12.0);
        F.Box(Batch[Pad],-30.2,30.2,-12.7,0.8,Base,0.12);
        for (int32 Row=0; Row<7; ++Row)
        {
            const double Y=-0.7-1.46*Row;
            const double H=0.65+0.53*Row;
            F.Box(Batch[Concrete],-29.7,29.7,Y-1.46,Y,0.12,H);
            for (int32 Wing=-1; Wing<=1; ++Wing)
            {
                const double X=Wing*19.2;
                F.Box(Batch[SeatBlue],X-8.45,X+8.45,Y-1.18,Y-0.77,H,H+0.52);
                F.Box(Batch[SeatLight],X-8.45,X+8.45,Y-0.75,Y-0.34,H,H+0.21);
                if (bPolish)
                {
                    for (int32 Seat=0; Seat<19; ++Seat)
                    {
                        const uint32 Key=static_cast<uint32>(Seat+(Wing+1)*23+Row*71+Stand*509);
                        const uint32 Pattern=(Key*1664525u+1013904223u) ^ (Key*84679u<<9u);
                        if ((Pattern>>24u)%7u>=3u) { continue; }
                        const double SX=X+(Seat-9)*0.86+0.14*((Pattern>>8u)&7u)/7.0;
                        const double SZ=0.55+0.15*((Pattern>>12u)&7u)/7.0;
                        AddSpectator(F,SX,Y,H,SZ,Pattern,.22,false);
                    }
                }
            }
        }
        for (double X : {-28.0,-14.0,0.0,14.0,28.0})
            F.Box(Batch[Steel],X-0.16,X+0.16,-11.85,-11.52,0.12,6.63);
        F.Box(Batch[bPolish?WhiteClad:Steel],-30.1,30.1,-12.14,-3.3,6.52,6.77);
        F.Box(Batch[bPolish?RoofMetal:Trim],-30.1,30.1,-3.4,-3.08,6.32,6.71);
        if(bPolish)
        {
            // The cantilevered canopy actually has depth when seen below.
            for(double X:{-28.,-14.,0.,14.,28.})
            {
                Beam(Batch[FrameLight],F.Point(X,-11.72,6.31),F.Point(X,-3.42,6.48),.042);
                Beam(Batch[FrameLight],F.Point(X,-11.72,5.41),F.Point(X,-3.44,6.44),.038);
            }
            for(double Y:{-11.9,-9.53,-7.24,-4.94,-3.50})
                F.Box(Batch[FrameLight],-30.,30.,Y-.055,Y+.055,6.42,6.58);
            F.Box(Batch[Stripe],-30.04,30.04,-3.10,-3.06,6.53,6.72);
            MainStandConcourse(F,Batch);
            // Aisles break up the seven repetitive concrete risers.
            for(double AX:{-9.55,9.55})
                for(int32 Rw=0;Rw<7;++Rw)
                {
                    const double Y=-.7-1.46*Rw, H=.65+.53*Rw;
                    F.Box(Batch[Concrete],AX-.75,AX+.75,Y-.48,Y,H-.20,H-.06);
                    F.Box(Batch[Stripe],AX-.68,AX+.68,Y-.065,Y+.012,H-.090,H-.065);
                }
        }
        if (bPolish)
        {
            for (double X=-27.0; X<=27.0; X+=6.0)
                if (FMath::Abs(FMath::Abs(X)-9.55)>1.0)
                    F.Box(Batch[Steel],X-0.09,X+0.09,-0.34,-0.18,0.12,1.22);
            for(const FVector2D& Rail:{FVector2D(-29.7,-10.4),FVector2D(-8.7,8.7),FVector2D(10.4,29.7)})
                F.Box(Batch[Steel],Rail.X,Rail.Y,-0.34,-0.18,1.17,1.23);
            for (const double X : {-19.2,0.0,19.2})
            {
                F.Box(Batch[Orange],X-8.5,X-4.5,-3.065,-3.015,6.32,6.70);
                F.Box(Batch[Blue],X-4.49,X+8.5,-3.065,-3.015,6.32,6.70);
            }
        }
        Scene.AddSightBarrier(F.Point(-30.0,-3.08,6.77),F.Point(30.0,-3.08,6.77));
        Scene.AddSightBarrier(F.Point(-30.0,-12.14,6.77),F.Point(30.0,-12.14,6.77));
    }

    const double S=Track.StartFinishS;
    const FTrackStation Station=Track.At(S);
    const FFixture Gate=At(Track,S,0.0);
    const double L=Station.WidthLeft+2.8, R=-Station.WidthRight-2.8;
    for (double Y : {L,R})
    {
        Gate.Box(Batch[Pad],-0.7,0.7,Y-0.50,Y+0.50,-0.95,0.22);
        Gate.Box(Batch[Steel],-0.33,0.33,Y-0.26,Y+0.26,-0.35,6.8);
        Gate.Box(Batch[Trim],-0.35,0.35,Y-0.28,Y+0.28,0.18,0.68);
    }
    Gate.Box(Batch[Steel],-0.56,0.56,R-0.29,L+0.29,5.65,6.95);
    Gate.Box(Batch[Trim],-0.61,0.61,R-0.18,L+0.18,6.44,6.88);
    for (int32 I=0; I<5; ++I)
    {
        const double Y=(I-2)*0.92;
        Gate.Box(Batch[Steel],-0.48,0.48,Y-0.38,Y+0.38,5.26,5.97);
        Gate.Box(Batch[Lit0+I],-0.535,-0.47,Y-0.24,Y+0.24,5.46,5.76);
        Gate.Box(Batch[Lit0+I],0.47,0.535,Y-0.24,Y+0.24,5.46,5.76);
    }
    if (bPolish) { GantryBrand(Gate,Batch); }
    else { Gate.Box(Batch[Stripe],-0.624,-0.606,-3.8,3.8,6.72,6.80); }
    // Main start/finish stripe. A checker band spans only the racing surface.
    constexpr double Tile=0.52;
    for (int32 I=0; -Station.WidthRight+I*Tile<Station.WidthLeft; ++I)
    {
        const double T=-Station.WidthRight+I*Tile;
        const double End=FMath::Min(T+Tile,Station.WidthLeft);
        const double X=I%2==0 ? -0.54 : 0.0;
        Batch[Stripe].Quad(Track.ToUe(S+X,T,0.013),Track.ToUe(S+X+0.54,T,0.013),
            Track.ToUe(S+X+0.54,End,0.013),Track.ToUe(S+X,End,0.013));
    }

    if (bPolish && !BuildMarshalPosts(Track,Scene,Batch)) { return false; }
    if (bPolish && FMath::Abs(Track.Length-4139.087)<1. && FMath::Abs(Track.StartFinishS)<.1
        && !FParse::Param(FCommandLine::Get(),TEXT("SimAppNoTracksideFurniture")))
    {
        BuildFlagPosts(Track,Scene,Batch);
        const int32 Platforms=BuildCameraPlatforms(Track,Scene,Batch);
        const int32 Props=BuildMarshalProps(Track,Scene,Batch);
        const int32 Vehicles=BuildSafetyVehicles(Track,Scene,Batch);
        const int32 Tents=BuildTracksideTents(Track,Scene,Batch);
        UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP venue trackside_props platforms=%d marshal_props=%d safety_vehicles=%d tents=%d"),
            Platforms,Props,Vehicles,Tents);
    }
    // Spectators beyond the main stands: the first-bend terrace and the fence lines (stage 1 of the
    // venue-liveliness prompt). -SimAppNoTracksideCrowd restores the empty terrace and banks for A/B.
    const bool bTracksideCrowd=bPolish && !FParse::Param(FCommandLine::Get(),TEXT("SimAppNoTracksideCrowd"));
    FCrowdOut MainCrowd{CrowdBatch,CrowdMotions,&CrowdPeople};
    TArray<FCrowdSet> CrowdSets;
    FTracksideCrowdStats CrowdStats;
    FFillOut Fill;
    TArray<FVector> TentFeet;
    FlagCloth.Reset();
    if (bPolish && FMath::Abs(Track.Length-4139.087)<1. && FMath::Abs(Track.StartFinishS)<.1)
    {
        const bool bTerrace=ApproachTerrace(Track,Scene,Batch,bTracksideCrowd ? &MainCrowd : nullptr,&CrowdStats.Seated);
        if (bTracksideCrowd) { BuildTracksideCrowd(Track,Scene,Batch,CrowdSets,CrowdStats); }
        // Stage 2: car parks and tents behind the banks, and flags that wave with the picture time.
        if (!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoBackgroundFill")))
            BuildBackgroundFill(Track,Scene,Fill,TentFeet);
        if (!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoVenueFlags")))
        {
            FlagCloth=MakeShared<FVenueFlagCloth>();
            BuildVenueFlags(Track,Scene,Batch,TentFeet,*FlagCloth);
        }
        const int32 Boards=FinalExitBoards(Track,Scene,Batch);
        UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP venue landmarks terrace=%d boards=%d covered_approaches=2"),
            int32(bTerrace),Boards);
    }
    // Grass spectator banks at the hairpin and the sweeper (docs/spectator-banks.md).
    FBankTurf BankTurf;
    if (bPolish && FMath::Abs(Track.Length-4139.087)<1. && FMath::Abs(Track.StartFinishS)<.1
        && VenueSpectatorBanks::Enabled())
    {
        const FBankStats Banks=BuildSpectatorBanks(Track,Scene,Batch,CrowdBatch,CrowdMotions,CrowdPeople,BankTurf);
        UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP spectator banks banks=%d people=%d standing=%d sitting=%d still=%d tents=%d flags=%d sheets=%d turf_triangles=%d"),
            Banks.Banks,Banks.People,Banks.Standing,Banks.Sitting,Banks.Still,Banks.Tents,Banks.Flags,Banks.Sheets,Banks.TurfTriangles);
    }

    // Fingerprint the actual fixed geometry, including all source-dependent
    // geometry and normals, before using any offline-generated replacement.
    uint32 FixedFingerprint=0;
    for (int32 I=0; I<Lit0; ++I)
    {
        const FBatch& B=Batch[I];
        FixedFingerprint=FCrc::MemCrc32(&I,sizeof(I),FixedFingerprint);
        const int32 NV=B.Vertices.Num(), NI=B.Indices.Num(), NN=B.Normals.Num();
        FixedFingerprint=FCrc::MemCrc32(&NV,sizeof(NV),FixedFingerprint);
        FixedFingerprint=FCrc::MemCrc32(&NI,sizeof(NI),FixedFingerprint);
        FixedFingerprint=FCrc::MemCrc32(&NN,sizeof(NN),FixedFingerprint);
        for (const FVector& P : B.Vertices) {
            FixedFingerprint=FCrc::MemCrc32(&P.X,sizeof(P.X),FixedFingerprint);
            FixedFingerprint=FCrc::MemCrc32(&P.Y,sizeof(P.Y),FixedFingerprint);
            FixedFingerprint=FCrc::MemCrc32(&P.Z,sizeof(P.Z),FixedFingerprint);
        }
        for (const FVector& N : B.Normals) {
            FixedFingerprint=FCrc::MemCrc32(&N.X,sizeof(N.X),FixedFingerprint);
            FixedFingerprint=FCrc::MemCrc32(&N.Y,sizeof(N.Y),FixedFingerprint);
            FixedFingerprint=FCrc::MemCrc32(&N.Z,sizeof(N.Z),FixedFingerprint);
        }
        if (NI) FixedFingerprint=FCrc::MemCrc32(B.Indices.GetData(),NI*sizeof(B.Indices[0]),FixedFingerprint);
    }
    UE_LOG(LogRaceSpectator,Display,TEXT("Facility fixed geometry fingerprint=%08x"),FixedFingerprint);
#if WITH_EDITOR
    // Offline geometry prototype only: export the fixed finish batches, excluding
    // start lights and the separately animated crowd. The live mesh is unchanged.
    if (FParse::Param(FCommandLine::Get(), TEXT("SimAppExportFacilityObj")))
    {
        FString Obj(TEXT("# Facility geometry in Unreal centimetres; finish sections exclude lights and crowd\nmtllib FacilityGeometryPrototype.mtl\n"));
        FString Mtl(TEXT("# Flat colour preview only; original UE materials must be rebound by finish ID.\n"));
        int64 Offset=1;
        for (int32 I=0; I<Lit0; ++I)
        {
            const FBatch& B=Batch[I];
            if (B.Vertices.IsEmpty()) continue;
            Obj+=FString::Printf(TEXT("g finish_%d\nusemtl finish_%d\n"),I,I);
            Mtl+=FString::Printf(TEXT("newmtl finish_%d\nKd %.6f %.6f %.6f\n\n"),I,Colors[I].R,Colors[I].G,Colors[I].B);
            for (const FVector& P : B.Vertices)
                Obj+=FString::Printf(TEXT("v %.6f %.6f %.6f\n"),P.X,P.Y,P.Z);
            for (const FVector& N : B.Normals)
                Obj+=FString::Printf(TEXT("vn %.6f %.6f %.6f\n"),N.X,N.Y,N.Z);
            if (B.Normals.Num()!=B.Vertices.Num())
            {
                UE_LOG(LogRaceSpectator,Error,TEXT("Facility geometry export: normal count mismatch in finish %d"),I);
                return false;
            }
            for (int32 J=0; J+2<B.Indices.Num(); J+=3)
            {
                const int64 A=Offset+B.Indices[J], C=Offset+B.Indices[J+1], D=Offset+B.Indices[J+2];
                Obj+=FString::Printf(TEXT("f %lld//%lld %lld//%lld %lld//%lld\n"),A,A,C,C,D,D);
            }
            Offset+=B.Vertices.Num();
        }
        const FString Path=FPaths::Combine(FPaths::ProjectSavedDir(),TEXT("FacilityGeometryPrototype.obj"));
        const FString MtlPath=FPaths::Combine(FPaths::ProjectSavedDir(),TEXT("FacilityGeometryPrototype.mtl"));
        const bool bSaved=FFileHelper::SaveStringToFile(Obj,*Path,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM)
            && FFileHelper::SaveStringToFile(Mtl,*MtlPath,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
        UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP facility geometry prototype saved=%d path=%s vertices=%lld"),int32(bSaved),*Path,Offset-1);
    }
#endif
    FActorSpawnParameters Params;
    Params.Name=TEXT("AoyamaFacilities");
    AActor* Actor=World->SpawnActor<AActor>(AActor::StaticClass(),FTransform::Identity,Params);
    if (!Actor) { return false; }
    UProceduralMeshComponent* Mesh=NewObject<UProceduralMeshComponent>(Actor,TEXT("Facilities"));
    Actor->SetRootComponent(Mesh);
    Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    Mesh->RegisterComponent();
    UStaticMeshComponent* StaticPrototype=nullptr;
    if (FParse::Param(FCommandLine::Get(),TEXT("SimAppFacilityStaticPrototype")))
    {
        UStaticMesh* Asset=LoadObject<UStaticMesh>(nullptr,TEXT("/Game/FacilityPrototype/FacilityGeometryCorrected/StaticMeshes/FacilityGeometryCorrected.FacilityGeometryCorrected"));
        if (Asset)
        {
            UE_LOG(LogRaceSpectator,Display,TEXT("Facility prototype asset triangles=%u slots=%d bounds=%s"),Asset->GetNumTriangles(0),Asset->GetStaticMaterials().Num(),*Asset->GetBounds().GetBox().ToString());
            const FStaticMeshRenderData* RenderData=Asset->GetRenderData();
            const Nanite::FResources* NaniteData=RenderData ? RenderData->NaniteResourcesPtr.Get() : nullptr;
            UE_LOG(LogRaceSpectator,Display,TEXT("Facility prototype Nanite root_pages=%u"),NaniteData ? NaniteData->NumRootPages : 0);
            StaticPrototype=NewObject<UStaticMeshComponent>(Actor,TEXT("FacilityStaticPrototype"));
            StaticPrototype->SetStaticMesh(Asset);
            StaticPrototype->SetupAttachment(Mesh);
            StaticPrototype->SetCollisionEnabled(ECollisionEnabled::NoCollision);
            StaticPrototype->RegisterComponent();
        }
    }
    LightMaterials.Reset();
    LastRedCount=INDEX_NONE;
    for (int32 I=0; I<Finishes; ++I)
    {
        const FBatch& B=Batch[I];
        if (B.Vertices.IsEmpty()) { continue; }
        if (!StaticPrototype || I>=Lit0)
            Mesh->CreateMeshSection_LinearColor(I,B.Vertices,B.Indices,B.Normals,{}, {},{},false);
        UMaterialInterface* Surface=I==ServiceRoad
            ? LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/Aoyama/M_AoyamaSurface.M_AoyamaSurface")) : nullptr;
        // Painted cladding/metal uses the painted weathering mode; concrete,
        // plaster, seats and interior walls use the concrete mode. Glass and
        // emissive lamp lenses keep the flat master.
        const bool bPainted = I==Steel || I==Trim || I==Shutter || I==SeatLight
            || I==SeatBlue || I==Stripe || I==Orange || I==Blue || I==Cream || I==WhiteClad
            || I==RoofMetal || I==FrameLight;
        const bool bStructure = Structure && I!=ServiceRoad && I!=Glass && I!=DeepGlass
            && I!=CrowdDark && I!=CrowdLight && I!=Skin && I<Lit0;
        UMaterialInterface* Base = I==ServiceRoad ? (Surface ? Surface : Master)
            : (bStructure ? Structure : Master);
        UMaterialInstanceDynamic* M=UMaterialInstanceDynamic::Create(Base,Mesh);
        M->SetVectorParameterValue(TEXT("BaseColor"),Colors[I]);
        if (I==ServiceRoad && Surface) { M->SetScalarParameterValue(TEXT("SurfaceKind"),8.0f); }
        float Roughness = (I==Glass || I==DeepGlass) ? 0.29f : (I==RoofMetal ? 0.64f : 0.88f);
        if (bStructure)
        {
            static const float Tuned[Finishes] = {
                0.92f, 0.90f, 0.62f, 0.29f, 0.70f, 0.58f, 0.78f, 0.78f, 0.72f, 0.72f, 0.72f, 0.72f,
                0.88f, 0.88f, 0.88f, 0.74f, 0.62f, 0.66f, 0.29f, 0.90f, 0.88f};
            Roughness = Tuned[I];
            M->SetScalarParameterValue(TEXT("Mode"), bPainted ? 1.0f : 0.0f);
            M->SetScalarParameterValue(TEXT("Weather"), 1.0f);
        }
        M->SetScalarParameterValue(TEXT("Roughness"),Roughness);
        M->SetScalarParameterValue(TEXT("Metallic"),0.0f);
        Mesh->SetMaterial(I,M);
        if (StaticPrototype && I<Lit0)
        {
            const int32 Slot=StaticPrototype->GetMaterialIndex(FName(*FString::Printf(TEXT("finish_%d"),I)));
            if (Slot!=INDEX_NONE) StaticPrototype->SetMaterial(Slot,M);
        }
        if (I>=Lit0) { LightMaterials.Add(M); }
    }
    if (!BankTurf.V.IsEmpty())
    {
        // The banks' own turf, in the terrain's ground material (section index after the finishes).
        Mesh->CreateMeshSection_LinearColor(Finishes,BankTurf.V,BankTurf.Tri,BankTurf.Normal,BankTurf.UV,BankTurf.Color,{},false);
        UMaterialInterface* Ground=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_AoyamaGround.M_AoyamaGround"));
        UMaterialInstanceDynamic* M=UMaterialInstanceDynamic::Create(Ground ? Ground : Master,Mesh);
        if (Ground) { M->SetScalarParameterValue(TEXT("MownEnabled"),0.0f); }
        else
        {
            M->SetVectorParameterValue(TEXT("BaseColor"),FLinearColor(.058f,.090f,.028f));
            M->SetScalarParameterValue(TEXT("Roughness"),.98f);
        }
        Mesh->SetMaterial(Finishes,M);
    }
    UVenueCrowdAnimation* Crowd=NewObject<UVenueCrowdAnimation>(Actor,TEXT("CrowdAnimation"));
    CrowdAnimation=Crowd;
    UVenueCrowdMesh* CrowdMesh=NewObject<UVenueCrowdMesh>(Actor,TEXT("Crowd"));
    CrowdMesh->SetupAttachment(Mesh);
    CrowdMesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    Crowd->SetMesh(CrowdMesh);
    Crowd->SetPeople(CrowdPeople);
    for (int32 I=0; I<Finishes; ++I)
    {
        const FBatch& B=CrowdBatch[I];
        if (B.Vertices.IsEmpty()) continue;
        CrowdMesh->AddSection(I,B.Indices,B.Vertices,B.Normals);
        UMaterialInstanceDynamic* M=UMaterialInstanceDynamic::Create(Master,CrowdMesh);
        M->SetVectorParameterValue(TEXT("BaseColor"),Colors[I]);
        M->SetScalarParameterValue(TEXT("Roughness"),0.88f);
        M->SetScalarParameterValue(TEXT("Metallic"),0.0f);
        CrowdMesh->SetMaterial(I,M);
        Crowd->AddSection(I,B.Vertices,B.Normals,CrowdMotions[I]);
    }
    CrowdMesh->SetMotionBounds(Crowd->GetConservativeLocalBounds());
    CrowdMesh->RegisterComponent();
    Crowd->RegisterComponent();
    // One mesh and animation per trackside zone, sharing the crowd materials.
    TracksideCrowds.Reset();
    if (!CrowdSets.IsEmpty())
    {
        TArray<UMaterialInstanceDynamic*> CrowdMaterials;
        CrowdMaterials.Init(nullptr,Finishes);
        for (int32 Z=0; Z<CrowdSets.Num(); ++Z)
        {
            const FCrowdSet& Set=CrowdSets[Z];
            if (Set.People.IsEmpty()) { continue; }
            UVenueCrowdAnimation* ZoneCrowd=NewObject<UVenueCrowdAnimation>(Actor,*FString::Printf(TEXT("TracksideCrowdAnimation%d"),Z));
            UVenueCrowdMesh* ZoneMesh=NewObject<UVenueCrowdMesh>(Actor,*FString::Printf(TEXT("TracksideCrowd%d"),Z));
            ZoneMesh->SetupAttachment(Mesh);
            ZoneMesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
            ZoneMesh->SetCastShadow(false);
            ZoneCrowd->SetMesh(ZoneMesh);
            ZoneCrowd->SetPeople(Set.People);
            for (int32 I=0; I<Finishes; ++I)
            {
                const FBatch& B=Set.Batch[I];
                if (B.Vertices.IsEmpty()) continue;
                if (!CrowdMaterials[I])
                {
                    CrowdMaterials[I]=UMaterialInstanceDynamic::Create(Master,Actor);
                    CrowdMaterials[I]->SetVectorParameterValue(TEXT("BaseColor"),Colors[I]);
                    CrowdMaterials[I]->SetScalarParameterValue(TEXT("Roughness"),0.88f);
                    CrowdMaterials[I]->SetScalarParameterValue(TEXT("Metallic"),0.0f);
                }
                ZoneMesh->AddSection(I,B.Indices,B.Vertices,B.Normals);
                ZoneMesh->SetMaterial(I,CrowdMaterials[I]);
                ZoneCrowd->AddSection(I,B.Vertices,B.Normals,Set.Motions[I]);
            }
            ZoneMesh->SetMotionBounds(ZoneCrowd->GetConservativeLocalBounds());
            ZoneMesh->RegisterComponent();
            ZoneCrowd->RegisterComponent();
            TracksideCrowds.Add({ZoneCrowd,ZoneMesh,false});
        }
    }
    // Car parks and tents: one culled component, shadows on (they sit in the open).
    {
        int32 FillTriangles=0;
        UProceduralMeshComponent* FillMesh=nullptr;
        int32 FillSection=0;
        const auto AddFill=[&](const FBatch& B,const FLinearColor& Color,float Roughness)
        {
            if (B.Vertices.IsEmpty()) { return; }
            if (!FillMesh)
            {
                FillMesh=NewObject<UProceduralMeshComponent>(Actor,TEXT("BackgroundFill"));
                FillMesh->SetupAttachment(Mesh);
                FillMesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
                FillMesh->SetCullDistance(120000.0f);
                FillMesh->RegisterComponent();
            }
            FillMesh->CreateMeshSection_LinearColor(FillSection,B.Vertices,B.Indices,B.Normals,{},{},{},false);
            UMaterialInstanceDynamic* M=UMaterialInstanceDynamic::Create(Master,FillMesh);
            M->SetVectorParameterValue(TEXT("BaseColor"),Color);
            M->SetScalarParameterValue(TEXT("Roughness"),Roughness);
            M->SetScalarParameterValue(TEXT("Metallic"),0.0f);
            FillMesh->SetMaterial(FillSection,M);
            FillTriangles+=B.Indices.Num()/3;
            ++FillSection;
        };
        for (int32 I=0; I<ParkedPaints; ++I) { AddFill(Fill.Paint[I],ParkedPaint[I],0.32f); }
        AddFill(Fill.Glass,FLinearColor(0.012f,0.016f,0.02f),0.12f);
        AddFill(Fill.Canvas,FLinearColor(0.66f,0.66f,0.63f),0.85f);
        AddFill(Fill.CanvasAccent,Colors[Orange],0.85f);
        AddFill(Fill.Poles,FLinearColor(0.03f,0.03f,0.032f),0.7f);
        UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP venue background fill cars=%d tents=%d skipped_ground=%d skipped_bank=%d triangles=%d"),
            Fill.Cars,Fill.Tents,Fill.SkippedGround,Fill.SkippedBank,FillTriangles);
    }
    // Flags: one dynamic mesh, posed in UpdateCrowd while on screen.
    FlagMesh.Reset();
    bFlagsPosed=false;
    if (FlagCloth.IsValid() && !FlagCloth->Flags.IsEmpty())
    {
        UVenueCrowdMesh* Flags=NewObject<UVenueCrowdMesh>(Actor,TEXT("VenueFlags"));
        Flags->SetupAttachment(Mesh);
        Flags->SetCollisionEnabled(ECollisionEnabled::NoCollision);
        FBox Bounds(ForceInit);
        for (int32 I=0; I<FlagCloth->Sections.Num(); ++I)
        {
            Flags->AddSection(I,FlagCloth->Indices[I],FlagCloth->RestPositions[I],FlagCloth->RestNormals[I]);
            UMaterialInstanceDynamic* M=UMaterialInstanceDynamic::Create(Master,Flags);
            M->SetVectorParameterValue(TEXT("BaseColor"),Colors[FlagCloth->Sections[I]]);
            M->SetScalarParameterValue(TEXT("Roughness"),0.9f);
            M->SetScalarParameterValue(TEXT("Metallic"),0.0f);
            Flags->SetMaterial(I,M);
            for (const FVector& P : FlagCloth->RestPositions[I]) { Bounds+=P; }
        }
        Flags->SetMotionBounds(Bounds.ExpandBy(150.0));
        Flags->RegisterComponent();
        FlagMesh=Flags;
    }
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP venue flags=%d"),FlagCloth.IsValid() ? FlagCount(*FlagCloth) : 0);
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP venue trackside crowd enabled=%d zones=%d standing=%d terrace_seated=%d skipped_ground=%d components=%d"),
        bTracksideCrowd ? 1 : 0,CrowdStats.Zones,CrowdStats.Standing,CrowdStats.Seated,CrowdStats.SkippedGround,TracksideCrowds.Num());
    // Staff working in the Aoyama paddock yard, which only the polished venue builds.
    if (bPolish && FMath::Abs(Track.Length-4139.087)<1. && FMath::Abs(Track.StartFinishS)<.1
        && !FParse::Param(FCommandLine::Get(),TEXT("SimAppNoPaddockActivity")))
    {
        UVenuePaddockActivity* Paddock=NewObject<UVenuePaddockActivity>(Actor,TEXT("PaddockActivity"));
        Paddock->RegisterComponent();
        Paddock->Build(Track,Scene,Mesh,Master);
        PaddockActivity=Paddock;
    }
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP venue facilities boxes=%d grandstands=2 gantry_s=%.3f"),
        static_cast<int32>(Boxes),S);
    return true;
}
