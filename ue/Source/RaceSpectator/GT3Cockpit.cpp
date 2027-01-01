#include "GT3Cockpit.h"
#include "DriverQaOptions.h"
#include "OfficialDriverRuntime.h"
#include "SimAppOptions.h"
#include "RaceRoster.h"
#include "GT3ShiftLamps.h"
#if !UE_BUILD_SHIPPING && WITH_EDITOR
void ReportCC0PrivateLOD();
#endif
bool ApplyCC0RecordedPedals(FCC0DriverReplayDiagnostic& Replay,double Brake,double Gas,int64 Frame,double Alpha);
bool ConfigureCC0GT3TeamPreview(FCC0DriverReplayDiagnostic&,UStaticMeshComponent*,const FVector&,int32);
FVector CC0GT3TeamPoint(FCC0DriverReplayDiagnostic&,const FVector&);
bool ApplyCC0GT3TeamMotion(FCC0DriverReplayDiagnostic&,double,double,const FQuat&,double,int32,double,int64,double);
#if !UE_BUILD_SHIPPING
void ReadHumanDriverWristQA(const FHumanDriverV2& Driver,double (&Out)[8]);
#endif
#include "DriverPlayback.h"
#include "HumanDriverMotion.h"
#include "SimRecording.h"
#include "SimCoords.h"
#include "TrackMesh.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "Engine/SkeletalMesh.h"
#include "Components/PoseableMeshComponent.h"
#if !UE_BUILD_SHIPPING
#include "Rendering/SkeletalMeshRenderData.h"
#include "SkeletalRenderPublic.h"
#include "HumanDriverV2QA.h"
#if WITH_EDITOR
#include "MeshDescription.h"
#include "StaticMeshAttributes.h"
#include "Serialization/BufferArchive.h"
#include "Misc/Paths.h"
#include "Misc/CommandLine.h"
#endif
#endif
#include "StaticMeshResources.h"
#include "Engine/StaticMeshActor.h"
#include "Engine/World.h"
#include "Materials/MaterialInterface.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Math/RotationMatrix.h"
#include "Misc/FileHelper.h"
#include "ProceduralMeshComponent.h"

namespace
{
    #include "GT3CabinShapes.inl"
    #include "GT3CabinControls.inl"
#if !UE_BUILD_SHIPPING && WITH_EDITOR
    #include "GT3RidgeMesaAdjustedPaddleCandidate.inl"
    #include "GT3FlareAdjustedPaddleCandidate.inl"
    #include "GT3RidgeMesaAdjustedPaddlePlayback.inl"
    #include "GT3FlareInteriorHelpers.inl"
    #include "GT3CrestCC0VerifiedGeometryHelpers.inl"
    #include "GT3RidgeMesaMountedSupports.inl"
    template<int32 NV,int32 NI> void AppendGT3PairSupport(FShape& S,const FVector (&V)[NV],const int32 (&Indices)[NI],FColor Material)
    {
        static_assert(NI%3==0);
        TArray<FVector> Normal;Normal.Init(FVector::ZeroVector,NV);
        for(int32 I=0;I<NI;I+=3)
        {
            const int32 A=Indices[I],B=Indices[I+1],C=Indices[I+2];
            const FVector N=(V[B]-V[A]).Cross(V[C]-V[A]);
            Normal[A]+=N;Normal[B]+=N;Normal[C]+=N;
        }
        const int32 Start=S.P.Num();
        for(int32 I=0;I<NV;++I)S.Point(V[I],Normal[I].GetSafeNormal(),Material);
        for(int32 I=0;I<NI;I+=3)S.Face(Start+Indices[I],Start+Indices[I+1],Start+Indices[I+2]);
    }
    template<typename T> void AppendGT3PairSupports(FShape& S,int32 Style,T&& Mark,FColor Cloth,FColor Metal,FColor Carbon)
    {
#define PAIR_SUPPORT(StyleId,Part,Mat) AppendGT3PairSupport(S,GT3Style##StyleId##Part##Vertices,GT3Style##StyleId##Part##Indices,Mat)
#define PAIR_SUPPORTS(StyleId) \
        Mark(TEXT("pair_cushion"));PAIR_SUPPORT(StyleId,Cushion,Cloth); \
        Mark(TEXT("pair_back"));PAIR_SUPPORT(StyleId,Back,Cloth); \
        Mark(TEXT("pair_seat_rails"));PAIR_SUPPORT(StyleId,SeatRails,Metal); \
        Mark(TEXT("pair_tray_rails"));PAIR_SUPPORT(StyleId,TrayRails,Metal); \
        Mark(TEXT("pair_tray_plate"));PAIR_SUPPORT(StyleId,TrayPlate,Carbon); \
        Mark(TEXT("pair_pedal_mounts"));PAIR_SUPPORT(StyleId,PedalMounts,Metal)
        if(Style==2){PAIR_SUPPORTS(2);}else if(Style==3){PAIR_SUPPORTS(3);}
#undef PAIR_SUPPORTS
#undef PAIR_SUPPORT
    }
#endif
#if !UE_BUILD_SHIPPING && WITH_EDITOR
    // Explicit Development-only structural fit export. Exact source triangles
    // use the same actor frame and candidate procedural geometry as the rig.
    struct FGT3FitExport
    {
        FBufferArchive Data;
        int32 Sections=0;int64 CountAt=0;FBox Near;
        void Point(const FVector& V){float X0=float(V.X),Y0=float(V.Y),Z0=float(V.Z);Data<<X0;Data<<Y0;Data<<Z0;}
        void Begin(int32 Style,const FVector& H,const FVector& W,const FVector& Adult,const FVector& Scale,double ForwardExtent=115.)
        {
            uint32 Magic=0x54463347,Version=1;Data<<Magic;Data<<Version;Data<<Style;Point(H);Point(W);Point(Adult);Point(Scale);
            CountAt=Data.Tell();int32 Zero=0;Data<<Zero;
            Near=FBox(Adult-FVector(75.,59.,40.),Adult+FVector(ForwardExtent,59.,120.));
        }
        void WriteSection(FString Name,const TArray<FVector>& Vertices)
        {
            Data<<Name;int32 Count=Vertices.Num()/3;Data<<Count;for(const FVector& V:Vertices)Point(V);++Sections;
        }
        void Static(FString Name,UStaticMeshComponent* Part,const FTransform& Frame)
        {
            if(!Part||!Part->GetStaticMesh())return;
            const auto* Desc=Part->GetStaticMesh()->GetMeshDescription(0);if(!Desc)return;
            const FStaticMeshConstAttributes Attr(*Desc);const auto Positions=Attr.GetVertexPositions();const FTransform T=Part->GetComponentTransform();
            TArray<FVector> Vertices;
            for(const FTriangleID Id:Desc->Triangles().GetElementIDs())
            {
                const auto Indices=Desc->GetTriangleVertices(Id);if(Indices.Num()!=3)continue;
                FVector Points[3];FBox Box(ForceInit);
                for(int32 I0=0;I0<3;++I0){Points[I0]=Frame.InverseTransformPosition(T.TransformPosition(FVector(Positions[Indices[I0]])));Box+=Points[I0];}
                if(Box.Intersect(Near))Vertices.Append(Points,3);
            }
            WriteSection(MoveTemp(Name),Vertices);
        }
        void Shape(FString Name,const FShape& Mesh,const FVector& Offset=FVector::ZeroVector)
        {
            TArray<FVector> Vertices;Vertices.Reserve(Mesh.I.Num());for(int32 I0:Mesh.I)Vertices.Add(Mesh.P[I0]+Offset);
            WriteSection(MoveTemp(Name),Vertices);
        }
        bool Finish(const FString& Path)
        {
            const int64 End=Data.Tell();Data.Seek(CountAt);Data<<Sections;Data.Seek(End);return FFileHelper::SaveArrayToFile(Data,*Path);
        }
    };
#endif
}

// Context for a field of GT3 cabins: share the immutable materials and
// mesh-envelope caches; each seat owns its own installed components.
struct FGT3Cockpit::FBindContext
{
    const TArray<TArray<TWeakObjectPtr<AActor>>>& Actors;
    TArray<FSeat>& Seats;
    UMaterialInterface *Mat,*ScreenMat;
    USkeletalMesh* HumanAsset;
    bool bTrim,bGearScreen,bDriverFigureV2,bOfficialTeam;
    TMap<const UStaticMesh*,FCabinEnvelope>& Envelopes;
    TMap<const UStaticMesh*,TPair<double,int32>>& HeadFits;
    int32 &Bound,&DashBound,&StayFeet,&TrimBound,&GearDiscs;
    int32 (&RearBound)[5];
    double &MinConsoleGap,&MinBootPedalGap,&MinShoeHeelGap,&MinRimDashGap,&MinConsoleDashGap,&MinInstrumentSightGap;
#if !UE_BUILD_SHIPPING && WITH_EDITOR
    TSet<int32>& FitStyles;
    FString &FitBase,&CC0Sample,&PaddleSourceOut;
    bool bCC0Requested;
    bool &bCC0Consumed,&bPaddleSourceConsumed;
    bool bFitPoseOnly,bFlareLong,bPairProbe,bFlareProbe;
    USkeletalMesh* PairAsset;
#endif
    void BindSeat(int32 Car)
    {
        UStaticMeshComponent *Seat=nullptr,*Wheel=nullptr,*Display=nullptr,*Harness=nullptr,*Cage=nullptr,*TubDash=nullptr,*Liner=nullptr,*Canopy=nullptr,*FloorMesh=nullptr;
        for(const auto& W : Actors[Car])
        {
            auto* Actor=Cast<AStaticMeshActor>(W.Get());
            auto* C=Actor ? Actor->GetStaticMeshComponent() : nullptr;
            const UStaticMesh* M=C ? C->GetStaticMesh() : nullptr;
            if(!M) {continue;}
            if(M->GetFName()==TEXT("cockpit_seat")) {Seat=C;}
            else if(M->GetFName()==TEXT("steering_wheel")) {Wheel=C;}
            else if(M->GetFName()==TEXT("dash_display")) {Display=C;}
            else if(M->GetFName()==TEXT("seat_harness")) {Harness=C;}
            else if(M->GetFName()==TEXT("roll_cage")) {Cage=C;}
            else if(M->GetFName()==TEXT("cockpit_liner")) {Liner=C;}
            else if(M->GetFName()==TEXT("glass")) {Canopy=C;}
            else if(M->GetFName()==TEXT("cockpit_dash")) {TubDash=C;}
            else if(M->GetFName()==TEXT("cockpit_floor")) {FloorMesh=C;}
        }
        if(!Seat || !Wheel || !Display) {return;}
        const FBox SB=Seat->GetStaticMesh()->GetBoundingBox(), WB=Wheel->GetStaticMesh()->GetBoundingBox();
        const FBox DB=Display->GetStaticMesh()->GetBoundingBox();
        if(!SB.IsValid || !WB.IsValid || !DB.IsValid) {return;}
        auto& A=Seats[Car];
        // Bind runs before wheelbase replay scaling. The hidden seat owns
        // every live cabin mesh, but its placeholder asset has no inverse
        // wheelbase correction. The cage and glass *do* have it. Match their
        // actual exported frame once; do not stretch the driver with the car.
        if(Cage && Canopy)
        {
            const FVector Frame=Cage->GetComponentScale();
            if(Frame.X>0. && Frame.Y>0. && Frame.Equals(Canopy->GetComponentScale(),.0001))
            {
                A.Cage=Cage; A.Canopy=Canopy; A.Seat=Seat;
                A.CameraX=Frame.X/Frame.Y;
                Seat->SetWorldScale3D(Frame);
            }
        }
        A.Wheel=FVector(DB.GetCenter().X-10.,WB.GetCenter().Y,DB.GetCenter().Z+1.5);
        A.Sign=A.Wheel.Y<0 ? -1. : 1.;
        A.Hip=FVector(FMath::Clamp(SB.Min.X+19.,A.Wheel.X-47.,A.Wheel.X-37.),A.Wheel.Y,SB.Min.Z+10.5);
        const UStaticMesh* RoofMesh=Canopy?Canopy->GetStaticMesh():nullptr;
        if(!Envelopes.Contains(RoofMesh)) Envelopes.Emplace(RoofMesh,FCabinEnvelope(RoofMesh));
        const auto& Envelope=Envelopes.FindChecked(RoofMesh);
        struct FSweepFit { double Limit=1000.; int32 SampleCount=0; };
        auto MeasureHead=[&](const FVector& Hip)
        {
            FSweepFit Fit;
            const double CenterX=Hip.X-3.2;
            constexpr double Step=1.75, Pad=Step*.72;
            const double X0=HeadForeMin-HeadRadius-Pad, X1=HeadForeMax+HeadRadius+Pad;
            const double Y1=HeadSideMax+HeadRadius+Pad;
            for(double DX=X0;DX<=X1+Step*.9;DX+=Step)
            for(double DY=-Y1;DY<=Y1+Step*.9;DY+=Step)
            {
                const double A0=FMath::Max(0.,FMath::Max(HeadForeMin-DX,DX-HeadForeMax)-Pad);
                const double B0=FMath::Max(0.,FMath::Abs(DY)-HeadSideMax-Pad);
                const double R2=A0*A0+B0*B0;
                if(R2>HeadRadius*HeadRadius) continue;
                const double Top=Envelope.Height(CenterX+DX,Hip.Y+DY);
                if(Top<=-500.) continue;
                const double H=FMath::Sqrt(HeadRadius*HeadRadius-R2);
                Fit.Limit=FMath::Min(Fit.Limit,Top-H);
                ++Fit.SampleCount;
            }
            return Fit;
        };
        // Fit the seat and whole occupant to the roof, not a tiny helmet or
        // a detached head. Movement continues about the fitted seat pose.
        const double InitialHipZ=A.Hip.Z;
        FSweepFit Fit;
        // The model's meshes share the same anchors for all liveries.
        if(const auto* Saved=HeadFits.Find(RoofMesh))
        {
            Fit.Limit=Saved->Key; Fit.SampleCount=Saved->Value;
        }
        else
        {
            Fit=MeasureHead(A.Hip);
            HeadFits.Emplace(RoofMesh,TPair<double,int32>(Fit.Limit,Fit.SampleCount));
        }
        if(Fit.SampleCount<200 && Canopy)
        {
            const FBox Bounds=Canopy->GetStaticMesh()->GetBoundingBox();
            if(Bounds.IsValid) Fit.Limit=FMath::Min(Fit.Limit,Bounds.Max.Z-HeadRadius-5.5);
        }
        if(Fit.Limit>900.) Fit.Limit=103.0;
        A.HeadLimit=Fit.Limit-RoofAir;
        A.SeatDrop=FMath::Max(0.,A.Hip.Z+HeadStand+HeadHeave-A.HeadLimit);
        A.HeadFitSamples=Fit.SampleCount;
        A.Hip.Z-=A.SeatDrop;
        A.HeadFitGap=Fit.Limit-(A.Hip.Z+HeadStand+HeadHeave);
        A.OriginalHeadFitGap=Fit.Limit-(FMath::Min(InitialHipZ+34.0,103.7)+HeadHeave);
        // Match the 992 wheel/column to its compact seat-to-windscreen
        // package. The seat stays where it passed the roof/hip fit audit.
        const bool bPorsche=Seat->GetStaticMesh()->GetPathName().Contains(TEXT("gt_grid_flare"));
        if(bPorsche) A.Wheel.X-=11.;
        const auto H=A.Hip, W=A.Wheel;
        const FVector Root=W-ColumnAxis*1.2, Base=IgnitionBox(W);
        const FQuat Pitch(FVector::RightVector,-0.28);
        const FString Asset=Seat->GetStaticMesh()->GetPathName();
        A.Style=Asset.Contains(TEXT("gt_grid_crest")) ? 0 : Asset.Contains(TEXT("gt_grid_flare")) ? 1 :
            Asset.Contains(TEXT("gt_grid_ridge")) ? 2 : Asset.Contains(TEXT("gt_grid_mesa")) ? 3 :
            Asset.Contains(TEXT("gt_grid_ion")) ? 4 : INDEX_NONE;
        const bool bMesa=A.Style==3, bIon=A.Style==4;
        const bool bCrest=A.Style==0 || bMesa, bFlare=A.Style==1 || bIon, bRidge=A.Style==2;
        const bool bCoachCrest=A.Style==0;
        // Measured adult Crest reference only. Verify imported rig axis/unit and
        // actual cooked wheel anchor before replacing the old seat-contact parts.
        FVector AdultH=W+FVector(-37.,0.,-54.2281923),MountedW=W;
        bool bPair=false,bFlareCandidate=false;
        const auto MatchesBox=[](const UStaticMeshComponent* C,const FVector& Min,const FVector& Max)
        {
            if(!C || !C->GetStaticMesh())return false;
            const auto B=C->GetStaticMesh()->GetBoundingBox();return B.IsValid && B.Min.Equals(Min,.50) && B.Max.Equals(Max,.50);
        };
        const auto SameFrame=[&](const UStaticMeshComponent* C)
        {
            if(!C)return false;
            const FTransform& T=C->GetComponentTransform();const auto& M=Seat->GetComponentTransform();
            return !T.ContainsNaN() && !M.ContainsNaN() && T.GetLocation().Equals(M.GetLocation(),.50)
                && T.GetRotation().AngularDistance(M.GetRotation())<FMath::DegreesToRadians(.30)
                && T.GetScale3D().Equals(M.GetScale3D(),.001);
        };
        // UE Interchange mirrors glTF source Y exactly. Nanite asset bounds are
        // conservative; full MeshDescription confirmed the retained cage matches
        // the source triangles to 0.000009 cm. Keep exact actual asset bounds.
        const bool bCrestFrame=bDriverFigureV2 && bCoachCrest && H.Equals(FVector(-41.,-28.495,71.415),.50)
            && W.Equals(FVector(-4.,-28.495,88.5),.50)
            && AdultH.Equals(FVector(-41.,-28.495,34.2718),.50)
            && MatchesBox(Seat,FVector(-39.3037,-46.995,70.25),FVector(8.2,-9.995,119.5511))
            && MatchesBox(Wheel,FVector(-10.3988,-41.3777,77.2588),FVector(18.6612,-15.6123,100.7412))
            && MatchesBox(Display,FVector(3.2250,-38.4950,83.3292),FVector(8.7750,-18.4950,90.6708))
            && MatchesBox(Canopy,FVector(-203.,-83.1928,72.1727),FVector(47.957,83.1928,125.066))
            && MatchesBox(Cage,FVector(-142.8754,-48.0529,73.),FVector(37.0164,50.2801,120.9153))
            && MatchesBox(FloorMesh,FVector(-75.,-63.9,10.2),FVector(45.,63.9,10.2))
            && SameFrame(Cage) && SameFrame(Canopy);
#if !UE_BUILD_SHIPPING && WITH_EDITOR
        const bool bCC0FrameRequest=bCC0Requested&&!bCC0Consumed&&bCoachCrest&&FitBase.IsEmpty();
        const bool bPaddleSourceFrame=!PaddleSourceOut.IsEmpty()&&!bPaddleSourceConsumed&&bCoachCrest&&FitBase.IsEmpty();
        const bool bCC0ExactFrame=(bCC0FrameRequest||bPaddleSourceFrame)&&
            H.Equals(CrestCC0OldH[0].Decode(),.0005)&&W.Equals(CrestCC0OldW[0].Decode(),.0005)&&
            AdultH.Equals(FVector(-41.,-28.494998931884766,34.27180480957031),.0005)&&
            Seat->GetComponentScale().Equals(FVector(1.0456273555755615,1.,1.),.0005)&&
            MatchesBox(Seat,FVector(-39.3037,-46.995,70.25),FVector(8.2,-9.995,119.5511))&&
            MatchesBox(Wheel,FVector(-10.3988,-41.3777,77.2588),FVector(18.6612,-15.6123,100.7412))&&
            MatchesBox(Display,FVector(3.2250,-38.4950,83.3292),FVector(8.7750,-18.4950,90.6708))&&
            MatchesBox(Canopy,FVector(-203.,-83.1928,72.1727),FVector(47.957,83.1928,125.066))&&
            MatchesBox(FloorMesh,FVector(-75.,-63.9,10.2),FVector(45.,63.9,10.2))&&
            SameFrame(Cage)&&SameFrame(Canopy)&&
            CrestCC0StaticFingerprint(Cage,Seat->GetComponentTransform(),4848,0x3a4d9ddc4dd92989ull)&&
            CrestCC0StaticFingerprint(Canopy,Seat->GetComponentTransform(),10080,0x7a19d4ec52767330ull);
        const bool bCC0SourceFrame=bCC0FrameRequest&&bCC0ExactFrame;
        const bool bCapturePaddleSource=bPaddleSourceFrame&&bCC0ExactFrame;
#else
        constexpr bool bCC0SourceFrame=false,bCapturePaddleSource=false;
#endif
#if !UE_BUILD_SHIPPING
        // Explicit, single-specimen fit probe: exact imported reference skeleton
        // and actual wheel-fit cage/glass CPU triangles, even on safe fallback.
        if(bDriverFigureV2 && bCoachCrest && Car==0 && HumanAsset)
        {
            FString Probe;
            if(DriverQaOptions::GT3CockpitReport().Read(Probe))
            {
                FString BonesCsv=TEXT("name,parent,x_cm,y_cm,z_cm,sx,sy,sz\n");
                const auto& Ref=HumanAsset->GetRefSkeleton();const auto& Local=Ref.GetRefBonePose();
                TArray<FTransform> Comp;Comp.SetNum(Local.Num());
                for(int32 I=0;I<Local.Num();++I)
                {
                    const int32 ParentIndex=Ref.GetParentIndex(I);Comp[I]=ParentIndex==INDEX_NONE?Local[I]:Local[I]*Comp[ParentIndex];
                    const FVector P=Comp[I].GetLocation(),S=Comp[I].GetScale3D();
                    BonesCsv+=FString::Printf(TEXT("%s,%s,%.9f,%.9f,%.9f,%.9f,%.9f,%.9f\n"),*Ref.GetBoneName(I).ToString(),
                        ParentIndex==INDEX_NONE?TEXT(""):*Ref.GetBoneName(ParentIndex).ToString(),P.X,P.Y,P.Z,S.X,S.Y,S.Z);
                }
                FFileHelper::SaveStringToFile(BonesCsv,*(Probe+TEXT(".bones.csv")));
                FString TriCsv=TEXT("mesh,ax,ay,az,bx,by,bz,cx,cy,cz\n");
                const auto Append=[&](const TCHAR* Label,UStaticMeshComponent* Part)
                {
                    for(const auto& T:HumanRuntimeQA::ReadStatic(Part,Seat->GetComponentTransform()))
                        TriCsv+=FString::Printf(TEXT("%s,%.7f,%.7f,%.7f,%.7f,%.7f,%.7f,%.7f,%.7f,%.7f\n"),Label,
                            T.V[0].X,T.V[0].Y,T.V[0].Z,T.V[1].X,T.V[1].Y,T.V[1].Z,T.V[2].X,T.V[2].Y,T.V[2].Z);
                };
                Append(TEXT("cage"),Cage);Append(TEXT("glass"),Canopy);
#if WITH_EDITOR
                // Full imported mesh, not Nanite's reduced render fallback LOD.
                const auto AppendSource=[&](const TCHAR* Label,UStaticMeshComponent* Part)
                {
                    if(!Part || !Part->GetStaticMesh())return;
                    const FMeshDescription* Desc=Part->GetStaticMesh()->GetMeshDescription(0);if(!Desc)return;
                    const FStaticMeshConstAttributes Attr(*Desc);const auto Positions=Attr.GetVertexPositions();
                    const FTransform Frame=Seat->GetComponentTransform(),T=Part->GetComponentTransform();
                    for(const FTriangleID Id:Desc->Triangles().GetElementIDs())
                    {
                        const auto V=Desc->GetTriangleVertices(Id);if(V.Num()!=3)continue;
                        const auto At=[&](int32 I){return Frame.InverseTransformPosition(T.TransformPosition(FVector(Positions[V[I]])));};
                        const FVector X=At(0),Y=At(1),Z=At(2);
                        TriCsv+=FString::Printf(TEXT("%s,%.7f,%.7f,%.7f,%.7f,%.7f,%.7f,%.7f,%.7f,%.7f\n"),Label,
                            X.X,X.Y,X.Z,Y.X,Y.Y,Y.Z,Z.X,Z.Y,Z.Z);
                    }
                };
                AppendSource(TEXT("cage_source"),Cage);AppendSource(TEXT("glass_source"),Canopy);
#endif
                FFileHelper::SaveStringToFile(TriCsv,*(Probe+TEXT(".fit-triangles.csv")));
            }
        }
#endif
#if !UE_BUILD_SHIPPING && WITH_EDITOR
        const bool bFitStyle=!FitBase.IsEmpty()&&A.Style>=0&&(!bFlareLong||A.Style==1)&&(!bPairProbe||A.Style==2||A.Style==3)&&(!bFlareProbe||A.Style==1)&&!FitStyles.Contains(A.Style);
        const bool bPairStyle=bFitStyle&&bPairProbe;
        const bool bFlareStyle=bFitStyle&&bFlareProbe;
        if(bFlareStyle)
        {
            // Reproduce the exact legacy-source frame before building the
            // original adult furniture. Do not relocate source H/W/AdultH:
            // their real ordered generated-cabin fingerprint is checked below.
            const bool Anchor=H.Equals(FVector(-29.,-28.49499893,71.1020813),.05)
                && W.Equals(FVector(-3.00000048,-28.49499893,88.5),.05)
                && AdultH.Equals(FVector(-40.,-28.49499893,34.27180481),.05)
                && Seat->GetComponentScale().Equals(FVector(1.0969286,1.,1.),.001)
                && SameFrame(Cage)&&SameFrame(Canopy)&&ScreenMat;
            const bool Native=Anchor&&FlareStaticSourceGuard(Actors[Car],Seat,AdultH);
            bFlareCandidate=Native&&PairAsset&&A.Human.Bind(Seat,PairAsset,FlarePelvisData[0].Decode(),1);
            UE_LOG(LogTemp,Display,TEXT("GT3FlareV17Bind style=1 car=%d anchor=%d native=%d rig=%d"),
                Car+1,Anchor?1:0,Native?1:0,bFlareCandidate?1:0);
            if(!bFlareCandidate){FitStyles.Add(A.Style);A=FSeat{};return;}
        }
        // Require the exact exported anchor/scale and common fitted frame before
        // changing a single diagnostic seat/control. A failed bind retains legacy.
        const bool bPairAnchor=bPairStyle&&SameFrame(Cage)&&SameFrame(Canopy)&&
            ((A.Style==2&&H.Equals(FVector(-15.132923,-28.494999,76.880920),.05)&&W.Equals(FVector(31.5,-28.494999,90.),.05)&&Seat->GetComponentScale().Equals(FVector(.94274938,1.,1.),.001))||
             (A.Style==3&&H.Equals(FVector(-34.,-28.286499,77.431015),.05)&&W.Equals(FVector(3.,-28.286499,93.5),.05)&&Seat->GetComponentScale().Equals(FVector(1.0114013,1.,1.),.001)));
        if(bPairAnchor&&PairAsset)
        {
            const FVector CandidateH=A.Style==2?FVector(-15.132923,-28.494999,35.771809):FVector(-34.,-28.286499,39.271809);
            const FVector CandidateW=A.Style==2?FVector(21.867077,-28.494999,89.):FVector(3.,-28.286499,93.5);
            if(A.Human.Bind(Seat,PairAsset,CandidateH,A.Style))
            {bPair=true;A.bCalibratedPair=true;AdultH=CandidateH;MountedW=CandidateW;A.Wheel=MountedW;}
        }
        if(bPairStyle)UE_LOG(LogTemp,Display,TEXT("GT3PairV17Bind style=%d car=%d candidate=%d anchor=%d asset=%d adult=%s wheel=%s"),A.Style,Car+1,bPair?1:0,bPairAnchor?1:0,PairAsset?1:0,*AdultH.ToString(),*MountedW.ToString());
        FGT3FitExport FitExport;if(bFitStyle)
        {
            FitStyles.Add(A.Style);
            if(!bFitPoseOnly||bPairProbe||bFlareCandidate)
            {
            FitExport.Begin(A.Style,H,bFlareCandidate?FlareWheelData[0].Decode():MountedW,
                bFlareCandidate?FlarePelvisData[0].Decode():AdultH,Seat->GetComponentScale(),(bFlareLong||bFlareCandidate)?160.:115.);
            const FTransform Frame=Seat->GetComponentTransform();
            for(const auto& Weak:Actors[Car])
            {
                auto* Actor=Cast<AStaticMeshActor>(Weak.Get());auto* C=Actor?Actor->GetStaticMeshComponent():nullptr;
                const UStaticMesh* M=C?C->GetStaticMesh():nullptr;if(!M)continue;
                const FString Name=M->GetName();
                if(Name==TEXT("body")||Name==TEXT("glass")||Name==TEXT("roll_cage")||Name==TEXT("cockpit_floor")||Name==TEXT("cockpit_liner")||Name==TEXT("cockpit_dash")||Name==TEXT("cockpit_seat")||Name==TEXT("steering_wheel")||Name==TEXT("seat_harness")||Name==TEXT("dash_display")||Name==TEXT("cabin_sill_join"))
                    FitExport.Static(Name,C,Frame);
            }
            }
        }
#else
        constexpr bool bFitStyle=false,bPairStyle=false;
#endif
        // Non-Crest bind here is solely a NullRHI export of the initial
        // unaccepted candidate (never the ordinary v2/Shipping path).
                const bool bOfficialBound=bOfficialTeam&&A.CC0Replay.Bind(Seat,TEXT("neutral"))&&ConfigureCC0GT3TeamPreview(A.CC0Replay,Seat,W,A.Style);
        if(bOfficialTeam)
        {
            if(bOfficialBound){AdultH=CC0GT3TeamPoint(A.CC0Replay,FVector(-41.,-28.494998931884766,28.050053430058593));}
            else A.CC0Replay.Remove();
            UE_LOG(LogTemp,Display,TEXT("GT3OfficialAdult style=%d car=%d bound=%d"),A.Style,Car+1,bOfficialBound?1:0);
        }
        const bool bHuman=bOfficialBound || bPair || bFlareCandidate || (!bPairStyle && bDriverFigureV2 && (bCrestFrame||bFitStyle||bCC0SourceFrame) && HumanAsset && A.Human.Bind(Seat,HumanAsset,AdultH));
#if !UE_BUILD_SHIPPING && WITH_EDITOR
        if(bFitStyle&&bFitPoseOnly)UE_LOG(LogTemp,Display,TEXT("GT3DriverFitPoseBind style=%d car=%d candidate=%d"),A.Style,Car+1,bHuman?1:0);
#endif
        if(bDriverFigureV2 && bCoachCrest)
        {
            UE_LOG(LogTemp,Display,TEXT("SIMAPP driver_figure car=%d mode=%s asset=%d crest_frame=%d wheel=%s legacy_hip=%s adult_hip=%s"),
                Car,bHuman?TEXT("v2"):TEXT("legacy (asset, frame or rig unavailable)"),HumanAsset?1:0,bCrestFrame?1:0,*W.ToString(),*H.ToString(),*AdultH.ToString());
            if(!bCrestFrame)
                UE_LOG(LogTemp,Warning,TEXT("SIMAPP driver_v2 fit anchors rejected car=%d seat_box=%d wheel_box=%d display_box=%d canopy_box=%d cage_box=%d floor_box=%d canopy_frame=%d cage_frame=%d"),Car,
                    MatchesBox(Seat,FVector(-39.3037,-46.995,70.25),FVector(8.2,-9.995,119.5511))?1:0,
                    MatchesBox(Wheel,FVector(-10.3988,-41.3777,77.2588),FVector(18.6612,-15.6123,100.7412))?1:0,
                    MatchesBox(Display,FVector(3.2250,-38.4950,83.3292),FVector(8.7750,-18.4950,90.6708))?1:0,
                    MatchesBox(Canopy,FVector(-203.,-83.1928,72.1727),FVector(47.957,83.1928,125.066))?1:0,
                    MatchesBox(Cage,FVector(-142.8754,-48.0529,73.),FVector(37.0164,50.2801,120.9153))?1:0,
                    MatchesBox(FloorMesh,FVector(-75.,-63.9,10.2),FVector(45.,63.9,10.2))?1:0,SameFrame(Canopy)?1:0,SameFrame(Cage)?1:0);
        }
        const double AdultFloor=AdultH.Z-23.;

        const FCabinLook Look{bPorsche,bMesa,bIon,bCrest,bFlare,bRidge,bCoachCrest};
        FShape Cabin;
#if !UE_BUILD_SHIPPING && WITH_EDITOR
        UProceduralMeshComponent* FlareScreenPanel=nullptr;
        UProceduralMeshComponent* CC0ScreenPanel=nullptr;
#endif
#if !UE_BUILD_SHIPPING
        FString GroupReport;bool bGroupProbe=bHuman && Car==0 && DriverQaOptions::GT3CockpitReport().Read(GroupReport);
#if WITH_EDITOR
        if(bFitStyle&&(!bFitPoseOnly||bPairProbe||bFlareCandidate)){bGroupProbe=true;GroupReport=FitBase+FString::Printf(TEXT(".%d"),A.Style)+(bFlareCandidate?TEXT(".source"):TEXT(""));}
#endif
        FString CabinGroups=TEXT("group,first_triangle\n");
        const auto Group=[&](const TCHAR* Label){if(bGroupProbe)CabinGroups+=FString::Printf(TEXT("%s,%d\n"),Label,Cabin.I.Num()/3);};
#else
        const auto Group=[](const TCHAR*){};
#endif
        Group(TEXT("rear_cabin"));
        if(Cage && Liner)
        {
            const FBox CageBounds=Cage->GetStaticMesh()->GetBoundingBox();
            const FBox LinerBounds=Liner->GetStaticMesh()->GetBoundingBox();
            const int32 Layout=A.Style;
            if(CageBounds.IsValid && LinerBounds.IsValid && Layout>=0 && Layout<UE_ARRAY_COUNT(RearBound))
            {
                BuildRearCabin(Cabin,H,CageBounds,LinerBounds,Layout,bHuman?&AdultH:nullptr);
                ++RearBound[Layout];
            }
        }
        // Build one dashboard from the column opening to the bulkhead. A raised brow
        // over the cluster is part of the skin, not a separate pedestal.
        // The photos show three distinct mounts: inset beneath the AMG brow,
        // nested in the Porsche fascia, and a lower exposed pod on the BMW.
        Group(TEXT("dashboard"));
        FVector Screen=W+(bCoachCrest ? FVector(15.9,.15,5.12) : bMesa ? FVector(16.7,.42,3.5) : bIon ? FVector(12.65,1.10,2.85) : bCrest ? FVector(17.5,.80,-.85) :
            bFlare ? FVector(13.75,4.60,1.80) : FVector(16.3,.50,3.65));
        const FQuat ScreenQ=FQuat(FVector::UpVector,bFlare?-.14:bRidge?-.18:-.10)*
            FQuat(FVector::RightVector,bFlare?.085:bRidge?.13:.105);
        const double ScreenHalfWidth=bCoachCrest ? 8.65 : bMesa ? 12.35 : bIon ? 9.35 : bFlare ? 11.45 : bRidge ? 10.85 : 10.20;
        const double ScreenHalfHeight=bCoachCrest ? 5.48 : bIon ? 4.78 : bFlare ? 5.68 : bRidge ? 5.35 : 5.60;
        const auto FitScreen=[&](const FVector& P)
        {
            double Gap=1000.;
            // Ion has a shallow pod; the trailing shade is fitted point by
            // point below. A fictitious 7.2 cm deep box depressed this
            // display below the hub in the wedge-shaped greenhouse.
            for(double Y : {-ScreenHalfWidth-1.7,0.,ScreenHalfWidth+1.7})
            for(double X : {-3.8,1.8,(bPorsche || bIon)?3.0:7.2})
            {
                const FVector Corner=P+ScreenQ.RotateVector(FVector(X,Y,ScreenHalfHeight+1.7));
                const double RoofZ=Envelope.Height(Corner.X,Corner.Y);
                if(RoofZ>-500.) Gap=FMath::Min(Gap,RoofZ-Corner.Z);
            }
            return FMath::Max(0.,(bPorsche?2.15:3.0)-Gap);
        };
        // For the 992 the display is a shallow high inset, not a long
        // pedestal beneath the wheel. Find a safe fit in the actual cooked
        // windscreen envelope; favour the centre above the steering hub.
        if(bPorsche)
        {
            double Best=-1.e6;
            for(double X : {13.0,13.75,14.5,15.5})
            for(double Y : {4.6,6.8,9.0,11.2})
            {
                const FVector Test=W+FVector(X,Y,3.25);
                const double Drop=FitScreen(Test);
                const double Score=Test.Z-Drop-.12*(Y-4.6)-.08*FMath::Abs(X-14.5);
                if(Score<=Best) continue;
                Best=Score; Screen=Test; A.DisplayDrop=Drop;
            }
        }
        else A.DisplayDrop=FitScreen(Screen);
        Screen.Z-=A.DisplayDrop;
        A.Instrument=Screen;
        const FColor DashMat=bFlare ? FColor(68,69,72,230) : bRidge ? FColor(54,57,62,205) : FColor(63,65,68,247);
        const FColor Felt(32,34,39,254), PanelMat(48,51,57,215);
        const FColor Woven(38,41,46,215), DarkMetal(73,77,83,131);
        // Keep the upper dash below the windscreen, with separate open
        // cavities for the occupants rather than a solid forward shelf.
        const double FloorZ=H.Z-FootwellFloorOffset;
        const double ToeX=H.X+74.;
        const double DoorSide=TubDash ? FMath::Clamp(TubDash->GetStaticMesh()->GetBoundingBox().Max.Y-4.,49.,56.) : 52.;
        const FColor FloorMat=bMesa ? FColor(156,161,168,180) : bRidge ? FColor(83,84,89,180) : bFlare ? FColor(44,47,53,239) : FColor(35,39,46,239);
        const FColor SillMat=bMesa ? FColor(139,145,153,178) : bRidge ? FColor(103,106,111,185) : FColor(55,59,66,230);
        TArray<FVector> Fairing;
        constexpr int32 DashRows=12, DashCols=49;
        for(int32 R=0;R<DashRows;++R)
        {
            const double T=double(R)/(DashRows-1);
            for(int32 C=0;C<DashCols;++C)
            {
                const double Y=FMath::Lerp(-58.,58.,double(C)/(DashCols-1));
                if(bCoachCrest)
                {
                    FVector CrownPoint=CrestScuttle(W,Screen,T,Y);
                    Envelope.Fit(CrownPoint);
                    Fairing.Add(CrownPoint);
                    continue;
                }
                FVector P=FormedScuttle(A.Style,W,T,Y);
                // The screen is now lower in the dash. Recess only the part
                // crossing the active display footprint, not the whole cowl.
                FVector L=ScreenQ.UnrotateVector(P-Screen);
                if(FMath::Abs(L.Y)<ScreenHalfWidth+1.7 && L.X<-2.82 && L.Z>-ScreenHalfHeight-.50)
                {
                    L.Z=-ScreenHalfHeight-.50;
                    P=Screen+ScreenQ.RotateVector(L);
                }
                Envelope.Fit(P);
                Fairing.Add(P);
            }
        }
        Cabin.Skin(Fairing,DashRows,DashCols,DashMat);
        // The demister shelf bridges to the existing cowl without filling
        // the footwells. It slopes forward and down behind the windscreen.
        if(Liner)
        {
            const FBox B=Liner->GetStaticMesh()->GetBoundingBox();
            TArray<FVector> CowlTrim;
            for(int32 R=0;R<5;++R)
            for(int32 C=0;C<DashCols;++C)
            {
                const double T=R/4.;
                const FVector Start=Fairing[(DashRows-1)*DashCols+C];
                const FVector End(FMath::Max(Start.X+2.,B.Max.X-3.0),Start.Y*.94,
                    W.Z-(bCrest ? 15. : bFlare ? 23. : 20.)-2.*FMath::Square(Start.Y/58.));
                FVector V=FMath::Lerp(Start,End,T);
                Envelope.Fit(V);
                CowlTrim.Add(V);
            }
            Cabin.Skin(CowlTrim,5,DashCols,DashMat);
        }
        const auto RearLip=[&](int32 C) { return Fairing[C]; };
        TArray<FVector> Apron;
        for(int32 R=0;R<4;++R)
        for(int32 C=0;C<DashCols;++C)
        {
            const double U=R/3.;
            const auto V=RearLip(C);
            if(bCoachCrest)
            {
                const double Depth=V.Z-(W.Z-12.4+2.6*FMath::Square(V.Y/58.));
                Apron.Add(V+FVector(2.6*U*U,0,-Depth*U));
                continue;
            }
            Apron.Add(V+FVector(3.0*U,0,-(5.0+2.5*FMath::Exp(-FMath::Square(V.Y/15.)))*U));
        }
        Cabin.Skin(Apron,4,DashCols,PanelMat,true);
        // Thin return lip closes the dashboard itself, not the space below it.
        TArray<FVector> ReturnLip;
        for(int32 R=0;R<2;++R)
        for(int32 C=0;C<DashCols;++C)
            ReturnLip.Add(Apron[3*DashCols+C]+FVector(R*11.,0.,R*2.3));
        Cabin.Skin(ReturnLip,2,DashCols,FloorMat,true);
        Group(TEXT("floor_and_toe_return"));
        for(double S : {-1.,1.})
        {
            // Seat rails and the pedal box sit in the bottom of a pressed tub.
            // The two open bays span from the narrow tunnel to the formed sills.
            TArray<FVector> Pan;
            const bool bAdultBay=bHuman && S==A.Sign;
            const double BayToe=bAdultBay?AdultH.X+86.:ToeX;
            const double BayFloor=bAdultBay?AdultFloor:FloorZ;
            const double PanX[]={H.X-29.,H.X-17.,H.X+10.,H.X+27.,H.X+51.,H.X+66.,BayToe};
            const double Rise[]={2.,.65,0.,0.,0.,.10,2.2};
            for(int32 I=0;I<7;++I)
            {
                const double Side=DoorSide+(I>=5 ? -2.0 : 2.0);
                const double X=PanX[I], Z=FloorZ+Rise[I];
                // Diagnostic only: recess the driver pressed bay under the supported
                // tray by its 0.25cm thickness, retaining outer sill/tunnel heights.
                // The supported adult tray is physically flat at the pedal shaft.
                // Its backing must not rise into the moving lower pedal rod.
                const double B=(bPair&&bAdultBay&&X>=AdultH.X+43.)?BayFloor-.25:BayFloor+Rise[I];
                Pan.Append({FVector(X,S*4.,Z+1.0),FVector(X,S*10.,B+.12),
                    FVector(X,S*21.,B),FVector(X,S*37.,B),FVector(X,S*(Side-4.),B+.05),
                    FVector(X,S*Side,Z+4.5),FVector(X,S*(Side+1.4),Z+13.0)});
            }
            Cabin.Skin(Pan,7,7,FloorMat,S<0.);
            TArray<FVector> Firewall;
            for(int32 I=0;I<4;++I)
            {
                const double U=I/3.;
                // Preserve the exact original upper firewall edge. The adult
                // driver-only lower edge meets the flat pressed tray backing.
                const double WallZ=bPair&&bAdultBay?BayFloor-.25+21.25*U:BayFloor+2.0+19.*U;
                for(double Y : {3.5,11.,24.,39.,DoorSide-2.})
                    Firewall.Add(FVector(BayToe+4.*U,S*Y,WallZ));
            }
            Cabin.Skin(Firewall,4,5,FloorMat,S<0.);
            // Turn the top edge back into the underside of the demister,
            // spanning just the toe-box end. Preserve the open pedal sweep.
            TArray<FVector> ToeReturn;
            for(double T:{0.,.32,.80,1.})
                for(int32 J=0;J<5;++J)
                {
                    const FVector Lower=Firewall[15+J];
                    const double C0=(Lower.Y+58.)/116.*(DashCols-1);
                    const int32 C=FMath::FloorToInt(C0);
                    const FVector Upper=FMath::Lerp(Fairing[(DashRows-1)*DashCols+C],
                        Fairing[(DashRows-1)*DashCols+C+1],C0-C);
                    ToeReturn.Add(FMath::Lerp(Lower,Upper,T)+FVector(1.9*FMath::Sin(T*PI),0,0));
                }
            Cabin.Skin(ToeReturn,4,5,Carbon,S<0.);
            for(double Y : {16.,43.})
                if(!(bPair&&bAdultBay&&A.Style==2))Cabin.Enclosure(FVector(H.X+30.,S*Y,BayFloor+.32),FVector(28.,.79,.52),.58,.24,SillMat);
            // Shoulder and recessed centre of the passenger-side floor
            // fixings: keep them on the raised rib, clear of the pedal sweep.
            if(S*A.Sign<0.)
            {
                for(double X:{9.,29.,51.})
                {
                    const FVector Bolt(H.X+X,S*43.,FloorZ+.81);
                    Cabin.Tube(Bolt,Bolt+FVector(0,0,.12),.56,.54,DarkMetal,14,2);
                    Cabin.Tube(Bolt+FVector(0,0,.11),Bolt+FVector(0,0,.31),.35,.32,Metal,6,2);
                    Cabin.Tube(Bolt+FVector(0,0,.30),Bolt+FVector(0,0,.33),.15,.14,Black,6,2);
                }
            }
            Cabin.Tube(FVector(H.X-26.,S*(DoorSide+.8),FloorZ+11.5),
                FVector(H.X+58.,S*(DoorSide+.8),FloorZ+10.4),1.25,1.0,SillMat);
            // This high passenger panel was also emitted in the lowered adult
            // driver bay, leaving ribs/bolts floating through the driver's leg.
            if(bRidge&&!(bPair&&bAdultBay))
            {
                // Exposed pressed-metal passenger toe panel, fastened to the
                // existing floor with rounded hems rather than a deep box.
                for(double In:{18.,24.,30.,36.})
                {
                    const FVector Pos(H.X+47.,S*In,FloorZ+.50);
                    Cabin.Enclosure(Pos,FVector(19.,.47,.36),.37,.15,SillMat);
                }
                for(double X:{H.X+32.,H.X+60.})
                    for(double In:{14.,41.})
                    {
                        const FVector Point(X,S*In,FloorZ+.29);
                        Cabin.Tube(Point,Point+FVector(0,0,.31),.42,.37,DarkMetal,8);
                    }
            }
        }
        Group(TEXT("front_stays_and_door"));
        // The authored stays stop at windscreen height. Sleeve each original
        // end down to a bolted spreader atop the outer pressed floor, never a
        // second bar running beside the one in the glass. In the authored cm
        // frame the tip is cowl -22/-30, belt +2.5, 91% of hoop half-width.
        if(Cage && Liner)
        {
            const auto B=Cage->GetStaticMesh()->GetBoundingBox();
            const auto L=Liner->GetStaticMesh()->GetBoundingBox();
            if(B.IsValid && L.IsValid)
                for(double Side:{-1.,1.})
                {
                    const FVector End(L.Max.X+13.-(bCrest?22.:30.),Side*.91*(B.Max.Y-1.8),B.Min.Z+12.5);
                    A.StayEnd=End;
                    const FVector Shoe(H.X+60.5,Side*(DoorSide-8.5),FloorZ+.69);
                    const FVector Down=(Shoe-End).GetSafeNormal();
                    Cabin.Tube(End-Down*.68,Shoe,1.79,1.82,DarkMetal,18,0);
                    Cabin.Oval(End,FVector(1.87),DarkMetal,FQuat::Identity,8,16);
                    Cabin.Tube(End+Down*.92,End+Down*2.1,1.96,1.95,Metal,18);
                    Cabin.Enclosure(Shoe,FVector(4.7,3.74,.61),1.04,.31,DarkMetal);
                    Cabin.Tube(Shoe,Shoe-Down*2.0,2.35,1.94,Coating,16,2);
                    for(double X:{-3.18,3.18})
                        for(double Y:{-2.37,2.37})
                        {
                            const FVector Bolt=Shoe+FVector(X,Y,.52);
                            Cabin.Tube(Bolt,Bolt+FVector(0,0,.46),.43,.38,Steel,6);
                        }
                    ++StayFeet;
                }
        }
        // The rear bulkhead meets the seat pan at its lowered forward station.
        const FVector WheelOffset=MountedW-W;
        if(bPair)
        {
            // The rotating hub ends at axial +2cm. On Mesa the old stationary
            // shaft penetrated the wheel rear face and the broad old shroud
            // intersected the relocated hinge. Keep the fixed original base.
            const bool bPairMesa=A.Style==3;
            Cabin.Tube(bPairMesa?MountedW+ColumnAxis*2.:Root+WheelOffset,Base,2.15,2.5,Steel,14,bPairMesa?2:3);
            Cabin.Tube(MountedW+ColumnAxis*3.,MountedW+ColumnAxis*11.,bPairMesa?4.0:4.6,3.3,Coating,14);
            // The rotating hub closes the stationary sleeve mating face;
            // omit its duplicate front cap without changing the wall/support.
            Cabin.Tube(MountedW+ColumnAxis*2.,MountedW+ColumnAxis*4.0,3.4,3.4,Metal,14,2);
        }
        else
        {
            Cabin.Tube(Root+WheelOffset,Base,2.15,2.5,Steel,14);
            Cabin.Tube(W+WheelOffset+ColumnAxis*3.,W+WheelOffset+ColumnAxis*11.,4.6,3.3,Coating,14);
            Cabin.Tube(W+WheelOffset+ColumnAxis*2.,W+WheelOffset+ColumnAxis*4.0,3.4,3.4,Metal,14);
        }
        const FQuat FaceQ=ScreenQ*FQuat(FVector::RightVector,-PI*.5);
        const auto DisplayAt=[&](double X,double Y,double Z){ return Screen+ScreenQ.RotateVector(FVector(X,Y,Z)); };
        const double WH=ScreenHalfWidth, HT=ScreenHalfHeight;
        Cabin.Enclosure(Screen,FVector(HT+.87,WH+1.06,2.61),bFlare?1.14:1.62,.50,Coating,FaceQ);
        // Display surface is x=-3.64 cm. The front lip is an open ring,
        // beginning behind that plane, so it cannot mask live telemetry.
        const double MountFaceFront=-3.35;
        Cabin.Enclosure(DisplayAt(-3.02,0.,0.),FVector(HT+.29,WH+.47,.24),.62,.12,Black,FaceQ);
        if(bCoachCrest)
        {
            // Roll the brow over the square opening and knit it to the
            // first scuttle row behind the display. No closed front panel.
            TArray<FVector> InstrumentBrow;
            for(double T:{0.,.14,.37,.68,1.})
                for(int32 J=0;J<=32;++J)
                {
                    const double A0=PI*J/32.;
                    const double Y=FMath::Cos(A0);
                    const double Z=FMath::Max(0.,FMath::Sin(A0));
                    const FVector Inner=DisplayAt(MountFaceFront,
                        (WH+1.18)*FMath::Sign(Y)*FMath::Pow(FMath::Abs(Y),.38),
                        (HT+1.31)*FMath::Pow(Z,.38)-.27);
                    const FVector End=CrestScuttle(W,Screen,.015,Screen.Y+Y*17.5);
                    InstrumentBrow.Add(FMath::Lerp(Inner,End,T)+FVector(0,0,1.32*FMath::Sin(PI*T)*Z));
                }
            Cabin.Skin(InstrumentBrow,5,33,DashMat,true);
            CrestElectrics(Cabin,W);
        }
        else if(bCrest || bFlare)
        {
            // Join the instrument opening to the dash top with a continuous
            // shroud. The driver can see through the rectangular opening.
            constexpr int32 Sides=24;
            const double OuterW=WH+(bCrest?5.4:7.35);
            const double OuterH=HT+(bCrest?3.5:2.50);
            constexpr double Tier[]={0.,.25,.65,1.};
            TArray<FVector> Brow;
            for(double T:Tier)
                for(int32 I=0;I<=Sides;++I)
                {
                    const double Theta=PI*I/Sides;
                    const double Y=FMath::Cos(Theta), Z=FMath::Sin(Theta);
                    const double Pow=bCrest?.47:.28;
                    const double Wd=FMath::Lerp(WH+1.58,OuterW,T);
                    const double Rh=FMath::Lerp(HT+1.0,OuterH,T);
                    const double Height=Rh*FMath::Pow(FMath::Max(0.,Z),Pow)-(.40+7.0*T*T);
                    FVector Edge=DisplayAt(FMath::Lerp(MountFaceFront,bCrest?15.8:bIon?12.1:10.4,T),
                        FMath::Sign(Y)*FMath::Pow(FMath::Abs(Y),Pow)*Wd,Height);
                    if(bFlare) Envelope.Fit(Edge,1.95);
                    Brow.Add(Edge);
                }
            Cabin.Skin(Brow,4,Sides+1,bCrest?DashMat:Woven,true);
            for(double Side:{-1.,1.})
            {
                TArray<FVector> Cheek;
                for(double T:{0.,.35,.72,1.})
                    for(double Y:{0.,.63,1.})
                        Cheek.Add(DisplayAt(FMath::Lerp(1.,13.,T),
                            Side*FMath::Lerp(WH+.98,OuterW-.35,Y),
                            FMath::Lerp(-HT-1.9,-12.2,T)-1.1*Y));
                Cabin.Skin(Cheek,4,3,bCrest?DashMat:Woven,Side<0.);
            }
        }
        else
        {
            // The reference BMW pod is exposed rather than moulded into a
            // wide hood. Its folded chassis tabs are visible from the side.
            Cabin.Enclosure(DisplayAt(-.2,0.,HT+.57),FVector(.52,WH+.96,1.83),.49,.25,Black,FaceQ);
            for(double Side : {-1.,1.})
            {
                const FVector Ear=DisplayAt(1.30,Side*(WH-.44),-HT-.21);
                const FVector Chassis=DisplayAt(7.7,Side*(WH-1.82),-HT-6.21);
                const FQuat Bracket=FRotationMatrix::MakeFromXZ(Chassis-Ear,FVector::UpVector).ToQuat();
                Cabin.Enclosure((Ear+Chassis)*.5,FVector(FVector::Dist(Chassis,Ear)*.54,1.46,.30),
                    .60,.14,DarkMetal,Bracket);
                Cabin.Tube(Ear,Ear-FVector(.42,0,0),.41,.35,Steel,12);
                Cabin.Tube(Chassis,Chassis+FVector(0,0,.56),.46,.39,Metal,12);
            }
        }
        for(double Side : {-1.,1.})
        {
            const FVector Bolt=DisplayAt(MountFaceFront,Side*(WH+.71),-HT-.13);
            Cabin.Tube(Bolt,Bolt-ScreenQ.GetForwardVector()*.19,.27,.25,Steel,12);
        }
        double ReadableGap=1000.;
        for(const FVector& Point:Fairing)
        {
            const FVector Local=ScreenQ.UnrotateVector(Point-Screen);
            if(FMath::Abs(Local.Y)<=WH && FMath::Abs(Local.Z)<=HT)
                ReadableGap=FMath::Min(ReadableGap,Local.X+3.64);
        }
        MinInstrumentSightGap=FMath::Min(MinInstrumentSightGap,ReadableGap);
        if(ScreenMat)
        {
            FShape DisplayMesh;
            DisplayMesh.Glass(Screen,ScreenQ,ScreenHalfWidth,ScreenHalfHeight);
            auto* Panel=DisplayMesh.Create(Seat,ScreenMat);
#if !UE_BUILD_SHIPPING && WITH_EDITOR
            if(bCC0SourceFrame)CC0ScreenPanel=Panel;
#endif
#if !UE_BUILD_SHIPPING && WITH_EDITOR
            if(bFlareCandidate)FlareScreenPanel=Panel;
#endif
            A.Dash=UMaterialInstanceDynamic::Create(ScreenMat,Panel);
            if(A.Dash.IsValid())
            {
                if(bGearScreen) A.Dash->SetScalarParameterValue(TEXT("ClusterStyle"),float(A.Style));
                Panel->SetMaterial(0,A.Dash.Get());
                ++DashBound;
                if(bGearScreen) ++GearDiscs;
            }
        }
        else
        {
            Cabin.Box(Screen+ScreenQ.RotateVector(FVector(-3,0,0)),FVector(.12,ScreenHalfWidth,ScreenHalfHeight),FColor(30,51,62,110),ScreenQ);
        }
        Group(TEXT("switch_console"));
        SwitchConsole(Cabin,Look,{W,H,Screen,ScreenQ,WH,HT,FloorZ,ToeX,DoorSide,A.Sign},Apron,MinConsoleGap,MinConsoleDashGap);
        if(!bHuman)
        {
        Cabin.Enclosure(FVector(H.X+56.,H.Y,FloorZ+.45),FVector(14.2,15.3,.7),2.15,.32,Coating);
        Cabin.Enclosure(FVector(H.X+65.,H.Y,FloorZ+3.9),FVector(4.,14.1,3.55),1.3,.5,DarkMetal);
        // Low heel rest underneath the boots; open air in front of the knees.
        Cabin.Enclosure(FVector(H.X+53.,H.Y,FloorZ+2.3),FVector(6.4,12.4,2.3),1.4,.70,Coating);
        for(double X : {50.,53.,56.})
            Cabin.Box(FVector(H.X+X,H.Y,FloorZ+4.64),FVector(.44,11.1,.15),Rubber);
        // Bucket lower rails, cushion, shell and side/head bolsters.
        for(double S : {-1.,1.})
        {
            // Folded brackets under the bucket, not four posts ending
            // above the pan. Each base spans the pressed ribs and each
            // upper cheek reaches inside the side of the carbon shell.
            const FVector Runner=H+FVector(3,S*13.,-8.);
            Cabin.Enclosure(Runner,FVector(18.8,1.49,1.42),1.04,.53,DarkMetal);
            Cabin.Enclosure(Runner+FVector(0,S*1.43,.19),FVector(17.9,.19,.51),.17,.1,Metal);
            for(double X : {-11.,14.})
            {
                const FVector Pad(H.X+X,H.Y+S*13.,FloorZ+.64);
                Cabin.Enclosure(Pad,FVector(5.08,2.16,.69),.81,.31,DarkMetal);
                Cabin.Enclosure(Pad+FVector(0,S*.28,4.98),FVector(2.73,.69,4.53),.59,.26,Coating);
                Cabin.Enclosure(Pad+FVector(0,S*.58,11.42),FVector(2.58,.71,3.25),.67,.37,Carbon);
                for(double Dx:{-3.87,3.87})
                {
                    const FVector Bolt=Pad+FVector(Dx,0,.64);
                    Cabin.Tube(Bolt,Bolt+FVector(0,0,.54),.59,.50,Steel,6);
                }
                for(double Z:{4.3,12.24})
                {
                    const FVector Lug=Pad+FVector(0,S*.72,Z);
                    Cabin.Tube(Lug,Lug+FVector(0,S*.84,0),.72,.68,Metal,12);
                    Cabin.Tube(Lug+FVector(0,S*.78,0),Lug+FVector(0,S*1.12,0),.46,.40,DarkMetal,6);
                }
            }
            const double PadSide=bFlare?15.6:bRidge?15.0:14.7;
            const double Wing=bFlare?9.1:bRidge?7.5:8.35;
            const FVector HeadSide=H+FVector(-11.3,S*(bFlare?13.15:12.85),30.9);
            Cabin.Oval(H+FVector(.5,S*PadSide,.25),FVector(bCrest?20.:18.4,3.05,bRidge?5.5:4.8),Carbon);
            Cabin.Oval(H+FVector(-1.,S*(PadSide-.7),1.12),FVector(17.,2.28,3.9),Cloth);
            Cabin.Oval(H+FVector(-12.,S*13.7,18.2),FVector(5.45,3.2,17.3),Carbon,Pitch);
            Cabin.Enclosure(HeadSide,FVector(Wing,2.2,bFlare?6.35:5.7),2.1,1.22,Carbon,Pitch);
            Cabin.Enclosure(HeadSide+FVector(.25,-S*1.78,.15),FVector(Wing-.9,1.23,4.93),
                1.64,.78,Cloth,Pitch);
        }
        Cabin.Oval(H+FVector(3,0,-3.9),FVector(20,14.1,3.75),Carbon);
        Cabin.Oval(H+FVector(3.4,0,-2.25),FVector(17.8,12.8,3.65),Cloth);
        Cabin.Oval(H+FVector(-15.9,0,15.2),FVector(5.32,14.7,20.7),Carbon,Pitch);
        Cabin.Oval(H+FVector(-12.4,0,14.6),FVector(2.9,10.8,17.),Cloth,Pitch);
        Cabin.Oval(H+FVector(-19,0,27.6),FVector(5.3,12.3,10.7),Coating,Pitch);
        }
        else
        {
            // V2 only: sized to adult pelvis and original wheel. Seat surface
            // below mesh underside; matching seat-back angle and side bolsters.
            const FQuat AdultPitch(FVector::RightVector,-FMath::DegreesToRadians(20.));
            Group(TEXT("seat_cushion"));
            Cabin.Enclosure(AdultH+FVector(12,0,-15.),FVector(25.,20.5,3.0),3.2,1.4,Carbon);
            // Rounded adult V14 glute underside rose 0.861 cm; keep the pad
            // bottom at -12.6 and increase support top by 0.85 only.
            Group(TEXT("seat_cushion_pad"));
            if(!bPair)Cabin.Enclosure(AdultH+FVector(11,0,-11.475),FVector(23.,18.2,1.125),2.5,.45,Cloth);
            // Sculpted contact surface follows the independently measured adult
            // garment rear contour, not a scaled version of the old cushion.
            Group(TEXT("seatback"));
            TArray<FVector> Back,Shell;
            for(int32 R=0;R<10;++R)
                for(int32 C=0;C<5;++C)
                {
                    const FVector P(HumanSeatFit::Back[R][C]-HumanSeatFit::BackReliefCm,HumanSeatFit::PhysicalColumn(C),HumanSeatFit::Rows[R]);
                    Back.Add(AdultH+AdultPitch.RotateVector(P));
                    Shell.Add(AdultH+AdultPitch.RotateVector(P-FVector(2.1,0,0)));
                }
            if(!bPair)Cabin.Skin(Back,10,5,Cloth,true);
            Cabin.Skin(Shell,10,5,Carbon);
            for(int32 C:{0,4})
                for(int32 R=1;R<10;++R)
                    Cabin.Tube(Shell[(R-1)*5+C],Shell[R*5+C],1.15,1.15,Carbon,10);
            for(double S:{-1.,1.})
            {
                Group(TEXT("adult_side_bolsters"));
                Cabin.Enclosure(AdultH+FVector(8,S*22.5,-9.4),FVector(19.,2.3,5.0),2.1,.9,Carbon);
                if(!bPair)Cabin.Enclosure(AdultH+FVector(14,S*16.,AdultFloor-AdultH.Z+1.0),FVector(19.,1.8,1.),.8,.4,DarkMetal);
            }
            Group(TEXT("heelrest"));
            // The rounded heel contact surface is physically distinct from
            // the rigid tray backing: retain it at the proven adult origin.
            Cabin.Enclosure(AdultH+FVector(61.,0.,-23.+.25),FVector(12.,15.2,.30),1.3,.3,Coating);
#if !UE_BUILD_SHIPPING && WITH_EDITOR
            if(bPair)AppendGT3PairSupports(Cabin,A.Style,Group,Cloth,DarkMetal,Carbon);
#endif
        }
        Group(TEXT("remaining_front_trim"));
        // A formed demister strip rather than floating thin pieces on the curved dash.
        // Bilinear patches follow the same fairing samples, spaced 3.4 mm above it
        // to avoid a grazing view intersecting or depth-fighting the surface.
        const auto TopSample=[&](double Row,double Col)
        {
            const int32 R=FMath::FloorToInt(Row), C=FMath::FloorToInt(Col);
            return FMath::Lerp(
                FMath::Lerp(Fairing[R*DashCols+C],Fairing[R*DashCols+C+1],Col-C),
                FMath::Lerp(Fairing[(R+1)*DashCols+C],Fairing[(R+1)*DashCols+C+1],Col-C),Row-R);
        };
        for(int32 Slot=0;Slot<14;++Slot)
        {
            const double Col=9.+Slot*2.;
            TArray<FVector> Louvre;
            for(double R : {9.15,9.50,9.85})
                for(double C : {Col-.38,Col,Col+.38})
                    Louvre.Add(TopSample(R,C)+FVector(0,0,.34));
            Cabin.Skin(Louvre,3,3,FColor(26,29,33,242));
        }
        if(bMesa)
        {
            // Full-width folded return on the passenger carbon shelf.
            // Follow the real front edge rather than projecting a flat
            // decorative applique through its curved upper surface.
            TArray<FVector> Return;
            for(int32 I=21;I<DashCols;++I)
            {
                const FVector At=Fairing[I];
                Return.Append({At+FVector(.25,0.,.16),At+FVector(-.42,0.,-.08),
                    At+FVector(-.49,0.,-1.12),At+FVector(.75,0.,-2.12)});
            }
            Cabin.Skin(Return,DashCols-21,4,Carbon,true);
            for(int32 I:{29,35,40,45})
            {
                const FVector At=Fairing[I]+FVector(-.41,0.,-.65);
                Cabin.Tube(At+FVector(.08,0,0),At-FVector(.22,0,0),.27,.23,Metal,8);
            }
        }
        if(bPorsche || bRidge)
        {
            for(double Y:{-49.,39.,49.})
            {
                if(bRidge && Y==39.) continue; // supplied by the flexible hose
                const FVector Vent(W.X+19.9,Y,W.Z-15.0);
                Cabin.Enclosure(Vent,FVector(1.9,bRidge ? 4.55 : 3.55,2.33),.70,.43,DarkMetal);
                Cabin.Box(Vent-FVector(1.95,0,0),FVector(.12,bRidge ? 3.93 : 3.12,1.79),Black);
                for(double Z:{-.89,0.,.89})
                    Cabin.Box(Vent+FVector(-2.18,0,Z),FVector(.19,bRidge ? 3.93 : 3.12,.13),Coating);
            }
        }
        for(double S : {-1.,1.})
        {
            TArray<FVector> Door;
            constexpr double Long[]={-25.,-19.,-4.,20.,34.,43.};
            constexpr double Drop[]={12.,3.,0.,.5,3.3,10.};
            // Measured Ridge driver interior panel only: reduce its original
            // cosmetic inset where the actual sleeve traverses it. All seams,
            // outside door, mounting rows and other car families remain fixed.
            constexpr double RidgeAdultBulge[]={4.5,2.5,4.06042147,4.5,4.5,4.5};
            for(int32 R=0;R<6;++R)
            for(int32 C=0;C<5;++C)
            {
                const double V=C/4.;
                const double Bulge=bPair&&A.Style==2&&S==A.Sign?RidgeAdultBulge[R]:4.5;
                Door.Add(FVector(H.X+Long[R],S*(DoorSide-Bulge*FMath::Sin(V*PI)),
                    H.Z-16.+V*(19.-Drop[R])));
            }
            Cabin.Skin(Door,6,5,Woven,S<0);
            const FVector Trim(H.X+(bRidge?21.:bFlare?17.:20.),S*(DoorSide-2.95),H.Z+(bFlare?-.9:.4));
            Cabin.Enclosure(Trim,FVector(bCrest?6.9:5.6,1.2,bFlare?2.12:1.55),1.04,.32,Carbon);
            const FVector Left=Trim+FVector(-4.05,-S*1.12,.28),Right=Trim+FVector(4.05,-S*1.12,.28);
            const FVector Center=Trim+FVector(0.,-S*2.18,-.88);
            // Curved woven door pull between its two inset anchors, not two sticks.
            TArray<FVector> Loop;
            for(int32 K=0;K<=8;++K)
            {
                const double T=K/8., U=1.-T;
                const FVector RimPoint=U*U*Left+2.*U*T*(2.*Center-.5*(Left+Right))+T*T*Right;
                const FVector Width(0,0,.58-.08*FMath::Sin(T*PI));
                Loop.Append({RimPoint-Width,RimPoint+Width});
            }
            Cabin.Skin(Loop,9,2,bRidge?Rubber:Strap,S>0.);
            for(const FVector P:{Left,Right})
                Cabin.Enclosure(P,FVector(.82,.74,.77),.30,.25,DarkMetal);
            for(double X : {-15.,4.,27.,37.})
                Cabin.Tube(FVector(H.X+X,S*(DoorSide-2.75),H.Z-10),
                    FVector(H.X+X,S*(DoorSide-3.05),H.Z-10),.36,.36,DarkMetal,8);
        }
        if(Cage)
        {
            const FBox B=Cage->GetStaticMesh()->GetBoundingBox();
            if(B.IsValid)
            {
                // Inboard of the OEM bar and behind the screen: no changes to glass or the exterior.
                const double Rail=FMath::Clamp(B.Max.Y-3.5,37.,49.);
                const double HeaderZ=B.Max.Z-.4;
                const double Back=FMath::Max(B.Min.X+6.,H.X-42.);
                const double Front=FMath::Min(W.X+4.,B.Max.X-19.);
                TArray<FVector> Roof;
                for(int32 R=0;R<8;++R)
                for(int32 C=0;C<15;++C)
                {
                    const double T=R/7., S=(C-7.)/7.;
                    Roof.Add(FVector(FMath::Lerp(Back,Front,T)-1.7*S*S*T,
                        (Rail+5.)*S,HeaderZ+1.35*(1.-S*S)-1.8*T*T));
                }
                Cabin.Skin(Roof,8,15,Felt,true);
                // Front stays are the body-fitted cage mesh, not a second set of tubes.
                // Net is deliberately placed on the window side, not across the spectator camera.
                Group(TEXT("window_net"));
                const FVector A0(H.X-22.,A.Sign*(Rail+1.),H.Z+15.);
                const FVector A1(H.X-22.,A.Sign*(Rail+1.),H.Z+30.);
                const FVector Tip(W.X+22.,A.Sign*(Rail+5.),W.Z+4.);
                const FColor BeltWeb(37,38,41,249);
                auto Web=[&](FVector X,FVector Y,double Width,FColor Color)
                {
                    const FVector Along=(Y-X).GetSafeNormal();
                    Cabin.Box((X+Y)*.5,FVector(FVector::Dist(X,Y)*.5,.14,Width*.5),Color,
                        FRotationMatrix::MakeFromXY(Along,FVector::RightVector).ToQuat());
                };
                for(int32 Row=0;Row<4;++Row)
                {
                    const FVector L=FMath::Lerp(A0,A1,Row/3.);
                    Web(L,Tip,Row==0 || Row==3 ? 1.24 : .9,BeltWeb);
                }
                for(double T : {.18,.35,.52,.69,.86})
                    Web(FMath::Lerp(A0,Tip,T),FMath::Lerp(A1,Tip,T),1.05,BeltWeb);
                const FVector NetAnchor=Tip+FVector(7.6,0,-2.10);
                Web(Tip,NetAnchor,1.16,BeltWeb);
                const FQuat Pull=FRotationMatrix::MakeFromXY(Tip-NetAnchor,FVector::RightVector).ToQuat();
                Cabin.Enclosure(NetAnchor,FVector(1.44,.53,.97),.39,.20,DarkMetal,Pull);
                Cabin.Tube(NetAnchor+FVector(0,-.73,0),NetAnchor+FVector(0,.73,0),.34,.34,Metal,12);
                Web(Tip+FVector(1.,0,-.5),Tip+FVector(-1.,0,-5.),1.53,Strap);
                for(double Z : {2.,5.})
                {
                    const FVector Anchor=A1+FVector(-4.,0,-Z);
                    Web(A1-FVector(0,0,Z),Anchor,1.13,BeltWeb);
                    Cabin.Enclosure(Anchor,FVector(1.18,.43,.77),.29,.18,DarkMetal);
                }
            }
        }
        Group(TEXT("after_window_net"));
        const FVector Bottle(H.X-12.,-A.Sign*(DoorSide-8.),FloorZ+5.35);
        for(double Long : {-4.8,5.5})
            Cabin.Enclosure(Bottle+FVector(Long,0,-3.85),FVector(1.8,5.0,1.5),.66,.49,DarkMetal);
        Cabin.Tube(Bottle-FVector(9.5,0,0),Bottle+FVector(9.5,0,0),3.9,3.9,Strap,12);
        Cabin.Tube(Bottle+FVector(9.0,0,0),Bottle+FVector(11.1,0,0),2.2,1.7,Metal);
        Cabin.Tube(Bottle-FVector(5.9,0,0),Bottle-FVector(3.8,0,0),4.08,4.08,Coating);
        Cabin.Tube(Bottle+FVector(5.1,0,0),Bottle+FVector(7.2,0,0),4.08,4.08,Coating);

        // The pedal/boot match uses only recorded controls. No simulation writes.
        // Fixed thighs and the initial calf point are shared with the planted heel plate.
        for(int32 Side=0;Side<2;++Side)
        {
            const double S=Side==0 ? -1. : 1.;
            const FVector Hip=H+FVector(1,S*7,0), Knee=KneeFor(H,S), Foot=FootFor(H,S);
            if(!bHuman)
            {
                Cabin.Tube(Hip,Knee,6.,5.,Cloth);
                Cabin.Oval(Knee,FVector(5.2,5.2,5.2),Cloth);
            }
            A.PedalPivot[Side]=bHuman?AdultH+FVector(83.6,S*9.5,-20.1):Foot+FVector(9.6,0,-4.1);
            if(bOfficialBound)A.PedalPivot[Side]=CC0GT3TeamPoint(A.CC0Replay,FVector(41.4363655090332,Side?-18.994998931884766:-37.994998931884766,12.));
            FShape Calf,Boot,Pedal;
            Calf.Tube(FVector(-.06,0,0),FVector(1.05,0,0),4.95,3.15,Cloth);
            Boot.Oval(FVector(2,0,-1),FVector(6.0,3.45,3.2),Rubber);
            Boot.Enclosure(FVector(3.1,0,-2.45),FVector(4.65,3.13,.66),1.,.23,SeatShell);
            const double PadWidth=Side==0 ? (bCrest?3.35:3.05) : (bFlare?1.82:2.34);
            const double HalfTall=Side==0 ? 3.35 : 4.17;
            Pedal.Tube(FVector(.28,0,-1),FVector(.45,0,7.4),.61,.52,DarkMetal);
            Pedal.Enclosure(FVector(0,0,5.4),FVector(HalfTall,PadWidth,.65),
                .61,.31,bRidge?Coating:Metal,FQuat(FVector::RightVector,-PI*.5));
            for(int32 J=0;J<4;++J)
            for(double Y : {-1.,0.,1.})
            {
                const FVector P(-.68,Y*(PadWidth-.66),3.0+J*1.54);
                Pedal.Tube(P,P-FVector(.18,0,0),.29,.26,Rubber,8);
            }
            // The two meshes rotate around the same pivot. A separating plane
            // in pivot-local X remains separating at every pedal angle.
            double ToeForward=-1000., PadRearward=1000.;
            for(const FVector& Vertex : Boot.P) ToeForward=FMath::Max(ToeForward,Vertex.X-9.6);
            for(const FVector& Vertex : Pedal.P) PadRearward=FMath::Min(PadRearward,Vertex.X);
            MinBootPedalGap=FMath::Min(MinBootPedalGap,PadRearward-ToeForward);
            double ShoeFloorGap=1000.;
            for(int32 Step=0;Step<=24;++Step)
            {
                const auto Press=FQuat(FVector::RightVector,FMath::DegreesToRadians(Step*(Side==0?15.:23.)/24.));
                for(const FVector& Vertex : Boot.P)
                {
                    const auto P=Press.RotateVector(Vertex+FVector(-9.6,0,4.1))+A.PedalPivot[Side];
                    ShoeFloorGap=FMath::Min(ShoeFloorGap,P.Z-(FloorZ+4.80));
                }
            }
            MinShoeHeelGap=FMath::Min(MinShoeHeelGap,ShoeFloorGap);
            if(!bHuman) {A.Calf[Side]=Calf.Create(Seat,Mat); A.Boot[Side]=Boot.Create(Seat,Mat);}
#if !UE_BUILD_SHIPPING && WITH_EDITOR
            if(bFitStyle&&(!bFitPoseOnly||bPairProbe)&&!bFlareCandidate)FitExport.Shape(FString::Printf(TEXT("pedal_%d"),Side),Pedal,A.PedalPivot[Side]);
#endif
            if(!bFlareCandidate)A.Pedal[Side]=Pedal.Create(Seat,Mat);
            Cabin.Tube(A.PedalPivot[Side]-FVector(0,1.2,0),A.PedalPivot[Side]+FVector(0,1.2,0),.75,.75,Metal);
        }

        FShape Driver=DriverTorso(Pitch);
        FColor Shell;
        FShape Head=Helmet(Car,Shell);
        FShape PaddleFit[2];
        const double PairPaddleForward=bFlareCandidate?2.5:(bPair?(A.Style==2?2.5:1.5):0.);
        TArray<FIntPoint> FlareRimAddedRanges;
        FShape Rim=SteeringWheel(Look,Seat,Mat,A.Paddles,PairPaddleForward,
            (bPair||bFlareCandidate||bCapturePaddleSource)?PaddleFit:nullptr,bFlareCandidate?&FlareRimAddedRanges:nullptr);
#if !UE_BUILD_SHIPPING && WITH_EDITOR
        if(bPaddleSourceFrame)
        {
            bPaddleSourceConsumed=true;
            const bool bRimOK=bCapturePaddleSource&&PairPaddleForward==0.&&
                CrestCC0ShapeFingerprint(Rim,W,CrestCC0ExpectedNativeRimFaces,CrestCC0NativeRimFingerprint);
            bool bSaved=false;
            if(bRimOK)
            {
                // Ordered actual source vertices and attributes, local to the
                // wheel or respective moving paddle hinge; record both stock
                // and verified CC0 mounted frames. No scene geometry replaced.
                FBufferArchive Data;
                uint32 Magic=0x50433347u,Version=1,Sections=3;
                int32 Style=A.Style,CarIndex=Car;
                Data<<Magic;Data<<Version;Data<<Style;Data<<CarIndex;Data<<Sections;
                auto Point=[&](FVector V){Data<<V.X;Data<<V.Y;Data<<V.Z;};
                Point(W);Point(CrestCC0MountedW[0].Decode());Point(H);Point(CrestCC0AdultH[0].Decode());Point(Seat->GetComponentScale());
                auto Shape=[&](const FShape& M,int32 Role,FVector Offset)
                {
                    int32 NV=M.P.Num(),NI=M.I.Num();
                    if(NV<=0||NI<=0||NI%3||M.N.Num()!=NV||M.UV.Num()!=NV||M.C.Num()!=NV)return false;
                    Data<<Role;Data<<NV;Data<<NI;Point(Offset);
                    for(int32 I=0;I<NV;++I)
                    {
                        if(M.P[I].ContainsNaN()||M.N[I].ContainsNaN()||M.UV[I].ContainsNaN())return false;
                        Point(M.P[I]);Point(M.N[I]);auto UV=M.UV[I];Data<<UV.X;Data<<UV.Y;
                        auto C=M.C[I];Data<<C.R;Data<<C.G;Data<<C.B;Data<<C.A;
                    }
                    for(int32 I:M.I){if(I<0||I>=NV)return false;Data<<I;}
                    return true;
                };
                if(Shape(Rim,0,FVector::ZeroVector)&&Shape(PaddleFit[0],1,PaddleHinge(0))&&Shape(PaddleFit[1],2,PaddleHinge(1)))
                    bSaved=!FPaths::FileExists(PaddleSourceOut)&&FFileHelper::SaveArrayToFile(Data,*PaddleSourceOut);
                UE_LOG(LogTemp,Display,TEXT("CC0CrestPaddleSource car=%d frame=1 rim=1 rim_faces=%d R_faces=%d L_faces=%d bytes=%lld saved=%d"),Car+1,Rim.I.Num()/3,PaddleFit[0].I.Num()/3,PaddleFit[1].I.Num()/3,int64(Data.Num()),bSaved?1:0);
            }
            else UE_LOG(LogTemp,Error,TEXT("CC0CrestPaddleSource rejected car=%d frame=%d rim=%d; nothing written"),Car+1,bCapturePaddleSource?1:0,bRimOK?1:0);
        }
#endif
        // Turning around X does not change the rim's longitudinal envelope.
        double RimForward=-1000.;
        for(const FVector& Vertex:Rim.P) RimForward=FMath::Max(RimForward,Vertex.X);
        double DashRearward=1000.;
        for(const FVector& Vertex:Fairing) DashRearward=FMath::Min(DashRearward,Vertex.X);
        if(!bFlareCandidate)MinRimDashGap=FMath::Min(MinRimDashGap,DashRearward-MountedW.X-RimForward);
        // The forward interior only. Under-floor components and intentional
        // cage/door brackets are outside this dashboard clearance invariant.
        for(FVector& V:Cabin.P)
            if(V.X>=W.X+8. && V.Z>W.Z-13.) Envelope.Fit(V,2.4);
#if !UE_BUILD_SHIPPING
        if(bGroupProbe){Group(TEXT("end"));FFileHelper::SaveStringToFile(CabinGroups,*(GroupReport+TEXT(".cabin-groups.csv")));}
#endif
#if !UE_BUILD_SHIPPING && WITH_EDITOR
        if(bCC0Requested&&!bCC0Consumed&&bCoachCrest)
        {
            bCC0Consumed=true;FShape Candidate;
            const bool FrameOK=bHuman&&bCC0SourceFrame&&!bFitStyle&&
                H.Equals(CrestCC0OldH[0].Decode(),.0005)&&W.Equals(CrestCC0OldW[0].Decode(),.0005)
                &&AdultH.Equals(FVector(-41.,-28.494998931884766,34.27180480957031),.0005)
                &&Seat->GetComponentScale().Equals(FVector(1.0456273555755615,1.,1.),.0005);
            const bool RimOK=FrameOK&&CrestCC0ShapeFingerprint(Rim,W,CrestCC0ExpectedNativeRimFaces,CrestCC0NativeRimFingerprint);
            const bool CabinOK=RimOK&&CrestCC0Cabin(Cabin,Candidate);
            if(CabinOK&&A.CC0Replay.Bind(Seat,CC0Sample==TEXT("pedal-live")?FString(TEXT("neutral")):CC0Sample))
            {
                // Old rig remains until every source guard and replay transform
                // is accepted. Do not feed replay transforms to product solver.
                if(auto* Old=A.Human.Mesh.Get())Old->DestroyComponent();
                A.Human=FHumanDriverV2{};
                Cabin=MoveTemp(Candidate);
                MountedW=CrestCC0MountedW[0].Decode();AdultH=CrestCC0AdultH[0].Decode();
                A.Wheel=MountedW;
                for(int32 I=0;I<2;++I)
                {
                    if(auto* Old=A.Pedal[I].Get())Old->DestroyComponent();
                    A.PedalPivot[I]=(I?CrestCC0Pedal1Pivot[0]:CrestCC0Pedal0Pivot[0]).Decode();
                    FShape Pedal=CrestCC0Pedal(I);A.Pedal[I]=Pedal.Create(Seat,Mat);
                    Put(A.Pedal[I].Get(),A.PedalPivot[I],FQuat(FVector::RightVector,FMath::DegreesToRadians((I?23.*A.CC0Replay.Gas:15.*A.CC0Replay.Brake))));
                    Put(A.Paddles[I].Get(),MountedW+PaddleHinge(I),FQuat::Identity);
                }
                UE_LOG(LogTemp,Display,TEXT("CC0Crest native source guard PASS car=%d sample=%s cabin_faces=%d"),Car+1,*CC0Sample,Cabin.I.Num()/3);
            }
            else
            {
                UE_LOG(LogTemp,Error,TEXT("CC0Crest rejected explicit sample=%s car=%d frame=%d rim=%d cabin=%d; no CC0 driver exposed"),*CC0Sample,Car+1,FrameOK?1:0,RimOK?1:0,CabinOK?1:0);
                // If only the explicit diagnostic bypassed the old conservative
                // bound, do not publish old adult generated pieces either.
                // Original stock actor visibility is still untouched here.
                if(bHuman&&!bCrestFrame&&bCC0SourceFrame)
                {
                    if(auto* Old=A.Human.Mesh.Get())Old->DestroyComponent();
                    A.Human=FHumanDriverV2{};
                    if(CC0ScreenPanel)CC0ScreenPanel->DestroyComponent();
                    for(int32 I=0;I<2;++I)
                    {
                        if(auto* C=A.Pedal[I].Get())C->DestroyComponent();
                        if(auto* C=A.Paddles[I].Get())C->DestroyComponent();
                    }
                    return; // retain Style for profile/order validation
                }
            }
        }
        if(bFlareCandidate)
        {
            FShape Candidate;
            // Rim's original 4964 exact faces exclude only the recorded
            // newly generated brace ranges. The verified actual adjusted
            // blade and mounting shapes are exported in this same run.
            const bool RimGuard=FlareRimAddedRanges.Num()==2&&FlareShapeFingerprint(Rim,W,4964,FlareRimFingerprint,&FlareRimAddedRanges);
            if(!FlareScreenPanel||!RimGuard||!FlareCabinCandidate(Cabin,Candidate))
            {
                UE_LOG(LogTemp,Error,TEXT("GT3FlareV17 candidate rejected car=%d rim=%d; source original static assets stay visible"),Car+1,RimGuard?1:0);
                if(auto* Human=A.Human.Mesh.Get())Human->DestroyComponent();
                if(FlareScreenPanel)FlareScreenPanel->DestroyComponent();
                for(auto& P:A.Paddles)if(auto* C=P.Get())C->DestroyComponent();
                A=FSeat{};return;
            }
            Cabin=MoveTemp(Candidate);
            const FVector Delta=FlareWheelData[0].Decode()-W;
            MountedW=FlareWheelData[0].Decode();AdultH=FlarePelvisData[0].Decode();A.Wheel=MountedW;
            A.Instrument+=Delta;FlareScreenPanel->SetRelativeLocation(FlareScreenPanel->GetRelativeLocation()+Delta);
            A.bCalibratedFlare=true;
            for(int32 I=0;I<2;++I)
            {
                A.PedalPivot[I]=(I?FlarePedal1PivotData[0]:FlarePedal0PivotData[0]).Decode();
                FShape Pedal=FlareMovingPedal(I);
                A.Pedal[I]=Pedal.Create(Seat,Mat);
                FitExport.Shape(FString::Printf(TEXT("pedal_%d"),I),Pedal,A.PedalPivot[I]);
            }
            MinRimDashGap=FMath::Min(MinRimDashGap,45.-MountedW.X-RimForward);
            UE_LOG(LogTemp,Display,TEXT("GT3FlareV17 physical candidate source guard PASS car=%d faces=%d H=%s W=%s"),
                Car+1,Cabin.I.Num()/3,*AdultH.ToString(),*MountedW.ToString());
        }
        if(bFitStyle&&(!bFitPoseOnly||bPairProbe||bFlareCandidate))
        {
            FitExport.Shape(TEXT("generated_cabin"),Cabin);FitExport.Shape(TEXT("wheel_neutral"),Rim,MountedW);
            if(bPair||bFlareCandidate)for(int32 I=0;I<2;++I)
            {
                const double Sign=I?1.:-1.;
                FitExport.Shape(FString::Printf(TEXT("paddle_%d"),I),PaddleFit[I],MountedW+PaddleHinge(I)+FVector(PairPaddleForward,-Sign,0));
            }
            const FString File=FitBase+FString::Printf(TEXT(".%d.bin"),A.Style);
            if(!FPaths::FileExists(File))
                UE_LOG(LogTemp,Display,TEXT("GT3DriverFitExport style=%d candidate=%d sections=%d bytes=%lld ok=%d H=%s W=%s Adult=%s"),A.Style,bHuman?1:0,FitExport.Sections,int64(FitExport.Data.Num()),FitExport.Finish(File)?1:0,*H.ToString(),*MountedW.ToString(),*AdultH.ToString());
        }
#endif
        A.Static=Cabin.Create(Seat,Mat);
        if(!bHuman) {A.Torso=Driver.Create(Seat,Mat); A.Head=Head.Create(Seat,Mat);}
        A.Rim=Rim.Create(Seat,Mat);
#if !UE_BUILD_SHIPPING && WITH_EDITOR
        if(A.CC0Replay.Get())Put(A.Rim.Get(),A.Wheel,FQuat::Identity);
#endif
        for(int32 Side=0;Side<2;++Side)
        {
            FShape Upper,Lower,Hand,Fingers;
            const double S=Side ? 1. : -1.;
            const FColor Accent(Shell.R,Shell.G,Shell.B,240);
            SuitSleeve(Upper,true,S,Accent);
            SuitSleeve(Lower,false,S,Accent);
            Hand.Oval(FVector(-.15,0.,.10),FVector(3.24,2.30,3.71),Glove,FQuat::Identity,10,18);
            Hand.Oval(FVector(-1.79,0.,.33),FVector(1.63,2.11,2.93),GloveTop,FQuat::Identity,10,16);
            // Fitted back-of-hand pad above the bending fingers.
            Hand.Oval(FVector(-2.21,S*.13,.32),FVector(1.34,1.98,2.48),Glove,FQuat::Identity,10,16);
            for(double Offset:{-.65,.05,.75})
                Hand.Tube(FVector(-3.36,S*.55,Offset+.64),FVector(-3.55,-S*.36,Offset+.19),.105,.105,Accent,8);
            for(int32 F=0;F<4;++F)
            {
                auto& Target=F<2 ? Hand : Fingers;
                const FVector Knuckle=F<2 ? FVector::ZeroVector : FVector(-.25,S*.70,.50);
                const double Level=F*1.41-2.17;
                const FVector RootFinger=FVector(-.65,S*1.42,Level)-Knuckle;
                const FVector Fold=FVector(1.04,S*1.74,Level+.08)-Knuckle;
                const FVector Tip=FVector(2.69,S*.08,Level+.18)-Knuckle;
                Target.Tube(RootFinger,Fold,.83,.82,Glove,12);
                Target.Oval(Fold,FVector(.84,.81,.77),Glove,FQuat::Identity,6,12);
                Target.Tube(Fold,Tip,.82,.69,Glove,12);
                Target.Oval(Tip,FVector(.72,.69,.67),Seam,FQuat::Identity,6,12);
                Target.Tube(Fold+FVector(.21,S*.70,0.),Tip+FVector(.50,S*.29,0.),.075,.071,Seam,8);
            }
            Hand.Tube(FVector(-1.66,-S*1.01,.35),FVector(-1.19,-S*2.02,1.71),1.11,.99,Glove,15);
            Hand.Tube(FVector(-1.19,-S*2.02,1.71),FVector(.22,-S*2.68,2.49),.99,.81,Glove,15);
            Hand.Oval(FVector(.22,-S*2.68,2.49),FVector(.82,.80,.78),Glove);
            Hand.Tube(FVector(-2.39,-S*2.26,1.77),FVector(-.59,-S*3.01,2.46),.114,.102,Seam,9);
            if(!bHuman)
            {
                A.Upper[Side]=Upper.Create(Seat,Mat); A.Lower[Side]=Lower.Create(Seat,Mat); A.Glove[Side]=Hand.Create(Seat,Mat);
                A.Fingers[Side]=Fingers.Create(Seat,Mat);
            }
        }

        Seat->SetVisibility(false,false); Wheel->SetVisibility(false,false);
        Display->SetVisibility(false,false); if(Harness) {Harness->SetVisibility(false,false);}
        if(TubDash) {TubDash->SetVisibility(false,false);}
        if(Liner) {Liner->SetVisibility(false,false);} // belt-height placeholder, not a floor
        ++Bound; if(bTrim) ++TrimBound;
    }
};

void FGT3Cockpit::Bind(UWorld* World,const TArray<TArray<TWeakObjectPtr<AActor>>>& Actors,const FTrackGeometry& Geometry,bool bDriverFigureV2)
{
    Track=&Geometry;
    if(!World || FSimAppOptions::Get().bNoGT3Cockpit) {return;}
    auto* Mat=LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/Materials/M_GT3CabinStable.M_GT3CabinStable"));
    if(!Mat) Mat=LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/CabinSurfaces/M_GT3CabinSurfaces.M_GT3CabinSurfaces"));
    // Optional asset does not change legacy geometry or the default cook.
    auto* HumanAsset=bDriverFigureV2?LoadObject<USkeletalMesh>(nullptr,
        TEXT("/Game/DriverRedesign20261229/DriverCrestAdult.DriverCrestAdult")):nullptr;
    const bool bTrim=Mat!=nullptr;
    if(!Mat) Mat=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Cockpit/M_GT3Cockpit.M_GT3Cockpit"));
    if(!Mat) {return;} // Never hide original furniture if the add-on is unavailable.
    auto* ScreenMat=LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/RaceDisplay/M_GT3RaceDisplay.M_GT3RaceDisplay"));
    const bool bGearScreen=ScreenMat!=nullptr;
    if(!ScreenMat)
        ScreenMat=LoadObject<UMaterialInterface>(nullptr,
            TEXT("/Game/Spike/Instruments/M_GT3Instruments.M_GT3Instruments"));
    Seats.SetNum(Actors.Num());
    TMap<const UStaticMesh*,FCabinEnvelope> Envelopes;
    TMap<const UStaticMesh*,TPair<double,int32>> HeadFits;
const bool bOfficialTeam=bDriverFigureV2&&(OfficialDriverRuntime::Enabled()||DriverQaOptions::GT3OfficialAdultPreview());
#if !UE_BUILD_SHIPPING && WITH_EDITOR
    TSet<int32> FitStyles;FString FitBase,FitOut;
    FString CC0Sample;
    const bool bCC0Requested=bDriverFigureV2&&!DriverQaOptions::NullRHI()
        && DriverQaOptions::CC0CrestSample(CC0Sample);
    bool bCC0Consumed=false;
    FString PaddleSourceOut,PaddleSourceReport;
    const bool bPaddleSourceRequested=!bCC0Requested&&bDriverFigureV2&&
        DriverQaOptions::NullRHI()&&
        DriverQaOptions::CC0CrestPaddleSource();
    if(bPaddleSourceRequested&&DriverQaOptions::GT3CockpitReport().Read(PaddleSourceReport))
    {
        FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("../target"));
        FPaths::NormalizeDirectoryName(Root);FPaths::CollapseRelativeDirectories(Root);
        FString Full=FPaths::ConvertRelativePathToFull(PaddleSourceReport);FPaths::NormalizeFilename(Full);FPaths::CollapseRelativeDirectories(Full);
        if(Full.StartsWith(Root+TEXT("/"),ESearchCase::IgnoreCase)&&Full.EndsWith(TEXT("cockpit.crest-paddle-source")))
            PaddleSourceOut=Full+TEXT(".bin");
    }
    bool bPaddleSourceConsumed=false;
    if(DriverQaOptions::CC0LODProof())ReportCC0PrivateLOD();
    if(bDriverFigureV2&&DriverQaOptions::NullRHI()&&DriverQaOptions::GT3CockpitReport().Read(FitBase)&&(FitBase.EndsWith(TEXT(".allfit"))||FitBase.EndsWith(TEXT(".allpose"))||FitBase.EndsWith(TEXT(".flarelongfit"))||FitBase.EndsWith(TEXT(".v17pairfit"))||FitBase.EndsWith(TEXT(".v17pairpose"))||FitBase.EndsWith(TEXT(".v17flarepose")))&&DriverQaOptions::Out().Read(FitOut))
    {
        FString Project=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT(".."));FPaths::NormalizeDirectoryName(Project);FPaths::CollapseRelativeDirectories(Project);
        FitBase=FPaths::ConvertRelativePathToFull(FitBase);FPaths::NormalizeFilename(FitBase);FPaths::CollapseRelativeDirectories(FitBase);
        FitOut=FPaths::ConvertRelativePathToFull(FitOut);FPaths::NormalizeDirectoryName(FitOut);FPaths::CollapseRelativeDirectories(FitOut);
        if(!FitBase.StartsWith(FitOut+TEXT("/"),ESearchCase::IgnoreCase)||!FitOut.StartsWith(Project+TEXT("/"),ESearchCase::IgnoreCase))FitBase.Reset();
    }
    else FitBase.Reset();
    const bool bFitPoseOnly=FitBase.EndsWith(TEXT(".allpose"))||FitBase.EndsWith(TEXT(".v17pairpose"))||FitBase.EndsWith(TEXT(".v17flarepose")); const bool bFlareLong=FitBase.EndsWith(TEXT(".flarelongfit"));
    const bool bPairProbe=FitBase.EndsWith(TEXT(".v17pairfit"))||FitBase.EndsWith(TEXT(".v17pairpose"));
    const bool bFlareProbe=FitBase.EndsWith(TEXT(".v17flarepose"));
    auto* PairAsset=(bPairProbe||bFlareProbe)?LoadObject<USkeletalMesh>(nullptr,TEXT("/Game/DriverRedesign20261229/Anatomical/DriverCrestAdultAnatomical.DriverCrestAdultAnatomical")):nullptr;
#endif
    FBindContext Builder{Actors,Seats,Mat,ScreenMat,HumanAsset,bTrim,bGearScreen,bDriverFigureV2,bOfficialTeam,Envelopes,HeadFits,
        Bound,DashBound,StayFeet,TrimBound,GearDiscs,RearBound,MinConsoleGap,MinBootPedalGap,MinShoeHeelGap,MinRimDashGap,MinConsoleDashGap,MinInstrumentSightGap
#if !UE_BUILD_SHIPPING && WITH_EDITOR
        ,FitStyles,FitBase,CC0Sample,PaddleSourceOut,bCC0Requested,bCC0Consumed,bPaddleSourceConsumed,bFitPoseOnly,bFlareLong,bPairProbe,bFlareProbe,PairAsset
#endif
    };
    for(int32 Car=0;Car<Actors.Num();++Car)Builder.BindSeat(Car);
}

FVector FGT3Cockpit::PassengerMotion(const FSimRecording& R,double Seconds,int32 Car,FRotator& Angle) const
{
    Angle=FRotator::ZeroRotator;
    if(!Seats.IsValidIndex(Car) || R.NumPublished()<24) return FVector::ZeroVector;
    const double Tick=Seconds*SimFrameHz;
    const int64 Last=FMath::Min<int64>(FMath::FloorToInt64(Tick),R.NumPublished()-1);
    if(Last<24 || Car>=int32(R.Get(Last).CarCount)) return FVector::ZeroVector;
    const auto Sample=[&](int64 I,int64 Step)
    {
        const auto P=[&](int64 K){return SimCoords::ToUeLocation(R.Get(K).Body[Car].position);};
        if(I<Step*2) return FVector::ZeroVector;
        return (P(I)-2.*P(I-Step)+P(I-Step*2))*(double(SimFrameHz*SimFrameHz)/(100.*Step*Step));
    };
    const FQuat Basis=SimCoords::ToUeRotation(R.Get(Last).Body[Car].orientation);
    const auto At=[&](int64 Frame)
    {
        FVector Sum=FVector::ZeroVector;
        double Weight=0.;
        // Finite damped spring impulse response with slight rebound. Only
        // past recorded ticks are used, so pause and seek reproduce the pose.
        for(int32 I=0;I<10;++I)
        {
            const double T=(I+.5)*.046;
            const double W=FMath::Exp(-12.*T)*FMath::Sin(14.*T);
            Sum+=Basis.UnrotateVector(Sample(Frame-I*3,6))*W;
            Weight+=W;
        }
        return Sum/FMath::Max(.05,Weight);
    };
    const double Frac=FMath::Clamp(Tick-double(Last),0.,1.);
    const int64 Next=FMath::Min<int64>(Last+1,R.NumPublished()-1);
    const FVector G=FMath::Lerp(At(Last),At(Next),Frac);
    const FVector Quick=Basis.UnrotateVector(FMath::Lerp(Sample(Last,3),Sample(Next,3),Frac));
    // A short vertical kick is sourced only from the sharp part of the
    // recorded chassis acceleration (kerb/contact/track transition).
    const double Kick=FMath::Clamp(Quick.Z-G.Z,-10.,10.);
    Angle=FRotator(FMath::Clamp(.068*G.X-.027*Kick,-1.18,1.18),
        FMath::Clamp(-.040*G.Y,-.82,.82),FMath::Clamp(-.097*G.Y,-1.55,1.55));
    return FVector(FMath::Clamp(-.18*G.X,-2.2,2.2),FMath::Clamp(-.16*G.Y,-2.35,2.35),
        FMath::Clamp(-.036*G.Z-.042*Kick,-.82,.82));
}

double FGT3Cockpit::DriverGaze(const FSimRecording& R,int64 Frame,int32 Car,double Degrees,bool& bMirrorCheck,bool bHumanMotion) const
{
    bMirrorCheck=false;
    if(!Track) return Degrees*.19;
    const auto& F=R.Get(Frame);
    const auto& Own=F.Status[Car];
    if(Own.pit_phase!=SIM_PIT_RACING || Own.speed_mps<5.) return Degrees*.13;
    const FVector Pos=SimCoords::ToUeLocation(F.Body[Car].position);
    const FQuat Basis=SimCoords::ToUeRotation(F.Body[Car].orientation);
    const double LookAhead=bHumanMotion?Own.speed_mps*FMath::Lerp(HumanDriverMotion::GT3.LookSecondsSlow,HumanDriverMotion::GT3.LookSecondsFast,FMath::Clamp(Own.speed_mps/75.,0.,1.)):FMath::Clamp(Own.speed_mps*.84,12.,37.);
    const FVector Ahead=Basis.UnrotateVector(Track->ToUe(Own.s+LookAhead,Own.t*.48)-Pos);
    const double YawLimit=bHumanMotion?30.:16.;
    double Yaw=FMath::Clamp(.70*FMath::RadiansToDegrees(FMath::Atan2(Ahead.Y,FMath::Max(100.,Ahead.X))),-YawLimit,YawLimit);
    if(FMath::Abs(Yaw)>10. || F.Pedals[Car].brake>.48 || Own.speed_mps<13.) return Yaw;
    auto Quarter=[](const FSimFrame& S,int32 Self,int32 Other)
    {
        const FVector Ref=SimCoords::ToUeLocation(S.Body[Self].position);
        return SimCoords::ToUeRotation(S.Body[Self].orientation).UnrotateVector(
            SimCoords::ToUeLocation(S.Body[Other].position)-Ref);
    };
    double Best=2300.;
    int32 OtherCar=INDEX_NONE;
    FVector Threat=FVector::ZeroVector;
    for(int32 Other=0;Other<int32(F.CarCount);++Other)
    {
        if(Other==Car || F.Status[Other].run_state!=SIM_RUN_RUNNING || F.Status[Other].pit_phase!=SIM_PIT_RACING ||
            F.Status[Other].speed_mps<Own.speed_mps-1.2 ||
            FMath::Abs(Track->Delta(Own.s,F.Status[Other].s))>25.) continue;
        const FVector V=Quarter(F,Car,Other);
        if(V.X< -210. && V.X> -Best && FMath::Abs(V.Y)>95. && FMath::Abs(V.Y)<520.)
        {Best=-V.X; OtherCar=Other; Threat=V;}
    }
    if(OtherCar==INDEX_NONE) return Yaw;
    // Only the onset of a new/closing rear-quarter presence triggers a
    // glance. An unchanged neighbour yields neutral gaze after ~0.6 s.
    for(int32 Age=3;Age<=39 && Frame>=Age;Age+=3)
    {
        const FVector Past=Quarter(R.Get(Frame-Age),Car,OtherCar);
        if(Past.X< -2310. || Past.X> -195. || FMath::Abs(Past.Y)<88. || FMath::Abs(Past.Y)>535. || Past.Y*Threat.Y<0.)
        {
            const double T=double(Age)/SimFrameHz;
            const double Blend=FMath::SmoothStep(0.,.11,T)*(1.-FMath::SmoothStep(.40,.66,T));
            bMirrorCheck=Blend>.1;
            return FMath::Lerp(Yaw,FMath::Sign(Threat.Y)*32.,Blend);
        }
    }
    return Yaw;
}

void FGT3Cockpit::Apply(int32 Car,const FSimRecording& Recording,int64 Frame,int64 Next,double Alpha)
{
    if(!Seats.IsValidIndex(Car)) {return;}
    auto& A=Seats[Car];
    if(!A.Rim.IsValid() || (A.LastFrame==Frame && FMath::Abs(A.LastAlpha-Alpha)<1.e-4)) {return;}
    A.LastFrame=int32(Frame); A.LastAlpha=Alpha;
    const auto& Now=Recording.Get(Frame);
    const auto& Then=Recording.Get(Next);
    if(Car>=int32(Now.CarCount) || Car>=int32(Then.CarCount)) {return;} // per-car arrays hold CarCount entries
    if(auto* Dash=A.Dash.Get())
    {
        // A discrete value: the selected frame, not an interpolation or speed estimate.
        const int32 Gear=Now.Gear[Car];
        if(Gear!=A.LastGear)
        {
            static const FName GearKey(TEXT("Gear"));
            Dash->SetScalarParameterValue(GearKey,float(Gear));
            A.LastGear=Gear;
            if(Gear>=-1 && Gear<=9) GearMask|=1u<<(Gear+1);
            ++GearUpdates;
        }
        const auto Q=[](double Value,double Max,int32 Steps)
        {
            return FMath::RoundToInt(FMath::Clamp(FMath::IsFinite(Value) ? Value/Max : 0.,0.,1.)*Steps);
        };
        const double EngineRpm=FMath::Lerp(Now.EngineRpm[Car],Then.EngineRpm[Car],Alpha);
        const FIntVector4 Values(
            Q(FMath::Lerp(Now.Status[Car].speed_mps,Then.Status[Car].speed_mps,Alpha)*3.6,399.,399),
            RaceGT3ShiftLamps::Lit(EngineRpm,A.TachLimit),
            Q(FMath::Lerp(Now.Pedals[Car].throttle,Then.Pedals[Car].throttle,Alpha),1.,24),
            Q(FMath::Lerp(Now.Pedals[Car].brake,Then.Pedals[Car].brake,Alpha),1.,24));
        if(FMath::IsFinite(EngineRpm)) A.PeakRpm=FMath::Max(A.PeakRpm,FMath::RoundToInt(EngineRpm));
        PeakRpm=FMath::Max(PeakRpm,A.PeakRpm);
        A.PeakLamps=FMath::Max(A.PeakLamps,Values.Y);
        if(Values!=A.Displayed)
        {
            static const FName SpeedKey(TEXT("Speed")), RpmKey(TEXT("Rpm")), GasKey(TEXT("Gas")), BrakeKey(TEXT("Brake"));
            if(Values.X!=A.Displayed.X) Dash->SetScalarParameterValue(SpeedKey,float(Values.X));
            if(Values.Y!=A.Displayed.Y) Dash->SetScalarParameterValue(RpmKey,float(Values.Y)/RaceGT3ShiftLamps::Count);
            if(Values.Z!=A.Displayed.Z) Dash->SetScalarParameterValue(GasKey,Values.Z/24.f);
            if(Values.W!=A.Displayed.W) Dash->SetScalarParameterValue(BrakeKey,Values.W/24.f);
            A.Displayed=Values;
            ++DashUpdates;
            PeakSpeed=FMath::Max(PeakSpeed,Values.X);

            PeakGas=FMath::Max(PeakGas,Values.Z*100/24);
            PeakBrake=FMath::Max(PeakBrake,Values.W*100/24);
        }
    }
    // Explicit common driver mode reads the actual recorded controls.
    // Exact Crest static/pedal diagnostics remain editor-only.
    // Explicit diagnostic only. Static samples immutable. pedal-live reads
    // actual recorded normalized controls and uses measured heel contact +
    // true two-link leg IK; upper body and rim remain fixed neutral.
    if(A.CC0Replay.Get())
    {
        if(OfficialDriverRuntime::Enabled()||DriverQaOptions::GT3OfficialAdultPreview())
        {
            const double B=FMath::Lerp(double(Now.Pedals[Car].brake),double(Then.Pedals[Car].brake),Alpha);
            const double G=FMath::Lerp(double(Now.Pedals[Car].throttle),double(Then.Pedals[Car].throttle),Alpha);
            const double Degrees=FMath::Lerp(HumanDriverMotion::WheelDegrees(Now,Car,Now.bSteeringValid?0.:RoadSteer(Now,Car)),HumanDriverMotion::WheelDegrees(Then,Car,Then.bSteeringValid?0.:RoadSteer(Then,Car)),Alpha);
            const FQuat Turn(ColumnAxis,-FMath::DegreesToRadians(Degrees));
            const auto Shift=RaceDriver::Paddle(Recording,Frame,Alpha,Car);bool bMirror=false;
            const double Gaze=DriverGaze(Recording,Frame,Car,Degrees,bMirror,true);
            const bool Valid=ApplyCC0GT3TeamMotion(A.CC0Replay,B,G,Turn,Gaze,Shift.Side,Shift.Pull,Frame,Alpha);
            A.CC0Replay.Get()->SetVisibility(Valid);
            Put(A.Rim.Get(),A.Wheel,Turn);
            for(int32 I=0;I<2;++I){A.PedalPivot[I]=CC0GT3TeamPoint(A.CC0Replay,FVector(41.4363655090332,I?-18.994998931884766:-37.994998931884766,12.));const FQuat Pull(FVector::UpVector,(I?1.:-1.)*FMath::DegreesToRadians(I==Shift.Side?12.5*Shift.Pull:0.));Put(A.Paddles[I].Get(),A.Wheel+Turn.RotateVector(PaddleHinge(I)),Turn*Pull);Put(A.Pedal[I].Get(),A.PedalPivot[I],FQuat(FVector::RightVector,FMath::DegreesToRadians(I?23.*G:15.*B)));}
            return;
        }
#if !UE_BUILD_SHIPPING && WITH_EDITOR
        static const bool bPedalLive=[](){FString Sample;return DriverQaOptions::CC0CrestSample(Sample)&&Sample==TEXT("pedal-live");}();
        if(bPedalLive)
        {
            const double B=FMath::Lerp(double(Now.Pedals[Car].brake),double(Then.Pedals[Car].brake),Alpha);
            const double G=FMath::Lerp(double(Now.Pedals[Car].throttle),double(Then.Pedals[Car].throttle),Alpha);
            if(!ApplyCC0RecordedPedals(A.CC0Replay,B,G,Frame,Alpha))
            {
                A.CC0Replay.Get()->SetVisibility(false);
                UE_LOG(LogTemp,Error,TEXT("CC0PedalRecorded failed frame=%lld alpha=%.9f brake=%.9f gas=%.9f; no asserted valid pose"),Frame,Alpha,B,G);
                return;
            }
        }
        Put(A.Rim.Get(),A.Wheel,FQuat::Identity);
        for(int32 I=0;I<2;++I)
        {
            Put(A.Paddles[I].Get(),A.Wheel+PaddleHinge(I),FQuat::Identity);
            Put(A.Pedal[I].Get(),A.PedalPivot[I],FQuat(FVector::RightVector,
                FMath::DegreesToRadians(I?23.*A.CC0Replay.Gas:15.*A.CC0Replay.Brake)));
        }
        return;
#endif
    }
    bool bHumanMotion=A.Human.IsBound();
#if !UE_BUILD_SHIPPING
    bHumanMotion &= !bQAMotionBaseline;
#endif
    const auto DegreesAt=[&](const FSimFrame& F)
    {
        return bHumanMotion?HumanDriverMotion::WheelDegrees(F,Car,F.bSteeringValid?0.:RoadSteer(F,Car)):
            FMath::Clamp(FMath::RadiansToDegrees(RoadSteer(F,Car))*8.4,-53.,53.);
    };
    const double Road=FMath::Lerp(RoadSteer(Now,Car),RoadSteer(Then,Car),Alpha);
    const double Length=Track?Track->Length:0.;
    const double Surface=bHumanMotion?FMath::Lerp(HumanDriverMotion::SurfaceFeel(Now,Car,Length),HumanDriverMotion::SurfaceFeel(Then,Car,Length),Alpha):0.;
    const double InputDegrees=bHumanMotion?FMath::Lerp(DegreesAt(Now),DegreesAt(Then),Alpha):FMath::Clamp(FMath::RadiansToDegrees(Road)*8.4,-53.,53.);
    // A rough loaded surface moves the rim and both hands together, never
    // disconnected grip jitter. The small physical feedback is bounded.
    const double Degrees=bHumanMotion?FMath::Clamp(InputDegrees+Surface*.25,-HumanDriverMotion::GT3.WheelLimitDeg,HumanDriverMotion::GT3.WheelLimitDeg):InputDegrees;
    const FQuat Turn(ColumnAxis, -FMath::DegreesToRadians(Degrees));
    const auto LoadAt=[&](int64 F){return bHumanMotion?HumanDriverMotion::LoadedAcceleration(Recording,F,Car):RaceDriver::Acceleration(Recording,F,Car);};
    const FVector G=FMath::Lerp(LoadAt(Frame),LoadAt(Next),Alpha);
    const double Fore=RaceCrewMotion::Restraint(-G.X*.23,HeadForeMin,HeadForeMax);
    const double Side=RaceCrewMotion::Restraint(-G.Y*.21,-HeadSideMax,HeadSideMax);
    const double Heave=RaceCrewMotion::Restraint(-G.Z*.06,-HeadHeave,HeadHeave);

    const FVector BodyShift=bHumanMotion?FVector::ZeroVector:FVector(Fore*.30,Side*.32,Heave*.35);
    const FQuat Lean(bHumanMotion?HumanDriverMotion::SpineLean(Fore,Side):FRotator(-Fore*1.5,0.,-Side*1.85));
    const FVector HeadAt(A.Hip.X-3.2+Fore,A.Hip.Y+Side,
                         FMath::Min(A.Hip.Z+HeadStand+Heave,A.HeadLimit));
    // Share the seven overlapping observations between the two interpolants.
    // Work only from the recorded wheel and opponent positions at each sample.
    bool bMirror=false;
    double Cue[8];
    const bool bAdvance=Next==Frame+1 && Alpha>0.;
    for(int32 K=0;K<(bAdvance?8:7);++K)
    {
        const int64 Id=FMath::Max<int64>(0,Frame+K-6);
        bool bCheck=false;
        const double WheelDegrees=DegreesAt(Recording.Get(Id));
        Cue[K]=DriverGaze(Recording,Id,Car,WheelDegrees,bCheck,bHumanMotion);
        if(K==6 || K==7) bMirror|=bCheck;
    }
    const double GazeA=RaceCrewMotion::Gaze([&](int Age){return Cue[6-Age];});
    const double GazeB=bAdvance?RaceCrewMotion::Gaze([&](int Age){return Cue[7-Age];}):GazeA;
    const double Yaw=FMath::Lerp(GazeA,GazeB,Alpha);
    MaxDriverYaw=FMath::Max(MaxDriverYaw,FMath::Abs(Yaw));
    if(bMirror) ++DriverMirrorSamples;
    // Keep the visual horizon steadier than the shoulders. A cornering gaze
    // counteracts outward roll, without rolling into a straight-line mirror check.
    const double CounterLean=FMath::Clamp(-Side*Yaw*.045,0.,1.45);
    const FQuat Look(FRotator(Fore*-1.22+Surface*.65,Yaw,-Side*1.55+FMath::Sign(Side)*CounterLean+Surface*.45));
    Put(A.Rim.Get(),A.Wheel,Turn);
    Put(A.Torso.Get(),A.Hip+BodyShift,Lean);
    Put(A.Head.Get(),HeadAt,Look);
    auto Shift=RaceDriver::Paddle(Recording,Frame,Alpha,Car);
    double PairApproach=-1.;
#if !UE_BUILD_SHIPPING && WITH_EDITOR
    if(A.bCalibratedPair||A.bCalibratedFlare)
    {
        const auto PaddleCue=GT3AdjustedPaddleCue(Recording,Frame,Alpha,Car);
        Shift.Side=PaddleCue.Side;Shift.Pull=PaddleCue.bSupported?PaddleCue.Pull:0.;Shift.Curl=0.;
        PairApproach=PaddleCue.bSupported?PaddleCue.Approach:-1.;
    }
#endif
    for(int32 I=0;I<2;++I)
    {
        const double S=I ? 1. : -1.;
        const FVector Grip=A.Wheel+Turn.RotateVector(FVector(.45,S*12.05,1.4));
        const FVector Shoulder=A.Hip+BodyShift+Lean.RotateVector(FVector(-3.0,S*12.7,18.0));
        const FVector Wrist=Grip+Turn.RotateVector(FVector(-2.35,0.,-1.2));
        const auto Arm=RaceAnatomy::Arm(Shoulder,Wrist,FVector(-.45,S*.66,-1.),28.,25.5);
        Limb(A.Upper[I].Get(),Arm.Root,Arm.Joint,ArmSpan);
        Limb(A.Lower[I].Get(),Arm.Joint,Arm.Tip,ArmSpan);
        Put(A.Glove[I].Get(),Grip,Turn);
        const bool bMoving=Shift.Side==I;
        const double Curl=bMoving ? Shift.Curl : 0.;
        const double Pull=bMoving ? Shift.Pull : 0.;
        FVector Pivot=PaddleHinge(I);
#if !UE_BUILD_SHIPPING && WITH_EDITOR
        if(A.bCalibratedFlare)Pivot+=FVector(GT3FlareAdjustedPaddle.ForwardCm,-S,0);
        else if(A.bCalibratedPair)Pivot+=FVector(GT3RidgeMesaAdjustedPaddles[A.Style-2].ForwardCm,-S,0);
#endif
        const FQuat PaddleTurn(FVector::UpVector,S*FMath::DegreesToRadians(12.5*Pull));
        Put(A.Paddles[I].Get(),A.Wheel+Turn.RotateVector(Pivot),Turn*PaddleTurn);
        const FVector FingerRoot(-.25,S*(.70-.38*Curl),.50);
        const FQuat FingerCurl(FVector::UpVector,-S*FMath::DegreesToRadians(61.*Curl));
        Put(A.Fingers[I].Get(),Grip+Turn.RotateVector(FingerRoot),Turn*FingerCurl);
        if(Pull>.01)
        {
            ++ShiftSamples[I];
            MaxPaddle[I]=FMath::Max(MaxPaddle[I],12.5*Pull);
        }
        if(auto* Part=A.Glove[I].Get())
            MaxGripError=FMath::Max(MaxGripError,(Part->GetRelativeLocation()-Grip).Size());
    }
    FQuat HumanPress[2];
    for(int32 I=0;I<2;++I)
    {
        const double S=I==0 ? -1. : 1.;
        const double V0=I==0 ? Now.Pedals[Car].brake : Now.Pedals[Car].throttle;
        const double V1=I==0 ? Then.Pedals[Car].brake : Then.Pedals[Car].throttle;
        const double Input=FMath::Clamp(FMath::Lerp(V0,V1,Alpha),0.,1.);
        const double Deflection=Input*(I==0 ? 15. : 23.);
        const FQuat Press(FVector::RightVector,FMath::DegreesToRadians(Deflection));
        HumanPress[I]=Press;
        const FVector Pivot=A.PedalPivot[I];
        const FVector Foot=Pivot+Press.RotateVector(FVector(-9.6,0,4.1));
        Put(A.Pedal[I].Get(),Pivot,Press);
        Put(A.Boot[I].Get(),Foot,Press);
        Limb(A.Calf[I].Get(),KneeFor(A.Hip,S),Foot);
        MaxPedal[I]=FMath::Max(MaxPedal[I],Deflection);
    }
    if(A.Human.IsBound())
    {
        const bool bValid=A.Human.Apply(A.Wheel,Turn,BodyShift,Lean,Look,FVector(Fore,Side,Heave),A.PedalPivot,HumanPress,Shift.Side,Shift.Pull,bHumanMotion,HumanDriverMotion::NeckFlex(Fore,Side,Heave,Surface),PairApproach);
        A.HumanShiftSide=Shift.Side;A.HumanShiftPull=Shift.Pull;
        // A failed pose is not a successful reference-pose or legacy fallback:
        // hide it for this frame rather than show hands detached from moving
        // controls. The next pose is evaluated independently (seek-stable).
        A.Human.SetPoseVisible(bValid);
        #if !UE_BUILD_SHIPPING
        if(bValid && DriverQaOptions::GT3CockpitReport().IsSet())
        {
            A.Human.CheckSeekSample(Frame,Alpha);
            if(A.QAMotionRows.Num()<1600)
            {
                const double RenderError=FMath::RadiansToDegrees(A.Rim->GetRelativeRotation().Quaternion().AngularDistance(Turn));
                double WristQA[8];ReadHumanDriverWristQA(A.Human,WristQA);
                A.QAMotionRows.Add(FString::Printf(TEXT("%lld,%.5f,%d,%d,%d,%.6f,%.6f,%.6f,%.6f,%.6f,%.4f,%.4f,%d,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f\n"),
                    Frame,Alpha,Car+1,bHumanMotion?2:1,Now.bSteeringValid?1:0,Now.bSteeringValid?double(Now.Steering[Car]):0.,
                    FMath::RadiansToDegrees(Road)*8.4,Degrees,RenderError,A.Human.LastHandTargetError,Now.Pedals[Car].brake,Now.Pedals[Car].throttle,
                    Shift.Side,Shift.Pull,G.X,G.Y,G.Z,Yaw,Lean.Rotator().Pitch,A.Human.LastBodyLean.Pitch,A.Human.LastBodyLean.Roll,
                    A.Human.LastNeckPoint.X,Surface,WristQA[0],WristQA[1],WristQA[2],WristQA[3],WristQA[4],WristQA[5],WristQA[6],WristQA[7]));
            }
        }
        #endif
        if(!bValid)
        {
            ++A.HumanPoseFailures;
            if(A.HumanPoseFailures==1) UE_LOG(LogTemp,Error,TEXT("SIMAPP adult driver pose rejected car=%d"),Car);
        }
    }
    ++PoseUpdates;
    MaxSteering=FMath::Max(MaxSteering,FMath::Abs(Degrees));
    MaxHeadFore=FMath::Max(MaxHeadFore,FMath::Abs(Fore));
    MaxHeadSide=FMath::Max(MaxHeadSide,FMath::Abs(Side));
}

FVector FGT3Cockpit::MirrorAnchor(int32 Car) const
{
    return FVector(Seats.IsValidIndex(Car)?(Seats[Car].Wheel.X+35.5)*Seats[Car].CameraX:52.,0.,113.);
}

bool FGT3Cockpit::View(int32 Car,FVector& Eye,FVector& Target) const
{
    if(!Seats.IsValidIndex(Car) || !Seats[Car].Rim.IsValid()) {return false;}
    const auto& A=Seats[Car];
    Eye=FVector(A.Hip.X-29.,-A.Sign*31.,FMath::Min(102.5,A.HeadLimit-1.3));
    Target=FVector(A.Wheel.X+12.,A.Sign*17.,A.Wheel.Z+4.0);
    // The director transforms these positions by wheelbase/2.75 too.
    Eye.X*=A.CameraX; Target.X*=A.CameraX;
    return true;
}

bool FGT3Cockpit::FeetView(int32 Car,FVector& Eye,FVector& Target) const
{
    if(!Seats.IsValidIndex(Car) || !Seats[Car].Rim.IsValid())return false;
    const auto& A=Seats[Car];
#if !UE_BUILD_SHIPPING && WITH_EDITOR
    if(A.CC0Replay.Get())
    {
        // Forward inside the driver footwell, not behind the knee. Exact
        // neutral source rays from x20/y-10/z38 to each tread avoid hard
        // trim; shoe contact itself remains naturally in the near view.
        Eye=CrestCC0AdultH[0].Decode()+FVector(61.,-A.Sign*18.495,10.);
        Target=(A.PedalPivot[0]+A.PedalPivot[1])*.5+FVector(0.,0.,13.5);
        Eye.X*=A.CameraX;Target.X*=A.CameraX;return true;
    }
#endif
    if(!A.Human.IsBound())
    {
        FVector PrevEye,PrevTarget;if(!View(Car,PrevEye,PrevTarget))return false;
        Eye=FVector(PrevEye.X+68.,-PrevEye.Y*1.52,PrevTarget.Z-13.);
        Target=FVector(PrevEye.X+95.,-PrevEye.Y*.94,PrevTarget.Z-22.);
        return true;
    }
    // QA camera inside the measured adult driver's bay, below the old high
    // dashboard camera, looking toward the actual pedal contact midpoint.
    Eye=A.Human.Pelvis+FVector(25.,-A.Sign*19.,9.);
    Target=(A.PedalPivot[0]+A.PedalPivot[1])*.5+FVector(-12.,0,3.);
    Eye.X*=A.CameraX;Target.X*=A.CameraX;return true;
}

bool FGT3Cockpit::FigureInspectView(int32 Car,FVector& Eye,FVector& Target) const
{
    if(!Seats.IsValidIndex(Car) || !Seats[Car].Rim.IsValid())return false;
    const auto& A=Seats[Car];
#if !UE_BUILD_SHIPPING && WITH_EDITOR
    if(A.CC0Replay.Get())
    {
        // Wider actual passenger-side inspection of the measured full body
        // and controls; diagnostic only, no alternate rendered geometry.
        Eye=A.Wheel+FVector(10.,-A.Sign*75.,12.);
        Target=A.Wheel+FVector(-31.,0.,-32.);
        Eye.X*=A.CameraX;Target.X*=A.CameraX;return true;
    }
#endif
    // Identical wheel-relative interior QA composition for old/new figures.
    Eye=A.Wheel+FVector(-7.,-A.Sign*63.,10.);
    Target=A.Wheel+FVector(-35.,0.,-19.);
    Eye.X*=A.CameraX;Target.X*=A.CameraX;return true;
}
bool FGT3Cockpit::InstrumentView(int32 Car,FVector& Eye,FVector& Target) const
{
    if(!Seats.IsValidIndex(Car) || !Seats[Car].Dash.IsValid()) {return false;}
    const auto& A=Seats[Car];
    Target=A.Instrument;
    Eye=Target+FVector(-45.,31.,13.5);
    Eye.X*=A.CameraX; Target.X*=A.CameraX;
    return true;
}

bool FGT3Cockpit::ShiftView(int32 Car,FVector& Eye,FVector& Target) const
{
    if(!Seats.IsValidIndex(Car) || !Seats[Car].Rim.IsValid()) return false;
    const FVector Wheel=Seats[Car].Wheel;
    Eye=Wheel+FVector(18.,29.,13.);
    Target=Wheel+FVector(.7,7.5,1.3);
    Eye.X*=Seats[Car].CameraX; Target.X*=Seats[Car].CameraX;
    return true;
}

#if !UE_BUILD_SHIPPING
void FGT3Cockpit::SetHumanMotionBaseline(bool bBaseline)
{
    bQAMotionBaseline=bBaseline;
    for(auto& S:Seats){S.LastFrame=INDEX_NONE;S.Human.ResetMotionQA();S.QAMotionRows.Reset();S.HumanPoseFailures=0;}
}
void FGT3Cockpit::RememberHumanQACamera(int32 Car,const FVector& Eye,const FQuat& Rotation,double TanHalfH,double TanHalfV,double NearCm)
{
    if(!Seats.IsValidIndex(Car) || !Seats[Car].Human.IsBound())return;
    auto& S=Seats[Car];S.QACameraFrame=S.LastFrame;S.QACameraAlpha=S.LastAlpha;
    S.QAEye=Eye;S.QARotation=Rotation;S.QATanH=TanHalfH;S.QATanV=TanHalfV;S.QANear=NearCm;
}
#endif

void FGT3Cockpit::UpdateOfficialDriverLODCamera(const FVector& Eye,int32 Cabin,bool bCloseUp)
{
    if(!OfficialDriverRuntime::Enabled())return;
    for(int32 I=0;I<Seats.Num();++I)if(auto* C=Seats[I].CC0Replay.Get())
    {
        const double D=FVector::DistSquared(Eye,C->Bounds.Origin);
        const int32 Forced=(I==Cabin||D<=300.*300.||(bCloseUp&&D<=800.*800.))?1:0;
        if(C->GetForcedLOD()!=Forced)C->SetForcedLOD(Forced);
    }
}
void FGT3Cockpit::WriteReport(const FString& Path) const
{
    if(Path.IsEmpty()) {return;}
#if !UE_BUILD_SHIPPING && WITH_EDITOR
    // NullRHI has no render MeshObject: never use GPU-dependent CPU-skinned
    // readback for this fit probe. Export the actual solver component bone
    // transforms instead, with immutable reference transforms for exact skin FK.
    FString Base,Out;
    if(DriverQaOptions::NullRHI()&&DriverQaOptions::GT3CockpitReport().Read(Base)&&(Base.EndsWith(TEXT(".allfit"))||Base.EndsWith(TEXT(".allpose"))||Base.EndsWith(TEXT(".flarelongfit"))||Base.EndsWith(TEXT(".v17pairfit"))||Base.EndsWith(TEXT(".v17pairpose"))||Base.EndsWith(TEXT(".v17flarepose"))))
    {
        if(!(Base.EndsWith(TEXT(".allpose"))||Base.EndsWith(TEXT(".v17pairpose"))||Base.EndsWith(TEXT(".v17flarepose")))||!Path.StartsWith(Base)||!DriverQaOptions::Out().Read(Out))return;
        FString Full=FPaths::ConvertRelativePathToFull(Path);FPaths::NormalizeFilename(Full);FPaths::CollapseRelativeDirectories(Full);
        Out=FPaths::ConvertRelativePathToFull(Out);FPaths::NormalizeDirectoryName(Out);FPaths::CollapseRelativeDirectories(Out);
        FString Project=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT(".."));FPaths::NormalizeDirectoryName(Project);FPaths::CollapseRelativeDirectories(Project);
        if(!Full.StartsWith(Out+TEXT("/"),ESearchCase::IgnoreCase)||!Out.StartsWith(Project+TEXT("/"),ESearchCase::IgnoreCase))return;
        FString Poses=TEXT("style,car,frame,valid,bone,refx,refy,refz,refqx,refqy,refqz,refqw,px,py,pz,qx,qy,qz,qw\n");
        FString Controls=TEXT("style,car,frame,valid,failures,shift_side,pull,elbow0,elbow1,wrist0,wrist1,knee0,knee1,kind,x,y,z,qx,qy,qz,qw\n");
        const auto AppendTransform=[](FString& Text,const FTransform& T)
        {
            const auto P=T.GetLocation();const auto Q=T.GetRotation();Text+=FString::Printf(TEXT(",%.9f,%.9f,%.9f,%.12f,%.12f,%.12f,%.12f"),P.X,P.Y,P.Z,Q.X,Q.Y,Q.Z,Q.W);
        };
        TSet<int32> Seen;
        for(int32 J=0;J<Seats.Num();++J)
        {
            const auto& S=Seats[J];const auto* M=S.Human.Mesh.Get();if(!M||Seen.Contains(S.Style)||(Base.EndsWith(TEXT(".v17pairpose"))&&!S.bCalibratedPair)||(Base.EndsWith(TEXT(".v17flarepose"))&&!S.bCalibratedFlare))continue;Seen.Add(S.Style);
            const auto* Asset=Cast<USkeletalMesh>(M->GetSkinnedAsset());if(!Asset)continue;
            const int32 Valid=M->IsVisible()&&S.LastFrame>=0?1:0;
            for(int32 I0=0;I0<S.Human.RefComponent.Num();++I0)
            {
                Poses+=FString::Printf(TEXT("%d,%d,%d,%d,%s"),S.Style,J+1,S.LastFrame,Valid,*Asset->GetRefSkeleton().GetBoneName(I0).ToString());
                AppendTransform(Poses,S.Human.RefComponent[I0]);AppendTransform(Poses,S.Human.PoseScratch[I0]);Poses+=TEXT("\n");
            }
            const int32 ControlsN=(S.bCalibratedPair||S.bCalibratedFlare)?5:3;
            for(int32 K=0;K<ControlsN;++K)
            {
                auto* Component=K==0?S.Rim.Get():K<3?S.Pedal[K-1].Get():S.Paddles[K-3].Get();if(!Component)continue;
                Controls+=FString::Printf(TEXT("%d,%d,%d,%d,%d,%d,%.8f,%.8f,%.8f,%.8f,%.8f,%.8f,%.8f,%d"),S.Style,J+1,S.LastFrame,Valid,S.HumanPoseFailures,S.HumanShiftSide,S.HumanShiftPull,S.Human.LastElbowDeg[0],S.Human.LastElbowDeg[1],S.Human.LastWristDeg[0],S.Human.LastWristDeg[1],S.Human.LastKneeDeg[0],S.Human.LastKneeDeg[1],K);
                AppendTransform(Controls,Component->GetRelativeTransform());Controls+=TEXT("\n");
            }
        }
        FFileHelper::SaveStringToFile(Poses,*(Full+TEXT(".pose.csv")),FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
        FFileHelper::SaveStringToFile(Controls,*(Full+TEXT(".controls.csv")),FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
        return;
    }
#endif
    FString Aux=FString::Printf(TEXT("driver_max_yaw=%.3f\ndriver_mirror_samples=%d\n"),MaxDriverYaw,DriverMirrorSamples);
    #if !UE_BUILD_SHIPPING
    Aux+=FString::Printf(TEXT("simframe_size_bytes=%llu\n"),static_cast<uint64>(sizeof(FSimFrame)));
    #endif
    #if !UE_BUILD_SHIPPING
    bool bFullBodyProbed=false;
    FString MotionCsv=TEXT("frame,alpha,car,mode,steer_valid,steer_input,wheel_road_deg,wheel_command_deg,wheel_render_error_deg,hand_error_cm,brake,throttle,paddle_side,pull,gx,gy,gz,yaw,requested_pitch,actual_pitch,actual_roll,head_x,surface,wrist_flex_l,wrist_flex_r,wrist_dev_l,wrist_dev_r,palm_art_l,palm_art_r,forearm_twist_l,forearm_twist_r\n");
    #endif
    for(int32 J=0;J<Seats.Num();++J)
    {
        const auto& S=Seats[J];
        #if !UE_BUILD_SHIPPING
        for(const auto& Row:S.QAMotionRows)MotionCsv+=Row;
        #endif
        // Test-only: use actual transforms after the director applied the
        // physical wheelbase. Measure all rendered helmet vertices vertically
        // in the canopy frame, not the seat's placeholder bounding box.
        if(S.Cage.IsValid() && S.Static.IsValid() && S.Canopy.IsValid() && S.Seat.IsValid() && S.Head.IsValid())
        {
            const FTransform& Chassis=S.Cage->GetComponentTransform();
            const FTransform& Cell=S.Static->GetComponentTransform();
            const FTransform& Glass=S.Canopy->GetComponentTransform();
            const FTransform& Mount=S.Seat->GetComponentTransform();
            const FTransform& Head=S.Head->GetComponentTransform();
            double Error=0., GlassError=0.;
            for(double Sign:{-1.,1.})
            {
                const FVector Joint(S.StayEnd.X,Sign*S.StayEnd.Y,S.StayEnd.Z);
                const FVector Point=Cell.TransformPosition(Joint);
                Error=FMath::Max(Error,FVector::Distance(Chassis.TransformPosition(Joint),Point));
                GlassError=FMath::Max(GlassError,FVector::Distance(Glass.TransformPosition(Joint),Point));
            }
            const FCabinEnvelope Roof(S.Canopy->GetStaticMesh());
            int32 Vertices=0, Covered=0;
            double Gap=1000.;
            if(const auto* Section=S.Head->GetProcMeshSection(0))
            {
                for(const auto& Vertex:Section->ProcVertexBuffer)
                {
                    ++Vertices;
                    const FVector Local=Glass.InverseTransformPosition(Head.TransformPosition(Vertex.Position));
                    const double Z=Roof.Height(Local.X,Local.Y);
                    if(Z<=-500.) continue;
                    ++Covered;
                    Gap=FMath::Min(Gap,(Z-Local.Z)*Glass.GetScale3D().Z);
                }
            }
            Aux+=FString::Printf(TEXT("cabin_mount car=%d x=%.3f y=%.3f z=%.3f cage_scale=%.6f glass_scale=%.6f seat_scale=%.6f cabin_scale=%.6f cage_delta_cm=%.4f glass_delta_cm=%.4f head_gap_cm=%.4f covered=%d vertices=%d\n"),
                J+1,S.StayEnd.X,S.StayEnd.Y,S.StayEnd.Z,Chassis.GetScale3D().X,Glass.GetScale3D().X,
                Mount.GetScale3D().X,Cell.GetScale3D().X,Error,GlassError,Gap,Covered,Vertices);
        }
        #if !UE_BUILD_SHIPPING
        if(auto* M=S.CC0Replay.Get()){UE_LOG(LogTemp,Display,TEXT("GT3OfficialLOD car=%d forced=%d predicted=%d"),J+1,M->GetForcedLOD(),M->GetPredictedLODLevel());S.CC0Replay.WriteNativeSkin(Path+FString::Printf(TEXT(".cc0-car%d.bin"),J+1));}
        // Explicit QA report only: actual CPU-skinned final vertices, no per-
        // frame readback or render synchronization in the product path.
        if(auto* Human=S.Human.Mesh.Get())
        {
            double HeadGap=1000.,SeatGap=1000.,FloorGap=1000.,GripGap[2]={1000.,1000.},PaddleGap[2]={1000.,1000.},ToeForward[2]={-1000.,-1000.};
            FVector WorstSeat=FVector::ZeroVector;int32 SeatDeep=0;
            int32 HeadVertices=0,SeatVertices=0,FloorVertices=0,GripVertices[2]={},GripContact[2]={},PaddleVertices[2]={},PaddleContact[2]={},ToeVertices[2]={};
            const bool bNearCoverage=S.QACameraFrame==S.LastFrame && S.QACameraFrame>=0
                && FMath::Abs(S.QACameraAlpha-S.LastAlpha)<1.e-6 && S.QATanH>0. && S.QATanV>0. && S.QANear>0.;
            int32 NearVertices=0,NearClipped=0,NearTriangles=0,NearCrossings=0;
            auto* Asset=Cast<USkeletalMesh>(Human->GetSkinnedAsset());
            const auto* Data=Asset?Asset->GetResourceForRendering():nullptr;
            if(Data && Data->LODRenderData.Num() && S.Canopy.IsValid() && S.Seat.IsValid())
            {
                TArray<FFinalSkinVertex> Vertices;Human->GetCPUSkinnedVertices(Vertices,0);
                const FCabinEnvelope Roof(S.Canopy->GetStaticMesh());
                const FTransform& Glass=S.Canopy->GetComponentTransform();
                const FTransform& Mount=S.Seat->GetComponentTransform();
                const FTransform& Model=Human->GetComponentTransform();
                const FQuat Pitch(FVector::RightVector,-FMath::DegreesToRadians(20.));
                const auto& LOD=Data->LODRenderData[0];
                TArray<uint32> NearIndices;
                if((bNearCoverage || !bFullBodyProbed) && LOD.MultiSizeIndexContainer.GetIndexBuffer())LOD.MultiSizeIndexContainer.GetIndexBuffer(NearIndices);
                TArray<HumanRuntimeQA::FTri> BodyTriangles;TArray<int32> BodyMaterial;
                const bool bFullProbe=!bFullBodyProbed && !NearIndices.IsEmpty();
                for(const auto& Section:LOD.RenderSections)
                {
                    if(!Asset->GetMaterials().IsValidIndex(Section.MaterialIndex))continue;
                    if(bFullProbe)
                        for(uint32 K=Section.BaseIndex;K+2<Section.BaseIndex+3*Section.NumTriangles && K+2<uint32(NearIndices.Num());K+=3)
                        {
                            FVector V[3];bool bTri=true;
                            for(uint32 I=0;I<3;++I)
                            {
                                const uint32 Id=NearIndices[K+I];if(Id>=uint32(Vertices.Num())){bTri=false;break;}
                                V[I]=Mount.InverseTransformPosition(Model.TransformPosition(FVector(Vertices[Id].Position)));
                            }
                            if(bTri){BodyTriangles.Emplace(V[0],V[1],V[2]);BodyMaterial.Add(Section.MaterialIndex);}
                        }
                    const auto& M=Asset->GetMaterials()[Section.MaterialIndex];
                    const FString Name=M.MaterialSlotName.ToString()+(M.MaterialInterface?M.MaterialInterface->GetName():FString());
                    const bool bHelmet=Name.Contains(TEXT("Helmet_Ceramic")) || Name.Contains(TEXT("Dark_Visor"));
                    const bool bCloth=Name.Contains(TEXT("Graphite_Aramid")) || Name.Contains(TEXT("Scarlet_Aramid"));
                    const bool bBoot=Name.Contains(TEXT("Boot")),bGlove=Name.Contains(TEXT("Glove_Leather"));
                    if(!bHelmet && !bCloth && !bBoot && !bGlove)continue;
                    if(bNearCoverage && (bHelmet || bCloth))
                    {
                        for(uint32 K=Section.BaseIndex;K+2<Section.BaseIndex+3*Section.NumTriangles && K+2<uint32(NearIndices.Num());K+=3)
                        {
                            FVector V[3];bool bTri=true;
                            for(uint32 I=0;I<3;++I)
                            {
                                const uint32 Id=NearIndices[K+I];
                                if(Id>=uint32(Vertices.Num())){bTri=false;break;}
                                V[I]=S.QARotation.UnrotateVector(Model.TransformPosition(FVector(Vertices[Id].Position))-S.QAEye);
                            }
                            if(!bTri)continue;
                            ++NearTriangles;
                            bool bCross=false;
                            for(int32 I=0;I<3;++I)
                            {
                                const FVector A=V[I],B=V[(I+1)%3];
                                if((A.X-S.QANear)*(B.X-S.QANear)>=0.)continue;
                                const FVector Q=FMath::Lerp(A,B,(S.QANear-A.X)/(B.X-A.X));
                                if(FMath::Abs(Q.Y)<=S.QANear*S.QATanH && FMath::Abs(Q.Z)<=S.QANear*S.QATanV)bCross=true;
                            }
                            if(bCross)++NearCrossings;
                        }
                    }
                    for(uint32 K=Section.BaseVertexIndex;K<Section.BaseVertexIndex+Section.NumVertices && K<uint32(Vertices.Num());++K)
                    {
                        const FVector World=Model.TransformPosition(FVector(Vertices[K].Position));
                        if(bNearCoverage && (bHelmet || bCloth))
                        {
                            const FVector Q=S.QARotation.UnrotateVector(World-S.QAEye);
                            ++NearVertices;
                            if(Q.X>=0. && Q.X<S.QANear && FMath::Abs(Q.Y)<=Q.X*S.QATanH && FMath::Abs(Q.Z)<=Q.X*S.QATanV)
                                ++NearClipped;
                        }
                        if(bHelmet)
                        {
                            const FVector P=Glass.InverseTransformPosition(World);const double Z=Roof.Height(P.X,P.Y);
                            if(Z>-500.) {++HeadVertices;HeadGap=FMath::Min(HeadGap,(Z-P.Z)*Glass.GetScale3D().Z);}
                        }
                        else if(bGlove && S.Rim.IsValid())
                        {
                            const FVector P=S.Rim->GetComponentTransform().InverseTransformPosition(World);
                            const int32 Side=P.Y>=0.?1:0;
                            if(S.Paddles[Side].IsValid())
                            {
                                const double Pad=HumanSeatFit::PaddleGap(S.Paddles[Side]->GetComponentTransform().InverseTransformPosition(World),Side);
                                ++PaddleVertices[Side];PaddleGap[Side]=FMath::Min(PaddleGap[Side],Pad);
                                if(Pad>=-.30 && Pad<=.50)++PaddleContact[Side];
                            }
                            const auto Gap=HumanSeatFit::GripGap(P);
                            if(Gap.IsSet())
                            {
                                ++GripVertices[Side];GripGap[Side]=FMath::Min(GripGap[Side],Gap.GetValue());
                                if(Gap.GetValue()>=-.30 && Gap.GetValue()<=.50)++GripContact[Side];
                            }
                        }
                        else
                        {
                            const FVector P=Mount.InverseTransformPosition(World)-S.Human.Pelvis;
                            if(bCloth)
                            {
                                const FVector Q=Pitch.UnrotateVector(P);
                                if(FMath::Abs(Q.Y)<=16. && Q.Z>=3. && Q.Z<=48.)
                                {++SeatVertices;const double G=Q.X-HumanSeatFit::Surface(Q.Y,Q.Z);if(G<SeatGap){SeatGap=G;WorstSeat=Q;}if(G<-.30)++SeatDeep;}
                            }
                            if(bBoot && P.X>=49. && P.X<=73. && FMath::Abs(P.Y)<=15.2)
                            {++FloorVertices;FloorGap=FMath::Min(FloorGap,P.Z+22.45);}
                            if(bBoot)
                            {
                                const int32 Side=P.Y>=0.?1:0;
                                if(S.Pedal[Side].IsValid())
                                {
                                    const FVector Toe=S.Pedal[Side]->GetComponentTransform().InverseTransformPosition(World);
                                    ++ToeVertices[Side];ToeForward[Side]=FMath::Max(ToeForward[Side],Toe.X);
                                }
                            }
                        }
                    }
                }
                if(bFullProbe && !BodyTriangles.IsEmpty())
                {
                    // One current specimen per report: actual current skinned triangle
                    // surfaces against generated cabin/dash/door/seat and retained cage/glass.
                    // Positive crossing count requires depth/contact review; it is not an
                    // automatic failure or proof of interpenetration depth.
                    bFullBodyProbed=true;
                    const auto CabinTriangles=HumanRuntimeQA::ReadProc(S.Static.Get(),Mount);
                    TArray<FIntPoint> Pairs;
                    const auto Cabin=HumanRuntimeQA::Compare(BodyTriangles,CabinTriangles,&Pairs);
                    FString CrossCsv=TEXT("body_idx,cabin_idx,material,body_min_x,body_min_y,body_min_z,body_max_x,body_max_y,body_max_z,cabin_min_x,cabin_min_y,cabin_min_z,cabin_max_x,cabin_max_y,cabin_max_z\n");
                    for(const auto& Pair:Pairs)
                    {
                        const auto& B=BodyTriangles[Pair.X].Box;const auto& C=CabinTriangles[Pair.Y].Box;
                        const FString Mat=Asset->GetMaterials()[BodyMaterial[Pair.X]].MaterialSlotName.ToString();
                        CrossCsv+=FString::Printf(TEXT("%d,%d,%s,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f\n"),Pair.X,Pair.Y,*Mat,
                            B.Min.X,B.Min.Y,B.Min.Z,B.Max.X,B.Max.Y,B.Max.Z,C.Min.X,C.Min.Y,C.Min.Z,C.Max.X,C.Max.Y,C.Max.Z);
                    }
                    FFileHelper::SaveStringToFile(CrossCsv,*(Path+TEXT(".cabin-crossings.csv")));
                    // The window net is part of the actual generated cabin. Measure
                    // its exact selected-pose strand triangles separately from seat.
                    FString Groups;int32 NetFirst=INDEX_NONE,NetEnd=INDEX_NONE,PadFirst=INDEX_NONE,PadEnd=INDEX_NONE;
                    if(J==0 && FFileHelper::LoadFileToString(Groups,*(Path+TEXT(".cabin-groups.csv"))))
                    {
                        TArray<FString> Lines;Groups.ParseIntoArrayLines(Lines);
                        for(const auto& Line:Lines)
                        {
                            FString Label,Number;
                            if(Line.Split(TEXT(","),&Label,&Number))
                            {
                                if(Label==TEXT("window_net"))NetFirst=FCString::Atoi(*Number);
                                if(Label==TEXT("after_window_net"))NetEnd=FCString::Atoi(*Number);
                                if(Label==TEXT("seat_cushion_pad"))PadFirst=FCString::Atoi(*Number);
                                if(Label==TEXT("seatback"))PadEnd=FCString::Atoi(*Number);
                            }
                        }
                    }
                    if(NetFirst>=0 && NetEnd>NetFirst && NetEnd<=CabinTriangles.Num())
                    {
                        FBox NetBox(ForceInit);int32 NetCrossings=0;
                        for(int32 K=NetFirst;K<NetEnd;++K)NetBox+=CabinTriangles[K].Box;
                        for(const auto& Pair:Pairs)if(Pair.Y>=NetFirst && Pair.Y<NetEnd)++NetCrossings;
                        const double Gap=HumanRuntimeQA::NearestGap(BodyTriangles,CabinTriangles,NetFirst,NetEnd);
                        Aux+=FString::Printf(TEXT("human_v2_net car=%d triangles=%d crossings=%d min_gap_cm=%.5f min=%s max=%s coverage=%d\n"),
                            J+1,NetEnd-NetFirst,NetCrossings,Gap,*NetBox.Min.ToString(),*NetBox.Max.ToString(),Gap>=0.?1:0);
                    }
                    if(PadFirst>=0 && PadEnd>PadFirst && PadEnd<=CabinTriangles.Num())
                    {
                        int32 PadCrossings=0;
                        for(const auto& Pair:Pairs)if(Pair.Y>=PadFirst && Pair.Y<PadEnd)++PadCrossings;
                        const double Gap=HumanRuntimeQA::NearestGap(BodyTriangles,CabinTriangles,PadFirst,PadEnd);
                        Aux+=FString::Printf(TEXT("human_v2_cushion car=%d triangles=%d crossings=%d min_gap_cm=%.5f coverage=%d\n"),
                            J+1,PadEnd-PadFirst,PadCrossings,Gap,Gap>=0.?1:0);
                    }
                    for(int32 Side=0;Side<2;++Side)
                    {
                        TArray<HumanRuntimeQA::FTri> Boot;
                        for(int32 K=0;K<BodyTriangles.Num();++K)
                            if(Asset->GetMaterials()[BodyMaterial[K]].MaterialSlotName.ToString().Contains(TEXT("Boot")) &&
                                ((BodyTriangles[K].Box.GetCenter().Y>=S.Human.Pelvis.Y)?1:0)==Side)
                                Boot.Add(BodyTriangles[K]);
                        const auto Pedal=HumanRuntimeQA::ReadProc(S.Pedal[Side].Get(),Mount);
                        const auto Foot=HumanRuntimeQA::Compare(Boot,Pedal);
                        const double FootGap=HumanRuntimeQA::NearestGap(Boot,Pedal,0,Pedal.Num());
                        Aux+=FString::Printf(TEXT("human_v2_pedal_surface car=%d side=%d boot_tri=%d pedal_tri=%d crossings=%d min_gap_cm=%.5f coverage=%d\n"),
                            J+1,Side,Boot.Num(),Pedal.Num(),Foot.Crossings,FootGap,FootGap>=0.?1:0);
                    }
                    const auto Cage=HumanRuntimeQA::Compare(BodyTriangles,HumanRuntimeQA::ReadStatic(S.Cage.Get(),Mount));
                    const auto GlassProbe=HumanRuntimeQA::Compare(BodyTriangles,HumanRuntimeQA::ReadStatic(S.Canopy.Get(),Mount));
                    Aux+=FString::Printf(TEXT("human_v2_cabin_tri car=%d body_tri=%d generated_cabin_tri=%d cabin_pairs=%d cabin_crossings=%d cage_tri=%d cage_pairs=%d cage_crossings=%d glass_tri=%d glass_pairs=%d glass_crossings=%d coverage=%d\n"),
                        J+1,BodyTriangles.Num(),Cabin.OtherTriangles,Cabin.Pairs,Cabin.Crossings,Cage.OtherTriangles,Cage.Pairs,Cage.Crossings,
                        GlassProbe.OtherTriangles,GlassProbe.Pairs,GlassProbe.Crossings,Cabin.OtherTriangles>0 && Cage.OtherTriangles>0 && GlassProbe.OtherTriangles>0?1:0);
                }
            }
            double ToeGap[2]={0.,0.};int32 PedalVertices[2]={};
            for(int32 I=0;I<2;++I)
                if(auto* Pedal=S.Pedal[I].Get())
                    if(const auto* Section=Pedal->GetProcMeshSection(0))
                    {
                        double Rear=1000.;for(const auto& V:Section->ProcVertexBuffer){Rear=FMath::Min(Rear,V.Position.X);++PedalVertices[I];}
                        if(PedalVertices[I]>0 && ToeVertices[I]>0)ToeGap[I]=Rear-ToeForward[I];
                    }
            const bool bToeCoverage=ToeVertices[0]>0 && ToeVertices[1]>0 && PedalVertices[0]>0 && PedalVertices[1]>0;
            Aux+=FString::Printf(TEXT("human_v2_pedals car=%d coverage=%d left_gap_cm=%.4f right_gap_cm=%.4f pass=%d\n"),
                J+1,bToeCoverage?1:0,ToeGap[0],ToeGap[1],bToeCoverage && ToeGap[0]>=-.30 && ToeGap[1]>=-.30 && ToeGap[0]<=.50 && ToeGap[1]<=.50?1:0);
            const bool bCoverage=HeadVertices>0 && SeatVertices>0 && FloorVertices>0 && GripVertices[0]>0 && GripVertices[1]>0;
            Aux+=FString::Printf(TEXT("human_v2_seat_depth car=%d deep_vertices=%d worst_panel_space=%.4f,%.4f,%.4f\n"),J+1,SeatDeep,WorstSeat.X,WorstSeat.Y,WorstSeat.Z);
            const bool bContact=bCoverage && HeadGap>=-.30 && SeatGap>=-.30 && FloorGap>=-.30
                && GripGap[0]>=-.30 && GripGap[1]>=-.30 && GripContact[0]>0 && GripContact[1]>0 && S.HumanPoseFailures==0;
            Aux+=FString::Printf(TEXT("human_v2 car=%d pelvis=%s failed_poses=%d coverage=%d measured_contact_pass=%d head_gap_cm=%.4f head_vertices=%d seat_gap_cm=%.4f seat_vertices=%d heel_gap_cm=%.4f heel_vertices=%d grip_l_gap_cm=%.4f grip_l_vertices=%d grip_l_contact=%d grip_r_gap_cm=%.4f grip_r_vertices=%d grip_r_contact=%d\n"),
                J+1,*S.Human.Pelvis.ToString(),S.HumanPoseFailures,bCoverage?1:0,bContact?1:0,
                HeadVertices?HeadGap:0.,HeadVertices,SeatVertices?SeatGap:0.,SeatVertices,FloorVertices?FloorGap:0.,FloorVertices,
                GripVertices[0]?GripGap[0]:0.,GripVertices[0],GripContact[0],GripVertices[1]?GripGap[1]:0.,GripVertices[1],GripContact[1]);
            const bool bPadCoverage=PaddleVertices[0]>0 && PaddleVertices[1]>0;
            const bool bPadPass=bPadCoverage && PaddleGap[0]>=-.30 && PaddleGap[1]>=-.30 &&
                (S.HumanShiftPull<.80 || (S.HumanShiftSide>=0 && S.HumanShiftSide<2 && PaddleContact[S.HumanShiftSide]>0));
            Aux+=FString::Printf(TEXT("human_v2_paddle car=%d coverage=%d shift_side=%d pull=%.4f left_gap=%.4f left_contact=%d right_gap=%.4f right_contact=%d pass=%d\n"),
                J+1,bPadCoverage?1:0,S.HumanShiftSide,S.HumanShiftPull,PaddleVertices[0]?PaddleGap[0]:0.,PaddleContact[0],
                PaddleVertices[1]?PaddleGap[1]:0.,PaddleContact[1],bPadPass?1:0);
            Aux+=FString::Printf(TEXT("human_v2_pose car=%d elbows_deg=%.4f,%.4f wrists_deg=%.4f,%.4f knees_deg=%.4f,%.4f seek_samples=%d seek_repeated=%d seek_max_cm=%.6f seek_max_deg=%.6f seek_pass=%d\n"),
                J+1,S.Human.LastElbowDeg[0],S.Human.LastElbowDeg[1],S.Human.LastWristDeg[0],S.Human.LastWristDeg[1],
                S.Human.LastKneeDeg[0],S.Human.LastKneeDeg[1],S.Human.SeekSamples.Num(),S.Human.SeekRepeated,S.Human.SeekMaxCm,S.Human.SeekMaxDeg,
                S.Human.SeekRepeated>0 && S.Human.SeekMaxCm<=.01 && S.Human.SeekMaxDeg<=.01 && S.HumanPoseFailures==0 ? 1:0);
            double WristQA[8];ReadHumanDriverWristQA(S.Human,WristQA);
            Aux+=FString::Printf(TEXT("human_v2_wrist car=%d flex_deg=%.4f,%.4f deviation_deg=%.4f,%.4f palm_art_deg=%.4f,%.4f forearm_twist_deg=%.4f,%.4f\n"),
                J+1,WristQA[0],WristQA[1],WristQA[2],WristQA[3],WristQA[4],WristQA[5],WristQA[6],WristQA[7]);
            Aux+=FString::Printf(TEXT("human_v2_motion car=%d samples=%d nonzero_requested=%d scale_full=%d scale_ge75=%d scale_ge50=%d scale_lt50_nonzero=%d scale_0=%d scale_mean=%.6f requested_shift_cm=%.4f actual_shift_cm=%.4f requested_lean_deg=%.4f actual_lean_deg=%.4f\n"),
                J+1,S.Human.MotionSamples,S.Human.NonzeroRequested,S.Human.BodyScaleCounts[0],S.Human.BodyScaleCounts[1],S.Human.BodyScaleCounts[2],
                S.Human.BodyScaleCounts[3],S.Human.BodyScaleCounts[4],S.Human.MotionSamples?S.Human.BodyScaleSum/S.Human.MotionSamples:0.,S.Human.MaxRequestedShift,S.Human.MaxActualShift,S.Human.MaxRequestedLeanDeg,S.Human.MaxActualLeanDeg);
            Aux+=FString::Printf(TEXT("human_v2_motion_axes car=%d fore_scale_mean=%.6f lateral_scale_mean=%.6f\n"),J+1,S.Human.MotionSamples?S.Human.ForeScaleSum/S.Human.MotionSamples:0.,S.Human.MotionSamples?S.Human.LateralScaleSum/S.Human.MotionSamples:0.);
            Aux+=FString::Printf(TEXT("human_v2_motion_limits car=%d reach=%d seat=%d cage=%d\n"),J+1,S.Human.InitialLimitCounts[0],S.Human.InitialLimitCounts[1],S.Human.InitialLimitCounts[2]);
            Aux+=FString::Printf(TEXT("human_v2_nearplane car=%d coverage=%d vertices=%d clipped_vertices=%d triangles=%d plane_crossings=%d pass=%d\n"),
                J+1,bNearCoverage && NearVertices>0 && NearTriangles>0?1:0,NearVertices,NearClipped,NearTriangles,NearCrossings,
                bNearCoverage && NearVertices>0 && NearTriangles>0 && NearClipped==0 && NearCrossings==0?1:0);
        }
        #endif
        if(S.Rim.IsValid())
            Aux+=FString::Printf(TEXT("%d wheel=%s hip=%s head_roof_fit=%.3f original_gap=%.3f seat_drop_cm=%.3f roof_samples=%d\n"),
                J+1,*S.Wheel.ToString(),*S.Hip.ToString(),S.HeadFitGap,S.OriginalHeadFitGap,S.SeatDrop,S.HeadFitSamples);
        if(S.Dash.IsValid())
            Aux+=FString::Printf(TEXT("instrument car=%d style=%d relative_hub_cm=%s roof_drop_cm=%.3f\n"),
                J+1,S.Style,*(S.Instrument-S.Wheel).ToString(),S.DisplayDrop);
        if(S.Dash.IsValid())
            Aux+=FString::Printf(TEXT("dash_lamps car=%d style=%d limiter_rpm=%.0f first_rpm=%.0f full_rpm=%.0f peak_rpm=%d peak_lamps=%d last_gear=%d\n"),
                J+1,S.Style,S.TachLimit,S.TachLimit*RaceGT3ShiftLamps::LimitFractions[0],
                S.TachLimit*RaceGT3ShiftLamps::LimitFractions[RaceGT3ShiftLamps::Count-1],S.PeakRpm,S.PeakLamps,S.LastGear);
    }
    #if !UE_BUILD_SHIPPING
    FFileHelper::SaveStringToFile(MotionCsv,*(Path+TEXT(".motion.csv")));
    #endif
    FFileHelper::SaveStringToFile(FString::Printf(TEXT(
        "cockpits=%d\npose_updates=%d\nsteering_deg=%.3f\nhead_fore_cm=%.3f\nhead_side_cm=%.3f\ngrip_error_cm=%.6f\n"),
        Bound,PoseUpdates,MaxSteering,MaxHeadFore,MaxHeadSide,MaxGripError)
        +FString::Printf(TEXT("dash_cars=%d\ndash_updates=%d\npeak_kmh=%d\npeak_rpm=%d\npeak_throttle=%d\npeak_brake=%d\n"),
            DashBound,DashUpdates,PeakSpeed,PeakRpm,PeakGas,PeakBrake)
        +FString::Printf(TEXT("pedal_brake_deg=%.3f\npedal_throttle_deg=%.3f\n"),MaxPedal[0],MaxPedal[1])
        +FString::Printf(TEXT("gear_displays=%d\ngear_updates=%d\ngear_mask=%u\n"),GearDiscs,GearUpdates,GearMask)
        +FString::Printf(TEXT("trim_cars=%d\nshift_down_samples=%d\nshift_up_samples=%d\nmax_down_deg=%.3f\nmax_up_deg=%.3f\n"),
            TrimBound,ShiftSamples[0],ShiftSamples[1],MaxPaddle[0],MaxPaddle[1])
        +FString::Printf(TEXT("rear_crest=%d\nrear_flare=%d\nrear_ridge=%d\nrear_mesa=%d\nrear_ion=%d\n"),RearBound[0],RearBound[1],RearBound[2],RearBound[3],RearBound[4])
        +FString::Printf(TEXT("tunnel_panel_gap_cm=%.4f\nboot_pedal_gap_cm=%.4f\nboot_heelrest_gap_cm=%.4f\nrim_dash_gap_cm=%.4f\nconsole_dash_gap_cm=%.4f\n"),
            MinConsoleGap,MinBootPedalGap,MinShoeHeelGap,MinRimDashGap,MinConsoleDashGap)
        +FString::Printf(TEXT("stay_feet=%d\ninstrument_front_clearance_cm=%.4f\n"),StayFeet,MinInstrumentSightGap)+Aux,*Path);
}
