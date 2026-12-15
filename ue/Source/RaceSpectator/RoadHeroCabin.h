#pragma once
namespace HeroRoad
{
    inline FVector GaugeCentre(HeroRoadModel Model)
    {
        return Model==HeroRoadModel::R8?FVector(45.2,-36.2,83.2):FVector(52.5,-38.,92.2);
    }
    inline void GaugeBezel(FMesh& M,FVector C,double R,bool Analogue)
    {
        M.Rod(C+X*.97,C-X*.24,R+.64,Black,36);
        M.Rod(C+X*.13,C-X*.30,R+.30,Satin,36);
        M.Rod(C-X*.03,C-X*.36,R-.19,RoadScreen,36);
        if(!Analogue) return;
        for(int I=0;I<27;++I)
        {
            const double A=(-.748+I*1.496/26.)*PI;
            const FVector D=Y*FMath::Sin(A)+Z*FMath::Cos(A);
            const FVector P=C-X*.398+D*(R-.65);
            M.Line(P,P-D*(I%4==0?.93:.53),-X,I%4==0?.166:.113,I>=23?BrightRed:LampWhite);
            if(I%4==0&&I<25)
                M.Line(P-D*1.72-Z*.23,P-D*1.72+Z*.19,-X,.095,Ice);
        }
    }
    static FVector SeatBack(double Y0,double Tall,double T,double U)
    {
        const double W=FMath::Lerp(23.8,18.55,Ease(T));
        return {-39.1-19.2*T+2.8*Sq(U)*(1.-.25*T)+1.5*Bell((T-.48)/.36),
            Y0+W*U,Tall*T+39.};
    }
    inline void Cushion(FMesh& M,double Y0,double X0,double Z0,double Span,double Depth,bool SoftRoad)
    {
        const auto Top=[&](double L,double U){
            const double D=FMath::Lerp(Span*.94,Span,L)*(1.-.14*Sq((L-.5)*2.));
            const double Bolster=Ease((FMath::Abs(U)-.55)/.45);
            return FVector(X0+Depth*(L-.52)-Sq(U)*2.,Y0+D*U,
                Z0-2.81*L+3.89*Bell((L-.68)/.54)+Bolster*(SoftRoad?4.5:6.15));
        };
        const FColor Foil=SoftRoad?FColor(61,70,79,198):Alcantara;
        M.Patch(29,29,[&](int J,int K) {return Top(J/28.,1.-2.*K/28.);},Foil);
        M.Patch(6,56,[&](int J,int K){
            const double A=2.*PI*K/56.;
            const double L=.5+.5*FMesh::Round(FMath::Cos(A),.47);
            const double U=FMesh::Round(FMath::Sin(A),.47);
            const FVector P=Top(L,U);
            return P+FVector((L-.5)*J*.37,U*J*.2,-J*.91);
        },SoftRoad?Lower:Hide,true);
        for(double S:{-1.,1.}) for(int J=0;J<18;++J)
        {
            const double L=.04+J*.0516;
            M.Line(Top(L,S*.615)+Z*.072,Top(L+.032,S*.615)+Z*.072,Z,.144,Stitch);
        }
        for(int J=0;J<4;++J) for(int K=0;K<14;++K)
        {
            const double U=-.62+K*.087;
            const double L=.15+.208*J+.04*U*U;
            M.Line(Top(L,U)+Z*.064,Top(L,U+.087)+Z*.064,Z,.108,SoftRoad?Hide:Stitch);
        }
    }
    inline void FrontChair(FMesh& M,double Centre,bool Gtr)
    {
        // Occupied volume in front of the actual backrest, not a solid loft
        // between upholstery and the windscreen. Feet remain in a footwell.
        const double Tall=Gtr?64.5:59.1;
        Cushion(M,Centre,-26.8,31.7,23.6,47.9,Gtr);
        const auto Point=[&](double T,double U) {
            FVector V=SeatBack(Centre,Tall,T,U);
            V.X+=Gtr?-.39:.64*Bell((T-.63)/.29);
            return V;
        };
        M.Skin(26,48,[&](int J,double A){
            const double T=J/25.;
            const double U=FMesh::Round(FMath::Sin(A),Gtr?.71:.52);
            const FVector V=Point(T,U);
            return V+X*(FMath::Cos(A)>0.?2.15*FMath::Cos(A):5.32*FMath::Cos(A));
        },Gtr?FColor(67,76,83,190):Alcantara);
        const double FixedZ=Gtr?106.8:101.8;
        M.Loft({{-64.7,8.2,FixedZ-9.8,FixedZ+5.24,Centre},{-61.9,11.0,FixedZ-12.4,FixedZ+6.5,Centre},
            {-57.5,10.0,FixedZ-10.1,FixedZ+6.1,Centre},{-54.1,7.35,FixedZ-6.21,FixedZ+3.15,Centre}},
            Gtr?Hide:Alcantara,.69,28);
        for(double S:{-1.,1.}) {
            const auto Seam=[&](double T) {
                const FVector Q=Point(T,S*.63);
                return Q+X*1.82;
            };
            for(int J=0;J<22;++J) {
                const double T=.03+J*.0428;
                M.Line(Seam(T),Seam(T+.026),X,.132,Stitch);
            }
            M.Rod({-44.,Centre+S*18.95,24.},{-9.5,Centre+S*18.95,24.02},1.38,Seal,12);
        }
        M.Rod({-30.2,Centre+FMath::Sign(-Centre)*18.,30.},
            {-27.2,Centre+FMath::Sign(-Centre)*16.5,42.},1.86,Black,12);
        M.Oval({-27.,Centre+FMath::Sign(-Centre)*16.45,41.4},{1.94,2.1,1.35},DarkRed,14);
    }
    inline void RearRoom(FMesh& M,bool R8)
    {
        if(R8) {
            M.Loft({{-67.5,65.,29.2,37.1},{-77.7,65.,26.4,36.6},{-88.,64.4,26.3,35.3}},Alcantara,.62,30);
            M.Patch(22,36,[&](int J,int K){
                const double V=J/21.,U=1.-2.*K/35.;
                return FVector(-86.-7.41*V+2.64*Sq(U),69.6*U,36.+V*(38.3-2.37*U*U));
            },Lower);
            M.Rod({-94.9,-68.1,71.45},{-94.9,68.1,71.45},1.64,Seal,15);
            return;
        }
        M.Loft({{-141.,57.6,26.,29.},{-120.,65.5,22.,27.},{-79.,65.,17.,24.}},Lower,.70,20);
        for(double S:{-1.,1.}) {
            Cushion(M,S*32.,-99.5,32.6,20.4,31.9,true);
            M.Loft({{-127.,16.55,32.,78.8,32.*S},{-121.,19.2,34.,78.4,32.*S},{-114.,18.,34.5,67.6,32.*S}},
                FColor(66,72,79,193),.47,24);
            M.Oval({-129.,S*31.5,77.5},{4.18,9.13,7.5},Hide,20);
            for(int I=0;I<5;++I)
                M.Line({-114.4-I*.81,S*32.-12.3,39.+I*5.9},{-114.4-I*.81,S*32.+12.3,39.4+I*5.9},X,.15,Stitch);
        }
        M.Loft({{-135.,10.,30.,71.0},{-105.,11.5,28.,59.},{-82.,9.9,21.,44.5}},Lower,.44,24);
        M.Rod({-115.7,0.,56.},{-115.6,0.,72.6},3.83,Seal,20,.65);
    }
    inline void Doors(FMesh& M,const FCoachSkin& C)
    {
        const bool R8=C.R8();
        for(double S:{-1.,1.})
        {
            const auto Card=[&](double T,double V) {
                const double Q=FMath::Lerp(R8?-82.:-125.,R8?90.:94.,T);
                const FStation K=C.Station(Q);
                return FVector(Q,S*(K.W-12.4-(R8?4.4:6.0)*Bell((V-.46)/.12)-
                    3.20*Bell((T-.70)/.31)*(1.-V)),
                    FMath::Lerp(23.0+2.81*Sq(T-.5),K.Belt-1.15,V)+2.82*Bell((T-.67)/.21)*V*(1.-V));
            };
            M.Patch(42,34,[&](int J,int K){
                const double U=(S>0.?33-K:K)/33.;
                return Card(J/41.,U);
            },Lower);
            // Rolled inner sill bridges the floor pan to the door card.
            // It is a narrow returned edge, not a giant interior block.
            M.Patch(38,9,[&](int J,int K){
                const double T=J/37.,W=(S>0.?K:8-K)/8.;
                const FVector A=Card(T,0.);
                return FMath::Lerp(A-Y*S*.09,FVector(A.X,S*65.64,20.07),W);
            },Lower);
            M.Patch(26,45,[&](int J,int K){
                const double U=(S>0.?J:25-J)/25.;
                const double T=.07+.87*K/44.;
                return Card(T,.398+.41*(1.-Sq(T-.57))*U+.065*Bell((T-.77)/.18))
                    -Y*(S*(.09+.89*FMath::Sin(PI*U)));
            },R8?Alcantara:FColor(79,87,96,185));
            for(int I=0;I<40;++I) {
                const double A=.10+.81*I/40.,B=A+.02025;
                M.Line(Card(A,.594)-Y*(S*.91),Card(B,.594)-Y*(S*.91),-S*Y,.14,Stitch);
            }
            const FVector Pocket=Card(.575,.287)-Y*S*.64;
            M.Ring(Pocket,9.18,1.12,Seal,48);
            M.Ring(Pocket-Y*(S*1.21),7.38,.38,Lower,44);
            for(int J=-5;J<=5;++J) {
                const double V=J*1.06;
                const double W=.83*FMath::Sqrt(7.04*7.04-V*V);
                M.Line(Pocket+FVector(-W,-S*1.63,V),Pocket+FVector(W,-S*1.63,V),-S*Y,.115,Net);
            }
            const FVector Pull=Card(.76,.75)-Y*(S*2.06);
            const FVector Rest=Card(.59,.52)-Y*(S*4.35);
            M.Rod(Rest-X*4.3,Pull+X*5.20,2.71,Seal,17,.69);
            M.Rod(Pull-X*5.2,Pull+X*2.3,1.05,Satin,12,.67);
            M.Rod(Rest-X*20.2,Rest+X*8.,2.89,Hide,18,.82);
            for(int J=0;J<3;++J)
                M.Oval(Rest+FVector(-2.83+J*3.63,-S*.71,2.19),{1.25,1.15,.42},Black,14);
        }
    }
    struct FDashSkin
    {
        const FCoachSkin& Coach;
        const bool Audi;
        const double Half,TopZ,FaceX;
        explicit FDashSkin(const FCoachSkin& Shape):
            Coach(Shape),Audi(Shape.R8()),Half(Audi?73.6:74.4),
            TopZ(Audi?82.85:94.6),FaceX(Audi?49.70:56.15) {}
        double Roof(double U) const
        {
            const double A=FMath::Abs(U)/Half;
            return TopZ-3.12*FMath::Pow(A,3.8)+(Audi?.92:1.31)*Bell((U-(Audi?-36.:5.))/22.0);
        }
        double Heel(double U) const
        {
            const double A=FMath::Abs(U)/Half;
            return (Audi?55.1:58.3)+4.76*Ease((A-.31)/.52)-2.2*Ease((A-.78)/.22);
        }
        FVector Face(double U,double V,double In=0.) const
        {
            const double A=FMath::Abs(U)/Half;
            const double T=Sat((V-Heel(U))/(Roof(U)-Heel(U)));
            const double Return=2.23*Ease((T-.72)/.28)+1.2*Ease((.13-T)/.13);
            const double End=3.81*Ease((A-.61)/.39)-1.85*A;
            const double Stud=Audi?-.69*Bell((U-4.)/16.):-.94*Bell((U-6.86)/24.);
            return {FaceX+Return+End+Stud+In,U,V};
        }
        struct FCavity
        {
            double Mid,Half,Height,Centre,Power;
            FVector2D Limits(double V) const
            {
                const double S=FMath::Abs(2.*V-1.);
                const double H=Height*FMath::Pow(FMath::Max(.00013,1.-FMath::Pow(S,Power)),1./Power);
                return {Centre-H,Centre+H};
            }
            double Lateral(double T) const { return Mid+Half*(2.*T-1.); }
        };
        void Zone(FMesh& M,double Left,double Right,const FCavity* Void=nullptr) const
        {
            const int32 Steps=FMath::Clamp(int32((Right-Left)*1.37),9,36);
            const auto Patch=[&](bool Upper,FColor Tint){
                M.Patch(10,Steps,[&](int J,int K){
                    const double U=FMath::Lerp(Left,Right,1.-K/double(Steps-1));
                    const FVector2D Aperture=Void?Void->Limits((U-Left)/(Right-Left)):FVector2D(0.,0.);
                    const double Bottom=Upper?Aperture.Y:Heel(U);
                    const double Top=Upper||!Void?Roof(U):Aperture.X;
                    return Face(U,FMath::Lerp(Bottom,Top,J/9.));
                },Tint);
            };
            const FColor InPanel=Audi?FColor(61,65,69,180):FColor(54,61,70,185);
            Patch(false,InPanel);
            if(!Void) return;
            Patch(true,InPanel);
            const int32 Edge=Steps*2;
            M.Patch(6,Edge,[&](int J,int K){
                const int32 Node=(Edge-K)%Edge;
                const bool Top=Node<Steps;
                const double T=(Top?Node:Edge-1-Node)/double(Steps-1);
                const FVector2D Up=Void->Limits(T);
                const double Scale[]={1.,.997,.971,.922,.888,.852};
                const double In[]={0.,.078,.31,.88,1.61,2.09};
                return Face(FMath::Lerp(Void->Mid,Void->Lateral(T),Scale[J]),
                    FMath::Lerp(Void->Centre,Top?Up.Y:Up.X,Scale[J]),In[J]);
            },Seal,true);
            M.Patch(7,Steps,[&](int J,int K){
                const double Q=1.-K/double(Steps-1);
                const FVector2D V=Void->Limits(Q);
                return Face(FMath::Lerp(Void->Mid,Void->Lateral(Q),.852),
                    FMath::Lerp(Void->Centre,FMath::Lerp(V.X,V.Y,J/6.),.852),2.09);
            },Lower);
        }

        template<class Shape>
        void Insets(FMesh& M,double L,double R,double B,double T,double Depth,
            FColor Tone,double ShapePower,Shape F) const
        {
            const int32 Rows=FMath::Clamp(int32((T-B)*.69)+2,4,9);
            const int32 Steps=FMath::Clamp(int32((R-L)*1.52)+1,6,40);
            M.Patch(Rows,Steps,[&](int J,int K){
                const double U=1.-K/double(Steps-1),W=FMath::Lerp(L,R,U);
                const FCavity Outline{.5*(L+R),.5*(R-L),.5*(T-B),.5*(T+B),ShapePower};
                const FVector2D V=Outline.Limits(U);
                return F(Face(W,FMath::Lerp(V.X,V.Y,J/double(Rows-1)),Depth));
            },Tone);
        }
        void Panel(FMesh& M,double L,double R,double B,double T,double Depth,FColor Tone,double Power=6.) const
        {
            Insets(M,L,R,B,T,Depth,Tone,Power,[](FVector P){return P;});
        }
        void Louvres(FMesh& M,double Y0,double Z0,double HalfW,double H,double Depth,bool Round,bool Vertical) const
        {
            const double A=Round?2.:5.7;
            const FColor Edge=Audi?FColor(93,100,106,135):FColor(111,116,124,143);
            constexpr int32 N=64;
            M.Patch(6,N,[&](int J,int K){
                const double T=2.*PI*K/N;
                const double R[]={1.,.984,.949,.858,.815,.796};
                const double D[]={.74,.13,.016,.045,.18,.83};
                const double U=HalfW*R[J]*FMesh::Round(FMath::Cos(T),2./A);
                const double V=H*R[J]*FMesh::Round(FMath::Sin(T),2./A);
                return Face(Y0+U,Z0+V,Depth+D[J]);
            },Edge,true);
            Panel(M,Y0-.799*HalfW,Y0+.799*HalfW,Z0-.798*H,Z0+.798*H,Depth+.95,Inlet,A);
            if(Vertical)
                for(int I=0;I<11;++I)
                {
                    const double U=.741*(-1.+2.*I/10.);
                    const double V=H*.720*FMath::Pow(FMath::Max(0.,1.-FMath::Pow(FMath::Abs(U)/.798,A)),1./A);
                    M.Rod(Face(Y0+HalfW*U-.28,Z0-V,Depth+.32),Face(Y0+HalfW*U+.28,Z0+V,Depth+.44),
                        .191,Lower,8,.62);
                }
            else for (int I=-2;I<=2;++I)
            {
                const double V=I*.236;
                const double U=HalfW*.726*FMath::Pow(FMath::Max(0.,1.-FMath::Pow(FMath::Abs(V)/.796,A)),1./A);
                M.Rod(Face(Y0-U,Z0+H*V,Depth+.23),Face(Y0+U,Z0+H*V+.016,Depth+.28),
                    .194,Seal,9,.67);
            }
            for(int I=0;I<(Round?1:2);++I) {
                const double U=Round?0.:(I?1.:-1.)*HalfW*.37;
                M.Rod(Face(Y0+U-.52,Z0+.21,Depth+.05),Face(Y0+U+.52,Z0+.21,Depth+.05),
                    .26,Edge,9,.63);
            }
        }
        void CockpitTub(FMesh& M) const
        {
            // Rolled upper pad meets the windscreen foot. It shares the exact
            // forward face boundary, then turns down into the footwell.
            M.Patch(22,69,[&](int J,int K){
                const double U=Half*(1.-2.*K/68.),T=J/21.;
                const FVector A=Face(U,Roof(U));
                const auto D=Coach.Station(Coach.BayFront);
                const FVector B=Coach.Deck(Coach.BayFront,U/Coach.WidthAt(D,1.))-Z*.56;
                return FMath::Lerp(A,B,T)+Z*((Audi?1.43:1.71)*FMath::Sin(T*PI));
            },Audi?FColor(54,59,65,189):FColor(45,51,59,183));
            M.Patch(13,51,[&](int J,int K){
                const double T=J/12.,U=Half*(2.*K/50.-1.);
                return FMath::Lerp(Face(U,Heel(U)),FVector(84.+3.42*Sq(U/Half),U*.93,23.56),T)
                    +X*(3.4*FMath::Sin(PI*T));
            },Lower);
            // A separate, narrow front bulkhead closes the far end of the
            // pedal room; these are walls, not filled-in passenger space.
            M.Patch(10,39,[&](int J,int K){
                const double U=Half*(2.*K/38.-1.)*.93;
                const double T=J/9.;
                return FVector(84.+3.42*Sq(U/(Half*.93))+6.7*T,U,23.56-8.7*T);
            },Seal);
            for(double S:{-1.,1.})
            {
                M.Patch(14,9,[&](int J,int K){
                    const double T=J/13.,V=(S>0.?K:8-K)/8.;
                    const double U=S*Half;
                    const FVector F=Face(U,FMath::Lerp(Heel(U),Roof(U),T));
                    // Return curves down into the door card and dielectric
                    // seal, not a coplanar cover across the round vent.
                    return FMath::Lerp(F,F+FVector(22.+3.11*T,S*1.57,-6.57+3.1*T),V)
                        -Y*(S*.56*FMath::Sin(V*PI));
                },Seal);
                M.Patch(25,9,[&](int J,int K){
                    const double T=7.93+2.07*J/24.;
                    const double V=(S>0.?K:8-K)/8.;
                    const double U=.684+V*(.055+.031*Ease((T-9.42)/.58));
                    const FVector P=Coach.Canopy(T,S*U);
                    return P-Y*(S*(.18+.26*FMath::Sin(PI*V)))-
                        Z*(.23+.46*Ease((T-9.63)/.37));
                },Alcantara);
            }
        }
        void Seams(FMesh& M) const
        {
            // Glovebox has an inset and a real handle below the trim seam.
            const double L=Audi?25.5:25.6,R=Audi?54.1:54.6;
            const double Z0=Audi?62.3:66.1,G0=Audi?68.4:72.45;
            for(int I=0;I<22;++I)
            {
                const double A=FMath::Lerp(L,R,I/22.),B=FMath::Lerp(L,R,(I+1)/22.);
                M.Line(Face(A,Z0+.48*Sq((A-L)/(R-L)),-.060),Face(B,Z0+.48*Sq((B-L)/(R-L)),-.060),
                    -X,.165,Seal);
                M.Line(Face(A,G0+.44*Sq((A-L)/(R-L)),-.074),Face(B,G0+.44*Sq((B-L)/(R-L)),-.074),
                    -X,.14,Stitch);
            }
            for(double U:{L,R}) M.Line(Face(U,Z0+.17,-.068),Face(U,G0-.53,-.068),-X,.167,Seal);
            M.Rod(Face(39.42,G0-1.22,-.12),Face(45.13,G0-1.22,-.14),.467,Seal,14,.80);
            M.Rod(Face(40.15,G0-1.0,-.41),Face(43.7,G0-1.0,-.39),.226,Satin,14,.66);
        }
    };

    inline void Dash(FMesh& M,const FCoachSkin& S)
    {
        const bool Audi=S.R8();
        const FDashSkin Face(S);
        const FDashSkin::FCavity Left{-62.0,Audi?6.35:5.71,Audi?3.56:6.06,Audi?76.95:84.48,Audi?4.8:2.},
            Right{62.2,Audi?6.32:6.14,Audi?3.37:6.01,Audi?77.02:84.92,Audi?4.8:2.},
            Centre{Audi?5.4:6.86,Audi?13.39:16.29,Audi?4.58:16.49,Audi?74.67:76.28,Audi?5.7:8.1};
        Face.CockpitTub(M);
        double Last=-Face.Half;
        for(const auto* Margin:{&Left,&Centre,&Right})
        {
            const double L=Margin->Mid-Margin->Half,H=Margin->Mid+Margin->Half;
            Face.Zone(M,Last,L);
            Face.Zone(M,L,H,Margin);
            Last=H;
        }
        Face.Zone(M,Last,Face.Half);
        Face.Louvres(M,Left.Mid,Left.Centre,Left.Half*.934,Left.Height*.930,.35,!Audi,Audi);
        Face.Louvres(M,Right.Mid,Right.Centre,Right.Half*.932,Right.Height*.932,.35,!Audi,Audi);

        const FVector C=GaugeCentre(S.Model);
        const double Z0=C.Z;
        // Keep the simulated dial contents in the original mount. Instead of
        // attaching a tube, the hood bends back into the soft upper pad.
        M.Loft({{C.X-1.84,Audi?15.10:16.98,Z0-6.85,Z0+7.48,C.Y},
            {C.X+.31,Audi?15.80:17.88,Z0-7.53,Z0+8.72,C.Y},
            {C.X+4.31,Audi?15.73:17.6,Z0-8.13,Z0+8.29,C.Y},
            {C.X+12.07,Audi?14.6:16.29,Z0-9.07,Z0+(Audi?6.69:5.68),C.Y},
            {C.X+17.57,Audi?11.23:13.19,Z0-9.65,Z0+(Audi?2.27:2.07),C.Y}},Hide,.57,34);
        M.Loft({{C.X-2.20,Audi?14.66:16.91,Z0-6.36,Z0+6.33,C.Y},
            {C.X-.95,Audi?15.02:17.23,Z0-6.89,Z0+6.96,C.Y}},Seal,.42,32);
        if(Audi)
        {
            M.Loft({{C.X-2.38,13.8,Z0-5.5,Z0+5.44,C.Y},
                {C.X-1.02,14.3,Z0-6.04,Z0+6.06,C.Y}},RoadScreen,.37,34);
            for(double Side:{-1.,1.})
            {
                const double U=C.Y+9.7*Side;
                for(int I=0;I<5;++I)
                    M.Line({C.X-2.45,U-1.8,Z0+2.42-.81*I},{C.X-2.45,U+1.64,Z0+2.42-.81*I},
                        -X,.139,I<2?Display:Seal);
            }
            Face.Louvres(M,Centre.Mid,Centre.Centre,Centre.Half*.951,Centre.Height*.927,.71,false,true);
            Face.Panel(M,-9.8,18.02,59.81,67.29,-.036,Seal,6.);
            for(int I=0;I<3;++I)
            {
                const double U=-3.72+I*7.56,V=63.61;
                const FVector P=Face.Face(U,V,-.08);
                M.Rod(P+X*.21,P-X*.38,2.29,Lower,25);
                M.Rod(P-X*.34,P-X*.55,2.09,FColor(110,114,119,135),25);
                M.Rod(P-X*.49,P-X*.66,1.88,Lower,25);
                ConsoleArt::Rotary(M,P-X*.697,1.92,I-1);
            }
        }
        else
        {
            GaugeBezel(M,{C.X-2.26,C.Y,Z0},5.21,true);
            GaugeBezel(M,{C.X-2.38,C.Y-10.2,Z0-.46},4.37,true);
            GaugeBezel(M,{C.X-2.37,C.Y+10.27,Z0-.28},3.6,true);
            // The centre stack is cut into the upper soft pad. One shallow
            // dark panel holds the touchscreen, slots and climate control.
            Face.Panel(M,-8.57,22.32,60.23,92.19,1.42,FColor(73,79,86,162),7.6);
            Face.Panel(M,-6.08,19.7,78.31,91.55,1.14,Seal,8.8);
            Face.Panel(M,-3.85,17.61,79.27,90.61,1.039,RoadScreen,8.9);
            // Tiny satin edge, not the pale outer monitor frame.
            for(double Sg:{-1.,1.})
            {
                const double U=6.86+Sg*13.4;
                M.Line(Face.Face(U,79.21,.92),Face.Face(U+Sg*.45,90.27,.91),-X,.36,Satin);
                for(int J=0;J<4;++J)
                    M.Line(Face.Face(U-.63,89.37-J*1.79,.86),Face.Face(U+.63,89.37-J*1.79,.86),
                        -X,.26,Seal);
                const FVector P=Face.Face(U,81.13,.96);
                M.Rod(P+X*.12,P-X*.58,.94,Seal,18);
                M.Rod(P-X*.40,P-X*.68,.72,Satin,18);
            }
            for(int J=0;J<25;++J)
            {
                const double A=PI*(-.72+J*.060),B=A+PI*.045;
                M.Line(Face.Face(6.86+4.51*FMath::Sin(A),85.29+4.1*FMath::Cos(A),.931),
                    Face.Face(6.86+4.51*FMath::Sin(B),85.29+4.1*FMath::Cos(B),.931),-X,.144,J<=19?ConsoleArt::Fog:ConsoleArt::Coral);
                for(double Sg:{-1.,1.}) if(J<5)
                    M.Line(Face.Face(6.86+Sg*5.51,88.15-1.22*J,.932),
                        Face.Face(6.86+Sg*(7.81+.56*Bell((J-2.)/1.2)),88.15-1.22*J,.932),-X,.132,J<3?ConsoleArt::Fog:ConsoleArt::Ocean);
            }
            const ConsoleArt::FPanel Page{M,Face.Face(6.86,84.51,.881)};
            Page.Mark("MFD",0.,1.89,1.23,ConsoleArt::Porcelain);
            Page.Mark("DRIVE",0.,-.08,.89,ConsoleArt::Fog);
            Page.Line(-2.43,-1.71,2.43,-1.71,.135,ConsoleArt::Ember);
            Face.Louvres(M,6.86,73.48,12.96,2.61,.76,false,false);
            M.Rod(Face.Face(6.86,71.32,.75),Face.Face(6.86,75.59,.75),.283,Seal,10);
            Face.Panel(M,-6.88,20.66,62.67,69.32,1.31,Seal,6.4);
            for(double Sign:{-1.,1.}) {
                const FVector P=Face.Face(6.86+Sign*10.77,65.36,1.12);
                M.Rod(P+X*.53,P-X*.55,2.03,Lower,24);
                M.Rod(P-X*.18,P-X*.61,1.83,Satin,24);
                M.Rod(P-X*.49,P-X*.64,1.69,Seal,24);
                ConsoleArt::Rotary(M,P-X*.667,1.73,Sign<0.?-1:1);
            }
            for(int K=0;K<10;++K)
            {
                const double U=K%5-2.,V=64.05+(K/5)*2.18;
                Face.Panel(M,6.86+U*2.79-.86,6.86+U*2.79+.86,V-.44,V+.44,.83,Lower,4.2);
                M.Line(Face.Face(6.86+U*2.79-.46,V+.07,.801),
                    Face.Face(6.86+U*2.79+.44,V+.07,.801),-X,.125,Stitch);
            }
        }
        Face.Seams(M);
        const FVector Wheel=HeroDriverRig(S.Model).Grip;
        M.Rod(Wheel+X*27.63+Z*1.89,Wheel+X*.13+Z*.18,4.43,Lower,22,.81);
        M.Rod(Wheel+X*12.24,Wheel+X*3.93,3.74,Seal,19,.85);
    }

    inline void Tunnel(FMesh& M,bool R8)
    {
        const double C=R8?0.:4.7,Start=R8?-74.:-89.;
        M.Loft({{Start,11.8,21.3,41.5,C},{-47.2,14.7,20.1,48.8,C},{-18.7,14.1,18.1,48.9,C},
            {6.35,12.8,17.8,50.4,C},{30.7,13.9,19.4,55.8,C},{55.3,R8?12.16:17.5,19.5,60.3,C}},
            Lower,.55,38);
        M.Loft({{-60.,10.45,40.3,49.35,C},{-36.,10.82,44.8,51.1,C},{-19.,10.2,45.0,50.9,C}},
            R8?Alcantara:Hide,.45,30);
        M.Loft({{-14.2,10.43,45.2,49.67,C},{-.35,10.17,47.2,51.42,C},{17.6,11.05,49.5,55.08,C},
            {28.4,10.3,51.8,56.71,C}},R8?Carbon:Satin,.49,30);
        const double X0=R8?15.7:18.1;
        M.Loft({{X0-4.7,4.27,49.3,54.73,C},{X0-.31,4.48,49.2,56.16,C},{X0+4.1,3.96,49.7,55.66,C}},
            Seal,.72,24);
        M.Rod({X0,C,53.9},{X0-2.,C,R8?61.43:62.75},1.65,Satin,16,.85);
        ConsoleArt::SelectorBoot(M,{X0-.17,C,55.34},{X0-1.48,C,59.58},4.21,R8?Stitch:Chrome);
        M.Oval({X0-2.04,C,R8?61.91:63.12},R8?FVector(3.61,2.91,2.26):FVector(2.84,2.56,3.17),Hide,22);
        // Trim frames following the ramp; connect them back into the
        // forward stack, keeping the MMI dial and selector gate clear.
        for(double Sign:{-1.,1.})
        {
            const auto Edge=[&](double T){
                return FVector(-15.6+46.8*T,C+Sign*(9.52+.43*T),49.18+7.35*T+.32*Sq(T));
            };
            for(int K=0;K<15;++K)
                M.Rod(Edge(K/15.),Edge((K+1.)/15.),.28,Satin,6);
        }
        M.Rod({-.85,C,51.39},{-.85,C,52.83},2.81,Satin,30,.98);
        M.Rod({-.85,C,52.83},{-.85,C,53.10},2.47,Seal,30,.98);
        if(!R8) {
            M.Rod({-36.,C+7.71,47.5},{-14.56,C+8.32,53.9},1.91,Seal,18,.80);
            M.Rod({-24.73,C+8.01,50.82},{-13.16,C+8.36,54.0},2.08,Hide,18,.76);
        }
        for(double S:{-1.,1.}) for(int J=0;J<3;++J)
        {
            const double Y0=C+S*(J<2?7.31:6.71);
            const double X1=R8?-4.22+J*4.45:1.11+J*4.08;
            M.Oval({X1,Y0,51.31+J*.54},{1.43,1.2,.57},Seal,14);
        }
    }

    inline void Cabin(FMesh& M,const FCoachSkin& Skin)
    {
        const bool R8=Skin.R8();
        const double Y0=R8?36.2:38.;
        M.Loft({{R8?-93.:-141.,67.,15.6,20.4},{-51.,70.,14.3,21.3},{-20.,70.4,14.3,21.6},
            {47.,70.4,14.3,21.7},{75.,64.5,15.25,22.3},{96.,62.5,17.1,27.2}},Lower,.79,30);
        for(double S:{-1.,1.}) {
            M.Loft({{-43.,18.3,20.91,22.35,S*Y0},{0.,19.1,21.1,22.43,S*Y0},{61.7,19.1,21.0,23.3,S*Y0}},
                Alcantara,.68,24);
            FrontChair(M,S*Y0,!R8);
        }
        RearRoom(M,R8);
        Doors(M,Skin);
        Dash(M,Skin);
        Tunnel(M,R8);
        // Both road trims use a dual-clutch transmission. One fixed
        // footrest on the left and two tread plates, not three upright sticks.
        const auto Tread=[&](FVector Centre,double HalfW,double HalfH,double Cant,
            bool Fixed,FColor Finish,int32 Flutes)
        {
            const auto Point=[&](double U,double V,double D){
                return Centre+FVector(Cant*V+D,U,V);
            };
            M.Skin(5,24,[&](int J,double A){
                constexpr double Scale[]={.894,.991,1.,.984,.926};
                constexpr double D[]={-.29,-.12,.16,.57,.91};
                return Point(Scale[J]*HalfW*FMesh::Round(FMath::Cos(A),.53),
                    Scale[J]*HalfH*FMesh::Round(FMath::Sin(A),.58),D[J]);
            },Finish);
            const FVector Normal=(-X+Z*Cant).GetSafeNormal();
            for(int J=0;J<Flutes;++J)
            {
                const double V=HalfH*(.73-1.46*J/FMath::Max(1,Flutes-1));
                M.Line(Point(-HalfW*.727,V,-.333),Point(HalfW*.727,V,-.333),Normal,
                    J%3==0?.55:.39,Seal);
            }
            // Offset brackets are behind the player-facing tread plate.
            // The floor-mounted accelerator/footrest and the hanging
            // brake have different attachment points, all below the cowl.
            if(Fixed) {
                const double Toe=Point(0.,-HalfH,.37).X;
                M.Loft({{Toe,HalfW*.72,Centre.Z-HalfH-.77,Centre.Z-HalfH+1.64,Centre.Y},
                    {Toe+7.07,HalfW*.72,Centre.Z-HalfH-.65,Centre.Z-HalfH+2.02,Centre.Y}},
                    Lower,.55,14);
            } else {
                const FVector Pivot=Point(0.,HalfH+7.76,6.1);
                M.Rod(Point(0.,.49*HalfH,.59),Pivot,HalfW*.27,Lower,12,.70);
                M.Rod(Pivot,Pivot+Z*12.73-X*1.8,HalfW*.25,Lower,12,1.31);
                M.Rod(Pivot+Z*10.38-Y*2.14-X*1.50,Pivot+Z*10.38+Y*2.14-X*1.50,1.62,Seal,14);
            }
        };
        // Relative placement from the LHD cockpit images. The lower edge
        // of the dead pedal ends in the mat; the footplates stay separated.
        Tread({76.1,-Y0-20.7,34.0},R8?4.02:4.33,11.90,.38,true,Satin,10);
        Tread({72.9,-Y0-2.82,32.97},R8?4.52:4.31,R8?4.15:3.86,.31,false,Satin,5);
        Tread({74.9,-Y0+9.10,31.1},R8?2.77:2.75,8.26,.37,true,Satin,8);
        const FHeroDriverPose Rig=HeroDriverRig(Skin.Model);
        const FVector Head=Rig.Helmet;
        M.Oval(Head+FVector(-8.55,0.,-32.7),{9.2,14.7,18.1},Fabric,26);
        M.Rod(Head-Z*19.3-X*1.02,Head-Z*2.74,5.62,Seal,18);
        M.Line(Head+FVector(-.97,-16.35,-21.7),Head+FVector(2.67,13.52,-49.2),X+Z*.14,4.25,Hide);
        for(double Sign:{-1.,1.})
        {
            // Continue from the seat cushion through a bent knee and
            // tapered lower leg into an actual shoe at the respective pedal.
            // These are parked poses; not a second throttle animation.
            const double Pelvis=-Y0+Sign*8.25, Knee=-Y0+Sign*10.74;
            const double Shoe=-Y0+(Sign<0.?-20.7:9.10);
            const double L=R8?0.:2.1;
            M.Loft({{-43.,6.9,34.,Head.Z-38.3,Pelvis},{-30.,9.25,33.,51.+L,Pelvis},
                {-5.,7.4,36.8,52.5+L,Knee},{11.9,6.33,39.5,52.0+L,Knee},
                {19.4,5.78,38.9,50.5+L,Knee},{23.1,5.47,37.3,47.2+L,Knee},
                {49.,4.8,24.1,34.4,FMath::Lerp(Knee,Shoe,.68)},
                {57.,4.25,22.3,30.5,Shoe}},Fabric,.81,14);
            M.Loft({{53.,3.41,21.,30.,Shoe},{56.8,4.32,20.2,31.5,Shoe},
                {65.7,4.66,21.,32.65,Shoe},{72.1,4.48,26.2,35.35,Shoe},
                {73.66,3.41,29.,34.1,Shoe}},Hide,.76,16);
            M.Rod({57.2,Shoe,20.17},{70.71,Shoe,27.76},3.83,Seal,12,.26);

            // The seat-side shoulder starts inside the torso volume.
            // End at the same fulcrum used by the replay forearm, not near
            // the hip with an air gap. The rounded elbow covers the small
            // crease as the wrist rotates around the wheel.
            const FVector Shoulder=Head+FVector(-5.65,Sign*11.85,-26.75);
            const FVector Elbow=Rig.Elbow+Y*(Sign*Rig.ElbowSpan);
            const FVector Axis=(Elbow-Shoulder).GetSafeNormal();
            const FVector Lateral=FVector::CrossProduct(Z,Axis).GetSafeNormal();
            const FVector Up=FVector::CrossProduct(Axis,Lateral);
            M.Skin(9,24,[&](int J,double A){
                const double T=J/8.,B=FMath::Sin(PI*T);
                const FVector Centre=FMath::Lerp(Shoulder,Elbow,T)+B*(Z*.94+Y*(Sign*.85));
                const double W=FMath::Lerp(5.48,4.82,T)+.22*B;
                const double H=FMath::Lerp(5.36,4.77,T)+.17*B;
                return Centre+Lateral*(W*FMath::Cos(A))+Up*(H*FMath::Sin(A));
            },Fabric);
            M.Oval(Elbow,{4.69,4.88,4.75},Fabric,22);
        }
    }

    inline void EngineGlassBay(FMesh& M)
    {
        M.Loft({{-167.,52.,35.,56.9},{-143.,61.,34.5,59.2},{-105.,58.9,33.8,61.3},
            {-88.,59.7,36.8,64.4}},Lower,.49,32);
        for(double S:{-1.,1.})
        {
            M.Loft({{-144.,10.7,58.25,68.55,S*22.3},{-118.6,12.41,60.6,72.54,S*22.3},
                {-98.8,11.4,62.9,73.72,S*22.3}},Carbon,.56,28);
            for(int J=0;J<5;++J) {
                const double A=-137.4+J*7.72,H=70.35+J*.81;
                M.Rod({A,S*16.6,H-.41},{A-1.63,S*28.35,H-.69},1.85,Satin,15,.77);
            }
            M.Rod({-150.,S*49.1,66.87},{-103.,-S*38.6,76.03},2.40,Chrome,16,.87);
            M.Oval({-154.2,S*36.8,66.2},{7.64,8.76,3.1},Seal,26);
        }
        M.Loft({{-140.,9.55,58.7,69.4},{-110.,11.7,63.0,74.52},{-96.,8.7,63.5,75.4}},Satin,.51,28);
    }
}

inline FMesh HeroSteering(HeroRoadModel Model)
{
    using namespace HeroRoad;
    const bool R8=Model==HeroRoadModel::R8;
    FMesh M;
    M.Skin(76,17,[&](int J,double Coil){
        const double A=2.*PI*J/75.,U=FMath::Cos(A),V=FMath::Sin(A);
        const double Z0=R8?FMath::Max(-14.8,17.3*V):17.18*V;
        const double R=1.52+.194*Bell(V/.44);
        const double B=R*FMath::Cos(Coil);
        return FVector(-.75+R*FMath::Sin(Coil),U*(16.25+B),Z0+V*B);
    },R8?Alcantara:Hide,false);
    M.Rod({4.6,0.,0.},{-1.9,0.,0.},6.48,Seal,32,.90);
    if(R8) {
        M.Oval({-3.20,0.,.79},{2.74,6.73,6.69},Lower,32);
        // Brow, perforated horn surround and paired thumb rolls are
        // attached to this steering mesh, never a second fixed dash.
        M.Patch(4,48,[&](int J,int K){
            const double A=PI*K/24.;
            const double W[]={.891,.912,.933,.96};
            const double Front[]={-4.38,-4.41,-4.27,-3.91};
            return FVector(Front[J],6.73*W[J]*FMath::Cos(A),.79+6.69*W[J]*FMath::Sin(A));
        },Satin,true);
        M.Rod({-5.61,0.,.79},{-5.97,0.,.79},2.05,Seal,24,.99);
        for(double S:{-1.,1.}) {
            M.Rod({-1.60,S*3.96,-2.96},{-.36,S*4.71,-13.98},1.31,Satin,10,.54);
            M.Rod({-1.76,S*5.46,0.},{-.69,S*14.93,.70},2.01,Lower,15,.63);
            M.Rod({-.12,S*8.11,2.0},{3.54,S*11.44,5.57},1.16,Satin,11,.63);
            M.Loft({{-3.53,2.96,-1.81,1.96,9.12*S},{-3.34,3.31,-2.22,2.25,9.12*S},
                {-.41,3.03,-1.88,2.18,9.12*S}},Seal,.54,16);
            M.Rod({-3.48,S*8.04,.15},{-3.48,S*10.08,.15},.68,Satin,16);
            M.Rod({-1.4,S*8.41,-.85},{-.82,S*8.41,-5.3},1.46,Lower,10);
            M.Rod({-.50,S*8.41,-5.3},{-2.57,S*8.41,-5.3},1.9,Satin,20);
            M.Rod({-2.55,S*8.41,-5.3},{-2.77,S*8.41,-5.3},1.52,S>0.?RedOff:Seal,20);
            for(int K=0;K<5;++K) {
                const double C=S*(8.25+K*.371);
                M.Line({-4.16,C,-.22},{-4.16,C,.51},-X,.083,Seal);
            }
            for(int K=0;K<3;++K)
                M.Line({-3.56,S*(7.31+K*1.67),1.25},{-3.57,S*(7.89+K*1.67),1.23},-X,.21,Chrome);
        }
        M.Rod({-.7,-4.6,-13.04},{-.70,4.6,-13.04},1.24,Satin,12,.60);
    } else {
        M.Oval({-3.1,0.,.69},{2.84,6.43,5.85},Lower,30);
        for(double S:{-1.,1.}) {
            M.Rod({-1.44,S*4.64,-.78},{-.63,S*14.95,.81},2.40,Seal,18,.71);
            M.Rod({-1.03,S*4.66,-3.03},{-.14,S*2.75,-14.92},1.93,Satin,14,.56);
            M.Rod({.54,S*7.81,1.69},{3.90,S*10.65,6.33},.95,Chrome,12,.64);
            for(int I=0;I<2;++I) for(int K=0;K<3;++K) {
                const double Y1=S*(7.2+K*1.61),Z1=.15+1.49*I;
                M.Loft({{-3.81,.57,Z1-.32,Z1+.32,Y1},{-3.69,.69,Z1-.44,Z1+.44,Y1},
                    {-2.33,.71,Z1-.46,Z1+.46,Y1}},Lower,.53,10);
                M.Line({-3.84,Y1-.22,Z1},{-3.84,Y1+.22,Z1},-X,.12,Satin);
            }
        }
    }
    const double Hub=R8?.79:.69;
    M.Patch(3,32,[&](int J,int K){
        const double A=PI*K/16.,R=1.984+.105*J;
        return FVector(-5.976+.113*J,R*FMath::Cos(A),Hub+R*FMath::Sin(A));
    },R8?Chrome:Satin,true);
    for(double S:{-1.,1.}) {
        M.Line({-5.99,S*.12,Hub-1.02},{-5.99,S*1.2,Hub+.64},-X,.37,R8?Satin:RedOff);
        M.Line({-5.99,S*.52,Hub+.58},{-5.99,S*1.26,Hub+.58},-X,.25,Chrome);
    }
    // The wrist cuff at (-5.83,+/-16.28,0) is exactly where the app's
    // steering-linked forearm ends. Wrap the fingers onto the rim, not the air.
    for(double S:{-1.,1.})
    {
        M.Loft({{-7.05,2.76,-2.88,2.62,16.28*S},{-5.57,3.19,-3.38,3.37,16.42*S},
            {-3.13,2.60,-3.64,3.38,16.48*S},{-.7,1.88,-2.86,2.88,17.53*S}},
            Fabric,.69,20);
        for(int I=0;I<4;++I)
            M.Skin(11,9,[&](int J,double A){
                const double T=-1.12+.273*J;
                const double R=2.50+.67*FMath::Cos(A);
                return FVector(-.36+R*FMath::Sin(T),S*(16.48+R*FMath::Cos(T)),2.86-I*1.79+.73*FMath::Sin(A));
            },Fabric);
        M.Rod({-4.0,15.41*S,-1.16},{-2.69,13.1*S,2.57},1.27,Fabric,15);
    }
    return M;
}
inline FMesh HeroReadout(int32 Gear,int32 RPMBand,HeroRoadModel Model)
{
    using namespace HeroRoad;
    FMesh M;
    const FVector C=GaugeCentre(Model);
    const bool R8=Model==HeroRoadModel::R8;
    const int32 Bits[]={63,6,91,79,102,109,125,7,127,111};
    const int BitsOn=Bits[FMath::Clamp(Gear,0,9)];
    const auto At=[&](double Y0,double Z0) {return C+FVector(R8?-2.47:-2.92,Y0,Z0);};
    const auto Segment=[&](int Bit,double A,double B,double D,double E){
        M.Line(At(A,B),At(D,E),-X,.27,BitsOn&Bit?LampWhite:RoadScreen);
    };
    Segment(1,-.95,1.89,.97,1.89);Segment(2,.97,1.89,.97,0.);Segment(4,.97,0.,.97,-1.89);
    Segment(8,.97,-1.89,-.95,-1.89);Segment(16,-.95,-1.89,-.95,0.);
    Segment(32,-.95,0.,-.95,1.89);Segment(64,-.95,0.,.97,0.);
    const double L=-.724,R=.724;
    if(R8)
    {
        for(int J=0;J<23;++J)
        {
            const double T=PI*FMath::Lerp(L,R,J/22.);
            M.Line(At(6.35*FMath::Sin(T),4.63*FMath::Cos(T)),At(5.4*FMath::Sin(T),3.83*FMath::Cos(T)),
                -X,J%4==0?.29:.21, J>=19?RedOff:J*18<23*RPMBand?Display:Chrome);
        }
    }
    else
    {
        const double T=PI*FMath::Lerp(L,R,FMath::Clamp(RPMBand,0,18)/18.);
        const FVector D(0.,FMath::Sin(T),FMath::Cos(T));
        M.Line(At(0.,0.)+D*1.91,At(0.,0.)+D*4.66,-X,.18,BrightRed);
    }
    return M;
}
