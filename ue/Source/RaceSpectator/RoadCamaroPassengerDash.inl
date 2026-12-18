    // 2024 ZL1 1LE passenger inner fascia, measured with the same VIN.
    // The sweep is both a changed dash surface and a real side outlet cut
    // into that surface, rather than decorative carbon over a flat block.
    static constexpr double CamPassengerStart=.145;
    struct FCamPassengerSection { double X,Upper,Lower; };
    inline static constexpr FCamPassengerSection CamSpear[]={
        {CamPassengerStart,.299,.299},{.205,.149,.561},{.287,.092,.703},
        {.415,.084,.709},{.608,.077,.677},{.755,.064,.638},
        {.852,.061,.611},{.931,.070,.575},{.970,.106,.505},
        {.990,.196,.417},{1.,.319,.319}};
    template<class T>
    void CamaroPassengerDash(T DashAt)
    {
        constexpr FColor UpperSkin(48,51,56,190), CamComposite(36,38,42,215),
            CamRoll(49,51,57,189), CamAlloy(119,123,131,151),
            CamDark(19,22,26,222);
        constexpr double A=.755,B=.970,U0=.856,V0=.482,W=.0755,H=.373;
        const auto Border=[](double U){
            const BodyBuck::TStation<FCamPassengerSection> S(CamSpear,UE_ARRAY_COUNT(CamSpear),U);
            return FVector2D(S.Read(&FCamPassengerSection::Upper),S.Read(&FCamPassengerSection::Lower));
        };
        const auto Face=[&](double U,double V){
            const auto P=DashAt(0.,U);
            const double Carry=Ease((U-CamPassengerStart)/.20);
            const double Lip=Carry*(1.-.58*Ease((U-.934)/.066));
            const double Window=FMath::Sin(PI*V);
            // The middle is dished forward, then its lower padded edge
            // rolls aft. The top row coincides with the old dash skin.
            const double Cup=Lip*(3.48*Bell((V-.323)/.248)-
                1.57*Bell((V-.666)/.164))*Window;
            const double Climb=1.78*Lip*Ease((U-.361)/.477)*Window;
            return P+FVector(4.*V+2.*Sq(V)+Cup,0.,-23.*V+Climb);
        };
        const auto Panel=[&](double U,double V,double D=0.){
            const auto Ed=Border(U);
            return Face(U,FMath::Lerp(Ed.X,Ed.Y,V))+X*D;
        };
        const auto Span=[&](double L,double R,int32 Rows,int32 Cols,const auto& Frame,FColor C) {
            M.Patch(Rows,Cols,[&](int32 J,int32 K){
                return Frame(FMath::Lerp(L,R,K/double(Cols-1)),J/double(Rows-1));
            },C);
        };
        for(int32 I=1;I<UE_ARRAY_COUNT(CamSpear);++I)
        {
            const double L=CamSpear[I-1].X,R=CamSpear[I].X;
            constexpr int Cols=14;
            Span(L,R,9,Cols,[&](double U,double V){return Face(U,Border(U).X*V);},UpperSkin);
            Span(L,R,6,Cols,[&](double U,double V){
                return Face(U,FMath::Lerp(Border(U).Y,Border(U).Y+.048*(1.-Border(U).Y),V));
            },CamRoll);
            Span(L,R,13,Cols,[&](double U,double V){
                const double End=Border(U).Y+.048*(1.-Border(U).Y);
                return Face(U,FMath::Lerp(End,1.,V));
            },Hide);
            if(R<=A || L>=B)
                Span(L,R,15,Cols,[&](double U,double V){return Panel(U,V);},CamComposite);
        }
        // Perimeter rays pass through all four tile corners, placing bevel
        // and landing exactly on the face. No mesh bridges the vent mount.
        constexpr int32 NA=80;
        const double Ang[4]={FMath::Atan2(1.-V0,B-U0),FMath::Atan2(1.-V0,A-U0),
            FMath::Atan2(-V0,A-U0)+2.*PI,FMath::Atan2(-V0,B-U0)+2.*PI};
        const auto Dir=[&](int32 K){
            const int32 I=K/20;
            const double T=FMath::Lerp(Ang[I],I<3?Ang[I+1]:Ang[0]+2.*PI,(K%20)/20.);
            return FVector2D(FMath::Cos(T),FMath::Sin(T));
        };
        const auto Rim=[&](int32 K,double Radius){
            const auto D=Dir(K);
            const double T=Radius/FMath::Sqrt(Sq(D.X/W)+Sq(D.Y/H));
            return FVector2D(U0+D.X*T,V0+D.Y*T);
        };
        const auto Outer=[&](int32 K){
            const auto D=Dir(K);
            const double E=FMath::Min(FMath::Abs(D.X)<1e-7?1e7:((D.X>0.?B:A)-U0)/D.X,
                FMath::Abs(D.Y)<1e-7?1e7:((D.Y>0.?1.:0.)-V0)/D.Y);
            return FVector2D(U0+D.X*E,V0+D.Y*E);
        };
        M.Patch(16,NA,[&](int32 J,int32 K){
            const auto P=FMath::Lerp(Outer(K),Rim(K,1.),J/15.);
            return Panel(P.X,P.Y);
        },CamComposite,true);
        for(int32 Band=0;Band<3;++Band)
        {
            constexpr double Rad[]={1.,.967,.867,.766},Depth[]={0.,-.28,.37,2.55};
            M.Patch(5,NA,[&](int32 J,int32 K){
                const double T=J/4.;
                const auto P=Rim(K,FMath::Lerp(Rad[Band],Rad[Band+1],T));
                return Panel(P.X,P.Y,FMath::Lerp(Depth[Band],Depth[Band+1],T));
            },Band==0?CamRoll:Band==1?CamAlloy:CamDark,true);
        }
        M.Patch(9,NA,[&](int32 J,int32 K){
            const auto P=Rim(K,.766*(1.-J/8.));
            return Panel(P.X,P.Y,2.55);
        },CamDark,true);
        for(int32 I=-2;I<=2;++I)
        {
            for(int32 K=0;K<15;++K)
            {
                const double Tv=I*.126;
                const auto P=[&](int32 J){
                    return Panel(U0+W*(.683*FMath::Lerp(-1.,1.,J/15.)*
                        FMath::Sqrt(1.-Sq(Tv/.766))),V0+H*Tv,1.62);
                };
                M.Line(P(K),P(K+1),-X,.27,CamRoll);
            }
        }
        const auto Adjust=Panel(U0,V0,1.43);
        M.Rod(Adjust,Adjust-X*.44,.565,CamAlloy,14);
    }
