#pragma once
namespace EuroRoad
{
    inline constexpr double DbQuarterTop=.809, DbQuarterBottom=.946;
    struct FDbQuarterEdge { double X,Q; };
    inline constexpr FDbQuarterEdge DbQuarterTail[]={
        {.809,-70.82},{.824,-81.},{.835,-88.27},{.8535,-101.2},
        {.881,-108.3},{.8945,-109.4},{.906,-103.6},{.916,-94.8},
        {.926,-86.58},{.938,-75.6},{.946,-64.08}};
    inline double DbPillarAt(double U)
    {
        const double T=Sat((U-DbQuarterTop)/(DbQuarterBottom-DbQuarterTop));
        return FMath::Lerp(-70.82,-64.08,T)-.46*FMath::Sin(PI*T);
    }
    inline double DbQuarterAft(double U)
    {
        const BodyBuck::TStation<FDbQuarterEdge> At(DbQuarterTail,UE_ARRAY_COUNT(DbQuarterTail),U);
        return FMath::Min(DbPillarAt(U),At.Read(&FDbQuarterEdge::Q));
    }
    inline double DbPillarFore(double U)
    {
        const double T=Sat((U-DbQuarterTop)/(DbQuarterBottom-DbQuarterTop));
        return DbPillarAt(U)+FMath::Lerp(4.19,4.76,T);
    }
    inline void DbSideGlass(FMesh& M,FMesh& Glass,const FSkin& S,double Side,double BackHeader,double FrontHeader,FColor Paint)
    {
        constexpr FColor CarbonSail(42,45,50,184), Pillar(34,37,40,177);
        const auto Span=[&](FMesh& Layer,double Lo,double Hi,int32 Rows,int32 Cols,auto Q0,auto Q1,FColor C){
            Layer.Patch(Rows,Cols,[&](int32 J,int32 K) {
                const double V=FMath::Lerp(Lo,Hi,K/double(Cols-1));
                const double T=(Side>0.?Rows-1-J:J)/double(Rows-1);
                return S.Roof(FMath::Lerp(Q0(V),Q1(V),T),Side*V);
            },C);
        };
        const auto Fixed=[](double Q){return [Q](double){return Q;};};
        const auto Rear=Fixed(S.RearEdge);
        const auto Front=Fixed(FrontHeader);
        const auto UpperDoor=[&](double U){
            return FMath::Pow(Sat((U-.746)/(DbQuarterTop-.746)),.72);
        };
        const auto TopBack=[&](double U){return FMath::Lerp(FrontHeader,DbPillarAt(DbQuarterTop),UpperDoor(U));};
        const auto TopFront=[&](double U){return FMath::Lerp(FrontHeader,DbPillarFore(DbQuarterTop),UpperDoor(U));};
        // Each side is a disjoint partition of the same roof surface.
        // Upper painted/trim region reaches down to the sloping chrome
        // edge; no tinted sheet hides paint or the full-height pillar.
        Span(M,.723,.746,35,5,Fixed(BackHeader),Front,Matrix);
        Span(M,.746,DbQuarterTop,45,11,Rear,TopBack,CarbonSail);
        Span(M,.746,DbQuarterTop,5,11,TopBack,TopFront,CarbonSail);
        Span(Glass,.746,DbQuarterTop,39,11,TopFront,Front,GlassTone);
        // Angled B-post and the real tapering quarter pane. Roof/paint/
        // seal/glass sample the same Q(U) on each exposed seam.
        Span(M,DbQuarterTop,DbQuarterBottom,45,33,Rear,DbQuarterAft,CarbonSail);
        Span(Glass,DbQuarterTop,DbQuarterBottom,37,33,DbQuarterAft,DbPillarAt,GlassTone);
        Span(M,DbQuarterTop,DbQuarterBottom,5,33,DbPillarAt,DbPillarFore,Pillar);
        Span(Glass,DbQuarterTop,DbQuarterBottom,39,33,DbPillarFore,Front,GlassTone);
        Span(M,DbQuarterBottom,.965,45,7,Rear,DbPillarAt,CarbonSail);
        Span(M,DbQuarterBottom,.965,5,7,DbPillarAt,DbPillarFore,CarbonSail);
        Span(Glass,DbQuarterBottom,.965,39,7,DbPillarFore,Front,GlassTone);
        Span(M,.965,1.,45,10,Rear,DbPillarAt,Paint);
        Span(M,.965,1.,5,10,DbPillarAt,DbPillarFore,Paint);
        Span(M,.965,1.,39,10,DbPillarFore,Front,Paint);
    }
}
