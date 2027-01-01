// Where a sound is heard: walls, the pit building, fences, the ground under a wheel and the speakers of the venue.
#include "RaceAudio.h"
#include "RaceAudioTone.h"
#include "RaceFiles.h"
#include "TrackMesh.h"

#include "Misc/FileHelper.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "Dom/JsonObject.h"

using namespace RaceTone;

FIntPoint FRaceAudio::Cell(const FVector& P)
{
    return {FMath::FloorToInt32(P.X/CellCm),FMath::FloorToInt32(P.Y/CellCm)};
}

void FRaceAudio::SetupAcoustics(const FTrackGeometry& Track,const FString& Assets)
{
    AcousticWalls.Reset(); AcousticBays.Reset(); LocalWalls.Reset(); bHaveWallQuery=false;
    for(const auto& Strip:Track.VenueWalls)
    for(int32 I=1;I<Strip.Points.Num();++I)
    {
        const auto& L=Strip.Points[I-1];
        const auto& R=Strip.Points[I];
        const FVector A=FVector(L.Bottom.X,L.Bottom.Z,L.Bottom.Y)*100.;
        const FVector B=FVector(R.Bottom.X,R.Bottom.Z,R.Bottom.Y)*100.;
        if(FVector::DistSquared2D(A,B)>1.)
            AcousticWalls.Add({A,B,L.Top.Y*100.,R.Top.Y*100.});
    }
    FString PitText;
    if(!FFileHelper::LoadFileToString(PitText,*RaceFiles::TrackFile(TEXT("pit")))) return;
    TSharedPtr<FJsonObject> Pit;
    if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(PitText),Pit) || !Pit.IsValid()) return;
    double First=0.,Spacing=0.,Count=0.,Box=0.,Half=0.;
    if(!Pit->TryGetNumberField(TEXT("box_first_s"),First) || !Pit->TryGetNumberField(TEXT("box_spacing_m"),Spacing)
        || !Pit->TryGetNumberField(TEXT("box_count"),Count) || !Pit->TryGetNumberField(TEXT("box_t"),Box)
        || !Pit->TryGetNumberField(TEXT("bay_half_width"),Half)
        || !FMath::IsFinite(First) || !FMath::IsFinite(Box) || !FMath::IsFinite(Half)
        || !FMath::IsFinite(Count) || Count<1. || Count>48. || !FMath::IsFinite(Spacing) || Spacing<9. || Spacing>35.) return;
    double Front=FMath::Max(Box+Half+5.,28.), AuthoredFront=0.;
    if(Pit->TryGetNumberField(TEXT("garage_front_t"),AuthoredFront) && FMath::IsFinite(AuthoredFront) && AuthoredFront>=Box+Half)
        Front=AuthoredFront;
    for(int32 I=0;I<int32(Count);++I)
    {
        const double S=First+Spacing*I;
        const FVector Base=Track.ToUe(S,Front);
        AcousticBays.Add({Base,(Track.ToUe(S+.8,Front)-Track.ToUe(S-.8,Front)).GetSafeNormal2D(),
            (Track.ToUe(S,Front+1.)-Base).GetSafeNormal2D(),float(Spacing*49.2)});
    }
}

void FRaceAudio::RefreshAcousticWalls(const FVector& Ear)
{
    if(bHaveWallQuery && FVector::DistSquared2D(Ear,WallQueryAt)<FMath::Square(240.)) return;
    bHaveWallQuery=true; WallQueryAt=Ear; LocalWalls.Reset();
    constexpr double Limit=3900.;
    for(int32 I=0;I<AcousticWalls.Num();++I)
    {
        const auto& W=AcousticWalls[I];
        if(Ear.X<FMath::Min(W.A.X,W.B.X)-Limit || Ear.X>FMath::Max(W.A.X,W.B.X)+Limit
            || Ear.Y<FMath::Min(W.A.Y,W.B.Y)-Limit || Ear.Y>FMath::Max(W.A.Y,W.B.Y)+Limit) continue;
        LocalWalls.Add(I);
    }
}

float FRaceAudio::PitRoomWeight(const FVector& Ear) const
{
    float Weight=0.f;
    for(const auto& Bay:AcousticBays)
    {
        const FVector D=Ear-Bay.Front;
        if(FMath::Abs(D.X)>2800. || FMath::Abs(D.Y)>2800. || D.Z<-95. || D.Z>530.) continue;
        const float X=float(FMath::Abs(FVector::DotProduct(D,Bay.Along)));
        const float Y=float(FVector::DotProduct(D,Bay.Lateral));
        // Porch blending: outside on the apron reflections are already audible,
        // then strongest under the actual canopy, not over its roof.
        const float Near=1.f-Ease(Bay.HalfWidth,Bay.HalfWidth+330.f,X);
        const float Depth=Ease(-1320.f,-75.f,Y)*(1.f-Ease(1070.f,1450.f,Y));
        const float Height=1.f-Ease(322.f,505.f,float(D.Z));
        Weight=FMath::Max(Weight,Near*Depth*Height);
    }
    return Weight;
}

float FRaceAudio::BarrierWeight(const FVector& Ear,const FVector& Source) const
{
    // Steel mesh alone barely shadows audio. A concrete lower face on the
    // source/receiver line matters substantially more than the catch fence.
    if(FVector::DistSquared2D(Ear,Source)>FMath::Square(17600.)) return 0.f;
    const auto Cross=[](const FVector& A,const FVector& B){return A.X*B.Y-A.Y*B.X;};
    const FVector Ray=Source-Ear;
    float Weight=0.f;
    for(int32 Index:LocalWalls)
    {
        const auto& W=AcousticWalls[Index];
        const FVector Segment=W.B-W.A, D=W.A-Ear;
        const double Den=Cross(Ray,Segment);
        if(FMath::Abs(Den)<1.e-6) continue;
        const double U=Cross(D,Segment)/Den, V=Cross(D,Ray)/Den;
        if(U<=0. || U>=1. || V<0. || V>1.) continue;
        const double H=Ear.Z+Ray.Z*U, Top=FMath::Lerp(W.TopA,W.TopB,V);
        const double Bottom=FMath::Lerp(W.A.Z,W.B.Z,V);
        if(H<Bottom-60. || H>Top+138.) continue;
        const float Above=float(H-Top);
        Weight=FMath::Max(Weight,Above<0.f ? .92f : .16f*(1.f-Ease(6.f,138.f,Above)));
    }
    return Weight;
}

uint8 FRaceAudio::Ground(const FVector& Hub,double Radius,const FTrackGeometry& Track,double S) const
{
    if(const auto* Indices=Cells.Find(Cell(Hub)))
    {
        uint8 Answer=0;
        for(int32 I:*Indices)
        {
            const auto& P=Patches[I];
            // Try both indexed triangles. These points come from exactly the venue data
            // used for drawing the kerbs, paved runoff and gravel, never from brake input.
            for(const FIntVector& Ix : {FIntVector(0,1,2),FIntVector(1,3,2)})
            {
                const FVector A=P.P[Ix.X], B=P.P[Ix.Y], C=P.P[Ix.Z];
                const auto Side=[](const FVector& L,const FVector& M,const FVector& N)
                { return (M.X-L.X)*(N.Y-L.Y)-(M.Y-L.Y)*(N.X-L.X); };
                const double Area=Side(A,B,C);
                if(FMath::Abs(Area)<.01) continue;
                const double U=Side(B,C,Hub)/Area, V=Side(C,A,Hub)/Area, W=1.-U-V;
                if(FMath::Min3(U,V,W)<-.012) continue;
                const double Gap=Hub.Z-(A.Z*U+B.Z*V+C.Z*W);
                if(Gap<Radius-19. || Gap>Radius+9.) continue;
                if(!Answer || P.Kind==1) Answer=P.Kind;
            }
        }
        if(Answer) return Answer;
    }
    const auto St=Track.At(S);
    const FVector M=FVector(St.Pos.X,St.Pos.Z,St.Pos.Y)*100.;
    const FVector L=FVector(St.Lateral.X,St.Lateral.Z,St.Lateral.Y);
    const FVector N=FVector(St.Normal.X,St.Normal.Z,St.Normal.Y);
    const double T=FVector::DotProduct(Hub-M,L)*.01, Gap=FVector::DotProduct(Hub-M,N);
    const double Edge=T>=0 ? T-St.WidthLeft : -T-St.WidthRight;
    if(Edge>=0. && Edge<1.2 && Gap>Radius-14. && Gap<Radius+7.)
        for(double A : {-24.,-12.,0.,12.,24.})
            if(FMath::Abs(Track.At(S+A).Curvature)>1./300.) return 1;
    return 0;
}

void FRaceAudio::SetWetness(float Value)
{
    const float Setting=FMath::IsFinite(Value)?Sat(Value):0.f;
    if(Setting<=0.f && Wetness>0.f)
    {
        RainGlass=RainTargetGlass=RainTick=0.f;
        RainCountdown=0;
        for(auto& V:Voice) V.WetRoad=V.WetRoadEnvelope=0.f;
    }
    Wetness=Setting;
}

void FRaceAudio::ClearVenueSpeakers()
{
    PALine.Reset(); PALine.SetNumZeroed(PALineSize);
    PACombs.Reset(); PACombs.SetNumZeroed(PACombSize*PACombCount);
    FMemory::Memzero(PACombLow);
    PALineAt=PATail=0; PAOpen=0.f;
}

void FRaceAudio::AimVenueSpeakers(const FVector& Eye,const FVector& Right)
{
    // Loudspeakers stand along the grandstands and the spectator banks. The nearest one sets the time and the level;
    // the next three, at least 60 m apart so that they are heard as separate places, follow by their extra distance.
    struct FNear { FVector P; float D; };
    TArray<FNear,TInlineAllocator<64>> All;
    if(Geometry)
    {
        for(const FVector& S:Stands) All.Add({S,float(FVector::Dist(S,Eye)*.01)});
        for(const FVector& S:BankCrowd) All.Add({S,float(FVector::Dist(S,Eye)*.01)});
        All.Sort([](const FNear& A,const FNear& B){ return A.D<B.D; });
    }
    TArray<FNear,TInlineAllocator<PASpeakerCount>> Use;
    for(const FNear& N:All)
    {
        if(Use.Num()==(bVenuePAEcho ? PASpeakerCount : 1)) break;
        if(!Use.ContainsByPredicate([&N](const FNear& U){ return FVector::DistSquared(U.P,N.P)<FMath::Square(6000.); })) Use.Add(N);
    }
    for(int32 K=0;K<PASpeakerCount;++K)
    {
        FPASpeaker& S=PASpeakers[K];
        S.WantGain=K==0 && Use.IsEmpty() ? 1.f : 0.f;
        if(!Use.IsValidIndex(K)) continue;
        const float First=FMath::Max(Use[0].D,40.f), Far=FMath::Max(Use[K].D,40.f);
        S.WantDelay=FMath::Clamp(FMath::RoundToInt((Use[K].D-Use[0].D)/343.f*Rate),0,int32(.60f*Rate));
        S.WantGain=K==0 ? 1.f : .62f*FMath::Pow(First/Far,.6f);
        // Even the near one is never hard to one side: its sound also comes back from the ground and the stands.
        const float Pan=.7f*float(FVector::DotProduct((Use[K].P-Eye).GetSafeNormal(),Right));
        S.WantX=FMath::Sqrt(.5f*(1.f-Pan)); S.WantY=FMath::Sqrt(.5f*(1.f+Pan));
    }
}
