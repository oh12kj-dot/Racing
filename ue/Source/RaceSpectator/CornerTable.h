#pragma once

#include "CoreMinimal.h"
#include "TrackMesh.h"

// Corner table of the track (docs/commentary-phase456.md 2.1). Pure function of the track's curvature; the same
// algorithm and constants as tools/ue_build/corner_table.py, which is the reference.
namespace RaceCorners
{
    enum class EKind : uint8 { Fast=0, Medium=1, Hairpin=2, Esses=3 };

    struct FCorner
    {
        int32 Id=0;       // 1-based, in order of the apex from the start line
        double S0=0., S1=0., Apex=0., TurnDeg=0., MinR=0.;
        int32 Dir=1;      // +1 left, -1 right
        EKind Kind=EKind::Medium;
    };

    constexpr double BoxM=40., Enter=1./250., Leave=.6/250., GapM=40., MinTurnDeg=25., HairpinDeg=150., EssesGapM=60.,
        FastR=100., ApproachM=150., ExitM=150.;
    constexpr int32 MaxCorners=10;

    inline TArray<FCorner> Build(const FTrackGeometry& Track)
    {
        TArray<FCorner> Out;
        const int32 N=Track.Stations.Num();
        if(N<64 || Track.Length<=0.) return Out;
        const double Ds=Track.Length/N;
        const int32 Half=FMath::Max(1,int32(FMath::RoundHalfToEven(BoxM/Ds/2.)));
        TArray<double> Smooth; Smooth.SetNumUninitialized(N);
        for(int32 I=0;I<N;++I)
        {
            double Acc=0.;
            for(int32 J=-Half;J<=Half;++J) Acc+=Track.Stations[((I+J)%N+N)%N].Curvature;
            Smooth[I]=Acc/(2*Half+1);
        }
        int32 Start=0;
        for(int32 I=1;I<N;++I) if(FMath::Abs(Smooth[I])<FMath::Abs(Smooth[Start])) Start=I;
        struct FSeg { int32 K0,K1,Sign; };
        TArray<FSeg> Segs; bool bCur=false; FSeg Cur{0,0,1};
        for(int32 K=0;K<N;++K)
        {
            const int32 I=(Start+K)%N; const double A=FMath::Abs(Smooth[I]);
            if(!bCur) { if(A>=Enter) { Cur={K,K,Smooth[I]>0. ? 1 : -1}; bCur=true; } }
            else
            {
                const bool bSame=(Smooth[I]>0.)==(Cur.Sign>0);
                if(A>=Leave && bSame) Cur.K1=K;
                else if(A>=Enter && !bSame) { Segs.Add(Cur); Cur={K,K,Smooth[I]>0. ? 1 : -1}; }
                else if(A<Leave) { Segs.Add(Cur); bCur=false; }
            }
        }
        if(bCur) Segs.Add(Cur);
        TArray<FSeg> Merged;
        for(const FSeg& Sg:Segs)
        {
            if(Merged.Num() && Merged.Last().Sign==Sg.Sign && (Sg.K0-Merged.Last().K1)*Ds<GapM) Merged.Last().K1=Sg.K1;
            else Merged.Add(Sg);
        }
        for(const FSeg& Sg:Merged)
        {
            double Sum=0.; int32 Apex=-1; double Best=-1.;
            for(int32 K=Sg.K0;K<=Sg.K1;++K)
            {
                const int32 I=(Start+K)%N; Sum+=Track.Stations[I].Curvature;
                if(FMath::Abs(Smooth[I])>Best) { Best=FMath::Abs(Smooth[I]); Apex=I; }
            }
            const double Deg=FMath::RadiansToDegrees(FMath::Abs(Sum*Ds));
            if(Deg<MinTurnDeg) continue;
            FCorner C;
            C.S0=Track.Stations[(Start+Sg.K0)%N].S; C.S1=Track.Stations[(Start+Sg.K1)%N].S; C.Apex=Track.Stations[Apex].S;
            C.Dir=Sg.Sign; C.TurnDeg=Deg; C.MinR=1./FMath::Max(1e-9,Best);
            Out.Add(C);
        }
        Out.Sort([](const FCorner& A,const FCorner& B){ return A.Apex<B.Apex; });
        if(Out.Num()>MaxCorners) Out.SetNum(MaxCorners);
        for(int32 I=0;I<Out.Num();++I)
        {
            Out[I].Id=I+1;
            Out[I].Kind=Out[I].TurnDeg>=HairpinDeg ? EKind::Hairpin : (Out[I].MinR>=FastR ? EKind::Fast : EKind::Medium);
        }
        for(int32 I=0;I<Out.Num();++I)
        {
            FCorner& A=Out[I]; FCorner& B=Out[(I+1)%Out.Num()];
            const double Gap=FMath::Fmod(B.S0-A.S1+Track.Length,Track.Length);
            if(A.Dir!=B.Dir && Gap<=EssesGapM && A.Kind!=EKind::Hairpin && B.Kind!=EKind::Hairpin) A.Kind=B.Kind=EKind::Esses;
        }
        return Out;
    }
}
