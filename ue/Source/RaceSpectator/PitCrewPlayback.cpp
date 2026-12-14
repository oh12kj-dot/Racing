#include "PitCrewPlayback.h"
#include "FormulaGrid.h"
#include "RaceCrewMotion.h"
#include "SimCoords.h"
#include "SimRecording.h"
#include "TrackMesh.h"
#include "Components/SceneComponent.h"
#include "Dom/JsonObject.h"
#include "Engine/World.h"
#include "GameFramework/Actor.h"
#include "Materials/MaterialInterface.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "ProceduralMeshComponent.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Math/RotationMatrix.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

namespace
{
    using RacePitCrew::FPose;
    constexpr double WorkRate=1.65, MaxWorkTime=20., SettleTime=.18;
    // These are presentation-key times only. All motion is sampled using
    // recorded Both-Frames-Parked time; nothing feeds back into physics.
    constexpr double LiftBegin=3.30, LiftTop=4.04, DropBegin=14.35, DropDone=15.05;
    constexpr double BodyTravelCm=9., HubTravelRatio=5./9.;
    double MixStep(double A,double B,double T)
    {
        const double V=FMath::Clamp((T-A)/(B-A),0.,1.);
        return V*V*(3.-2.*V);
    }
    FVector Flat(FVector V)
    {
        V.Z=0.;
        return V.GetSafeNormal();
    }
    FVector Segment(const FVector& A,const FVector& B,double From,double To,double T)
    {
        // Ease less than a full cubic so the worker doesn't visibly stop at every waypoint.
        const double U=FMath::Clamp((T-From)/(To-From),0.,1.);
        return FMath::Lerp(A,B,.72*U+.28*U*U*(3.-2.*U));
    }
    FVector Bend(const FVector& From,const FVector& To,FVector Side,double L1,double L2)
    {
        const FVector Delta=To-From;
        const FVector Axis=Delta.GetSafeNormal();
        const double D=FMath::Clamp(Delta.Size(),1.,L1+L2-.1);
        const double Along=(L1*L1-L2*L2+D*D)/(2.*D);
        const double Drop=FMath::Sqrt(FMath::Max(0.,L1*L1-Along*Along));
        return From+Along*Axis+FVector::VectorPlaneProject(Side,Axis).GetSafeNormal()*Drop;
    }

    // Only four small indexed props per reusable three-person crew.
    struct FPropShape
    {
        TArray<FVector> V,N;
        TArray<int32> T;
        void Quad(FVector A,FVector B,FVector C,FVector D,FVector Normal)
        {
            const int32 J=V.Num();
            V.Append({A,B,C,D}); N.Append({Normal,Normal,Normal,Normal});
            if(FVector::DotProduct(FVector::CrossProduct(B-A,C-A),Normal)>0.) T.Append({J,J+2,J+1,J,J+3,J+2});
            else T.Append({J,J+1,J+2,J,J+2,J+3});
        }
        void Box(FVector A,FVector B)
        {
            const FVector P[]={A,FVector(B.X,A.Y,A.Z),FVector(B.X,B.Y,A.Z),FVector(A.X,B.Y,A.Z),
                FVector(A.X,A.Y,B.Z),FVector(B.X,A.Y,B.Z),B,FVector(A.X,B.Y,B.Z)};
            Quad(P[0],P[1],P[2],P[3],-FVector::UpVector); Quad(P[4],P[5],P[6],P[7],FVector::UpVector);
            Quad(P[0],P[1],P[5],P[4],-FVector::RightVector); Quad(P[3],P[2],P[6],P[7],FVector::RightVector);
            Quad(P[0],P[3],P[7],P[4],-FVector::ForwardVector); Quad(P[1],P[2],P[6],P[5],FVector::ForwardVector);
        }
        void Ring(double X0,double X1,double R0,double R1,int32 Sides=22)
        {
            const auto P=[&](double X,double R,int32 I){
                const double A=I*2.*UE_PI/Sides;
                return FVector(X,FMath::Cos(A)*R,FMath::Sin(A)*R);
            };
            for(int32 I=0;I<Sides;++I)
            {
                const FVector A=P(X0,R0,I), B=P(X0,R0,I+1), C=P(X1,R0,I+1), D=P(X1,R0,I);
                const FVector E=P(X0,R1,I), F=P(X0,R1,I+1), G=P(X1,R1,I+1), H=P(X1,R1,I);
                const FVector Nrm=(A+B-FVector(2.*X0,0,0)).GetSafeNormal();
                Quad(A,B,C,D,Nrm); Quad(H,G,F,E,-Nrm);
                Quad(A,B,F,E,-FVector::ForwardVector); Quad(D,C,G,H,FVector::ForwardVector);
            }
        }
        void Add(UProceduralMeshComponent* P,UMaterialInterface* Master,int32 Index,FLinearColor Color)
        {
            P->CreateMeshSection_LinearColor(Index,V,T,N,{}, {}, {},false);
            auto* Mat=UMaterialInstanceDynamic::Create(Master,P);
            Mat->SetVectorParameterValue(TEXT("BaseColor"),Color);
            Mat->SetScalarParameterValue(TEXT("Roughness"),.72f);
            P->SetMaterial(Index,Mat);
        }
    };

    UProceduralMeshComponent* BuildProp(AActor* Owner,UMaterialInterface* Master,int32 Type)
    {
        auto* P=NewObject<UProceduralMeshComponent>(Owner);
        P->SetupAttachment(Owner->GetRootComponent());
        P->SetMobility(EComponentMobility::Movable);
        P->SetCollisionEnabled(ECollisionEnabled::NoCollision);
        P->SetCastShadow(false);
        P->RegisterComponent();
        P->SetVisibility(false);
        FPropShape Shape, Metal;
        if(Type<2)
        {
            Shape.Ring(-13.,13.,33.9,23.6);
            Metal.Ring(-12.7,13.2,23.4,20.8);
            Metal.Ring(-8.,8.,6.,1.8,12);
            for(int32 I=0;I<5;++I)
            {
                const int32 First=Metal.V.Num();
                Metal.Box(FVector(-8.,5.2,-1.45),FVector(-6.0,22.,1.45));
                const FQuat Spin(FVector::ForwardVector,I*2.*UE_PI/5.);
                for(int32 J=First;J<Metal.V.Num();++J)
                {
                    Metal.V[J]=Spin.RotateVector(Metal.V[J]);
                    Metal.N[J]=Spin.RotateVector(Metal.N[J]);
                }
            }
        }
        else if(Type==2)
        {
            Shape.Ring(0.,7.,2.4,1.5,12);
            Metal.Ring(-6.,0.,2.9,1.6,12);
        }
        else if(Type==3)
        {
            Shape.Ring(0.,81.,.92,.56,12);
        }
        else if(Type==9)
        {
            // Toe and wheeled lifting yoke; +X points from underfloor towards operator.
            Shape.Box({0.,-9.,0.},{49.,9.,2.1});
            Metal.Box({25.,-12.,2.},{41.,12.,7.});
            Shape.Box({25.,-17.,0.},{42.,-12.,9.});
            Shape.Box({25.,12.,0.},{42.,17.,9.});
        }
        else if(Type>=6)
        {
            // The model's local X is the cylinder axis. The component is
            // rotated nose-up to put its round foot on the pit pavement.
            Metal.Ring(0.,14.,2.45,1.75,12);
            Shape.Ring(0.,1.6,5.4,2.25,14);
            Shape.Ring(10.5,15.,3.2,2.0,12);
        }
        else
        {
            Shape.Box(FVector(1.5,-3.8,-1.4),FVector(8.1,3.8,5.2));
            Shape.Box(FVector(2.8,-2.3,-7.2),FVector(6.85,2.3,1.6));
            Metal.Ring(7.8,12.8,3.0,1.45,12);
            Metal.Ring(12.6,17.1,1.90,1.05,10);
        }
        if(!Shape.V.IsEmpty()) Shape.Add(P,Master,0,Type==2?FLinearColor(.20f,.10f,.025f):
            Type>=4 && Type<6?FLinearColor(.19f,.10f,.025f):FLinearColor(.018f,.021f,.022f));
        if(!Metal.V.IsEmpty()) Metal.Add(P,Master,1,FLinearColor(.21f,.23f,.24f));
        return P;
    }

    FPose Walk(const FVector& StandingBase,FVector Aim,double DistanceCm,double Pace)
    {
        FPose P;
        P.Forward=Flat(Aim);
        if(P.Forward.IsNearlyZero()) P.Forward=FVector::ForwardVector;
        const FVector R=FVector::CrossProduct(FVector::UpVector,P.Forward);
        const double Cadence=DistanceCm*(2.*UE_PI/124.);
        const double Stride=FMath::Sin(Cadence)*28.*Pace;
        P.Pelvis=StandingBase+FVector(0,0,91.+2.7*Pace*FMath::Cos(2.*Cadence));
        P.Chest=P.Pelvis+P.Forward*(4.+Pace*4.)+FVector(0,0,43.);
        P.Head=P.Chest+P.Forward*4.+FVector(0,0,24.);
        for(int32 I=0;I<2;++I)
        {
            const double Side=I?1.:-1.;
            P.Hip[I]=P.Pelvis+R*Side*10.;
            P.Shoulder[I]=P.Chest+R*Side*18.5;
            P.Foot[I]=StandingBase+R*Side*11.+P.Forward*(Side*Stride)+
                FVector(0,0,9.+Pace*FMath::Max(0.,Side*FMath::Cos(Cadence))*14.);
            P.Knee[I]=Bend(P.Hip[I],P.Foot[I],P.Forward,43.,43.);
            P.Hand[I]=P.Shoulder[I]+P.Forward*(-Side*Stride*.65)+R*Side*3.5-FVector(0,0,49.);
            P.Elbow[I]=Bend(P.Shoulder[I],P.Hand[I],-P.Forward+R*Side*.52,27.,27.);
        }
        return P;
    }

    FPose Service(const FVector& At,const FVector& Tool,double Time,bool bJack)
    {
        FPose P;
        P.Forward=Flat(Tool-At);
        if(P.Forward.IsNearlyZero()) P.Forward=FVector::ForwardVector;
        const FVector R=FVector::CrossProduct(FVector::UpVector,P.Forward);
        const double Lean=bJack ? 17. : 19.;
        const double Press=bJack ? 0. : RaceCrewMotion::GunPulse(Time);
        P.Pelvis=At+FVector(0,0,bJack?63.:57.);
        P.Chest=P.Pelvis+P.Forward*(Lean+2.6*Press)+FVector(0,0,bJack?34.:32.-1.8*Press);
        P.Head=P.Chest+P.Forward*12.+FVector(0,0,20.);
        for(int32 I=0;I<2;++I)
        {
            const double Side=I?1.:-1.;
            P.Hip[I]=P.Pelvis+R*Side*10.;
            P.Shoulder[I]=P.Chest+R*Side*17.8;
            P.Foot[I]=At+R*Side*(I?20.:15.)+P.Forward*(I?22.:-26.)+FVector(0,0,9.);
            P.Knee[I]=I? At+R*20.+P.Forward*32.+FVector(0,0,36.)
                : At-R*15.+P.Forward*18.+FVector(0,0,13.);
            const FVector Desired=Tool+R*Side*(bJack?11.:8.)-P.Forward*(2.1*Press);
            const FVector Reach=Desired-P.Shoulder[I];
            P.Hand[I]=P.Shoulder[I]+Reach.GetClampedToMaxSize(53.);
            P.Elbow[I]=Bend(P.Shoulder[I],P.Hand[I],R*Side-FVector::UpVector*.65,27.,27.);
        }
        return P;
    }

    // Evaluate the physical tread cylinder, not an arbitrary distance to the
    // wheel center. Positive means the sampled body capsule clears the rubber.
    struct FWheelEnvelope
    {
        FVector Center, Axle;
        double Radius, HalfWidth;
        double Clearance(FVector Point) const
        {
            const FVector Offset=Point-Center;
            const double L=Offset.Dot(Axle);
            const double R=(Offset-Axle*L).Size()-Radius;
            const double X=FMath::Abs(L)-HalfWidth;
            return FVector2D(FMath::Max(0.,R),FMath::Max(0.,X)).Size()+
                FMath::Min(0.,FMath::Max(R,X));
        }
        double BodyClearance(const FPose& P) const
        {
            const auto Joint=[&](FVector Pos,double Size){return Clearance(Pos)-Size;};
            double D=FMath::Min3(Joint(P.Pelvis,17.),Joint(P.Chest,21.),Joint(P.Head,14.));
            for(int32 H=0;H<2;++H)
            {
                D=FMath::Min3(D,Joint(P.Knee[H],9.),Joint(P.Foot[H]+P.Forward*8.,14.));
                for(double V:{.25,.5,.75})
                {
                    D=FMath::Min3(D,Joint(FMath::Lerp(P.Hip[H],P.Knee[H],V),10.5),
                        Joint(FMath::Lerp(P.Knee[H],P.Foot[H],V),8.));
                    D=FMath::Min3(D,Joint(FMath::Lerp(P.Shoulder[H],P.Elbow[H],V),8.),
                        Joint(FMath::Lerp(P.Elbow[H],P.Hand[H],V),5.));
                }
                D=FMath::Min(D,Joint(P.Elbow[H],7.));
            }
            return D;
        }
    };

    FPose Blend(const FPose& A,const FPose& B,double T)
    {
        FPose R;
        R.Forward=Flat(FMath::Lerp(A.Forward,B.Forward,T));
        if(R.Forward.IsNearlyZero()) R.Forward=B.Forward;
        R.Pelvis=FMath::Lerp(A.Pelvis,B.Pelvis,T);
        R.Chest=FMath::Lerp(A.Chest,B.Chest,T);
        R.Head=FMath::Lerp(A.Head,B.Head,T);
        for(int32 I=0;I<2;++I)
        {
            R.Hip[I]=FMath::Lerp(A.Hip[I],B.Hip[I],T);
            R.Shoulder[I]=FMath::Lerp(A.Shoulder[I],B.Shoulder[I],T);
            R.Foot[I]=FMath::Lerp(A.Foot[I],B.Foot[I],T);
            R.Knee[I]=FMath::Lerp(A.Knee[I],B.Knee[I],T);
            R.Elbow[I]=FMath::Lerp(A.Elbow[I],B.Elbow[I],T);
            R.Hand[I]=FMath::Lerp(A.Hand[I],B.Hand[I],T);
        }
        return R;
    }
}

bool FPitCrewPlayback::Build(UWorld* World,const FTrackGeometry& Track,const FString& PitJson,bool bFormula)
{
    bSingleSeater=bFormula;
    if(!World || FParse::Param(FCommandLine::Get(),TEXT("SimAppNoPitCrew"))) return false;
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
    Params.Name=TEXT("AoyamaAnimatedPitCrew");
    Owner=World->SpawnActor<AActor>(AActor::StaticClass(),FTransform::Identity,Params);
    if(auto* Actor=Owner.Get())
    {
        auto* Parent=NewObject<USceneComponent>(Actor,TEXT("PitCrewRoot"));
        Actor->SetRootComponent(Parent);
        Parent->RegisterComponent();
        if(auto* Mat=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster")))
        {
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
                Person(S,Track.At(S).WidthLeft+3.20,0.,Bay%5+1,29.);
            }
            for(double S:{3190.,3450.})
                if(S<Track.Length-120.) Person(S,-(Track.At(S).WidthRight+16.70),95.,6,16.);
        }
        return true;
    }
    return false;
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
            if(FMath::Min(W.End,Last+1)-W.Start>=FMath::CeilToInt64((bSingleSeater ? 2.75 : MaxWorkTime/WorkRate+.22)*SimFrameHz))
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
        return true;
    }
    return false;
}

void FPitCrewPlayback::Apply(const FSimRecording& Recording,int64 Frame,int64 Next,double Alpha)
{
    auto* Actor=Owner.Get();
    if(!Actor) return;
    Scan(Recording,Frame);
    const FSimFrame& A=Recording.Get(Frame);
    const FSimFrame& B=Recording.Get(Next);
    bool Used[Pool]={};
    int32 BayOwner[Cars];
    for(int32& Id:BayOwner) Id=INDEX_NONE;
    ActiveNow=ReadyNow=ApproachNow=ReleaseNow=0; LastAge=-1.; PoseHash=0;
    for(int32 Car=0;Car<Cars;++Car) { bCamera[Car]=bWideCamera[Car]=false; LastVisible[Car]=0; WheelOffByCar[Car]=0; BodyLift[Car]=0.; }
    // Evaluate all bays before reclaiming slots. A seek must not need a
    // second distinct frame to display the same ready crew.
    int32 BayByCar[Cars], ReadyByCar[Cars]={};
    double AgeByCar[Cars]={};
    for(int32& Bay:BayByCar) Bay=INDEX_NONE;
    for(int32 Car=0;Car<FMath::Min(int32(A.CarCount),Cars);++Car)
    {
        const auto& T=A.Status[Car];
        if(T.run_state!=SIM_RUN_RUNNING || !FMath::IsFinite(T.s) || !FMath::IsFinite(T.t)) continue;
        const int32 Actual=ParkedBay(A,Car);
        if(Actual!=INDEX_NONE)
        {
            const auto* W=Stops[Car].FindByPredicate([&](const FStop& S){return S.Start<=Frame && Frame<S.End;});
            if(!W) continue;
            const double Elapsed=(Frame+Alpha-W->Start)/SimFrameHz;
            BayByCar[Car]=Actual;
            AgeByCar[Car]=bSingleSeater ? Elapsed : Elapsed*WorkRate;
            if(ParkedBay(B,Car)!=Actual) { ++MovingRejected; ReadyByCar[Car]=2; }
            else if(!bSingleSeater && Elapsed<SettleTime) ReadyByCar[Car]=1;
            else if(AgeByCar[Car]>(bSingleSeater ? 2.95 : MaxWorkTime)) ReadyByCar[Car]=2;
            continue;
        }
        // Match the field's fixed PitPlan for staging before arrival and
        // after launch. A registered stationary stop always uses its actual bay.
        if(Car>=BoxCount || T.t<LaneOuter-5.75 || T.t>BoxT+1.25) continue;
        const int32 AssignedBay=bSingleSeater ? Cars-1-Car : Car;
        const double ToBox=Geometry->Delta(T.s,BoxFirst+AssignedBay*BoxSpacing);
        if(T.pit_phase==SIM_PIT_IN_LANE && ToBox>=-3.5 && ToBox<=32.)
        { BayByCar[Car]=AssignedBay; ReadyByCar[Car]=1; }
        else if(T.pit_phase==SIM_PIT_RELEASED && ToBox>=-10. && ToBox<=3.5)
        { BayByCar[Car]=AssignedBay; ReadyByCar[Car]=2; }
    }
    for(auto& Existing:Slot)
    {
        if(!Existing.bBuilt || Existing.Car==INDEX_NONE) continue;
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
        if(Bay==INDEX_NONE || bReady!=(Pass!=0) || BayOwner[Bay]!=INDEX_NONE) continue;
        int32 I=INDEX_NONE;
        for(int32 K=0;K<Pool;++K) if(Slot[K].Car==Car && !Used[K]) { I=K;break; }
        if(I==INDEX_NONE)
        {
            for(int32 K=0;K<Pool;++K) if(!Used[K] && Slot[K].Car==INDEX_NONE) { I=K;break; }
        }
        if(I==INDEX_NONE) continue;
        auto& Crew=Slot[I];
        Used[I]=true; BayOwner[Bay]=Car;
        if(!Crew.bBuilt)
        {
            UMaterialInterface* Mat=LoadObject<UMaterialInterface>(nullptr,
                TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster"));
            if(!Mat) continue;
            if (bSingleSeater)
            {
                // Two handlers per corner, two jack operators. The existing
                // GT3 three-person choreography is never time-compressed.
                for (int32 R=0;R<10;++R)
                    Crew.Rig[R].Build(Actor,Actor->GetRootComponent(),Mat,Bay%6,R>=8 ? 2 : R%2);
                for (int32 J=0;J<16;++J)
                    Crew.Prop[J]=J<8 ? FFormulaGrid::CreatePitWheel(Actor,J<4)
                                    : BuildProp(Actor,Mat,J<12 ? 4 : J<14 ? 9 : 3);
            }
            else
            {
                for(int32 Role=0;Role<3;++Role) Crew.Rig[Role].Build(Actor,Actor->GetRootComponent(),Mat,Bay%6,Role);
                for(int32 Type=0;Type<9;++Type) Crew.Prop[Type]=BuildProp(Actor,Mat,Type);
            }
            Crew.bBuilt=true;
        }
        if(Crew.Car!=Car)
        {
            Crew.Car=Car;
            for(auto& Rig:Crew.Rig) Rig.SetTeam(Bay%6);
        }
        for(auto& Prop:Crew.Prop) if(Prop.IsValid()) Prop->SetVisibility(false);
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
        const auto Lat=[&](FVector V){return Lateral+.01*FVector::DotProduct(V-Center,Left);};
        double RaisedHub=0.;
        const auto Hub=[&](int32 HubIndex){
            return FMath::Lerp(SimCoords::ToUeLocation(A.Wheel[Car*4+HubIndex].position),
                SimCoords::ToUeLocation(B.Wheel[Car*4+HubIndex].position),Alpha)+FVector(0,0,RaisedHub);
        };
        int32 FrontGarage=0,RearGarage=2;
        if(FVector::DotProduct(Hub(1)-Hub(0),Left)>0.) FrontGarage=1;
        if(FVector::DotProduct(Hub(3)-Hub(2),Left)>0.) RearGarage=3;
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
        if (bSingleSeater)
        {
            FormulaService(Crew,Car,Bay,Ready,Age,bOccupied,A,B,Alpha);
            continue;
        }
        if(!bOccupied && !bReady)
        {
            const double Rise=MixStep(LiftBegin,LiftTop,Age)*(1.-MixStep(DropBegin,DropDone,Age));
            BodyLift[Car]=BodyTravelCm*Rise;
            RaisedHub=BodyLift[Car]*HubTravelRatio;
            if(Rise>.012)
            {
                for(int32 Leg=0;Leg<3;++Leg)
                {
                    const FVector Pad=Ground(Leg<2?129.:-134.,Leg==0?59.:Leg==1?-59.:0.);
                    if(auto* Foot=Crew.Prop[6+Leg].Get())
                    {
                        Foot->SetWorldTransform(FTransform(FRotator(90.,0.,0.),Pad,
                            FVector((10.+BodyTravelCm*Rise)/15.,1.,1.)));
                        Foot->SetVisibility(true);
                    }
                }
            }
        }
        FVector Staged[3];
        int32 N=0, Waiting=0;
        for(int32 Role=0;Role<3;++Role)
        {
            auto& Rig=Crew.Rig[Role];
            if(bOccupied && !bReady) { Rig.SetVisible(false);++Blocked;continue; }
            const bool bJack=Role==2;
            const bool bLane=Role==1;
            const double Side=bLane?-1.:1.;
            const double Rear=MixStep(8.65,10.4,Age);
            const FVector Front=Hub(bLane?1-FrontGarage:FrontGarage);
            const FVector Back=Hub(bLane?5-RearGarage:RearGarage);
            const FVector WorkHub=FMath::Lerp(Front,Back,Rear);
            constexpr double WorkYGarage=162.;
            // Lane-side work needs space to crouch between the tyre and
            // the marked live lane. When off-mark that worker stays behind
            // the nose instead of stepping into flowing traffic.
            const double Low=(LaneOuter+.29-Lateral)*100.;
            const double YLane=FMath::Max(-144.,Low);
            const bool bTight=bLane && (YLane>-122. || Lat(WorkHub)<LaneOuter+.31);
            if(bTight) ++NoLaneRoom;
            const double HubX=FVector::DotProduct(WorkHub-Center,Along);
            const double Y= bJack?16. : bLane?YLane:WorkYGarage;
            const double X= bJack?325. : bTight?351. : HubX+(bLane?39.:-39.);
            const FVector Work=Ground(X,bTight?84.:Y);
            const FVector Gate=Geometry->ToUe(BoxS+(bLane?4.91:bJack?3.11:-1.16),
                FMath::Min(BoxT+4.60,Garage-1.50));
            const FVector Nose=Ground(491.,bTight?84.:Y);
            const double WorkStart=bLane?4.18:bJack?2.82:2.85;
            const double Leave= bLane?15.1:bJack?15.35:16.1;
            const double WalkDone= bLane?19.78:bJack?17.8:18.65;
            if(bReady || Age>=WalkDone)
            {
                // Keep all feet and equipment behind the working line,
                // regardless of how the arriving car steers into its box.
                const double GateT=FMath::Min(BoxT+4.60,Garage-1.50);
                const double GuardT=FMath::Max(BoxT+2.45,LaneOuter+1.90);
                if(GateT-.43<GuardT) { Rig.SetVisible(false); ++Blocked; continue; }
                const double GateS=BoxS+(bLane?4.91:bJack?3.11:-1.16);
                bool bCrowded=false;
                for(int32 Other=0;Other<FMath::Min(int32(A.CarCount),Cars);++Other)
                {
                    const auto& O=A.Status[Other];
                    const auto& Q=B.Status[Other];
                    if(O.run_state==SIM_RUN_WITHDRAWN) continue;
                    const auto Near=[&](const SimCarStatus& V)
                    {
                        return FMath::Abs(Geometry->Delta(GateS,V.s))<2.95 && FMath::Abs(V.t-GateT)<1.52;
                    };
                    if(Near(O)||Near(Q)) { bCrowded=true; break; }
                }
                if(bCrowded) { Rig.SetVisible(false); ++Blocked; continue; }
                // Feet stay planted across the working line. Track the arriving
                // driver with the helmet and transfer weight once, progressively
                // lowering the torso and presenting the tool, never stepping out.
                const auto& NextStatus=B.Status[Car];
                const double CarS=T.s+Alpha*Geometry->Delta(T.s,NextStatus.s);
                const FVector Watching=Geometry->ToUe(CarS,FMath::Lerp(T.t,NextStatus.t,Alpha),1.05);
                const double Brace=Ready==1 ? RaceCrewMotion::ReadyWeight(Geometry->Delta(CarS,BoxS),Role) : 0.;
                const FVector Facing=Flat(-Along*.45-Left);
                auto P=Walk(Gate,Facing,0.,0.);
                const FVector R=FVector::CrossProduct(FVector::UpVector,P.Forward);
                const FVector Shift=Brace*(P.Forward*4.-FVector::UpVector*7.);
                const FVector Lean=Shift+Brace*(P.Forward*7.-FVector::UpVector*2.);
                P.Pelvis+=Shift; P.Chest+=Lean; P.Head+=Lean;
                const FVector Look=(Watching-P.Head).GetSafeNormal();
                const double NeckYaw=FMath::Clamp(FMath::Atan2(FVector::DotProduct(Look,R),
                    FVector::DotProduct(Look,P.Forward)),-1.16,1.16);
                P.HeadForward=P.Forward*FMath::Cos(NeckYaw)+R*FMath::Sin(NeckYaw)+FVector(0,0,Look.Z);
                for(int32 H=0;H<2;++H)
                {
                    const double D=H?1.:-1.;
                    P.Foot[H]+=P.Forward*(D*8.);
                    P.Hip[H]+=Shift;
                    P.Knee[H]=Bend(P.Hip[H],P.Foot[H],P.Forward,43.,43.);
                    P.Shoulder[H]+=Lean;
                    P.Hand[H]+=Lean+P.Forward*((H?18.:3.)+Brace*(H?10.:14.))+
                        FVector(0,0,(H?15.:1.)+Brace*(H?12.:5.));
                    P.Elbow[H]=Bend(P.Shoulder[H],P.Hand[H],D*R*.54-P.Forward*.5,27.,27.);
                }
                P.HandForward[1]=Flat(P.Forward+R*.12)-FVector(0,0,.32);
                const int32 ToolId=bJack?2:4+Role;
                if(auto* Held=Crew.Prop[ToolId].Get())
                {
                    Held->SetWorldLocationAndRotation(P.Hand[1]+P.HandForward[1]*4.,P.HandForward[1].Rotation());
                    Held->SetVisibility(true);
                }
                Rig.SetVisible(true); Rig.Pose(P);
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
            // Gait is a function of distance actually covered, not a metronome.
            // A stationary jack operator or a safe-apron signaler never marches.
            const auto TravelAt=[&](double Time)
            {
                if(Time<WorkStart)
                    return bLane?(Time<2.42?Segment(Gate,Nose,.32,2.42,Time):Segment(Nose,Work,2.42,WorkStart,Time)):
                        Segment(Gate,Work,.32,WorkStart,Time);
                if(Time>Leave)
                    return bLane?(Time<17.44?Segment(Work,Nose,Leave,17.44,Time):Segment(Nose,Gate,17.44,WalkDone,Time)):
                        Segment(Work,Gate,Leave,WalkDone,Time);
                const double XShift=bJack||bTight ? 0. : FVector::DotProduct(Back-Front,Along)*(MixStep(8.65,10.4,Time)-Rear);
                return Work+Along*XShift;
            };
            const FVector At=TravelAt(Age);
            // Representative external air fitting; no repeated floor-jack pumping.
            const FVector Coupler=Ground(243.,14.)+FVector(0,0,65.+BodyLift[Car]);
            const FVector Tool=bJack?Coupler:
                bTight?Ground(285.,72.)+FVector(0,0,64.):WorkHub+Left*(Side*22.);
            FVector Aim=Tool-At;
            if(Age<WorkStart-.32)
                Aim=(bLane && Age<2.29 ? Nose : Work)-At;
            else if(Age>Leave+.27)
                Aim=(bLane && Age<17.30 ? Nose : Gate)-At;
            const FVector Travel=TravelAt(Age+.06)-TravelAt(Age-.06);
            const double Pace=MixStep(0.,17.,Travel.Size2D());
            const double Steps=Age<WorkStart ? (bLane && Age>=2.42 ? FVector::Dist2D(Gate,Nose)+FVector::Dist2D(Nose,At) : FVector::Dist2D(Gate,At)) :
                Age>Leave ? (bLane && Age>=17.44 ? FVector::Dist2D(Work,Nose)+FVector::Dist2D(Nose,At) : FVector::Dist2D(Work,At)) :
                FVector::Dist2D(Front,Back)*Rear;
            if(Age>8.65 && Age<10.4 && Pace>.01 && !bJack && !bTight)
                Aim=FMath::Lerp(Flat(Aim),Flat(Travel),Pace);
            const double JackCrouch=MixStep(2.70,3.18,Age)*(1.-MixStep(3.45,4.25,Age))+
                MixStep(13.63,14.14,Age)*(1.-MixStep(14.65,15.40,Age));
            const double Crouch=bJack?JackCrouch:MixStep(WorkStart-.16,WorkStart+.42,Age)*
                (1.-MixStep(Leave-.38,Leave+.16,Age))*(1.-MixStep(8.59,9.03,Age)*(1.-MixStep(10.03,10.47,Age)));
            auto P=Blend(Walk(At,Aim,Steps,Pace),Service(At,Tool,Age,bJack),Crouch);
            P.HeadForward=FMath::Lerp(P.Forward-FVector::UpVector*.12,
                (Tool-P.Head).GetSafeNormal(),Crouch*.8);
            if(bJack && Crouch>.02)
            {
                const FVector R=FVector::CrossProduct(FVector::UpVector,P.Forward);
                P.HandForward[1]=Flat(Coupler-P.Hand[1]);
                P.Elbow[1]=Bend(P.Shoulder[1],P.Hand[1],R-FVector::UpVector*.5,27.,27.);
            }
            FVector SpareCenter=FVector::ZeroVector;
            FVector SpareAxis=FVector::ForwardVector;
            const bool bCarrySpare=bTight && Age<5.74;
            const bool bParkSpare=bTight && Age>=5.74 && Age<15.0;
            if(bTight)
            {
                const double SetDown=MixStep(4.43,5.38,Age)*(1.-MixStep(5.74,6.38,Age));
                P=Blend(Walk(At,Aim,Steps,Pace*.83),Service(At,Tool,Age,false),SetDown);
                P.HeadForward=FMath::Lerp(P.Forward-FVector::UpVector*.16,
                    (Tool-P.Head).GetSafeNormal(),SetDown*.65);
                if(bCarrySpare || bParkSpare)
                {
                    const FVector Workshop=Flat(Tool-Work);
                    SpareAxis=bCarrySpare?P.Forward:Workshop;
                    SpareCenter=bCarrySpare ?
                        At+P.Forward*36.+FVector(0,0,FMath::Lerp(94.,34.5,SetDown)) :
                        Work+Workshop*36.+FVector(0,0,34.5);
                    const FVector R=FVector::CrossProduct(FVector::UpVector,P.Forward);
                    if(bCarrySpare)
                    {
                        // Palms stay against the sidewalls of the wheel as
                        // the unassigned lane-side worker places a spare.
                        for(int32 HandIndex=0;HandIndex<2;++HandIndex)
                        {
                            const double D=HandIndex?1.:-1.;
                            const FVector Want=SpareCenter+R*D*24.+FVector(0,0,15.);
                            P.Hand[HandIndex]=P.Shoulder[HandIndex]+(Want-P.Shoulder[HandIndex]).GetClampedToMaxSize(52.);
                            P.Elbow[HandIndex]=Bend(P.Shoulder[HandIndex],P.Hand[HandIndex],R*D-FVector::UpVector*.57,27.,27.);
                            P.HandForward[HandIndex]=(SpareCenter-P.Hand[HandIndex]).GetSafeNormal();
                        }
                    }
                    else if(Age>13.05 && Age<14.75)
                    {
                        // Signal clear from the safe apron; do not kneel
                        // between the sidewall and the live lane.
                        const double Signal=MixStep(13.05,13.35,Age)*(1.-MixStep(14.4,14.75,Age));
                        P.Hand[1]+=Signal*(R*9.+FVector(0,0,50.));
                        P.Elbow[1]=Bend(P.Shoulder[1],P.Hand[1],R-FVector::UpVector*.60,27.,27.);
                    }
                }
            }
            const int32 Corner=Age<10.4?(bLane?1-FrontGarage:FrontGarage):(bLane?5-RearGarage:RearGarage);
            const double TireAge=Age-(Age<10.4?5.85:11.53);
            const bool bHandling=!bJack && !bTight && TireAge>=0. && TireAge<2.20;
            const double Pull=MixStep(0.,.52,TireAge)*(1.-MixStep(1.73,2.20,TireAge));
            const double Sweep=MixStep(.24,.85,TireAge)*(1.-MixStep(1.26,1.94,TireAge));
            const FVector Tire=Hub(Corner)+Left*Side*(2.+Pull*(bLane?31.:30.+17.*Sweep))+
                Along*(Sweep*(bLane?-35.:40.))+FVector(0,0,9.*Sweep);
            if(bHandling)
            {
                // The rim first clears the hub along its axle. Only then do
                // the hands sweep it longitudinally away from the inside knee.
                const FVector BodyRight=FVector::CrossProduct(FVector::UpVector,P.Forward);
                const double Grip=MixStep(0.,.20,TireAge)*(1.-MixStep(2.00,2.20,TireAge));
                for(int32 Hand=0;Hand<2;++Hand)
                {
                    const double D=Hand?1.:-1.;
                    const FVector Want=Tire+Along*(bLane?15.:-17.)+Left*Side*(D*12.)+FVector(0,0,26.);
                    P.Hand[Hand]=FMath::Lerp(P.Hand[Hand],P.Shoulder[Hand]+
                        (Want-P.Shoulder[Hand]).GetClampedToMaxSize(53.),Grip);
                    P.Elbow[Hand]=Bend(P.Shoulder[Hand],P.Hand[Hand],BodyRight*D-FVector::UpVector*.66,27.,27.);
                    P.HandForward[Hand]=(Tire-P.Hand[Hand]).GetSafeNormal();
                }
            }
            if(!bJack && !bTight && !bHandling && Crouch>.75)
                P.HandForward[1]=(Tool-P.Hand[1]).GetSafeNormal();
            const double Gap=100.*(FMath::Min3(Lat(P.Pelvis)-.22,Lat(P.Foot[0])-.13,Lat(P.Foot[1])-.13)-LaneOuter);
            const double GarageLimit=Garage-.21;
            const auto AwayFromCar=[&](FVector V,double Radius)
            {
                const FVector Offset=V-Center;
                return FMath::Abs(FVector::DotProduct(Offset,Along))>209.+Radius ||
                    FMath::Abs(FVector::DotProduct(Offset,Left))>98.+Radius;
            };
            bool bFits=Gap>=0. && Lat(P.Pelvis)<GarageLimit && AwayFromCar(P.Pelvis,15.) &&
                AwayFromCar(P.Foot[0],5.) && AwayFromCar(P.Foot[1],5.);
            // Protect the footprint and torso. Hands are allowed to touch
            // the intended tyre / support but cannot casually cross the lane.
            for(const FVector& U:{P.Chest,P.Head,P.Hand[0],P.Hand[1]})
                bFits &= Lat(U)>=LaneOuter+.05;
            for(int32 K=0;K<N;++K)
            {
                const double D=FVector::Dist2D(Staged[K],P.Pelvis);
                if(D<42.) { bFits=false;break; }
            }
            if(!bFits) { Rig.SetVisible(false);++Blocked;continue; }
            for(int32 K=0;K<N;++K) MinWorkerGap=FMath::Min(MinWorkerGap,FVector::Dist2D(Staged[K],P.Pelvis));
            LowestLaneGap=FMath::Min(LowestLaneGap,Gap);
            Staged[N++]=P.Pelvis;
            Rig.SetVisible(true);
            Rig.Pose(P);
            if(bJack && Age>=2.74 && Age<15.25 && Crew.Prop[2].IsValid() && Crew.Prop[3].IsValid())
            {
                const bool bCoupled=Age>=LiftBegin && Age<DropBegin;
                const FVector Nozzle=bCoupled?Coupler:(P.Hand[1]+P.HandForward[1]*5.);
                const FVector Connection=Ground(360.,18.)+FVector(0,0,3.);
                const FVector Delta=Nozzle-Connection;
                Crew.Prop[2]->SetWorldLocationAndRotation(Nozzle,(-Along).Rotation());
                Crew.Prop[3]->SetWorldTransform(FTransform(FRotationMatrix::MakeFromX(Delta).ToQuat(),
                    Connection,FVector(Delta.Size()/81.,1.,1.)));
                Crew.Prop[2]->SetVisibility(true);
                Crew.Prop[3]->SetVisibility(true);
                ++JackSamples;
            }
            if(!bJack && !bTight && !bHandling && Crew.Prop[4+Role].IsValid())
            {
                const FVector AimAtHub=(Tool-P.Hand[1]).GetSafeNormal();
                const FVector GunAim=FMath::Lerp((P.Forward-FVector(0,0,.43)).GetSafeNormal(),AimAtHub,Crouch).GetSafeNormal();
                if(!GunAim.IsNearlyZero())
                {
                    Crew.Prop[4+Role]->SetWorldLocationAndRotation(P.Hand[1]+GunAim*4.,GunAim.Rotation());
                    Crew.Prop[4+Role]->SetVisibility(true);
                }
            }
            if(bHandling && Crew.Prop[Role].IsValid() && Lat(Tire)>LaneOuter+.185)
            {
                Crew.Prop[Role]->SetWorldLocationAndRotation(Tire,(Left*Side).Rotation());
                Crew.Prop[Role]->SetVisibility(true);
                WheelOffByCar[Car]|=1u<<Corner;
                ++TireSamples;
            }
            if((bCarrySpare || bParkSpare) && Crew.Prop[Role].IsValid() && Lat(SpareCenter)>LaneOuter+.38)
            {
                Crew.Prop[Role]->SetWorldLocationAndRotation(SpareCenter,SpareAxis.Rotation());
                Crew.Prop[Role]->SetVisibility(true);
            }
            ++ActiveNow; ++LastVisible[Car];
            const auto H=[&](FVector V){
                for(int32 K=0;K<3;++K) PoseHash=HashCombineFast(PoseHash,GetTypeHash(FMath::RoundToInt(V[K]*10.)));
            };
            H(P.Foot[0]);H(P.Foot[1]);H(P.Chest);H(P.Hand[0]);H(P.Hand[1]);
        }
        if(!N && !Waiting) continue;
        PeakCrew=FMath::Max(PeakCrew,ActiveNow);
        if(bReady)
        {
            FrameWide();
            bCamera[Car]=FMath::Abs(Geometry->Delta(BoxS,T.s))<12.;
            continue;
        }
        const int32 Phase=Age<4.3?0:Age<8.65?1:Age<10.4?2:Age<15.?3:4;
        StageMask|=1u<<Phase;
        CarsSeen|=1u<<Car;
        ++Samples;
        PeakCrew=FMath::Max(PeakCrew,ActiveNow);
        LastAge=Age;
        if(FirstShown==INDEX_NONE) { FirstShown=Frame; FirstCar=Car; FirstBay=Bay; }
        if(Age<3.15 || Age>=17.65) FrameWide();
        else
        {
            Eye[Car]=Geometry->ToUe(S-4.1,Lateral+4.30,3.15);
            Target[Car]=Geometry->ToUe(S+.20,Lateral-.02,.84);
        }
        bCamera[Car]=true;
    }
    for(int32 I=0;I<Pool;++I)
    {
        if(Used[I]) continue;
        if(Slot[I].Car!=INDEX_NONE && Slot[I].bBuilt)
        {
            for(auto& Rig:Slot[I].Rig) Rig.SetVisible(false);
            for(auto& Prop:Slot[I].Prop) if(Prop.IsValid()) Prop->SetVisibility(false);
        }
        Slot[I].Car=INDEX_NONE;
    }
}

// AX-26: one team per occupied bay, evaluated from recording time rather
// than delta time. Seeking back during a change reattaches the old wheels.
void FPitCrewPlayback::FormulaService(FSlot& Crew,int32 Car,int32 Bay,int32 Ready,double Age,
    bool bOccupied,const FSimFrame& A,const FSimFrame& B,double Alpha)
{
    const auto& Status=A.Status[Car];
    const bool bWorking=Ready==0 && !bOccupied;
    const double BoxS=BoxFirst+Bay*BoxSpacing;
    const double S=bWorking ? Status.s : BoxS;
    const double T=bWorking ? Status.t : BoxT;
    const FVector Up=FVector::UpVector;
    const FVector Centre=Geometry->ToUe(S,T);
    const FVector Fwd=Flat(Geometry->ToUe(S+1.,T)-Centre);
    const FVector Left=Flat(Geometry->ToUe(S,T+1.)-Centre);
    const FVector Origin=Centre+13.6*Fwd; // CG to axle midpoint
    const double LaneRoom=100.*(T-LaneOuter);
    const auto LaneClear=[&](FVector Pos){return LaneRoom+(Pos-Centre).Dot(Left);};
    const auto SetProp=[&](int32 J,FVector Pos,FVector Dir,FVector Scale=FVector::OneVector,double Roll=0.)
    {
        if(auto* P=Crew.Prop[J].Get())
        {
            const FQuat Facing=J<8 ? FQuat(Dir,Roll)*FRotationMatrix::MakeFromYZ(Dir,Up).ToQuat()
                                     : FRotationMatrix::MakeFromX(Dir).ToQuat();
            P->SetWorldTransform(FTransform(Facing,Pos,Scale));
            P->SetVisibility(true);
        }
    };
    for(auto& Rig:Crew.Rig) Rig.SetVisible(false);
    if (bOccupied) { ++Blocked; return; }
    FVector Staged[10];
    int32 Shown=0;
    const auto Show=[&](int32 J,FPose P)
    {
        const double Margin=FMath::Min3(LaneClear(P.Pelvis)-17.,LaneClear(P.Foot[0])-9.,LaneClear(P.Foot[1])-9.);
        if (Margin<0.) { ++NoLaneRoom; return; }
        for(int32 K=0;K<Shown;++K) MinWorkerGap=FMath::Min(MinWorkerGap,FVector::Dist2D(Staged[K],P.Pelvis));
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
        Rig.SetVisible(true);
        Rig.Pose(P);
        for (int32 K=0;K<3;++K)
            PoseHash=HashCombineFast(PoseHash,GetTypeHash(FMath::RoundToInt(P.Hand[1][K]*10.)));
    };
    const double Lift=bWorking ? MixStep(.12,.45,Age)*(1.-MixStep(2.15,2.45,Age)) : 0.;
    BodyLift[Car]=BodyTravelCm*Lift;
    const double HubLift=BodyLift[Car]*HubTravelRatio;
    const double Attend=bWorking ? MixStep(0.,.26,Age)*(1.-MixStep(2.32,2.86,Age)) : 0.;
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
        W.Hub=bWorking ? FMath::Lerp(SimCoords::ToUeLocation(A.Wheel[Index].position),
            SimCoords::ToUeLocation(B.Wheel[Index].position),Alpha)+Up*HubLift :
            W.Mark+W.Out*Track+Up*W.Radius;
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
            W.bShow[Role]=bWorking ? (bNew ? Age<1.93 : Age>=.45) : (!bLane && bNew!=(Ready==2));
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
    for (int32 Corner=0;Corner<4;++Corner)
    {
        const bool bLane=(Corner&1)!=0;
        if(!bWorking && bLane) continue;
        const auto& W=Corners[Corner];
        for(int32 Role=0;Role<2;++Role)
        {
            const bool bNew=Role!=0;
            const FVector Away=W.Axis*(bNew ? 1. : -1.);
            const bool bGun=bWorking && !W.bOff && bNew==(Age>=1.93);
            const FVector Tyre=W.Tyre[Role];
            const FVector GunTip=W.Hub+W.Out*(.5*W.Width+5.);
            const FVector Focus=bGun ? GunTip : Tyre+Up*W.Radius;
            const FVector Anchor=W.bShow[Role] && !bGun ? Tyre : W.Hub;
            // Stand past the tread circle instead of astride it. Kneel in
            // the wheel's plane (toe/heel clear of the sidewall), and put the
            // wrists on the near upper tread; only gloves may touch rubber.
            const auto TakePose=[&](double Retreat)
            {
                const double Outward=bLane ? FMath::Min(9.,LaneClear(Anchor)-26.) : 16.;
                FVector Feet=Anchor+Away*(72.+Retreat)+W.Out*Outward;
                Feet.Z=Centre.Z;
                FPose P=Service(Feet,Focus,Age,false);
                const FVector R=FVector::CrossProduct(Up,P.Forward);
                for(int32 H=0;H<2;++H)
                {
                    const double Side=H ? 1. : -1.;
                    P.Foot[H]=Feet+Away*(6.+Side*12.)+R*Side*10.+Up*9.;
                    P.Knee[H]=FMath::Lerp(P.Hip[H],P.Foot[H],.68)
                        +W.Out*(H ? 10. : -10.)-Away*6.;
                    if(!bGun && W.bShow[Role])
                    {
                        const FVector Tread=(Away*.64+Up*.77).GetSafeNormal();
                        const FVector Want=Tyre+Tread*(W.Radius+8.)+W.Out*(Side*(.5*W.Width-3.));
                        P.Hand[H]=P.Shoulder[H]+(Want-P.Shoulder[H]).GetClampedToMaxSize(54.);
                        P.Elbow[H]=Bend(P.Shoulder[H],P.Hand[H],Away*.78+W.Out*Side,27.,27.);
                        P.HandForward[H]=-Tread;
                    }
                }
                P.HeadForward=bWorking ? (Focus-P.Head).GetSafeNormal() : Flat(-Fwd-W.Out*.76);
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
            WheelBodyGap=FMath::Min(WheelBodyGap,Gap);
            if(Gap<0.) ++WheelBodyClips;
            if(bGun)
            {
                const FVector Aim=(GunTip-P.Hand[1]).GetSafeNormal();
                SetProp(8+Corner,P.Hand[1]+Aim*3.,Aim);
                P.HandForward[1]=Aim;
            }
            Show(Corner*2+Role,P);
        }
    }
    // Separate nose and tail jacks; withdraw laterally before the car
    // can leave. No GT air-jack coupler above the open nose.
    for(int32 J=0;J<2;++J)
    {
        const FVector Axis=J ? -Fwd : Fwd;
        const double Tip=J ? 211. : 265.;
        const double SideStep=1.-Attend;
        const FVector Pad=Origin+Axis*(Tip+SideStep*48.)+Left*(SideStep*165.)+Up*1.;
        const FVector Pivot=Pad+Axis*37.+Up*7.;
        const FVector Grip=Pivot+Axis*(43.+9.*Lift)+Up*(72.-31.*Lift);
        const FVector Feet=Pad+Axis*112.-Up;
        auto P=Service(Feet,Grip,Age,true);
        P.HeadForward=bWorking ? (Pivot-P.Head).GetSafeNormal() : Flat(-Fwd-Left*.58);
        const double Gap=BodyGap(P);
        WheelBodyGap=FMath::Min(WheelBodyGap,Gap);
        if(Gap<0.) ++WheelBodyClips;
        Show(8+J,P);
        SetProp(12+J,Pad,Axis,FVector(1.,1.,1.+Lift*.5));
        SetProp(14+J,Pivot,Grip-Pivot,FVector((Grip-Pivot).Size()/81.,2.2,2.2));
        if (Lift>0.) ++JackSamples;
    }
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
    bCamera[Car]=bWorking || FMath::Abs(Geometry->Delta(BoxS,Status.s))<12.;
    bWideCamera[Car]=true;
}


bool FPitCrewPlayback::Camera(int32 Car,FVector& At,FVector& Look,bool bProbe) const
{
    if(bProbe && ProbeCar!=INDEX_NONE)
    {
        if(bWideCamera[ProbeCar])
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
    FFileHelper::SaveStringToFile(FString::Printf(TEXT(
        "observed_stops=%d\nservice_cars=%d\nsamples=%d\npeak_crew=%d\nactive_crew=%d\n"
        "selected_wide_camera=%d\nstage_mask=%u\nfirst_shown_frame=%lld\nfirst_car=%d\nfirst_bay=%d\n"
        "min_lane_margin_cm=%.3f\nmin_worker_separation_cm=%.3f\n"
        "lane_side_no_room=%d\nblocked_poses=%d\nmoving_rejected=%d\nlast_service_age=%.4f\npose_hash=%u\n"
        "ready_workers=%d\napproach_workers=%d\nrelease_workers=%d\n"
        "approach_samples=%d\nrelease_samples=%d\nmin_ready_margin_cm=%.3f\n"
        "jack_samples=%d\ntire_samples=%d\nselected_body_lift_cm=%.3f\nselected_hub_lift_cm=%.3f\nselected_workers=%d\nselected_off_mask=%u\nmin_wheel_body_clearance_cm=%.3f\nwheel_body_clip_samples=%d\n"),
        StopsFound,ServiceCars,Samples,PeakCrew,ActiveNow,
        int32(ProbeCar>=0 && ProbeCar<Cars && bWideCamera[ProbeCar]),StageMask,FirstShown,FirstCar+1,FirstBay+1,
        LowestLaneGap,MinWorkerGap,NoLaneRoom,Blocked,MovingRejected,LastAge,PoseHash,ReadyNow,ApproachNow,ReleaseNow,ApproachSamples,ReleaseSamples,MinReadyMargin,JackSamples,TireSamples,BodyLiftCm(ProbeCar),HubLiftCm(ProbeCar),
        ProbeCar>=0 && ProbeCar<Cars ? LastVisible[ProbeCar] : 0,
        ProbeCar>=0 && ProbeCar<Cars ? uint32(WheelOffByCar[ProbeCar]) : 0u,WheelBodyGap,WheelBodyClips),*Path);
}

void FPitCrewPlayback::Stop()
{
    if(auto* A=Owner.Get()) A->Destroy();
    Owner.Reset();
}
