#pragma once
namespace HeroRoad
{
    enum class EPort { Mesh, Vent, MainLamp, RunningCells, TailStrip, TailRing, R8Tailpipe, GtrTailpipes, Diffuser, Plate };
    struct FPort
    {
        EPort Type;
        double Low,High,Tilt,Shape;
    };

    struct FCoachEnds
    {
        const FCoachSkin& Skin;
        FMesh& M;
        FMesh& Stop;
        FOpticalHardware& Lamps;
        FVector& Plate;
        explicit FCoachEnds(const FCoachSkin& A,FMesh& B,FMesh& C,FOpticalHardware& D,FVector& E):
            Skin(A),M(B),Stop(C),Lamps(D),Plate(E){}
        static FVector2D Bounds(FPort P,double S)
        {
            // The two sides end in a real rounded tangent. Shape=2 is
            // circular, 4-12 is the faceted radiator/vent with a round corner.
            const double U=2.*S-1.;
            const double H=(P.High-P.Low)*.5;
            const double C=(P.High+P.Low)*.5+P.Tilt*U;
            const double R=FMath::Pow(FMath::Max(.00002,1.-FMath::Pow(FMath::Abs(U),P.Shape)),1./P.Shape);
            return {C-H*R,C+H*R};
        }
        using Ports=std::initializer_list<FPort>;
        void Zone(bool Front,double Left,double Right,Ports Interiors,FColor Paint,double Floor=0.,double Cap=1.)
        {
            const int32 W=FMath::Clamp(int32(FMath::Abs(Right-Left)*49.)+1,12,51);
            constexpr int32 H=12;
            const double Dir=Front?1.:-1.;
            if(Interiors.size()==0) {
                M.Patch(H,W,[&](int J,int K){
                    return Skin.Face(Front,FMath::Lerp(Left,Right,(Dir>0.?K:W-1-K)/double(W-1)),FMath::Lerp(Floor,Cap,J/double(H-1)));
                },Paint);
                return;
            }
            double FromP=Floor;
            const FPort* Last=nullptr;
            for(const FPort& P:Interiors)
            {
                const double From=FromP;
                M.Patch(H,W,[&](int J,int K){
                    const double S=(Dir>0.?K:W-1-K)/double(W-1);
                    const double Low=Last?Bounds(*Last,S).Y:From;
                    const double High=Bounds(P,S).X;
                    return Skin.Face(Front,FMath::Lerp(Left,Right,S),FMath::Lerp(Low,High,J/double(H-1)));
                },Paint);
                Cut(Front,Left,Right,P,W);
                FromP=P.High;
                Last=&P;
            }
            M.Patch(H,W,[&](int J,int K){
                const double S=(Dir>0.?K:W-1-K)/double(W-1);
                return Skin.Face(Front,FMath::Lerp(Left,Right,S),FMath::Lerp(Bounds(*Last,S).Y,Cap,J/double(H-1)));
            },Paint);
        }

        void Cut(bool Front,double Left,double Right,FPort P,int32 Steps)
        {
            const double Dir=Front?1.:-1.;
            const double Mid=.5*(Left+Right);
            const auto Pnt=[&](double Q,double T,double D,double Inlay=1.){
                const FVector2D B=Bounds(P,Q);
                const double U=FMath::Lerp(Left,Right,Q);
                const double V=FMath::Lerp(B.X,B.Y,T);
                return Skin.Face(Front,FMath::Lerp(Mid,U,Inlay),FMath::Lerp(.5*(P.Low+P.High),V,Inlay),D);
            };
            const bool Head=P.Type==EPort::MainLamp;
            const bool DRL=P.Type==EPort::RunningCells;
            const bool Tail=P.Type==EPort::TailStrip || P.Type==EPort::TailRing;
            const bool Twin=P.Type==EPort::GtrTailpipes;
            const bool Outlet=P.Type==EPort::R8Tailpipe||Twin;
            const bool License=P.Type==EPort::Plate;
            const double Depth=Head?(Skin.R8()?8.6:8.95):Tail?4.55:DRL?3.76:Outlet?11.75:License?2.48:17.7;
            const int32 Edge=2*Steps;
            M.Patch(5,Edge,[&](int J,int K){
                // Start from the two curve segments sampled by the outer
                // skin. Using its exact edge avoids teeth along the lens.
                const double A=(Dir>0.?1.:-1.)*K;
                const int32 K0=(int32(A)+Edge)%Edge;
                const bool Top=K0>=Edge/2;
                const int D0=Top?(Edge-1-K0):K0;
                const double T=D0/(Edge*.5-1.);
                constexpr double Ratio[]={1.,.998,.968,.875,.847};
                constexpr double Step[]={0.,.057,.115,.40,1.};
                return Pnt(T,Top?1.:0.,Depth*Step[J],Ratio[J]);
            },Outlet?Satin:Seal,true);
            // Discrete openings are cavities, not dark decals. Back panels
            // are at their real depth; reflective hardware can sit in front.
            const auto Fill=[&](FMesh& Into,double D,double Scale,FColor Tone){
                Into.Patch(7,Steps,[&](int J,int K){
                    return Pnt((Front?K:Steps-1-K)/double(Steps-1),J/6.,D,Scale);
                },Tone);
            };
            Fill(M,Depth, .847,License?Lower:(Outlet?Black:Inlet));
            if(Head)
            {
                const int32 Cells=Skin.R8()?2:4;
                for(int K=0;K<Cells;++K)
                {
                    const double Q=.27+K*(Skin.R8()?.36:.158);
                    const bool Primary=K==0||K==Cells-1;
                    const FVector C=Pnt(Q,Primary?.53:.48,Skin.R8()?4.30:4.45,.90);
                    const FVector A=(X*Dir+Y*(Mid*.49)+Z*(Skin.R8()?.21:.34)).GetSafeNormal();
                    Lamps.Projector(M,C,A,Skin.R8()?(Primary?2.69:1.76):(Primary?2.32:1.25));
                    M.Line(C-Z*2.6-Y*2.7,C-Z*1.45+Y*2.32,Dir*X,.29,Chrome);
                }
                // Audi's hard contour and Nissan's swept upper light blade
                // are structural light guides under the external cover.
                if(Skin.R8())
                {
                    // Facelift: bright angular eyebrow over the projector
                    // pockets, with a turned-down end at the Singleframe.
                    // These are silver-backed passive light guides; the
                    // headlight does not become a daytime point source.
                    const auto Blade=[&](double U,double V,double D){
                        return Pnt(Mid>0.?U:1.-U,V,D,.949);
                    };
                    const auto GuideEdge=[&](double U){
                        return .72+.134*Ease((U-.225)/.405)-.065*Ease((U-.774)/.226);
                    };
                    for(int K=0;K<32;++K)
                    {
                        const double A=.116+.78*K/32.,B=.116+.78*(K+1)/32.;
                        Lamps.Reflectors.Line(Blade(A,GuideEdge(A)-.037,1.90),Blade(B,GuideEdge(B)-.037,1.90),X,1.04,Satin);
                        M.Line(Blade(A,GuideEdge(A)+.024,1.72),Blade(B,GuideEdge(B)+.024,1.72),X,.639,LampWhite);
                    }
                    for(int K=0;K<9;++K)
                    {
                        const double A=K/9.,B=(K+1)/9.;
                        const auto Pt=[&](double T){return Blade(.115+.061*T,.735-.313*T,1.72+.33*T);};
                        M.Line(Pt(A),Pt(B),X,.617,LampWhite);
                    }
                    for(int K=0;K<13;++K)
                    {
                        const double U=.290+.045*K;
                        Lamps.Reflectors.Line(Blade(U,.371,2.11),Blade(U+.018,.62,2.45),X,.32,Satin);
                    }
                }
                else for(int K=0;K<42;++K)
                {
                    const double S0=.097+.806*K/42.,S1=.097+.806*(K+1)/42.;
                    M.Line(Pnt(S0,.81,2.26,.94),Pnt(S1,.81,2.26,.94),X,.49,LampWhite);
                }
                Fill(Lamps.Polycarbonate,.39,.977,Ice);
                return;
            }
            if(DRL) {
                for(int J=0;J<2;++J) for(int K=0;K<3;++K)
                {
                    const double S=.24+.26*K+.068*(J-.5);
                    const FVector C=Pnt(S,.32+.38*J,1.56,.92);
                    M.Loft({{C.X-.98,.93,C.Z-.51,C.Z+.51,C.Y},
                        {C.X-.39,1.73,C.Z-.57,C.Z+.56,C.Y},{C.X,1.72,C.Z-.41,C.Z+.40,C.Y}},LampWhite,.64,12);
                }
                Fill(Lamps.Polycarbonate,.33,.97,Ice);
                return;
            }
            if(P.Type==EPort::TailStrip)
            {
                const auto Bar=[&](FMesh& Mesh,FColor Tone,double D){
                    for(int I=0;I<40;++I) {
                        const double A=.038+.924*I/40.,B=.038+.924*(I+1)/40.;
                        Mesh.Line(Pnt(A,.62,D,.88),Pnt(B,.62,D,.88),-X,.84,Tone);
                        if(I%4==0 && I>0) Mesh.Line(Pnt(B,.59,D,.87),Pnt(B,.28,D+.15,.87),-X,.42,Tone);
                    }
                };
                Bar(M,RedOff,1.65);Bar(Stop,BrightRed,1.44);
                for(int I=0;I<9;++I) {
                    const double S=.15+.08*I;
                    M.Line(Pnt(S,.25,2.55,.86),Pnt(S+.045,.31,2.55,.86),-X,.54,I<4?DarkRed:Satin);
                }
                Fill(Lamps.Garnet,.30,.985,FColor(90,28,39,62));
                return;
            }
            if(P.Type==EPort::TailRing)
            {
                // Scale both axes in the bore. The inner and outer 2024 R35
                // lenses have different diameter and slightly different axes.
                constexpr int32 N=64;
                const auto PortCurve=[&](int K,double R,double D){
                    const double A=2.*PI*K/N;
                    const double Q=.5+.494*R*FMath::Cos(A);
                    const double V=.5+.488*R*FMath::Sin(A)/
                        FMath::Sqrt(FMath::Max(.002,1.-Sq(2.*Q-1.)));
                    return Pnt(Q,Sat(V),D,.952);
                };
                const auto Ring=[&](FMesh& Out,double D,FColor Tone){
                    Out.Patch(4,N,[&](int J,int K){
                        const double R[]={.97,.90,.75,.68},Z0[]={-.12,0.,.02,.23};
                        return PortCurve(-K,R[J],D+Z0[J]);
                    },Tone,true);
                };
                Ring(M,1.16,RedOff); Ring(Stop,.99,RedGlow);
                for(int K=0;K<20;++K)
                {
                    const double A=2.*PI*K/20.;
                    const double Q=.50+.24*FMath::Cos(A);
                    const double V=.5+.27*FMath::Sin(A);
                    if(FMath::Sin(A)<.21)
                        M.Line(Pnt(Q,V,2.4,.85),Pnt(Q+.025,V+.040,2.38,.85),-X,.37,
                            K%3==0?Satin:DarkRed);
                }
                Fill(Lamps.Garnet,.18,.982,FColor(108,41,52,58));
                return;
            }
            if(Outlet)
            {
                const int32 N=Twin?2:1;
                for(int I=0;I<N;++I)
                {
                    const FVector C=Pnt(N==1?.50:.28+.44*I,.46,4.51,.934);
                    const double Ry=Twin?6.0:11.8,Rz=Twin?5.38:7.2;
                    const auto Rim=[&](double H,double D,int K){
                        const double A=2.*PI*K/64.;
                        const double E=Twin?.95:.80;
                        return C+FVector(-D,-Ry*H*FMesh::Round(FMath::Cos(A),E),Rz*H*FMesh::Round(FMath::Sin(A),E));
                    };
                    Lamps.Reflectors.Patch(8,64,[&](int J,int K){
                        const double R[]={1.075,1.016,.994,.973,.883,.827,.812,.793};
                        const double Z0[]={-1.58,-.39,.0,.53,.69,.4,-.22,-5.4};
                        return Rim(R[J],Z0[J],K);
                    },Satin,true);
                    M.Patch(5,64,[&](int J,int K){return Rim(.80-.04*J,-4.13-J*.72,K);},Black,true);
                    M.Oval(C+X*7.83,{.28,Ry*.65,Rz*.65},Inlet,28);
                }
                return;
            }
            if(License)
            {
                const FVector C=Pnt(.5,.495,1.16,.94);
                // One small, shape-matched plate bed, not a cube attached
                // above the rear lights. The neutral RaceSpectator number is
                // marked on its face by the common registration renderer.
                M.Loft({{C.X-1.24,15.5,C.Z-6.0,C.Z+6.,0.},{C.X-.71,16.55,C.Z-6.56,C.Z+6.56,0.},
                    {C.X+.67,16.8,C.Z-6.70,C.Z+6.70,0.}},Bright,.42,30);
                Plate=C-X*1.32;
                return;
            }

            if(P.Type==EPort::Mesh)
            {
                const int32 NX=FMath::Max(3,int32(FMath::Abs(Right-Left)*34.));
                const int32 NY=(P.High-P.Low>.36)?8:4;
                for(int32 J=0;J<NY;++J) for(int32 K=0;K<NX;++K)
                {
                    const double U=(K+.5+.39*(J&1))/NX,V=(J+.50)/NY;
                    if(U>=.955||U<.041||V<.1||V>.91) continue;
                    const double A=.58/NX,B=.59/NY;
                    const auto At=[&](int H){
                        return Pnt(U+A*FMath::Cos(H*PI/3.),V+B*FMath::Sin(H*PI/3.),6.22,.875);
                    };
                    for(int H=0;H<6;++H) M.Line(At(H),At(H+1),Dir*X,Skin.R8()?.26:.19,Net);
                }
            }
            else if(P.Type==EPort::Diffuser || P.Type==EPort::Vent)
            {
                const int Count=P.Type==EPort::Vent?10:12;
                for(int K=0;K<Count;++K)
                {
                    const double U=.07+.86*K/(Count-1.);
                    const FVector A=Pnt(U,.205,5.70,.91),B=Pnt(U,.81,8.0,.92);
                    M.Rod(A,B,P.Type==EPort::Vent?.44:.51,Lower,8,.65);
                }
            }
        }

        void R8Front(FColor Paint)
        {
            // Low Singleframe, full-depth trapezoid side cooling, discrete
            // leading hood intakes, not the GT3's protruding splitter.
            constexpr double Split=.665;
            Zone(true,-.651,.651,{{EPort::Mesh,.056,.650,0.,6.1}},Paint,0.,Split);
            Zone(true,-.451,.451,{},Paint,Split,1.);
            for(double S:{-1.,1.}) {
                const auto R=[&](double L,double R0,Ports P,double A,double B){Zone(true,S>0.?L:-R0,S>0.?R0:-L,P,Paint,A,B);};
                R(.651,.690,{},0.,Split);
                R(.690,.991,{{EPort::Vent,.078,.534,-S*.065,4.5}},0.,Split);
                R(.991,1.,{},0.,Split);
                R(.451,.992,{{EPort::MainLamp,.718,.932,S*.045,3.5}},Split,1.);
                R(.992,1.,{},Split,1.);
                const double B=.23;
                for(int D=0;D<3;++D) {
                    auto G=[&](double U){return Skin.Deck(Skin.Front-4.05-D*.485,S*(B+(D-1)*.076+U));};
                    for(int I=0;I<8;++I) M.Line(G(-.033+I*.00825)+Z*.062,G(-.033+(I+1)*.00825)+Z*.062,Z,.67,Seal);
                }
            }
        }
        void GtrFront(FColor Paint)
        {
            Zone(true,-.618,.618,{{EPort::Mesh,.071,.491,0.,10.6},{EPort::Mesh,.625,.867,0.,8.0}},Paint);
            for(double S:{-1.,1.}) {
                const auto R=[&](double L,double R0,Ports P){Zone(true,S>0.?L:-R0,S>0.?R0:-L,P,Paint);};
                R(.618,.645,{});
                R(.645,.988,{{EPort::Vent,.090,.273,-S*.032,6.5},{EPort::RunningCells,.304,.517,-S*.025,5.9},
                    {EPort::MainLamp,.678,.920,S*.105,3.7}});
                R(.988,1.,{});
                M.Patch(6,20,[&](int J,int K){
                    const double T=(S>0.?K:19-K)/19.,W=.011+.019*Ease(T);
                    const double Q=157.+21.2*T;
                    return Skin.Deck(Q,S*(.403+.032*T+W*(J/2.5-1.)))+Z*.044;
                },Seal);
                for(int K=0;K<4;++K) {
                    const double Q=163.+K*3.43, V=.417+.004*K;
                    M.Line(Skin.Deck(Q,S*(V-.016))+Z*.061,Skin.Deck(Q,S*(V+.016))+Z*.061,Z,.31,Net);
                }
            }
        }
        void R8Rear(FColor Paint)
        {
            constexpr double Upper=.755,LowerEdge=.389;
            Zone(false,-.979,.979,{{EPort::Mesh,.398,.733,0.,8.9}},Paint,LowerEdge,Upper);
            Zone(false,-1.,-.979,{},Paint,LowerEdge,Upper);
            Zone(false,.979,1.,{},Paint,LowerEdge,Upper);
            const FVector C=Skin.Face(false,0.,.57,4.08);
            M.Loft({{C.X-.69,15.9,C.Z-6.41,C.Z+6.41,0.},{C.X-.21,17.25,C.Z-7.05,C.Z+7.05,0.},
                {C.X+.54,17.29,C.Z-7.12,C.Z+7.12,0.}},Bright,.39,32);
            Plate=C-X*.745;
            Zone(false,-.291,.291,{{EPort::Diffuser,.034,.311,0.,7.1}},Carbon,0.,LowerEdge);
            Zone(false,-.274,.274,{},Paint,Upper,1.);
            for(double S:{-1.,1.}) {
                const auto R=[&](double L,double R0,Ports P,FColor Tone,double A,double B){Zone(false,S>0.?L:-R0,S>0.?R0:-L,P,Tone,A,B);};
                R(.274,.980,{{EPort::TailStrip,.790,.973,-S*.017,7.45}},Paint,Upper,1.);
                R(.980,1.,{},Paint,Upper,1.);
                R(.291,.598,{},Carbon,0.,LowerEdge);
                R(.598,.967,{{EPort::R8Tailpipe,.04,.354,S*.026,4.6}},Carbon,0.,LowerEdge);
                R(.967,1.,{},Paint,0.,LowerEdge);
            }
        }
        void GtrRear(FColor Paint)
        {
            Zone(false,-.247,.247,{{EPort::Diffuser,.038,.289,0.,7.1}},Carbon,0.,.363);
            constexpr double Belt=.619;
            Zone(false,-.247,.247,{{EPort::Plate,.394,.598,0.,5.1}},Paint,.363,Belt);
            Zone(false,-.247,.247,{},Paint,Belt,1.);
            for(double S:{-1.,1.}) {
                const auto R=[&](double L,double R0,Ports P,double A,double B){Zone(false,S>0.?L:-R0,S>0.?R0:-L,P,Paint,A,B);};
                // The flush peak of the bumper divides the tail lamps and
                // lower valance without filling over the four tailpipes.
                Zone(false,S>0.?.247:-.546,S>0.?.546:-.247,{},Carbon,0.,.363);
                R(.247,.546,{},.363,Belt);
                Zone(false,S>0.?.546:-.973,S>0.?.973:-.546,{{EPort::GtrTailpipes,.032,.327,S*.021,5.8}},Carbon,0.,.363);
                R(.546,.973,{},.363,Belt);
                R(.973,1.,{},0.,Belt);
                R(.247,.402,{},Belt,1.);
                R(.402,.599,{{EPort::TailRing,.675,.903,0.,2.}},Belt,1.);
                R(.599,.614,{},Belt,1.);
                R(.614,.905,{{EPort::TailRing,.637,.953,S*.009,2.}},Belt,1.);
                R(.905,1.,{},Belt,1.);
                // The compound rear quarter returns into the bumper skin
                // under a narrow panel seam; not a cut across the actual ring.
                for(int I=0;I<26;++I)
                {
                    const auto A=[&](double T){
                        return Skin.Side(-179.-46.1*T,.478+.078*Ease(T),S)-Y*(S*.015)+Y*(S*.085);
                    };
                    M.Line(A(I/26.),A((I+1)/26.),S*Y,.117,Seal);
                }
                const auto Line=[&](double T){return Skin.Face(false,S*(.249+.734*T),.454-.037*Ease(T),-.059);};
                for(int I=0;I<28;++I) M.Line(Line(I/28.),Line((I+1)/28.),-X,.155,Seal);
            }
        }
    };

    inline void MirrorPods(const FCoachSkin& S0,FMesh& M,FColor Paint)
    {
        const bool R8=S0.R8();
        for(double S:{-1.,1.})
        {
            const double Q=R8?66.:70.;
            const auto A=S0.Deck(Q,S*.946);
            const FVector C=A+FVector(-4.2,S*(R8?6.65:8.8),R8?8.5:9.3);
            M.Loft({{A.X-5.6,1.75,A.Z-3.21,A.Z+2.61,A.Y},
                {A.X-1.15,3.46,A.Z-3.62,A.Z+3.61,A.Y},{A.X+6.15,1.96,A.Z-2.11,A.Z+1.76,A.Y}},Seal,.62,19);
            M.Rod(A-Y*S*.31,C+FVector(1.34,-S*5.9,-3.11),2.20,Seal,18,.78);
            constexpr int32 N=60;
            const auto Ring=[&](int I,double Ru,double D){
                const double T=S*2.*PI*I/N;
                const double U=FMesh::Round(FMath::Cos(T),R8?.73:.62)*Ru;
                const double V=FMesh::Round(FMath::Sin(T),R8?.76:.68)*Ru;
                return C+FVector(D-U*2.72,S*(R8?9.6:10.05)*U,(R8?4.98:5.47)*(V*(1.-.14*Sq((U+1.)*.5))+.15*U));
            };
            M.Patch(8,N,[&](int J,int K){
                const double R[]={.92,.995,1.,.969,.79,.60,.3,.05},
                    X0[]={-3.58,-2.64,-.96,1.37,3.66,5.02,5.83,6.15};
                return Ring(-K,R[J],X0[J]);
            },R8?Satin:Paint,true);
            M.Oval(C+X*6.,{.18,.80,.52},R8?Satin:Paint,16);
            M.Patch(5,N,[&](int J,int K){
                const double R[]={.92,.916,.868,.831,.804},X0[]={-3.58,-3.93,-4.08,-3.98,-3.63};
                return Ring(K,R[J],X0[J]);
            },Seal,true);
            const int32 First=M.P.Num();
            M.Patch(6,N,[&](int J,int K){
                const double R=.804*(1.-J/6.);
                return Ring(K,R,-3.87+.24*Sq(R/.804));
            },FColor(91,112,125,118),true);
            const int32 Pole=M.P.Num();
            M.Vertex(C-X*3.87,(-X-Y*(S*.27)).GetSafeNormal(),FColor(91,112,125,118));
            for(int K=0;K<N;++K) M.Tri(Pole,First+5*N+K,First+5*N+(K+1)%N);
        }
    }

    inline void TailWingAndFloor(const FCoachSkin& Skin,FMesh& M,FMesh& Stop,FColor Paint)
    {
        const bool R8=Skin.R8();
        const double X0=R8?-191.:-210.4,Half=R8?68.3:72.1,Z0=R8?93.1:114.2;
        const double Feet=R8?44.:58.;
        for(double S:{-1.,1.})
        {
            const auto A=Skin.Deck(X0+7.6,S*(Feet/Skin.Station(X0+7.6).W));
            const FVector B(X0-2.81,S*Feet,Z0-.78);
            M.Skin(6,24,[&](int J,double C){
                const double T=J/5.;
                const FVector P=FMath::Lerp(A-Z*.37,B,T);
                return P+FVector(3.72*FMath::Cos(C)*(1.-.42*T),1.53*FMath::Sin(C)*(1.-.20*T),0.);
            },R8?Carbon:Paint);
        }
        M.Skin(51,38,[&](int J,double A) {
            const double S=-1.+2.*J/50.;
            const double Chord=(R8?9.8:10.6)*(1.-.15*FMath::Pow(FMath::Abs(S),3.));
            return FVector(X0+(R8?2.28:-2.95)*S*S+Chord*FMath::Cos(A),Half*S,
                Z0+(.98-.83*Sq(S))*FMath::Sin(A)-1.84*FMath::Cos(A)+(R8?1.65:1.55)*Sq(S));
        },R8?Carbon:Paint);
        if(!R8)
        {
            const FVector A(X0-10.3,-20.3,Z0+.50),B(X0-10.3,20.3,Z0+.50);
            M.Line(A,B,-X,1.21,Seal);
            M.Line(A-X*.048,B-X*.048,-X,.71,RedOff);
            Stop.Line(A-X*.095,B-X*.095,-X,.69,RedGlow);
        }
        // Undertray starts under the vehicle and returns into the bumper.
        // Individually shaped strakes fade out into the rake, not a shelf.
        M.Skin(40,16,[&](int32 J,double A){
            const double U=-1.+2.*J/39.;
            return FVector(Skin.Rear+19.8+23.9*FMath::Cos(A)+5.2*Sq(U),U*(R8?71.5:74.8),
                16.5-4.9*FMath::Cos(A)+.82*FMath::Sin(A)+3.3*Sq(U));
        },Carbon);
        for(double U:{-.63,-.31,.31,.63})
        {
            const double Y0=U*(R8?67.:68.);
            M.Patch(5,24,[&](int J,int K){
                const double T=K/23.,V=J/4.;
                return FVector(FMath::Lerp(Skin.Rear-.83*Skin.P.RearExt,Skin.Rear+20.7,T),
                    Y0+(V-.5)*1.28+1.32*Sq(T)*U,
                    FMath::Lerp(11.04+4.15*Sq(T),17.8+3.44*Sq(T),V)+2.24*Sq(U));
            },Carbon);
        }
    }
}
