#pragma once
namespace HeroRoad
{
    enum class EPort { Mesh, Frame, Cooler, Curtain, UpperCore, LowerCore, Vent, HoodVent, MainLamp, BladeLamp, RunningCells, TailStrip, TailRing, R8Tailpipe, GtrTailpipes, Diffuser, Plate };
    struct FPort
    {
        EPort Type;
        double Low,High,Tilt,Shape;
        // For the polygonal grille and the light blade, not round lamps.
        double Shoulder=.0, Kick=.0;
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
            // A high-order grille superellipse sampled in X leaves a very
            // steep jump at each corner. Bound its slope and retain the
            // true rounded tangents on the Nissan optical bores.
            if(P.Type==EPort::Mesh)
            {
                // The R8 rear grille has upright ends with small corner radii.
                const double Corner=Sat((FMath::Abs(U)-.9)/.1);
                const double Radius=H*(.71+.29*FMath::Sqrt(1.-Corner*Corner));
                return {C-Radius,C+Radius};
            }
            const bool Grille=P.Type==EPort::Vent;
            const double R=Grille?
                1.-.986*FMath::Pow(FMath::Abs(U),P.Shape*2.27):
                FMath::Pow(FMath::Max(.00002,1.-FMath::Pow(FMath::Abs(U),P.Shape)),1./P.Shape);
            // Keep the long straight sections of the 4S facelift and
            // the two cooling duct knees. Their grille, light and recess
            // all use these same curves; an ellipse rounds off both corners.
            if(P.Type==EPort::Frame) return R8Measured::Span(R8Measured::Frame,FMath::Abs(U));
            if(P.Type==EPort::BladeLamp) return R8Measured::Span(R8Measured::Lamp,P.Tilt>0.?S:1.-S);
            if(P.Type==EPort::Cooler) return R8Measured::Span(R8Measured::Cooler,P.Tilt>0.?S:1.-S);
            if(P.Type==EPort::Curtain) return R8Measured::Span(R8Measured::Curtain,P.Tilt>0.?S:1.-S);
            if(P.Type==EPort::UpperCore)
            {
                const double Bevel=Ease((FMath::Abs(U)-.70)/.30);
                return {P.Low+.118*Bevel,P.High-.106*Bevel};
            }
            if(P.Type==EPort::LowerCore)
            {
                const double Side=FMath::Abs(U);
                const double Corner=Ease((Side-.86)/.14);
                return {P.Low-.082*Ease((Side-.38)/.34)+.09*Corner,
                        P.High+.036*Ease((Side-.42)/.45)-.055*Corner};
            }
            if(P.Type==EPort::RunningCells) return R35Measured::Span(R35Measured::Running,P.Tilt>0.?S:1.-S);
            if(P.Type==EPort::MainLamp) return R35Measured::Span(R35Measured::Lamp,P.Tilt>0.?S:1.-S);
            if(P.Type==EPort::HoodVent) return R35Measured::Span(R35Measured::HoodVent,P.Tilt>0.?S:1.-S);
            if(P.Type==EPort::Plate)
            {
                // A plate recess has short vertical sides, not two points.
                // Keep the curved lip and the bumper on the same contour.
                const double Corner=Sat((FMath::Abs(U)-.851)/.149);
                const double Radius=H*(.746+.254*FMath::Sqrt(1.-Corner*Corner));
                return {C-Radius,C+Radius};
            }
            const double End=Ease((FMath::Abs(U)-.698)/.302);
            // Corner bevels taper to the tip just like the port itself.
            // Without R the upper and lower boundaries crossed near H=0.
            return {C-R*(H-P.Shoulder*End),C+R*(H-P.Kick*End)};
        }
        using Ports=std::initializer_list<FPort>;
        void Zone(bool Front,double Left,double Right,Ports Interiors,FColor Paint,double Floor=0.,double Cap=1.)
        {
            const bool Ring=Interiors.size() && Interiors.begin()->Type==EPort::TailRing;
            const int32 W=Ring?33:FMath::Clamp(int32(FMath::Abs(Right-Left)*49.)+1,12,51);
            const int32 H=Ring?9:(Cap-Floor<.4?13:30);
            const auto Param=[&](int K){return .5-.5*FMath::Cos(PI*K/(W-1.));};
            const auto End=[&](double S,double V){return FVector(Front?Skin.Front:Skin.Rear,FMath::Lerp(Left,Right,S),V);};
            if(Interiors.size()==0) {
                Skin.Sheet(M,EPressFace::End,H,W,[&](int J,int K){
                    return End(Param(K),FMath::Lerp(Floor,Cap,J/double(H-1)));
                },Paint);
                return;
            }
            const FPort* Last=nullptr;
            for(const FPort& P:Interiors)
            {
                Skin.Sheet(M,EPressFace::End,H,W,[&](int J,int K){
                    const double S=Param(K);
                    const double Low=Last?Bounds(*Last,S).Y:Floor;
                    const double High=Bounds(P,S).X;
                    return End(S,FMath::Lerp(Low,High,J/double(H-1)));
                },Paint);
                Cut(Front,Left,Right,P,W);
                Last=&P;
            }
            Skin.Sheet(M,EPressFace::End,H,W,[&](int J,int K){
                const double S=Param(K);
                return End(S,FMath::Lerp(Bounds(*Last,S).Y,Cap,J/double(H-1)));
            },Paint);
        }

        // A front opening is measured in hundredths of the nose width
        // (one side). Stacked ducts can overlap laterally. At every station
        // keep the exact lower/upper edge of each port; adjacent spans share
        // these vertices, rather than meeting along independent UV grids.
        struct FMouth { int From,To; FPort Port; };
        struct FColumn
        {
            TArray<int32> Nodes;
            TArray<int> Low,High;
        };
        void PressNose(const TArray<FMouth>& Mouths,FColor Paint)
        {
            FColumn Prev;
            const double Cap=Skin.NoseBandTop();
            for(int I=-100;I<=100;++I)
            {
                FColumn Next;
                const double U=I*.01;
                const auto Add=[&](double V)
                {
                    const FVector Y1=Skin.NoseBand(FMath::Min(U+.001,1.),V)-Skin.NoseBand(FMath::Max(U-.001,-1.),V);
                    const FVector Z1=Skin.NoseBand(U,FMath::Min(V+.0013,Cap))-Skin.NoseBand(U,FMath::Max(V-.0013,0.));
                    Next.Nodes.Add(M.P.Num());
                    FVector P=Skin.NoseBand(U,V);
                    if(V==Cap&&I%4!=0)
                    {
                        // Mesh edge uses the same 25 chord spans as the
                        // bonnet cap, including atop the high R35 lamp.
                        const double A=FMath::Abs(U)*25.,K=int(A),S=FMath::Sign(U),Q=Skin.NoseBandDeckStart();
                        P=FMath::Lerp(Skin.Deck(Q,S*K/25.),Skin.Deck(Q,S*(K+1.)/25.),A-K);
                    }
                    FVector Normal=FVector::CrossProduct(Y1,Z1).GetSafeNormal();
                    if(Skin.R8()&&FMath::Abs(I)==100) Skin.R8WingEnd(U,V,P,Normal);
                    M.Vertex(P,Normal,Paint);
                };
                double Bottom=0.;
                const auto Fill=[&](double To)
                {
                    const int Spans=FMath::Abs(I)==100?FCoachSkin::SideRows:1+int((To-Bottom)*(FMath::Abs(I)>82?32.:22.));
                    for(int K=0;K<=Spans;++K) Add(FMath::Lerp(Bottom,To,K/double(Spans)));
                };
                for(const FMouth& P:Mouths)
                {
                    const bool Open=I>=P.From&&I<=P.To;
                    const bool Support=I==P.From-1||I==P.To+1;
                    if(!Open&&!Support) {Next.Low.Add(-1); Next.High.Add(-1); continue;}
                    const auto B=Bounds(P.Port,Sat((I-P.From)/double(P.To-P.From)));
                    Fill(B.X);
                    Next.Low.Add(Next.Nodes.Num()-1);
                    if(Support)
                    {
                        // Split the ordinary solid panel at both heights in
                        // the adjacent column. This closes the vertical end
                        // of a tall aperture without a fan of long slivers.
                        Bottom=B.X; Fill(B.Y);
                        Next.High.Add(Next.Nodes.Num()-1);
                    }
                    else Next.High.Add(Next.Nodes.Num());
                    Bottom=B.Y;
                }
                Fill(Cap);
                if(I>-100)
                {
                    int L=0,R=0;
                    // Join columns like a zipper. At an aperture endpoint the
                    // adjoining strip uses the lip's two exact edge vertices.
                    const auto JoinSpan=[&](int A,int B)
                    {
                        const auto& P=Prev.Nodes;
                        const auto& Q=Next.Nodes;
                        while(L<A||R<B)
                        {
                            const bool Advance=R==B||(L<A&&
                                (M.P[P[L+1]]-M.P[Q[R]]).SizeSquared()<=
                                (M.P[Q[R+1]]-M.P[P[L]]).SizeSquared());
                            M.Tri(P[L],Q[R],Advance?P[L+1]:Q[R+1]);
                            if(Advance) ++L; else ++R;
                        }
                    };
                    for(int K=0;K<Mouths.Num();++K) if(Prev.Low[K]>=0&&Next.Low[K]>=0)
                    {
                        JoinSpan(Prev.Low[K],Next.Low[K]);
                        const int PTop=Prev.High[K],NTop=Next.High[K];
                        if(PTop==L+1&&NTop==R+1) {L=PTop; R=NTop;}
                        else JoinSpan(PTop,NTop);
                    }
                    JoinSpan(Prev.Nodes.Num()-1,Next.Nodes.Num()-1);
                }
                Prev=MoveTemp(Next);
            }
            for(const FMouth& P:Mouths)
                Cut(true,P.From*.01,P.To*.01,P.Port,P.To-P.From+1);
        }

        void Cut(bool Front,double Left,double Right,FPort P,int32 Steps)
        {
            const double Dir=Front?1.:-1.;
            const double Mid=.5*(Left+Right);
            const auto Pnt=[&](double Q,double T,double D,double Inlay=1.){
                if(Front)
                {
                    // Recess relative to the local discrete edge. Moving
                    // towards one average height crosses the outer part of
                    // the tilted GT-R headlight and breaks the lens joint.
                    const double Q0=FMath::Lerp(.5,Q,Inlay);
                    const FVector2D C=Bounds(P,Q0);
                    return Skin.NoseBand(FMath::Lerp(Left,Right,Q0),
                        FMath::Lerp(C.X,C.Y,FMath::Lerp(.5,T,Inlay)),D);
                }
                const FVector2D B=Bounds(P,Q);
                const double U=FMath::Lerp(Left,Right,Q);
                const double V=FMath::Lerp(B.X,B.Y,T);
                const double X0=FMath::Lerp(Mid,U,Inlay),V0=FMath::Lerp(.5*(P.Low+P.High),V,Inlay);
                return Front?Skin.NoseBand(X0,V0,D):Skin.Face(false,X0,V0,D);
            };
            const bool Head=P.Type==EPort::MainLamp||P.Type==EPort::BladeLamp;
            const bool DRL=P.Type==EPort::RunningCells;
            const bool Tail=P.Type==EPort::TailStrip || P.Type==EPort::TailRing;
            const bool Twin=P.Type==EPort::GtrTailpipes;
            const bool Outlet=P.Type==EPort::R8Tailpipe||Twin;
            const bool License=P.Type==EPort::Plate;
            const bool Honey=Front && !Head && !DRL && P.Type!=EPort::Vent && P.Type!=EPort::HoodVent;
            const double Depth=Head?(Skin.R8()?8.6:8.95):Tail?4.55:DRL?3.76:Outlet?11.75:License?2.48:
                P.Type==EPort::HoodVent?5.48:P.Type==EPort::Vent&&Skin.R8()?4.66:P.Type==EPort::Curtain?5.72:17.7;
            const int32 Edge=2*Steps;
            M.Patch(5,Edge,[&](int J,int K){
                // Start from the two curve segments sampled by the outer
                // skin. Using its exact edge avoids teeth along the lens.
                const double A=(Dir>0.?1.:-1.)*K;
                const int32 K0=(int32(A)+Edge)%Edge;
                const bool Top=K0>=Edge/2;
                const int D0=Top?(Edge-1-K0):K0;
                const double T=Front?D0/(Edge*.5-1.):.5-.5*FMath::Cos(PI*D0/(Edge*.5-1.));
                constexpr double Ratio[]={1.,.998,.968,.875,.847};
                constexpr double Step[]={0.,.057,.115,.40,1.};
                return Pnt(T,Top?1.:0.,Depth*Step[J],Ratio[J]);
            },Outlet?Satin:Seal,true);
            // Discrete openings are cavities, not dark decals. Back panels
            // are at their real depth; reflective hardware can sit in front.
            const auto Fill=[&](FMesh& Into,double D,double Scale,FColor Tone,bool Seat=false){
                const auto Sample=[&](int J,int K){
                    const double Q=Front?K/(Steps-1.):.5-.5*FMath::Cos(PI*(Steps-1-K)/(Steps-1.));
                    const double Crown=(Head||Tail)&&D<.6?.47*4.*Q*(1.-Q)*4.*(J/6.)*(1.-J/6.):0.;
                    return Pnt(Q,J/6.,D-Crown,Scale);
                };
                if(!Seat) {Into.Patch(7,Steps,Sample,Tone);return;}
                // At either tip the reveal ends on a single chord. Bridge to
                // that exact edge, not a separately curved seven-point arc:
                // otherwise the radiator has daylight down its inner seam.
                const int32 Begin=Into.P.Num(),Width=Steps-2;
                Into.Patch(7,Width,[&](int J,int K){return Sample(J,K+1);},Tone);
                for(int End:{0,Steps-1})
                {
                    const int32 Adj=Begin+(End?Width-1:0),Tip=Into.P.Num();
                    Into.Vertex(Sample(0,End),Into.N[Adj],Tone);
                    Into.Vertex(Sample(6,End),Into.N[Adj+6*Width],Tone);
                    for(int J=0;J<6;++J)
                        Into.Tri(Adj+J*Width,Adj+(J+1)*Width,Tip+(J>=3?1:0));
                    Into.Tri(Tip,Tip+1,Adj+3*Width);
                }
            };
            Fill(M,Depth,.847,License?Lower:(Outlet?Black:Inlet),true);
            if(Head)
            {
                if(Skin.R8())
                {
                    // The factory front view shows one squared projector
                    // at the outer side and an inboard rectangular blade
                    // bank, rather than two round projector buttons.
                    const double Side=FMath::Sign(Mid);
                    const FVector2D UV=R8Measured::MainCell;
                    const FVector C=Skin.NoseBand(Side*UV.X,UV.Y,4.8);
                    const FVector Ax=(X+Y*Side*.095+Z*.072).GetSafeNormal();
                    const FVector Right0=FVector::CrossProduct(Z,Ax).GetSafeNormal();
                    const FVector Up0=FVector::CrossProduct(Ax,Right0);
                    const auto Box=[&](int K,double R,double D)
                    {
                        const double T=K*2.*PI/48.;
                        return C+Ax*D+R*(3.43*Right0*FMesh::Round(FMath::Cos(T),.48)
                            +2.79*Up0*FMesh::Round(FMath::Sin(T),.48));
                    };
                    M.Patch(4,48,[&](int J,int K){return Box(K,1.02-.037*J,-2.+.62*J);},Black,true);
                    Lamps.Reflectors.Patch(5,48,[&](int J,int K){
                        const double R[]={.939,.893,.85,.801,.65},D[]={-.083,.023,.061,-.041,-.596};
                        return Box(K,R[J],D[J]);
                    },Steel,true);
                    M.Patch(5,48,[&](int J,int K){
                        return Box(K,.642-.158*J,-.561+.16*J- .029*Sq(J-1.8));
                    },FColor(65,86,102,105),true);
                    const auto At=[&](double T,double Height,double Depth0)
                    {
                        return Pnt(Side>0.?T:1.-T,Height,Depth0,.944);
                    };
                    for(int K=0;K<10;++K)
                    {
                        const double T=.244+.032*K;
                        Lamps.Reflectors.Patch(5,4,[&](int J,int I){
                            return At(T+.024*I/3.,.246+.47*J/4.-.057*T,2.74+.35*Sq(2.*I/3.-1.));
                        },Satin);
                    }
                    for(int K=1;K<UE_ARRAY_COUNT(R8Measured::LowerGuide);++K)
                    {
                        const FVector2D A=R8Measured::LowerGuide[K-1],B=R8Measured::LowerGuide[K];
                        for(int J=0;J<4;++J)
                        {
                            const auto G=[&](double T){
                                const double F=Sat((100.*FMath::Lerp(A.X,B.X,T)-R8Measured::LampFrom)/
                                    (R8Measured::LampTo-R8Measured::LampFrom));
                                const double At0=Side>0.?F:1.-F;
                                const FVector2D E=Bounds(P,At0);
                                const double H=FMath::Clamp((FMath::Lerp(A.Y,B.Y,T)-E.X)/(E.Y-E.X),.11,.91);
                                return Pnt(At0,H,2.39,.962);
                            };
                            M.Line(G(J/4.),G((J+1.)/4.),Ax,.769,LampWhite);
                        }
                    }
                }
                else
                {
                    // Measured lower projector locations and the separate
                    // upper reflector and folding guide through the centre.
                    // No duplicate lenses on top of the clear cover.
                    const double Side=FMath::Sign(Mid);
                    for(int I=0;I<UE_ARRAY_COUNT(R35Measured::Projector);++I)
                    {
                        const FVector2D Q=R35Measured::Projector[I];
                        const double T=Sat((Q.X*100.-R35Measured::LampFrom)/
                            (R35Measured::LampTo-R35Measured::LampFrom));
                        const double At=Side>0.?T:1.-T;
                        const FVector2D Edge0=Bounds(P,At);
                        const double Height=FMath::Clamp((Q.Y-Edge0.X)/(Edge0.Y-Edge0.X),.20,.79);
                        const FVector C=Pnt(At,Height,4.52,.923);
                        // Production headlamps aim forward from an
                        // inclined housing; do not aim with the hood tangent.
                        const FVector Aim=(X+Y*(Side*.105)+Z*.124).GetSafeNormal();
                        Lamps.Projector(M,C,Aim,I==2?2.98:2.21);
                    }
                    for(int I=1;I<UE_ARRAY_COUNT(R35Measured::Guide);++I)
                    {
                        const FVector2D A=R35Measured::Guide[I-1],B=R35Measured::Guide[I];
                        for(int J=0;J<4;++J)
                        {
                            const double From=J/4.,To=(J+1.)/4.;
                            const auto G=[&](double T){
                                const double At0=Sat((100.*FMath::Lerp(A.X,B.X,T)-R35Measured::LampFrom)/
                                    (R35Measured::LampTo-R35Measured::LampFrom));
                                const double At=Side>0.?At0:1.-At0;
                                const FVector2D E0=Bounds(P,At);
                                const double H=FMath::Clamp((FMath::Lerp(A.Y,B.Y,T)-E0.X)/(E0.Y-E0.X),.08,.91);
                                return Pnt(At,H,2.4,.964);
                            };
                            M.Line(G(From),G(To),(X+.3*Z).GetSafeNormal(),.94,LampWhite);
                        }
                    }
                    Lamps.Reflectors.Patch(8,35,[&](int J,int K){
                        const double T=.269+.572*K/34.;
                        const double V=.613+.218*J/7. +.037*Ease((T-.624)/.27);
                        return Pnt(Side>0.?T:1.-T,V,2.98+.52*Sq(2.*K/34.-1.),.924);
                    },Satin);
                }
                Fill(Lamps.Polycarbonate,.39,.977,Ice);
                return;
            }
            if(DRL) {
                // Two-three-two hexagonal light pipes in a swept recess.
                for(int J=0;J<3;++J) for(int K=0;K<(J==1?3:2);++K)
                {
                    const double T=(J==1?.299:.40)+.2*K;
                    const FVector C=Pnt(Mid<0.?1.-T:T,.267+.233*J,1.58,.92);
                    M.Loft({{C.X-.58,1.25,C.Z-.73,C.Z+.73,C.Y},
                        {C.X-.35,1.74,C.Z-.725,C.Z+.725,C.Y},{C.X,1.59,C.Z-.60,C.Z+.60,C.Y}},LampWhite,.63,6);
                }
                Fill(Lamps.Polycarbonate,.33,.97,Ice);
                return;
            }
            if(P.Type==EPort::TailStrip)
            {
                const auto Bar=[&](FMesh& Mesh,FColor Tone,double D){
                    for(int I=0;I<40;++I) {
                        const double A=.038+.924*I/40.,B=.038+.924*(I+1)/40.;
                        Mesh.Line(Pnt(A,.35,D,.88),Pnt(B,.35,D,.88),-X,.84,Tone);
                        const double Outer=P.Tilt<0.?B:1.-B;
                        if(Outer>.76 && I%6==0)
                            Mesh.Line(Pnt(B,.35,D,.87),Pnt(B-.011,.79,D+.15,.87),-X,.53,Tone);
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
                    const double U=Mid+.5*(Right-Left)*R*FMath::Cos(A);
                    const double V=.5*(P.Low+P.High)+.5*(P.High-P.Low)*R*FMath::Sin(A);
                    return Skin.Face(false,U,V,D);
                };
                const auto Ring=[&](FMesh& Out,double D,FColor Tone){
                    Out.Patch(4,N,[&](int J,int K){
                        const double R[]={.904,.865,.795,.754},Z0[]={-.12,0.,.02,.23};
                        return PortCurve(-K,R[J],D+Z0[J]);
                    },Tone,true);
                };
                // The distinct inner return and clear centre matter more
                // than increasing emission. Draw the concentric hardware
                // on the same metric land as the circular aperture and lens.
                M.Patch(4,N,[&](int J,int K){
                    const double R[]={.999,.984,.954,.913},D[]={.014,-.042,.03,.66};
                    return PortCurve(-K,R[J],D[J]);
                },Seal,true);
                M.Patch(4,N,[&](int J,int K){
                    const double R[]={.754,.718,.634,.298},D[]={1.55,1.66,1.78,2.26};
                    return PortCurve(-K,R[J],D[J]);
                },DarkRed,true);
                M.Patch(3,32,[&](int J,int K){
                    return PortCurve(-2*K,.299-.052*J,2.24-.22*J);
                },Satin,true);
                M.Patch(3,32,[&](int J,int K){
                    return PortCurve(-2*K,.196-.091*J,1.8-.115*J);
                },Lower,true);
                // Individual sidelight facets, not a flat solid circle.
                for(int I=0;I<32;++I)
                {
                    M.Line(PortCurve(2*I,.632,1.717),PortCurve(2*I,.729,1.573),-X,.158,RedOff);
                }
                Ring(M,1.16,RedOff); Ring(Stop,.99,BrightRed);
                for(int K=0;K<20;++K)
                {
                    const double A=2.*PI*K/20.;
                    const double Q=.50+.24*FMath::Cos(A);
                    const double V=.5+.27*FMath::Sin(A);
                    if(FMath::Sin(A)<.21)
                        M.Line(Pnt(Q,V,2.4,.85),Pnt(Q+.025,V+.040,2.38,.85),-X,.37,
                            K%3==0?Satin:DarkRed);
                }
                Lamps.Garnet.Patch(5,N,[&](int J,int K){
                    const double R=.987-.161*J;
                    return PortCurve(-K,R,.23-.39*(1.-R*R));
                },FColor(108,41,52,58),true);
                Lamps.Polycarbonate.Patch(3,32,[&](int J,int K){
                    return PortCurve(-2*K,.343-.168*J,-.116-.019*J);
                },Ice,true);
                return;
            }
            if(Outlet)
            {
                const int32 N=Twin?2:1;
                for(int I=0;I<N;++I)
                {
                    const FVector C=Pnt(N==1?.50:.28+.44*I,.46,4.51,.934);
                    const double Ry=Twin?6.0:9.2,Rz=Twin?5.38:7.5;
                    const auto Rim=[&](double H,double D,int K){
                        const double A=2.*PI*K/64.;
                        const double E=Twin?.95:.92;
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
                // Trapezoidal well above the black valance. Use a shorter
                // isolator than the mouth to leave a visible painted return.
                const FVector C=Pnt(.5,.495,1.37,.94);
                // One small, shape-matched plate bed, not a cube attached
                // above the rear lights. The neutral RaceSpectator number is
                // marked on its face by the common registration renderer.
                M.Loft({{C.X-1.24,15.5,C.Z-6.0,C.Z+6.,0.},{C.X-.71,16.55,C.Z-6.56,C.Z+6.56,0.},
                    {C.X+.67,16.8,C.Z-6.70,C.Z+6.70,0.}},Bright,.42,30);
                Plate=C-X*1.32;
                return;
            }

            if(P.Type==EPort::UpperCore)
            {
                M.Patch(5,43,[&](int J,int K){
                    return Pnt(K/42.,.10+.053*J,4.8-.21*J,.925);
                },Carbon);
                return;
            }
            if(Honey || (!Skin.R8()&&P.Type==EPort::Diffuser))
            {
                // Project a constant-pitch hex core into each mouth, clipping
                // real cells to the hard perimeter. Mapping the vertical pitch
                // to local port height used to collapse whole rows at the tip.
                const bool Small=P.Type!=EPort::Frame;
                const double Pitch=Small?3.87:4.82;
                const double Rx=Pitch*.5/(Skin.R8()?88.74:84.1),Ry=Pitch*.57735/(Front?(Skin.R8()?46.2:56.4):70.9);
                const double DepthOfCore=P.Type==EPort::Curtain?1.26:2.54;
                const double Inset=P.Type==EPort::Curtain?.894:.944;
                const int HalfCount=int((Right-Left)/(4.*Rx))+2;
                const double Center=.5*(P.High+P.Low);
                for(int Row=-6;Row<=6;++Row) for(int Col=-HalfCount;Col<=HalfCount;++Col)
                {
                    const double U=Mid+(2.*Col+(Row&1))*Rx,V=Center+Row*1.5*Ry;
                    const auto Node=[&](int I){
                        const double A=PI/2.+I*PI/3.;
                        return FVector(U+2.*Rx*.57735*FMath::Cos(A),V+Ry*FMath::Sin(A),0.);
                    };
                    const auto Inside=[&](FVector Point){
                        if(P.Type==EPort::LowerCore && FMath::Abs(Point.X)>.464) return false;
                        const double T=.5+(Point.X-Mid)/((Right-Left)*Inset);
                        if(T<0.||T>1.) return false;
                        const auto B=Bounds(P,T);
                        if(Front)
                        {
                            // The measured panel uses its actual two edges
                            // for clipping. Clearance accounts for the wire
                            // radius, not a homothety about a different die.
                            const double U=.5+(Point.X-Mid)/(Right-Left);
                            const FVector2D C=Bounds(P,Sat(U));
                            return U>.036&&U<.964&&Point.Y>=C.X+.009&&Point.Y<=C.Y-.009;
                        }
                        const double H=Center+(Point.Y-Center)/Inset;
                        return H>=B.X && H<=B.Y;
                    };
                    for(int J=0;J<3;++J)
                    {
                        FVector A=Node(J),B=Node(J+1);
                        const bool InA=Inside(A),InB=Inside(B);
                        if(!InA&&!InB) continue;
                        if(InA!=InB)
                        {
                            FVector C=InA?A:B,Outside=InA?B:A;
                            for(int L=0;L<7;++L)
                            {
                                const FVector T=(C+Outside)*.5;
                                if(Inside(T)) C=T;
                                else Outside=T;
                            }
                            if(InA) B=C;
                            else A=C;
                        }
                        if((A-B).SizeSquared()<.000008) continue;
                        const auto Point=[&](FVector Q){
                            return Front?Skin.NoseBand(Q.X,Q.Y,Skin.R8()?3.68:5.3):Skin.Face(Front,Q.X,Q.Y,DepthOfCore);
                        };
                        M.Line(Point(A),Point(B),(Dir*X+Z*(J==1?.22:.39)).GetSafeNormal(),
                            Small?.327:.436,FColor(75,81,86,120));
                    }
                }
                // Cast perimeter return at the actual opening. The satin
                // land catches sky light, while the core stays recessed.
                if(Front)
                {
                    M.Patch(3,Edge,[&](int J,int K){
                        const bool High=K>=Steps;
                        const double T=(High?Edge-1-K:K)/(Steps-1.);
                        const double In[]={.001,.078,.52},Drift[]={1.002,1.,.993};
                        return Pnt(T,High?1.:0.,In[J]-.052,Drift[J]);
                    },P.Type==EPort::Frame?FColor(91,98,104,126):FColor(59,63,66,138),true);
                }
                return;
            }
            if(P.Type==EPort::Mesh)
            {
                // Each diagonal used to be drawn twice with gaps at the
                // intersections. Tile each edge once on a shared hex pitch.
                const int32 NX=FMath::Max(3,int32(FMath::Abs(Right-Left)*23.));
                const int32 NY=(P.High-P.Low>.36)?9:5;
                for(int32 J=0;J<NY;++J) for(int32 K=0;K<NX;++K)
                {
                    const double U=(K+.50+.5*(J&1))/NX,V=(J+.58)/(NY+.16);
                    if(U>.973||U<.027) continue;
                    const double A=.57735027/NX,B=.66666667/(NY+.16);
                    const auto At=[&](int H){
                        const double Angle=H*PI/3.+PI*.5;
                        return Pnt(U+A*FMath::Cos(Angle),Sat(V+B*FMath::Sin(Angle)),4.38,.897);
                    };
                    for(int H=0;H<3;++H) M.Line(At(H),At(H+1),Dir*X,Skin.R8()?.38:.32,Net);
                }
            }
            else if(P.Type==EPort::Diffuser || P.Type==EPort::Vent || P.Type==EPort::HoodVent)
            {
                const int Count=P.Type==EPort::HoodVent?3:P.Type==EPort::Vent?10:12;
                for(int K=0;K<Count;++K)
                {
                    const double U=.07+.86*K/(Count-1.);
                    const FVector A=Pnt(U,.205,Depth*.322,.91),B=Pnt(U,.81,Depth*.452,.92);
                    M.Rod(A,B,P.Type==EPort::Vent?.44:.51,P.Type==EPort::HoodVent?Inlet:Lower,8,.65);
                }
            }
        }

        void R8Front(FColor Paint)
        {
            // The split at the cooler used to cut its own chrome return.
            // A single continuous fascia carries the lower and upper ports
            // in the same columns and the lip passes *under* the air curtain.
            TArray<FMouth> Openings;
            using namespace R8Measured;
            Openings.Add({-FrameTo,FrameTo,{EPort::Frame,.19,.873,0.,2.}});
            Openings.Add({-11,11,{EPort::Vent,.881,.916,0.,5.2}});
            for(int S:{-1,1})
            {
                const auto Port=[&](int L,int R,FPort P){
                    Openings.Add({S<0?-R:L,S<0?-L:R,P});
                };
                Port(13,35,{EPort::Vent,.878,.916,-S*.004,4.7});
                Port(CurtainFrom,CurtainTo,{EPort::Curtain,.097,.47,S*.01,2.});
                Port(CoolerFrom,CoolerTo,{EPort::Cooler,.223,.673,S*.01,2.});
                Port(LampFrom,LampTo,{EPort::BladeLamp,.727,.980,S*.01,2.});
            }
            PressNose(Openings,Paint);
            for(double S:{-1.,1.})
            {
                M.Patch(6,79,[&](int J,int K){
                    const double U=(S>0.?K:78-K)/78.;
                    const double Bevel[]={.0,.004,.011,.041,.051,.062},D[]={.036,-.684,-1.004,-1.03,-.706,.04};
                    return Skin.Face(true,S*U,.012+.038*Ease((U-.454)/.16)
                        +.018*Ease((U-.732)/.083)-.047*Ease((U-.833)/.163)+Bevel[J],D[J]);
                },Satin);
            }
        }
        void GtrFront(FColor Paint)
        {
            TArray<FMouth> Openings;
            using namespace R35Measured;
            Openings.Add({-99,99,{EPort::LowerCore,.142,.591,0.,2.}});
            Openings.Add({-64,64,{EPort::UpperCore,.830,1.115,0.,2.}});
            for(int S:{-1,1})
            {
                Openings.Add({S<0?-LampTo:LampFrom,S<0?-LampFrom:LampTo,{EPort::MainLamp,.8,1.685,S*.01,2.}});
                Openings.Add({S<0?-HoodVentTo:HoodVentFrom,S<0?-HoodVentFrom:HoodVentTo,{EPort::HoodVent,1.605,1.93,S*.01,2.}});
            }
            PressNose(Openings,Paint);
            for(double S:{-1.,1.})
            {
                // The running lamps sit inside the black corner ducts.
                Cut(true,S<0.?-.968:.765,S<0.?-.765:.968,
                    {EPort::RunningCells,.39,.485,S*.01,2.},25);
                for(int Row=0;Row<2;++Row)
                {
                    M.Patch(4,35,[&](int J,int K){
                        const double T=(S>0.?K:34-K)/34.;
                        return Skin.NoseBand(S*(.53+.441*T),
                            .233+.257*Row+.026*J+.041*T,2.05+.58*J);
                    },Carbon);
                }
                M.Patch(6,34,[&](int J,int K){
                    const double T=(S>0.?K:33-K)/33.;
                    return Skin.NoseBand(S*(.49+.249*T),
                        .225+.008*J+.043*T,2.7+.22*Sq(J-2));
                },FColor(125,18,30,96));
                M.Patch(5,19,[&](int J,int K){
                    const double T=K/18.;
                    return Skin.NoseBand(S*(.513+.008*J),
                        .242+.193*T,3.31+.27*T);
                },FColor(125,18,30,96));
                // Reflector at the outer fender return.
                M.Patch(4,18,[&](int J,int K){
                    const double T=(S<0.?K:17-K)/17.;
                    return Skin.Side(186.3+12.44*T,.683-.027*T+.036*J/3.+.017*Sq(T),S,-.131);
                },FColor(173,78,28,103));
                const auto Trace=[&](const FVector2D& A,const FVector2D& B,FColor Shade,double Width,double D)
                {
                    for(int K=0;K<12;++K)
                    {
                        const auto B0=[&](double T){
                            return Skin.NoseBand(S*FMath::Lerp(A.X,B.X,T),FMath::Lerp(A.Y,B.Y,T),D);
                        };
                        M.Line(B0(K/12.),B0((K+1.)/12.),X+.41*Z,Width,Shade);
                    }
                };
                for(int I=1;I<UE_ARRAY_COUNT(Shut);++I) Trace(Shut[I-1],Shut[I],Seal,.30,-.118);
            }
            // One uninterrupted inboard lip instead of six adjacent
            // trims. Outer end below side lamp is partly occluded in the
            // studio photo, so join its measured return to the lower
            // wing without extending the panel past the bumper boundary.
            M.Patch(7,201,[&](int J,int K){
                const double U=K*.01-1.,T=FMath::Abs(U);
                const double H=.085-.040*Ease(T/.44)+.005*Ease((T-.44)/.15)
                    +.040*Ease((T-.59)/.39)+.043*Ease((T-.98)/.02);
                return Skin.NoseBand(U,FMath::Max(0.,H-.064+.0107*J),-.077-.321*FMath::Sin(J*PI/6.));
            },Carbon);
            M.Patch(3,201,[&](int J,int K){
                const double U=K*.01-1.,T=FMath::Abs(U);
                const double H=.085-.040*Ease(T/.44)+.005*Ease((T-.44)/.15)
                    +.040*Ease((T-.59)/.39)+.043*Ease((T-.98)/.02);
                return Skin.NoseBand(U,FMath::Max(0.,H-.043+.008*J),-.423);
            },FColor(174,20,34,87));
        }
        void R8Rear(FColor Paint)
        {
            constexpr double Upper=.776,LowerEdge=.378;
            Zone(false,-.979,.979,{{EPort::Mesh,.397,.752,0.,8.9}},Paint,LowerEdge,Upper);
            Zone(false,-1.,-.979,{},Paint,LowerEdge,Upper);
            Zone(false,.979,1.,{},Paint,LowerEdge,Upper);
            const FVector C=Skin.Face(false,0.,.57,4.08);
            M.Loft({{C.X-.69,15.9,C.Z-6.41,C.Z+6.41,0.},{C.X-.21,17.25,C.Z-7.05,C.Z+7.05,0.},
                {C.X+.54,17.29,C.Z-7.12,C.Z+7.12,0.}},Bright,.39,32);
            Plate=C-X*.745;
            // No centre red strip: rear photos of the 2019+ car show the
            // rings on bare paint between the two lamp clusters.
            Zone(false,-.291,.291,{{EPort::Diffuser,.034,.311,0.,7.1}},Carbon,0.,LowerEdge);
            Zone(false,-.274,.274,{},Paint,Upper,1.);
            for(double S:{-1.,1.}) {
                const auto R=[&](double L,double R0,Ports P,FColor Tone,double A,double B){Zone(false,S>0.?L:-R0,S>0.?R0:-L,P,Tone,A,B);};
                R(.274,.980,{{EPort::TailStrip,.801,.984,-S*.006,9.1}},Paint,Upper,1.);
                R(.980,1.,{},Paint,Upper,1.);
                R(.291,.598,{},Carbon,0.,LowerEdge);
                R(.598,.967,{{EPort::R8Tailpipe,.029,.363,S*.020,5.5}},Carbon,0.,LowerEdge);
                R(.967,1.,{},Paint,0.,LowerEdge);
            }
        }
        void GtrRear(FColor Paint)
        {
            Zone(false,-.501,.501,{{EPort::Diffuser,.047,.288,0.,6.2}},Carbon,0.,.363);
            constexpr double Belt=.619;
            M.Patch(3,141,[&](int J,int K){
                const double U=(K/70.-1.)*.966;
                return Skin.Face(false,U,.362+.009*J+.018*Sq(U),-.53);
            },FColor(174,20,34,87));
            Zone(false,-.247,.247,{{EPort::Plate,.376,.585,0.,5.1}},Carbon,.363,.595);
            Zone(false,-.247,.247,{},Paint,.595,Belt);
            Zone(false,-.247,.247,{},Paint,Belt,1.);
            for(double S:{-1.,1.}) {
                const auto R=[&](double L,double R0,Ports P,double A,double B){Zone(false,S>0.?L:-R0,S>0.?R0:-L,P,Paint,A,B);};
                // The flush peak of the bumper divides the tail lamps and
                // lower valance without filling over the four tailpipes.
                Zone(false,S>0.?.501:-.546,S>0.?.546:-.501,{},Carbon,0.,.363);
                R(.247,.546,{},.363,Belt);
                M.Patch(9,61,[&](int J,int K){
                    const double T=(S>0.?K:60-K)/60.;
                    const double U=.246+.728*T;
                    const double Shoulder=1.-Ease((U-.25)/.257);
                    const double Lo=.366+.017*Sq(U),Hi=.436+.17*Shoulder+.05*Sq(U);
                    const double V=J/8.;
                    return Skin.Face(false,S*U,FMath::Lerp(Lo,Hi,V),-.31-.51*FMath::Sin(PI*V));
                },Carbon);
                Zone(false,S>0.?.546:-.973,S>0.?.973:-.546,{{EPort::GtrTailpipes,.032,.327,S*.021,5.8}},Carbon,0.,.363);
                R(.546,.973,{},.363,Belt);
                R(.973,1.,{},0.,Belt);
                // Circular bores are dimensioned together with the lens
                // land in FCoachSkin: 85 cm per lateral unit, 70.9 vertically.
                const auto Ring=[&](double Centre,double Radius,double Height){
                    const double V=(Height-24.)/70.9,H=Radius/70.9;
                    R((Centre-Radius)/85.,(Centre+Radius)/85.,{{EPort::TailRing,V-H,V+H,0.,2.}},Belt,1.);
                };
                R(.247,43.35/85.,{},Belt,1.);
                Ring(51.7,8.35,82.9);
                R(60.05/85.,61.7/85.,{},Belt,1.);
                Ring(72.2,10.5,84.2);
                R(82.7/85.,1.,{},Belt,1.);
                // The compound rear quarter returns into the bumper skin
                // under a narrow panel seam; not a cut across the actual ring.
                for(int I=0;I<26;++I)
                {
                    const auto A=[&](double T){
                        return Skin.Side(-179.-46.1*T,.478+.078*Ease(T),S)-Y*(S*.015)+Y*(S*.085);
                    };
                    M.Line(A(I/26.),A((I+1)/26.),S*Y,.117,Seal);
                }
                // Follow the crease under both circular lamps and around
                // the plate recess; keep the outer ring unobstructed.
                const auto Line=[&](double T){
                    const double U=.252+.715*T;
                    return Skin.Face(false,S*U,.382-.028*Ease((T-.465)/.164)+.046*Ease((T-.55)/.136),-.102);
                };
                for(int I=0;I<40;++I) M.Line(Line(I/40.),Line((I+1)/40.),-X,.292,Seal);
                for(int I=0;I<25;++I) {
                    const auto At=[&](int J){
                        const double U=S*.508*J/25.;
                        // A level hatch cut stays straight in rear elevation
                        // across the transition into the raised lamp land.
                        double Lo=Belt,Hi=1.;
                        for(int I=0;I<13;++I)
                        {
                            const double V=.5*(Lo+Hi);
                            if(Skin.Face(false,U,V).Z<89.6) Lo=V; else Hi=V;
                        }
                        return Skin.Face(false,U,.5*(Lo+Hi),-.083);
                    };
                    M.Line(At(I),At(I+1),-X,.331,Seal);
                }
            }
        }
    };

    inline void MirrorPods(const FCoachSkin& S0,FMesh& M,FColor Paint)
    {
        const bool R8=S0.R8();
        for(double S:{-1.,1.})
        {
            const double Q=R8?68.:38.7;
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
            const int32 Hull=M.P.Num();
            M.Patch(8,N,[&](int J,int K){
                const double R[]={.92,.995,1.,.969,.79,.60,.3,.05},
                    X0[]={-3.58,-2.64,-.96,1.37,3.66,5.02,5.83,6.15};
                return Ring(K,R[J],X0[J]);
            },R8?Satin:Paint,true);
            // Close the skin on its own bound edge rather than covering
            // the opening with a separate speck visible in the mirror.
            const int32 End=M.P.Num();
            M.Vertex(C+X*6.176,X,R8?Satin:Paint);
            for(int K=0;K<N;++K) M.Tri(End,Hull+7*N+K,Hull+7*N+(K+1)%N);
            M.Patch(5,N,[&](int J,int K){
                const double R[]={.92,.916,.868,.831,.804},X0[]={-3.58,-3.93,-4.08,-3.98,-3.63};
                return Ring(-K,R[J],X0[J]);
            },Seal,true);
            const int32 First=M.P.Num();
            M.Patch(6,N,[&](int J,int K){
                const double R=.804*(1.-J/6.);
                return Ring(-K,R,-3.87+.24*Sq(R/.804));
            },FColor(91,112,125,118),true);
            const int32 Pole=M.P.Num();
            M.Vertex(C-X*3.87,(-X-Y*(S*.27)).GetSafeNormal(),FColor(91,112,125,118));
            for(int K=0;K<N;++K) M.Tri(Pole,First+5*N+K,First+5*N+(K+1)%N);
        }
    }

    inline void TailWingAndFloor(const FCoachSkin& Skin,FMesh& M,FMesh& Stop,FColor Paint)
    {
        const bool R8=Skin.R8();
        // The two NISMO uprights attach inboard of the endplates and rise
        // over the trailing deck. The R8 uses a low, compact fixed wing.
        const double X0=R8?-191.:-215.,Half=R8?68.3:79.,Z0=R8?93.5:123.;
        const double Feet=R8?44.:29.2;
        for(double S:{-1.,1.})
        {
            const double Root=X0+(R8?7.6:13.5);
            const auto A=Skin.Deck(Root,S*(Feet/Skin.Station(Root).W));
            const FVector B(X0+(R8?-2.81:3.8),S*Feet+(R8?0.:S*1.5),Z0-.78);
            M.Skin(9,24,[&](int J,double C){
                const double T=J/8.;
                FVector P=FMath::Lerp(A-Z*.44,B,T);
                if(!R8)
                {
                    P.X+=8.4*FMath::Sin(PI*T);
                    P.Z+=5.1*Sq(T);
                }
                const double Chord=R8?6.8*(1.-.38*T):4.1-1.2*FMath::Sin(PI*T);
                const double Width=R8?2.5*(1.-.15*T):1.15-.48*FMath::Sin(PI*T);
                return P+FVector(Chord*FMath::Cos(C),Width*FMath::Sin(C),0.);
            },Carbon);
            if(!R8)
            {
                M.Skin(7,32,[&](int J,double C){
                    const double T=J/6.;
                    const double Scale=.24+.76*FMath::Sin(PI*T);
                    return FVector(X0-1.9+14.6*Scale*FMesh::Round(FMath::Cos(C),.56),
                        S*(Half-1.2+2.2*T),
                        Z0-2.1+6.8*Scale*FMesh::Round(FMath::Sin(C),.65));
                },Carbon);
            }
        }
        M.Skin(51,38,[&](int J,double A) {
            const double S=-1.+2.*J/50.;
            const double Chord=(R8?13.:15.6)*(1.-.15*FMath::Pow(FMath::Abs(S),3.));
            return FVector(X0+(R8?2.28:-1.4)*S*S+Chord*FMath::Cos(A),Half*S,
                Z0+(R8?2.6-1.7*Sq(S):1.25)*FMath::Sin(A)
                    -(R8?2.1:1.27)*FMath::Cos(A)+(R8?2.4:.81)*Sq(S));
        },Carbon);
        if(!R8)
        {
            const FVector A=Skin.Deck(X0+9.,-.21),B=Skin.Deck(X0+9.,.21);
            M.Line(A+Z*.56,B+Z*.56,Z,1.07,Seal);
            M.Line(A+Z*.64,B+Z*.64,Z,.63,RedOff);
            Stop.Line(A+Z*.71,B+Z*.71,Z,.60,BrightRed);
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
