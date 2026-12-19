    // The forward tip and carrier are refitted across three wheel-based
    // views of the same ZTK. The light seat crosses the former rectangular
    // hood/fender partition, so both pressed ends must share these stations.
    struct FZrFrontRow { double X,Inner,Outer,InnerDz,OuterDz; };
    inline static constexpr FZrFrontRow ZrFrontLightRows[]={
        {146.0,.895,.895},{149.8,.837,.913},{155.5,.791,.930},
        {163.,.728,.936},{172.,.670,.929,-2.2,-3.4},{180.,.646,.852,-4.4,-5.2},
        {188.,.611,.784,-3.3,-1.8},{196.,.576,.739,-1.4,-2.2},
        {204.,.543,.662,.6,-6.1},{211.,.511,.590,2.,-4.6},
        {217.,.491,.546,.7,-2.9},{221.,.477,.511,-1.3,-2.6},
        {224.5,.466,.466,-2.9,-2.9}};
    struct FZrRearLamp { double X,InnerU,OuterU,InnerZ,OuterZ; };
    // Fixed longitudinal stations: registered near-front and high-3/4
    // aperture contours. The low view was withheld from the section fit.
    // Corrections are centimeters vertically and fractions of half-width
    // laterally. Keep the independently measured leading tip untouched.
    inline static constexpr FZrRearLamp ZrRearLampRows[]={
        {135.,0.,0.,0.,0.},{139.,0.,0.,-.6,-.6},
        {146.,.001,.001,-5.25,-5.25},{150.,.027,-.008,-5.6,-4.85},
        {155.5,.064,-.020,-5.05,-5.55},{159.,.081,-.022,-4.68,-6.36},
        {163.,.076,-.027,-5.20,-7.25},{167.,.059,-.031,-5.30,-7.60},
        {172.,.028,-.034,-4.70,-7.07},{176.,.015,-.014,-2.79,-5.76},
        {180.,.004,.014,-.62,-2.92},{184.,0.,0.,0.,-.27},{187.,0.,0.,0.,0.}};
    static FVector2D ZrLampBounds(double Q)
    {
        const BodyBuck::TStation<FZrFrontRow> Row(ZrFrontLightRows,UE_ARRAY_COUNT(ZrFrontLightRows),Q);
        const FVector2D B(Row.Read(&FZrFrontRow::Inner),Row.Read(&FZrFrontRow::Outer));
        if(ZrQaPreviousFront()||Q<=135.||Q>=187.)return B;
        const BodyBuck::TStation<FZrRearLamp> N(ZrRearLampRows,UE_ARRAY_COUNT(ZrRearLampRows),Q);
        return {B.X+N.Read(&FZrRearLamp::InnerU),B.Y+N.Read(&FZrRearLamp::OuterU)};
    }
    static double ZrRearLampClosure(double Q,double U) {
        if(Q<=135.||Q>=187.)return 0.;
        const BodyBuck::TStation<FZrRearLamp> N(ZrRearLampRows,UE_ARRAY_COUNT(ZrRearLampRows),Q);
        const auto B=ZrLampBounds(Q);
        const double A=FMath::Abs(U),T=Sat((A-B.X)/FMath::Max(.001,B.Y-B.X));
        const double Li=FMath::Min(.165,FMath::Max(.045,B.X-.666));
        const double Lo=FMath::Min(.135,1.-B.Y);
        const double W=Ease((A-B.X+Li)/Li)*Ease((B.Y+Lo-A)/Lo);
        // Clamp to the physical wheel-arch flange; do not lower the tire envelope.
        return FMath::Lerp(N.Read(&FZrRearLamp::InnerZ),N.Read(&FZrRearLamp::OuterZ),T)*W;
    }
    // The swept bumper changes a developed deck coordinate's physical X.
    // Therefore the lens cut itself must be relocated on that same press.
    // Height offset is sampled at the two *physical* optical edges. Fade smoothly
    // into neighbouring paint; never emboss a second lamp into the brow.
    static double ZrCarrierCorrection(double Q,double U)
    {
        const double Rear=ZrQaPreviousFront()?0.:ZrRearLampClosure(Q,U);
        if(Q<=163. || Q>=231.7) return Rear;
        const BodyBuck::TStation<FZrFrontRow> P(ZrFrontLightRows,UE_ARRAY_COUNT(ZrFrontLightRows),Q);
        const double A=FMath::Abs(U), I=P.Read(&FZrFrontRow::Inner), O=P.Read(&FZrFrontRow::Outer);
        const double T=Sat((A-I)/FMath::Max(.001,O-I));
        const double Edge=Ease((A-I+.14)/.14)*Ease((O+.14-A)/.14);
        return Rear+FMath::Lerp(P.Read(&FZrFrontRow::InnerDz),P.Read(&FZrFrontRow::OuterDz),T)
             *Edge*(1.-Ease((Q-224.5)/7.2));
    }
    void ZrR5FrontDeck()
    {
        constexpr double SlotEnd=173.; // preserve existing central extractor cut
        constexpr FColor ZrSeal(27,33,39,219),ZrBucket(25,30,39,211),ZrLampIce(189,220,239,109);
        TArray<double> Knots{135.,SlotEnd,Nose};
        for(const auto& L:ZrFrontLightRows) Knots.AddUnique(L.X);
        Knots.Sort();
        const double A0=ZrFrontLightRows[0].X,A1=ZrFrontLightRows[UE_ARRAY_COUNT(ZrFrontLightRows)-1].X;
        for(double S:{-1.,1.})
        {
            const auto At=[&](double Q,double Across,double D){
                const auto Width=ZrLampBounds(Q);
                return Skin(Q,S*FMath::Lerp(Width.X,Width.Y,Across),1.)-Z*D;
            };
            // The forward clear shell is not the optical reflector. The larger
            // chromed return sits next to a dark outboard projector pocket.
            // Roof/sky glints will move with viewpoint; do not tint the cover white.
            const auto Recess=[&](double Q,double U){
                return 2.64+2.88*Bell((Q-167.4)/13.6)*Bell((U-.657)/.28);
            };
            const auto WidthAt=[&](double Q){return ZrLampBounds(Q).Y-ZrLampBounds(Q).X;};
            for(int32 I=1;I<Knots.Num();++I)
            {
                const double A=Knots[I-1],B=Knots[I],Centre=(A+B)*.5;
                const bool Open=Centre>A0&&Centre<A1;
                const double Lower=Centre<SlotEnd?.60:0.;
                const int32 Count=FMath::Max(2,1+FMath::CeilToInt((B-A)/1.12));
                auto Form=[&](bool Outer){
                    Surface(M,EPressFace::Deck,Count,17,[&](int32 J,int32 K){
                        const double Q=FMath::Lerp(A,B,J/double(Count-1));
                        const double T=(S>0?K:16-K)/16.;
                        const auto Xo=ZrLampBounds(Q);
                        const double L=Open&&Outer?Xo.Y:Lower;
                        const double H=Open&&!Outer?Xo.X:1.;
                        return FVector(Q,S*FMath::Lerp(L,H,T),1.);
                    },Paint);
                };
                Form(false);
                if(!Open) continue;
                Form(true);
                const auto QAt=[&](int32 J){return FMath::Lerp(A,B,J/double(Count-1));};
                // One continuous swept dark return, actual open recess,
                // and polycarbonate attached slightly below the painted lip.
                for(bool Outer:{false,true})
                    M.Patch(Count,5,[&](int32 J,int32 K){
                        const double Q=QAt(Outer==(S<0.)?Count-1-J:J);
                        const double T=K*.25, End=Ease(WidthAt(Q)/.060);
                        const double U=Outer?1.-T*.095:T*.095;
                        return At(Q,U,(.17*T+(Recess(Q,U)-.17)*Sq(T))*End);
                    },ZrSeal);
                // Patch normals are dAcross cross dStation. Traverse X
                // backwards so both exposed optical faces resolve upwards.
                M.Patch(Count,11,[&](int32 J,int32 K){
                    const double Q=QAt(Count-1-J), U=(S>0.?K:10-K)*.1;
                    const double V0=FMath::Lerp(.095,.905,U);
                    return At(Q,V0,Recess(Q,V0)*Ease(WidthAt(Q)/.060));
                },ZrBucket);
                Optics.Polycarbonate.Patch(Count,12,[&](int32 J,int32 K){
                    const double Q=QAt(Count-1-J), U=(S>0.?K:11-K)/11.;
                    return At(Q,FMath::Lerp(.027,.973,U),(.22+.17*Sq(2.*U-1.))*Ease(WidthAt(Q)/.060));
                },Ice);
            }
            // On the three photographs, at Q~181..196 the inboard
            // 40--50% is reflective while the outer triangular recess remains
            // dark. The reflector widens towards the pointed tip. This is
            // reflective, not emissive, and retains both projector apertures.
            const auto Edge=[](double Q){
                return .395+.392*Ease((Q-176.)/33.)-.105*Ease((Q-214.)/8.);
            };
            constexpr int Long=57,Wide=9;
            for(int Facet=0;Facet<3;++Facet)
                Optics.Reflectors.Patch(Long,Wide,[&](int J,int K){
                    const double Q=FMath::Lerp(151.9,222.54,(Long-1.-J)/(Long-1.));
                    const double T=(S>0.?K:Wide-1-K)/double(Wide-1);
                    const double L[]={.0,.30,.64},H[]={.255,.601,1.0};
                    const double W=FMath::Lerp(L[Facet],H[Facet],T);
                    const double U=FMath::Lerp(.088,Edge(Q),W);
                    // Three distinct concave metallised facets catch different
                    // incident light, separated by real narrow dark channels.
                    const double Floor=.88+.50*(1.-Sq(2.*T-1.))+.25*W+
                        .20*Ease((177.-Q)/18.);
                    return At(Q,U,Floor);
                },Steel);
            // The outboard flank has a tall return and a short bright sweep, not
            // a second light spanning the whole opening. Keep its rim unlit.
            Optics.Reflectors.Patch(35,5,[&](int J,int K){
                const double Q=FMath::Lerp(151.4,193.4,(34.-J)/34.);
                const double T=(S>0.?K:4-K)*.25;
                const double Mid=.862+.014*Ease((Q-161.)/19.);
                const double U=Mid+.056*(T-.5)*(.42+.58*Ease((190.-Q)/11.));
                return At(Q,U,.72+.46*T);
            },Steel);
            // Projectors throw down the road: the old +.82 Z axes aimed up
            // through the bonnet. Seat each below the local crown in its enlarged
            // black cassette, with angular visor and dark space between the two.
            Optics.Projector(M,At(163.4,.665,2.72),FVector(1.,.030*S,-.014),1.77);
            Optics.Projector(M,At(172.8,.656,2.55),FVector(1.,.026*S,-.013),1.51);
        }
    }

    void ZrFormedFrontDeck()
    {
        if(ZrQaPreviousFront()){ZrR5FrontDeck();return;}
        constexpr double SlotEnd=173.; // preserve existing central extractor cut
        constexpr FColor ZrSeal(27,33,39,219),ZrBucket(25,30,39,211),ZrLampIce(189,220,239,109);
        TArray<double> Knots{135.,SlotEnd,Nose};
        for(const auto& L:ZrFrontLightRows) Knots.AddUnique(L.X);
        Knots.Sort();
        const double A0=ZrFrontLightRows[0].X,A1=ZrFrontLightRows[UE_ARRAY_COUNT(ZrFrontLightRows)-1].X;
        for(double S:{-1.,1.})
        {
            const auto At=[&](double Q,double Across,double D){
                const auto Width=ZrLampBounds(Q);
                return Skin(Q,S*FMath::Lerp(Width.X,Width.Y,Across),1.)-Z*D;
            };
            // The forward clear shell is not the optical reflector. The larger
            // chromed return sits next to a dark outboard projector pocket.
            // Roof/sky glints will move with viewpoint; do not tint the cover white.
            const auto Recess=[&](double Q,double U){
                return 2.64+2.88*Bell((Q-167.4)/13.6)*Bell((U-.657)/.28);
            };
            const auto WidthAt=[&](double Q){return ZrLampBounds(Q).Y-ZrLampBounds(Q).X;};
            for(int32 I=1;I<Knots.Num();++I)
            {
                const double A=Knots[I-1],B=Knots[I],Centre=(A+B)*.5;
                const bool Open=Centre>A0&&Centre<A1;
                const double Lower=Centre<SlotEnd?.60:0.;
                const int32 Count=FMath::Max(2,1+FMath::CeilToInt((B-A)/1.12));
                auto Form=[&](bool Outer){
                    Surface(M,EPressFace::Deck,Count,17,[&](int32 J,int32 K){
                        const double Q=FMath::Lerp(A,B,J/double(Count-1));
                        const double T=(S>0?K:16-K)/16.;
                        const auto Xo=ZrLampBounds(Q);
                        const double L=Open&&Outer?Xo.Y:Lower;
                        const double H=Open&&!Outer?Xo.X:1.;
                        return FVector(Q,S*FMath::Lerp(L,H,T),1.);
                    },Paint);
                };
                Form(false);
                if(!Open) continue;
                Form(true);
                const auto QAt=[&](int32 J){return FMath::Lerp(A,B,J/double(Count-1));};
                // One continuous swept dark return, actual open recess,
                // and polycarbonate attached slightly below the painted lip.
                for(bool Outer:{false,true})
                    M.Patch(Count,5,[&](int32 J,int32 K){
                        const double Q=QAt(Outer==(S<0.)?Count-1-J:J);
                        const double T=K*.25, End=Ease(WidthAt(Q)/.060);
                        const double U=Outer?1.-T*.095:T*.095;
                        return At(Q,U,(.17*T+(Recess(Q,U)-.17)*Sq(T))*End);
                    },ZrSeal);
                // Patch normals are dAcross cross dStation. Traverse X
                // backwards so both exposed optical faces resolve upwards.
                M.Patch(Count,11,[&](int32 J,int32 K){
                    const double Q=QAt(Count-1-J), U=(S>0.?K:10-K)*.1;
                    const double V0=FMath::Lerp(.095,.905,U);
                    return At(Q,V0,Recess(Q,V0)*Ease(WidthAt(Q)/.060));
                },ZrBucket);
                Optics.Polycarbonate.Patch(Count,12,[&](int32 J,int32 K){
                    const double Q=QAt(Count-1-J), U=(S>0.?K:11-K)/11.;
                    return At(Q,FMath::Lerp(.027,.973,U),(.22+.17*Sq(2.*U-1.))*Ease(WidthAt(Q)/.060));
                },Ice);
            }
            // On the three photographs, at Q~181..196 the inboard
            // 40--50% is reflective while the outer triangular recess remains
            // dark. The reflector widens towards the pointed tip. This is
            // reflective, not emissive, and retains both projector apertures.
            const auto Edge=[](double Q){
                return .395+.392*Ease((Q-176.)/33.)-.105*Ease((Q-214.)/8.);
            };
            // One continuous stamped reflector rather than three identical
            // chrome stripes. Two short diagonal press flutes dissolve across
            // the broad blade; they are not a set of parallel luminous tubes.
            constexpr int Long=61,Wide=23;
            Optics.Reflectors.Patch(Long,Wide,[&](int J,int K){
                const double Q=FMath::Lerp(154.6,222.54,(Long-1.-J)/(Long-1.));
                const double W=(S>0.?K:Wide-1-K)/double(Wide-1);
                const double Rear=Ease((Q-154.6)/18.);
                const double In=.082+.09*(1.-Rear);
                const double Out=FMath::Lerp(.248,Edge(Q),Rear);
                const double U=FMath::Lerp(In,Out,W);
                const double Flute=.19*Bell((Q-(178.+13.*W))/2.4)
                                  +.14*Bell((Q-(200.+7.*W))/1.9);
                const double Floor=.81+.44*(1.-Sq(2.*W-1.))+.29*W+Flute;
                return At(Q,U,Floor);
            },Steel);
            // Small, non-emissive bronze side-marker insert at the outboard
            // rear; remains surrounded by the original dark housing.
            M.Patch(16,5,[&](int J,int K){
                const double Q=FMath::Lerp(149.8,164.,(15.-J)/15.);
                const double T=(S>0.?K:4-K)*.25;
                const double Width=.086*Ease((Q-149.8)/4.)*Ease((164.-Q)/3.2);
                const double U=.83+(T-.5)*Width;
                return At(Q,U,1.05+.14*Sq(T*2.-1.));
            },FColor(106,56,25,174));
            // The outboard flank has a tall return and a short bright sweep, not
            // a second light spanning the whole opening. Keep its rim unlit.
            Optics.Reflectors.Patch(35,5,[&](int J,int K){
                const double Q=FMath::Lerp(151.4,193.4,(34.-J)/34.);
                const double T=(S>0.?K:4-K)*.25;
                const double Mid=.862+.014*Ease((Q-161.)/19.);
                const double U=Mid+.056*(T-.5)*(.42+.58*Ease((190.-Q)/11.));
                return At(Q,U,.72+.46*T);
            },Steel);
            // Projectors throw down the road: the old +.82 Z axes aimed up
            // through the bonnet. Seat each below the local crown in its enlarged
            // black cassette, with angular visor and dark space between the two.
            Optics.Projector(M,At(163.4,.665,2.72),FVector(1.,.030*S,-.014),1.77);
            Optics.Projector(M,At(172.8,.656,2.55),FVector(1.,.026*S,-.013),1.51);
        }
    }
