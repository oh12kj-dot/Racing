#include "CourseSmoke.h"
#include "BrakeLockSmoke.h"
#include "CourseLook.h"
#include "RaceSpectator.h"
#include "SimCoords.h"
#include "TrackMesh.h"
#include "Components/DirectionalLightComponent.h"
#include "Engine/DirectionalLight.h"
#include "Engine/World.h"
#include "EngineUtils.h"
#include "GameFramework/Actor.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Algo/Sort.h"
#include "ProceduralMeshComponent.h"

namespace
{
    constexpr int32 MaxPuffs=1728;     // 192 for locked wheels + 1536 for the rest
    constexpr int32 MaxStones=256;
    constexpr double ReachCm=30000.;   // from the camera
    constexpr double Gravity=980.;

    struct FPuffStyle
    {
        double Life;        // s
        double R0,R1;       // cm, at the tyre and spread out
        double Rise;        // cm, how far the middle climbs
        float Alpha;        // of a fresh puff
        double Carry;       // share of the car's speed the air keeps at first
        FLinearColor Albedo;
    };
    // Sizes from the photographs: locked wheel .35-1.7 car heights, gravel .8-2.7, slide about 1.
    const FPuffStyle& Style(FCourseSmoke::EKind K)
    {
        static const FPuffStyle S[FCourseSmoke::KindCount]={
            {2.1, 22.,150., 80.,.50f,.26,{.78f,.79f,.81f}},   // lock
            {2.6, 28.,200.,110.,.50f,.22,{.78f,.79f,.81f}},   // slide
            {1.9, 24.,150., 80.,.38f,.20,{.76f,.77f,.79f}},   // spin
            {3.4, 42.,270.,190.,.56f,.24,{.53f,.44f,.33f}},   // gravel dust
            {1.7, 28.,150., 75.,.30f,.18,{.38f,.31f,.21f}},   // dry soil under turf
            { .9, 22., 80., 45.,.34f,.35,{.42f,.41f,.40f}},   // car against car
            { .62,20., 60.,100.,.30f,.42,{.80f,.82f,.84f}},   // water off a tyre: see Water()
            {2.4,150.,360.,110.,.13f,.10,{.80f,.82f,.84f}}};  // mist left behind
        return S[K];
    }

    uint32 Mix(uint32 N) { N^=N>>16; N*=0x7feb352du; N^=N>>15; N*=0x846ca68bu; N^=N>>16; return N; }
    double Unit(uint32 N) { return double(Mix(N)&0xffffu)/65535.; }
    uint32 KeyOf(int64 F,const FCourseSmoke::FEvent& E) { return Mix(uint32(F)*0x9e3779b1u+uint32(E.Car)*0x85ebca6bu+uint32(E.Wheel)*0xc2b2ae35u+uint32(E.Kind)*977u); }

    double TyreRadiusCm(ECourseCar Class,int32 Wheel)
    {
        return Class==ECourseCar::Formula ? 35.25 : Class==ECourseCar::Road ? 33.5 : Wheel<2 ? 34.5 : 35.5;
    }
}

void FCourseStreaks::Add(const FVector& Eye,const FVector& Tail,const FVector& Head,double Width,const FLinearColor& Color,float Gain)
{
    const FVector Face=(Eye-Head).GetSafeNormal();
    FVector Side=FVector::CrossProduct(Head-Tail,Face).GetSafeNormal();
    if(Side.IsNearlyZero()) return;
    Side*=Width*.5;
    const int32 B=P.Num();
    P.Append({Tail-Side,Tail+Side,Head-Side,Head+Side});
    N.Append({Face,Face,Face,Face});
    UV.Append({{0,0},{1,0},{0,1},{1,1}});
    const FVector2D G(Gain,0.);
    Bright.Append({G,G,G,G});
    C.Append({Color,Color,Color,Color});
    I.Append({B,B+2,B+1,B+1,B+2,B+3});
}

void FCourseStreaks::Show(UProceduralMeshComponent* Mesh,int32 Section) const
{
    if(!Mesh) return;
    if(P.IsEmpty()) { if(Mesh->GetProcMeshSection(Section)) Mesh->ClearMeshSection(Section); return; }
    Mesh->CreateMeshSection_LinearColor(Section,P,I,N,UV,Bright,{},{},C,{},false);
}

UProceduralMeshComponent* FCourseStreaks::Make(AActor* Owner,const TCHAR* Name)
{
    auto* Look=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_CourseStreak.M_CourseStreak"));
    if(!Owner || !Look) return nullptr;
    auto* Mesh=NewObject<UProceduralMeshComponent>(Owner,Name);
    Owner->AddInstanceComponent(Mesh);
    if(auto* Root=Owner->GetRootComponent()) Mesh->SetupAttachment(Root); else Owner->SetRootComponent(Mesh);
    Mesh->SetAbsolute(true,true,true);
    Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    Mesh->SetCastShadow(false);
    Mesh->SetVisibleInRayTracing(false);
    Mesh->RegisterComponent();
    Mesh->SetMaterial(0,Look);
    return Mesh;
}

void FCourseSmoke::FQuadGrid::Build(const FTrackGeometry& Track)
{
    Cells.Reset();
    for(const auto& Strip:Track.VenueSurfaces) for(const auto& Quad:Strip.Quads)
    {
        FBox B(ForceInit);
        for(const FVector& V:Quad.P) B+=V;
        for(int32 X=FMath::FloorToInt32(B.Min.X/8.);X<=FMath::FloorToInt32(B.Max.X/8.);++X)
            for(int32 Z=FMath::FloorToInt32(B.Min.Z/8.);Z<=FMath::FloorToInt32(B.Max.Z/8.);++Z)
                Cells.FindOrAdd({X,Z}).Add(&Quad);
    }
}

int32 FCourseSmoke::FQuadGrid::At(const FVector& HubCm,double RadiusCm,double& GroundCm) const
{
    // Quads use the simulator's metres with Y up.
    const double X=HubCm.X*.01,Z=HubCm.Y*.01,Foot=(HubCm.Z-RadiusCm)*.01;
    const auto* Near=Cells.Find({FMath::FloorToInt32(X/8.),FMath::FloorToInt32(Z/8.)});
    if(!Near) return -1;
    int32 Found=-1;
    double Best=.6; // another level of the venue is not the ground of this wheel
    for(const auto* Q:*Near) for(const FIntVector& T:{FIntVector(0,1,2),FIntVector(1,3,2)})
    {
        const FVector &A=Q->P[T.X],&B=Q->P[T.Y],&C=Q->P[T.Z];
        const double Area=(B.X-A.X)*(C.Z-A.Z)-(B.Z-A.Z)*(C.X-A.X);
        if(FMath::Abs(Area)<1.e-6) continue;
        const double V=((X-A.X)*(C.Z-A.Z)-(Z-A.Z)*(C.X-A.X))/Area,W=((B.X-A.X)*(Z-A.Z)-(B.Z-A.Z)*(X-A.X))/Area;
        if(FMath::Min3(V,W,1.-V-W)<-1.e-6) continue;
        const double Y=(1.-V-W)*A.Y+V*B.Y+W*C.Y,Gap=FMath::Abs(Foot-Y);
        if(Gap<Best) { Best=Gap; Found=Q->Material; GroundCm=Y*100.; }
    }
    return Found;
}

void FCourseSmoke::Bind(UWorld* World,ECourseCar InClass,bool bVenueSurfaces,bool bWet,const FVector& WindTowards)
{
    *this=FCourseSmoke();
    Class=InClass; bVenue=bVenueSurfaces; bWetRace=bWet;
    bLock=CourseLook::LockSmoke(); bSpin=CourseLook::WheelspinSmoke(); bDust=CourseLook::Dust();
    bWater=bWet && CourseLook::RoosterTail();
    Wind=WindTowards.GetSafeNormal2D()*230.; // a light breeze, as the flags show
    Ring.SetNum(Keep); RingFrame.Init(INDEX_NONE,Keep);
    auto* Puff=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_CourseSmoke.M_CourseSmoke"));
    if(World && Puff && (bLock || bSpin || bDust || bWater))
    {
        FActorSpawnParameters Params;
        Params.Name=TEXT("CourseSmoke");
        if(AActor* Owner=World->SpawnActor<AActor>(AActor::StaticClass(),FTransform::Identity,Params))
        {
            auto* M=NewObject<UProceduralMeshComponent>(Owner,TEXT("Puffs"));
            Owner->AddInstanceComponent(M);
            Owner->SetRootComponent(M);
            M->SetCollisionEnabled(ECollisionEnabled::NoCollision);
            M->SetCastShadow(false);
            M->SetVisibleInRayTracing(false);
            M->RegisterComponent();
            auto* Mid=UMaterialInstanceDynamic::Create(Puff,M);
            M->SetMaterial(0,Mid);
            // The light a white card facing the sun would send back, and the blue of the sky on the other side.
            FVector ToSun(0,0,1);
            Sunlight=FLinearColor(2.f,2.f,2.f);
            for(TActorIterator<ADirectionalLight> It(World);It;++It)
                if(auto* Sun=It->FindComponentByClass<UDirectionalLightComponent>())
                {
                    ToSun=-Sun->GetForwardVector();
                    Sunlight=FLinearColor(Sun->GetLightColor())*(Sun->Intensity*.8f/UE_PI);
                    break;
                }
            Mid->SetVectorParameterValue(TEXT("ToSun"),FLinearColor(ToSun));
            Mid->SetVectorParameterValue(TEXT("SunLight"),Sunlight);
            // Under an overcast sky nearly all the light comes from above and it has no colour.
            const float Sky=bWet ? .95f : .22f*Sunlight.GetLuminance();
            Mid->SetVectorParameterValue(TEXT("SkyLight"),bWet ? FLinearColor(Sky*.97f,Sky,Sky*1.04f) : FLinearColor(Sky*.84f,Sky*.96f,Sky*1.2f));
            Mesh=M; Look=Mid;
            if(bDust) Stones=FCourseStreaks::Make(Owner,TEXT("Stones"));
        }
    }
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP course_vfx lock_smoke=%d wheelspin_smoke=%d dust=%d rooster_tail=%d"),
        Mesh.IsValid()&&bLock ? 2 : 1,Mesh.IsValid()&&bSpin ? 1 : 0,Mesh.IsValid()&&bDust ? 2 : 1,Mesh.IsValid()&&bWater ? 1 : 0);
}

void FCourseSmoke::Events(const FSimRecording& Rec,int64 F,TArray<FEvent>& Out) const
{
    Out.Reset();
    if(F<2) return;
    const FSimFrame& K=Rec.Get(F);
    if(!K.bWheelAudio) return;
    const FSimFrame& Before=Rec.Get(F-2);
    for(int32 C=0;C<int32(K.CarCount) && C<SimMaxCars;++C)
    {
        const auto& St=K.Status[C];
        if(St.run_state!=SIM_RUN_RUNNING) continue;
        const FVector Body=SimCoords::ToUeLocation(K.Body[C].position);
        const FVector Vel=(Body-SimCoords::ToUeLocation(Before.Body[C].position))*(SimFrameHz/2.);
        const double Speed=Vel.Size()*.01;
        const FQuat Rot=SimCoords::ToUeRotation(K.Body[C].orientation);
        const FVector Right=Rot.GetAxisY();
        const float Brake=float(K.Pedals[C].brake),Throttle=float(K.Pedals[C].throttle);
        double Yaw=0.;
        if(Speed>5.) Yaw=FMath::RadiansToDegrees(FMath::Acos(FMath::Clamp(FVector::DotProduct(Vel.GetSafeNormal2D(),Rot.GetAxisX().GetSafeNormal2D()),-1.,1.)));
        for(int32 W=0;W<4;++W)
        {
            const uint16 Code=K.WheelAudio[C][W];
            const int32 Surface=Code&7;
            if(!Surface) continue; // in the air, or hardly loaded
            const float Load=((Code>>3)&63)/63.f*5200.f,Slip=(Code>>9)*.45f/127.f;
            const FVector Hub=SimCoords::ToUeLocation(K.Wheel[C*4+W].position);
            const double Radius=TyreRadiusCm(RaceLineup::ClassOf(C,Class),W);
            FVector Foot=Hub-FVector(0,0,Radius)+Right*((W&1) ? 10. : -10.);
            EKind Kind=KindCount;
            float Level=0.f;
            if(Surface==3 || Surface==4)
            {
                if(!bDust || Speed<6.) continue;
                // The simulation's strips and the drawn ones differ by a wheel's width in places: follow the picture.
                double Ground=Foot.Z;
                const int32 Seen=bVenue ? Grid.At(Hub,Radius,Ground) : -1;
                if(Seen>=0 && Seen!=2 && Seen!=6) continue;
                Kind=Seen==2 || (!bVenue && Surface==4) ? Gravel : Grass;
                Foot.Z=Ground;
                Level=FMath::Clamp(float(Speed-5.)/20.f,.12f,1.f)*FMath::Clamp(Load/2600.f+Slip*.8f,.35f,1.f);
            }
            else if(!bWetRace)
            {
                if(bLock)
                {
                    Level=FBrakeLockSmoke::Strength(float(Speed),Brake,Load,K.BrakeSlip[C][W]/255.f);
                    if(Level>0.f) { Kind=Lock; Level=FMath::Clamp(FMath::Pow(Level,.55f)*1.05f,0.f,1.f); }
                }
                if(Kind==KindCount && W>=2)
                {
                    if(bDust && Speed>14. && Yaw>10. && Slip>=.20f)
                    { Kind=Slide; Level=FMath::Clamp(float(Yaw-10.)/14.f+.30f,.30f,1.f); }
                    else if(bSpin && Speed>1.5 && Throttle>.30f && Brake<.05f && !K.BrakeSlip[C][W] && Slip>=(Speed<18. ? .15f : .19f))
                    { Kind=Spin; Level=FMath::Clamp((Slip-.12f)/.26f,.20f,1.f)*FMath::Clamp(Load/3000.f,.4f,1.f); }
                }
            }
            if(Kind==KindCount) continue;
            auto& E=Out.AddDefaulted_GetRef();
            E.Point=FVector3f(Foot); E.Velocity=FVector3f(Vel); E.Level=Level;
            E.Car=uint8(C); E.Wheel=uint8(W); E.Kind=Kind;
        }
        // The recording keeps a contact when it is harder than any before it.
        const FSimGrime &A=K.Grime[C],&B=Rec.Get(F-1).Grime[C];
        if(!bWetRace && bDust && A.Scuff>0 && (A.Scuff!=B.Scuff || A.ContactX!=B.ContactX || A.ContactY!=B.ContactY))
            for(int32 J=0;J<6;++J)
            {
                auto& E=Out.AddDefaulted_GetRef();
                E.Point=FVector3f(Body+Rot.RotateVector(FVector(A.ContactX+(J-2.5)*16.,A.ContactY,A.ContactZ)));
                E.Velocity=FVector3f(Vel); E.Level=.35f+.65f*A.Scuff/255.f;
                E.Car=uint8(C); E.Wheel=uint8(J); E.Kind=Knock;
            }
    }
}

const TArray<FCourseSmoke::FEvent>& FCourseSmoke::Cached(const FSimRecording& Rec,int64 F)
{
    const int32 Slot=int32(F%Keep);
    if(RingFrame[Slot]!=F) { Events(Rec,F,Ring[Slot]); RingFrame[Slot]=F; }
    return Ring[Slot];
}

float FCourseSmoke::Spread(int64 F,double Age,float& Shown)
{
    static constexpr double Until[]={.30,.95};
    return Thin(F,Age,Until,Shown);
}

float FCourseSmoke::Thin(int64 F,double Age,TConstArrayView<double> Until,float& Shown)
{
    // 60 puffs a second at the tyre, then every other one as they grow into each other. The ones to go fade
    // first while the ones that stay take over their share.
    int32 Step=1;
    Shown=1.f;
    for(int32 K=0;K<Until.Num();++K)
    {
        const bool bStays=F%(Step*2)==0;
        if(Age<Until[K])
        {
            const float Gone=FMath::SmoothStep(float(Until[K]*.55),float(Until[K]),float(Age));
            if(!bStays) Shown=1.f-Gone;
            return Step*(1.f+Gone);
        }
        if(!bStays) { Shown=0.f; return Step; }
        Step*=2;
    }
    return Step;
}

// Rain: a column behind each rear tyre, a small one at the front, and the mist the car leaves in the air.
// Rebuilt from the recorded wheels for the ten cars nearest the camera.
void FCourseSmoke::Water(const FSimRecording& Rec,int64 Frame,const FVector& Eye,TArray<FPuff>& Out) const
{
    constexpr int32 MaxCars=10,MaxSpray=512,MaxWake=256;
    constexpr int32 WakeStep=9; // frames between mist sheets: large and overlapping, so their number is what costs
    constexpr double Reach=20000.;
    const FSimFrame& Now=Rec.Get(Frame);
    struct FNear { int32 Car; double D; };
    TArray<FNear,TInlineAllocator<SimMaxCars>> Cars;
    for(int32 C=0;C<int32(Now.CarCount) && C<SimMaxCars;++C)
    {
        const double D=FVector::Dist(SimCoords::ToUeLocation(Now.Body[C].position),Eye);
        if(D<Reach) Cars.Add({C,D});
    }
    Algo::Sort(Cars,[](const FNear& A,const FNear& B){ return A.D<B.D || (A.D==B.D && A.Car<B.Car); });
    // The tenth car fades as the eleventh comes as near, so nothing pops.
    const double Edge=Cars.Num()>MaxCars ? FMath::Min(Reach,Cars[MaxCars].D) : Reach;
    if(Cars.Num()>MaxCars) Cars.SetNum(MaxCars);
    int32 NumSpray=0,NumWake=0;
    for(const FNear& Near:Cars)
    {
        const int32 C=Near.Car;
        const ECourseCar Kind=RaceLineup::ClassOf(C,Class);
        // Height of the column at speed (cm) and its strength: open wide tyres and the upwash of a Formula car
        // throw the most; treaded tyres under full arches the least.
        const double Tall=Kind==ECourseCar::Formula ? 215. : Kind==ECourseCar::Road ? 85. : 165.;
        const float Strong=Kind==ECourseCar::Formula ? 1.1f : Kind==ECourseCar::Road ? .62f : 1.f;
        const float Fade=float(1.-FMath::SmoothStep(Edge*.80,Edge,Near.D));
        if(Fade<=.01f) continue;
        for(int64 F=Frame;F>=2 && Frame-F<int64(2.4*SimFrameHz);--F)
        {
            const double Age=double(Frame-F)/SimFrameHz;
            const bool bWake=F%WakeStep==0 && Age>.10;
            if(Age>.62 && !bWake) continue;
            const FSimFrame& K=Rec.Get(F);
            if(!K.bWheelAudio || K.Status[C].run_state!=SIM_RUN_RUNNING) continue;
            const double Speed=FMath::Abs(K.Status[C].speed_mps);
            if(Speed<9.) continue;
            const FVector Body=SimCoords::ToUeLocation(K.Body[C].position);
            const FVector Vel=(Body-SimCoords::ToUeLocation(Rec.Get(F-2).Body[C].position))*(SimFrameHz/2.);
            const FVector Along=Vel.GetSafeNormal2D(),Side=FVector::CrossProduct(FVector::UpVector,Along);
            const double Power=FMath::Pow(FMath::Clamp((Speed-9.)/50.,0.,1.),1.25);
            int32 OnRoad=0;
            for(int32 W=0;W<4;++W)
            {
                const uint16 Code=K.WheelAudio[C][W];
                const int32 Surface=Code&7;
                if(Surface!=1 && Surface!=2 && Surface!=5) continue;
                ++OnRoad;
                const bool bRear=W>=2;
                if(Age>=(bRear ? .62 : .20) || NumSpray>=MaxSpray) continue;
                static constexpr double Behind[]={.09,.26},Ahead[]={.0,.10};
                float Shown=1.f;
                const float Share=Thin(F,Age,bRear ? MakeArrayView(Behind) : MakeArrayView(Ahead),Shown);
                if(Shown<=.01f) continue;
                const uint32 Key=Mix(uint32(F)*0x9e3779b1u+uint32(C*4+W)*0x85ebca6bu+0x5a17u);
                const double Life=bRear ? .62 : .20,L=Age/Life,Load=FMath::Clamp(((Code>>3)&63)/40.,.35,1.);
                const double H=Tall*(bRear ? 1. : .38)*(.35+.65*Power)*(.30+.95*Unit(Key+1));
                const double R=(18.+(bRear ? .46 : .20)*Tall*(.4+.6*Power)*(1.-FMath::Exp(-Age/.16)))*(.75+.5*Unit(Key));
                constexpr double Drag=.16;
                FVector At=SimCoords::ToUeLocation(K.Wheel[C*4+W].position)-FVector(0,0,TyreRadiusCm(Kind,W))-Along*30.;
                At+=Vel*(.40*(.75+.5*Unit(Key+2))*Drag*(1.-FMath::Exp(-Age/Drag)));
                At+=Side*((Unit(Key+3)-.5)*(20.+R*.9)+((W&1) ? 1. : -1.)*(bRear ? 5. : 26.)*FMath::Min(1.,Age*8.));
                At+=Wind*(Age*.5);
                At.Z+=R*.35+H*(1.-FMath::Exp(-Age/.13));
                const double Far=FVector::Dist(At,Eye);
                float A=.27f*Strong*Fade*float(Power*Load*FMath::SmoothStep(-.02,.05,Age)*FMath::Pow(1.-L,1.35));
                A=(1.f-FMath::Pow(1.f-FMath::Min(A,.9f),1.f+.5f*(Share-1.f)))*Shown;
                // From close behind, the car itself must stay readable.
                A*=float(FMath::SmoothStep(R*.6,R*2.+80.,Far)*FMath::Lerp(.45,1.,FMath::SmoothStep(300.,1600.,Far)));
                if(A<.004f) continue;
                Out.Add({At,R,Far,A,float(Unit(Key+5)),float(L),Spray,1.,Along*(Speed*100./SimFrameHz*Share*.62*FMath::Min(1.,Age*12.))});
                ++NumSpray;
            }
            if(!bWake || !OnRoad || Speed<16. || NumWake>=MaxWake) continue;
            const uint32 Key=Mix(uint32(F)*0x9e3779b1u+uint32(C)*0xc2b2ae35u+0x771du);
            const double L=Age/2.4,Lift=FMath::Clamp((Speed-16.)/45.,0.,1.);
            const double R=(140.+220.*(1.-FMath::Exp(-L/.45)))*(.8+.4*Unit(Key))*(Kind==ECourseCar::Road ? .8 : 1.);
            FVector At=Body-Along*(200.+120.*Unit(Key+1))+Vel*(.12*(1.-FMath::Exp(-Age/.6)))+Side*((Unit(Key+2)-.5)*170.)+Wind*Age;
            At.Z=Body.Z-20.+Tall*(.30+.45*(1.-FMath::Exp(-Age/.7)))*(.75+.5*Unit(Key+3));
            const double Far=FVector::Dist(At,Eye);
            float A=.20f*Strong*Fade*float(Lift*(OnRoad/4.)*FMath::SmoothStep(.10,.45,Age)*FMath::Pow(1.-L,1.2)
                *FMath::SmoothStep(R*.7,R*2.2+100.,Far));
            A=1.f-FMath::Pow(1.f-A,WakeStep/6.f);
            if(A<.010f) continue;
            Out.Add({At,R,Far,A,float(Unit(Key+5)),float(FMath::Min(1.,.35+L)),Wake,.55,Along*(Speed*100./SimFrameHz*WakeStep*.5)});
            ++NumWake;
        }
    }
}

void FCourseSmoke::Update(const FSimRecording& Rec,int64 Frame,const FTrackGeometry& Track,const FVector& Eye)
{
    auto* M=Mesh.Get();
    if(!M || Frame<0 || Frame>=Rec.NumPublished() || (Frame==LastFrame && Eye.Equals(LastEye,.2))) return;
    if(Source!=&Track) { Source=&Track; if(bVenue) Grid.Build(Track); }
    LastFrame=Frame; LastEye=Eye;

    TArray<FPuff> Puffs;
    if(bWater) Water(Rec,Frame,Eye,Puffs);
    FCourseStreaks Bits;
    struct FBit { FVector Tail,Head; double Width,Far; FLinearColor Color; };
    TArray<FBit> Flying;
    const bool bStones=Stones.IsValid();
    constexpr double Longest=3.4;
    for(int64 F=Frame;F>=2;--F)
    {
        const double Age=double(Frame-F)/SimFrameHz;
        if(Age>=Longest) break;
        float Shown=1.f;
        const float Share=Spread(F,Age,Shown);
        if(Shown<=0.f && Age>1.2) continue;
        for(const FEvent& E:Cached(Rec,F))
        {
            const FVector P0(E.Point),V0(E.Velocity);
            if(FVector::DistSquared(P0,Eye)>ReachCm*ReachCm) continue;
            const uint32 Key=KeyOf(F,E);
            if(bStones && (E.Kind==Gravel || E.Kind==Grass) && Age<1.2)
            {
                const bool bGravel=E.Kind==Gravel;
                const int32 Count=bGravel ? 3 : (F%2==0 ? 1 : 0);
                for(int32 J=0;J<Count;++J)
                {
                    const uint32 S=Key+uint32(J+1)*7717u;
                    if(Unit(S)>.35+.65*E.Level) continue;
                    // Thrown up and back by the tread; seen from the car it falls behind.
                    const double Part=.12+.5*Unit(S+1),Up=(90.+430.*FMath::Square(Unit(S+2)))*(.5+.5*E.Level);
                    const FVector Side=FVector::CrossProduct(FVector::UpVector,V0.GetSafeNormal2D());
                    const FVector V=FVector(V0.X,V0.Y,0.)*Part+Side*((Unit(S+3)-.5)*420.)+FVector(0,0,Up);
                    if(Age>2.*Up/Gravity) continue;
                    const FVector At=P0+V*Age-FVector(0,0,.5*Gravity*Age*Age);
                    const FVector Now=V-FVector(0,0,Gravity*Age);
                    const double Size=bGravel ? 1.2+2.4*FMath::Square(Unit(S+4)) : 2.+4.5*Unit(S+4);
                    const FVector Run=Now.GetSafeNormal()*FMath::Max(Size,Now.Size()*.0035);
                    const float Tone=.55f+.6f*float(Unit(S+5));
                    const FLinearColor Color=bGravel ? FLinearColor(.40f*Tone,.34f*Tone,.27f*Tone)
                        : (S&3)==0 ? FLinearColor(.10f*Tone,.14f*Tone,.035f*Tone) : FLinearColor(.13f*Tone,.09f*Tone,.05f*Tone);
                    Flying.Add({At-Run*.5,At+Run*.5,Size,FVector::DistSquared(At,Eye),Color});
                }
            }
            if(bWetRace) continue; // wet ground does not dust
            const FPuffStyle& S=Style(E.Kind);
            if(Shown<=0.f || Age>=S.Life) continue;
            const double L=Age/S.Life,Grow=(1.-FMath::Exp(-L/.30))/(1.-FMath::Exp(-1./.30));
            const double Size=.75+.5*Unit(Key);
            const double R=(S.R0+(S.R1-S.R0)*Grow*(.55+.45*E.Level))*Size;
            const double Drag=.32;
            FVector At=P0+V0*(S.Carry*(.7+.6*Unit(Key+1))*Drag*(1.-FMath::Exp(-Age/Drag)));
            At+=Wind*(Age*FMath::SmoothStep(0.,1.2,Age));
            At+=FVector(Unit(Key+2)-.5,Unit(Key+3)-.5,0.)*(14.+R*.40);
            At.Z+=S.R0*.45+S.Rise*(.55+.45*E.Level)*(1.-FMath::Exp(-L/.32))*(.7+.6*Unit(Key+4));
            // The same smoke in fewer, larger puffs.
            const float Fresh=S.Alpha*E.Level*float(FMath::Pow(S.R0/FMath::Max(S.R0,R),.66))*(1.f-FMath::SmoothStep(.30f,1.f,float(L)));
            float A=(1.f-FMath::Pow(1.f-FMath::Min(Fresh,.9f),1.f+.55f*(Share-1.f)))*Shown;
            // Never a wall in front of the lens.
            const double Far=FVector::Dist(At,Eye);
            A*=float(FMath::SmoothStep(R*.6,R*2.2+60.,Far));
            if(A<.004f) continue;
            Puffs.Add({At,R,Far,A,float(Unit(Key+5)),float(L),E.Kind});
        }
    }
    if(Puffs.Num()>MaxPuffs)
    {
        // Too many: the cars nearest the camera keep theirs.
        Puffs.Sort([](const FPuff& A,const FPuff& B){ return A.Far<B.Far; });
        Puffs.SetNum(MaxPuffs);
    }
    Puffs.Sort([](const FPuff& A,const FPuff& B){ return A.Far>B.Far; });
    if(Puffs.IsEmpty()) { if(M->GetNumSections()) M->ClearAllMeshSections(); }
    else
    {
        TArray<FVector> V,N; TArray<FVector2D> UV,Info; TArray<FLinearColor> C; TArray<int32> I;
        const int32 Num=Puffs.Num();
        V.Reserve(Num*4); N.Reserve(Num*4); UV.Reserve(Num*4); Info.Reserve(Num*4); C.Reserve(Num*4); I.Reserve(Num*6);
        for(const FPuff& P:Puffs)
        {
            FVector Face=(Eye-P.At).GetSafeNormal();
            FVector Side=FVector::CrossProduct(FVector::UpVector,Face).GetSafeNormal();
            if(Side.IsNearlyZero()) Side=FVector::RightVector;
            const FVector Up=FVector::CrossProduct(Face,Side);
            // Water at speed is drawn out along the way the car went, so one puff reaches the next.
            const FVector X=Side*(P.R+FMath::Abs(P.Along|Side)),Y=Up*(P.R*P.Flat+FMath::Abs(P.Along|Up));
            const int32 B=V.Num();
            V.Append({P.At-X-Y,P.At+X-Y,P.At-X+Y,P.At+X+Y});
            N.Append({Face,Face,Face,Face});
            UV.Append({{0,0},{1,0},{0,1},{1,1}});
            const FVector2D D(P.Seed,P.Thin);
            Info.Append({D,D,D,D});
            FLinearColor Tint=Style(P.Kind).Albedo; Tint.A=P.A;
            C.Append({Tint,Tint,Tint,Tint});
            I.Append({B,B+2,B+1,B+1,B+2,B+3});
            ++Drawn[P.Kind];
        }
        M->CreateMeshSection_LinearColor(0,V,I,N,UV,Info,{},{},C,{},false);
    }
    PeakPuffs=FMath::Max(PeakPuffs,Puffs.Num());
    if(bStones)
    {
        Flying.Sort([](const FBit& A,const FBit& B){ return A.Far<B.Far; });
        if(Flying.Num()>MaxStones) Flying.SetNum(MaxStones);
        for(int32 K=Flying.Num()-1;K>=0;--K)
            Bits.Add(Eye,Flying[K].Tail,Flying[K].Head,Flying[K].Width,Flying[K].Color,Sunlight.GetLuminance()*.36f);
        Bits.Show(Stones.Get(),0);
        PeakStones=FMath::Max(PeakStones,Flying.Num());
    }
}

FString FCourseSmoke::Report() const
{
    return FString::Printf(TEXT("SIMAPP course_smoke bound=%d peak_puffs=%d peak_stones=%d lock=%lld slide=%lld spin=%lld gravel=%lld grass=%lld knock=%lld spray=%lld wake=%lld"),
        IsBound() ? 1 : 0,PeakPuffs,PeakStones,Drawn[Lock],Drawn[Slide],Drawn[Spin],Drawn[Gravel],Drawn[Grass],Drawn[Knock],Drawn[Spray],Drawn[Wake]);
}

#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FCourseSmokeEventTest,"RaceSpectator.Dust.CourseSmoke",
    EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FCourseSmokeEventTest::RunTest(const FString&)
{
    // One car along +X at 30 m/s; every wheel reports the same contact.
    const auto Tape=[](FSimRecording& Rec,uint16 Surface,double Slip,uint8 Locked,double Brake,double Throttle)
    {
        for(int32 F=0;F<8;++F)
        {
            FSimFrame* K=Rec.BeginAppend();
            FMemory::Memzero(*K);
            K->CarCount=1; K->bWheelAudio=true;
            K->Body[0].position[0]=30.*F/SimFrameHz; K->Body[0].orientation[3]=1.;
            K->Status[0].run_state=SIM_RUN_RUNNING; K->Status[0].speed_mps=30.;
            K->Pedals[0].brake=Brake; K->Pedals[0].throttle=Throttle;
            for(int32 W=0;W<4;++W)
            {
                K->Wheel[W].position[0]=K->Body[0].position[0]; K->Wheel[W].position[1]=.35;
                K->WheelAudio[0][W]=uint16(Surface|(45<<3)|(uint16(FMath::RoundToInt(Slip/.45*127.))<<9));
                K->BrakeSlip[0][W]=Locked;
            }
            Rec.Publish();
        }
    };
    const auto Count=[&](const FCourseSmoke& S,uint16 Surface,double Slip,uint8 Locked,double Brake,double Throttle,FCourseSmoke::EKind Kind)
    {
        FSimRecording Rec(64);
        Tape(Rec,Surface,Slip,Locked,Brake,Throttle);
        TArray<FCourseSmoke::FEvent> A,B;
        S.Events(Rec,6,A); S.Events(Rec,6,B);
        TestEqual(TEXT("Same frame, same events"),A.Num(),B.Num());
        int32 N=0;
        for(const auto& E:A) N+=E.Kind==Kind;
        return N;
    };
    FCourseSmoke Dry,Wet;
    Dry.Bind(nullptr,ECourseCar::GT3,false,false,FVector::ForwardVector);
    Wet.Bind(nullptr,ECourseCar::GT3,false,true,FVector::ForwardVector);
    TestEqual(TEXT("Clean braking makes no smoke"),Count(Dry,1,.06,12,.9,0.,FCourseSmoke::Lock),0);
    TestEqual(TEXT("Four locked wheels smoke"),Count(Dry,1,.45,250,.9,0.,FCourseSmoke::Lock),4);
    TestEqual(TEXT("Not in the rain"),Count(Wet,1,.45,250,.9,0.,FCourseSmoke::Lock),0);
    TestEqual(TEXT("Driven wheels spin"),Count(Dry,1,.40,0,0.,1.,FCourseSmoke::Spin),2);
    TestEqual(TEXT("No throttle, no wheelspin"),Count(Dry,1,.40,0,0.,0.,FCourseSmoke::Spin),0);
    TestEqual(TEXT("Turf"),Count(Dry,3,.05,0,0.,1.,FCourseSmoke::Grass),4);
    TestEqual(TEXT("Gravel"),Count(Dry,4,.05,0,0.,1.,FCourseSmoke::Gravel),4);
    TestEqual(TEXT("A wheel in the air raises nothing"),Count(Dry,0,.45,250,.9,1.,FCourseSmoke::Gravel),0);

    // A puff that survives to the sparse tail was never faded on the way, and one that goes is gone before it is skipped.
    for(int64 F=0;F<16;++F)
    {
        float Before=1.f;
        for(double Age=0.;Age<2.;Age+=1./60.)
        {
            float Now=1.f;
            FCourseSmoke::Spread(F,Age,Now);
            TestTrue(TEXT("Puffs only fade"),Now<=Before+1.e-4f && Before-Now<.45f);
            if(F%8==0) TestEqual(TEXT("Lasting puff keeps its strength"),Now,1.f);
            Before=Now;
        }
    }
    return true;
}
#endif
