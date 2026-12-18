#pragma once
namespace EuroRoad
{
    // Closed-door OEM axial silhouette: its black carbon sill lifts just
    // behind the front wheel before dropping before the rear wheel. Retain
    // a dark molded channel between the two, not solid color under a hole.
    struct FSillSection { double X,V,Draw; };
    inline constexpr FSillSection McSill[]={
        {-96.,0.,0.},{-92.,.037,.21},{-86.,.104,.76},{-76.,.186,1.84},
        {-66.,.252,2.76},{-44.,.305,3.60},{-29.,.298,3.68},
        {-6.,.287,3.26},{27.,.279,3.20},{47.,.275,3.35},
        {62.,.271,2.74},{72.,.130,1.01},{82.,.025,.20},{87.,0.,0.}};
    inline constexpr double SillBack=McSill[0].X;
    inline constexpr double SillFront=McSill[UE_ARRAY_COUNT(McSill)-1].X;
    inline FSillSection Sill(double Q)
    {
        const BodyBuck::TStation<FSillSection> S(McSill,UE_ARRAY_COUNT(McSill),Q);
        return {Q,S.Read(&FSillSection::V),S.Read(&FSillSection::Draw)};
    }
    inline double McChannelDraw(double Q,double V)
    {
        const auto R=Sill(Q);
        if(R.V<=.001)return 0.;
        const double T=Sat(V/R.V);
        // Draw the side inward above the lower return; taper both shell
        // seam normals to the same skin. Depth is an original visual fit,
        // not an assertion about the hidden OEM duct throat.
        return R.Draw*Ease(T/.18)*Ease((1.-T)/.17)*(1.-.22*Sq((T-.4)/.6));
    }
    template<class F> inline void McFlank(FMesh& M,const FSkin& S,double Side,F Wall,FColor Paint)
    {
        // The high-curvature main flank is a lower-gloss exposed
        // composite, not the brighter toroidal carbon edge moulding.
        constexpr FColor FlankWeave(24,26,30,194);
        const auto RearThroat=Opening(McIntake), Upper=Opening(McQuarterDuct);
        TArray<double> Breaks{S.Rear,S.Front};
        for(const auto& Sta:McSill) Breaks.AddUnique(Sta.X);
        for(const auto Op:{RearThroat,Upper})
            for(int32 I=0;I<Op.Count;++I) Breaks.AddUnique(Op.Rows[I].X);
        Breaks.Sort();
        for(int32 I=1;I<Breaks.Num();++I)
        {
            const double L=Breaks[I-1],R=Breaks[I],Q=(L+R)*.5;
            const bool CarbonHere=Q>SillBack&&Q<SillFront;
            const bool LowHere=Q>McIntake[0].X&&Q<McIntake[UE_ARRAY_COUNT(McIntake)-1].X;
            const bool TopHere=Q>McQuarterDuct[0].X&&Q<McQuarterDuct[UE_ARRAY_COUNT(McQuarterDuct)-1].X;
            const int32 Rows=FMath::Max(2,1+FMath::CeilToInt(163.*(R-L)/(S.Front-S.Rear)));
            const auto Band=[&](bool Coat,int32 Id) {
                Strip(M,L,R,Rows,Coat?16:10,Side<0.,[&](double X0,double T){
                    const double Top=CarbonHere?Sill(X0).V:0.;
                    const auto Hole=Coat?CutAt(Upper,X0,Top,1.):CutAt(RearThroat,X0,0.,Top);
                    const bool Active=Coat?TopHere:LowHere;
                    const double Bottom=Coat?Top:0.,End=Coat?1.:Top;
                    return Wall(X0,Id?FMath::Lerp(Hole.High,End,T):FMath::Lerp(Bottom,Active?Hole.Low:End,T),0.);
                },Coat?Paint:FlankWeave);
            };
            Band(true,0);
            if(TopHere)Band(true,1);
            if(CarbonHere)Band(false,0);
            if(LowHere)Band(false,1);
        }
        Lip(M,RearThroat,Wall,5.2,Matrix,Side<0.);
        Well(M,RearThroat,Wall,8.05,Under,Side<0.);
        Lip(M,Upper,Wall,4.55,Matrix,Side<0.);
        Well(M,Upper,Wall,8.2,Under,Side<0.);
        const auto At=[&](double U,double V,double D){return Sample(Upper,Wall,U,V,D);};
        // Quarter mouth has a narrow divider with fine backing above it
        // and coarse honeycomb below, visible in the factory close-up.
        for(int32 J=0;J<29;++J)
        {
            const double A=FMath::Lerp(.027,.966,J/29.),B=FMath::Lerp(.027,.966,(J+1)/29.);
            M.Line(At(A,.643,2.3),At(B,.643,2.3),Y*Side,.38,Matrix);
            M.Line(At(A,.889,3.4),At(B,.889,3.4),Y*Side,.18,Matrix);
        }
        for(int32 R=0;R<3;++R) for(int32 J=0;J<11;++J)
        {
            const double U=(J+.55+.5*(R&1))/11.,V=.17+.151*R;
            if(U<.10 || U>.92)continue;
            const auto Vertex=[&](int32 K){
                const double A=PI*K/3.;
                return At(U+.048*FMath::Cos(A),V+.102*FMath::Sin(A),4.27);
            };
            for(int32 K=0;K<6;++K) M.Line(Vertex(K),Vertex(K+1),Y*Side,.11,Matrix);
        }
        // Continuous underbody lip is thin and rises into the front wheel
        // extractor. It shares the outer skin, with no plate over painted
        // geometry or second translucent mask.
        for(int32 I=0;I<54;++I)
        {
            const auto P=[&](int32 J){
                const double X0=FMath::Lerp(SillBack+2.,SillFront-3.,J/54.);
                return Wall(X0,FMath::Min(.032,.48*Sill(X0).V),-.015);
            };
            M.Line(P(I),P(I+1),Y*Side,.28,Carbon);
        }
    }
}
