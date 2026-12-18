#pragma once
namespace EuroRoad
{
    // The DB11 AMR's waterfall is a single moulded shoulder above the
    // tunnel. Component controls are inside this surface, not placed on a
    // dash slab underneath it. Coordinates follow the cabin datum in cm.
    struct FDbWaterStation
    {
        double X, Dist, Height, Half;
    };
    inline constexpr FDbWaterStation DbWaterRows[]={
        {0.,-18.,61.1,11.8},{.11,-7.8,62.6,12.1},
        {.23,3.55,65.3,12.8},{.36,13.5,69.0,14.15},
        {.48,22.1,74.2,15.10},{.59,28.45,78.52,16.05},
        {.69,32.05,82.75,16.50},{.77,34.36,86.41,16.55},
        {.855,36.1,90.60,15.92},{.94,37.4,95.16,13.02},
        {.98,38.49,96.75,11.02},{1.,39.52,97.21,8.9}};
    inline constexpr FLandmark DbWaterLeftVent[]={
        {.595,.224,.401},{.609,.151,.427},{.637,.133,.455},
        {.687,.135,.460},{.715,.170,.446},{.722,.210,.415}};
    inline constexpr FLandmark DbWaterRightVent[]={
        {.595,.599,.776},{.609,.573,.849},{.637,.545,.867},
        {.687,.540,.865},{.715,.554,.830},{.722,.585,.790}};
    inline constexpr FLandmark DbWaterScreen[]={
        {.749,.268,.732},{.759,.221,.779},{.779,.218,.782},
        {.845,.211,.789},{.906,.179,.821},{.947,.127,.873},
        {.960,.128,.872},{.970,.168,.832}};
    inline constexpr FLandmark DbWaterControls[]={
        {.205,.353,.647},{.231,.282,.718},{.293,.220,.780},
        {.365,.170,.830},{.430,.136,.864},{.463,.130,.870},
        {.484,.176,.824}};

    inline FVector DbWaterPoint(double T,double U0,double Depth=0.)
    {
        const BodyBuck::TStation<FDbWaterStation> Fit(DbWaterRows,UE_ARRAY_COUNT(DbWaterRows),T);
        const double U=2.*U0-1., A=FMath::Abs(U);
        const double Roll=Ease((A-.59)/.41);
        const double Half=Fit.Read(&FDbWaterStation::Half);
        return FVector(Fit.Read(&FDbWaterStation::Dist)
                +2.18*Roll-.40*(1.-A*A)*Ease(T/.21)+Depth,
            U*Half,Fit.Read(&FDbWaterStation::Height)-1.14*Roll);
    }
    inline void DbWaterfall(FMesh& M)
    {
        constexpr FColor Milled(100,102,106,148), DbCarbon(38,40,44,215),
            SoftWing(56,57,61,201), Recess(19,21,25,210), GlassBlack(16,20,25,150);
        const auto Wall=[](double T,double U,double Depth){return DbWaterPoint(T,U,Depth);};
        const auto A=Opening(DbWaterLeftVent),B=Opening(DbWaterRightVent);
        const auto ScreenCut=Opening(DbWaterScreen),ControlCut=Opening(DbWaterControls);
        // Reverse the ascending station order to face the cabin, while
        // keeping original physical transverse cuts and returns.
        const auto CutSurface=[&](FOpening L,FOpening R,double Low,double High,bool Two,FColor C) {
            const auto Face=[&](double T,double V){return Wall(T,V,0.);};
            WithCuts(M,Low,High,L,R,true,Face,C,89,true,Two);
        };
        CutSurface(ControlCut,ControlCut,0.,.496,false,DbCarbon);
        CutSurface(A,B,.496,.738,true,DbCarbon);
        CutSurface(ScreenCut,ScreenCut,.738,1.,false,DbCarbon);
        // Back and glare-free cover are recessed, with their own curved
        // returns instead of glass decal or labels on a painted panel.
        for(const auto Aperture:{A,B})
        {
            Lip(M,Aperture,Wall,1.00,Milled,true);
            Well(M,Aperture,Wall,1.28,Recess,true);
            for(int32 J=0;J<4;++J)
                for(int32 I=0;I<20;++I)
                {
                    const auto Rib=[&](int32 K){
                        return Sample(Aperture,Wall,.273+.147*J,.088+.824*K/20.,.69);
                    };
                    M.Line(Rib(I),Rib(I+1),-X,.23,SoftWing);
                }
            const auto Hub=Sample(Aperture,Wall,.51,.515,.570);
            M.Rod(Hub,Hub-X*.37,.53,Milled,14);
        }
        Lip(M,ScreenCut,Wall,.81,Recess,true);
        Well(M,ScreenCut,Wall,.88,GlassBlack,true);
        Lip(M,ControlCut,Wall,.48,Milled,true);
        Well(M,ControlCut,Wall,.53,GlassBlack,true);

        for(double Side:{-1.,1.})
        {
            // A rolled, stitched side folds into the knee bolster. It
            // spans from the same mesh boundary, not an ornamental overlay.
            const auto Trim=[&](double T,double V) {
                const double U=Side<0.?0.:1.;
                const auto P=Wall(T,U,0.);
                const double Join=Ease(T/.16)*Ease((1.-T)/.11);
                return P+FVector((5.7+5.35*Bell((T-.69)/.30))*V,Side*1.43*Join*FMath::Sin(PI*V*.79),
                    -(4.12+5.4*Bell((T-.46)/.31))*V);
            };
            for(int I=0;I<3;++I)
            {
                constexpr double Bound[]={0.,.108,.197,1.};
                Strip(M,0.,1.,51,I==1?5:9,Side>0.,[&](double T,double V){
                    return Trim(T,FMath::Lerp(Bound[I],Bound[I+1],V));
                },I==1?Milled:SoftWing);
            }
            Strip(M,0.,1.,43,13,Side<0.,[&](double T,double V){
                const auto P=Trim(T,1.);
                const double Shoe=Ease((T-.13)/.19)*(1.-Ease((T-.74)/.22));
                // Return to the padded tunnel/footwell forward wall. The
                // side is narrower below than at the control-face edge.
                return P+FVector((3.43+6.5*Shoe)*V,-Side*(1.78+2.95*Shoe)*V,
                    -(FMath::Lerp(4.7,1.2,Ease((T-.63)/.37))+25.*Shoe)*V);
            },Hide);
        }
        // Behind the upper arch, blend back into the existing scuttle.
        // Keeping an opaque cap here prevents a daylight slot in oblique
        // cameras; none of it climbs above the existing instrument hood.
        M.Patch(7,35,[&](int J,int K){
            const double T=J/6., U=(34-K)/34.;
            const auto P=Wall(1.,U,0.);
            return P+FVector(9.1*T,0.,-9.63*T+.39*FMath::Sin(PI*T));
        },SoftWing);
        // Physical five-position upper key row follows the hull normal.
        for(int32 I=-2;I<=2;++I)
        {
            const double U=.5+I*.161,T=.548;
            const auto P=Wall(T,U,0.);
            const FVector Normal(-.712,0.,.702);
            const double R=I?1.27:1.53;
            M.Rod(P+Normal*.11,P+Normal*.62,R,Milled,20);
            M.Rod(P+Normal*.63,P+Normal*.80,R*.736,I?Recess:OffRed,18);
        }
        const auto Touch=[&](double T,double U){return Sample(ControlCut,Wall,T,U,.23);};
        for(double V:{.39,.64})
            for(int J=0;J<13;++J)
                M.Line(Touch(V,.11+.78*J/13.),Touch(V,.11+.78*(J+1)/13.),-X,.435,Milled);
    }
}
