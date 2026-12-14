#pragma once
// Included in RoadArt. Invented interchange-free coachworks use centimetres
// about the axle midpoint. Only construction primitives are shared.
enum class HeroRoadModel { R8, Gtr };

struct FHeroFitment
{
    double Axle, FrontTrack, RearTrack, FrontRadius, RearRadius, FrontHalf, RearHalf;
};
inline FHeroFitment HeroFitment(HeroRoadModel Model)
{
    // R8: 20-inch package. GT-R: regular Premium, not wider T-spec.
    return Model==HeroRoadModel::R8 ? FHeroFitment{132.5,164.5,160.5,32.75,34.55,12.25,15.25}
                                   : FHeroFitment{139.,159.,160.,35.60,35.375,12.75,14.25};
}
struct FHeroDriverPose { FVector Grip,Helmet,Elbow; double ElbowSpan; };
inline FHeroDriverPose HeroDriverRig(HeroRoadModel Model)
{
    return Model==HeroRoadModel::R8 ?
        FHeroDriverPose{{28.,-36.2,74.3},{-32.,-36.2,102.5},{-7.,-36.2,62.},18.5} :
        FHeroDriverPose{{33.,-38.,83.3},{-35.,-38.,113.},{-10.,-38.,69.},19.};
}
inline bool HeroRoadView(HeroRoadModel Model,bool Passenger,FVector& Eye,FVector& Target)
{
    const bool R8=Model==HeroRoadModel::R8;
    const double Y0=R8?36.2:38.;
    Eye=Passenger?FVector(R8?-24.:-27.,Y0,R8?101.7:112.5):
        HeroDriverRig(Model).Helmet+FVector(5.2,0.,.45);
    Target=FVector(320.,Passenger?Y0-18.:Eye.Y,R8?63.:69.);
    return true;
}
namespace HeroRoad
{
    inline const FColor Satin(103,111,119,128), Seal(27,31,36,135), Alcantara(63,67,72,203),
        Lower(35,40,46,176), Stitch(96,99,98,195), Chrome(181,189,197,120),
        DarkRed(86,21,29,144), RedOff(139,29,45,142), RedGlow(249,49,49,9),
        BrightRed(221,55,59,19), GlassTint(125,150,172,60), RoadScreen(13,19,26,111),
        Display(137,181,207,44), Net(40,45,50,171), LampWhite(186,198,205,50);

    struct FStation { double X,W,Sill,Belt,Mid; };
    struct FCanopy { double X,TopX,Foot,Top,Height; };
    struct FProfile
    {
        const FStation* Side;
        const FCanopy* Rail;
        int32 StationCount,RailCount,RearGlassEnd,FrontGlassStart,SideGlassBegin,SideGlassEnd;
        double FrontExt,RearExt,FrontRoll,RearRoll;
    };
    // The nose/axle/rear proportions of the R8 are from Audi's dimension
    // diagram (overhangs 99.3 / 78.6). The GT-R rails and shoulder are
    // drawn from Nissan's 2024 brochure and Premium-derived Skyline views.
    inline constexpr FStation R8Side[]={
        {-205.6,87.4,20.8,70.2,73.8},{-194.,93.1,14.4,77.2,79.8},
        {-178.,95.3,12.5,81.8,82.3},{-154.,96.7,13.0,84.2,82.8},
        {-132.5,97.,13.7,84.5,80.6},{-110.,95.7,14.2,83.2,79.8},
        {-86.,93.1,13.5,82.4,80.7},{-61.,91.5,13.0,82.1,83.2},
        {-32.,90.5,13.7,83.7,87.4},{0.,90.6,14.6,83.25,86.1},
        {37.,90.7,14.5,83.4,85.7},{68.,91.4,14.75,85.2,84.5},
        {97.,94.9,14.75,83.2,83.7},{132.5,97.,14.55,81.0,81.5},
        {157.,95.25,14.65,76.9,77.5},{185.,93.15,15.45,69.8,70.8},
        {204.,88.6,15.7,64.2,66.3},{219.4,77.6,15.85,60.,62.15}
    };
    inline constexpr FCanopy R8Roof[]={
        {-176.,-176.,62.,59.5,83.65},{-157.,-151.,66.,55.,93.6},
        {-130.,-123.,70.,54.5,104.2},{-105.,-99.,72.,54.9,114.7},
        {-82.,-74.,75.,56.,120.1},{-49.,-47.,76.,59.8,122.5},
        {-16.,-16.,77.,61.6,123.6},{17.,13.,77.,63.5,122.8},
        {51.,34.,76.,64.,118.0},{75.,56.,74.,64.7,105.9},{94.,93.65,72.,71.7,83.9}
    };
    inline constexpr FStation GtrSide[]={
        {-228.1,84.55,24.0,90.8,94.9},{-216.,89.6,16.9,97.5,99.0},
        {-197.,93.0,16.1,99.4,100.8},{-175.,94.0,16.1,101.4,100.1},
        {-139.,94.1,15.4,100.3,99.2},{-110.,93.8,15.2,97.5,99.6},
        {-87.,93.3,15.1,96.9,99.8},{-58.,92.9,15.1,94.9,98.0},
        {-18.,92.5,15.0,94.1,96.8},{10.,92.6,15.2,93.7,96.5},
        {45.,92.5,15.25,92.8,94.7},{76.,91.5,15.15,91.3,93.7},
        {98.,92.7,14.3,90.1,92.6},{120.,94.4,14.0,90.5,89.6},
        {139.,94.75,13.6,89.8,86.9},{166.,93.05,13.0,85.5,83.1},
        {193.,90.5,12.65,77.9,77.0},{213.,86.9,12.2,72.0,72.0},
        {226.65,77.7,12.45,66.7,69.1}
    };
    inline constexpr FCanopy GtrRoof[]={
        {-166.,-165.7,66.,65.6,101.7},{-144.,-139.,71.,57.5,112.2},
        {-119.,-111.,74.5,54.8,123.2},{-92.,-87.,76.2,57.6,130.4},
        {-66.,-65.,77.5,60.7,134.1},{-41.,-41.,78.,63.,136.1},
        {-6.,-6.,78.4,64.25,137.0},{26.,23.,78.2,66.5,136.25},
        {52.,44.,76.8,67.5,132.5},{76.,62.,74.6,68.,122.8},
        {98.,97.7,72.9,72.5,90.8}
    };
    inline FProfile Profile(HeroRoadModel M)
    {
        return M==HeroRoadModel::R8 ?
            FProfile{R8Side,R8Roof,UE_ARRAY_COUNT(R8Side),UE_ARRAY_COUNT(R8Roof),4,8,4,10,11.58,4.21,18.,13.} :
            FProfile{GtrSide,GtrRoof,UE_ARRAY_COUNT(GtrSide),UE_ARRAY_COUNT(GtrRoof),4,8,2,10,8.58,3.99,17.,14.};
    }

    // Piecewise cubic, monotone in each interval: no wild fender ripple
    // between control stations. Slopes reduce to zero at a real extremum.
    template<typename Sample>
    inline double Cubic(double T,int32 Count,Sample F)
    {
        T=FMath::Clamp(T,0.,double(Count-1));
        const int32 I=FMath::Min(int32(T),Count-2);
        const double U=T-I,A=F(I),B=F(I+1),D=B-A;
        const double A0=I?A-F(I-1):D,B0=I+2<Count?F(I+2)-B:D;
        const double M0=A0*D>0.?2.*A0*D/(A0+D):0.;
        const double M1=B0*D>0.?2.*B0*D/(B0+D):0.;
        return A+U*(M0+U*((3.*D-2.*M0-M1)+U*(-2.*D+M0+M1)));
    }
    template<typename Sample>
    inline double IndexAt(double Wanted,int32 Count,Sample F)
    {
        int32 I=0;
        while(I<Count-2 && F(I+1)<Wanted) ++I;
        // Atlas columns have strictly increasing physical x.
        const double A=F(I),B=F(I+1);
        return I+Sat((Wanted-A)/(B-A));
    }
    struct FCoachSkin
    {
        HeroRoadModel Model;
        FProfile P;
        FHeroFitment F;
        FColor Paint;
        double Rear,Front,BayRear,BayFront;
        explicit FCoachSkin(HeroRoadModel In,FColor Colour):
            Model(In),P(Profile(In)),F(HeroFitment(In)),Paint(Colour),
            Rear(P.Side[0].X),Front(P.Side[P.StationCount-1].X),
            BayRear(P.Rail[0].X),BayFront(P.Rail[P.RailCount-1].X) {}
        bool R8() const { return Model==HeroRoadModel::R8; }
        FStation Station(double Q) const
        {
            const double T=IndexAt(Q,P.StationCount,[&](int I){return P.Side[I].X;});
            const auto A=[&](double FStation::*V){return Cubic(T,P.StationCount,[&](int I){return P.Side[I].*V;});};
            return {Q,A(&FStation::W),A(&FStation::Sill),A(&FStation::Belt),A(&FStation::Mid)};
        }
        double ArchZ(double Q,const FStation& S) const
        {
            const bool FrontAx=Q>0.;
            const double Hub=FrontAx?F.FrontRadius:F.RearRadius;
            const double R=Hub+(FrontAx?4.85:R8()?4.27:4.73);
            const double D=FMath::Abs(Q-(FrontAx?F.Axle:-F.Axle));
            if(D>=R+3.4) return S.Sill;
            const double Upper=Hub+FMath::Sqrt(FMath::Max(0.,R*R-D*D));
            const double Foot=Ease((R+3.4-D)/5.);
            return FMath::Lerp(S.Sill,Upper,Foot);
        }
        double WidthAt(const FStation& S,double V) const
        {
            // At the tire the fender sits on the axle track, then rolls
            // softly into the hood/quarter rather than having a hard tube.
            const double Round=V>=.56? .84*Sq((V-.56)/.44):2.6*Sq((.56-V)/.56);
            const double SillTuck=3.75*Bell(S.X/82.)*Sq(1.-V);
            const double UpperDoor=(R8()?1.83:1.19)*Bell((V-(R8()?.48:.58))/(R8()?.162:.15))*
                Bell((S.X-(R8()?-8.:-20.))/(R8()?75.:85.));
            const double Corner=R8()?0.:
                Ease((Rear+56.-S.X)/56.)*(3.14*Ease((.49-V)/.49)+
                    2.93*Ease((V-.77)/.23)-.72*Bell((V-.68)/.14));
            return S.W-Round-SillTuck-UpperDoor-Corner;
        }
        double NoseX(bool IsFront,double U) const
        {
            return (IsFront?Front:Rear)+(IsFront?P.FrontExt:-P.RearExt)*
                FMath::Pow(1.-Sq(FMath::Abs(U)),IsFront?.80:.94);
        }
        double TipSweep(bool IsFront,double U,double V) const
        {
            const double A=FMath::Abs(U);
            if(IsFront)
                return -(R8()?17.7:26.8)*Ease((A-.29)/.71)*Ease((V-.43)/.57);
            // A rolled rear corner set in behind the tail lamp lens, and a
            // lower carbon ledge that turns into the quarter instead of a box.
            if(R8())
                return 5.8*Ease((A-.64)/.36)*Ease((V-.59)/.41)+4.3*Ease((.39-V)/.39)*A*A;
            const double Return=Ease((A-.47)/.53);
            return 9.5*Ease((V-.59)/.41)*Return+11.3*Ease((.58-V)/.58)*(.36+.64*A*A)-
                (1.-A*A)*1.57*Bell((V-.665)/.112)+
                2.32*Ease((V-.787)/.213)*(1.-A*A);
        }
        FVector Side(double Q,double V,double Sign,double Inset=0.) const
        {
            const FStation D=Station(Q);
            const double Z0=ArchZ(Q,D);
            const double Tip=TipSweep(true,1.,V)*Ease(1.-(Front-Q)/47.)
                +TipSweep(false,1.,V)*Ease(1.-(Q-Rear)/24.);
            return {Q+Tip,Sign*(WidthAt(D,V)-Inset),FMath::Lerp(Z0,D.Belt,V)};
        }
        FVector Deck(double Q,double U) const
        {
            const FStation S=Station(Q); const double A=FMath::Abs(U);
            const double Heel=Ease(1.-(Q-Rear)/P.RearRoll),Lip=Ease(1.-(Front-Q)/P.FrontRoll);
            const double X0=Q+(NoseX(true,U)-Front)*Lip+(NoseX(false,U)-Rear)*Heel+
                TipSweep(true,U,1.)*Ease(1.-(Front-Q)/47.)+TipSweep(false,U,1.)*Ease(1.-(Q-Rear)/24.);
            const double C=FMath::Lerp(S.Mid,S.Belt,FMath::Pow(A,R8()?2.5:3.));
            double Offset=0.;
            if(Q>BayFront) {
                const double Edge=Ease((Q-BayFront)/19.)*Ease((Front-Q)/17.);
                Offset=Edge*((R8()?-.64:-.36)*Bell((A-.53)/.09)
                    +(R8()?1.27:1.66)*Bell((A-.82)/.12));
            }
            if(!R8()&&Q>126.&&Q<201.) {
                const double Port=Bell((A-.414-.0011*(Q-160.))/.063)*Bell((Q-167.)/14.8);
                Offset-=.79*Port;
            }
            return {X0,U*WidthAt(S,1.),C+Offset*Ease((1.-A)*12.)};
        }
        double RailVal(double T,double FCanopy::*M) const
        {
            return Cubic(T,P.RailCount,[&](int32 I){ return P.Rail[I].*M;});
        }
        double RailIndex(double Q) const
        {
            int32 I=0;
            while(I<P.RailCount-2 && P.Rail[I+1].X<Q) ++I;
            double L=I,H=I+1.;
            for(int J=0;J<21;++J) {
                const double Mid=(L+H)*.5;
                if(RailVal(Mid,&FCanopy::X)<Q) L=Mid; else H=Mid;
            }
            return (L+H)*.5;
        }
        double FootU(double Q) const
        {
            return RailVal(RailIndex(Q),&FCanopy::Foot)/WidthAt(Station(Q),1.);
        }
        FVector Canopy(double T,double U,double Inset=0.) const
        {
            const double Side=U<0.?-1.:1.;
            const double A=FMath::Abs(U);
            constexpr double Header=.705;
            const double Q=RailVal(T,&FCanopy::X);
            const double Foot=RailVal(T,&FCanopy::Foot);
            const double Top=RailVal(T,&FCanopy::Top);
            const double RoofX=RailVal(T,&FCanopy::TopX);
            const double RoofZ=RailVal(T,&FCanopy::Height);
            const FVector Bond=Deck(Q,Side*Foot/WidthAt(Station(Q),1.));
            const double NearEnd=Ease(T*2.5)*Ease((P.RailCount-1.-T)*2.5);
            const double Cant=NearEnd*(R8()?3.4:3.2);
            if(A<=Header) {
                const double S=A/Header;
                return {RoofX,Side*Top*S,RoofZ-Cant*Sq(S)-Inset};
            }
            const double V=(A-Header)/(1.-Header);
            return {FMath::Lerp(RoofX,Bond.X,V),
                Side*(FMath::Lerp(Top,Foot,V)+NearEnd*.7*4.*V*(1.-V)-Inset),
                FMath::Lerp(RoofZ-Cant,Bond.Z,V)};
        }

        FVector Face(bool IsFront,double U,double V,double Recess=0.) const
        {
            const double Q=IsFront?Front:Rear;
            const FStation S=Station(Q);
            const double A=FMath::Abs(U),Polarity=IsFront?1.:-1.;
            const double Bowl=!(V>0. && V<1.)?0.:
                FMath::Sin(PI*V)*(1.-A*A)*(IsFront?(R8()?.92:.77):1.35);
            return {NoseX(IsFront,U)+TipSweep(IsFront,U,V)+Polarity*(Bowl-Recess),
                U*WidthAt(S,V),FMath::Lerp(S.Sill,Deck(Q,U).Z,V)};
        }

        void GroundAndWells(FMesh& M) const
        {
            // Underside does not bridge the four tire envelopes.
            M.Loft({{Rear+.7,54.,18.5,22.1},{-F.Axle-23.,54.7,13.,16.},
                {-F.Axle+27.,57.,12.1,15.9},{0.,70.,11.7,14.8},
                {F.Axle-31.,56.5,12.5,14.8},{F.Axle+26.,55.5,13.7,16.7},
                {Front-1.1,56.2,16.1,19.8}},Carbon,.7,28);
            for(double Sign:{-1.,1.}) for (int Ax=0;Ax<2;++Ax)
            {
                const double Centre=Ax?F.Axle:-F.Axle;
                const double Radius=Ax?F.FrontRadius:F.RearRadius;
                const double Start=Centre-Radius-7.95,End=Centre+Radius+7.95;
                M.Patch(5,72,[&](int J,int K){
                    const double Q=FMath::Lerp(Start,End,Sign>0.?K/71.:1.-K/71.);
                    const double T=J/4.;
                    const FVector A=Side(Q,0.,Sign);
                    // The liner starts behind the rolled lip and keeps the
                    // same outer arch profile deeper in the wheel house.
                    return FVector(A.X,FMath::Lerp(A.Y-Sign*.02,Sign*48.4,T),A.Z+.78*Ease(T));
                },Lower);
                M.Patch(5,58,[&](int J,int K){
                    const double Q=FMath::Lerp(Start,End,(Sign>0.?57-K:K)/57.);
                    const FVector A=Side(Q,0.,Sign);
                    return FVector(A.X,Sign*48.4,FMath::Lerp(13.07,A.Z+.78,J/4.));
                },Lower);
            }
        }

        void Shell(FMesh& M,FMesh& GlazingMesh) const
        {
            GroundAndWells(M);
            static constexpr double R8Cuts[]={-205.6,-177.,-124.5,-117.5,-99.,-54.,-48.5,-38.,219.4};
            static constexpr double GtrCuts[]={-228.1,-176.,-38.,69.5,78.,100.,105.5,116.,226.65};
            const auto& Cuts=R8()?R8Cuts:GtrCuts;
            for(double Sign:{-1.,1.})
            {
                for(int Segment=0;Segment<8;++Segment)
                {
                    const bool InletRun=R8()?Segment>=2&&Segment<=5:Segment>=3&&Segment<=6;
                    const int32 N=FMath::Max(5,int32((Cuts[Segment+1]-Cuts[Segment])*.735)+1);
                    const auto Q=[&](int K){return FMath::Lerp(Cuts[Segment],Cuts[Segment+1],K/double(N-1));};
                    const auto Port=[&](double X0){
                        // Side-blade scoop lives behind the R8 door, GT-R's
                        // narrow aero-blade vent sits behind the front wheel.
                        if(R8()) {
                            const double T=Ease((X0+115.)/14.)*Ease((-39.-X0)/19.);
                            const double C=.66-.072*Ease((X0+98.)/59.);
                            return FVector(C-.287*T-.010,C+.211*T+.010,T);
                        }
                        const double T=Ease((X0-71.9)/9.9)*Ease((112.-X0)/8.9);
                        const double U=Ease((X0-75.)/35.);
                        const double C=.403+.385*U;
                        return FVector(C-.038*T-.005,C+.074*T+.005,T);
                    };
                    const auto Band=[&](int Part,double Depth,FColor Colour,double A0=0.,double B0=1.){
                        const int32 Rows=Part!=1?12:B0-A0>.63?12:4;
                        M.Patch(Rows,N,[&](int J,int K){
                            const double T=FMath::Lerp(A0,B0,J/double(Rows-1));
                            const double A=Q(Sign>0.?N-1-K:K); const FVector B=Port(A);
                            const double V=!InletRun?T:Part==0?T*B.X:Part==1?FMath::Lerp(B.X,B.Y,T):FMath::Lerp(B.Y,1.,T);
                            const double Dug=InletRun&&Part==1 ? Depth*B.Z*Ease(FMath::Min(T,1.-T)*6.2) :0.;
                            return Side(A,V,Sign,Dug);
                        },Colour);
                    };
                    if(!InletRun) { Band(0,0.,Paint); continue; }
                    const double Inset=R8()?3.55:1.46;
                    Band(0,0.,Paint);
                    Band(1,Inset,Paint,0.,.11);
                    Band(1,Inset,R8()?(Segment<=3?FColor(101,111,118,129):Seal):Seal,.11,.875);
                    Band(1,Inset,Paint,.875,1.);
                    Band(2,0.,Paint);
                }
                if(R8()) {
                    for(int J=0;J<5;++J) {
                        const double Q=-90.8+J*4.06;
                        const double Ramp=Ease((Q+115.)/14.)*Ease((-39.-Q)/19.);
                        const double C=.66-.072*Ease((Q+98.)/59.);
                        const FVector A=Side(Q,C-.161*Ramp,Sign,3.41*Ramp);
                        const FVector B=Side(Q+1.96,C+.129*Ramp,Sign,3.42*Ramp);
                        M.Line(A,B,Sign*Y,.27,Net);
                    }
                } else {
                    const FVector A=Side(98.6,.756,Sign,.92),B=Side(107.3,.806,Sign,.91);
                    M.Rod(A,B,.31,Satin,10,.66);
                }
                const auto Door=[&](double Q0,double Q1,double V0,double V1){
                    for(int I=0;I<20;++I){
                        const double A=I/20.,B=(I+1.)/20.;
                        M.Line(Side(FMath::Lerp(Q0,Q1,A),FMath::Lerp(V0,V1,A),Sign)-Y*(Sign*.02),
                            Side(FMath::Lerp(Q0,Q1,B),FMath::Lerp(V0,V1,B),Sign)+Y*(Sign*.13),Sign*Y,.14,Seal);
                    }
                };
                if(R8()) { Door(79.,80.,.24,.994);Door(79.,-41.,.24,.25);Door(-41.,-68.,.25,.995); }
                else { Door(69.,79.,.30,.997);Door(69.,-62.,.30,.27);Door(-62.,-84.,.27,.993); }
                const FVector Pull=Side(R8()?-55.:-64.,R8()?.924:.895,Sign);
                M.Rod(Pull-X*4.4,Pull+X*3.45,.66,Seal,14,.66);
                M.Rod(Pull-X*3.4+Y*(Sign*.37),Pull+X*2.55+Y*(Sign*.37),.42,R8()?Satin:Chrome,12,.81);
                const auto DeckRun=[&](double A,double B,bool Bay){
                    const int32 N=FMath::Max(3,int32((B-A)*.63)+1);
                    M.Patch(N,23,[&](int J,int K){
                        const double Q=FMath::Lerp(A,B,J/double(N-1));
                        const double Inner=Bay?FootU(Q):0.;
                        return Deck(Q,Sign*FMath::Lerp(Inner,1.,Sign>0.?1.-K/22.:K/22.));
                    },Paint);
                };
                DeckRun(Rear,BayRear,false);DeckRun(BayRear,BayFront,true);DeckRun(BayFront,Front,false);
            }
            CanopyShell(M,GlazingMesh);
        }

        void CanopyShell(FMesh& M,FMesh& GlazingMesh) const
        {
            const auto Band=[&](FMesh& Out,int I,double TA,double TB,auto Range,FColor Tint){
                Out.Patch(8,13,[&](int J,int K){
                    const double T=I+FMath::Lerp(TA,TB,J/7.);
                    const FVector2D B=Range(T);
                    return Canopy(T,FMath::Lerp(B.X,B.Y,B.Y>B.X?1.-K/12.:K/12.));
                },Tint);
            };
            const auto Strip=[&](FMesh& Out,int I,double A,double B,double L,double H,FColor Tint){
                Band(Out,I,A,B,[&](double){return FVector2D(L,H);},Tint);
            };
            const auto BackGlassEdge=[&](double T){
                // C-pillar surrounds stay visibly pronounced on the GT-R,
                // but the glass seal follows the same compound roof return
                // instead of stepping from one solid stripe to another.
                return .584+.098*Ease((T-.42)/2.8);
            };
            const auto QuarterTop=[&](double T){
                const double RearFade=.179*Bell((T-P.SideGlassBegin-.04)/.94);
                return .755+RearFade+.10*Ease((T-9.44)/.56);
            };
            for(int32 I=0;I<P.RailCount-1;++I)
            {
                const double Re=I==0?.17:0., Fr=I==P.RailCount-2?.89:1.;
                const bool RearWindow=I<P.RearGlassEnd, FrontWindow=I>=P.FrontGlassStart;
                if(RearWindow||FrontWindow) {
                    for(double Sign:{-1.,1.}) {
                        const auto Edge=[&](double T){return FrontWindow?.672:BackGlassEdge(T);};
                        Band(GlazingMesh,I,Re,Fr,[&](double T){return FVector2D(0.,Sign*Edge(T));},GlassTint);
                        Band(M,I,Re,Fr,[&](double T){return FVector2D(Sign*Edge(T),Sign*(Edge(T)+.017));},Seal);
                        Band(M,I,Re,Fr,[&](double T){return FVector2D(Sign*(Edge(T)+.017),Sign*.711);},Paint);
                        if(Re>0.) Strip(M,I,0.,Re,0.,Sign*.711,Paint);
                        if(Fr<1.) Strip(M,I,Fr,1.,0.,Sign*.711,Paint);
                    }
                } else Strip(M,I,0.,1.,-.711,.711,Paint);
                for(double Sign:{-1.,1.})
                {
                    const bool Quarter=I>=P.SideGlassBegin && I<P.SideGlassEnd;
                    if(!Quarter) {
                        Strip(M,I,0.,1.,Sign*.711,Sign,R8()&&I==P.SideGlassBegin-1?FColor(76,84,90,128):Paint);
                        continue;
                    }
                    const int32 BColumn=R8()?5:4;
                    const double A=I==P.SideGlassBegin?.124:I==BColumn?.063:0.;
                    const double B=I==BColumn-1?.946:I==P.SideGlassEnd-1?.862:1.;
                    Band(M,I,0.,1.,[&](double T){return FVector2D(Sign*.711,Sign*(QuarterTop(T)-.011));},Paint);
                    Band(M,I,0.,1.,[&](double T){return FVector2D(Sign*(QuarterTop(T)-.011),Sign*QuarterTop(T));},Seal);
                    Strip(M,I,0.,1.,Sign*.965,Sign*.976,Seal);
                    Strip(M,I,0.,1.,Sign*.976,Sign,Paint);
                    if(A>0.) Band(M,I,0.,A,[&](double T){return FVector2D(Sign*QuarterTop(T),Sign*.965);},
                         I==BColumn?Seal:Paint);
                    if(B<1.) Band(M,I,B,1.,[&](double T){return FVector2D(Sign*QuarterTop(T),Sign*.965);},
                         I==BColumn-1?Seal:Paint);
                    Band(GlazingMesh,I,A,B,[&](double T){return FVector2D(Sign*QuarterTop(T),Sign*.965);},GlassTint);
                }
            }
            // Join the glass/deck extremities to close the cowl and rear
            // quarter; do not fill the cabin between the seats.
            for(double T:{0.,double(P.RailCount-1)}) {
                M.Patch(4,40,[&](int J,int K){
                    const double U=-1.+2.*K/39.;
                    const double Q=RailVal(T,&FCanopy::X);
                    return FMath::Lerp(Deck(Q,U*FootU(Q)),Canopy(T,U),J/3.);
                },Seal);
            }
        }
    };
}
