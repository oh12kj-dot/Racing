    // Same-width raised surround, centre outlet cassette and outer vents
    // are formed out of the existing ZR1 bumper, not decals or overlays.
    struct FZrLowerLine { double X,Bottom,Top; };
    inline static constexpr FZrLowerLine ZrExhaustOpening[]={
        {0.,.037,.267},{.181,.037,.267},{.269,.042,.263},
        {.302,.061,.241},{.341,.119,.177},{.346,.147,.147}};
    inline static constexpr FZrLowerLine ZrWideVent[]={
        {.354,.144,.144},{.380,.109,.227},{.412,.086,.249},
        {.556,.080,.249},{.680,.094,.245},{.808,.140,.250},
        {.904,.168,.267},{.932,.193,.234},{.937,.203,.203}};
    inline static constexpr FZrLowerLine ZrCornerVent[]={
        {.944,.222,.222},{.950,.168,.374},{.967,.181,.378},
        {.985,.244,.379},{.992,.319,.375},{.995,.371,.371}};

    double ZrLowerPaintSeam(double AbsU) const
    {
        // Axial photo break: almost level on each side; centre rises by
        // ~3.7cm beneath the fitted registration pocket.
        return .402+.053*(1.-Ease((AbsU-.398)/.171))
            -.013*Ease((AbsU-.89)/.11);
    }
    FVector ZrLowerPoint(double U,double V) const
    {
        FVector P=Skin(-Tail,U,V);
        const double A=FMath::Abs(U);
        const double Tile=Ease((.455-V)/.041)*Ease((1.-A)/.025);
        const double Brow=Bell((V-(.294+.027*Ease((.77-A)/.24)))/.038)*
            (1.-Ease((A-.585)/.164));
        const double Recess=Bell((V-.182)/.109)*Ease((A-.275)/.142)*
            (1.-Ease((A-.86)/.137));
        const double SideChannel=Bell((V-.256)/.14)*Bell((A-.944)/.080);
        P.X+=Tile*(-3.21*Brow+4.41*Recess+2.24*SideChannel);
        return P;
    }
    void Zr1Diffuser()
    {
        constexpr FColor Bevel(58,60,63,168), ScreenMesh(43,45,49,192);
        for(double S:{-1.,1.})
        {
            const auto P=[&](double A,double V,double Inset=0.){
                return ZrLowerPoint(S*A,V)+X*Inset;
            };
            const auto Strip=[&](double A,double B,int R,int C,const auto& Shape,FColor Colour)
            {
                if(B<=A)return;
                M.Patch(R,C,[&](int J,int K){
                    const double V=J/double(R-1);
                    const double U=(S<0.?K:C-1-K)/double(C-1);
                    return Shape(FMath::Lerp(A,B,U),V);
                },Colour);
            };
            // Side/upper joints are exact because the new relief vanishes
            // at full width and at V=.455, where the painted shell resumes.
            Strip(0.,1.,8,76,[&](double U,double T){
                return P(U,FMath::Lerp(ZrLowerPaintSeam(U),.455,T));
            },Paint);
            struct Span { double Low,High; };
            const auto Make=[&](const auto& Row,int32 N,double U)->Span{
                const BodyBuck::TStation<FZrLowerLine> Fit(Row,N,U);
                return {Fit.Read(&FZrLowerLine::Bottom),Fit.Read(&FZrLowerLine::Top)};
            };
            const auto Place=[&](const auto& Row,bool Centre,bool Mesh)
            {
                constexpr int R=9,C=18;
                const int Num=UE_ARRAY_COUNT(Row);
                const auto Bounds=[&](double U){return Make(Row,Num,U);};
                const auto At=[&](double U,double T,double Depth){
                    const auto E=Bounds(U);
                    return P(U,FMath::Lerp(E.Low,E.High,T),Depth);
                };
                // Exact break stations align lips, the surrounding skin
                // and the recessed floor. No surface spans the opening.
                for(int I=1;I<Num;++I)
                {
                    const double A=Row[I-1].X,B=Row[I].X;
                    Strip(A,B,R,C,[&](double U,double T){
                        return P(U,Bounds(U).Low*T);
                    },Carbon);
                    Strip(A,B,R,C,[&](double U,double T){
                        return P(U,FMath::Lerp(Bounds(U).High,ZrLowerPaintSeam(U),T));
                    },Carbon);
                    const double D=Centre?7.95:Mesh?5.8:7.1;
                    const auto Inset=[&](Span E){
                        return FMath::Min(Centre?.023:Mesh?.018:.016,(E.High-E.Low)*.20);
                    };
                    for(int Slope:{-1,1}) for(int K=0;K<2;++K)
                    {
                        auto Ring=[&](double U,double T){
                            const auto E=Bounds(U);
                            const double Pad=Inset(E);
                            const double Edge=Slope<0?E.Low:E.High;
                            return P(U,Edge-Slope*Pad*(K+T)*.5,
                                K==0?2.3*T:FMath::Lerp(2.3,D,T));
                        };
                        if(Slope<0) Strip(A,B,4,C,Ring,K==0?Bevel:Carbon);
                        else Strip(A,B,4,C,[&](double U,double T){return Ring(U,1.-T);},
                            K==0?Bevel:Carbon);
                    }
                    Strip(A,B,5,C,[&](double U,double T){
                        const auto E=Bounds(U);
                        return P(U,FMath::Lerp(E.Low+Inset(E),E.High-Inset(E),T),D);
                    },Inlet);
                }
                // Fine mesh sits entirely within the true air path. Use a
                // thin pair of diagonal ribs per cell, then an opaque
                // recessed baffle. The longitudinal envelope is not guessed
                // from the projected opening edge.
                if(Mesh)
                {
                    const double A=Row[0].X+.016,B=Row[Num-1].X-.012;
                    for(int Ix=0;Ix<32;++Ix) for(int Iy=0;Iy<5;++Iy)
                    {
                        const double U=FMath::Lerp(A,B,(Ix+.5)/32.),H=.21+Iy*.139;
                        const auto D=[&](double Du,double Dv){return At(U+Du,H+Dv,4.15);};
                        M.Line(D(-.0054,0.),D(.0008,.074),-X,.13,ScreenMesh);
                        M.Line(D(.0008,.074),D(.0054,0.),-X,.13,ScreenMesh);
                        M.Line(D(.0054,0.),D(.0008,-.074),-X,.13,ScreenMesh);
                    }
                }
            };
            Place(ZrExhaustOpening,true,false);
            Place(ZrWideVent,false,true);
            Place(ZrCornerVent,false,false);
            for(const FVector2D Gap:{FVector2D(.346,.354),FVector2D(.937,.944),FVector2D(.995,1.)})
            {
                Strip(Gap.X,Gap.Y,13,6,[&](double U,double T){
                    return P(U,T*ZrLowerPaintSeam(U));
                },Carbon);
            }
            // Sweep the lower fairing towards the flat floor. This is an
            // opaque underside; ground cannot show in the mouths.
            M.Patch(14,59,[&](int J,int K){
                const double U=(S>0.?K:58-K)/58.,T=J/13.;
                auto A=P(U,0.);
                return A+FVector(T*FMath::Lerp(51.,34.,Sq(U)),-S*U*2.1*T,
                    -FMath::Lerp(3.8,1.3,U)*FMath::Sin(T*PI*.5));
            },Carbon);
        }
    }
